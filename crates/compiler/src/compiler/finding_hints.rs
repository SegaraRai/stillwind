//! Suggestions that need the design system, added to findings that other passes
//! report without one.
//!
//! The script analyzer reports an invalid `style()` object key without knowing the
//! variants, and utility resolution reports an unknown utility without its canonical
//! spelling, such as `text-ellipsis` for the Tailwind CSS v3 name `overflow-ellipsis`.
//! This pass fills the suggestion of such a finding when the data names one, and
//! leaves it empty otherwise.

use lean_string::{LeanStr, ToLeanStr};

use stillwind_design_system::{ThemeIndex, resolve_variant};
use stillwind_diagnostics::{LintDiagnostic, LintFinding};
use stillwind_syntax::parse_variant_prefix;

use crate::DesignSystemQuery;

/// Fills the suggestions of `findings` in place. A finding that already has a
/// suggestion keeps it.
pub(super) fn add_finding_hints(
    findings: &mut [LintFinding],
    query: &DesignSystemQuery,
    theme: &ThemeIndex,
) {
    for finding in findings {
        match &mut finding.diagnostic {
            LintDiagnostic::InvalidStyleKey {
                key,
                suggestion: suggestion @ None,
            } => *suggestion = variant_key(key, theme),
            LintDiagnostic::UnknownUtility {
                utility,
                suggestion: suggestion @ None,
                ..
            } => {
                *suggestion = query
                    .canonical_candidate(utility)
                    .ok()
                    .flatten()
                    .filter(|canonical| canonical != utility);
            }
            _ => {}
        }
    }
}

/// Returns `key` with a final `:` when that spelling is a variant prefix whose
/// variants all resolve, such as `hover:` for the key `hover`.
fn variant_key(key: &str, theme: &ThemeIndex) -> Option<LeanStr> {
    if key.is_empty() || key == "style" || key.ends_with(':') {
        return None;
    }
    let prefix = format_args!("{key}:").to_lean_str();
    let variants = parse_variant_prefix(&prefix)?;
    variants
        .iter()
        .all(|variant| resolve_variant(variant, theme).is_ok())
        .then_some(prefix)
}
