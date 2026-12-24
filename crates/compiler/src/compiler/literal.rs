//! Utility literal resolution into canonical class inputs and CSS contributions.
//!
//! [`LiteralContribution::resolve`] omits unresolved candidates and reports lint
//! findings while applying semantic wrappers to resolved utilities.

use std::fmt::Write as _;

use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_design_system::{
    DefinitionOrigin, MarkerUse, ThemeIndex, UtilityFailure, UtilityFailureReason,
    VariantApplication, VariantContext, is_tailwind_relationship_candidate, marker_use,
    repeated_subject_selector, resolve_variant, unsatisfiable_variants, utility_value_range,
};
use stillwind_diagnostics::{
    CompileDiagnostic, CompileError, LintDiagnostic, LintFinding, LintKind, LintSettings,
    MarkerUseErrorKind,
};
use stillwind_source::{ReplaceText, Span, Spanned};
use stillwind_syntax::{Utility, Variant, parse_candidate};

use super::conditionals::{UnsupportedCondition, check_candidate, check_declarations};
use super::lexer::lex_utilities;
use super::style_variants::{StyleVariantPlan, expand_candidate};
use super::utilities::{
    CompiledUtility, clamped_value, invalid_property_value_finding, marker_use_finding,
    resolve_utility_targets, unresolved_lint_kind, unresolved_utility_finding, written_span,
};
use super::variants::{document_scoped_selector, unmatched_host_selector};

/// Rules and class names collected before they are assigned to a class unit.
///
/// [`Self::canonical`] contributes to the class hash assembled by
/// [`ClassUnits`](super::class_units::ClassUnits). Separate lists keep compatibility
/// and asset markers apart from rules. Transition uses keep their CSS context until the
/// owning unit chooses whether to write tokens directly or through slots.
#[derive(Default)]
pub(super) struct LiteralContribution {
    /// Hash fragment for rule-bearing candidates and their wrappers, in source order.
    pub(super) canonical: LeanString,
    /// Utilities to emit as this leaf's rule.
    pub(super) utilities: Vec<CompiledUtility>,
    /// Compatibility markers, emitted instead of a rule.
    pub(super) markers: Vec<LeanStr>,
    /// Names with no rule of their own, such as asset markers.
    pub(super) plain: Vec<LeanStr>,
    /// Transition uses with their tokens, CSS contexts, and names, in encounter order.
    pub(super) view_transitions: Vec<TransitionContribution>,
}

impl LiteralContribution {
    /// Appends the canonical input, utilities, and transition uses from `other` when
    /// it contains rules. Their order is preserved.
    ///
    /// Marker and plain class names are discarded. The caller must extract any names it
    /// needs before passing `other` to this function.
    pub(super) fn append_rules(&mut self, other: Self) {
        if !other.utilities.is_empty() || !other.view_transitions.is_empty() {
            self.canonical.push_str(&other.canonical);
            self.utilities.extend(other.utilities);
            self.view_transitions.extend(other.view_transitions);
        }
    }

    /// Lowers one utility literal into its canonical input, resolved utilities, and
    /// classes.
    ///
    /// A candidate that names a marker class adds the class as written when it has no
    /// variants, and it still contributes the utilities that it resolves to. Variants
    /// of `plan`, including ref conditions, prevent the class, and `invalid-marker-use`
    /// reports a candidate that cannot add its class whether or not it resolves. Any
    /// other unresolved candidate is omitted from class output and canonical input;
    /// enabled lint rules report it. A resolved candidate whose own variants would
    /// apply to the document is reported without changing its output, because the host
    /// decides that policy's severity. A candidate with a malformed capture of a
    /// CSS-registered runtime condition or a malformed `--if()` function is omitted as
    /// an invalid utility. That includes an `--if()` function in the declarations of
    /// the utility definition. With `use_css_if` false, a runtime condition that the
    /// fallback strategy cannot represent omits its candidate and reports
    /// `runtime-condition-requires-css-if`. A malformed utility requirement in the
    /// design system appends a fatal diagnostic, and callers must discard the
    /// compilation if diagnostics are present.
    pub(super) fn resolve(
        value: &Spanned<LeanStr>,
        plan: &StyleVariantPlan,
        theme: &ThemeIndex,
        lint_settings: &LintSettings,
        use_css_if: bool,
        diagnostics: &mut Vec<CompileError>,
        lint_findings: &mut Vec<LintFinding>,
    ) -> LiteralContribution {
        let mut contribution = LiteralContribution::default();
        let mut decoded_offset = 0;
        for utility in lex_utilities(value, diagnostics) {
            let start = value.value[decoded_offset..]
                .find(utility.value.raw.as_str())
                .map_or(decoded_offset, |offset| decoded_offset + offset);
            decoded_offset = start + utility.value.raw.len();
            let source_span = Span::new(
                value.span.file,
                value.span.start.0 + u32::try_from(start).unwrap_or_default(),
                value.span.start.0 + u32::try_from(decoded_offset).unwrap_or_default(),
            );
            let full = if plan.prefix.is_empty() {
                utility.value.raw.clone()
            } else {
                ToLeanStr::to_lean_str(&format_args!("{}{}", plan.prefix, utility.value.raw))
            };
            // The plan's prefix has no alternatives, because the wrappers were expanded
            // into one plan for each sequence, so every expansion starts with it.
            let alternatives = match expand_candidate(&full, theme) {
                Ok(alternatives) => alternatives,
                Err(failure) => {
                    report_unresolved(
                        &full,
                        utility.value.raw.len(),
                        &failure,
                        utility.span,
                        theme,
                        lint_settings,
                        lint_findings,
                    );
                    continue;
                }
            };
            let expanded = alternatives.len() != 1 || alternatives[0] != full;
            // One failing alternative omits the utilities of the whole candidate, as one
            // failing variant does, so they are collected before they are added. A
            // marker candidate fails to resolve as a utility but still adds its marker.
            let mut pending = LiteralContribution::default();
            let mut failed = false;
            let mut candidate = CandidateResolution {
                plan,
                theme,
                lint_settings,
                use_css_if,
                span: utility.span,
                diagnostics,
                lint_findings,
            };
            for alternative in alternatives {
                let raw = alternative.to_lean_str();
                let written = raw[plan.prefix.len()..].to_lean_str();
                let Some(mut resolved) = candidate.resolve(&raw, &written, &mut contribution)
                else {
                    failed = true;
                    continue;
                };
                let spans = if expanded {
                    vec![source_span; variant_count(&written)]
                } else {
                    variant_spans(&written, source_span)
                };
                pending.add_resolved(plan, &written, &mut resolved, source_span, &spans, theme);
            }
            if !failed {
                contribution.canonical.push_str(&pending.canonical);
                contribution.utilities.append(&mut pending.utilities);
            }
        }
        contribution
    }
}

/// The settings and outputs for resolving the expanded candidates of one utility token.
struct CandidateResolution<'a> {
    plan: &'a StyleVariantPlan,
    theme: &'a ThemeIndex,
    lint_settings: &'a LintSettings,
    use_css_if: bool,
    /// The source span of the token, which findings use.
    span: Span,
    diagnostics: &'a mut Vec<CompileError>,
    lint_findings: &'a mut Vec<LintFinding>,
}

impl CandidateResolution<'_> {
    /// Resolves the expanded candidate `raw`, which is the plan's prefix followed by
    /// `written`, and adds its marker class to `contribution`.
    ///
    /// Returns the resolved targets. Returns [`None`] when the candidate is omitted,
    /// after it reports the reason as a finding or a diagnostic.
    fn resolve(
        &mut self,
        raw: &LeanStr,
        written: &LeanStr,
        contribution: &mut LiteralContribution,
    ) -> Option<Vec<CompiledUtility>> {
        let (theme, span) = (self.theme, self.span);
        if omit(
            runtime_condition_lint(raw, written, theme, self.use_css_if),
            span,
            self.lint_settings,
            self.lint_findings,
        ) {
            return None;
        }
        contribution
            .markers
            .extend(added_marker(raw, theme, self.plan));
        self.lint_findings.extend(candidate_lints(
            raw,
            written.len(),
            span,
            theme,
            self.plan,
            self.lint_settings,
        ));
        match resolve_utility_targets(raw, theme, VariantContext::Element) {
            Ok(Ok(resolved)) => {
                if omit(
                    definition_condition_lint(written, &resolved, self.use_css_if),
                    span,
                    self.lint_settings,
                    self.lint_findings,
                ) {
                    return None;
                }
                self.lint_findings.extend(variant_selector_lints(
                    written,
                    theme,
                    self.lint_settings,
                    span,
                    0,
                ));
                self.lint_findings.extend(resolved_candidate_lints(
                    raw,
                    written.len(),
                    &resolved,
                    theme,
                    self.lint_settings,
                    span,
                ));
                Some(resolved)
            }
            // `marker_use_finding` in `candidate_lints` reports a candidate that names a
            // marker.
            Ok(Err(failure)) => {
                if !matches!(failure.reason, UtilityFailureReason::Marker { .. }) {
                    report_unresolved(
                        raw,
                        written.len(),
                        &failure,
                        span,
                        theme,
                        self.lint_settings,
                        self.lint_findings,
                    );
                }
                None
            }
            Err(error) => {
                self.diagnostics.push(CompileError::new(
                    CompileDiagnostic::MalformedUtilityRequirement {
                        utility: error.name,
                        offset: error.source.offset,
                    },
                    span,
                ));
                None
            }
        }
    }
}

impl LiteralContribution {
    /// Adds the targets that the candidate `written` resolved to under `plan`. Each
    /// target gets `source_span` and `variant_spans`, and `plan` is applied to it.
    /// The candidate's canonical spelling is appended to the canonical input.
    fn add_resolved(
        &mut self,
        plan: &StyleVariantPlan,
        written: &str,
        resolved: &mut Vec<CompiledUtility>,
        source_span: Span,
        variant_spans: &[Span],
        theme: &ThemeIndex,
    ) {
        let _ = write!(self.canonical, "{}{written}\0", plan.canonical);
        for utility in resolved.iter_mut() {
            utility.diagnostic_data.span = Some(source_span);
            utility.diagnostic_data.variant_spans = variant_spans.to_vec();
            plan.apply(utility, theme);
        }
        self.utilities.append(resolved);
    }
}

/// Reports the unresolved candidate `raw` when `lint_settings` enables the rule of
/// `failure`. The parameters have the meanings that [`unresolved_utility_finding`]
/// describes.
fn report_unresolved(
    raw: &str,
    written_len: usize,
    failure: &UtilityFailure,
    span: Span,
    theme: &ThemeIndex,
    lint_settings: &LintSettings,
    lint_findings: &mut Vec<LintFinding>,
) {
    if lint_settings.enabled_for_detection(unresolved_lint_kind(failure)) {
        lint_findings.push(unresolved_utility_finding(
            raw,
            written_len,
            failure,
            span,
            theme,
        ));
    }
}

/// Returns the findings of `prefer-typed-relationships` and `invalid-marker-use` for
/// the candidate `raw`. `raw`, `written_len`, and `span` have the meanings that
/// [`unresolved_utility_finding`] describes. Rules that `lint_settings` disables are
/// not checked.
fn candidate_lints(
    raw: &LeanStr,
    written_len: usize,
    span: Span,
    theme: &ThemeIndex,
    plan: &StyleVariantPlan,
    lint_settings: &LintSettings,
) -> Vec<LintFinding> {
    let mut findings = Vec::new();
    if lint_settings.enabled_for_detection(LintKind::PreferTypedRelationships)
        && is_tailwind_relationship_candidate(raw, theme)
    {
        findings.push(LintFinding::new(
            LintDiagnostic::TailwindRelationshipUtility {
                utility: raw.clone(),
            },
            span,
        ));
    }
    if lint_settings.enabled_for_detection(LintKind::InvalidMarkerUse) {
        findings.extend(marker_use_finding(
            raw,
            written_len,
            span,
            theme,
            plan.has_refs.then_some(MarkerUseErrorKind::Conditional),
        ));
    }
    findings
}

/// Returns the marker class that the candidate `raw` adds to the element, or `None`
/// when it names no marker class, cannot add it, or `plan` applies ref conditions.
fn added_marker(raw: &str, theme: &ThemeIndex, plan: &StyleVariantPlan) -> Option<LeanStr> {
    match marker_use(raw, theme)? {
        MarkerUse::Class(class) | MarkerUse::Optional(class) if !plan.has_refs => {
            Some(class.as_str().into())
        }
        _ => None,
    }
}

/// A transition token with its CSS application context and name supply.
pub(super) struct TransitionContribution {
    /// Inclusive UTF-8 byte start of the original use receiver in this module, used to
    /// retain slot names when other call inputs are omitted from an isolated preview.
    pub(super) source_offset: u32,
    /// Canonical generated token, escaped when serialized into CSS.
    pub(super) token: LeanStr,
    /// Escaped static participant name.
    pub(super) name: Option<LeanStr>,
    /// Custom property that holds a dynamic name controlled by a CSS variant.
    /// Requires `plan` and a runtime value for this property from the same use.
    pub(super) dynamic_name_property: Option<LeanStr>,
    /// CSS application context; absence permits a base token to be emitted literally.
    pub(super) plan: Option<StyleVariantPlan>,
}

/// Returns the enabled findings for variant selectors of the candidate `raw`.
///
/// The first `unchecked` variants are not checked; a document-level style passes the
/// variants up to the one that selects its element. An unparsable candidate returns no
/// findings. See [`variant_list_lints`] for the reported rules.
pub(super) fn variant_selector_lints(
    raw: &str,
    theme: &ThemeIndex,
    lint_settings: &LintSettings,
    span: Span,
    unchecked: usize,
) -> Vec<LintFinding> {
    let Some(candidate) = parse_candidate(raw) else {
        return Vec::new();
    };
    // Escaped source text has no byte-for-byte mapping to `raw`; its variants share
    // `span`.
    let spans = if span.len() == u32::try_from(raw.len()).ok() {
        variant_spans(raw, span)
    } else {
        vec![span; candidate.variants.len()]
    };
    let mut findings = variant_list_lints(
        &candidate.variants[unchecked.min(candidate.variants.len())..],
        &spans[unchecked.min(spans.len())..],
        theme,
        lint_settings,
    );
    findings.extend(host_selector_lint(
        &candidate.variants,
        &spans,
        theme,
        lint_settings,
    ));
    findings
}

/// Returns the enabled findings for the selectors of `variants`, each written at the
/// span with the same index in `spans`.
///
/// Each rule reports at most one finding at the span of the responsible variant: a
/// selector that does not depend on the styled element, and a selector that uses `&`
/// more than once in one complex selector.
pub(super) fn variant_list_lints(
    variants: &[Variant],
    spans: &[Span],
    theme: &ThemeIndex,
    lint_settings: &LintSettings,
) -> Vec<LintFinding> {
    let mut findings = Vec::new();
    if lint_settings.enabled_for_detection(LintKind::DocumentScopedSelector)
        && let Some((diagnostic, span)) = variants
            .iter()
            .zip(spans)
            .find_map(|(variant, span)| Some((document_scoped_selector(variant, theme)?, *span)))
    {
        findings.push(LintFinding::new(diagnostic, span));
    }
    if lint_settings.enabled_for_detection(LintKind::RepeatedNestingSelector)
        && let Some((selector, span)) = variants
            .iter()
            .zip(spans)
            .find_map(|(variant, span)| Some((repeated_subject_selector(variant, theme)?, *span)))
    {
        findings.push(LintFinding::new(
            LintDiagnostic::RepeatedNestingSelector {
                selector: selector.into(),
            },
            span,
        ));
    }
    findings
}

/// Returns the `unmatched-host-selector` finding for the complete stack `variants`, at
/// the last of `spans`.
pub(super) fn host_selector_lint(
    variants: &[Variant],
    spans: &[Span],
    theme: &ThemeIndex,
    lint_settings: &LintSettings,
) -> Option<LintFinding> {
    if !lint_settings.enabled_for_detection(LintKind::UnmatchedHostSelector) {
        return None;
    }
    let selector = unmatched_host_selector(variants, theme)?;
    Some(LintFinding::new(
        LintDiagnostic::UnmatchedHostSelector { selector },
        *spans.last()?,
    ))
}

/// Returns whether lint checks the declarations of definitions from `origin`: always
/// for the user's own definitions, and for packages and plugins that `lint_settings`
/// selects.
fn checks_definitions(lint_settings: &LintSettings, origin: &DefinitionOrigin) -> bool {
    match origin {
        DefinitionOrigin::Own => true,
        DefinitionOrigin::Library { package } => {
            lint_settings.check_libraries().includes(package.as_deref())
        }
        DefinitionOrigin::Plugin { name } => lint_settings.check_plugins().includes(Some(name)),
    }
}

/// Returns the enabled findings for the resolved candidate `raw`, whose last `written`
/// bytes the author wrote at `span`.
///
/// `incompatible-property-value` reports a value that its property rejects. A value
/// that a definition declares is reported only when the definition is the user's own,
/// or when `lint_settings` selects its package or plugin. `unsatisfiable-variants`
/// reports variants whose combined condition never holds, at the range from the first
/// to the last contradicting variant. `clamped-value` reports the first literal value
/// that browsers clamp, and `incompatible-property-value` reports a negative filter
/// amount, at the value of the utility. `resolved` holds every rule of the candidate.
pub(super) fn resolved_candidate_lints(
    raw: &str,
    written: usize,
    resolved: &[CompiledUtility],
    theme: &ThemeIndex,
    lint_settings: &LintSettings,
    span: Span,
) -> Vec<LintFinding> {
    let mut findings = Vec::new();
    if lint_settings.enabled_for_detection(LintKind::IncompatiblePropertyValue)
        && let Some(value) = resolved
            .first()
            .and_then(|first| first.diagnostic_data.invalid_value.as_ref())
        && value
            .origin
            .as_ref()
            .is_none_or(|origin| checks_definitions(lint_settings, origin))
    {
        findings.push(invalid_property_value_finding(raw, written, value, span));
    }
    if lint_settings.enabled_for_detection(LintKind::UnsatisfiableVariants)
        && let Some(candidate) = parse_candidate(raw)
        && let Some(found) = unsatisfiable_variants(&candidate, theme)
    {
        let [first, second] = found.conditions;
        findings.push(LintFinding::new(
            LintDiagnostic::UnsatisfiableVariants {
                variants: raw.get(found.range.clone()).unwrap_or(raw).to_lean_str(),
                first,
                second,
                branches: u32::try_from(found.branches).unwrap_or(u32::MAX),
            },
            written_span(raw.len(), written, &found.range, span),
        ));
    }
    if [LintKind::ClampedValue, LintKind::IncompatiblePropertyValue]
        .into_iter()
        .any(|kind| lint_settings.enabled_for_detection(kind))
    {
        let declarations = resolved.iter().flat_map(|utility| {
            std::iter::once(utility.declaration.as_str())
                .chain(utility.nested.iter().map(|rule| rule.declaration.as_str()))
        });
        let utility = raw.get(raw.len().saturating_sub(written)..).unwrap_or(raw);
        if let Some(diagnostic) = clamped_value(declarations, utility)
            && lint_settings.enabled_for_detection(diagnostic.kind())
        {
            let span = utility_value_range(raw)
                .map_or(span, |range| written_span(raw.len(), written, &range, span));
            findings.push(LintFinding::new(diagnostic, span));
        }
    }
    findings
}

fn variant_count(raw: &str) -> usize {
    parse_candidate(raw).map_or(0, |candidate| candidate.variants.len())
}

fn variant_spans(raw: &str, source_span: Span) -> Vec<Span> {
    let Some(candidate) = parse_candidate(raw) else {
        return Vec::new();
    };
    let mut offset = source_span.start.0;
    candidate
        .variants
        .iter()
        .map(|variant| {
            let end = offset + u32::try_from(variant.raw.len()).unwrap_or_default();
            let span = Span::new(source_span.file, offset, end);
            offset = end + 1;
            span
        })
        .collect()
}

/// Returns the lint for a runtime condition that omits the candidate `raw`.
///
/// `utility` is the authored spelling reported by the lint. An invalid `--if()`
/// function selects `invalid-utility`. With `use_css_if` false, a condition that the
/// fallback strategy cannot represent selects `runtime-condition-requires-css-if`.
/// Returns `None` when the candidate can be lowered or does not parse. A conditional
/// variant with a malformed capture does not resolve, so utility resolution reports it.
pub(super) fn runtime_condition_lint(
    raw: &str,
    utility: &str,
    theme: &ThemeIndex,
    use_css_if: bool,
) -> Option<LintDiagnostic> {
    let candidate = parse_candidate(raw)?;
    let value = match &candidate.utility {
        Utility::Named { name, .. } => name
            .find('[')
            .and_then(|start| name[start + 1..].strip_suffix(']'))
            .map(|value| value.replace_char('_', " ")),
        Utility::ArbitraryProperty { value, .. } => Some(value.to_lean_string()),
    };
    let conditions = candidate
        .variants
        .iter()
        .filter_map(|variant| match resolve_variant(variant, theme).ok() {
            Some(VariantApplication::Conditional(condition)) => Some(condition),
            _ => None,
        })
        .collect::<Vec<_>>();
    check_candidate(
        value.as_deref(),
        conditions.iter().map(LeanStr::as_str),
        use_css_if,
    )
    .err()
    .map(|failure| condition_lint(utility, failure))
}

/// Returns the lint for a runtime condition that the definitions of the candidate
/// `utility` write and that omits the candidate.
///
/// `resolved` contains the rules of the candidate, including their nested conditional
/// rules. Returns `None` when [`super::conditionals::lower`] can lower every
/// declaration of those rules.
pub(super) fn definition_condition_lint(
    utility: &str,
    resolved: &[CompiledUtility],
    use_css_if: bool,
) -> Option<LintDiagnostic> {
    resolved
        .iter()
        .flat_map(|rule| {
            std::iter::once(&rule.declaration)
                .chain(rule.nested.iter().map(|nested| &nested.declaration))
        })
        .find_map(|declaration| check_declarations(declaration, use_css_if).err())
        .map(|failure| condition_lint(utility, failure))
}

/// Returns whether `diagnostic` omits the candidate at `span`, and reports it when
/// `lint_settings` enables its rule.
pub(super) fn omit(
    diagnostic: Option<LintDiagnostic>,
    span: Span,
    lint_settings: &LintSettings,
    lint_findings: &mut Vec<LintFinding>,
) -> bool {
    let Some(diagnostic) = diagnostic else {
        return false;
    };
    if lint_settings.enabled_for_detection(diagnostic.kind()) {
        lint_findings.push(LintFinding::new(diagnostic, span));
    }
    true
}

/// Returns the lint that reports `failure` for the candidate `utility`.
///
/// A malformed function or too many functions select `invalid-utility`. A condition
/// that requires native lowering selects `runtime-condition-requires-css-if`.
fn condition_lint(utility: &str, failure: UnsupportedCondition) -> LintDiagnostic {
    match failure {
        UnsupportedCondition::Syntax => LintDiagnostic::InvalidUtility {
            utility: utility.to_lean_str(),
            detail: "an `--if()` function requires a condition and two values".into(),
        },
        UnsupportedCondition::TooMany(detail) => LintDiagnostic::InvalidUtility {
            utility: utility.to_lean_str(),
            detail: detail.into(),
        },
        UnsupportedCondition::RequiresNative(detail) => {
            LintDiagnostic::RuntimeConditionRequiresCssIf {
                utility: utility.to_lean_str(),
                detail: detail.to_lean_str(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use stillwind_diagnostics::{DefinitionScope, LintSettings};

    use super::*;

    #[test]
    fn definitions_are_checked_by_origin_and_scope() {
        let mut settings = LintSettings::default();
        let library = |package: Option<&str>| DefinitionOrigin::Library {
            package: package.map(Into::into),
        };
        let plugin = DefinitionOrigin::Plugin {
            name: "brand".into(),
        };
        assert!(checks_definitions(&settings, &DefinitionOrigin::Own));
        assert!(!checks_definitions(&settings, &library(Some("stillwind"))));
        assert!(!checks_definitions(&settings, &plugin));

        settings.set_check_libraries(DefinitionScope::Matching(vec!["@acme/*".into()]));
        settings.set_check_plugins(DefinitionScope::All);
        assert!(checks_definitions(&settings, &library(Some("@acme/ui"))));
        assert!(!checks_definitions(&settings, &library(Some("stillwind"))));
        assert!(!checks_definitions(&settings, &library(None)));
        assert!(checks_definitions(&settings, &plugin));
    }
}
