//! Comparison of two utility candidates for `conflicting-utilities`.
//!
//! Callers in [`crate::style_analysis`] and the stylesheet lint collect the emitted
//! declarations of both candidates and the order of their CSS. [`compare_utilities`]
//! returns the competing properties and the candidate that has no effect.
//! [`ComparedCandidate`] collects both inputs for candidates of one container.
//! [`conflict_finding`] turns the result into a finding, with notes that explain the
//! overlap from W3C Webref property data, the rule settings, and the way to override a
//! utility at the place of the finding. [`duplicate_finding`] returns the finding of
//! `duplicate-utility`, which the same callers report.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use lean_string::{LeanStr, ToLeanStr};

use stillwind_css::{
    custom_property_references, properties_interfere_in, property_covers, reads_written_value,
    writing_mode_group,
};
use stillwind_design_system::ThemeIndex;
use stillwind_diagnostics::{
    ConflictSide, ConflictingUtilitiesConfig, Label, LabelScope, LintConfig, LintDiagnostic,
    LintFinding, LintKind, LintSettings,
};
use stillwind_source::{JoinText, Span};

use crate::compiler::{CompiledUtility, UtilityPrecedence, collect_utility_declarations};
use crate::identifiers::{DEFAULT_HASH_LENGTH, GeneratorSet, IdentifierContext, IdentifierMode};
use crate::style_analysis::{DeclarationValue, RuleContext, SupplyKind};

/// Returns the `conflicting-utilities` policy of `settings`, or the rule defaults when
/// `settings` does not configure the rule.
pub(crate) fn conflict_policy(settings: &LintSettings) -> ConflictingUtilitiesConfig {
    match settings.get(LintKind::ConflictingUtilities) {
        Some(LintConfig::ConflictingUtilities(config)) => config.clone(),
        _ => ConflictingUtilitiesConfig::default(),
    }
}

/// One declaration of a utility as emission writes it.
#[derive(Clone, Copy)]
struct Declared<'a> {
    property: &'a LeanStr,
    /// CSS value, including any priority suffix.
    value: &'a str,
    important: bool,
    context: &'a RuleContext,
}

/// The declarations of one utility that decide its result.
pub(crate) struct UtilityDeclarations<'a>(Vec<Declared<'a>>);

impl<'a> UtilityDeclarations<'a> {
    /// Collects the CSS declarations of `supplies`, which must hold the declarations of
    /// one utility in output order. Other supplies are ignored.
    ///
    /// A declaration that a later declaration of the utility replaces in the same rule
    /// context is left out. `@apply text-lg; line-height: 1;` therefore sets the line
    /// height only once.
    pub(crate) fn new(supplies: impl IntoIterator<Item = &'a SupplyKind>) -> Self {
        let mut declared: Vec<Declared<'a>> = Vec::new();
        for supply in supplies {
            let SupplyKind::Declaration {
                property,
                value: DeclarationValue::Css(value),
                important,
                context,
                provider: false,
                ..
            } = supply
            else {
                continue;
            };
            let next = Declared {
                property,
                value,
                important: *important,
                context,
            };
            declared.retain(|earlier| {
                earlier.property != next.property
                    || earlier.context != next.context
                    || earlier.important && !next.important
            });
            declared.push(next);
        }
        Self(declared)
    }

    /// Returns the value that the utility assigns to the custom property `name` in
    /// `context`.
    fn custom_value(&self, name: &str, context: &RuleContext) -> Option<&'a str> {
        self.0
            .iter()
            .find(|declared| declared.property == name && declared.context == context)
            .map(|declared| declared.value)
    }

    /// Returns whether the utility only adjusts the custom property `name` that `target`
    /// reads in `context`, as [`adjusts_variable`] describes.
    fn adjusts(&self, name: &str, target: &Self, context: &RuleContext) -> bool {
        adjusts_variable(
            name,
            self.0.iter().map(|declared| declared.property.as_str()),
            target
                .0
                .iter()
                .filter(|declared| declared.context == context)
                .map(|declared| (declared.property.as_str(), declared.value)),
        )
    }

    /// Returns whether `other` overrides every declaration of this utility when both
    /// apply. `later` tells whether the CSS of `other` comes later.
    fn is_overridden_by(&self, other: &Self, later: bool) -> bool {
        !self.0.is_empty()
            && self.0.iter().all(|lost| {
                other.0.iter().any(|winner| {
                    winner.context == lost.context
                        && (winner.property == lost.property
                            || property_covers(winner.property, lost.property))
                        && match (winner.important, lost.important) {
                            (true, false) => true,
                            (false, true) => false,
                            _ => later,
                        }
                })
            })
    }

    /// Returns whether the utility sets a property that `other` does not set in the same
    /// rule context.
    fn sets_more_than(&self, other: &Self) -> bool {
        self.0.iter().any(|declared| {
            !other.0.iter().any(|set| {
                set.context == declared.context
                    && (set.property == declared.property
                        || property_covers(set.property, declared.property))
            })
        })
    }

    fn has_important(&self) -> bool {
        self.0.iter().any(|declared| declared.important)
    }
}

/// How the CSS of two utilities relates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UtilityRelation {
    /// `Greater` when the CSS of the current utility comes later than the CSS of the
    /// previous one, `Less` when it comes earlier, and `Equal` when the order is
    /// unknown.
    pub(crate) precedence: Ordering,
    /// Whether the current utility applies whenever the previous one does. Must be false
    /// when `precedence` does not hold for every rule of both utilities.
    pub(crate) current_applies: bool,
    /// Whether the previous utility applies whenever the current one does, with the
    /// restriction of `current_applies`.
    pub(crate) previous_applies: bool,
}

/// Competing declarations of two utilities.
#[derive(Debug)]
pub(crate) struct UtilityConflict {
    /// Competing properties; never empty.
    pub(crate) properties: PropertyPairs,
    /// The utility whose declarations are all overridden, when the relation proves it.
    overridden: Option<ConflictSide>,
    /// Whether the overriding utility also sets other properties and does not win only
    /// because it has `!important`. A layer after it can then override it in part.
    partly_replaceable: bool,
    /// Whether every pair of competing declarations sets the same value, as `px-4` and
    /// `pl-4` do. The result then does not depend on which utility wins.
    pub(crate) same_values: bool,
}

/// The emitted CSS of one candidate, for comparison with the other candidates of the
/// same container.
pub(crate) struct ComparedCandidate {
    /// Declarations of every target.
    supplies: Vec<SupplyKind>,
    /// Place of each target.
    precedences: Vec<UtilityPrecedence>,
}

impl ComparedCandidate {
    /// Collects the CSS of `utilities`, the targets of one candidate that `theme`
    /// resolved. A target whose names cannot be generated adds nothing, because
    /// compilation reports it.
    pub(crate) fn new(utilities: &[CompiledUtility], theme: &ThemeIndex) -> Self {
        // The names of conditional helpers do not change which declarations compete.
        let identifiers = IdentifierContext::new(
            GeneratorSet::default(),
            IdentifierMode::Release,
            DEFAULT_HASH_LENGTH,
        );
        let mut supplies = Vec::new();
        for utility in utilities {
            let _ = collect_utility_declarations(
                utility,
                theme,
                &identifiers,
                false,
                None,
                &mut Vec::new(),
                &mut supplies,
            );
        }
        Self {
            supplies,
            precedences: utilities
                .iter()
                .map(|utility| UtilityPrecedence::in_application(utility, theme))
                .collect(),
        }
    }

    /// Compares this candidate with `previous`, which is written before it, as
    /// [`compare_utilities`] describes. Both candidates must always apply together.
    pub(crate) fn compare(
        &self,
        previous: &Self,
        policy: &ConflictingUtilitiesConfig,
    ) -> Option<UtilityConflict> {
        let mut orders = self.precedences.iter().flat_map(|current| {
            previous
                .precedences
                .iter()
                .map(|previous| current.compare(previous))
        });
        let precedence = orders.next().unwrap_or(Ordering::Equal);
        // Several definitions of one candidate can have different places.
        let settled = orders.all(|order| order == precedence);
        compare_utilities(
            &UtilityDeclarations::new(&previous.supplies),
            &UtilityDeclarations::new(&self.supplies),
            UtilityRelation {
                precedence,
                current_applies: settled,
                previous_applies: settled,
            },
            policy,
        )
    }
}

/// Compares the utilities `previous` and `current`, whose sources appear in this order.
///
/// Two declarations compete when they set interfering properties in one rule context
/// with different values. With `allow_shorthand_overrides`, a shorthand and a property
/// that it covers do not compete. A logical property and a physical property compete
/// only when they set one physical side in one of the configured writing modes. A
/// declaration that reads the value of the other one, and a later utility that only
/// adjusts a custom property of the other one, do not compete. Returns `None` when no
/// declarations compete. The caller applies the `ignored_utilities` option.
pub(crate) fn compare_utilities(
    previous: &UtilityDeclarations<'_>,
    current: &UtilityDeclarations<'_>,
    relation: UtilityRelation,
    policy: &ConflictingUtilitiesConfig,
) -> Option<UtilityConflict> {
    let mut properties = PropertyPairs::new();
    let mut same_values = true;
    for a in &current.0 {
        for b in &previous.0 {
            let (ap, bp) = (a.property, b.property);
            if a.context != b.context
                || !properties_interfere_in(ap, bp, &policy.writing_modes)
                || ap == bp && a.value == b.value && a.important == b.important
                || policy.allow_shorthand_overrides
                    && (property_covers(ap, bp) || property_covers(bp, ap))
                || reads_written_value(ap, a.value, bp, b.value, |name| {
                    previous.custom_value(name, b.context)
                })
                || reads_written_value(bp, b.value, ap, a.value, |name| {
                    current.custom_value(name, a.context)
                })
                || ap == bp
                    && a.important == b.important
                    && match relation.precedence {
                        Ordering::Greater => current.adjusts(ap, previous, a.context),
                        Ordering::Less => previous.adjusts(ap, current, a.context),
                        Ordering::Equal => false,
                    }
            {
                continue;
            }
            same_values &= a.value == b.value && a.important == b.important;
            properties.insert((bp.clone(), ap.clone()));
        }
    }
    if properties.is_empty() {
        return None;
    }
    let overridden = if relation.current_applies
        && previous.is_overridden_by(current, relation.precedence.is_gt())
    {
        Some(ConflictSide::Previous)
    } else if relation.previous_applies
        && current.is_overridden_by(previous, relation.precedence.is_lt())
    {
        Some(ConflictSide::Current)
    } else {
        None
    };
    let partly_replaceable = overridden.is_some_and(|side| {
        let (loser, winner) = match side {
            ConflictSide::Previous => (previous, current),
            ConflictSide::Current => (current, previous),
        };
        (loser.has_important() || !winner.has_important()) && winner.sets_more_than(loser)
    });
    Some(UtilityConflict {
        properties,
        overridden,
        partly_replaceable,
        same_values,
    })
}

/// Where the candidates of a conflict are written, which decides how one of them can
/// override the other.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ConflictSite {
    /// Direct utilities of one `style()` call.
    Style,
    /// Utilities of one `@apply` statement.
    Application,
}

/// Returns the finding for `conflict` between `previous` and `current`, pairs of a
/// candidate and its source span. The finding covers `current` and labels `previous`.
pub(crate) fn conflict_finding(
    conflict: &UtilityConflict,
    (previous, previous_span): (&str, Span),
    (current, current_span): (&str, Span),
    site: ConflictSite,
    policy: &ConflictingUtilitiesConfig,
) -> LintFinding {
    let mut finding = LintFinding::new(
        LintDiagnostic::ConflictingUtilities {
            previous: previous.into(),
            utility: current.into(),
            properties: describe_overlaps(&conflict.properties),
            overridden: conflict.overridden,
        },
        current_span,
    );
    label_previous(&mut finding, previous_span);
    if let Some(side) = conflict.overridden {
        let (loser, winner) = match side {
            ConflictSide::Previous => (previous, current),
            ConflictSide::Current => (current, previous),
        };
        finding.info.notes.push(if conflict.partly_replaceable {
            override_note(loser, winner, site)
        } else {
            format_args!("remove `{loser}`, or remove `{winner}` to apply `{loser}`").to_lean_str()
        });
    }
    finding.info.notes.extend(conflict_notes(
        &conflict.properties,
        // The option cannot give an overridden utility an effect.
        policy.allow_shorthand_overrides || conflict.overridden.is_some(),
    ));
    finding
}

/// Returns the `duplicate-utility` finding for `utility` at `span`, which repeats the
/// candidate at `previous_span`.
pub(crate) fn duplicate_finding(utility: &str, span: Span, previous_span: Span) -> LintFinding {
    let mut finding = LintFinding::new(
        LintDiagnostic::DuplicateUtility {
            utility: utility.into(),
        },
        span,
    );
    label_previous(&mut finding, previous_span);
    finding
}

fn label_previous(finding: &mut LintFinding, span: Span) {
    finding.info.labels.push(Label {
        scope: LabelScope::Range,
        span,
        message: Some("previous utility".into()),
    });
}

/// Returns the note about a utility `loser` that has no effect, because `winner` sets
/// the same properties and others later.
fn override_note(loser: &str, winner: &str, site: ConflictSite) -> LeanStr {
    match site {
        ConflictSite::Style => format_args!(
            "remove `{loser}` if you do not need it; to override `{winner}`, store \
             `style(\"{winner}\")` in a variable, and pass the variable and `{loser}` to another \
             `style()` call"
        )
        .to_lean_str(),
        ConflictSite::Application => format_args!(
            "remove `{loser}` if you do not need it; to override `{winner}`, write the \
             declarations of `{loser}` after the `@apply` statement"
        )
        .to_lean_str(),
    }
}

/// Competing declarations of two candidates, as `(previous property, current property)`.
pub(crate) type PropertyPairs = BTreeSet<(LeanStr, LeanStr)>;

/// Returns whether a utility only adjusts the custom property `name` of another utility,
/// as `space-x-reverse` adjusts `--tw-space-x-reverse` of `space-x-4`.
///
/// This holds when every property in `adjuster` is a custom property, and a declaration
/// in `target` other than that of `name` refers to `name`. `adjuster` must hold the
/// properties of the utility that sets `name` last, and `target` the declarations of the
/// other utility under the same selector and conditions, as properties and values. The
/// caller must check that the CSS of the adjusting utility comes later with the same
/// priority, because otherwise it has no effect.
fn adjusts_variable<'a>(
    name: &str,
    adjuster: impl IntoIterator<Item = &'a str>,
    target: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> bool {
    name.starts_with("--")
        && adjuster
            .into_iter()
            .all(|property| property.starts_with("--"))
        && target.into_iter().any(|(property, value)| {
            property != name && custom_property_references(value).contains(name)
        })
}

/// Returns the property list of the message, with `a` for one property that both
/// candidates set and `b and a` for interfering properties, in set order.
fn describe_overlaps(pairs: &PropertyPairs) -> LeanStr {
    pairs
        .iter()
        .map(|(previous, current)| {
            if previous == current {
                previous.clone()
            } else {
                format_args!("{previous} and {current}").to_lean_str()
            }
        })
        .collect::<Vec<_>>()
        .join_text(", ")
        .into()
}

/// Returns notes that explain the overlap of `pairs`, which must be non-empty.
/// `allow_shorthand_overrides` is the rule option that was in effect.
///
/// When every pair is a shorthand and a property that it covers, the note names the
/// option that allows the pair. Otherwise, each pair that overlaps only through a
/// Webref logical group receives a note that names the group.
fn conflict_notes(pairs: &PropertyPairs, allow_shorthand_overrides: bool) -> Vec<LeanStr> {
    if !allow_shorthand_overrides
        && pairs.iter().all(|(previous, current)| {
            property_covers(previous, current) || property_covers(current, previous)
        })
    {
        return vec![
            "set `allowShorthandOverrides` of `conflicting-utilities` to let a longhand utility \
             override part of a shorthand utility"
                .into(),
        ];
    }
    let mut notes = Vec::new();
    for (previous, current) in pairs {
        if property_covers(previous, current) || property_covers(current, previous) {
            continue;
        }
        if let Some(group) = writing_mode_group(previous, current) {
            let note = writing_mode_note(previous, current, group);
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
    }
    notes
}

/// Returns the note for `previous` and `current`, properties that overlap only through
/// the Webref logical group `group`. [`crate::DesignSystemQuery::explain_conflicts`]
/// finds this note again to append a replacement.
pub(crate) fn writing_mode_note(previous: &str, current: &str, group: &str) -> LeanStr {
    format_args!(
        "`{previous}` and `{current}` overlap through the `{group}` logical group, so the writing mode decides which sides they share; set both with logical properties or both with physical properties"
    )
    .to_lean_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(items: &[(&str, &str)]) -> PropertyPairs {
        items
            .iter()
            .map(|(previous, current)| ((*previous).into(), (*current).into()))
            .collect()
    }

    #[test]
    fn names_the_shorthand_option_only_when_it_would_allow_every_pair() {
        assert_eq!(
            conflict_notes(&pairs(&[("margin", "margin-block-end")]), false),
            [
                "set `allowShorthandOverrides` of `conflicting-utilities` to let a longhand \
                 utility override part of a shorthand utility"
            ]
        );
        assert_eq!(
            conflict_notes(&pairs(&[("margin", "margin-block-end")]), true),
            [] as [&str; 0]
        );
        assert_eq!(
            conflict_notes(&pairs(&[("padding", "padding")]), false),
            [] as [&str; 0]
        );
    }

    #[test]
    fn names_the_logical_group_of_a_writing_mode_overlap() {
        assert_eq!(
            conflict_notes(&pairs(&[("padding-inline", "padding-top")]), false),
            [
                "`padding-inline` and `padding-top` overlap through the `padding` logical \
                 group, so the writing mode decides which sides they share; set both with \
                 logical properties or both with physical properties"
            ]
        );
        assert_eq!(
            conflict_notes(&pairs(&[("line-height", "line-height")]), false),
            [] as [&str; 0]
        );
    }
}
