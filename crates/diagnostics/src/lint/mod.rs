//! Lint rules, diagnostic contents, and source-located findings.
//!
//! Construct a [`LintFinding`] from a [`LintDiagnostic`] and a source span. Producers
//! detect findings, and reporters apply the configured severity and suppression.
//!
//! Modules:
//!
//! - [`config`] defines named rules, setting variants, and severity lookup.
//! - [`diagnostic`] defines detected causes and their message templates.
//! - [`finding`] attaches source labels, notes, and actions to a detected cause.
//! - [`suppression`] parses `swlint-*` comments and filters findings by their primary
//!   spans.

mod config;
mod diagnostic;
mod finding;
mod suppression;

pub use config::{
    ArbitrarySpacingConfig, ArbitrarySpacingOverride, CanonicalUtilitiesConfig,
    CanonicalUtilitiesOverride, ConflictingUtilitiesConfig, ConflictingUtilitiesOverride,
    DefinitionScope, ImportantConfig, ImportantOverride, LintCategory, LintConfig, LintKind,
    LintOverrides, LintPreset, LintSettings, LintSeverity, LintSurface, LogicalPropertiesConfig,
    LogicalPropertiesOverride, MarkerUseConfig, MarkerUseOverride, RestrictedDeclarationRule,
    RestrictedDeclarationsConfig, RestrictedDeclarationsOverride, RestrictedLengthUnitRule,
    RestrictedLengthUnitsConfig, RestrictedLengthUnitsOverride, RestrictedThemeTokensConfig,
    RestrictedThemeTokensOverride, RestrictedUtilitiesConfig, RestrictedUtilitiesOverride,
    RestrictedUtilityRule, VariantDirectiveConfig, VariantDirectiveOverride,
};
pub use diagnostic::{
    ConflictSide, LintDiagnostic, MarkerUseErrorKind, RuleGroupInputErrorKind, StyleInputErrorKind,
};
pub use finding::LintFinding;
pub use suppression::{
    LintDirective, LintDirectiveKind, LintDirectiveRules, filter_lint_findings,
    finish_lint_findings, lint_directives_in_comments,
};

pub(crate) use suppression::suppressing_directive;
