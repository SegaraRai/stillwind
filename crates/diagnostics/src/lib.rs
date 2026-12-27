//! Typed compilation errors, lint findings, and source highlights.
//!
//! Construct a [`CompileError`] from a [`CompileDiagnostic`], or a [`LintFinding`] from
//! a [`LintDiagnostic`] and a source span. Causes own their message templates.
//! [`LintKind`] identifies a named lint rule, and [`LintSettings`] stores the rule
//! configuration. Both wrappers keep ordered labels and notes, and a compilation error
//! may also carry an opaque display source name. The first label is the primary
//! location and controls lint suppression. The frontend, IR validation, and compiler
//! passes detect problems; this crate only describes them.
//!
//! ## Error and lint boundary
//!
//! Each macro call lowers one to one into a runtime form, and invalid input also has a
//! defined runtime meaning. A compilation error means that no artifact can be produced:
//!
//! - the compiler cannot read the source, such as after a parse, source-map, or
//!   projection failure;
//! - the compiler cannot choose a runtime form, such as when checker facts are missing,
//!   a macro is used outside a supported position, or frameworks conflict;
//! - a constraint outside the one-to-one lowering fails, such as a composition cycle,
//!   CSS ordering, a generated-name collision, or a missing required slot;
//! - the environment or configuration is invalid.
//!
//! A lint finding never changes output. Input lints report contributions that lower as
//! empty and conditions that lower as false, such as unknown or invalid utilities,
//! variants, entries, and options. Policy lints report valid output that violates
//! project rules. Severity and suppression change only reporting.
//!
//! Source coordinates belong to [`stillwind_source`].
//!
//! Modules:
//!
//! - [`compilation`] defines fatal causes and their reporting codes.
//! - [`label`] defines shared source highlights.
//! - [`lint`] defines lint causes, rule settings, and suppression.
//! - [`report`] resolves source-bound diagnostic batches for hosts.

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented
    )
)]

mod compilation;
mod label;
mod lint;
mod report;

pub use compilation::{
    CheckerFactsSubject, CompileDiagnostic, CompileError, CompileErrorClass, CompileErrorCode,
    SourceFailureContext,
};
pub use label::{DiagnosticInfo, FixAction, Label, LabelScope, Labels, SourceEdit, SourceRange};
pub use lint::{
    ArbitrarySpacingConfig, ArbitrarySpacingOverride, CanonicalUtilitiesConfig,
    CanonicalUtilitiesOverride, ConflictSide, ConflictingUtilitiesConfig,
    ConflictingUtilitiesOverride, DefinitionScope, ImportantConfig, ImportantOverride,
    LintCategory, LintConfig, LintDiagnostic, LintDirective, LintDirectiveKind, LintDirectiveRules,
    LintFinding, LintKind, LintOverrides, LintPreset, LintSettings, LintSeverity, LintSurface,
    LogicalPropertiesConfig, LogicalPropertiesOverride, MarkerUseConfig, MarkerUseErrorKind,
    MarkerUseOverride, RestrictedDeclarationRule, RestrictedDeclarationsConfig,
    RestrictedDeclarationsOverride, RestrictedLengthUnitRule, RestrictedLengthUnitsConfig,
    RestrictedLengthUnitsOverride, RestrictedThemeTokensConfig, RestrictedThemeTokensOverride,
    RestrictedUtilitiesConfig, RestrictedUtilitiesOverride, RestrictedUtilityRule,
    RuleGroupInputErrorKind, StyleInputErrorKind, VariantDirectiveConfig, VariantDirectiveOverride,
    filter_lint_findings, finish_lint_findings, lint_directives_in_comments,
};
pub use report::{
    AggregateError, DiagnosticBatch, DiagnosticCause, DiagnosticSeverity, LocatedDiagnostic,
    LocatedLabel, ReportError, Reporter, ResolvedAction, ResolvedDiagnostic, ResolvedEdit,
    ResolvedLabel, ResolvedLocation,
};
