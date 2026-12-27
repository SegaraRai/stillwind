//! Declaration-level ordering inside one rule.
//!
//! Utilities are ordered by the key the snapshot's utility ordering mode produced,
//! which makes shorthand and longhand precedence reproducible. Equal keys fall back to
//! a candidate-name comparison and branches of one candidate keep their resolved order,
//! so output is stable for a given input. A caller joins the declarations of several
//! utilities with [`combine_declarations`], which applies this order and separates them.
//! [`UtilityPrecedence`] also covers utilities that emission writes to separate blocks.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use lean_string::{LeanStr, LeanString};

use stillwind_css::{CssNodeKind, declaration_ranges, parse_structure};
use stillwind_design_system::{ThemeIndex, UtilityOrder, VariantDeclaration, VariantSequenceOrder};

use super::resolve::CompiledUtility;

/// Prepends the declarations a variant contributes, skipping properties the body
/// already sets.
///
/// A property the body writes explicitly keeps its authored position and value, and
/// repeating the call is a no-op, so a variant that is applied through several paths
/// cannot accumulate duplicates.
pub(in crate::compiler) fn prepend_missing_declarations(
    declaration: &mut LeanString,
    supporting: &[VariantDeclaration],
) {
    let declared = declaration_ranges(declaration)
        .into_iter()
        .map(|range| &declaration[range])
        .filter_map(|declaration| declaration.split_once(':').map(|(name, _)| name.trim()))
        .collect::<BTreeSet<_>>();
    let supporting = supporting
        .iter()
        .filter(|candidate| !declared.contains(candidate.property.as_str()))
        .fold(LeanString::new(), |mut output, candidate| {
            output.push_str(&candidate.property);
            output.push(':');
            output.push_str(&candidate.value);
            output.push(';');
            output
        });
    declaration.insert_str(0, &supporting);
}

/// Combines the declarations of several utilities into one block body, in the order of
/// [`order_utilities`]. Every declaration and statement ends with a semicolon.
pub(in crate::compiler) fn combine_declarations(utilities: &[&CompiledUtility]) -> LeanString {
    let mut output = LeanString::new();
    for utility in order_utilities(utilities.to_vec()) {
        let mut start = 0;
        for node in parse_structure(&utility.declaration) {
            let declaration = &utility.declaration[start..node.range.end];
            start = node.range.end;
            let declaration = declaration.strip_suffix(';').unwrap_or(declaration);
            if declaration.trim().is_empty() {
                continue;
            }
            output.push_str(declaration);
            let block = matches!(
                node.kind,
                CssNodeKind::StyleRule { .. } | CssNodeKind::AtRule { block: Some(_), .. }
            );
            if !block {
                output.push(';');
            }
        }
        let trailing = &utility.declaration[start..];
        if !trailing.trim().is_empty() {
            output.push_str(trailing);
        }
    }
    output
}

/// Orders utilities by shared precedence while retaining branches of the same
/// candidate.
pub(in crate::compiler) fn order_utilities(
    mut utilities: Vec<&CompiledUtility>,
) -> Vec<&CompiledUtility> {
    utilities.sort_by(|left, right| {
        left.order
            .compare(&left.candidate, &right.order, &right.candidate)
    });
    utilities
}

/// The place of the CSS of one utility among the utilities that share a class unit or an
/// `@apply` statement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct UtilityPrecedence {
    /// Whether the utility has its own blocks after the block of the utilities without
    /// variants. Always false in an `@apply` statement.
    separate: bool,
    /// Place of the variants of the utility.
    variants: VariantSequenceOrder,
    /// Place among the utilities with the same variants.
    order: UtilityOrder,
    /// Candidate spelling, which decides between equal places.
    candidate: LeanStr,
}

impl UtilityPrecedence {
    /// Returns the place of `utility` in a class unit. `theme` must be the design system
    /// that resolved `utility`.
    pub(in crate::compiler) fn in_class_unit(
        utility: &CompiledUtility,
        theme: &ThemeIndex,
    ) -> Self {
        Self {
            separate: has_separate_blocks(utility),
            ..Self::in_application(utility, theme)
        }
    }

    /// Returns the place of `utility` in the expansion of an `@apply` statement. `theme`
    /// must be the design system that resolved `utility`.
    pub(crate) fn in_application(utility: &CompiledUtility, theme: &ThemeIndex) -> Self {
        Self {
            separate: false,
            variants: VariantSequenceOrder::new(&utility.variants, theme),
            order: utility.order.clone(),
            candidate: utility.candidate.clone(),
        }
    }

    /// Returns `Greater` when the CSS of this utility comes later than the CSS of
    /// `other`. Both keys must come from the same constructor and design system.
    pub(crate) fn compare(&self, other: &Self) -> Ordering {
        self.separate
            .cmp(&other.separate)
            .then_with(|| self.variants.compare(&other.variants))
            .then_with(|| {
                self.order
                    .compare(&self.candidate, &other.order, &other.candidate)
            })
    }
}

/// Returns whether emission writes `utility` to its own blocks, because it has a
/// condition or a selector.
pub(in crate::compiler) fn has_separate_blocks(utility: &CompiledUtility) -> bool {
    !utility.variants.is_empty()
        || !utility.variant_applications.is_empty()
        || utility.selector.is_some()
        || utility.container.is_some()
}

#[cfg(test)]
mod tests {
    use lean_string::ToLeanStr;

    use stillwind_design_system::VariantContext;

    use super::super::resolve::CompiledUtilityDiagnosticData;
    use super::*;

    #[test]
    fn orders_conflicting_shorthands_like_tailwind() {
        let declarations = [
            CompiledUtility {
                banners: Vec::new(),
                diagnostic_data: CompiledUtilityDiagnosticData::default(),
                context: VariantContext::Element,
                required_properties: Vec::new(),
                variants: Vec::new(),
                variant_applications: Vec::new(),
                declaration: "margin-left:0.5rem;".to_lean_str(),
                selector: None,
                container: None,
                nested: Vec::new(),
                order: UtilityOrder::authored(Some(2)),
                candidate: "ml-2".to_lean_str(),
            },
            CompiledUtility {
                banners: Vec::new(),
                diagnostic_data: CompiledUtilityDiagnosticData::default(),
                context: VariantContext::Element,
                required_properties: Vec::new(),
                variants: Vec::new(),
                variant_applications: Vec::new(),
                declaration: "margin-inline:0.75rem;".to_lean_str(),
                selector: None,
                container: None,
                nested: Vec::new(),
                order: UtilityOrder::authored(Some(1)),
                candidate: "mx-3".to_lean_str(),
            },
            CompiledUtility {
                banners: Vec::new(),
                diagnostic_data: CompiledUtilityDiagnosticData::default(),
                context: VariantContext::Element,
                required_properties: Vec::new(),
                variants: Vec::new(),
                variant_applications: Vec::new(),
                declaration: "margin:1rem;".to_lean_str(),
                selector: None,
                container: None,
                nested: Vec::new(),
                order: UtilityOrder::authored(Some(0)),
                candidate: "m-4".to_lean_str(),
            },
        ];

        let actual = combine_declarations(&declarations.iter().collect::<Vec<_>>());
        assert_eq!(
            actual,
            "margin:1rem;margin-inline:0.75rem;margin-left:0.5rem;"
        );
    }

    #[test]
    fn keeps_unrelated_declarations_stable() {
        let declarations = [
            CompiledUtility {
                banners: Vec::new(),
                diagnostic_data: CompiledUtilityDiagnosticData::default(),
                context: VariantContext::Element,
                required_properties: Vec::new(),
                variants: Vec::new(),
                variant_applications: Vec::new(),
                declaration: "color:red;display:block;".to_lean_str(),
                selector: None,
                container: None,
                nested: Vec::new(),
                order: UtilityOrder::authored(None),
                candidate: (LeanString::new()).into(),
            },
            CompiledUtility {
                banners: Vec::new(),
                diagnostic_data: CompiledUtilityDiagnosticData::default(),
                context: VariantContext::Element,
                required_properties: Vec::new(),
                variants: Vec::new(),
                variant_applications: Vec::new(),
                declaration: "opacity:0.5;".to_lean_str(),
                selector: None,
                container: None,
                nested: Vec::new(),
                order: UtilityOrder::authored(None),
                candidate: (LeanString::new()).into(),
            },
        ];

        let actual = combine_declarations(&declarations.iter().collect::<Vec<_>>());
        assert_eq!(actual, "color:red;display:block;opacity:0.5;");
    }

    #[test]
    fn supporting_declarations_preserve_explicit_values_and_support_order() {
        let mut declaration = "color:red;width:1px;".into();
        let supporting = [
            VariantDeclaration {
                property: "color".into(),
                value: "blue".into(),
            },
            VariantDeclaration {
                property: "display".into(),
                value: "grid".into(),
            },
        ];
        prepend_missing_declarations(&mut declaration, &supporting);
        assert_eq!(declaration, "display:grid;color:red;width:1px;");
        prepend_missing_declarations(&mut declaration, &supporting);
        assert_eq!(declaration, "display:grid;color:red;width:1px;");
    }
}
