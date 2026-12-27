//! Comparison of variant stacks by registry position, with prepared keys for repeated
//! comparisons.

use std::cmp::Ordering;

use lean_string::LeanStr;

use stillwind_syntax::Variant;

use super::position::{compound_inner_variant, stillwind_variant_for_order, variant_order};
use super::sort_value::{
    compare_sort_values, group_member_position, has_arbitrary_value, variant_sort_value,
    variant_tie_text,
};
use crate::{StillwindVariantSortDirection, ThemeIndex};

/// Compares variant stacks as [`VariantSequenceOrder::compare`] does. Callers that
/// compare a stack repeatedly prepare its [`VariantSequenceOrder`] once instead.
#[must_use]
pub fn compare_variant_sequences(
    left: &[Variant],
    right: &[Variant],
    theme: &ThemeIndex,
) -> Ordering {
    VariantSequenceOrder::new(left, theme).compare(&VariantSequenceOrder::new(right, theme))
}

/// Prepared registry positions and theme values for a variant stack in one snapshot.
/// Keys can be compared repeatedly without consulting the theme. Callers must prepare
/// both keys from the same theme revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VariantSequenceOrder {
    /// The distinct variants of the stack, last in variant order first.
    variants: Vec<VariantPosition>,
}

impl VariantSequenceOrder {
    /// Resolves ordering metadata for `variants` against immutable `theme`.
    /// The written order and repeated variants have no effect.
    #[must_use]
    pub fn new(variants: &[Variant], theme: &ThemeIndex) -> Self {
        let mut variants = variants
            .iter()
            .map(|variant| VariantPosition::new(variant, theme))
            .collect::<Vec<_>>();
        variants.sort_by(|left, right| right.compare(left));
        variants.dedup_by(|left, right| left.compare(right) == Ordering::Equal);
        Self { variants }
    }

    /// Compares this key with `other`, which must use the same theme revision.
    ///
    /// The variants that come last in the order decide first, and a stack precedes the
    /// longer stacks that it is the start of. Two variants of one registry position,
    /// such as `md` and `lg`, are compared before the next variants of the stacks, as in
    /// Tailwind. `md:hover` therefore precedes `lg`.
    #[must_use]
    pub fn compare(&self, other: &Self) -> Ordering {
        self.variants
            .iter()
            .zip(&other.variants)
            .map(|(left, right)| left.compare(right))
            .find(|order| *order != Ordering::Equal)
            .unwrap_or_else(|| self.variants.len().cmp(&other.variants.len()))
    }
}

/// The place of one variant in the variant order.
#[derive(Clone, Debug, Eq, PartialEq)]
struct VariantPosition {
    /// [`variant_order`] of the variant.
    registry: usize,
    group: VariantGroupOrder,
}

impl VariantPosition {
    fn new(variant: &Variant, theme: &ThemeIndex) -> Self {
        Self {
            registry: variant_order(variant, theme),
            group: VariantGroupOrder::new(variant, theme),
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        self.registry
            .cmp(&other.registry)
            .then_with(|| self.group.compare(&other.group))
    }
}

/// Stores the resolved inputs for a tie within one registry group.
///
/// Compound variants compare by their inner sequence first, so `group-hover` and
/// `group-focus` order by their inner variants. Variants with a sort value then precede
/// the exact members of the group, which keep the order of their definitions. Arbitrary
/// values follow named values, as in Tailwind. The text decides last, which keeps the
/// comparison deterministic.
#[derive(Clone, Debug, Eq, PartialEq)]
struct VariantGroupOrder {
    /// [`variant_tie_text`] for groups without comparable sort values.
    tie: LeanStr,
    inner: Option<Box<VariantSequenceOrder>>,
    direction: Option<StillwindVariantSortDirection>,
    /// Theme token text or a decoded arbitrary capture.
    value: Option<LeanStr>,
    /// [`group_member_position`] of a variant without a sort value.
    member: Option<usize>,
    /// Whether the variant takes an arbitrary value, as `supports-[display:grid]` does.
    arbitrary: bool,
}

impl VariantGroupOrder {
    fn new(variant: &Variant, theme: &ThemeIndex) -> Self {
        let value = variant_sort_value(variant, theme).map(Into::into);
        Self {
            member: match value {
                Some(_) => None,
                None => group_member_position(variant, theme),
            },
            arbitrary: has_arbitrary_value(variant, theme),
            tie: variant_tie_text(variant),
            inner: compound_inner_variant(variant, theme)
                .map(|inner| Box::new(VariantSequenceOrder::new(&[inner], theme))),
            direction: stillwind_variant_for_order(variant, theme)
                .and_then(|definition| definition.sort.as_ref())
                .and_then(|sort| sort.direction),
            value,
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        if let (Some(left), Some(right)) = (&self.inner, &other.inner) {
            let order = left.compare(right);
            if order != Ordering::Equal {
                return order;
            }
        }
        if let Some(direction) = self.direction
            && let (Some(left), Some(right)) = (&self.value, &other.value)
        {
            return compare_sort_values(left, right, direction).then_with(|| left.cmp(right));
        }
        // `None` is less than every position. Variants with a sort value come before the
        // others, which have no value to compare with.
        self.value
            .is_none()
            .cmp(&other.value.is_none())
            .then_with(|| self.member.cmp(&other.member))
            .then_with(|| self.arbitrary.cmp(&other.arbitrary))
            .then_with(|| self.tie.cmp(&other.tie))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use lean_string::ToLeanString;

    use stillwind_syntax::parse_candidate;

    use super::*;
    use crate::StillwindDefinitions;
    use crate::theme::ThemeBuilder;

    /// Stacks are ordered by the highest registration position first, and the
    /// comparison is total: equal stacks compare equal and every pair is antisymmetric.
    #[test]
    fn compare_variant_sequences_orders_by_registry_position() {
        let theme = ThemeBuilder {
            registry: Arc::new(StillwindDefinitions::from_css(
                "@stillwind-variant early { &:hover { @slot; } }\n@stillwind-variant late { &:focus { @slot; } }",
            )),
            ..Default::default()
        }.finish();
        let variant = |text: &str| parse_candidate(text).unwrap().variants[0].clone();
        let early = variant("early:flex");
        let late = variant("late:flex");
        assert_eq!(
            compare_variant_sequences(
                std::slice::from_ref(&early),
                std::slice::from_ref(&early),
                &theme
            ),
            Ordering::Equal
        );
        assert_eq!(
            compare_variant_sequences(
                std::slice::from_ref(&late),
                std::slice::from_ref(&early),
                &theme
            ),
            Ordering::Greater
        );
        assert_eq!(
            compare_variant_sequences(
                std::slice::from_ref(&early),
                std::slice::from_ref(&late),
                &theme
            ),
            Ordering::Less
        );
        assert_eq!(
            compare_variant_sequences(
                &[early.clone(), late.clone()],
                std::slice::from_ref(&early),
                &theme
            ),
            Ordering::Greater
        );
        assert_eq!(
            compare_variant_sequences(
                std::slice::from_ref(&late),
                &[late.clone(), early.clone()],
                &theme
            ),
            Ordering::Less
        );
        for (left, right) in [
            (vec![early.clone()], vec![late.clone()]),
            (vec![late.clone()], vec![late.clone(), early.clone()]),
            (vec![], vec![early.clone()]),
        ] {
            assert_eq!(
                compare_variant_sequences(&left, &right, &theme),
                compare_variant_sequences(&right, &left, &theme).reverse(),
                "{left:?} vs {right:?}"
            );
        }
        assert_eq!(compare_variant_sequences(&[], &[], &theme), Ordering::Equal);
    }

    #[test]
    fn variants_of_one_position_compare_before_the_rest_of_the_stack() {
        let theme = ThemeBuilder {
            registry: Arc::new(StillwindDefinitions::from_css(
                "@stillwind-theme-namespace --breakpoint-* [length];
                @stillwind-variant hover { &:hover { @slot; } }
                @stillwind-variant focus { &:focus { @slot; } }
                @stillwind-variant min-* (sort: --breakpoint-*, direction: asc) { @media (width >= --value(--breakpoint-*, [length])) { @slot; } }
                @stillwind-variant max-* (sort: --breakpoint-*, direction: desc) { @media (width < --value(--breakpoint-*, [length])) { @slot; } }
                @stillwind-variant group-* (value: [variant]) { &:is(:where(.group):--value() *) { @slot; } }",
            )),
            ..Default::default()
        }.finish();
        let key = |raw| VariantSequenceOrder::new(&parse_candidate(raw).unwrap().variants, &theme);
        assert_eq!(
            key("min-[2px]:flex").compare(&key("min-[10px]:flex")),
            Ordering::Less
        );
        assert_eq!(
            key("max-[2px]:flex").compare(&key("max-[10px]:flex")),
            Ordering::Greater
        );
        assert_eq!(
            key("min-[1rem]:flex").compare(&key("min-[2px]:flex")),
            Ordering::Greater
        );
        // Each stack follows every stack before it, whatever order its variants have.
        let expected = [
            "flex",
            "hover:flex",
            "focus:flex",
            "hover:focus:flex",
            "min-[2px]:flex",
            "min-[2px]:focus:flex",
            "min-[10px]:flex",
            "hover:min-[10px]:flex",
            "min-[2px]:min-[10px]:flex",
            "hover:min-[2px]:min-[10px]:flex",
            "max-[10px]:flex",
            "min-[10px]:max-[10px]:flex",
            "max-[2px]:flex",
            "group-hover:flex",
            "min-[10px]:group-hover:flex",
            "group-focus:flex",
            "group-hover:group-focus:flex",
            "unknown:flex",
        ];
        for (index, left) in expected.iter().enumerate() {
            for (other, right) in expected.iter().enumerate() {
                assert_eq!(
                    key(left).compare(&key(right)),
                    index.cmp(&other),
                    "{left} vs {right}"
                );
            }
        }
    }

    proptest::proptest! {
        #[test]
        fn same_unit_numeric_comparison_is_antisymmetric(a in 0u16..1000, b in 0u16..1000) {
            let left = format_args!("{a}px").to_lean_string();
            let right = format_args!("{b}px").to_lean_string();
            proptest::prop_assert_eq!(
                compare_sort_values(&left, &right, StillwindVariantSortDirection::Ascending),
                a.cmp(&b)
            );
            proptest::prop_assert_eq!(
                compare_sort_values(&left, &right, StillwindVariantSortDirection::Ascending),
                compare_sort_values(&right, &left, StillwindVariantSortDirection::Ascending).reverse()
            );
        }
    }
}

#[cfg(test)]
mod sequence_property_tests {
    use std::sync::Arc;

    use stillwind_source::{FileId, SourceFile};
    use stillwind_syntax::parse_candidate;

    use super::*;
    use crate::StillwindDefinitions;
    use crate::test_support::parse_fixture_theme;
    use crate::theme::ThemeBuilder;

    fn theme() -> ThemeIndex {
        ThemeBuilder {
            registry: Arc::new(StillwindDefinitions::from_css(
                "@stillwind-variant early { &:hover { @slot; } }\n@stillwind-variant late { &:focus { @slot; } }",
            )),
            ..Default::default()
        }.finish()
    }

    fn registered_variants() -> Vec<Variant> {
        ["early:flex", "late:flex", "missing:flex"]
            .iter()
            .map(|text| parse_candidate(text).unwrap().variants[0].clone())
            .collect()
    }

    /// A repeated variant contributes one position, so the tie-break compares equal
    /// variants and the stacks stay equal.
    #[test]
    fn repeated_variants_share_one_position_and_compare_equal() {
        let theme = theme();
        let early = registered_variants()[0].clone();
        let repeated = [early.clone(), early.clone()];
        assert_eq!(
            compare_variant_sequences(&repeated, std::slice::from_ref(&early), &theme),
            Ordering::Equal
        );
        assert_eq!(
            compare_variant_sequences(&repeated, &repeated, &theme),
            Ordering::Equal
        );
    }

    proptest::proptest! {
        /// The comparison is a total preorder over generated stacks of the same
        /// registered variants: reflexive, antisymmetric, and transitive.
        #[test]
        fn comparison_is_a_total_preorder(
            left in proptest::collection::vec(0usize..3, 0..5),
            middle in proptest::collection::vec(0usize..3, 0..5),
            right in proptest::collection::vec(0usize..3, 0..5),
        ) {
            let theme = theme();
            let variants = registered_variants();
            let stack = |indices: &Vec<usize>| {
                indices
                    .iter()
                    .map(|index| variants[*index].clone())
                    .collect::<Vec<_>>()
            };
            let (a, b, c) = (stack(&left), stack(&middle), stack(&right));
            let ab = compare_variant_sequences(&a, &b, &theme);
            let ba = compare_variant_sequences(&b, &a, &theme);
            proptest::prop_assert_eq!(compare_variant_sequences(&a, &a, &theme), Ordering::Equal);
            proptest::prop_assert_eq!(ab, ba.reverse());
            if ab != Ordering::Greater
                && compare_variant_sequences(&b, &c, &theme) != Ordering::Greater
            {
                proptest::prop_assert_ne!(compare_variant_sequences(&a, &c, &theme), Ordering::Greater);
            }
        }
    }

    /// Exact members of a group follow the variants with a sort value, in definition order.
    #[test]
    fn group_members_follow_sorted_variants_in_definition_order() {
        let source = SourceFile::new(
            FileId(1),
            None,
            None,
            "@stillwind-theme-namespace --breakpoint-* [length];
             @theme { --breakpoint-sm: 40rem; --breakpoint-lg: 64rem; }
             @stillwind-variant min-* (group: breakpoint, sort: --breakpoint-*, direction: asc, bare: true) { @media (width >= --value(--breakpoint-*)) { @slot; } }
             @stillwind-variant trailing { &:last-child { @slot; } }
             @stillwind-variant tall (group: breakpoint) { @media (height >= 1px) { @slot; } }
             @stillwind-variant mm (group: breakpoint) { @media print { @slot; } }",
        )
        .unwrap();
        let theme = parse_fixture_theme(&source).unwrap();
        let expected = ["sm", "lg", "tall", "mm", "trailing"];
        let variants = |name: &&str| parse_candidate(&format!("{name}:flex")).unwrap().variants;
        let mut sorted = expected;
        sorted.reverse();
        sorted.sort_by(|left, right| {
            compare_variant_sequences(&variants(left), &variants(right), &theme)
        });
        assert_eq!(sorted, expected);
    }
}
