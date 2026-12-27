//! Duplicate and competing direct utilities under compatible source decisions.
//!
//! Candidate records group every declaration of one original token. Base and provider
//! comparisons remain in [`super::properties`]; identical shared declarations are
//! harmless.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use stillwind_diagnostics::{LintFinding, LintKind};

use super::composition::ResolvedSupply;
use super::{ResolvedStyle, SupplyKind, UseId};
use crate::compiler::utility_name;
use crate::utility_conflicts::{
    ConflictSite, UtilityDeclarations, UtilityRelation, compare_utilities, conflict_finding,
    conflict_policy, duplicate_finding,
};

pub(super) fn check(style: &ResolvedStyle<'_>) -> Vec<LintFinding> {
    let settings = &style.root.lint_settings;
    let duplicate = settings.enabled_for_detection(LintKind::DuplicateUtility);
    let conflict = settings.enabled_for_detection(LintKind::ConflictingUtilities);
    if !duplicate && !conflict {
        return Vec::new();
    }
    let policy = conflict_policy(settings);
    let utilities: Vec<_> = style
        .supplies
        .iter()
        .filter(|supply| {
            supply.owner == style.root.identity
                && matches!(supply.supply.kind, SupplyKind::Utility { .. })
        })
        .collect();
    let declarations = declarations_by_site(style);
    let compared: Vec<_> = if conflict {
        utilities
            .iter()
            .map(|utility| UtilityDeclarations::new(site_declarations(utility, &declarations)))
            .collect()
    } else {
        Vec::new()
    };
    let targets = targets_by_site(&utilities);
    let mut findings = Vec::new();
    let mut reported = BTreeSet::new();
    for (index, current) in utilities.iter().enumerate() {
        let SupplyKind::Utility {
            candidate,
            contexts,
            ..
        } = &current.supply.kind
        else {
            continue;
        };
        for (previous_index, previous) in utilities[..index].iter().enumerate() {
            let SupplyKind::Utility {
                candidate: previous_candidate,
                contexts: previous_contexts,
                ..
            } = &previous.supply.kind
            else {
                continue;
            };
            if current.supply.site == previous.supply.site
                || !current.coexists(previous)
                || !contexts
                    .iter()
                    .any(|context| previous_contexts.contains(context))
            {
                continue;
            }
            let finding = if candidate == previous_candidate {
                if !duplicate {
                    continue;
                }
                duplicate_finding(
                    candidate,
                    current.supply.site.span,
                    previous.supply.site.span,
                )
            } else {
                // A utility under more conditions than the previous one overrides it
                // when they apply, as in `style("p-2", wide && "p-4")`.
                // `partial-utility-override` checks such overrides instead.
                if !conflict
                    || current.extends(previous)
                    || policy.ignores_utility(utility_name(candidate))
                    || policy.ignores_utility(utility_name(previous_candidate))
                {
                    continue;
                }
                let Some(conflict) = compare_utilities(
                    &compared[previous_index],
                    &compared[index],
                    relation(current, previous, &targets),
                    &policy,
                ) else {
                    continue;
                };
                conflict_finding(
                    &conflict,
                    (previous_candidate, previous.supply.site.span),
                    (candidate, current.supply.site.span),
                    ConflictSite::Style,
                    &policy,
                )
            };
            if reported.insert((
                previous.supply.site.clone(),
                current.supply.site.clone(),
                finding.kind(),
            )) {
                findings.push(finding);
            }
        }
    }
    findings
}

fn declarations_by_site<'s, 'a>(
    style: &'s ResolvedStyle<'a>,
) -> BTreeMap<&'s UseId, Vec<&'s ResolvedSupply<'a>>> {
    let mut declarations = BTreeMap::new();
    for supply in &style.supplies {
        if supply.owner == style.root.identity
            && matches!(
                supply.supply.kind,
                SupplyKind::Declaration {
                    provider: false,
                    ..
                }
            )
        {
            declarations
                .entry(&supply.supply.site)
                .or_insert_with(Vec::new)
                .push(supply);
        }
    }
    declarations
}

/// Returns the declarations of the direct utility `utility` in output order.
/// `declarations` holds the direct declarations of the call by their source occurrence.
fn site_declarations<'s>(
    utility: &'s ResolvedSupply<'_>,
    declarations: &BTreeMap<&UseId, Vec<&'s ResolvedSupply<'_>>>,
) -> impl Iterator<Item = &'s SupplyKind> {
    declarations
        .get(&utility.supply.site)
        .into_iter()
        .flatten()
        .copied()
        .filter(|supply| supply.shares_decisions(utility))
        .map(|supply| &supply.supply.kind)
}

/// Groups the direct utilities of a call by their source occurrence. A candidate with
/// several targets has one utility for each target.
fn targets_by_site<'s, 'a>(
    utilities: &[&'s ResolvedSupply<'a>],
) -> BTreeMap<&'s UseId, Vec<&'s ResolvedSupply<'a>>> {
    let mut targets = BTreeMap::new();
    for utility in utilities {
        targets
            .entry(&utility.supply.site)
            .or_insert_with(Vec::new)
            .push(*utility);
    }
    targets
}

/// Returns how the CSS of the direct utilities `current` and `previous` relates.
/// `targets` holds the result of [`targets_by_site`] for the call.
///
/// Several definitions of one candidate can have different places in the CSS, as
/// `@utility p-4` and the `p-4` of the package do. When they disagree about the order of
/// the two candidates, the relation does not claim that one candidate always applies.
fn relation(
    current: &ResolvedSupply<'_>,
    previous: &ResolvedSupply<'_>,
    targets: &BTreeMap<&UseId, Vec<&ResolvedSupply<'_>>>,
) -> UtilityRelation {
    let precedence = output_precedence(current, previous);
    let targets = |utility: &ResolvedSupply<'_>| {
        targets
            .get(&utility.supply.site)
            .into_iter()
            .flatten()
            .copied()
            .filter(|target| target.shares_decisions(utility))
            .collect::<Vec<_>>()
    };
    let previous_targets = targets(previous);
    let settled = targets(current).iter().all(|current| {
        previous_targets
            .iter()
            .all(|previous| output_precedence(current, previous) == precedence)
    });
    let same = current.shares_decisions(previous);
    UtilityRelation {
        precedence,
        current_applies: settled && (same || previous.extends(current)),
        previous_applies: settled && (same || current.extends(previous)),
    }
}

/// Returns `Greater` when the CSS of the utility `current` comes later than the CSS of
/// the utility `previous`, `Less` when it comes earlier, and `Equal` when the order is
/// unknown, as for utilities under independent conditions.
fn output_precedence(current: &ResolvedSupply<'_>, previous: &ResolvedSupply<'_>) -> Ordering {
    let (
        SupplyKind::Utility { precedence, .. },
        SupplyKind::Utility {
            precedence: previous_precedence,
            ..
        },
    ) = (&current.supply.kind, &previous.supply.kind)
    else {
        return Ordering::Equal;
    };
    if current.shares_decisions(previous) {
        precedence.compare(previous_precedence)
    } else if current.extends(previous) {
        Ordering::Greater
    } else if previous.extends(current) {
        Ordering::Less
    } else {
        Ordering::Equal
    }
}
