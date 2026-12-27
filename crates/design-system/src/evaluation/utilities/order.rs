//! Tailwind 4.3.3 utility ordering before CSS optimization and variant application.
//!
//! [`UtilityOrder`] is the sort key of one resolved rule: authored registration
//! position and then Tailwind property metadata by default, or only the metadata when
//! the theme selects it.
//! Property metadata follows Tailwind's `src/property-order.ts`; comparison follows
//! `compile.ts` and `utils/compare.ts`. The adjacent data file retains upstream order.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use cssparser::Parser;
use lean_string::{LeanStr, LeanString, ToLeanStr};

use stillwind_css::{CssNode, CssNodeKind, parse_structure};

use super::super::variants::{VariantContext, VariantSequenceOrder};
use super::diagnosis::check_candidate_variants;
use super::resolve::resolve_utility;
use super::tailwind_property_order::PROPERTIES;
use crate::ThemeIndex;

/// Utility precedence within a variant context, pinned to the snapshot's ordering mode.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UtilityOrder {
    /// Registration position, then declaration metadata for rules that share it.
    Authored {
        /// First registration offset; synthetic utilities have no registration.
        position: Option<usize>,
        /// Resolved declaration metadata before optimization. It separates definitions
        /// that share a name but set different properties, such as the font sizes and
        /// colors of `text-*`.
        properties: UtilityPropertySort,
    },
    /// Resolved declaration metadata before optimization.
    Tailwind(UtilityPropertySort),
}

impl UtilityOrder {
    /// Returns an authored key without declaration metadata, for rules whose position
    /// and candidate spelling are enough to order them.
    #[must_use]
    pub fn authored(position: Option<usize>) -> Self {
        Self::Authored {
            position,
            properties: UtilityPropertySort::default(),
        }
    }

    /// Compares two rules' precedence; `left` and `right` are their candidate spellings.
    ///
    /// Authored keys compare by registration position and then by property metadata.
    /// Tailwind keys compare by property metadata. In both modes a tie falls back to
    /// Tailwind's numeric-aware comparison of the names. Keys of different modes compare
    /// by mode, so a synthetic rule, which has no registration position, sorts ahead of
    /// a resolved utility in either mode.
    pub fn compare(&self, left: &str, other: &Self, right: &str) -> Ordering {
        match (self, other) {
            (
                Self::Authored {
                    position,
                    properties,
                },
                Self::Authored {
                    position: other_position,
                    properties: other_properties,
                },
            ) => position
                .cmp(other_position)
                .then_with(|| properties.compare(other_properties))
                .then_with(|| compare_candidates(left, right)),
            (Self::Tailwind(a), Self::Tailwind(b)) => {
                a.compare(b).then_with(|| compare_candidates(left, right))
            }
            (Self::Authored { .. }, Self::Tailwind(_)) => Ordering::Less,
            (Self::Tailwind(_), Self::Authored { .. }) => Ordering::Greater,
        }
    }

    /// Returns the declaration metadata of the key.
    fn properties(&self) -> &UtilityPropertySort {
        match self {
            Self::Authored { properties, .. } | Self::Tailwind(properties) => properties,
        }
    }
}

/// Tailwind's sorted unique property indices and total declaration count.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct UtilityPropertySort {
    /// Ascending indices in Tailwind's global property table; unknown properties add no
    /// index.
    pub properties: Vec<usize>,
    /// Tailwind AST-equivalent count, including duplicates, empty values, and the
    /// header sort marker.
    pub count: usize,
    /// Whether a `tw_sort` property that the property table knows ended the collection
    /// of indices. A utility that applies this one then adds no index after it, as in
    /// Tailwind, where `@apply` copies the `--tw-sort` declaration.
    fixed: bool,
}

impl UtilityPropertySort {
    /// Builds one utility's sort key from the declaration groups it authors.
    ///
    /// `groups` holds the utility's own declaration lists (base, conditional, and
    /// additional targets) with the compatibility fallback branches left out by the
    /// caller. Declarations in nested rules and conditions also count; keyframe and
    /// property definitions are excluded. Every declaration counts, including
    /// duplicates and empty values. A `tw_sort` property counts once and replaces the
    /// collected indices when the property table knows it.
    ///
    /// `applied` returns the keys of the utilities in the prelude of an `@apply`
    /// statement, as [`applied_sorts`] describes. They count as if the declarations
    /// were written in place of the statement.
    pub(in crate::evaluation) fn from_groups<'a>(
        groups: impl IntoIterator<Item = &'a str>,
        tw_sort: Option<&str>,
        applied: impl Fn(&str) -> Arc<[AppliedSort]>,
    ) -> Self {
        let mut collector = PropertyCollector::default();
        if let Some(value) = tw_sort {
            collector.count = 1;
            if let Some(index) = PROPERTIES.get_index(value) {
                collector.indices.insert(index);
                collector.fixed = true;
            }
        }
        let groups: Vec<_> = groups
            .into_iter()
            .map(|group| (group, parse_structure(group)))
            .collect();
        collector.collect(&groups, &applied);
        Self {
            properties: collector.indices.into_iter().collect(),
            count: collector.count,
            fixed: collector.fixed,
        }
    }

    /// Compares two rules as Tailwind sorts them: by their first different property, and
    /// then the rule with more declarations first.
    pub(super) fn compare(&self, other: &Self) -> Ordering {
        for index in 0..self.properties.len().max(other.properties.len()) {
            let comparison = self
                .properties
                .get(index)
                .unwrap_or(&usize::MAX)
                .cmp(other.properties.get(index).unwrap_or(&usize::MAX));
            if comparison != Ordering::Equal {
                return comparison;
            }
        }
        other.count.cmp(&self.count)
    }
}

/// Sort keys of the `@apply` statements in the definitions of one [`ThemeIndex`], by the
/// prelude of the statement.
///
/// Every resolution of a utility with `@apply` reads these keys, and computing them
/// resolves the applied utilities, so each prelude is computed once.
#[derive(Debug, Default)]
pub(crate) struct AppliedSorts {
    entries: Mutex<HashMap<LeanStr, Arc<[AppliedSort]>>>,
}

impl AppliedSorts {
    /// Returns the stored keys of `prelude`.
    fn get(&self, prelude: &str) -> Option<Arc<[AppliedSort]>> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(prelude)
            .cloned()
    }

    /// Stores the complete keys of `prelude`.
    fn insert(&self, prelude: &str, sorts: Arc<[AppliedSort]>) {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(prelude.to_lean_str(), sorts);
    }
}

/// The sort key of one utility that an `@apply` statement applies.
#[derive(Clone, Debug)]
pub(in crate::evaluation) struct AppliedSort {
    /// Whether the candidate has variants, so that its declarations are in a nested
    /// rule.
    nested: bool,
    sort: UtilityPropertySort,
}

/// Returns the sort keys of the candidates in `prelude`, the prelude of an `@apply`
/// statement, in the order in which Tailwind expands them: by variants, and then by
/// declaration metadata.
///
/// A candidate that does not resolve adds nothing, as in expansion. A candidate that is
/// already being expanded adds nothing either, so a circular application ends here;
/// compilation reports it. The result is then incomplete and depends on the candidates
/// being expanded, so only complete results are stored in [`AppliedSorts`].
pub(super) fn applied_sorts(prelude: &str, theme: &ThemeIndex) -> Arc<[AppliedSort]> {
    thread_local! {
        /// Applied candidates whose keys are being computed, outermost first.
        static ACTIVE: RefCell<Vec<LeanStr>> = const { RefCell::new(Vec::new()) };
        /// Whether the current computation left out a circular application.
        static INCOMPLETE: Cell<bool> = const { Cell::new(false) };
    }
    if let Some(sorts) = theme.applied_sorts().get(prelude) {
        return sorts;
    }
    let outer_incomplete = INCOMPLETE.replace(false);
    let mut sorts = Vec::new();
    for raw in prelude.split_whitespace() {
        if ACTIVE.with_borrow(|active| active.iter().any(|candidate| candidate == raw)) {
            INCOMPLETE.set(true);
            continue;
        }
        ACTIVE.with_borrow_mut(|active| active.push(raw.to_lean_str()));
        let resolved = resolve_utility(raw, theme);
        ACTIVE.with_borrow_mut(Vec::pop);
        let Ok(Ok(resolved)) = resolved else {
            continue;
        };
        if check_candidate_variants(&resolved.candidate, theme, VariantContext::Element).is_err() {
            continue;
        }
        let variants = VariantSequenceOrder::new(&resolved.candidate.variants, theme);
        // The targets of one definition share one order, so each order counts once.
        let mut orders = vec![&resolved.order];
        for order in resolved
            .additional
            .iter()
            .filter_map(|target| target.order.as_ref())
        {
            if orders.last() != Some(&order) {
                orders.push(order);
            }
        }
        for order in orders {
            sorts.push((
                variants.clone(),
                raw,
                AppliedSort {
                    nested: !resolved.candidate.variants.is_empty(),
                    sort: order.properties().clone(),
                },
            ));
        }
    }
    sorts.sort_by(|(left_variants, left, a), (right_variants, right, b)| {
        left_variants
            .compare(right_variants)
            .then_with(|| a.sort.compare(&b.sort))
            .then_with(|| compare_candidates(left, right))
    });
    let sorts: Arc<[AppliedSort]> = sorts.into_iter().map(|(_, _, sort)| sort).collect();
    if !INCOMPLETE.get() {
        theme.applied_sorts().insert(prelude, Arc::clone(&sorts));
    }
    INCOMPLETE.set(INCOMPLETE.get() || outer_incomplete);
    sorts
}

/// Collects the parts of a [`UtilityPropertySort`].
#[derive(Default)]
struct PropertyCollector {
    /// Indices of the known properties.
    indices: BTreeSet<usize>,
    /// Number of declarations.
    count: usize,
    /// Whether later declarations add no index.
    fixed: bool,
}

impl PropertyCollector {
    /// Adds the declarations of `groups`, pairs of CSS text and its structure.
    ///
    /// The method visits the declarations of a rule before the rules nested in it, as
    /// Tailwind does. It counts each declaration with a property identifier, including
    /// duplicates, unknown properties, and empty values, and skips keyframe and
    /// `@property` definitions, which emission moves outside the rules of the utility.
    fn collect(
        &mut self,
        groups: &[(&str, Vec<CssNode>)],
        applied: &impl Fn(&str) -> Arc<[AppliedSort]>,
    ) {
        enum Pending<'n> {
            Nodes(&'n str, &'n [CssNode]),
            Applied(UtilityPropertySort),
        }
        let mut pending: VecDeque<_> = groups
            .iter()
            .map(|(css, nodes)| Pending::Nodes(css, nodes))
            .collect();
        while let Some(next) = pending.pop_front() {
            let (css, nodes) = match next {
                Pending::Nodes(css, nodes) => (css, nodes),
                Pending::Applied(sort) => {
                    self.merge(&sort);
                    continue;
                }
            };
            for node in nodes {
                match &node.kind {
                    CssNodeKind::Declaration { property, .. } => {
                        self.declare(&css[property.clone()]);
                    }
                    CssNodeKind::AtRule {
                        name,
                        prelude,
                        block: None,
                    } if name == "apply" => {
                        for AppliedSort { nested, sort } in applied(&css[prelude.clone()]).iter() {
                            if *nested {
                                pending.push_back(Pending::Applied(sort.clone()));
                            } else {
                                self.merge(sort);
                            }
                        }
                    }
                    CssNodeKind::AtRule { name, .. }
                        if name.ends_with("keyframes") || name == "property" => {}
                    _ => pending.push_back(Pending::Nodes(css, node.children())),
                }
            }
        }
    }

    /// Adds one declaration of `property`.
    fn declare(&mut self, property: &str) {
        if Parser::new(property).expect_ident().is_err() {
            return;
        }
        self.count += 1;
        if !self.fixed
            && let Some(index) = PROPERTIES.get_index(property)
        {
            self.indices.insert(index);
        }
    }

    /// Adds the declarations of an applied utility with the key `sort`.
    fn merge(&mut self, sort: &UtilityPropertySort) {
        self.count += sort.count;
        if !self.fixed {
            self.indices.extend(&sort.properties);
            self.fixed = sort.fixed;
        }
    }
}

/// Tailwind's candidate comparison: digit runs compare as numbers, numerically equal
/// runs fall back to their text, other characters compare by UTF-16 code unit, and a
/// strict prefix sorts first.
fn compare_candidates(left: &str, right: &str) -> Ordering {
    let left: Vec<_> = left.encode_utf16().collect();
    let right: Vec<_> = right.encode_utf16().collect();
    let digit = |value: &u16| (48..=57).contains(value);
    for index in 0..left.len().min(right.len()) {
        if digit(&left[index]) && digit(&right[index]) {
            let a = &left[index
                ..index
                    + left[index..]
                        .iter()
                        .take_while(|value| digit(value))
                        .count()];
            let b = &right[index
                ..index
                    + right[index..]
                        .iter()
                        .take_while(|value| digit(value))
                        .count()];
            let number = |digits: &[u16]| {
                LeanString::from_utf16_lossy(digits)
                    .parse::<f64>()
                    .unwrap_or(f64::INFINITY)
            };
            let difference = number(a) - number(b);
            if difference < 0.0 {
                return Ordering::Less;
            }
            if difference > 0.0 {
                return Ordering::Greater;
            }
            let comparison = a.cmp(b);
            if comparison != Ordering::Equal {
                return comparison;
            }
        } else {
            let comparison = left[index].cmp(&right[index]);
            if comparison != Ordering::Equal {
                return comparison;
            }
        }
    }
    left.len().cmp(&right.len())
}

#[cfg(test)]
mod tests {
    use stillwind_source::{FileId, SourceFile};

    use super::*;
    use crate::test_support::parse_fixture_theme;

    /// Returns the sort key of `groups` without applied utilities.
    fn sort_key<'a>(
        groups: impl IntoIterator<Item = &'a str>,
        tw_sort: Option<&str>,
    ) -> UtilityPropertySort {
        UtilityPropertySort::from_groups(groups, tw_sort, |_| Arc::default())
    }

    #[test]
    fn properties_and_sort_overrides_keep_their_tailwind_indices() {
        for (index, &property) in PROPERTIES.iter().enumerate() {
            let declaration = format!("{property}:initial;");
            assert_eq!(
                sort_key([declaration.as_str()], None).properties,
                [index],
                "{property}"
            );
            assert_eq!(
                sort_key(["unregistered:initial;"], Some(property)).properties,
                [index],
                "{property}"
            );
        }
    }

    #[test]
    fn property_sequences_use_infinity_and_counts_include_unknown_empty_and_repeated_declarations()
    {
        let key = |css| sort_key([css], None);
        assert_eq!(key("color:red;--x:;color:blue").count, 3);
        assert_eq!(
            key("color:red;display:block").compare(&key("display:block")),
            Ordering::Less
        );
        assert_eq!(
            key("color:red;--x:;").compare(&key("color:red")),
            Ordering::Less
        );
        assert_eq!(key("unregistered:1").properties, Vec::<usize>::new());
        assert_eq!(key("COLOR:red").properties, Vec::<usize>::new());
        assert_eq!(
            key("--tw-sort:margin;color:red").properties,
            key("color:red").properties
        );
        let overridden = sort_key(["color:red;display:block;"], Some("margin"));
        assert_eq!(overridden.properties, key("margin:0").properties);
        assert_eq!(overridden.count, 3);
        let unknown = sort_key(["color:red"], Some("unknown"));
        assert_eq!(unknown.properties, key("color:red").properties);
        assert_eq!(unknown.count, 2);
    }

    /// The stored keys of `@apply` statements must not contain a result that a circular
    /// application cut short, because it depends on the utility that was resolved first.
    #[test]
    fn circular_applications_give_the_same_order_in_any_resolution_order() {
        let css = "@utility a { color: red; @apply b; } @utility b { display: block; @apply c; } @utility c { width: 1px; @apply a; }";
        let orders = |names: [&str; 3]| {
            let theme =
                parse_fixture_theme(&SourceFile::new(FileId(1), None, None, css).unwrap()).unwrap();
            let mut orders = names.map(|name| {
                (
                    name.to_owned(),
                    resolve_utility(name, &theme).unwrap().unwrap().order,
                )
            });
            orders.sort_by(|(left, _), (right, _)| left.cmp(right));
            orders
        };
        let expected = orders(["a", "b", "c"]);
        assert_eq!(orders(["c", "b", "a"]), expected);
        assert_eq!(orders(["b", "a", "c"]), expected);
    }

    #[test]
    fn nested_rules_contribute_to_property_order() {
        assert_eq!(
            sort_key(["[data-icon]{opacity:.7;}@media print{color:red;}"], None),
            sort_key(["opacity:.7;color:red;"], None)
        );
    }

    #[test]
    fn names_follow_upstream_numeric_and_utf16_comparison() {
        for (a, b) in [
            ("x-2", "x-10"),
            ("x-02", "x-2"),
            ("x-2", "x-2/3"),
            ("x-𐀀", "x-\u{e000}"),
        ] {
            assert_eq!(compare_candidates(a, b), Ordering::Less);
            assert_eq!(compare_candidates(b, a), Ordering::Greater);
        }
    }
}
