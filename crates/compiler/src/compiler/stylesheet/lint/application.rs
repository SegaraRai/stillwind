//! Checks of the candidates of one `@apply` statement.
//!
//! The rule selector of the enclosing style rule is the anchor of each candidate, so
//! candidates resolve in [`VariantContext::Element`]. Candidates are compared only
//! with the other candidates of the same statement.

use std::ops::Range;

use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{
    declaration_ranges, is_important, properties_interfere_in, property_covers, reads_written_value,
};
use stillwind_design_system::VariantContext;
use stillwind_diagnostics::{
    ConflictingUtilitiesConfig, FixAction, Label, LabelScope, LintDiagnostic, LintFinding,
    LintKind, MarkerUseErrorKind, SourceEdit,
};
use stillwind_source::Span;

use super::analysis::Checker;
use crate::candidate_fixes::{WrittenSource, detect as detect_fixes};
use crate::compiler::literal::{resolved_candidate_lints, variant_selector_lints};
use crate::compiler::utilities::{
    CompiledUtility, marker_use_finding, resolve_utility_targets, unresolved_lint_kind,
    unresolved_utility_finding, utility_name,
};
use crate::utility_conflicts::{
    PropertyPairs, adjusts_variable, conflict_notes, conflict_policy, describe_overlaps,
};

/// Checks the `candidates` of one `@apply` statement, which are byte ranges of the
/// checker's source.
///
/// `prefixes` holds the variant prefix of each enclosing `@variant` sequence. Each
/// candidate is resolved alone, as expansion resolves it. The rules that combine
/// conditions, `redundant-variant` and `unsatisfiable-variants`, also check the
/// candidate under each prefix.
pub(super) fn check_application(
    checker: &mut Checker<'_>,
    candidates: &[Range<usize>],
    prefixes: &[LeanString],
) {
    let source = checker.source;
    let theme = checker.theme;
    let settings = checker.settings;
    let mut resolved = Vec::new();
    let collapsed = check_canonical_group(checker, candidates);
    for range in candidates {
        let raw = &source.text()[range.clone()];
        let span = checker.span(range.clone());
        match resolve_utility_targets(raw, theme, VariantContext::Element) {
            Ok(Ok(utilities)) => {
                if checker.enabled(LintKind::InvalidMarkerUse)
                    && let Some(finding) = marker_use_finding(
                        raw,
                        raw.len(),
                        span,
                        theme,
                        Some(MarkerUseErrorKind::Placement),
                    )
                {
                    checker.report(finding);
                }
                checker.report_all(variant_selector_lints(raw, theme, settings, span, 0));
                for prefix in prefixes {
                    let combined = format_args!("{prefix}{raw}").to_lean_string();
                    let utilities = if prefix.is_empty() {
                        Ok(Ok(utilities.clone()))
                    } else {
                        resolve_utility_targets(&combined, theme, VariantContext::Element)
                    };
                    if let Ok(Ok(utilities)) = utilities {
                        checker.report_all(resolved_candidate_lints(
                            &combined,
                            raw.len(),
                            &utilities,
                            theme,
                            settings,
                            span,
                        ));
                    }
                    let part = |part: Range<usize>| {
                        Some(checker.span(range.start + part.start..range.start + part.end))
                    };
                    let edit_range = |span| checker.edit_range(span);
                    let fixes = detect_fixes(
                        raw,
                        prefix,
                        theme,
                        settings,
                        &WrittenSource {
                            span,
                            part: &part,
                            range: &edit_range,
                        },
                    );
                    checker.report_all(fixes);
                }
                resolved.push((range.clone(), utilities));
            }
            Ok(Err(failure)) => {
                if checker.enabled(unresolved_lint_kind(&failure)) {
                    checker.report(unresolved_utility_finding(
                        raw,
                        raw.len(),
                        &failure,
                        span,
                        theme,
                    ));
                }
            }
            // Compilation reports a malformed requirement of the design system.
            Err(_) => {}
        }
        if !collapsed {
            check_canonical(checker, raw, span);
        }
    }
    check_pairs(checker, &resolved);
}

/// Reports `prefer-canonical-utilities` for `raw` at `span` with a fix that writes the
/// canonical spelling.
fn check_canonical(checker: &mut Checker<'_>, raw: &str, span: Span) {
    if !checker.enabled(LintKind::PreferCanonicalUtilities) {
        return;
    }
    let Ok(Some(canonical)) = checker.query.canonical_candidate(raw) else {
        return;
    };
    if canonical == raw {
        return;
    }
    let Some(range) = checker.edit_range(span) else {
        return;
    };
    let mut finding = LintFinding::new(
        LintDiagnostic::NonCanonicalUtility {
            utility: raw.into(),
            replacement: canonical.clone(),
        },
        span,
    );
    finding.actions.push(FixAction {
        title: "Use canonical utility spelling".into(),
        edits: vec![SourceEdit {
            range,
            replacement: canonical,
        }],
    });
    checker.report(finding);
}

/// Reports one finding that replaces all `candidates` of one `@apply` with fewer
/// utilities that produce the same CSS, such as `size-4` for `w-4 h-4`. Returns false,
/// and reports nothing, when the rule is disabled, when there are fewer than two
/// candidates, when the result has as many utilities as the input, or when a separator
/// between candidates is not plain whitespace.
fn check_canonical_group(checker: &mut Checker<'_>, candidates: &[Range<usize>]) -> bool {
    if candidates.len() < 2 || !checker.enabled(LintKind::PreferCanonicalUtilities) {
        return false;
    }
    let Some(first) = candidates.first() else {
        return false;
    };
    let Some(last) = candidates.last() else {
        return false;
    };
    let text = &checker.source.text()[first.start..last.end];
    let values: Vec<_> = candidates
        .iter()
        .map(|range| checker.source.text()[range.clone()].to_lean_str())
        .collect();
    if text
        .split_whitespace()
        .ne(values.iter().map(LeanStr::as_str))
    {
        return false;
    }
    let Ok(canonical) = checker.query.canonical_candidates(&values) else {
        return false;
    };
    if canonical.len() >= values.len() {
        return false;
    }
    let replacement = canonical
        .iter()
        .map(LeanStr::as_str)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lean_str();
    let span = checker.span(first.start..last.end);
    let Some(range) = checker.edit_range(span) else {
        return false;
    };
    let mut finding = LintFinding::new(
        LintDiagnostic::NonCanonicalUtility {
            utility: text.into(),
            replacement: replacement.clone(),
        },
        span,
    );
    finding.actions.push(FixAction {
        title: "Use canonical utility spelling".into(),
        edits: vec![SourceEdit { range, replacement }],
    });
    checker.report(finding);
    true
}

/// Reports `duplicate-utility` and `conflicting-utilities` for each candidate of
/// `resolved` that repeats or competes with an earlier one, with a label at the earlier
/// candidate.
///
/// Candidates compete when rules with the same variants and selector write
/// interfering properties with different values. With `allow-shorthand-overrides`, a
/// shorthand and a property that it covers do not compete. A logical property and a
/// physical property compete only when they set one physical side in one of the
/// configured writing modes. Candidates do not compete when either utility name matches
/// an ignored utility glob, or when the later one in the output only adjusts a custom
/// property that the other one reads.
fn check_pairs(checker: &mut Checker<'_>, resolved: &[(Range<usize>, Vec<CompiledUtility>)]) {
    let duplicate = checker.enabled(LintKind::DuplicateUtility);
    let conflict = checker.enabled(LintKind::ConflictingUtilities);
    if !duplicate && !conflict {
        return;
    }
    let policy = conflict_policy(checker.settings);
    let text = checker.source.text();
    for (index, (range, utilities)) in resolved.iter().enumerate() {
        let raw = &text[range.clone()];
        for (previous_range, previous) in &resolved[..index] {
            let previous_raw = &text[previous_range.clone()];
            let mut notes = Vec::new();
            let diagnostic = if raw == previous_raw {
                if !duplicate {
                    continue;
                }
                LintDiagnostic::DuplicateUtility {
                    utility: raw.to_lean_str(),
                }
            } else {
                let overlaps = if conflict
                    && !policy.ignores_utility(utility_name(raw))
                    && !policy.ignores_utility(utility_name(previous_raw))
                {
                    overlapping_properties(utilities, previous, &policy)
                } else {
                    PropertyPairs::new()
                };
                if overlaps.is_empty() {
                    continue;
                }
                notes = conflict_notes(&overlaps, policy.allow_shorthand_overrides);
                LintDiagnostic::ConflictingUtilities {
                    previous: previous_raw.to_lean_str(),
                    utility: raw.to_lean_str(),
                    properties: describe_overlaps(&overlaps),
                }
            };
            let mut finding = LintFinding::new(diagnostic, checker.span(range.clone()));
            finding.info.labels.push(Label {
                scope: LabelScope::Range,
                span: checker.span(previous_range.clone()),
                message: Some("previous utility".into()),
            });
            finding.info.notes = notes;
            checker
                .query
                .explain_conflicts(std::slice::from_mut(&mut finding));
            checker.report(finding);
        }
    }
}

/// Returns the competing properties of `current` and `previous`, as pairs of the
/// `previous` property and the `current` property.
fn overlapping_properties(
    current: &[CompiledUtility],
    previous: &[CompiledUtility],
    policy: &ConflictingUtilitiesConfig,
) -> PropertyPairs {
    let mut overlaps = PropertyPairs::new();
    for a in current {
        for b in previous.iter().filter(|b| {
            b.selector == a.selector
                && b.variants
                    .iter()
                    .map(|variant| &variant.raw)
                    .eq(a.variants.iter().map(|variant| &variant.raw))
        }) {
            let a_declarations = declarations(&a.declaration);
            let b_declarations = declarations(&b.declaration);
            let (adjuster, target) = if a
                .order
                .compare(&a.candidate, &b.order, &b.candidate)
                .is_gt()
            {
                (&a_declarations, &b_declarations)
            } else {
                (&b_declarations, &a_declarations)
            };
            for (ap, av) in &a_declarations {
                for (bp, bv) in &b_declarations {
                    if !properties_interfere_in(ap, bp, &policy.writing_modes)
                        || ap == bp && av == bv
                        || policy.allow_shorthand_overrides
                            && (property_covers(ap, bp) || property_covers(bp, ap))
                        || reads_written_value(ap, av, bp, bv, |name| {
                            custom_value(&b_declarations, name)
                        })
                        || reads_written_value(bp, bv, ap, av, |name| {
                            custom_value(&a_declarations, name)
                        })
                        || ap == bp
                            && is_important(av) == is_important(bv)
                            && adjusts_variable(
                                ap,
                                adjuster.iter().map(|(property, _)| property.as_str()),
                                target
                                    .iter()
                                    .map(|(property, value)| (property.as_str(), *value)),
                            )
                    {
                        continue;
                    }
                    overlaps.insert((bp.to_lean_str(), ap.to_lean_str()));
                }
            }
        }
    }
    overlaps
}

/// Returns the value that `site` assigns to the custom property `name`.
fn custom_value<'v>(site: &[(LeanString, &'v str)], name: &str) -> Option<&'v str> {
    site.iter()
        .find(|(property, _)| property.as_str() == name)
        .map(|(_, value)| *value)
}

/// Returns the lowercase property and trimmed value, including any `!important`, of
/// each declaration of `css`.
fn declarations(css: &str) -> Vec<(LeanString, &str)> {
    declaration_ranges(css)
        .into_iter()
        .filter_map(|range| {
            let (property, value) = css[range].split_once(':')?;
            Some((property.trim().to_ascii_lowercase().into(), value.trim()))
        })
        .collect()
}
