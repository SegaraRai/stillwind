//! Plans CSS for producer modules selected by the host.
//!
//! [`StylesheetSelection`] names the producers for an output target. Only the host
//! knows whether it selected the whole module graph, so it must state the coverage.
//! [`ProjectSession::plan_stylesheet`] returns CSS with source mappings, resources,
//! and producer revisions. It rejects output kept after a failed design-system load.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use cssparser::{ParseError, Parser, Token};
use lean_string::{LeanStr, ToLeanStr};

use stillwind_compiler::{
    CompileResult, CompiledModule, CssContribution, GeneratedRule, GeneratedSymbol,
    MappedStylesheet, ModuleArtifactKey, ModuleResourceReference, RejectedIdentifier,
    StylesheetMapping, StylesheetPlacement, StylesheetRenderError, StylesheetRenderer,
    merge_rejected_names, stylesheet_banners,
};
use stillwind_css::{CssOutputTemplate, CssRule, optimize_rules, stylesheet_fragments};
use stillwind_design_system::DesignSystemSnapshot;
use stillwind_diagnostics::CompileDiagnostic;
use stillwind_source::{FileId, Fingerprint, ModuleId, SourceFile, Span};

use crate::part_layers::{PlannedFragment, layer_fragments};
use crate::{ProjectSession, ProjectStylesheet};

/// Why a stylesheet plan could not be produced.
#[derive(Debug, thiserror::Error)]
pub enum StylesheetPlanError {
    /// The selection names modules with no published artifact.
    #[error("Stillwind selection contains unregistered modules: {0:?}")]
    MissingModules(BTreeSet<ModuleId>),
    /// Complete coverage has no target or graph revision with non-whitespace text.
    #[error("Complete coverage requires a nonempty host target and graph revision")]
    MissingCoverageIdentity,
    /// A selected artifact no longer matches its analysis or design-system snapshot.
    #[error("Stillwind selection contains stale producers: {0:?}")]
    StaleModules(BTreeSet<ModuleId>),
    /// The latest load failed, so output kept from the previous revision cannot form a
    /// current plan.
    #[error("The latest design-system load failed; retained CSS is not a current output plan")]
    FailedDesignSystemLoad,
    /// Rendering failed, retaining generator rejection records collected before the
    /// failure.
    #[error("{0}")]
    Stylesheet(#[from] StylesheetRenderError),
}

/// How much the host knows about the selected producer set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StylesheetCoverage {
    /// Selects producers compiled so far. Other modules may still exist, so this
    /// selection cannot guarantee a complete stylesheet for the target.
    Observed,
    /// The host guarantees that the selection covers the target at this graph revision.
    ///
    /// Both fields must contain non-whitespace text. The plan keeps them so consumers
    /// can check which output and graph revision the guarantee applies to.
    Complete {
        /// Host-defined identity of the output being planned, for example a route id.
        target: LeanStr,
        /// Host-defined revision of the module graph the selection came from.
        revision: LeanStr,
    },
}

/// The producers one output should contain, with their coverage claim.
#[derive(Clone, Debug)]
pub struct StylesheetSelection {
    /// Modules to include. Order does not matter; rules keep their own order.
    pub modules: BTreeSet<ModuleId>,
    /// What the host knows about the completeness of `modules`.
    pub coverage: StylesheetCoverage,
    /// Whether the parts of a document plan receive their own cascade sublayers inside
    /// the layer of the utilities slot, so that their cascade does not depend on the
    /// order of their links. Hosts that load parts as separate stylesheets set it.
    /// Carrier plans ignore it.
    pub part_layers: bool,
}

/// Contains rendered CSS, its placement, and source and producer information.
#[derive(Clone, Debug)]
pub struct StylesheetPlan {
    /// Ordered notices to add when publishing this CSS body.
    pub banners: Vec<LeanStr>,
    /// Fragments in reference order. Repeated content remains a separate entry.
    pub parts: Vec<StylesheetPart>,
    /// Generated-to-original mappings for the rules that have a source location.
    pub mappings: Vec<StylesheetMapping>,
    /// Assets and resources the selected producers reference.
    pub resources: Vec<ModuleResourceReference>,
    /// The rendered CSS text. With [`StylesheetSelection::part_layers`] on a document
    /// plan, it joins the layered [`StylesheetPlan::parts`].
    pub css: String,
    /// Development fallbacks observed while rendering the reference and optimized
    /// outputs.
    pub rejected_names: Vec<RejectedIdentifier>,
    /// Coverage claim carried over from the selection.
    pub coverage: StylesheetCoverage,
    /// Where the host should place this stylesheet.
    pub placement: StylesheetPlacement,
    /// Content fingerprint of the design system this CSS was rendered against.
    pub design_system: Fingerprint,
    /// Artifact key per selected module, for cache identity and invalidation.
    pub producers: BTreeMap<ModuleId, ModuleArtifactKey>,
}

/// Contains one CSS fragment at a position in a stylesheet plan.
#[derive(Clone, Debug)]
pub struct StylesheetPart {
    /// Ordered notices required by this fragment.
    pub banners: Vec<LeanStr>,
    /// Maps positions in the whole fragment, including its wrapper, to source
    /// locations.
    pub mappings: Vec<StylesheetMapping>,
    /// Identifies a node in the stylesheet template by its stable index.
    pub slot: usize,
    /// Zero-based occurrence index for this template slot and producer set.
    pub sequence: usize,
    /// Producers whose source ranges contribute to this fragment. Empty means shared
    /// support.
    pub producers: BTreeSet<ModuleId>,
    /// Whether the fragment's rule is in a part sublayer of the utilities layer. The
    /// statement that orders the sublayers fixes its cascade, so hosts may link it at
    /// any position after that statement and in the same stylesheet as other such
    /// fragments.
    pub layered: bool,
    /// Content identity, suitable for an immutable fragment cache.
    pub key: Fingerprint,
    /// CSS for this occurrence, including its complete enclosing context.
    pub css: String,
}

/// Keeps the render of the latest plan for reuse while its inputs stay equal.
///
/// Watch hosts plan the document after each compilation, and most compilations
/// publish artifacts with unchanged keys. Session clones share one entry. The key
/// compares content, so a clone with other artifacts misses instead of reading
/// output rendered for different producers.
#[derive(Clone, Default)]
pub(crate) struct StylesheetCache(Arc<Mutex<Option<CachedRender>>>);

/// The key of the stored render and the render itself.
type CachedRender = (RenderKey, Arc<SelectionRender>);

impl StylesheetCache {
    /// Returns the render stored for `key`, or `None` when the stored key differs.
    fn get(&self, key: &RenderKey) -> Option<Arc<SelectionRender>> {
        let entry = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entry
            .as_ref()
            .filter(|(stored, _)| stored == key)
            .map(|(_, render)| Arc::clone(render))
    }

    /// Replaces the stored entry.
    fn store(&self, key: RenderKey, render: Arc<SelectionRender>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, render));
    }
}

/// Inputs that determine a [`SelectionRender`] within one session.
///
/// Compiler options and identifier generators stay fixed for a session, so the key
/// omits them.
#[derive(PartialEq)]
pub(crate) struct RenderKey {
    /// Content fingerprint of the design-system snapshot.
    design_system: Fingerprint,
    /// Placement passed to the renderer.
    placement: StylesheetPlacement,
    /// Whether the returned CSS comes from optimized rules.
    optimized: bool,
    /// Whether the parts receive their own cascade sublayers.
    part_layers: bool,
    /// Artifact key of each producer, in stylesheet order.
    producers: Vec<(ModuleId, ModuleArtifactKey)>,
    /// Owner that the session records for each source file of the producers. A
    /// projection can give one file a second module identity.
    owners: Vec<(FileId, Option<ModuleId>)>,
}

/// Rendered CSS and parts of one selection, before the document name check.
pub(crate) struct SelectionRender {
    /// Ordered notices for the returned CSS.
    banners: Vec<LeanStr>,
    /// Fragments of the reference render.
    parts: Vec<StylesheetPart>,
    /// Generated-to-original mappings of the returned CSS.
    mappings: Vec<StylesheetMapping>,
    /// Returned CSS, optimized when the selection claims complete coverage. With part
    /// layers, the concatenation of the parts instead.
    css: String,
    /// Development fallbacks observed while rendering.
    rejected_names: Vec<RejectedIdentifier>,
    /// Names the render generated without a declaration. Each plan checks them
    /// against the current document.
    detached_symbols: Vec<GeneratedSymbol>,
}

impl ProjectSession {
    /// Plans a module, chunk, entry, or document selection supplied by the host.
    ///
    /// `selection` supplies producers and their coverage. `placement` chooses document
    /// or carrier output. The plan includes composition dependencies and identifies
    /// each producer's artifact revision. The session remains unchanged.
    ///
    /// # Errors
    ///
    /// Returns an error if the latest design-system load failed, producers are missing
    /// or no longer match their analyses, dependencies contain a cycle, or CSS is
    /// invalid. Complete coverage requires target and revision strings with non
    /// whitespace text. Errors for missing or stale modules identify the modules the
    /// host must recompile.
    pub fn plan_stylesheet(
        &self,
        mut selection: StylesheetSelection,
        placement: StylesheetPlacement,
    ) -> Result<StylesheetPlan, StylesheetPlanError> {
        if self.load_error().is_some() {
            return Err(StylesheetPlanError::FailedDesignSystemLoad);
        }
        if let StylesheetCoverage::Complete { target, revision } = &selection.coverage
            && (target.trim().is_empty() || revision.trim().is_empty())
        {
            return Err(StylesheetPlanError::MissingCoverageIdentity);
        }
        let order = self.stylesheet_order(&mut selection.modules);
        self.validate_producers(&selection.modules)?;
        let declaring = self.declaring_modules(&order, &selection.modules);
        self.validate_producers(&declaring)?;
        let mut producers = BTreeMap::new();
        let mut resources = Vec::new();
        for module in &selection.modules {
            if let Some(artifact) = self.artifacts().get(module) {
                producers.insert(module.clone(), artifact.key().clone());
                resources.extend(artifact.resources.iter().cloned());
            }
        }
        for module in &order {
            let Some(artifact) = self.artifacts().get(module) else {
                continue;
            };
            for (owner, rule) in self.linked_rules(artifact) {
                if let Some(declaring) = self.artifacts().get(owner) {
                    producers.insert(owner.clone(), declaring.key().clone());
                    let css = rule.to_css();
                    resources.extend(
                        declaring
                            .resources
                            .iter()
                            .filter(|resource| css.contains(resource.placeholder.as_str()))
                            .filter(|resource| !resources.contains(resource))
                            .cloned()
                            .collect::<Vec<_>>(),
                    );
                }
            }
        }
        let snapshot = self.snapshot();
        let source_modules = self.source_modules();
        let key = RenderKey {
            design_system: snapshot.fingerprints().content.clone(),
            placement,
            optimized: matches!(selection.coverage, StylesheetCoverage::Complete { .. }),
            part_layers: selection.part_layers && placement == StylesheetPlacement::Document,
            producers: order
                .iter()
                .chain(&declaring)
                .filter_map(|module| {
                    let artifact = self.artifacts().get(module)?;
                    Some((module.clone(), artifact.key().clone()))
                })
                .collect(),
            owners: order
                .iter()
                .chain(&declaring)
                .filter_map(|module| self.analyses().get(module))
                .map(|analysis| {
                    let id = analysis.source.id();
                    (id, source_modules.get(&id).cloned())
                })
                .collect(),
        };
        let render = if let Some(render) = self.stylesheet_cache().get(&key) {
            render
        } else {
            let render = Arc::new(self.render_selection(
                &order,
                &snapshot,
                placement,
                key.optimized,
                key.part_layers,
                &producers,
                &source_modules,
            )?);
            self.stylesheet_cache().store(key, Arc::clone(&render));
            render
        };
        // The selected producers were checked when they were published; the names this render
        // generated belong to no declaration, so they are checked against the document here.
        // Other producers can claim those names without changing the render, so the check runs
        // for every plan.
        self.check_document_names(&render.detached_symbols)
            .map_err(|diagnostic| StylesheetRenderError {
                diagnostic,
                rejected_names: render.rejected_names.clone(),
            })?;
        Ok(StylesheetPlan {
            banners: render.banners.clone(),
            parts: render.parts.clone(),
            mappings: render.mappings.clone(),
            resources,
            css: render.css.clone(),
            rejected_names: render.rejected_names.clone(),
            coverage: selection.coverage,
            placement,
            design_system: snapshot.fingerprints().content.clone(),
            producers,
        })
    }

    /// Renders the producers in `order` within the design-system template.
    ///
    /// `order` must list validated producers in dependency order. `producers` and
    /// `source_modules` identify the owners of each part. When `optimized` is set, the
    /// returned CSS comes from optimized rules; parts always come from the reference
    /// render. When `part_layers` is set, the parts receive their own cascade sublayers,
    /// as [`layer_fragments`] describes.
    ///
    /// # Errors
    ///
    /// Returns an error if the template, required support rules, or part boundaries are
    /// invalid, or if `part_layers` is set and the template cannot layer the parts.
    #[allow(clippy::too_many_arguments)] // One borrow per render input.
    fn render_selection(
        &self,
        order: &[ModuleId],
        snapshot: &DesignSystemSnapshot,
        placement: StylesheetPlacement,
        optimized: bool,
        part_layers: bool,
        producers: &BTreeMap<ModuleId, ModuleArtifactKey>,
        source_modules: &BTreeMap<FileId, ModuleId>,
    ) -> Result<SelectionRender, StylesheetRenderError> {
        let mut stylesheet = ProjectStylesheet::default();
        stylesheet.set_order(order.to_vec());
        for module in order {
            if let Some(artifact) = self.artifacts().get(module) {
                let mut css = artifact.css.clone();
                css.rules
                    .extend(self.linked_rules(artifact).map(|(_, rule)| rule.clone()));
                stylesheet.replace(module.clone(), &css);
            }
        }
        let utility_css =
            stylesheet.module_css_with_origins(|module, rule| self.rule_origin(module, rule));
        let renderer = StylesheetRenderer::new(snapshot, self.options(), self.identifiers());
        let reference = renderer.render_mapped_stylesheet(&utility_css, placement)?;
        let mut rejected_names = reference.rejected_names;
        let reference = reference.stylesheet;
        let mapped = if optimized {
            let optimized =
                optimize_stylesheet(&utility_css).map_err(|diagnostic| StylesheetRenderError {
                    diagnostic,
                    rejected_names: rejected_names.clone(),
                })?;
            let output = renderer
                .render_mapped_stylesheet(&optimized, placement)
                .map_err(|mut error| {
                    error.rejected_names =
                        merge_rejected_names(rejected_names.clone(), error.rejected_names);
                    error
                })?;
            rejected_names = merge_rejected_names(rejected_names, output.rejected_names);
            output.stylesheet
        } else {
            reference.clone()
        };
        let parts = stylesheet_parts(
            &reference,
            producers,
            source_modules,
            part_layers.then(|| snapshot.theme().output_template()),
        )
        .map_err(|diagnostic| StylesheetRenderError {
            diagnostic,
            rejected_names: rejected_names.clone(),
        })?;
        let banners = stylesheet_banners(&mapped);
        // With part layers, the complete CSS joins the layered parts, so that a host that
        // delivers it, such as a development server, resolves the cascade of the parts.
        let (css, mappings) = if part_layers {
            let mut css = String::new();
            let mut mappings = Vec::new();
            for part in &parts {
                let offset = css.len();
                css.push_str(&part.css);
                mappings.extend(part.mappings.iter().cloned().map(|mut mapping| {
                    mapping.generated =
                        offset + mapping.generated.start..offset + mapping.generated.end;
                    mapping
                }));
            }
            (css, mappings)
        } else {
            (mapped.css, mapped.mappings)
        };
        Ok(SelectionRender {
            banners,
            parts,
            mappings,
            css,
            rejected_names,
            detached_symbols: renderer.take_detached_symbols(),
        })
    }

    /// Returns the module of each analyzed source file.
    fn source_modules(&self) -> BTreeMap<FileId, ModuleId> {
        self.analyses()
            .values()
            .map(|analysis| (analysis.source.id(), analysis.module_id.clone()))
            .collect()
    }

    fn validate_producers(&self, modules: &BTreeSet<ModuleId>) -> Result<(), StylesheetPlanError> {
        let missing = modules
            .iter()
            .filter(|id| !self.artifacts().contains_key(*id))
            .cloned()
            .collect::<BTreeSet<_>>();
        if !missing.is_empty() {
            return Err(StylesheetPlanError::MissingModules(missing));
        }
        let stale = modules
            .iter()
            .filter(
                |id| match (self.analyses().get(*id), self.artifacts().get(*id)) {
                    (Some(analysis), Some(_)) => {
                        !analysis.diagnostics.is_empty()
                            || !analysis.integration_diagnostics.is_empty()
                            || self.current_artifact(id).is_none()
                    }
                    _ => true,
                },
            )
            .cloned()
            .collect::<BTreeSet<_>>();
        if !stale.is_empty() {
            return Err(StylesheetPlanError::StaleModules(stale));
        }
        Ok(())
    }

    /// Returns the modules outside `selected` that declare a keyframes or view
    /// transition that a producer in `order` links.
    fn declaring_modules(
        &self,
        order: &[ModuleId],
        selected: &BTreeSet<ModuleId>,
    ) -> BTreeSet<ModuleId> {
        order
            .iter()
            .filter_map(|module| self.artifacts().get(module))
            .flat_map(|artifact| artifact.linked_definitions.iter())
            .map(|identity| identity.module_id().clone())
            .filter(|module| !selected.contains(module))
            .collect()
    }

    /// Returns the definition rules that `artifact` links, each with its declaring
    /// module, in the order of [`CompiledModule::linked_definitions`] and then of the
    /// declaring artifact's rules. A declaration whose module has no artifact
    /// contributes no rules.
    fn linked_rules<'a>(
        &'a self,
        artifact: &'a CompiledModule,
    ) -> impl Iterator<Item = (&'a ModuleId, &'a GeneratedRule)> + 'a {
        artifact
            .linked_definitions
            .iter()
            .flat_map(move |identity| {
                let owner = identity.module_id();
                self.artifacts()
                    .get(owner)
                    .into_iter()
                    .flat_map(|declaring| declaring.css.rules.iter())
                    .filter(move |rule| rule.defines() == Some(identity))
                    .map(move |rule| (owner, rule))
            })
    }

    /// Returns the output of `artifact` with the definitions it links.
    ///
    /// The CSS, contributions, symbols, and resources of each linked definition follow
    /// those of `artifact`. Symbols and resources come from the declaring artifact when
    /// the definition's CSS names them. A declaration whose module has no artifact
    /// adds nothing.
    pub fn linked_output(&self, artifact: &CompiledModule) -> CompileResult {
        let mut output = artifact.to_module_output();
        for (owner, rule) in self.linked_rules(artifact) {
            let css = rule.to_css();
            output.css.push_str(&css);
            output.module_css.push_str(&css);
            output.contributions.push(CssContribution::from(rule));
            let Some(declaring) = self.artifacts().get(owner) else {
                continue;
            };
            let names = rule_identifiers(&css);
            for symbol in &declaring.symbols {
                if names.contains(symbol.name.as_str()) && !output.symbols.contains(symbol) {
                    output.symbols.push(symbol.clone());
                }
            }
            for resource in &declaring.resources {
                if css.contains(resource.placeholder.as_str())
                    && !output.resources.contains(resource)
                {
                    output.resources.push(resource.clone());
                }
            }
        }
        output
    }

    /// Returns the source span that `rule` of `module` maps to. A linked definition
    /// rule maps to its declaring module.
    fn rule_origin(
        &self,
        module: &ModuleId,
        rule: &GeneratedRule,
    ) -> Option<(Arc<SourceFile>, Span)> {
        let module = rule
            .defines()
            .map_or(module, |identity| identity.module_id());
        let artifact = self.artifacts().get(module)?;
        let analysis = self.analyses().get(module)?;
        let identifiers = rule_identifiers(&rule.to_css());
        if let Some(class) = artifact
            .classes
            .iter()
            .find(|class| identifiers.contains(&class.class_name))
        {
            return Some((analysis.source.clone(), class.call_span));
        }
        let symbol = artifact
            .symbols
            .iter()
            .find(|symbol| identifiers.contains(symbol.name.as_str()))?;
        // A name without a declaration, such as a conditional helper, has no position in the
        // module to map the rule back to.
        let (start, end) = symbol.start.zip(symbol.end)?;
        if symbol.origin.module_id() != Some(module) {
            return None;
        }
        let source = analysis.source.clone();
        let span = Span::new(source.id(), start, end);
        Some((source, span))
    }

    /// Adds transitive base producers from composition edges to `modules` and returns
    /// their dependency order, breaking ties between ready producers by module identity.
    ///
    /// Ordering modules of each analysis also order `modules`, but only when they are
    /// already in the set: they never add producers. When the modules form a cycle,
    /// the smallest waiting module whose composition bases are all placed is placed
    /// first. If every waiting module still waits for a composition base, the smallest
    /// waiting module is placed first. A cycle therefore never fails the order, and
    /// [`ProjectSession::ordering_path`] lets the lints report the cycles that can
    /// change the cascade. Missing producers are validated by planning.
    pub fn stylesheet_order(&self, modules: &mut BTreeSet<ModuleId>) -> Vec<ModuleId> {
        let mut pending: Vec<_> = modules.iter().cloned().collect();
        while let Some(module) = pending.pop() {
            if let Some(artifact) = self.artifacts().get(&module) {
                for dependency in &artifact.composition {
                    let base = dependency.base.module_id().clone();
                    if modules.insert(base.clone()) {
                        pending.push(base);
                    }
                }
            }
        }
        // Each producer waits for its distinct bases. A ready set ordered by identity gives
        // the same order as repeatedly taking the smallest ready producer, in time linear in
        // the edges instead of quadratic in the producers. Composition bases and ordering
        // modules are counted separately, because only ordering modules may be skipped.
        let mut waiting: BTreeMap<&ModuleId, (usize, usize)> = BTreeMap::new();
        let mut consumers: BTreeMap<&ModuleId, Vec<(&ModuleId, bool)>> = BTreeMap::new();
        for module in modules.iter() {
            let bases: BTreeSet<&ModuleId> = self
                .artifacts()
                .get(module)
                .into_iter()
                .flat_map(|artifact| &artifact.composition)
                .map(|edge| edge.base.module_id())
                .filter(|base| *base != module)
                .collect();
            let ordering: BTreeSet<&ModuleId> = self
                .ordering_modules(module)
                .filter(|base| *base != module && modules.contains(*base) && !bases.contains(base))
                .collect();
            waiting.insert(module, (bases.len(), ordering.len()));
            for base in bases {
                consumers.entry(base).or_default().push((module, true));
            }
            for base in ordering {
                consumers.entry(base).or_default().push((module, false));
            }
        }
        let mut ready: BTreeSet<&ModuleId> = waiting
            .iter()
            .filter(|(_, count)| **count == (0, 0))
            .map(|(module, _)| *module)
            .collect();
        let mut placed = BTreeSet::new();
        let mut order = Vec::with_capacity(modules.len());
        loop {
            let module = match ready.pop_first() {
                Some(module) => module,
                // Every waiting module waits for a module on a cycle. Break an ordering
                // edge before a composition edge, because a composition edge orders a base
                // before the call that builds on it.
                None => match waiting
                    .iter()
                    .filter(|(module, _)| !placed.contains(**module))
                    .min_by_key(|(_, count)| count.0 != 0)
                {
                    Some((module, _)) => *module,
                    None => break,
                },
            };
            if !placed.insert(module) {
                continue;
            }
            order.push(module.clone());
            for (consumer, composition) in consumers.get(module).into_iter().flatten() {
                if placed.contains(*consumer) {
                    continue;
                }
                if let Some(count) = waiting.get_mut(consumer) {
                    if *composition {
                        count.0 -= 1;
                    } else {
                        count.1 -= 1;
                    }
                    if *count == (0, 0) {
                        ready.insert(consumer);
                    }
                }
            }
        }
        order
    }

    /// Returns the ordering modules that the latest analysis of `module` names.
    fn ordering_modules<'s>(&'s self, module: &ModuleId) -> impl Iterator<Item = &'s ModuleId> {
        self.analyses()
            .get(module)
            .into_iter()
            .flat_map(|analysis| &analysis.input.ordering_modules)
            .map(|ordering| &ordering.module_id)
    }

    /// Returns the modules whose CSS must precede the CSS of `module`: the ordering
    /// modules of its latest analysis and the base modules of its published
    /// composition edges. The result excludes `module` and lists each module once.
    pub fn order_dependencies(&self, module: &ModuleId) -> BTreeSet<&ModuleId> {
        self.ordering_modules(module)
            .chain(
                self.artifacts()
                    .get(module)
                    .into_iter()
                    .flat_map(|artifact| &artifact.composition)
                    .map(|edge| edge.base.module_id()),
            )
            .filter(|dependency| *dependency != module)
            .collect()
    }

    /// Returns a path of order dependencies from `start` to `module`, or `None` when
    /// `start` does not depend on `module`, directly or transitively.
    ///
    /// The path starts with `start` and ends with the module that depends directly on
    /// `module`; it excludes `module`. When `module` itself depends on `start`, the
    /// path and that dependency form a cycle, so the stylesheet keeps only one of the
    /// orders.
    pub fn ordering_path(&self, start: &ModuleId, module: &ModuleId) -> Option<Vec<ModuleId>> {
        let mut parents: BTreeMap<&ModuleId, &ModuleId> = BTreeMap::new();
        let mut pending = vec![start];
        let mut visited = BTreeSet::from([start]);
        while let Some(current) = pending.pop() {
            for dependency in self.order_dependencies(current) {
                if dependency == module {
                    let mut path = vec![current.clone()];
                    let mut cursor = current;
                    while let Some(parent) = parents.get(cursor) {
                        path.push((*parent).clone());
                        cursor = parent;
                    }
                    path.reverse();
                    return Some(path);
                }
                if visited.insert(dependency) {
                    parents.insert(dependency, current);
                    pending.push(dependency);
                }
            }
        }
        None
    }
}

fn optimize_stylesheet(
    utility_css: &MappedStylesheet,
) -> Result<MappedStylesheet, CompileDiagnostic> {
    let mut optimized = utility_css.clone();
    let mut syntax = CssRule::parse(&utility_css.css)
        .map_err(|offset| CompileDiagnostic::InvalidGeneratedCss { offset })?;
    optimize_rules(&mut syntax);
    optimized.css.clear();
    optimized.mappings.clear();
    for node in syntax {
        let start = optimized.css.len();
        optimized.css.push_str(&node.to_css());
        if let Some(mapping) = utility_css.mappings.iter().find(|mapping| {
            mapping.generated.start < node.range.end && mapping.generated.end > node.range.start
        }) {
            let mut mapping = mapping.clone();
            mapping.generated = start..optimized.css.len();
            mapping.exact = false;
            optimized.mappings.push(mapping);
        }
    }
    // Optimization can merge and move rules, so every notice of the input applies to
    // the whole optimized output.
    optimized.banners = utility_css
        .banners
        .iter()
        .map(|(_, banner)| (0..optimized.css.len(), banner.clone()))
        .collect();
    Ok(optimized)
}

/// Splits `reference` into ordered parts with their owners, notices, and mappings.
///
/// `producers` and `source_modules` identify the owners of each part. With
/// `layering`, the template of the reference render, the parts receive their own
/// cascade sublayers.
///
/// # Errors
///
/// Returns an error if the reference CSS cannot be split, or if `layering` is given and
/// [`layer_fragments`] rejects the template.
fn stylesheet_parts(
    reference: &MappedStylesheet,
    producers: &BTreeMap<ModuleId, ModuleArtifactKey>,
    source_modules: &BTreeMap<FileId, ModuleId>,
    layering: Option<&CssOutputTemplate>,
) -> Result<Vec<StylesheetPart>, CompileDiagnostic> {
    let mut sequences = BTreeMap::new();
    let mappings = IntervalIndex::new(
        reference
            .mappings
            .iter()
            .map(|mapping| mapping.generated.clone()),
    );
    let segments = IntervalIndex::new(reference.segments.iter().map(|(range, _)| range.clone()));
    let mut fragments: Vec<PlannedFragment> = stylesheet_fragments(&reference.css)
        .map_err(|offset| CompileDiagnostic::InvalidGeneratedCss { offset })?
        .into_iter()
        .map(|fragment| {
            let range = fragment.range;
            let owners: BTreeSet<_> = mappings
                .overlapping(&range)
                .iter()
                .map(|index| &reference.mappings[*index])
                .filter_map(|mapping| source_modules.get(&mapping.source.id()).cloned())
                .filter(|id| producers.contains_key(id))
                .collect();
            let slot = segments
                .overlapping(&range)
                .into_iter()
                .map(|index| reference.segments[index].1)
                .min()
                .unwrap_or_default();
            PlannedFragment {
                css: fragment.css,
                rule: reference.css[range.clone()].into(),
                range,
                wrappers: fragment.wrappers,
                slot,
                owners,
                layered: false,
            }
        })
        .collect();
    if let Some(template) = layering {
        layer_fragments(&mut fragments, template)?;
    }
    let parts = fragments
        .into_iter()
        .map(|fragment| {
            let PlannedFragment {
                css,
                range,
                rule,
                slot,
                owners,
                layered,
                ..
            } = fragment;
            let sequence = sequences.entry((slot, owners.clone())).or_insert(0);
            // The statement that orders part layers has no source.
            let overlapping = if range.is_empty() {
                Vec::new()
            } else {
                mappings.overlapping(&range)
            };
            let mappings = fragment_mappings(
                overlapping
                    .into_iter()
                    .map(|index| &reference.mappings[index]),
                &range,
                &css,
                &rule,
            );
            let banners = stylesheet_banners(&MappedStylesheet {
                banners: reference
                    .banners
                    .iter()
                    .filter(|(used, _)| used.start < range.end && used.end > range.start)
                    .map(|(_, banner)| (0..css.len(), banner.clone()))
                    .collect(),
                css: css.to_string(),
                ..MappedStylesheet::default()
            });
            // Hosts publish each part with its notices, so equal CSS with different
            // notices needs a different key.
            let mut identity = css.to_string();
            for banner in &banners {
                identity.push_str(&banner.len().to_string());
                identity.push(':');
                identity.push_str(banner);
            }
            let part = StylesheetPart {
                banners,
                mappings,
                key: Fingerprint::of(identity),
                css: css.into(),
                producers: owners,
                layered,
                slot,
                sequence: *sequence,
            };
            *sequence += 1;
            part
        })
        .collect();
    Ok(parts)
}

/// Returns `mappings` of the reference render clipped to the rule at `range` and moved
/// to the position of the rule in the fragment `css`.
///
/// A layered rule with important declarations appears in `css` as two modified copies
/// instead of its reference text `rule`. Its mappings then cover the whole fragment and
/// are not exact.
fn fragment_mappings<'a>(
    mappings: impl Iterator<Item = &'a StylesheetMapping>,
    range: &Range<usize>,
    css: &str,
    rule: &str,
) -> Vec<StylesheetMapping> {
    let prefix = css.rfind(rule);
    mappings
        .filter_map(|mapping| {
            let start = mapping.generated.start.max(range.start);
            let end = mapping.generated.end.min(range.end);
            if start >= end {
                return None;
            }
            let mut mapped = mapping.clone();
            if let Some(prefix) = prefix {
                if mapped.exact {
                    mapped.original.start += start - mapping.generated.start;
                    mapped.original.end = mapped.original.start + end - start;
                }
                mapped.generated = prefix + start - range.start..prefix + end - range.start;
            } else {
                mapped.exact = false;
                mapped.generated = 0..css.len();
            }
            Some(mapped)
        })
        .collect()
}

/// Finds source mappings and owners for a CSS fragment.
/// Sorted starts and stored maximum ends let a query skip ranges that cannot match.
/// This avoids scanning every source range for each fragment.
struct IntervalIndex {
    /// CSS byte ranges are sorted by start and paired with their original input
    /// indices. Each range includes its start and excludes its end.
    ranges: Vec<(Range<usize>, usize)>,
    /// Each entry records the largest end offset up to that position. A query can use
    /// binary search to skip earlier ranges even when ranges overlap or contain one
    /// another.
    maximum_ends: Vec<usize>,
}

impl IntervalIndex {
    /// Builds an index from byte ranges in the same CSS buffer. Input order is
    /// arbitrary. The index keeps each range's original position so callers can find
    /// its source data.
    fn new(ranges: impl Iterator<Item = Range<usize>>) -> Self {
        let mut ranges: Vec<_> = ranges
            .enumerate()
            .map(|(index, range)| (range, index))
            .collect();
        ranges.sort_by_key(|(range, _)| range.start);
        let mut maximum = 0;
        let maximum_ends = ranges
            .iter()
            .map(|(range, _)| {
                maximum = maximum.max(range.end);
                maximum
            })
            .collect();
        Self {
            ranges,
            maximum_ends,
        }
    }

    /// Returns input indices for ranges that start before `query.end` and end after
    /// `query.start`. Results follow input order. `query` must be a nonempty CSS byte
    /// range.
    fn overlapping(&self, query: &Range<usize>) -> Vec<usize> {
        let start = self.maximum_ends.partition_point(|end| *end <= query.start);
        let end = self
            .ranges
            .partition_point(|(range, _)| range.start < query.end);
        let mut indices: Vec<_> = self.ranges[start.min(end)..end]
            .iter()
            .filter(|(range, _)| range.end > query.start)
            .map(|(_, index)| *index)
            .collect();
        indices.sort_unstable();
        indices
    }
}

/// Collects identifier tokens from generated CSS.
///
/// Matching is done on parsed CSS tokens rather than raw text so that a class name
/// appearing inside a string, a comment, or an escape sequence cannot be mistaken for
/// the generated identifier; locations themselves come from compiler metadata, never
/// from this scan.
fn rule_identifiers(css: &str) -> BTreeSet<LeanStr> {
    fn visit(parser: &mut Parser<'_>, names: &mut BTreeSet<LeanStr>) {
        while let Ok(token) = parser.next() {
            match token {
                Token::Ident(name) => {
                    names.insert(name.to_lean_str());
                }
                Token::CurlyBracketBlock
                | Token::SquareBracketBlock
                | Token::ParenthesisBlock
                | Token::Function(_) => {
                    let _ = parser.parse_nested_block(|nested| {
                        visit(nested, names);
                        Ok::<_, ParseError<()>>(())
                    });
                }
                _ => {}
            }
        }
    }

    let mut names = BTreeSet::new();
    visit(&mut Parser::new(css), &mut names);
    names
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use stillwind_compiler::{CompilerOptions, Identifiers};
    use stillwind_css::CssBanner;
    use stillwind_design_system::{DesignSystemOptions, DesignSystemSnapshot};
    use stillwind_diagnostics::CompileError;
    use stillwind_ir::{ScriptLanguage, ScriptModuleKind, SourceAnalyzer};
    use stillwind_js_oxc::OxcSourceAnalyzer;
    use stillwind_source::{CssSourceName, FileId, SourceFile, SourceRegistry};

    use super::*;
    use crate::SessionMode;

    #[test]
    fn partitions_keep_only_the_notices_required_by_their_ranges() {
        let mut reference = MappedStylesheet {
            css: ".a{}.b{}".into(),
            ..MappedStylesheet::default()
        };
        reference.banners = vec![
            (0..4, CssBanner::new("/*! A */").unwrap()),
            (4..8, CssBanner::new("/*! B */").unwrap()),
        ];
        let parts = stylesheet_parts(&reference, &BTreeMap::new(), &BTreeMap::new(), None).unwrap();
        assert_eq!(parts.len(), 2);
        assert!(parts[0].banners.iter().any(|text| text == "/*! A */"));
        assert!(!parts[0].banners.iter().any(|text| text == "/*! B */"));
        assert!(parts[1].banners.iter().any(|text| text == "/*! B */"));
        assert!(!parts[1].banners.iter().any(|text| text == "/*! A */"));
    }

    /// Selects the published producers of `session` without claiming the graph is complete.
    fn observed_selection(session: &ProjectSession) -> StylesheetSelection {
        StylesheetSelection {
            part_layers: false,
            modules: session.artifacts().keys().cloned().collect(),
            coverage: StylesheetCoverage::Observed,
        }
    }

    #[test]
    fn retained_watch_output_cannot_be_reported_as_current_coverage() {
        let snapshot = DesignSystemSnapshot::from_source(
            &SourceFile::new(
                FileId(0),
                None,
                None,
                "@utility red{color:red}@stillwind-slot utilities;",
            )
            .unwrap(),
            CssSourceName::from("test.css"),
            DesignSystemOptions::default(),
        )
        .unwrap();
        let mut session = ProjectSession::new(
            snapshot,
            &SourceRegistry::default(),
            SessionMode::Watch,
            CompilerOptions::default(),
            Identifiers::default(),
        );
        for utility in ["'red'", "unknown"] {
            let source = SourceFile::new(
                FileId(1),
                None,
                None,
                format!("import {{style}} from 'stillwind/react'; const x=style({utility});"),
            )
            .unwrap();
            let analysis = OxcSourceAnalyzer.finalize(
                OxcSourceAnalyzer.scan(
                    Arc::new(source),
                    ModuleId::from("test.tsx"),
                    ScriptLanguage::Tsx,
                    ScriptModuleKind::Unambiguous,
                ),
                None,
            );
            session.update_module(analysis);
        }
        assert!(session.css().unwrap().stylesheet.css.contains("color:red"));
        assert!(matches!(
            session.plan_stylesheet(observed_selection(&session), StylesheetPlacement::Document),
            Err(StylesheetPlanError::StaleModules(_))
        ));
    }

    #[test]
    fn interval_lookup_preserves_input_order_for_overlapping_and_unordered_ranges() {
        let ranges = [20..25, 0..100, 7..10, 5..9, 30..35];
        let index = IntervalIndex::new(ranges.iter().cloned());
        for query in [0..5, 6..8, 9..20, 21..22, 100..101] {
            let expected: Vec<_> = ranges
                .iter()
                .enumerate()
                .filter(|(_, range)| range.start < query.end && range.end > query.start)
                .map(|(index, _)| index)
                .collect();
            assert_eq!(index.overlapping(&query), expected);
        }
    }

    #[test]
    fn explicit_selection_excludes_observed_but_unselected_producers() {
        let snapshot = DesignSystemSnapshot::from_source(
            &SourceFile::new(
                FileId(0),
                None,
                None,
                "body{margin:0}@utility red{color:red}@utility blue{color:blue}@stillwind-slot utilities;"
            ).unwrap(),
            CssSourceName::from("test.css"),
            DesignSystemOptions::default(),
        ).unwrap();
        let mut session = ProjectSession::new(
            snapshot,
            &SourceRegistry::default(),
            SessionMode::Build,
            CompilerOptions::default(),
            Identifiers::default(),
        );
        for (index, name) in ["red", "blue"].iter().enumerate() {
            let source = SourceFile::new(
                FileId(u32::try_from(index).unwrap() + 1),
                None,
                None,
                format!("import {{style}} from 'stillwind/react'; export const x=style('{name}');"),
            )
            .unwrap();
            let analysis = OxcSourceAnalyzer.finalize(
                OxcSourceAnalyzer.scan(
                    Arc::new(source),
                    ModuleId::from(format!("{name}.tsx").as_str()),
                    ScriptLanguage::Tsx,
                    ScriptModuleKind::Unambiguous,
                ),
                None,
            );
            assert_eq!(
                session.update_module(analysis).diagnostics,
                [] as [CompileError; 0]
            );
        }
        let observed = session
            .plan_stylesheet(observed_selection(&session), StylesheetPlacement::Document)
            .unwrap();
        assert_eq!(observed.coverage, StylesheetCoverage::Observed);
        assert!(observed.css.contains("color:red") && observed.css.contains("color:blue"));
        let selection = StylesheetSelection {
            part_layers: false,
            modules: [ModuleId::from("red.tsx")].into(),
            coverage: StylesheetCoverage::Complete {
                target: ("route/index".to_owned()).into(),
                revision: ("graph-2".to_owned()).into(),
            },
        };
        let carrier = session
            .plan_stylesheet(selection.clone(), StylesheetPlacement::Carrier)
            .unwrap();
        assert!(carrier.css.contains("color:red"));
        assert!(!carrier.css.contains("color:blue") && !carrier.css.contains("body"));
        assert_eq!(carrier.producers.len(), 1);
        let document = session
            .plan_stylesheet(selection.clone(), StylesheetPlacement::Document)
            .unwrap();
        assert!(document.css.contains("body"));
        session.remove_module(&ModuleId::from("red.tsx"));
        assert!(matches!(
            session.plan_stylesheet(selection, StylesheetPlacement::Carrier),
            Err(StylesheetPlanError::MissingModules(_))
        ));
        assert_eq!(observed_selection(&session).modules.len(), 1);
        assert!(matches!(
            session.plan_stylesheet(
                StylesheetSelection {
                    part_layers: false,
                    modules: BTreeSet::new(),
                    coverage: StylesheetCoverage::Complete {
                        target: LeanStr::new(),
                        revision: LeanStr::new()
                    }
                },
                StylesheetPlacement::Document
            ),
            Err(StylesheetPlanError::MissingCoverageIdentity)
        ));
    }
}
