//! Value domains: the values that an arbitrary `[hint:value]` domain accepts.
//!
//! [`ValueType`] is the set of CSS value definitions that the utility grammar can name
//! in a hint, and [`ValueDomain`] wraps one for the registry. Nothing in this module
//! knows about utilities, variants, or theme namespaces: hints name CSS value
//! productions, and callers supply the property context.
//!
//! Modules:
//!
//! - [`domain`] defines registry domains.
//! - [`grammar`] matches values against the formal value syntax of a property.
//! - [`policy`] inspects properties, units, and media comparisons for caller-defined
//!   policies.
//! - [`properties`] answers property-specific questions from the generated Webref
//!   table.
//! - [`syntax`] holds focused helpers for gradients, `content`, transform functions,
//!   and `var()` detection, where one typed parser is not enough.
//! - [`validation`] checks individual values against CSS productions.
//! - [`webref`] holds W3C Webref property data: formal value syntax and
//!   shorthand-to-longhand relations.
//! - [`writing_modes`] resolves Webref logical groups in selected writing modes.

mod domain;
mod grammar;
mod policy;
mod properties;
mod syntax;
mod validation;
mod webref;
mod writing_modes;

pub use domain::ValueDomain;
pub use policy::{
    arbitrary_value_flags, declaration_is_physical, inspect_css_value, is_length_unit,
    media_has_size_comparison, media_size_comparisons, policy_glob_matches, property_value_domains,
    uniform_physical_longhands,
};
pub use properties::CssProperty;
pub use syntax::value_is_well_formed;
pub use validation::ValueType;
pub use webref::{
    csswg_formal_syntax, horizontal_logical_counterpart, properties_interfere, property_covers,
    reads_written_value, repeated_longhands, writing_mode_group,
};
pub use writing_modes::{WritingMode, properties_interfere_in};

#[cfg(feature = "minify")]
pub(crate) use syntax::MATH_FUNCTIONS;
