//! Pass order for one module.
//!
//! The pipeline clones the IR, orders style calls by composition topology, allocates a
//! symbol for every declaration, then runs one [`CallEmitter`] per call in that order.
//! Exported or referenced motion definitions are prepended to the emitted utility CSS.
//! Source edits and helper imports are planned last, and prefix rewriting happens after
//! all generated text exists. Successful calls retain direct contribution records;
//! local composition checks run after emission, and hosts later resolve imported bases.
//! Rewriting applies to synthetic fragments while authored expression text and its
//! original source mappings remain unchanged.
//!
//! Failure is all-or-nothing: once any diagnostic exists, the transforms, classes,
//! symbols, and CSS are cleared, so a caller never receives a plan that describes half
//! a compilation.

use std::collections::{BTreeMap, BTreeSet};

use lean_string::{LeanStr, LeanString, ToLeanString};

use stillwind_design_system::DesignSystemSnapshot;
use stillwind_diagnostics::{
    CompileDiagnostic, CompileError, LintFinding, LintSurface, finish_lint_findings,
};
use stillwind_ir::{
    IncompatibleComposition, ModuleAnalysis, RecipeCall, StoredVariantDefinition, StyleCall,
    composition_dependencies, ordered_style_calls, validate_composition,
};
use stillwind_semantic::{AssetKind, IdentityId};
use stillwind_source::{BytePos, ModuleId, SourceFile, Span};

use super::conditionals::{lower, report_skipped_conditionals};
use super::css_call::{CssOutput, css_call_text, minify_css_call_text};
use super::definitions::{emit_keyframes_definition, emit_view_transition_definition};
use super::dynamic::{dynamic_candidates, module_candidates};
use super::emission::{
    CLASS_KEY, CallEmitter, CallEmitterInputs, KEYFRAMES_KEY, VIEW_TRANSITION_CLASS_KEY,
};
use super::finding_hints::add_finding_hints;
use super::fragment::{render_recipe_value, render_style_call};
use super::media::media_query;
use super::output::CompileResult;
use super::source_locations::{
    LocatedContributions, call_location, declare_location, with_location_attribute,
};
use super::style_variants::StyleVariantPlan;
use super::symbols::{DefinitionKind, named_identity, ref_identity};
use super::symbols::{
    detached_symbol, generated_ref_marker_symbol, generated_ref_symbol, generated_symbol,
    named_declaration, ref_marker_name,
};
use super::{Compiler, CssContribution};
use crate::compiler::rewrite_generated_css;
use crate::editor_lint::detect;
use crate::generated::{code, js_string};
use crate::identifiers::{IdentifierContext, IdentifierMode};
use crate::options::validate_lint_settings;
use crate::runtime::{RuntimeBindings, RuntimeHelper, encode_projected_edits};
use crate::transforms::{ExpressionMapping, SourceTransform};
use crate::{
    CompilerOptions, DesignSystemQuery, GeneratedSymbol, GeneratedSymbolKind, StyleResolver,
    SymbolOrigin, check_style,
};

impl Compiler {
    /// Compiles a module that owns source edits, including its runtime imports.
    pub(crate) fn compile_with_snapshot(
        source: &SourceFile,
        parsed: &ModuleAnalysis,
        snapshot: &DesignSystemSnapshot,
        compiler_options: &CompilerOptions,
        identifiers: &IdentifierContext,
    ) -> CompileResult {
        Self::compile_snapshot(
            source,
            parsed,
            snapshot,
            compiler_options,
            identifiers,
            true,
        )
    }

    /// Compiles a module whose only role is to supply support declarations.
    ///
    /// Support modules are analyzed like any other module, but their transforms are
    /// dropped: they are not compiled into a file anyone applies edits to.
    pub(crate) fn compile_support_with_snapshot(
        source: &SourceFile,
        parsed: &ModuleAnalysis,
        snapshot: &DesignSystemSnapshot,
        compiler_options: &CompilerOptions,
        identifiers: &IdentifierContext,
    ) -> CompileResult {
        Self::compile_snapshot(
            source,
            parsed,
            snapshot,
            compiler_options,
            identifiers,
            false,
        )
    }

    /// Runs the shared pass sequence, returning emitted artifacts and accumulated
    /// findings. `emit_source` selects whether source replacements and helper imports
    /// are retained.
    ///
    /// `parsed.ir` is cloned before ordering, because the call order is a property of
    /// the compilation, not of the frontend's output, and the analysis may be reused.
    /// `snapshot` supplies the immutable utility and variant registry. `identifiers`
    /// shares the naming context and can accumulate rejected names during emission.
    /// Successful output retains direct effects and locally resolved composition
    /// findings. `compiler_options` selects conditional lowering after rule
    /// construction and before generated-prefix rewriting. Lowering errors join the
    /// diagnostics and clear generated CSS, classes, symbols, transforms, and direct
    /// effects transactionally. `source` must be the original editable buffer described
    /// by `parsed`; source expression mappings retain that coordinate space through
    /// prefix and attribute encoding.
    #[allow(clippy::too_many_lines)]
    fn compile_snapshot(
        source: &SourceFile,
        parsed: &ModuleAnalysis,
        snapshot: &DesignSystemSnapshot,
        compiler_options: &CompilerOptions,
        identifiers: &IdentifierContext,
        emit_source: bool,
    ) -> CompileResult {
        let mut runtime_assets = parsed.summary.export_reachable_identities();
        let mut required_definitions = runtime_assets
            .iter()
            .filter(|identity| is_definition_kind(identity.kind()))
            .cloned()
            .collect::<BTreeSet<_>>();
        let mut result = CompileResult {
            dynamic_candidates: dynamic_candidates(
                module_candidates(&parsed.ir).iter().map(LeanStr::as_str),
                snapshot.theme(),
            ),
            composition: composition_dependencies(parsed),
            diagnostics: parsed.diagnostics.clone(),
            lint_findings: parsed.lint_findings.clone(),
            ..CompileResult::default()
        };
        // A linked analysis already reports bases from other modules.
        for finding in IncompatibleComposition::find(&[parsed]).findings(parsed) {
            if !result.lint_findings.contains(&finding) {
                result.lint_findings.push(finding);
            }
        }
        let theme = snapshot.theme();
        let module_id = &parsed.module_id;
        let options = compiler_options;
        result.lint_settings = compiler_options.lint_settings();
        if !result.lint_settings.has_enabled_rules() {
            result.lint_findings.clear();
        }
        if let Err(kind) = validate_lint_settings(&result.lint_settings) {
            result
                .diagnostics
                .push(CompileError::new(kind, source.full_span()));
            finish_lint_findings(
                source,
                LintSurface::Script,
                &parsed.lint_directives,
                &result.lint_settings,
                &mut result.lint_findings,
                false,
            );
            return result;
        }
        let query = DesignSystemQuery::shared(snapshot.clone(), compiler_options.clone());
        result
            .lint_findings
            .extend(detect(source, parsed, &query, theme));
        result
            .diagnostics
            .extend(validate_composition(&[parsed], source.full_span(), false));

        if !result.diagnostics.is_empty() {
            add_finding_hints(&mut result.lint_findings, &query, theme);
            finish_lint_findings(
                source,
                LintSurface::Script,
                &parsed.lint_directives,
                &result.lint_settings,
                &mut result.lint_findings,
                false,
            );
            return result;
        }

        let mut diagnostics = std::mem::take(&mut result.diagnostics);
        let mut utility_css = Vec::new();
        let mut emitted_utility_classes = BTreeSet::new();
        let mut module = parsed.ir.clone();
        module.style_calls = ordered_style_calls(parsed);
        let mut runtime = RuntimeBindings::new(parsed).in_mode(identifiers.mode());
        let mut symbols = std::mem::take(&mut result.symbols);
        symbols.extend(
            module
                .ref_definitions
                .iter()
                .map(|definition| generated_ref_symbol(identifiers, definition))
                .filter_map(|symbol| push_or_report(&mut diagnostics, symbol, source.full_span())),
        );
        symbols.extend(
            module
                .ref_definitions
                .iter()
                .map(|definition| generated_ref_marker_symbol(identifiers, definition))
                .filter_map(|symbol| push_or_report(&mut diagnostics, symbol, source.full_span())),
        );
        symbols.extend(
            module
                .keyframes_declarations
                .iter()
                .map(|definition| {
                    generated_symbol(
                        identifiers,
                        module_id,
                        DefinitionKind::Keyframes,
                        &definition.binding,
                        &definition.key,
                        definition.label.as_ref(),
                    )
                })
                .filter_map(|symbol| push_or_report(&mut diagnostics, symbol, source.full_span())),
        );
        symbols.extend(
            module
                .view_transition_declarations
                .iter()
                .map(|definition| {
                    generated_symbol(
                        identifiers,
                        module_id,
                        DefinitionKind::ViewTransition,
                        &definition.binding,
                        &definition.key,
                        definition.label.as_ref(),
                    )
                })
                .filter_map(|symbol| push_or_report(&mut diagnostics, symbol, source.full_span())),
        );
        let recipe_layers = recipe_layers(&module.recipe_calls, module_id);
        let mut recipe_values = module
            .recipe_calls
            .iter()
            .flat_map(|recipe| recipe.values.iter())
            .collect::<Vec<_>>();
        recipe_values.sort_by_key(|call| call.span.start);
        let mut recipe_values = recipe_values.into_iter().peekable();
        let mut calls = Vec::new();
        for call in &module.style_calls {
            while recipe_values
                .peek()
                .is_some_and(|value| value.span.start < call.span.start)
            {
                if let Some(value) = recipe_values.next() {
                    calls.push((value, true));
                }
            }
            calls.push((call, false));
        }
        calls.extend(recipe_values.map(|value| (value, true)));
        let locations = &options.source_locations;
        let record_locations = identifiers.mode() == IdentifierMode::Development
            && (locations.property.is_some() || locations.attribute.is_some());
        let mut located = Vec::new();
        for (call, recipe) in calls {
            let first_contribution = utility_css.len();
            let emitter_inputs = CallEmitterInputs {
                preview: None,
                conditional_labels: &[],
                source,
                module_id,
                options,
                theme,
                call,
                identifiers,
                diagnostics: &mut diagnostics,
                lint_findings: &mut result.lint_findings,
                utility_css: &mut utility_css,
                symbols: &mut symbols,
                emitted_utility_classes: &mut emitted_utility_classes,
                runtime_assets: &mut runtime_assets,
                required_definitions: &mut required_definitions,
            };
            let Some(mut emission) = (if recipe {
                CallEmitter::run_recipe(emitter_inputs)
            } else {
                CallEmitter::run(emitter_inputs)
            }) else {
                continue;
            };
            if recipe && let Some(layers) = recipe_layers.get(&(call.span.start, call.span.end)) {
                emission.style_effects.layers.clone_from(layers);
            }
            result.style_effects.push(emission.style_effects.clone());
            result.classes.extend(emission.classes.iter().cloned());
            symbols.extend(emission.written_name_symbols.iter().cloned());
            runtime.select_output(call.output);
            let mut replacement = if recipe {
                render_recipe_value(&emission, call.output.spec(), &mut runtime)
            } else {
                render_style_call(&emission, call.output.spec(), &mut runtime)
            };
            if record_locations
                && let Some(location) = call_location(source, module_id, call.span.start)
            {
                if let Some(attribute) = locations.attribute.as_deref()
                    && !recipe
                {
                    replacement = with_location_attribute(replacement, attribute, &location);
                }
                if locations.property.is_some() {
                    located.push(LocatedContributions {
                        range: first_contribution..utility_css.len(),
                        location,
                    });
                }
            }
            if replacement.text.starts_with('{') && is_arrow_body(source.text(), call.span) {
                replacement = code!["(", replacement, ")"];
            }
            result.transforms.push(SourceTransform {
                call_span: call.span,
                replacement: (replacement.text),
                expressions: replacement.mappings,
            });
        }
        for recipe in &module.recipe_calls {
            runtime.select_output(recipe.output);
            let helper = runtime.require(RuntimeHelper::Recipe, recipe.callee_span);
            result.transforms.push(SourceTransform {
                call_span: if recipe.empty {
                    recipe.span
                } else {
                    recipe.callee_span
                },
                replacement: if recipe.empty {
                    format_args!("{helper}()").to_lean_string()
                } else {
                    (helper).into()
                },
                expressions: Vec::new(),
            });
            result
                .transforms
                .extend(
                    recipe
                        .replacements
                        .iter()
                        .map(|replacement| SourceTransform {
                            call_span: replacement.span,
                            replacement: (replacement.replacement.clone()).into(),
                            expressions: Vec::new(),
                        }),
                );
        }
        for forward in &module.forward_calls {
            runtime.select_output(forward.output);
            let helper = runtime.require(
                if forward.style_arrays {
                    RuntimeHelper::ForwardArrays
                } else {
                    RuntimeHelper::Forward
                },
                forward.callee_span,
            );
            result.transforms.push(SourceTransform {
                call_span: forward.callee_span,
                replacement: helper.into(),
                expressions: Vec::new(),
            });
        }
        for media in &module.media_calls {
            let query = media_query(media, theme, &mut result.lint_findings);
            result.transforms.push(SourceTransform {
                call_span: media.span,
                replacement: js_string(&query),
                expressions: Vec::new(),
            });
        }
        for css in &module.css_calls {
            let text = minify_css_call_text(css_call_text(
                module_id,
                css,
                theme,
                options,
                identifiers,
                CssOutput::Template,
                &mut diagnostics,
                &mut result.lint_findings,
            ));
            let replacement = js_string(&text);
            // The text already uses rewritten names. An anchored mapping keeps the final
            // rewrite of synthetic text from applying a second time.
            let expressions = vec![ExpressionMapping {
                start: 0,
                end: replacement.len(),
                original: css.span,
                exact: false,
            }];
            result.transforms.push(SourceTransform {
                call_span: css.span,
                replacement,
                expressions,
            });
        }
        let mut definition_css = Vec::new();
        for animation in &module.keyframes_declarations {
            let mut contribution = CssContribution::default();
            emit_keyframes_definition(
                &mut contribution,
                module_id,
                identifiers,
                animation,
                theme,
                &result.lint_settings,
                &mut diagnostics,
                &mut result.lint_findings,
            );
            let identity = named_identity(
                module_id,
                AssetKind::Keyframes,
                &animation.binding,
                &animation.key,
            );
            if required_definitions.contains(&identity) {
                contribution.defines = Some(identity);
                definition_css.push(contribution);
            }
        }
        for transition in &module.view_transition_declarations {
            let mut contribution = CssContribution::default();
            emit_view_transition_definition(
                &mut contribution,
                module_id,
                identifiers,
                transition,
                theme,
                &result.lint_settings,
                &mut diagnostics,
                &mut result.lint_findings,
            );
            let identity = named_identity(
                module_id,
                AssetKind::ViewTransition,
                &transition.binding,
                &transition.key,
            );
            if required_definitions.contains(&identity) {
                contribution.defines = Some(identity);
                definition_css.push(contribution);
            }
        }
        for contribution in &mut located {
            let shift = definition_css.len();
            contribution.range = contribution.range.start + shift..contribution.range.end + shift;
        }
        definition_css.append(&mut utility_css);
        utility_css = definition_css;
        result.linked_definitions = required_definitions
            .iter()
            .filter(|identity| identity.module_id() != module_id)
            .cloned()
            .collect();
        for ref_definition in module.ref_definitions {
            result.transforms.push(SourceTransform {
                call_span: ref_definition.call_span,
                replacement: if runtime_assets.contains(&ref_identity(&ref_definition)) {
                    match ref_marker_name(identifiers, &ref_definition) {
                        Ok(marker) => ref_value(&marker.javascript_string()),
                        Err(failure) => {
                            diagnostics.push(CompileError::new(failure, ref_definition.call_span));
                            "undefined".to_lean_string()
                        }
                    }
                } else {
                    "undefined".to_lean_string()
                },
                expressions: Vec::new(),
            });
        }
        for animation in module.keyframes_declarations {
            result.transforms.push(SourceTransform {
                call_span: animation.call_span,
                replacement: if runtime_assets.contains(&named_identity(
                    module_id,
                    AssetKind::Keyframes,
                    &animation.binding,
                    &animation.key,
                )) {
                    match identifiers.keyframes_name(&named_declaration(
                        module_id,
                        &animation.binding,
                        &animation.key,
                        animation.label.as_ref(),
                    )) {
                        Ok(name) => {
                            format_args!("{{{KEYFRAMES_KEY}:{}}}", name.javascript_string())
                                .to_lean_string()
                        }
                        Err(failure) => {
                            diagnostics.push(CompileError::new(failure, animation.call_span));
                            "undefined".to_lean_string()
                        }
                    }
                } else {
                    "undefined".to_lean_string()
                },
                expressions: Vec::new(),
            });
        }
        for transition in module.view_transition_declarations {
            result.transforms.push(SourceTransform {
                call_span: transition.call_span,
                replacement: if runtime_assets.contains(&named_identity(
                    module_id,
                    AssetKind::ViewTransition,
                    &transition.binding,
                    &transition.key,
                )) {
                    match identifiers.view_transition_class(&named_declaration(
                        module_id,
                        &transition.binding,
                        &transition.key,
                        transition.label.as_ref(),
                    )) {
                        Ok(class) => format_args!(
                            "{{{VIEW_TRANSITION_CLASS_KEY}:{class}}}",
                            class = class.javascript_string()
                        )
                        .to_lean_string(),
                        Err(failure) => {
                            diagnostics.push(CompileError::new(failure, transition.call_span));
                            "undefined".to_lean_string()
                        }
                    }
                } else {
                    "undefined".to_lean_string()
                },
                expressions: Vec::new(),
            });
        }
        for definition in &module.stored_variants {
            // Validation reports problems in the sequence even when no use exists. The
            // plan itself is discarded, because each use resolves its own wrappers.
            if let Some(variants) = &definition.variants {
                let _ = StyleVariantPlan::resolve(
                    identifiers,
                    variants,
                    theme,
                    &mut diagnostics,
                    &mut result.lint_findings,
                );
            }
            result.transforms.push(SourceTransform {
                call_span: definition.call_span,
                replacement: "undefined".to_lean_string(),
                expressions: Vec::new(),
            });
        }
        dedupe_stored_variant_findings(&module.stored_variants, &mut result.lint_findings);

        result.diagnostics = diagnostics;
        result.symbols = dedupe_name_symbols(symbols);
        if emit_source && result.diagnostics.is_empty() {
            match runtime.plan(parsed, &result.transforms).and_then(|edits| {
                encode_projected_edits(parsed, &mut result.transforms)?;
                Ok(edits)
            }) {
                Ok(edits) => {
                    result.transforms.extend(edits);
                }
                Err(error) => {
                    result.diagnostics.push(error);
                }
            }
        }

        if !emit_source {
            result.transforms.clear();
        }

        if result.diagnostics.is_empty() {
            for contribution in &mut utility_css {
                match lower(&contribution.css, options.use_css_if, identifiers) {
                    Ok(lowered) => {
                        contribution.css = lowered.css.into();
                        report_skipped_conditionals(
                            lowered.skipped,
                            source.full_span(),
                            &result.lint_settings,
                            &mut result.lint_findings,
                        );
                    }
                    Err(kind) => {
                        result
                            .diagnostics
                            .push(CompileError::new(kind, source.full_span()));
                    }
                }
            }
        }
        if result.diagnostics.is_empty() {
            for contribution in &mut utility_css {
                contribution.css = rewrite_generated_css(&contribution.css, theme, options);
                for name in &mut contribution.required_properties {
                    *name = options.rewrite_generated(name);
                }
            }
            // Locations are declared after prefix substitution, which would otherwise
            // rewrite a `--sw-` or `--tw-` part of a configured name or of a module path.
            if let Some(property) = locations.property.as_deref() {
                for call in &located {
                    for contribution in &mut utility_css[call.range.clone()] {
                        if !contribution.keyframes
                            && !contribution.definition
                            && contribution.defines.is_none()
                        {
                            contribution.css =
                                declare_location(&contribution.css, property, &call.location)
                                    .into();
                        }
                    }
                }
            }
            result.module_css = utility_css.iter().map(|part| part.css.as_str()).collect();
            result.contributions = utility_css;
        } else {
            result.css.clear();
            result.classes.clear();
            result.symbols.clear();
            result.transforms.clear();
        }

        // Names that belong to no declaration, such as conditional helpers, are reported
        // after the declaration symbols so a consumer looking for a position finds one.
        // A failed compilation reports nothing, like the cleared symbol list above.
        if result.diagnostics.is_empty() {
            result.symbols.extend(
                identifiers
                    .drain_detached()
                    .iter()
                    .map(|name| detached_symbol(name, SymbolOrigin::Module(module_id.clone()))),
            );
        }
        for transform in &mut result.transforms {
            transform.rewrite_generated(|text| options.rewrite_generated(text));
        }
        for symbol in &mut result.symbols {
            symbol.name = options.rewrite_generated(&symbol.name);
        }

        add_finding_hints(&mut result.lint_findings, &query, theme);
        result
            .source_lint_findings
            .clone_from(&result.lint_findings);
        if !result.diagnostics.is_empty() {
            result.style_effects.clear();
        } else if result.lint_settings.has_enabled_rules() {
            let mut resolver = StyleResolver::new(&result.style_effects);
            let mut findings = Vec::new();
            for effects in &result.style_effects {
                if let Some(style) = resolver.resolve(effects.identity()) {
                    findings.extend(check_style(&style));
                }
            }
            query.explain_conflicts(&mut findings);
            result.lint_findings.extend(findings);
        }
        finish_lint_findings(
            source,
            LintSurface::Script,
            &parsed.lint_directives,
            &result.lint_settings,
            &mut result.lint_findings,
            result.diagnostics.is_empty(),
        );

        result
            .rejected_names
            .extend(identifiers.drain_rejected().into_entries());
        result
    }
}

/// Whether `span` in `text` directly follows `=>`, apart from whitespace.
///
/// An object literal in that position is read as a block, so `() => style("p-4")` must
/// become `() => ({className: "..."})` rather than `() => {className: "..."}`.
fn is_arrow_body(text: &str, span: Span) -> bool {
    text.get(..span.start.0 as usize)
        .is_some_and(|before| before.trim_end().ends_with("=>"))
}

/// Drops repeated records for one written name.
///
/// A declaration's `anchor-name` and `container-name` are written once per projection
/// site, so the same name and identity arrives many times. Class symbols are already
/// allocated once per unit and keep their position; a repeated name symbol keeps its
/// first occurrence, which is the source order of the projection that first used it.
fn dedupe_name_symbols(symbols: Vec<GeneratedSymbol>) -> Vec<GeneratedSymbol> {
    let mut seen = BTreeSet::new();
    symbols
        .into_iter()
        .filter(|symbol| {
            if symbol.kind == GeneratedSymbolKind::Class {
                return true;
            }
            seen.insert((symbol.kind, symbol.name.clone(), symbol.identity.clone()))
        })
        .collect()
}

/// One ref declaration's runtime value: `{ c: "marker-class" }`.
///
/// A declaration is an identity, and every attachment reads that one key, so a ref
/// needs no runtime helper and no projection helper functions. The key is a plain
/// property read, which is what makes `style(ref)` and the projections static.
///
/// `token` is the marker written as a JavaScript string literal. Attachments and
/// projections read `c` directly as their class contribution.
fn ref_value(token: &str) -> LeanString {
    format_args!("{{{CLASS_KEY}:{token}}}").to_lean_string()
}

/// Keeps a named symbol, or reports the generator's failure at `span`.
///
/// A rejected name means the declaration has no generated identifier, so the symbol is
/// dropped; the pipeline clears every artifact once a diagnostic exists, so no consumer
/// sees a partially named module.
fn push_or_report<T>(
    diagnostics: &mut Vec<CompileError>,
    value: Result<T, CompileDiagnostic>,
    span: Span,
) -> Option<T> {
    match value {
        Ok(value) => Some(value),
        Err(failure) => {
            diagnostics.push(CompileError::new(failure, span));
            None
        }
    }
}

/// Keeps the first of equal findings inside a `style.when()` declaration.
///
/// A local use expands the variants of the declaration with their original spans, so
/// the validation of the declaration and each use report the same problem at the same
/// place.
fn dedupe_stored_variant_findings(
    definitions: &[StoredVariantDefinition],
    findings: &mut Vec<LintFinding>,
) {
    let inside = |finding: &LintFinding| {
        let span = finding.info.labels[0].span;
        definitions.iter().any(|definition| {
            let call = definition.call_span;
            call.file == span.file && call.start <= span.start && span.end <= call.end
        })
    };
    let mut seen = Vec::<LintFinding>::new();
    findings.retain(|finding| {
        if !inside(finding) {
            return true;
        }
        if seen.contains(finding) {
            return false;
        }
        seen.push(finding.clone());
        true
    });
}

/// Returns the layers of each overlay value of `recipes`, keyed by the start and end of
/// the value's span. A layer is a base value of the same factory that styles one of the
/// overlay's slots and starts before it, so its CSS comes first. Values without a role
/// have no layers and are no layer.
fn recipe_layers(
    recipes: &[RecipeCall],
    module_id: &ModuleId,
) -> BTreeMap<(BytePos, BytePos), Vec<IdentityId>> {
    let mut layers = BTreeMap::new();
    for recipe in recipes {
        let role = |value: &StyleCall| recipe.roles.iter().find(|role| role.span == value.span);
        for value in &recipe.values {
            let Some(overlay) = role(value).filter(|role| role.overlay) else {
                continue;
            };
            let bases = recipe
                .values
                .iter()
                .filter(|base| {
                    base.span.start < value.span.start
                        && role(base).is_some_and(|role| {
                            !role.overlay
                                && role.slots.iter().any(|slot| overlay.slots.contains(slot))
                        })
                })
                .map(|base| {
                    IdentityId::new(AssetKind::Style, module_id.clone(), base.key.clone(), "")
                })
                .collect::<Vec<_>>();
            if !bases.is_empty() {
                layers.insert((value.span.start, value.span.end), bases);
            }
        }
    }
    layers
}

/// Whether the CSS of one asset kind belongs to this band.
fn is_definition_kind(kind: AssetKind) -> bool {
    matches!(kind, AssetKind::Keyframes | AssetKind::ViewTransition)
}
