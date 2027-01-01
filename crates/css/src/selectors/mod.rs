//! Expansion of nesting selector templates at rule construction time.
//!
//! Modules:
//!
//! - [`classes`] lists the class names that a selector matches and its other tests of
//!   the `class` attribute.
//! - [`element`] handles conditions on the selected element.
//! - [`host`] handles conditions on a shadow host.
//! - [`list`] validates selector lists and splits them into branches.
//! - [`pseudo_elements`] moves element conditions out of nested pseudo-element rules.
//! - [`specificity`] computes the specificity of each branch of a selector list.
//! - [`subject`] finds, inserts, and replaces the nesting selector `&`.
//! - [`target`] classifies the element that each branch styles.

mod classes;
mod element;
mod host;
mod list;
mod pseudo_elements;
mod specificity;
mod subject;
mod target;

pub use classes::{ClassMatcher, ClassTest, selector_class_names, selector_class_tests};
pub use element::{
    append_element_condition, selector_is_element_condition, selector_is_subject_condition,
};
pub use host::{
    fold_host_conditions, fold_nested_host_conditions, selector_cannot_match_host,
    selector_selects_host,
};
pub use list::{
    selector_cannot_match, selector_has_pseudo_element, selector_is_valid, selector_list_branches,
};
pub use pseudo_elements::hoist_pseudo_element_conditions;
pub use specificity::{NestingContext, Specificity, selector_specificities};
pub use subject::{
    absolutize_nested_selector, implicit_nesting_positions, instantiate_selector,
    instantiate_variant_selector, selector_relates_subjects, selector_repeats_subject,
    selector_uses_subject, subject_as_universal, subject_compound_parts, wrapped_subject_condition,
};
pub use target::{SelectorTarget, selector_target};
