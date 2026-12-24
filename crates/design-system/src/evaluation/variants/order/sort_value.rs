//! Order of variants within one sort group, from the theme token values they select.

use std::cmp::Ordering;

use lean_string::{LeanStr, LeanString, ToLeanStr};

use stillwind_css::selector_uses_subject;
use stillwind_syntax::{CandidatePrefix, Variant, VariantKind, decode_arbitrary_value};

use super::super::resolve::decode_variant_template;
use super::position::{stillwind_variant_for_order, variant_sort_namespace};
use crate::theme::ReferenceContext;
use crate::{StillwindVariantSortDirection, ThemeIndex};

/// Splits a numeric CSS value into its number and unit.
///
/// [`None`] means the value does not start with a number, which routes the comparison
/// to text ordering.
pub(super) fn numeric_dimension(value: &str) -> Option<(f64, &str)> {
    let split = value
        .find(|character: char| !character.is_ascii_digit() && character != '.')
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(split);
    Some((number.parse().ok()?, unit))
}

/// Compares two sort values of one variant group.
///
/// Two numbers compare by unit first and magnitude second, with the authored direction
/// applied only to the magnitude; any other pair compares as text. Applying the
/// direction to the unit as well would make `desc` reorder breakpoints that use
/// different units relative to each other.
pub(super) fn compare_sort_values(
    left: &str,
    right: &str,
    direction: StillwindVariantSortDirection,
) -> Ordering {
    match (numeric_dimension(left), numeric_dimension(right)) {
        (Some((left_number, left_unit)), Some((right_number, right_unit))) => {
            left_unit.cmp(right_unit).then_with(|| {
                let order = left_number.total_cmp(&right_number);
                match direction {
                    StillwindVariantSortDirection::Ascending => order,
                    StillwindVariantSortDirection::Descending => order.reverse(),
                }
            })
        }
        _ => left.cmp(right),
    }
}

/// The sort value of a variant: the theme token value named by its capture.
///
/// A wildcard capture is the text between the definition's literal boundaries, a bare
/// variant is the whole name, and an arbitrary capture is accepted only when the
/// group's namespace value types accept it. A capture's `/modifier` part takes no part
/// in ordering.
pub(super) fn variant_sort_value(variant: &Variant, theme: &ThemeIndex) -> Option<LeanString> {
    let VariantKind::Named(value) = &variant.kind else {
        return None;
    };
    let definition = stillwind_variant_for_order(variant, theme)?;
    let sort = definition.sort.as_ref()?;
    let namespace = sort
        .key
        .as_deref()
        .and_then(|key| variant_sort_namespace(key, theme))?;
    let capture = if definition.wildcard.is_some() {
        definition.capture(value).or(sort.bare.then_some(value))?
    } else if sort.bare {
        value
    } else {
        return None;
    };
    let capture = CandidatePrefix::parse(capture)
        .map_or((capture, None), |prefix| prefix.split_once('/'))
        .0;
    if let Some(arbitrary) = capture
        .strip_prefix('[')
        .and_then(|capture| capture.strip_suffix(']'))
    {
        let arbitrary = theme
            .lower_value(
                &decode_arbitrary_value(arbitrary),
                ReferenceContext::Condition,
            )
            .ok()??;
        return namespace
            .types
            .iter()
            .any(|value_type| value_type.accepts(&arbitrary))
            .then_some(arbitrary);
    }
    theme
        .token_in(&namespace.name, capture)
        .map(|token| theme.condition_value(token))
}

/// Returns the text that breaks a tie between two variants of one ordering position.
///
/// An arbitrary variant uses its selector after `&` insertion, as Tailwind 4.3.3 does:
/// `[:hover]` uses `&:is(:hover)`, and `[.dark_&]` uses `.dark &`. An at-rule such as
/// `[@media_print]` and a selector that contains `&` use their decoded text. The text
/// does not depend on whether an anchor exists, so a document-level style orders its
/// variants as `style()` does, although it emits a selector without `&` as written.
/// Any other variant uses its authored text.
pub(super) fn variant_tie_text(variant: &Variant) -> LeanStr {
    let VariantKind::Arbitrary(value) = &variant.kind else {
        return variant.raw.clone();
    };
    let value = decode_variant_template(value);
    if value.starts_with('@') || selector_uses_subject(&value) {
        value.into()
    } else {
        format_args!("&:is({value})").to_lean_str()
    }
}

/// Whether `variant` captures an arbitrary value, such as `[display:grid]` in
/// `supports-[display:grid]`.
pub(super) fn has_arbitrary_value(variant: &Variant, theme: &ThemeIndex) -> bool {
    let VariantKind::Named(value) = &variant.kind else {
        return false;
    };
    stillwind_variant_for_order(variant, theme)
        .and_then(|definition| definition.capture(value))
        .is_some_and(|capture| capture.starts_with('['))
}

/// The definition position of a variant that names a `@stillwind-variant` exactly and
/// joins a group with it, such as a screen of a Tailwind configuration. `None` for other
/// variants.
pub(super) fn group_member_position(variant: &Variant, theme: &ThemeIndex) -> Option<usize> {
    let definition = stillwind_variant_for_order(variant, theme)?;
    definition.sort.as_ref()?.group.as_ref()?;
    if definition.wildcard.is_some() {
        return None;
    }
    theme
        .variant_positions()
        .get(definition.name.as_str())
        .copied()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use stillwind_syntax::parse_candidate;

    use super::super::compare_variant_sequences;
    use super::*;
    use crate::StillwindDefinitions;
    use crate::theme::ThemeBuilder;

    /// Arbitrary variants of one position order by their selector after `&` insertion,
    /// as in Tailwind 4.3.3.
    #[test]
    fn arbitrary_variants_order_by_the_selector_after_nesting_insertion() {
        let theme = ThemeBuilder::default().finish();
        let variants = |raw: &str| parse_candidate(raw).unwrap().variants;
        let expected = [
            "[:hover]:flex",
            "[[data-x]]:flex",
            "[&>svg]:flex",
            "[.a_&]:flex",
            "[.dark_&]:flex",
            "[@media_print]:flex",
        ];
        let mut sorted = expected;
        sorted.reverse();
        sorted.sort_by(|left, right| {
            compare_variant_sequences(&variants(left), &variants(right), &theme)
        });
        assert_eq!(sorted, expected);
        assert_eq!(variant_tie_text(&variants("[.dark_&]:flex")[0]), ".dark &");
        assert_eq!(
            variant_tie_text(&variants("[:root]:flex")[0]),
            "&:is(:root)"
        );
        assert_eq!(variant_tie_text(&variants("hover:flex")[0]), "hover");
    }

    /// As in Tailwind, where `[` does not take part in the comparison of the names.
    #[test]
    fn arbitrary_values_follow_named_values_of_one_variant() {
        let theme = ThemeBuilder {
            registry: Arc::new(StillwindDefinitions::from_css(
                "@stillwind-variant data-* (value: [data]) { &:--value() { @slot; } }",
            )),
            ..Default::default()
        }
        .finish();
        let variants = |raw: &str| parse_candidate(raw).unwrap().variants;
        assert_eq!(
            compare_variant_sequences(
                &variants("data-open:flex"),
                &variants("data-[state=open]:flex"),
                &theme
            ),
            Ordering::Less
        );
    }

    #[test]
    fn sorting_compares_magnitudes_only_within_the_same_unit() {
        assert_eq!(numeric_dimension("12.5rem"), Some((12.5, "rem")));
        assert_eq!(numeric_dimension("auto"), None);
        assert_eq!(
            compare_sort_values("2px", "10px", StillwindVariantSortDirection::Ascending),
            Ordering::Less
        );
        assert_eq!(
            compare_sort_values("2px", "10px", StillwindVariantSortDirection::Descending),
            Ordering::Greater
        );
        assert_eq!(
            compare_sort_values("2rem", "10px", StillwindVariantSortDirection::Descending),
            Ordering::Greater
        );
    }
}
