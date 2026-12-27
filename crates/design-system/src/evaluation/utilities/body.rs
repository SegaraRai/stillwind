//! Expansion of one CSS utility body into resolved declarations.
//!
//! A body may carry a selector, base declarations, conditional declarations, and a
//! parent selector wrapper. This module splits those apart and resolves each
//! declaration group independently, which is what lets one broad definition serve
//! several candidate spellings: a declaration whose typed placeholder does not match
//! the candidate is dropped while its siblings survive.
//!
//! A slash modifier is only accepted when a branch actually consumes it, so a color
//! branch cannot silently accept an opacity modifier by accident. Conditional rules are
//! emitted as authored, including support queries that the compatibility color path
//! adds as a second branch of one declaration.

use std::collections::HashSet;

use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{CssBanner, ValueType};
use stillwind_source::ReplaceText;
use stillwind_syntax::Value;

use super::super::context::ArbitraryValueCheck;
use super::super::values::reads_fraction;
use super::declarations::resolve_css_declarations;
use super::nested::{
    NestedUtilityAtRule, NestedUtilityRule, ParsedNestedUtilityRule, split_nested_conditions,
    split_utility_selector,
};
use super::resolve::{
    ResolvedUtilityTarget, UtilityArbitraryUse, UtilityDeclaration, UtilityTokenUse,
    declared_value, property_accepts,
};
use super::variables::VariableMismatch;
use crate::requirements::{PropertyRequirementError, take_property_requirements};
use crate::{CustomUtility, DefinitionOrigin, ThemeIndex, UtilityOrderMode};

/// A failed utility resolution caused by a malformed requirement in the matched
/// definition.
#[derive(Clone, Debug, thiserror::Error)]
#[error("utility `{name}`: {source}")]
pub struct UtilityResolutionError {
    /// Registered utility definition containing the directive.
    pub name: LeanStr,
    /// Syntax failure and its offset within the definition body.
    #[source]
    pub source: PropertyRequirementError,
}

/// CSS, ordering, and diagnostic records retained while resolving one candidate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::evaluation) struct UtilityResolution {
    /// Declaration records for the primary target before candidate priority. Nested and
    /// additional targets keep their own records.
    pub(in crate::evaluation) policy_declarations: Vec<UtilityDeclaration>,
    /// Source selections and value checks collected across the selected branches.
    pub(in crate::evaluation) diagnostic_data: UtilityResolutionDiagnosticData,
    /// Declarations for the matched selector, or for the utility itself.
    pub(in crate::evaluation) declaration: LeanStr,
    /// Explicit custom-property registration dependencies collected from requirement
    /// directives, independent of textual var references.
    pub(in crate::evaluation) required_properties: Vec<LeanStr>,
    /// Notices declared by the utility definitions that produced this resolution.
    pub(in crate::evaluation) banners: Vec<CssBanner>,
    /// Selector template from the body, when the body wrapped its declarations.
    pub(in crate::evaluation) selector: Option<LeanStr>,
    /// Conditional declarations to emit next to the base declaration.
    pub(in crate::evaluation) nested: Vec<NestedUtilityRule>,
    /// Extra selector targets produced by further overloads.
    pub(in crate::evaluation) additional: Vec<ResolvedUtilityTarget>,
    /// Authored position of the matched definition: its registration offset when the
    /// snapshot orders by authored position, otherwise its directive offset. `None`
    /// when the definition has no position, as for synthetic rules.
    pub(in crate::evaluation) position: Option<usize>,
    /// `(tw-sort: property)` value authored on the definition header, which replaces
    /// the resolved property indices when the snapshot selects Tailwind ordering.
    pub(in crate::evaluation) tw_sort: Option<LeanStr>,
}

impl UtilityResolution {
    /// Wraps `declaration`, a serialized declaration list without outer braces. The
    /// result has no selector, conditional rules, diagnostic records, or ordering.
    /// Policy checks recover ordinary declarations from this CSS when records are
    /// absent.
    pub(in crate::evaluation) fn plain(declaration: LeanString) -> Self {
        Self {
            policy_declarations: Vec::new(),
            diagnostic_data: UtilityResolutionDiagnosticData::default(),
            declaration: (declaration).into(),
            required_properties: Vec::new(),
            banners: Vec::new(),
            selector: None,
            nested: Vec::new(),
            additional: Vec::new(),
            position: None,
            tw_sort: None,
        }
    }
}

/// Selections and value checks retained while utility branches are resolved and merged.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(in crate::evaluation) struct UtilityResolutionDiagnosticData {
    /// Direct token names and implementation classifications grouped by their receiving
    /// declaration across all targets.
    pub(in crate::evaluation) token_uses: Vec<UtilityTokenUse>,
    /// Accepted arbitrary captures grouped by their receiving declaration across all
    /// targets.
    pub(in crate::evaluation) arbitrary_uses: Vec<UtilityArbitraryUse>,
    /// An unhinted arbitrary value that no definition accepted by grammar, emitted as
    /// written.
    pub(in crate::evaluation) invalid_value: Option<UtilityArbitraryUse>,
    /// True when no property grammar confirms that `invalid_value` is invalid, because
    /// only custom properties or declarations with substitution functions receive it.
    pub(in crate::evaluation) invalid_value_unchecked: bool,
    /// The first base declaration whose property grammar rejects it, among the
    /// declarations that receive no arbitrary value and no theme token, with the origin
    /// of its definition. Its value is the whole declared value.
    pub(in crate::evaluation) rejected_declaration: Option<(UtilityArbitraryUse, DefinitionOrigin)>,
    /// Type hints of the value types that the utility accepts, when `invalid_value`
    /// received a property chosen as a fallback between them; otherwise empty.
    pub(in crate::evaluation) fallback_type_hints: Vec<LeanStr>,
    /// A declaration that mixes a color with an alpha percentage outside `0%` to
    /// `100%`, with that percentage as its value.
    pub(in crate::evaluation) out_of_range_alpha: Option<UtilityArbitraryUse>,
    /// Value types that a definition selected for a `var()` value names in `[type]`
    /// hints or, without hints, declares for its theme namespaces.
    pub(in crate::evaluation) variable_value_types: Vec<ValueType>,
    /// Type hint of the selected definition and every type hint of the utility, when the
    /// value is one `var()` reference without a type hint and the utility accepts values
    /// of several types.
    pub(in crate::evaluation) untyped_variable_hints: Option<(LeanStr, Vec<LeanStr>)>,
    /// The known type of the `var()` value that `invalid_value` records, when the
    /// receiving property rejects that type.
    pub(in crate::evaluation) variable_mismatch: Option<VariableMismatch>,
}

impl UtilityResolutionDiagnosticData {
    /// Appends retained token uses and arbitrary captures from a less-specific branch.
    ///
    /// The caller must merge `branch` into the same declaration list and pass the
    /// decoded property names already supplied by the more-specific branch in
    /// `existing`. Base uses of those properties are discarded. Non-base uses are
    /// retained with their implementation classifications. A rejected declaration of
    /// `branch` is kept when `self` has none and its property is not in `existing`.
    /// Other checks in `branch` are not merged into `self`.
    pub(super) fn extend_shared_uses(&mut self, branch: Self, existing: &HashSet<&str>) {
        if self.rejected_declaration.is_none() {
            self.rejected_declaration = branch
                .rejected_declaration
                .filter(|(usage, _)| !existing.contains(usage.property.as_str()));
        }
        self.arbitrary_uses.extend(
            branch
                .arbitrary_uses
                .into_iter()
                .filter(|usage| !usage.base || !existing.contains(usage.property.as_str())),
        );
        self.token_uses.extend(
            branch
                .token_uses
                .into_iter()
                .filter(|usage| !usage.base || !existing.contains(usage.property.as_str())),
        );
    }

    /// Appends token and arbitrary uses from a branch with a different selector and
    /// marks each use as outside the base declaration list. Other checks in `branch`
    /// must be merged separately when the caller needs to retain them.
    pub(super) fn extend_non_base_uses(&mut self, branch: Self) {
        self.arbitrary_uses
            .extend(branch.arbitrary_uses.into_iter().map(|mut usage| {
                usage.base = false;
                usage
            }));
        self.token_uses
            .extend(branch.token_uses.into_iter().map(|mut usage| {
                usage.base = false;
                usage
            }));
    }
}

/// Resolves one definition body against a candidate name and modifier. `utility` must
/// belong to `theme` or its Stillwind definitions.
///
/// `arbitrary_check` selects how typed domains check arbitrary values without a type
/// hint. Returns [`None`] when the body uses `@slot` (that is a variant, not a
/// utility), when the candidate carries a modifier no branch consumes, or when no
/// declaration group matches.
///
/// # Errors
///
/// Returns a malformed property requirement with its definition name and byte offset.
#[allow(clippy::too_many_lines)]
pub(in crate::evaluation) fn resolve_css_utility_body(
    utility: &CustomUtility,
    name: &str,
    modifier: Option<&Value>,
    theme: &ThemeIndex,
    arbitrary_check: ArbitraryValueCheck,
) -> Result<Option<UtilityResolution>, UtilityResolutionError> {
    let Some(prepared) = theme.programs().body(&utility.body) else {
        return Ok(None);
    };
    let body = prepared.as_ref().map_err(|source| UtilityResolutionError {
        name: utility.name.to_lean_str(),
        source: *source,
    })?;
    Ok(body.as_ref().and_then(|body| {
        let mut resolution =
            resolve_valid_utility_body(utility, name, modifier, theme, body, arbitrary_check)?;
        resolution.diagnostic_data.rejected_declaration =
            rejected_declaration(&resolution).map(|usage| (usage, utility.origin.clone()));
        Some(resolution)
    }))
}

/// Returns the first base declaration of `resolution` that receives no arbitrary value
/// and no theme token and that the grammar of its property rejects. Declarations that
/// [`property_accepts`] cannot check are skipped.
fn rejected_declaration(resolution: &UtilityResolution) -> Option<UtilityArbitraryUse> {
    let data = &resolution.diagnostic_data;
    resolution
        .policy_declarations
        .iter()
        .filter(|declaration| declaration.base)
        .find_map(|declaration| {
            let property = &declaration.property;
            let receives = data
                .arbitrary_uses
                .iter()
                .any(|usage| usage.base && usage.property == *property)
                || data
                    .token_uses
                    .iter()
                    .any(|usage| usage.base && usage.property == *property);
            let value = declared_value(&declaration.value);
            (!receives && property_accepts(property, value) == Some(false)).then(|| {
                UtilityArbitraryUse {
                    base: true,
                    property: property.clone(),
                    value: value.into(),
                    color: false,
                }
            })
        })
}

/// Structural utility syntax retained by the immutable evaluator.
#[derive(Debug)]
pub(in crate::evaluation) struct PreparedUtilityBody {
    body: LeanStr,
    selector: Option<LeanStr>,
    parent_body: Option<LeanStr>,
    nested: Vec<ParsedNestedUtilityRule>,
    required_properties: Vec<LeanStr>,
    consumes_modifier: bool,
    /// Whether the value and the modifier of a candidate must form one fraction, because
    /// nothing else in the body reads the modifier.
    requires_fraction: bool,
    /// Whether the body reads the value of a candidate.
    reads_value: bool,
}

impl PreparedUtilityBody {
    /// Parses the definition body `text` and replaces its build-time functions with the
    /// tokens of `theme`.
    ///
    /// Returns `Ok(None)` for a body that defines no utility: a variant body with
    /// `@slot`, a body with a malformed theme reference, a body whose last `--value()`
    /// stands in a declaration that has no value, or a body whose rules cannot be split.
    ///
    /// # Errors
    ///
    /// Returns a malformed property requirement with its byte offset in `text`.
    pub(in crate::evaluation) fn parse(
        text: &str,
        theme: &ThemeIndex,
    ) -> Result<Option<Self>, PropertyRequirementError> {
        if text.contains("@slot") {
            return Ok(None);
        }
        let (text, required_properties) = take_property_requirements(text)?;
        let text = if text.contains("--stillwind-builtin-token(") {
            theme.lower_builtin_tokens(&text)
        } else {
            text
        };
        let text = match theme.lower_css_functions(&text) {
            // Without a `--value()`, the body would accept every value of a candidate.
            Ok(Some(lowered)) if text.contains("--value(") && !lowered.contains("--value(") => {
                return Ok(None);
            }
            Ok(lowered) => lowered.unwrap_or(text),
            Err(_) => return Ok(None),
        };
        let Some((selector, direct, parent_body)) = split_utility_selector(&text) else {
            return Ok(None);
        };
        let Some((body, nested)) = split_nested_conditions(direct) else {
            return Ok(None);
        };
        let bodies = || {
            std::iter::once(body.as_str())
                .chain(nested.iter().map(|rule| rule.body.as_str()))
                .chain(parent_body)
        };
        let reads_modifier = bodies().any(|body| body.contains("--modifier"));
        let reads_fraction = bodies().any(reads_fraction);
        let reads_value = bodies().any(|body| body.contains("--value"));
        Ok(Some(Self {
            body: (body).into(),
            selector: selector.map(Into::into),
            parent_body: (parent_body.map(LeanString::from)).map(Into::into),
            nested,
            required_properties,
            consumes_modifier: reads_modifier || reads_fraction,
            requires_fraction: reads_fraction && !reads_modifier,
            reads_value,
        }))
    }

    pub(in crate::evaluation) fn declaration_groups(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.body.as_str())
            .chain(self.parent_body.as_deref())
            .chain(self.nested.iter().map(|rule| rule.body.as_str()))
    }
}

/// Evaluates a prepared body for `utility` and returns the retained targets.
///
/// `prepared` must represent `utility.body` in `theme`. `name` and `modifier` identify
/// the candidate, and `arbitrary_check` controls value acceptance. The definition's
/// implementation descriptor classifies fixed declarations in every retained target.
/// Returns `None` when a required branch or modifier does not match, or no target
/// remains. The branches of a package definition must match on their own. In another
/// definition, declarations that do not match are left out, and the requirements apply to
/// the whole body, as in Tailwind. The inputs are unchanged.
#[allow(clippy::too_many_lines)] // One definition body resolves base, nested, and parent branches.
fn resolve_valid_utility_body(
    utility: &CustomUtility,
    name: &str,
    modifier: Option<&Value>,
    theme: &ThemeIndex,
    prepared: &PreparedUtilityBody,
    arbitrary_check: ArbitraryValueCheck,
) -> Option<UtilityResolution> {
    let body = &prepared.body;
    let nested = &prepared.nested;
    let selector = prepared.selector.clone();
    let parent_body = prepared.parent_body.as_deref();
    let required_properties = prepared.required_properties.clone();
    // In a stylesheet's `@utility`, Tailwind accepts only the listed types. A definition in a
    // plugin's CSS has no counterpart in Tailwind.
    let strict_types = utility.position.is_none() && !utility.plugin;
    let package = utility.position.is_some();
    let resolve = |body: &str, color_compatibility| {
        resolve_css_declarations(
            body,
            utility.name.as_str(),
            name,
            modifier,
            theme,
            package,
            color_compatibility,
            arbitrary_check,
            utility.implementation,
            modifier.is_some() && prepared.requires_fraction,
            strict_types,
        )
    };
    if (utility.role.typed || strict_types) && arbitrary_check == ArbitraryValueCheck::WellFormed {
        return None;
    }
    // As in Tailwind, a wildcard definition of a stylesheet must read the value, because it
    // would accept every value otherwise.
    if !package && utility.name.ends_with('*') && !prepared.reads_value {
        return None;
    }
    // A slash modifier is meaningful only when a branch explicitly consumes it. This
    // prevents a broad base branch (for example `bg-*`'s color declaration) from
    // accepting `bg-red-500/not-an-opacity` merely because another overload happened to
    // define modifiers. Fractions are the one exception: their slash is deliberately
    // reassembled by `--fraction()`.
    let consumes_modifier = prepared.consumes_modifier;
    if modifier.is_some() && !consumes_modifier {
        return None;
    }
    let declarations = resolve(body, true)?;
    let mut requirements = declarations.requirements;
    let mut matches = declarations.matches;
    let policy_declarations = declarations.policy_declarations;
    let mut out_of_range_alpha = declarations.diagnostic_data.out_of_range_alpha;
    let mut token_uses = declarations.diagnostic_data.token_uses;
    let mut arbitrary_uses = declarations.diagnostic_data.arbitrary_uses;
    let declaration = declarations.base;
    let mut modifier_resolved =
        body.contains("--modifier(") || body.contains("--modifier-map(") || reads_fraction(body);
    let mut resolved_nested = Vec::new();
    for modern in declarations.compat_modern {
        resolved_nested.push(NestedUtilityRule {
            policy_declarations: modern.policy_declarations,
            compatibility: true,
            at_rule: NestedUtilityAtRule::Supports,
            condition: modern.condition.to_lean_str(),
            parent: None,
            declaration: modern.declaration,
            inside: true,
        });
    }
    for ParsedNestedUtilityRule {
        at_rule,
        condition,
        body,
    } in nested
    {
        // The rule expands to nothing when the theme has no token for its condition.
        requirements.value |= body.contains("--value(");
        for (condition, body) in expand_theme_wildcard_nested(condition, body, theme) {
            let uses_modifier = body.contains("--modifier(")
                || body.contains("--modifier-map(")
                || reads_fraction(&body);
            let color_compatibility =
                *at_rule != NestedUtilityAtRule::Supports || !condition.contains("color-mix(");
            let Some(declarations) = resolve(&body, color_compatibility) else {
                continue;
            };
            requirements.merge(declarations.requirements);
            matches.merge(declarations.matches);
            let declaration = declarations.base;
            if out_of_range_alpha.is_none() {
                out_of_range_alpha =
                    declarations
                        .diagnostic_data
                        .out_of_range_alpha
                        .map(|mut usage| {
                            usage.base = false;
                            usage
                        });
            }
            arbitrary_uses.extend(declarations.diagnostic_data.arbitrary_uses.into_iter().map(
                |mut usage| {
                    usage.base = false;
                    usage
                },
            ));
            token_uses.extend(declarations.diagnostic_data.token_uses.into_iter().map(
                |mut usage| {
                    usage.base = false;
                    usage
                },
            ));
            if !declaration.is_empty() {
                modifier_resolved |= uses_modifier;
                resolved_nested.push(NestedUtilityRule {
                    policy_declarations: declarations.policy_declarations,
                    compatibility: false,
                    at_rule: *at_rule,
                    condition: condition.to_lean_str(),
                    parent: None,
                    declaration: (declaration).into(),
                    inside: true,
                });
                for modern in declarations.compat_modern {
                    resolved_nested.push(NestedUtilityRule {
                        policy_declarations: modern.policy_declarations,
                        compatibility: true,
                        at_rule: NestedUtilityAtRule::Supports,
                        condition: modern.condition.to_lean_str(),
                        parent: Some((*at_rule, condition.to_lean_str())),
                        declaration: modern.declaration,
                        inside: true,
                    });
                }
            }
        }
    }
    let parent = match parent_body {
        Some(body) => {
            let parent = resolve(body, true)?;
            requirements.merge(parent.requirements);
            matches.merge(parent.matches);
            modifier_resolved |= body.contains("--modifier(")
                || body.contains("--modifier-map(")
                || reads_fraction(body);
            Some(parent)
        }
        None => None,
    };
    if package {
        if modifier.is_some() && !modifier_resolved {
            return None;
        }
    } else if !requirements.met_by(matches, modifier.is_none()) {
        return None;
    }
    if let Some(parent) = parent {
        for usage in &mut token_uses {
            usage.base = false;
        }
        for usage in &mut arbitrary_uses {
            usage.base = false;
        }
        arbitrary_uses.extend(parent.diagnostic_data.arbitrary_uses);
        if let Some(usage) = &mut out_of_range_alpha {
            usage.base = false;
        }
        out_of_range_alpha = parent
            .diagnostic_data
            .out_of_range_alpha
            .or(out_of_range_alpha);
        token_uses.extend(parent.diagnostic_data.token_uses);
        let parent_declaration = parent.base;
        let parent_nested: Vec<_> = parent
            .compat_modern
            .into_iter()
            .map(|modern| NestedUtilityRule {
                policy_declarations: modern.policy_declarations,
                compatibility: true,
                at_rule: NestedUtilityAtRule::Supports,
                condition: modern.condition.to_lean_str(),
                parent: None,
                declaration: modern.declaration,
                inside: true,
            })
            .collect();
        let has_target = !declaration.is_empty() || !resolved_nested.is_empty();
        if package && !has_target {
            return None;
        }
        let additional: Vec<_> = has_target
            .then(|| ResolvedUtilityTarget {
                policy_declarations,
                declaration: (declaration).into(),
                selector,
                nested: resolved_nested,
                order: None,
            })
            .into_iter()
            .collect();
        (!parent_declaration.is_empty() || !additional.is_empty()).then_some(UtilityResolution {
            policy_declarations: parent.policy_declarations,
            diagnostic_data: UtilityResolutionDiagnosticData {
                token_uses,
                arbitrary_uses,
                out_of_range_alpha,
                ..UtilityResolutionDiagnosticData::default()
            },
            required_properties,
            banners: utility.banners.clone(),
            declaration: (parent_declaration).into(),
            selector: None,
            nested: parent_nested,
            additional,
            position: match theme.utility_order() {
                UtilityOrderMode::Authored => theme
                    .utility_positions()
                    .get(utility.name.as_str())
                    .copied(),
                UtilityOrderMode::Tailwind => utility.position,
            },
            tw_sort: utility.tw_sort.clone(),
        })
    } else {
        (!declaration.is_empty() || !resolved_nested.is_empty()).then_some(UtilityResolution {
            policy_declarations,
            diagnostic_data: UtilityResolutionDiagnosticData {
                token_uses,
                arbitrary_uses,
                out_of_range_alpha,
                ..UtilityResolutionDiagnosticData::default()
            },
            required_properties,
            banners: utility.banners.clone(),
            declaration: (declaration).into(),
            selector,
            nested: resolved_nested,
            additional: Vec::new(),
            position: match theme.utility_order() {
                UtilityOrderMode::Authored => theme
                    .utility_positions()
                    .get(utility.name.as_str())
                    .copied(),
                UtilityOrderMode::Tailwind => utility.position,
            },
            tw_sort: utility.tw_sort.clone(),
        })
    }
}

/// Expands a conditional whose prelude names a theme namespace pattern into one rule
/// per active token, ordered as [`breakpoint_sort_key`] describes.
///
/// This is how a wildcard definition such as `max-w-*` learns its variants from the
/// theme.
fn expand_theme_wildcard_nested(
    condition: &str,
    body: &str,
    theme: &ThemeIndex,
) -> Vec<(LeanString, LeanString)> {
    let marker_start = condition.find("--value(--");
    let Some(marker_start) = marker_start else {
        return vec![(condition.to_lean_string(), body.to_lean_string())];
    };
    let Some(marker_end) = condition[marker_start..].find(')') else {
        return vec![(condition.to_lean_string(), body.to_lean_string())];
    };
    let marker_end = marker_start + marker_end + 1;
    let marker = &condition[marker_start..marker_end];
    let Some(namespace) = marker
        .strip_prefix("--value(--")
        .and_then(|value| value.strip_suffix("-*)"))
        .and_then(|name| theme.namespaces().get(name))
    else {
        return vec![(condition.to_lean_string(), body.to_lean_string())];
    };
    let mut tokens = theme
        .tokens_in(&namespace.name)
        .into_iter()
        .map(|(_, token)| token)
        .collect::<Vec<_>>();
    tokens.sort_by(|left, right| {
        breakpoint_sort_key(&theme.condition_value(left))
            .partial_cmp(&breakpoint_sort_key(&theme.condition_value(right)))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    tokens
        .into_iter()
        .map(|token| {
            let value = theme.condition_value(token);
            (
                condition.replace_text(marker, &value),
                body.replace_text(marker, &value),
            )
        })
        .collect()
}

/// Sort key of a breakpoint, as Tailwind orders them: first the unit, or the name of the
/// function that the value starts with, and then the number.
///
/// The number is NaN for a function, so values of one function compare as equal and keep
/// the order of their tokens.
fn breakpoint_sort_key(value: &str) -> (LeanString, f64) {
    let value = value.trim();
    if let Some((function, _)) = value.split_once('(') {
        return (function.to_lean_string(), f64::NAN);
    }
    let unit = value
        .chars()
        .filter(|character| !character.is_ascii_digit() && *character != '.')
        .collect();
    let number = value
        .trim_end_matches(|character: char| !character.is_ascii_digit())
        .parse()
        .unwrap_or(f64::NAN);
    (unit, number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoints_sort_by_unit_before_their_number() {
        let mut values = [
            "40rem",
            "calc(1px + 1rem)",
            "1600px",
            "48em",
            "30px",
            "8rem",
        ];
        values.sort_by(|left, right| {
            breakpoint_sort_key(left)
                .partial_cmp(&breakpoint_sort_key(right))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        assert_eq!(
            values,
            [
                "calc(1px + 1rem)",
                "48em",
                "30px",
                "1600px",
                "8rem",
                "40rem"
            ]
        );
    }
}
