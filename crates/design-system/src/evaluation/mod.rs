//! Candidate evaluation: turning authored spellings into declarations and selectors
//! with only the definitions that a snapshot holds.
//!
//! Entry points borrow the immutable [`crate::ThemeIndex`]. The theme owns effective
//! token lookup and parsed utility programs, which its clones and snapshots share.
//!
//! Modules:
//!
//! - [`context`] records direct selections for one evaluation.
//! - [`programs`] prepares utility syntax and declaration branches.
//! - [`stillwind`] reads the selected registry.
//! - [`suggestions`] proposes spellings for unknown utility, variant, and theme token
//!   names.
//! - [`utilities`] matches a utility and expands its body.
//! - [`values`] resolves typed value domains and placeholders.
//! - [`variants`] produces selector applications and their order.

mod context;
mod programs;
mod stillwind;
mod suggestions;
mod utilities;
mod values;
mod variants;

pub use stillwind::{
    stillwind_declaration_formats, stillwind_definitions, stillwind_omit_token_prefixes,
    stillwind_property_definitions, stillwind_theme_order, stillwind_utility_token_prefixes,
};
pub use suggestions::suggested_theme_token;
pub use utilities::{
    InvalidPropertyValue, InvalidValueReason, NestedUtilityAtRule, NestedUtilityRule,
    OverriddenUtility, ResolvedUtility, ResolvedUtilityTarget, UntypedVariable,
    UtilityArbitraryUse, UtilityDeclaration, UtilityDiagnosticData, UtilityFailure,
    UtilityFailureReason, UtilityOrder, UtilityPropertySort, UtilityResolutionError,
    UtilityTokenUse, VariableMismatch, VariableTypeSource, apply_candidates,
    check_candidate_variants, dynamic_named_spelling, important_css, overridden_utility,
    resolve_utility, utility_family, utility_value_range,
};
pub use values::{
    NumericDomain, NumericKind, ThemeValueMismatch, functional_domain_shapes, named_domain_values,
    placeholder_namespaces, theme_value_mismatch, unresolvable_value_namespaces,
};
pub use variants::{
    ConditionContext, DocumentTargetFailure, MarkerUse, RedundantVariant, ResolvedVariant,
    UnsatisfiableVariants, VariantApplication, VariantContext, VariantDeclaration,
    VariantDiagnosticData, VariantFailure, VariantFailureReason, VariantMediaValue,
    VariantObstacle, VariantRedundancy, VariantSequenceOrder, VariantValueSource,
    compare_variant_sequences, compound_variant_inner, document_scoped_selector, document_target,
    exact_variant_definition_resolves, is_tailwind_relationship_candidate, marker_use,
    redundant_variants, repeated_subject_selector, resolve_variant, resolve_variant_with_usage,
    unsatisfiable_variants, variant_alternatives,
};

pub(crate) use programs::UtilityPrograms;
pub(crate) use utilities::AppliedSorts;
pub(crate) use values::{color_fallback, default_domain_value, unescaped_wildcards};

#[cfg(test)]
mod tests;
