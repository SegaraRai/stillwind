//! Candidate previews share utility resolution and CSS emission with module
//! compilation.

use std::cell::RefCell;
use std::rc::Rc;

use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::normalize_scopes;
use stillwind_design_system::{
    DesignSystemRevision, UtilityFailure, UtilityResolutionError, VariantContext,
    stillwind_property_definitions,
};
use stillwind_diagnostics::CompileDiagnostic;
use stillwind_semantic::DeclarationKey;
use stillwind_source::ModuleId;
use stillwind_syntax::{Candidate, parse_candidate};

use super::{DesignSystemQuery, QueryContext};
use crate::compiler::{
    CompiledUtility, RuleBoundaries, emit_utility_rules, lower_conditionals, preview_resource_urls,
    resolve_utility_targets, rewrite_generated_css,
};
use crate::identifiers::{ClassContext, DEFAULT_HASH_LENGTH, IdentifierContext, PreviewNames};
use crate::{CssContribution, GeneratedRule, GeneratorSet, IdentifierMode, ModuleCssArtifact};

/// Reason a candidate query produced no usable preview.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CandidateFailure {
    /// The candidate or one of its variants does not resolve. The field explains why
    /// and locates the failing part of the candidate.
    Unresolved(UtilityFailure),
    /// The candidate resolves, but its preview CSS cannot be rendered. Identifier
    /// generation and rule splitting can fail.
    Rendering(CompileDiagnostic),
    /// The candidate resolves, but a declaration of its preview CSS has an `--if()`
    /// that the configured `useCssIf` mode cannot lower. The preview leaves the
    /// declaration out.
    Conditional {
        /// Property name of the declaration.
        property: LeanStr,
        /// Why the function cannot be lowered.
        detail: LeanStr,
    },
}

/// Everything one candidate produces for an editor.
///
/// Use `failures` as the validity check. The rules are a candidate preview, without
/// the document's theme and property-support closure.
#[derive(Clone, Debug)]
pub struct CandidateResolution {
    /// Snapshot revision this answer was computed from; compare before reusing it.
    pub revision: DesignSystemRevision,
    /// The parsed candidate, `None` when the text is not candidate syntax at all.
    pub parsed: Option<Candidate>,
    /// Rendered rules for the candidate, keyed by their own serialization.
    pub generated_rules: Vec<GeneratedRule>,
    /// Registered property names textually present in the preview. This is a lexical
    /// hint, not the renderer's activation, dependency, and group closure.
    pub required_properties: Vec<LeanStr>,
    /// Theme tokens the rendered CSS references.
    pub referenced_tokens: Vec<LeanStr>,
    /// Custom-property names that the utility definitions select for the declarations of
    /// the candidate, including unresolved runtime references, before inline values
    /// replace them. A name can occur more than once.
    pub selected_tokens: Vec<LeanStr>,
    /// Resolution and rendering failures, in detection order. Empty means that the
    /// candidate is valid.
    pub failures: Vec<CandidateFailure>,
}

/// Rendered CSS for a candidate that resolves.
#[derive(Clone, Debug)]
pub struct CandidateHover {
    /// The candidate that was asked about, as the caller spelled it.
    pub candidate: LeanStr,
    /// Concatenated rules for the candidate.
    pub css: LeanStr,
    /// Snapshot revision the CSS was rendered from.
    pub revision: DesignSystemRevision,
}

impl DesignSystemQuery {
    /// Resolves one candidate, including its variant prefix, into rendered rules.
    ///
    /// The preview uses the compiler's own emitter and a class name derived from the
    /// candidate text alone, so the declarations a caller sees are the declarations the
    /// candidate would contribute, independent of any module. A candidate whose
    /// variants do not all resolve is reported as unresolved rather than previewed
    /// partially. Failures describe the candidate text and carry no source location.
    ///
    /// # Errors
    ///
    /// Returns a malformed requirement from a matching utility definition.
    pub fn resolve_candidate(
        &self,
        candidate: &str,
    ) -> Result<CandidateResolution, UtilityResolutionError> {
        self.context
            .resolve_with_selector::<0>(candidate, None, true)
    }

    /// CSS for a candidate that resolves, `None` otherwise.
    ///
    /// Failures are not part of a hover result: an unresolved candidate
    /// has no CSS to show.
    ///
    /// # Errors
    ///
    /// Returns a malformed requirement from a matching utility definition.
    pub fn hover_candidate(
        &self,
        candidate: &str,
    ) -> Result<Option<CandidateHover>, UtilityResolutionError> {
        let result = self
            .context
            .resolve_with_selector::<0>(candidate, Some("&"), false)?;
        Ok(result.failures.is_empty().then(|| CandidateHover {
            candidate: candidate.into(),
            css: result
                .generated_rules
                .iter()
                .map(GeneratedRule::to_css)
                .collect(),
            revision: result.revision,
        }))
    }

    /// Returns the closest spelling of `candidate` that resolves when `candidate` fails
    /// by a likely typo. Returns `None` for a valid candidate and when no spelling is
    /// close enough.
    ///
    /// # Errors
    ///
    /// Returns a malformed requirement from a matching utility definition.
    pub fn suggest_candidate(
        &self,
        candidate: &str,
    ) -> Result<Option<LeanString>, UtilityResolutionError> {
        let theme = self.context.design_system.theme();
        Ok(self
            .resolve_candidate(candidate)?
            .failures
            .iter()
            .find_map(|failure| match failure {
                CandidateFailure::Unresolved(failure) => {
                    failure.suggested_candidate(candidate, theme)
                }
                _ => None,
            }))
    }
}

impl QueryContext {
    /// Lowers runtime conditionals in balanced declaration CSS using the configured
    /// mode and fresh display names, then restores authored URLs. `css` must already
    /// use the intended subject and prefix spelling. A declaration whose condition
    /// cannot be lowered, or a failure to name a helper, returns `None` without partial
    /// output. This operation does not validate arbitrary CSS or add document support
    /// rules.
    pub(super) fn preview_declarations(&self, css: &str) -> Option<LeanStr> {
        let css = normalize_scopes(css).css;
        lower_conditionals(&css, self.options.use_css_if, &candidate_identifiers(true))
            .ok()
            .filter(|lowered| lowered.skipped.is_empty())
            .map(|lowered| LeanStr::from(preview_resource_urls(lowered.css, &self.design_system)))
    }

    /// Rewrites contributions in place with merge barriers shared by this `candidate`.
    /// When `preview` is true, runtime conditionals are also lowered using this query's
    /// configured mode. `identifiers` supplies names consistently across the
    /// contributions. Failed contributions are cleared and their errors returned.
    /// Successful contributions remain even if another fails. A declaration that
    /// lowering leaves out is returned as a failure, and its contribution keeps the
    /// other declarations.
    fn finalize_rules(
        &self,
        candidate: &str,
        contributions: &mut [CssContribution],
        identifiers: &IdentifierContext,
        preview: bool,
    ) -> Vec<CandidateFailure> {
        let mut boundaries = RuleBoundaries::new(
            format_args!("preview\0{candidate}").to_lean_string(),
            identifiers,
        );
        let mut failures = Vec::new();
        for contribution in contributions {
            let css = boundaries.render(&contribution.css).and_then(|css| {
                if !preview {
                    return Ok(css);
                }
                let lowered = lower_conditionals(&css, self.options.use_css_if, identifiers)?;
                failures.extend(lowered.skipped.into_iter().map(|skipped| {
                    CandidateFailure::Conditional {
                        property: skipped.property,
                        detail: skipped.detail.into(),
                    }
                }));
                Ok(lowered.css)
            });
            match css {
                Ok(css) => {
                    contribution.css = css.into();
                }
                Err(error) => {
                    contribution.css = LeanStr::new();
                    failures.push(CandidateFailure::Rendering(error));
                }
            }
        }
        failures
    }

    /// Resolves `candidate` and renders it under `preview_selector`, or its generated
    /// class when no selector is supplied. `include_referenced_tokens` enables token
    /// collection. `FLAGS` passes emission flags to [`emit_utility_rules`].
    ///
    /// # Errors
    ///
    /// Returns a malformed requirement from a matching utility definition.
    pub(super) fn resolve_with_selector<const FLAGS: u8>(
        &self,
        candidate: &str,
        preview_selector: Option<&str>,
        include_referenced_tokens: bool,
    ) -> Result<CandidateResolution, UtilityResolutionError> {
        let selector =
            preview_selector.map_or_else(|| candidate_selector(candidate), LeanString::from);
        let selector = selector.as_str();
        let parsed = parse_candidate(candidate);
        let theme = self.design_system.theme();
        let targets = resolve_utility_targets(candidate, theme, VariantContext::Element)?;
        let mut contributions = Vec::new();
        let mut selected_tokens = Vec::new();
        let mut failures = match targets {
            Ok(targets) => {
                selected_tokens.extend(
                    targets
                        .iter()
                        .flat_map(CompiledUtility::selected_tokens)
                        .cloned(),
                );
                let identifiers = candidate_identifiers(preview_selector.is_some());
                let emission = emit_utility_rules::<FLAGS>(
                    &mut contributions,
                    selector,
                    &targets,
                    theme,
                    &identifiers,
                );
                let mut failures = self.finalize_rules(
                    candidate,
                    &mut contributions,
                    &identifiers,
                    preview_selector.is_some(),
                );
                if let Err(error) = emission {
                    failures.push(CandidateFailure::Rendering(error));
                }
                failures
            }
            Err(failure) => vec![CandidateFailure::Unresolved(failure)],
        };
        let css: LeanString = contributions.iter().map(|part| part.css.as_str()).collect();
        let referenced_tokens = if include_referenced_tokens {
            theme
                .values_required_by(&css, false, &[])
                .iter()
                .map(|token| token.name.value.clone())
                .collect()
        } else {
            Vec::new()
        };
        let properties = theme
            .properties()
            .iter()
            .chain(stillwind_property_definitions(theme));
        let required_properties = properties
            .filter(|property| {
                css.contains(property.name.as_str())
                    || contributions
                        .iter()
                        .any(|part| part.required_properties.contains(&property.name))
            })
            .map(|property| property.name.clone())
            .collect();
        for contribution in &mut contributions {
            contribution.css = rewrite_generated_css(&contribution.css, theme, &self.options);
            if preview_selector.is_some() {
                contribution.css = (preview_resource_urls(
                    std::mem::take(&mut contribution.css).into(),
                    &self.design_system,
                ))
                .into();
            }
            for name in &mut contribution.required_properties {
                *name = self.options.rewrite_generated(name);
            }
        }
        let generated_rules = match ModuleCssArtifact::from_contributions(&contributions) {
            Ok(artifact) => artifact.rules,
            Err(offset) => {
                failures.push(CandidateFailure::Rendering(
                    CompileDiagnostic::InvalidGeneratedCss { offset },
                ));
                Vec::new()
            }
        };
        Ok(CandidateResolution {
            revision: self.design_system.revision(),
            parsed,
            generated_rules,
            required_properties,
            referenced_tokens,
            selected_tokens,
            failures,
        })
    }
}

fn candidate_selector(candidate: &str) -> LeanString {
    IdentifierContext::new(
        GeneratorSet::default(),
        IdentifierMode::Release,
        DEFAULT_HASH_LENGTH,
    )
    .class_name(&ClassContext {
        module: ModuleId::from(""),
        namespace: (LeanString::new()).into(),
        key: DeclarationKey::default(),
        branch: format_args!("{candidate}\0").to_lean_str(),
    })
    .map_or_default(|name| name.selector())
}

/// Starts an independent context with default release naming and the default hash
/// length. A true `preview` adds fresh readable names for helpers; it does not select a
/// CSS subject.
pub(super) fn candidate_identifiers(preview: bool) -> IdentifierContext {
    let identifiers = IdentifierContext::new(
        GeneratorSet::default(),
        IdentifierMode::Release,
        DEFAULT_HASH_LENGTH,
    );
    if preview {
        identifiers.with_preview_names(Rc::new(RefCell::new(PreviewNames::default())))
    } else {
        identifiers
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use stillwind_design_system::{DesignSystemOptions, DesignSystemSnapshot};
    use stillwind_ir::{ScriptLanguage, ScriptModuleKind, SourceAnalyzer};
    use stillwind_js_oxc::OxcSourceAnalyzer;
    use stillwind_source::{CssSourceName, FileId, ReplaceText, SourceFile};
    use stillwind_test_support::css_source;

    use super::super::CandidateContext;
    use super::*;
    use crate::{CompilerOptions, CompletionInput, Identifiers, ModuleCompiler};

    /// A query resolves the same declarations a real compilation emits for the same
    /// candidate, pins the snapshot revision, and classifies unresolved candidates.
    #[test]
    fn queries_share_resolved_custom_definitions_and_pin_revisions() {
        let theme = css_source(FileId(1), "@utility brand { color: red; }").unwrap();
        let snapshot = DesignSystemSnapshot::from_source(
            &theme,
            CssSourceName::from("test.css"),
            DesignSystemOptions::default(),
        )
        .unwrap();
        let query = DesignSystemQuery::new(snapshot.clone(), CompilerOptions::default());
        let resolved = query.resolve_candidate("hover:brand").unwrap();
        assert_eq!(resolved.failures, []);
        assert_eq!(resolved.revision, snapshot.revision());
        let source = SourceFile::new(
            FileId(2),
            None,
            None,
            "import { style } from 'stillwind/react'; const x = style('hover:brand');",
        )
        .unwrap();
        let analysis = SourceAnalyzer::finalize(
            &OxcSourceAnalyzer,
            SourceAnalyzer::scan(
                &OxcSourceAnalyzer,
                Arc::new(source),
                ModuleId::from("test.tsx"),
                ScriptLanguage::Tsx,
                ScriptModuleKind::Unambiguous,
            ),
            None,
        );
        let compiled = ModuleCompiler::new(snapshot.clone(), CompilerOptions::default())
            .compile(&analysis, &Identifiers::default());
        // Queries use their own synthetic producer. Compare declarations, not identities.
        assert_eq!(resolved.generated_rules.len(), compiled.css.rules.len());
        for (queried, generated) in resolved.generated_rules.iter().zip(&compiled.css.rules) {
            assert_eq!(queried.syntax().prelude, generated.syntax().prelude);
            let declarations = |body: &Option<LeanStr>| {
                body.as_ref()
                    .unwrap()
                    .split_once('{')
                    .unwrap()
                    .1
                    .to_lean_string()
            };
            assert_eq!(
                declarations(&queried.syntax().body),
                declarations(&generated.syntax().body)
            );
        }
        assert!(
            query
                .hover_candidate("brand")
                .unwrap()
                .unwrap()
                .css
                .replace_char(' ', "")
                .contains("color:red")
        );
        assert!(query.hover_candidate("missing:brand").unwrap().is_none());
        assert!(query.hover_candidate("[&:focus]").unwrap().is_none());
        assert_ne!(
            query
                .resolve_candidate("this-does-not-exist")
                .unwrap()
                .failures,
            []
        );
        for (candidate, unknown) in [("hover:[", false), ("不存在", true)] {
            let failures = query.resolve_candidate(candidate).unwrap().failures;
            assert!(
                matches!(
                    &failures[..],
                    [CandidateFailure::Unresolved(failure)] if failure.reason.is_unknown() == unknown
                ),
                "{candidate}: {failures:?}"
            );
        }
        assert_eq!(
            query.suggest_candidate("brnad").unwrap().as_deref(),
            Some("brand")
        );
        assert_eq!(query.suggest_candidate("brand").unwrap(), None);
        assert!(
            query
                .complete_candidate(CompletionInput {
                    prefix: "br".into(),
                    context: CandidateContext::Utility,
                    snippets: false,
                    markers: false,
                    limit: None,
                })
                .unwrap()
                .iter()
                .any(|item| item.label == "brand")
        );
    }

    /// An empty utility body leaves the candidate unresolved rather than emitting an
    /// empty rule.
    #[test]
    fn an_empty_utility_is_unresolved_and_produces_no_rules() {
        let theme = css_source(FileId(1), "@utility empty {}").unwrap();
        let snapshot = DesignSystemSnapshot::from_source(
            &theme,
            CssSourceName::from("test.css"),
            DesignSystemOptions::default(),
        )
        .unwrap();
        let query = DesignSystemQuery::new(snapshot, CompilerOptions::default());
        let result = query.resolve_candidate("empty").unwrap();
        assert_ne!(result.failures, []);
        assert_eq!(result.generated_rules, [] as [GeneratedRule; 0]);
    }
}
