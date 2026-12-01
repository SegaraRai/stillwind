//! Declaration overlap between modules whose CSS order a cycle can reverse.
//!
//! The stylesheet places the CSS of a module after the CSS of the modules that it
//! depends on. When the dependencies form a cycle, the stylesheet keeps only some of
//! these orders. A reversed order changes the cascade only when the two modules set
//! competing declarations under equal CSS contexts. [`overlapping_properties`] finds
//! such a declaration pair so that hosts report only these cycles.

use lean_string::LeanString;

use stillwind_css::properties_interfere;

use super::properties::describe_properties;
use super::{RuleContext, StyleEffect, StyleEffects, SupplyKind};

/// Returns the first pair of competing declarations between the calls of `first` and
/// the calls of `second`, or `None` when no declarations compete.
///
/// Only the direct declarations of each call take part; declarations that a call
/// inherits from a base belong to the module of the base. Two declarations compete when
/// their CSS contexts are equal and Webref relates their properties. The result has the
/// form that [`describe_properties`] gives, such as `padding` or
/// `margin and margin-top`. JavaScript conditions are ignored, because every branch can
/// apply to some element.
pub fn overlapping_properties<'a>(
    first: impl IntoIterator<Item = &'a StyleEffects>,
    second: impl IntoIterator<Item = &'a StyleEffects>,
) -> Option<LeanString> {
    let mut left = Vec::new();
    for effects in first {
        declarations(&effects.root, &mut left);
    }
    if left.is_empty() {
        return None;
    }
    let mut right = Vec::new();
    for effects in second {
        declarations(&effects.root, &mut right);
    }
    left.iter().find_map(|(a, ac)| {
        right
            .iter()
            .find(|(b, bc)| ac == bc && properties_interfere(a, b))
            .map(|(b, _)| describe_properties(a, b))
    })
}

/// Appends the property and CSS context of every direct declaration below `node`.
fn declarations<'a>(node: &'a StyleEffect, out: &mut Vec<(&'a str, &'a RuleContext)>) {
    match node {
        StyleEffect::All(nodes) => {
            for node in nodes {
                declarations(node, out);
            }
        }
        StyleEffect::Branch { branches, .. } => {
            for node in branches.values() {
                declarations(node, out);
            }
        }
        StyleEffect::Choice { alternatives, .. } => {
            for node in alternatives {
                declarations(node, out);
            }
        }
        StyleEffect::Supply(supply) => {
            if let SupplyKind::Declaration {
                property, context, ..
            } = &supply.kind
            {
                out.push((property, context));
            }
        }
        StyleEffect::Base(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support as f;
    use super::*;

    #[test]
    fn modules_overlap_only_through_related_properties_in_equal_contexts() {
        let padding = f::effects(
            "first",
            f::supply("first", 1, f::declaration("padding", f::context("&"))),
        );
        let top = f::effects(
            "second",
            f::supply("second", 1, f::declaration("padding-top", f::context("&"))),
        );
        let hovered = f::effects(
            "second",
            f::supply(
                "second",
                2,
                f::declaration("padding", f::context("&:hover")),
            ),
        );
        let color = f::effects(
            "second",
            f::supply("second", 3, f::declaration("color", f::context("&"))),
        );
        assert_eq!(
            overlapping_properties([&padding], [&color, &top]).as_deref(),
            Some("padding and padding-top")
        );
        assert_eq!(overlapping_properties([&padding], [&hovered, &color]), None);
    }

    #[test]
    fn inherited_declarations_belong_to_the_module_of_the_base() {
        let base = f::effects(
            "first",
            f::supply("first", 1, f::declaration("padding", f::context("&"))),
        );
        let derived = f::effects("second", StyleEffect::Base(base.identity.clone()));
        assert_eq!(overlapping_properties([&derived], [&base]), None);
    }
}
