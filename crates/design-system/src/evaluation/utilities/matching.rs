//! Candidate-to-branch matching and branch merging.
//!
//! As in Tailwind, every definition of a name contributes: a project `@utility` adds to
//! a `@stillwind-utility` of the same name instead of replacing it. The definitions are
//! evaluated in Tailwind's registration order, `@stillwind-utility` definitions first,
//! then plugin registrations, then the stylesheet's `@utility` definitions, and each
//! one that resolves is emitted in that order. Within one registry, every matching
//! definition is a typed declaration branch, and a candidate selects the branches whose
//! value domains accept it.
//!
//! Ordering is by branch specificity: an exact name outranks a wildcard, and a wildcard
//! with typed arbitrary or theme domains outranks a generic one. When an exact
//! definition exists, wildcard overloads are alternative grammar branches rather than
//! extra declarations for the same spelling.

use std::cmp::Ordering;
use std::collections::HashSet;

use cssparser::{Parser, Token};
use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{
    ValueType, declaration_ranges, is_important, parse_structure, split_top_level,
};
use stillwind_syntax::{
    Utility, Value, decode_arbitrary_value, parse_candidate, utility_registration_key,
};

use super::super::context::ArbitraryValueCheck;
use super::super::values::{
    body_token, expand_placeholder, named_value_source, theme_domain_pattern,
};
use super::body::{UtilityResolution, UtilityResolutionError, resolve_css_utility_body};
use super::nested::{NestedUtilityRule, contains_selector};
use super::order::{UtilityOrder, UtilityPropertySort, applied_sorts};
use super::ranges::arbitrary_value_start;
use super::resolve::{
    ResolvedUtilityTarget, UtilityArbitraryUse, UtilityDeclaration, declared_value,
    diagnostic_property, property_accepts,
};
use super::variables::{single_variable, variable_mismatch};
use crate::{CustomUtility, ThemeIndex, UtilityOrderMode};

/// Returns the family of the utility that the candidate `raw` names: the name of the
/// longest utility definition whose name matches the utility, without a trailing `-*`
/// and a leading `-`. For example, `text-sm`, `text-[0.8rem]`, and `md:text-lg/7`
/// belong to the family `text`, and `-mt-2` belongs to `mt`.
///
/// Returns `None` for an arbitrary property such as `[color:red]`, for a string that
/// is not a candidate, and when no definition matches. The longest matching name is
/// not always the definition that resolves the candidate, because this function does
/// not check value domains.
pub fn utility_family(raw: &str, theme: &ThemeIndex) -> Option<LeanStr> {
    let candidate = parse_candidate(raw)?;
    let Utility::Named { name, .. } = &candidate.utility else {
        return None;
    };
    let lookup = if candidate.negative {
        format_args!("-{name}").to_lean_string()
    } else {
        name.to_lean_string()
    };
    theme
        .matching_utilities(&lookup)
        .into_iter()
        .chain(theme.registry().matching_utilities(&lookup))
        .map(|definition| definition.name.as_str())
        .max_by_key(|name| name.len())
        .map(|name| {
            let name = name.strip_suffix("-*").unwrap_or(name);
            name.strip_prefix('-').unwrap_or(name).to_lean_str()
        })
}

/// Returns the named spelling that the bracket utility name `name` resolves as, such as
/// `icon-mdi--close` for `icon-[mdi--close]`.
///
/// Returns `None` when `name` is not the bracket form of a candidate of a dynamic
/// family that accepts both forms, or when a definition accepts the bracket value by
/// grammar.
///
/// # Errors
///
/// Returns a malformed requirement from a matching utility definition.
pub fn dynamic_named_spelling(
    name: &str,
    theme: &ThemeIndex,
) -> Result<Option<LeanString>, UtilityResolutionError> {
    let Some(named) = theme.dynamic_named_utility(name) else {
        return Ok(None);
    };
    Ok(
        resolve_registry_layers(name, None, false, theme, ArbitraryValueCheck::Grammar)?
            .is_none()
            .then_some(named),
    )
}

/// Resolves a named candidate through the registry layers.
///
/// Project CSS is consulted first; a successfully resolved project branch wins. If
/// no project branch resolves, `@stillwind-utility` definitions are tried. There is
/// no property-prefix fallback: a definition that rejects the candidate's
/// value type is a non-match, not an invitation to reinterpret the candidate.
///
/// An arbitrary value without a type hint that no definition accepts by grammar is
/// emitted as written, as Tailwind emits it. When the grammar of each property that
/// receives the value accepts the declaration that it emits, the value is valid CSS
/// and the resolution records nothing, so `basis-[content]` resolves like a typed
/// value. Otherwise, the resolution records the value in `invalid_value`: a property
/// that rejects its declaration when there is one, or else the receiving declaration
/// with `invalid_value_unchecked` set, because only custom properties or substitution
/// functions receive the value. When the matching definitions accept values of several
/// types, the resolution also records their type hints, because the receiving property
/// is then a fallback rather than the type of the value. Branch selection then follows
/// the rules for an unhinted value whose type cannot be inferred. This fallback does
/// not apply to a `var()` reference, to a value that is not well formed, or when the
/// candidate resolves without its modifier, because then the modifier, not the value,
/// is rejected.
///
/// A definition that accepts the bracket value of a dynamic family's bracket candidate
/// by grammar resolves that candidate. `icon-[2rem]` then selects an `icon-*`
/// definition that accepts `[length]`. Otherwise, the candidate belongs to the family
/// and skips the fallback for unhinted values. When the family accepts both forms, the
/// candidate resolves as its named spelling: `icon-[mdi--close]` selects
/// `icon-mdi--close`.
pub(in crate::evaluation) fn resolve_named_utility(
    name: &str,
    modifier: Option<&Value>,
    negative: bool,
    theme: &ThemeIndex,
) -> Result<Option<UtilityResolution>, UtilityResolutionError> {
    let check = ArbitraryValueCheck::Grammar;
    let lookup = negative.then(|| format_args!("-{name}").to_lean_string());
    if let Some(mut resolution) = resolve_registry_layers(name, modifier, negative, theme, check)? {
        check_variable(&mut resolution, name, modifier, negative, theme)?;
        return Ok(Some(resolution));
    }
    if let Some((_, true)) = theme.dynamic_family(name) {
        return match theme.dynamic_named_utility(name) {
            Some(named) => resolve_named_utility(&named, modifier, negative, theme),
            None => Ok(None),
        };
    }
    let Some(value) = unhinted_arbitrary_value(lookup.as_deref().unwrap_or(name)) else {
        return Ok(None);
    };
    if stands_for_any_type(&value)
        || (modifier.is_some()
            && resolve_registry_layers(name, None, negative, theme, check)?.is_some())
    {
        return Ok(None);
    }
    let check = ArbitraryValueCheck::WellFormed;
    let Some(mut resolution) = resolve_registry_layers(name, modifier, negative, theme, check)?
    else {
        return Ok(None);
    };
    let uses = &resolution.diagnostic_data.arbitrary_uses;
    let verdicts = uses
        .iter()
        .map(|usage| emitted_value_verdict(usage, &resolution.policy_declarations))
        .collect::<Vec<_>>();
    if let Some(index) = verdicts.iter().position(|verdict| *verdict == Some(false)) {
        resolution.diagnostic_data.invalid_value = Some(uses[index].clone());
    } else if verdicts.contains(&Some(true)) {
        return Ok(Some(resolution));
    } else {
        resolution.diagnostic_data.invalid_value = uses
            .iter()
            .find(|usage| usage.base)
            .or_else(|| uses.first())
            .cloned();
        resolution.diagnostic_data.invalid_value_unchecked = true;
    }
    resolution.diagnostic_data.fallback_type_hints =
        fallback_type_hints(lookup.as_deref().unwrap_or(name), theme);
    Ok(Some(resolution))
}

/// Ranks a branch by how the grammars of its properties judge the declarations that
/// receive arbitrary values: 0 when one accepts and none rejects, 1 when none decides,
/// and 2 when one rejects.
fn emitted_values_rank(resolution: &UtilityResolution) -> u8 {
    let verdicts = resolution
        .diagnostic_data
        .arbitrary_uses
        .iter()
        .map(|usage| emitted_value_verdict(usage, &resolution.policy_declarations))
        .collect::<Vec<_>>();
    match (
        verdicts.contains(&Some(false)),
        verdicts.contains(&Some(true)),
    ) {
        (true, _) => 2,
        (false, true) => 0,
        (false, false) => 1,
    }
}

/// Returns the index of the branch to keep when a value selects one definition: the
/// earliest registration, ranked first by [`emitted_values_rank`] when `check_emitted`
/// is true. Each item is a branch resolution and its registration.
fn single_branch<'a>(
    branches: impl Iterator<Item = (&'a UtilityResolution, usize)>,
    check_emitted: bool,
) -> Option<usize> {
    branches
        .enumerate()
        .min_by_key(|(_, (resolution, registration))| {
            let rank = if check_emitted {
                emitted_values_rank(resolution)
            } else {
                0
            };
            (rank, *registration)
        })
        .map(|(index, _)| index)
}

/// Checks the declaration that receives `usage` against the grammar of its property.
///
/// Returns `None` when no grammar decides it, as [`property_accepts`] describes, and
/// when `usage` belongs to a nested or additional target, whose declarations
/// `declarations` does not record.
fn emitted_value_verdict(
    usage: &UtilityArbitraryUse,
    declarations: &[UtilityDeclaration],
) -> Option<bool> {
    if !usage.base {
        return None;
    }
    let declaration = declarations
        .iter()
        .find(|declaration| diagnostic_property(&declaration.property) == usage.property)?;
    property_accepts(&usage.property, declared_value(&declaration.value))
}

/// Records the type hint of the selected definition and a type mismatch when the value
/// of `name` is one `var()` reference without a type hint. `resolution` must be the
/// result for the candidate that `name`, `modifier`, and `negative` describe.
///
/// A mismatch is recorded only when no other invalid value is recorded. The hint is
/// recorded only when [`hint_changes_css`] is true for a type hint of the utility and no
/// mismatch is recorded, because the hint of the selected definition would state the
/// type that the property rejects.
///
/// # Errors
///
/// Returns a malformed requirement from a matching utility definition.
fn check_variable(
    resolution: &mut UtilityResolution,
    name: &str,
    modifier: Option<&Value>,
    negative: bool,
    theme: &ThemeIndex,
) -> Result<(), UtilityResolutionError> {
    let Some(value) = unhinted_arbitrary_value(name) else {
        return Ok(());
    };
    let Some(variable) = single_variable(&value) else {
        return Ok(());
    };
    let lookup = negative.then(|| format_args!("-{name}").to_lean_string());
    let hints = fallback_type_hints(lookup.as_deref().unwrap_or(name), theme);
    let diagnostic_data = &mut resolution.diagnostic_data;
    if diagnostic_data.invalid_value.is_none()
        && let Some((usage, mismatch)) =
            variable_mismatch(variable, &diagnostic_data.token_uses, &hints, theme)
    {
        diagnostic_data.invalid_value = Some(usage);
        diagnostic_data.variable_mismatch = Some(mismatch);
        return Ok(());
    }
    let Some(selected) = diagnostic_data
        .variable_value_types
        .first()
        .map(|value_type| value_type.hint().to_lean_str())
    else {
        return Ok(());
    };
    let Some(start) = arbitrary_value_start(name) else {
        return Ok(());
    };
    for hint in &hints {
        let hinted = format_args!("{}({hint}:{variable})", &name[..start]).to_lean_string();
        if hint_changes_css(resolution, &hinted, modifier, negative, theme)? {
            resolution.diagnostic_data.untyped_variable_hint = Some(selected);
            break;
        }
    }
    Ok(())
}

/// Whether the utility name `hinted`, which adds a type hint to the variable of
/// `resolution`, resolves to other CSS than `resolution`. For example, `length` changes
/// `text-(--x)` from a color to a font size, but every hint of `col-start-(--x)` sets
/// `grid-column-start` to the variable. A name that does not resolve also gives true: in
/// `text-(--x)/50`, only a color accepts the modifier.
///
/// # Errors
///
/// Returns a malformed requirement from a matching utility definition.
fn hint_changes_css(
    resolution: &UtilityResolution,
    hinted: &str,
    modifier: Option<&Value>,
    negative: bool,
    theme: &ThemeIndex,
) -> Result<bool, UtilityResolutionError> {
    let check = ArbitraryValueCheck::Grammar;
    let Some(hinted) = resolve_registry_layers(hinted, modifier, negative, theme, check)? else {
        return Ok(true);
    };
    let same_targets = resolution.additional.len() == hinted.additional.len()
        && resolution
            .additional
            .iter()
            .zip(&hinted.additional)
            .all(|(left, right)| {
                left.declaration == right.declaration
                    && left.selector == right.selector
                    && left.nested == right.nested
            });
    Ok(!same_targets
        || resolution.declaration != hinted.declaration
        || resolution.selector != hinted.selector
        || resolution.nested != hinted.nested)
}

/// Resolves a named candidate with every definition of its name and combines the ones
/// that resolve.
///
/// The first contribution of [`resolve_ordered_layers`] is the primary one. A later
/// contribution with another [`UtilityOrder`] becomes additional targets with that order,
/// as Tailwind emits one rule for each definition. With `@utility p-4 { color: red; }`,
/// the package's `padding` therefore keeps its place before the declarations of `px-2`.
fn resolve_registry_layers(
    name: &str,
    modifier: Option<&Value>,
    negative: bool,
    theme: &ThemeIndex,
    arbitrary_check: ArbitraryValueCheck,
) -> Result<Option<UtilityResolution>, UtilityResolutionError> {
    let mut layers =
        resolve_ordered_layers(name, modifier, negative, theme, arbitrary_check)?.into_iter();
    let Some(first) = layers.next() else {
        return Ok(None);
    };
    let mut resolution = Some(first.resolution);
    let mut separate = false;
    for UtilityLayer {
        resolution: mut next,
        order,
        ..
    } in layers
    {
        let order = order.unwrap_or_else(|| utility_order(&next, theme));
        separate |= first.order.as_ref() != Some(&order);
        if !separate {
            append_resolution(&mut resolution, next);
        } else if let Some(resolution) = &mut resolution {
            append_records(resolution, &mut next);
            resolution.additional.extend(
                std::iter::once(ResolvedUtilityTarget {
                    policy_declarations: next.policy_declarations,
                    declaration: next.declaration,
                    selector: next.selector,
                    nested: next.nested,
                    order: None,
                })
                .chain(next.additional)
                .map(|target| ResolvedUtilityTarget {
                    order: Some(order.clone()),
                    ..target
                }),
            );
        }
    }
    Ok(resolution)
}

/// The declarations that one group of definitions contributes to a candidate.
struct UtilityLayer {
    /// Whether the definitions have the complete name of the candidate.
    exact: bool,
    resolution: UtilityResolution,
    /// The order of the contribution, when sorting the contributions computed it.
    order: Option<UtilityOrder>,
}

/// Combines `resolutions`, given in cascade order, into one resolution.
fn combine(resolutions: impl IntoIterator<Item = UtilityResolution>) -> Option<UtilityResolution> {
    let mut combined = None;
    for resolution in resolutions {
        append_resolution(&mut combined, resolution);
    }
    combined
}

/// Resolves the definitions of a named candidate and returns the contributions in
/// cascade order, so a later declaration of one property wins.
///
/// A candidate is static when an exact definition in either registry has its complete
/// name, including a leading `-` and the modifier, so a name such as `@utility foo-1/2`
/// consumes the modifier. As in Tailwind, the candidate is then also functional: with
/// `@utility shadow-lg { ... }`, the package's `shadow-*` still contributes to
/// `shadow-lg`. [`UtilityOrderMode`] decides the order:
///
/// - `Authored` compares the positions of the definition names in the stylesheet, so a
///   `@utility p-4` after `@import "stillwind"` wins over the package's `p-*`. The exact
///   definitions share one position and form one contribution in the order of
///   [`resolve_exact_layers`]. The others form one contribution in the order of
///   [`resolve_functional_layers`].
/// - `Tailwind` sorts every contribution like a rule of Tailwind's output: by the
///   properties that it sets, and then the exact ones first, so `p-*` wins.
///
/// An exact definition of the package replaces the package's own wildcard definitions,
/// because the package writes its definitions for this rule. A theme token that the
/// wildcard definitions read by the same name replaces the exact definition in turn.
fn resolve_ordered_layers(
    name: &str,
    modifier: Option<&Value>,
    negative: bool,
    theme: &ThemeIndex,
    arbitrary_check: ArbitraryValueCheck,
) -> Result<Vec<UtilityLayer>, UtilityResolutionError> {
    let key = utility_registration_key(name, modifier, negative);
    let package_exact =
        theme.registry().has_exact_utility(&key) && !token_replaces_exact(&key, theme);
    let exact = if package_exact || theme.has_exact_utility(&key) {
        resolve_exact_layers(&key, package_exact, theme, arbitrary_check)?
    } else {
        Vec::new()
    };
    let functional = resolve_functional_layers(
        name,
        modifier,
        negative,
        &key,
        !package_exact,
        theme,
        arbitrary_check,
    )?;
    let layers = |exact, resolutions: Vec<UtilityResolution>| {
        resolutions.into_iter().map(move |resolution| UtilityLayer {
            exact,
            resolution,
            order: None,
        })
    };
    Ok(match theme.utility_order() {
        UtilityOrderMode::Authored => {
            let mut layers = layers(false, combine(functional).into_iter().collect())
                .chain(layers(true, combine(exact).into_iter().collect()))
                .collect::<Vec<_>>();
            layers.sort_by_key(|layer| layer.resolution.position);
            layers
        }
        UtilityOrderMode::Tailwind => {
            let mut layers = layers(true, exact)
                .chain(layers(false, functional))
                .collect::<Vec<_>>();
            if layers.len() > 1 {
                for layer in &mut layers {
                    layer.order = Some(utility_order(&layer.resolution, theme));
                }
                layers.sort_by(|left, right| match (&left.order, &right.order) {
                    (Some(left), Some(right)) => left.compare(name, right, name),
                    _ => Ordering::Equal,
                });
            }
            layers
        }
    })
}

/// Resolves the exact definitions of `key`: those of the package, of plugins, and of the
/// stylesheet, in this order. `package` tells whether the first group contributes.
fn resolve_exact_layers(
    key: &str,
    package: bool,
    theme: &ThemeIndex,
    arbitrary_check: ArbitraryValueCheck,
) -> Result<Vec<UtilityResolution>, UtilityResolutionError> {
    let (plugins, stylesheet): (Vec<_>, Vec<_>) = theme
        .matching_utilities(key)
        .into_iter()
        .partition(|definition| definition.plugin);
    let mut layers = Vec::new();
    for mut definitions in [
        if package {
            theme.registry().matching_utilities(key)
        } else {
            Vec::new()
        },
        plugins,
        stylesheet,
    ] {
        definitions.retain(|definition| definition.name == key);
        layers.extend(resolve_css_utility_branches(
            definitions.into_iter(),
            key,
            None,
            theme,
            arbitrary_check,
        )?);
    }
    Ok(layers)
}

/// Properties of a stylesheet's exact utility definition that a functional definition of
/// the same utility sets again.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverriddenUtility {
    /// Name of the functional definition, such as `p-*` for the utility `p-4`.
    pub definition: LeanStr,
    /// Overridden properties of the exact definition, in ascending order.
    pub properties: Vec<LeanStr>,
}

/// Returns the declarations of the exact definitions of `name` that a functional
/// definition overrides, in the cascade order of [`resolve_ordered_layers`].
///
/// `name` is a decoded definition name without `*`. Only declarations for the utility's
/// own selector are compared, and an `!important` declaration is overridden only by
/// another one. Returns `None` when no definition resolves, when no functional definition
/// comes after the last exact one, and when the definitions set different properties.
#[must_use]
pub fn overridden_utility(name: &str, theme: &ThemeIndex) -> Option<OverriddenUtility> {
    let candidate = parse_candidate(name)?;
    let Utility::Named {
        name: base,
        modifier,
    } = &candidate.utility
    else {
        return None;
    };
    let layers = resolve_ordered_layers(
        base,
        modifier.as_ref(),
        candidate.negative,
        theme,
        ArbitraryValueCheck::Grammar,
    )
    .ok()?;
    let last = layers.iter().rposition(|layer| layer.exact)?;
    let exact = &layers[last].resolution;
    let written = declaration_property_names(&exact.declaration);
    let important = important_property_names(&exact.declaration);
    let mut properties = layers[last + 1..]
        .iter()
        .filter(|layer| layer.resolution.selector == exact.selector)
        .flat_map(|layer| {
            let declaration = &layer.resolution.declaration;
            let mut names = declaration_property_names(declaration);
            let wins = important_property_names(declaration);
            names.retain(|name| !important.contains(name) || wins.contains(name));
            names
        })
        .filter(|property| written.contains(property))
        .map(LeanStr::from)
        .collect::<Vec<_>>();
    properties.sort();
    properties.dedup();
    if properties.is_empty() {
        return None;
    }
    let lookup = if candidate.negative {
        format_args!("-{base}").to_lean_string()
    } else {
        base.to_lean_string()
    };
    // The longest matching definition names the utility best, as in `utility_family`.
    let definition = theme
        .registry()
        .matching_utilities(&lookup)
        .into_iter()
        .chain(theme.matching_utilities(&lookup))
        .filter(|definition| definition.name.ends_with('*'))
        .map(|definition| &definition.name)
        .max_by_key(|name| name.len())?
        .clone();
    Some(OverriddenUtility {
        definition,
        properties,
    })
}

/// Returns the key that orders the CSS of `resolution` in the snapshot's configured mode.
/// Targets that have their own order do not contribute to it.
pub(super) fn utility_order(resolution: &UtilityResolution, theme: &ThemeIndex) -> UtilityOrder {
    fn declarations<'a>(
        declaration: &'a str,
        nested: &'a [NestedUtilityRule],
    ) -> impl Iterator<Item = &'a str> {
        std::iter::once(declaration).chain(
            nested
                .iter()
                .filter(|rule| !rule.compatibility)
                .map(|rule| rule.declaration.as_str()),
        )
    }
    let groups = declarations(&resolution.declaration, &resolution.nested).chain(
        resolution
            .additional
            .iter()
            .filter(|target| target.order.is_none())
            .flat_map(|target| declarations(&target.declaration, &target.nested)),
    );
    let properties =
        UtilityPropertySort::from_groups(groups, resolution.tw_sort.as_deref(), |prelude| {
            applied_sorts(prelude, theme)
        });
    match theme.utility_order() {
        UtilityOrderMode::Authored => UtilityOrder::Authored {
            position: resolution.position,
            properties,
        },
        UtilityOrderMode::Tailwind => UtilityOrder::Tailwind(properties),
    }
}

/// Resolves the definitions of a named candidate other than the exact definitions of its
/// complete name `key`, and returns the ones that resolve in Tailwind's registration order.
///
/// The `@stillwind-utility` definitions form one group of typed branches, the other
/// definitions from `@plugin` statements form a second group, and the stylesheet's
/// `@utility` definitions form a third, as [`resolve_css_utility_branches`] describes.
/// `package` tells whether the first group contributes.
/// The `(functional)` definitions of the complete candidate also stand for plugin
/// registrations. They are evaluated after the `@stillwind-utility` definitions and
/// before the other plugin definitions. Tailwind registers every plugin before the
/// stylesheet's `@utility` rules, regardless of where `@plugin` appears, and the later
/// definition wins in the cascade.
///
/// An exact definition of the name without the modifier remains one branch of its
/// registry: the package defines `bg-linear-to-r` exactly but accepts
/// `bg-linear-to-r/oklch` through `bg-linear-to-*`.
///
/// A `(stop)` definition ends the evaluation and keeps what earlier definitions
/// produced. `(fallback)` definitions apply only when nothing else resolves.
fn resolve_functional_layers(
    name: &str,
    modifier: Option<&Value>,
    negative: bool,
    key: &str,
    package: bool,
    theme: &ThemeIndex,
    arbitrary_check: ArbitraryValueCheck,
) -> Result<Vec<UtilityResolution>, UtilityResolutionError> {
    let lookup = negative.then(|| format_args!("-{name}").to_lean_string());
    let lookup = lookup.as_deref().unwrap_or(name);
    let resolve_group = |mut definitions: Vec<&CustomUtility>| {
        // An undefinition can name a modifier, as `@stillwind-undef-utility w-1\/2;` does.
        definitions.retain(|definition| {
            definition.name != key && !definition.excluded.iter().any(|name| name == key)
        });
        resolve_css_utility_branches(
            definitions.into_iter(),
            lookup,
            modifier,
            theme,
            arbitrary_check,
        )
    };
    let mut layers = Vec::new();
    if package {
        match resolve_fraction_token(lookup, modifier, theme, arbitrary_check)? {
            Some(resolution) => layers.push(resolution),
            None => layers.extend(resolve_group(theme.registry().matching_utilities(lookup))?),
        }
    }
    // An exact definition of the package hides the `(functional)` definitions of the same
    // candidate. Other exact definitions, such as a plugin's `foo-bar` beside its `foo-*`,
    // are static utilities, which Tailwind emits together with the functional one.
    let functional = if package {
        theme.functional_utilities(key)
    } else {
        Vec::new()
    };
    let mut fallbacks = Vec::new();
    for definition in functional {
        if definition.role.fallback {
            fallbacks.push(definition);
            continue;
        }
        if definition.role.stop {
            return Ok(layers);
        }
        layers.extend(resolve_css_utility_body(
            definition,
            key,
            None,
            theme,
            arbitrary_check,
        )?);
    }
    let (plugins, stylesheet): (Vec<_>, Vec<_>) = theme
        .matching_utilities(lookup)
        .into_iter()
        .partition(|definition| definition.plugin);
    for group in [plugins, stylesheet] {
        layers.extend(resolve_group(group)?);
    }
    if !layers.is_empty() {
        return Ok(layers);
    }
    for definition in fallbacks {
        if definition.role.stop {
            break;
        }
        layers.extend(resolve_css_utility_body(
            definition,
            key,
            None,
            theme,
            arbitrary_check,
        )?);
    }
    Ok(layers)
}

/// Resolves a candidate whose value and modifier together name a theme token, such as
/// `p-1/2` with `--spacing-1\/2`.
///
/// Only the wildcard `@stillwind-utility` definitions that read the token apply, because
/// Tailwind looks up a fraction in its own utilities and not in those of a stylesheet. The
/// token takes precedence over the fraction, so `w-1/2` then uses the token instead of
/// 50%.
fn resolve_fraction_token(
    lookup: &str,
    modifier: Option<&Value>,
    theme: &ThemeIndex,
    arbitrary_check: ArbitraryValueCheck,
) -> Result<Option<UtilityResolution>, UtilityResolutionError> {
    let Some(Value::Named(modifier)) = modifier else {
        return Ok(None);
    };
    if !theme.has_fraction_tokens() {
        return Ok(None);
    }
    let name = format_args!("{lookup}/{modifier}").to_lean_string();
    // An undefinition can name the fraction, as `@stillwind-undef-utility w-1\/2;` does.
    let excluded = name.to_lean_str();
    let mut definitions = theme.registry().matching_utilities(lookup);
    definitions.retain(|definition| {
        !definition.excluded.contains(&excluded)
            && named_capture_source(definition, &name, theme)
                .is_some_and(|source| source.starts_with("--") && !source.ends_with(')'))
    });
    resolve_css_utility_branches(definitions.into_iter(), &name, None, theme, arbitrary_check)
}

/// Adds the CSS of a later definition to the resolution of earlier ones.
///
/// Initializes an empty resolution. Otherwise, declarations for the same selector join
/// the primary target only while it has no additional targets. Later targets remain
/// separate to preserve their emission order. Requirements and diagnostic uses from
/// `next` are appended to the retained resolution. Declaration classifications stay
/// with the primary, nested, or additional target that receives their CSS. `next`
/// must follow the definitions already represented by `resolution` in registry order.
fn append_resolution(resolution: &mut Option<UtilityResolution>, mut next: UtilityResolution) {
    let Some(base) = resolution else {
        *resolution = Some(next);
        return;
    };
    append_records(base, &mut next);
    base.position = base.position.max(next.position);
    if base.tw_sort.is_none() {
        base.tw_sort = next.tw_sort;
    }
    if base.selector == next.selector && base.additional.is_empty() {
        base.policy_declarations.extend(next.policy_declarations);
        base.declaration = format_args!("{}{}", base.declaration, next.declaration).to_lean_str();
        base.nested.extend(next.nested);
    } else {
        base.additional.push(ResolvedUtilityTarget {
            policy_declarations: next.policy_declarations,
            declaration: next.declaration,
            selector: next.selector,
            nested: next.nested,
            order: None,
        });
    }
    base.additional.extend(next.additional);
}

/// Moves the requirements, notices, and diagnostic uses of `next` to the end of those of
/// `base`.
fn append_records(base: &mut UtilityResolution, next: &mut UtilityResolution) {
    base.required_properties
        .append(&mut next.required_properties);
    base.banners.append(&mut next.banners);
    base.diagnostic_data
        .token_uses
        .append(&mut next.diagnostic_data.token_uses);
    base.diagnostic_data
        .arbitrary_uses
        .append(&mut next.diagnostic_data.arbitrary_uses);
}

/// Every matching `@utility` block is a typed declaration branch. A candidate such as
/// `bg-[url(...)]` may therefore select the image branch while a color candidate
/// selects the color branch, without giving the root an implementation-specific special
/// case.
///
/// Branches are ordered by specificity, then merged. Branches sharing a selector
/// contribute one declaration list when the retained targets and incoming primary
/// declaration contain no nested style rules. Other branches become additional
/// targets. Within a merged list, a property already claimed by a more-specific
/// branch is not overwritten by a broader one. The most specific branch that carries a
/// `tw_sort` override supplies the retained one.
///
/// Declaration and selection records follow the retained declarations, including
/// their implementation classifications.
///
/// An [`(exclusive)`](crate::UtilityRole::exclusive) definition applies to a named
/// value only when it reads the value from the source that the first such definition
/// in registration order accepts, as [`exclusive_value_source`] selects.
///
/// Without an exact definition, an unhinted arbitrary value keeps only the branches
/// that accept its inferred type. A `var()` reference or CSS-wide keyword can stand for
/// any type, so only the earliest registered branch that accepts it is kept. When
/// `arbitrary_check` accepts every well-formed value, such a value has no type to
/// infer, so one branch is kept as well: the earliest registered branch whose
/// properties accept the declarations that it emits, else the earliest one that no
/// property grammar decides, else the earliest one.
#[allow(clippy::too_many_lines)] // One loop merges the records of every retained branch.
pub(in crate::evaluation) fn resolve_css_utility_branches<'a>(
    utilities: impl Iterator<Item = &'a CustomUtility>,
    name: &str,
    modifier: Option<&Value>,
    theme: &ThemeIndex,
    arbitrary_check: ArbitraryValueCheck,
) -> Result<Option<UtilityResolution>, UtilityResolutionError> {
    let mut branches = Vec::new();
    let variable = unhinted_arbitrary_value(name).is_some_and(|value| value.contains("var("));
    let utilities = retain_exclusive_source(
        utilities
            .filter(|utility| !utility.role.named || !has_arbitrary_capture(utility, name))
            .collect(),
        name,
        theme,
    );
    // Registries list matching definitions newest first, so a project definition
    // without a directive position registers earlier the later it appears here.
    for (index, utility) in utilities.into_iter().enumerate() {
        if let Some(mut resolution) =
            resolve_css_utility_body(utility, name, modifier, theme, arbitrary_check)?
        {
            if variable {
                resolution.diagnostic_data.variable_value_types =
                    declared_value_types(utility, theme);
            }
            branches.push((
                utility_branch_specificity(utility, name),
                utility.name == name,
                utility_value_types(utility),
                resolution,
                utility.position.unwrap_or(usize::MAX - index),
            ));
        }
    }
    branches.sort_by_key(|(specificity, _, _, _, _)| std::cmp::Reverse(*specificity));
    let has_exact = branches.iter().any(|(_, exact, _, _, _)| *exact);
    if has_exact {
        // An exact registration defines the complete utility. Wildcard overloads are
        // alternative candidate grammar branches, not a source of extra declarations
        // for a spelling that has an exact definition.
        branches.retain(|(_, exact, _, _, _)| *exact);
    } else if let Some(arbitrary) = unhinted_arbitrary_value(name) {
        let available = branches
            .iter()
            .flat_map(|(_, _, domains, _, _)| domains.iter().copied())
            .collect::<Vec<_>>();
        if let Some(selected) = infer_function_value_type(&arbitrary, &available, theme) {
            branches.retain(|(_, _, domains, _, _)| domains.contains(&selected));
        } else if stands_for_any_type(&arbitrary)
            || arbitrary_check == ArbitraryValueCheck::WellFormed
        {
            // A `var()` reference or CSS-wide keyword selects one definition instead
            // of setting every property that accepts it: `border-(--x)` must not set
            // both border-width and border-color. Emission order can give every
            // overload of a name the same position, so the individual registrations
            // decide. A value that no type accepts prefers a definition whose
            // properties accept the declarations that it emits, then one that no
            // property grammar decides.
            let first = single_branch(
                branches
                    .iter()
                    .map(|(_, _, _, resolution, registration)| (resolution, *registration)),
                arbitrary_check == ArbitraryValueCheck::WellFormed
                    && !stands_for_any_type(&arbitrary),
            );
            branches = first
                .map(|index| branches.swap_remove(index))
                .into_iter()
                .collect();
        } else if let Some(selected) =
            infer_arbitrary_value_type(&arbitrary, &available).or_else(|| {
                branches
                    .iter()
                    .min_by_key(|(_, _, _, _, registration)| *registration)
                    .and_then(|(_, _, domains, _, _)| domains.first().copied())
            })
        {
            branches.retain(|(_, _, domains, _, _)| domains.contains(&selected));
        }
    }
    let mut branches = branches.into_iter();
    let Some((_, _, _, mut resolution, base_registration)) = branches.next() else {
        return Ok(None);
    };
    // Registration of each target in `resolution.additional`, for ordering below.
    let mut registrations = vec![base_registration; resolution.additional.len()];
    for (_, _, _, branch, registration) in branches {
        let shares_declarations = shares_declaration_list(&resolution, &branch);
        // Overloads with a shared selector form one declaration list. CSS fallbacks
        // authored within one overload intentionally retain their order, while
        // competing overloads cannot overwrite a more-specific property branch.
        if resolution.tw_sort.is_none() {
            resolution.tw_sort.clone_from(&branch.tw_sort);
        }
        merge_out_of_range_alpha(&mut resolution, &branch);
        let diagnostic_data = &mut resolution.diagnostic_data;
        let branch_data = branch.diagnostic_data;
        resolution.banners.extend(branch.banners);
        resolution
            .required_properties
            .extend(branch.required_properties);
        if shares_declarations {
            let existing = declaration_property_names(&resolution.declaration);
            resolution
                .policy_declarations
                .extend(
                    branch
                        .policy_declarations
                        .into_iter()
                        .filter(|declaration| {
                            !declaration.base || !existing.contains(declaration.property.as_str())
                        }),
                );
            diagnostic_data.extend_shared_uses(branch_data, &existing);
            resolution.declaration =
                (merge_branch_declarations(&resolution.declaration, &branch.declaration)).into();
            merge_nested_rules(&mut resolution.nested, branch.nested);
        } else {
            diagnostic_data.extend_non_base_uses(branch_data);
            registrations.push(registration);
            resolution.additional.push(ResolvedUtilityTarget {
                policy_declarations: branch.policy_declarations,
                declaration: branch.declaration,
                selector: branch.selector,
                nested: branch.nested,
                order: None,
            });
        }
        registrations.extend(std::iter::repeat_n(registration, branch.additional.len()));
        resolution.additional.extend(branch.additional);
    }
    order_targets_by_registration(&mut resolution, base_registration, registrations);
    Ok(Some(resolution))
}

/// Returns `utilities` without the [`(exclusive)`](crate::UtilityRole::exclusive)
/// definitions that read the named capture of `name` from a source other than the one
/// that [`exclusive_value_source`] selects. Returns every definition when no source is
/// selected.
fn retain_exclusive_source<'a>(
    mut utilities: Vec<&'a CustomUtility>,
    name: &str,
    theme: &ThemeIndex,
) -> Vec<&'a CustomUtility> {
    if let Some(source) = exclusive_value_source(&utilities, name, theme) {
        utilities.retain(|utility| {
            !utility.role.exclusive
                || named_capture_source(utility, name, theme).as_ref() == Some(&source)
        });
    }
    utilities
}

/// Returns the value source that the [`(exclusive)`](crate::UtilityRole::exclusive)
/// definitions among `utilities` use for the candidate `name`: the source of the first
/// such definition in registration order whose `--value()` accepts the named capture.
///
/// `utilities` must list matching definitions newest first, as registries do. The
/// source is chosen whether or not that definition resolves, so a definition that
/// rejects the modifier still excludes definitions that read another source, as a
/// Tailwind functional utility returns without trying its later sources. Returns
/// `None` when no exclusive definition accepts a named capture.
fn exclusive_value_source(
    utilities: &[&CustomUtility],
    name: &str,
    theme: &ThemeIndex,
) -> Option<LeanStr> {
    utilities
        .iter()
        .enumerate()
        .filter(|(_, utility)| utility.role.exclusive)
        .filter_map(|(index, utility)| {
            let source = named_capture_source(utility, name, theme)?;
            Some((utility.position.unwrap_or(usize::MAX - index), source))
        })
        .min_by_key(|(registration, _)| *registration)
        .map(|(_, source)| source)
}

/// Whether the wildcard definition `utility` captures an arbitrary value or a variable
/// from `name`.
fn has_arbitrary_capture(utility: &CustomUtility, name: &str) -> bool {
    utility
        .name
        .strip_suffix('*')
        .and_then(|prefix| name.strip_prefix(prefix))
        .is_some_and(|capture| capture.starts_with(['[', '(']))
}

/// Whether a theme token replaces the package's exact definition of the utility `name`.
///
/// As in Tailwind, that is so when a wildcard definition of the package reads a token that
/// the utility names, such as `--radius-full` for `rounded-full`. An exact definition that
/// refers to the same token stays, because it gives the same value at its own position, as
/// `font-medium` does with `--font-weight-medium`.
fn token_replaces_exact(name: &str, theme: &ThemeIndex) -> bool {
    let definitions = theme.registry().matching_utilities(name);
    definitions
        .iter()
        .filter_map(|definition| {
            let capture = name.strip_prefix(definition.name.strip_suffix('*')?)?;
            body_token(&definition.body, capture, theme)
        })
        .any(|token| {
            let reference = format_args!("var({})", token.name.value).to_lean_string();
            !definitions.iter().any(|definition| {
                definition.name == name && definition.body.contains(reference.as_str())
            })
        })
}

/// Returns the source from which the wildcard definition `utility` reads the named
/// capture of `name`, as [`named_value_source`] describes. Returns `None` for an exact
/// definition, an empty capture, and an arbitrary value or a variable.
fn named_capture_source(
    utility: &CustomUtility,
    name: &str,
    theme: &ThemeIndex,
) -> Option<LeanStr> {
    let capture = name.strip_prefix(utility.name.strip_suffix('*')?)?;
    if capture.is_empty() || capture.starts_with(['[', '(']) {
        return None;
    }
    named_value_source(&utility.body, capture, theme)
}

/// Whether branches can merge by property name. A nested rule can set the same property
/// on another element, so branches containing rules remain separate targets.
fn shares_declaration_list(base: &UtilityResolution, next: &UtilityResolution) -> bool {
    base.selector == next.selector
        && ![&base.declaration, &next.declaration]
            .into_iter()
            .chain(base.additional.iter().map(|target| &target.declaration))
            .any(|css| css.contains('{') && parse_structure(css).iter().any(contains_selector))
}

/// Reorders the targets of `resolution` so that targets with distinct selectors follow
/// the registration order of their definitions, as Tailwind emits the rules of several
/// definitions of one name.
///
/// Merging visits definitions newest first, so a later definition wins for a shared
/// selector. Without this step, rules with distinct selectors would also be emitted
/// newest first: with the typography plugin, `.prose > :first-child { margin-top: 0 }`
/// would precede `.prose p { margin-top: 1.25em }` and lose to it.
///
/// `base_registration` identifies the primary target's registration. The caller must
/// supply one entry in `registrations` for each target in `resolution.additional`.
/// Smaller values were registered earlier. The sort moves each target's CSS and
/// declaration classifications together. Targets of one definition keep their order.
fn order_targets_by_registration(
    resolution: &mut UtilityResolution,
    base_registration: usize,
    registrations: Vec<usize>,
) {
    if registrations
        .iter()
        .all(|registration| *registration >= base_registration)
        && registrations.is_sorted()
    {
        return;
    }
    let primary = ResolvedUtilityTarget {
        policy_declarations: std::mem::take(&mut resolution.policy_declarations),
        declaration: std::mem::take(&mut resolution.declaration),
        selector: std::mem::take(&mut resolution.selector),
        nested: std::mem::take(&mut resolution.nested),
        order: None,
    };
    let mut targets: Vec<_> = std::iter::once((base_registration, primary))
        .chain(
            registrations
                .into_iter()
                .zip(resolution.additional.drain(..)),
        )
        .collect();
    targets.sort_by_key(|(registration, _)| *registration);
    let mut targets = targets.into_iter().map(|(_, target)| target);
    if let Some(primary) = targets.next() {
        resolution.policy_declarations = primary.policy_declarations;
        resolution.declaration = primary.declaration;
        resolution.selector = primary.selector;
        resolution.nested = primary.nested;
    }
    resolution.additional = targets.collect();
}

/// The value types a definition mentions in its `[type]` hints, in authored order and
/// without duplicates.
///
/// Used to pick between wildcard branches when an arbitrary value carries no hint of
/// its own.
fn utility_value_types(utility: &CustomUtility) -> Vec<ValueType> {
    let mut types = Vec::new();
    let mut rest = utility.body.as_str();
    while let Some(start) = rest.find('[') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find(']') else {
            break;
        };
        if let Some(value_type) = ValueType::from_hint(&rest[..end])
            && !types.contains(&value_type)
        {
            types.push(value_type);
        }
        rest = &rest[end + 1..];
    }
    types
}

/// Takes the out-of-range alpha of `branch` when `resolution` has none. The use stays
/// in the base list only when the branch shares the selector of `resolution`.
fn merge_out_of_range_alpha(resolution: &mut UtilityResolution, branch: &UtilityResolution) {
    if resolution.diagnostic_data.out_of_range_alpha.is_none() {
        resolution.diagnostic_data.out_of_range_alpha = branch
            .diagnostic_data
            .out_of_range_alpha
            .clone()
            .map(|mut usage| {
                usage.base &= branch.selector == resolution.selector;
                usage
            });
    }
}

/// The value types that `utility` names in `[type]` hints or, without hints, the types
/// declared for the theme namespaces of its `--value(--namespace-*)` domains.
fn declared_value_types(utility: &CustomUtility, theme: &ThemeIndex) -> Vec<ValueType> {
    let types = utility_value_types(utility);
    if !types.is_empty() {
        return types;
    }
    let mut types = Vec::new();
    let mut body = utility.body.to_lean_string();
    let _ = expand_placeholder(&mut body, "--value", |domains| {
        for (namespace, _) in split_top_level(domains, |token| matches!(token, Token::Comma))
            .into_iter()
            .filter_map(|domain| theme_domain_pattern(domain.trim(), theme))
        {
            for &value_type in namespace.value_types() {
                if !types.contains(&value_type) {
                    types.push(value_type);
                }
            }
        }
        Some(LeanStr::new())
    });
    types
}

/// Returns the type hints of the value types that the definitions of the family of
/// `lookup` accept in brackets, when there are at least two of them. The family is the
/// name before the brackets or parentheses, so `bg-size-(--x)` reads the `bg-size-*`
/// definitions and not the `bg-*` definitions. Project definitions come first in
/// authored order, followed by `@stillwind-utility` definitions in registry order. The
/// `[type]` hints anywhere in the definitions come first. `[*]` is left out because it
/// accepts every type, and `[zero]` because it accepts only one value of the length
/// types. A type declared for the theme namespace of a `--value(--namespace-*)` domain
/// follows when no hinted definition sets any property of its definition: the color
/// namespace of `shadow-*` adds `color`, but the font-size namespace of `text-*` adds
/// nothing beside `[length]`. An empty list means the utility accepts values of one
/// type, so the property that receives an untyped value is not a fallback between types.
fn fallback_type_hints(lookup: &str, theme: &ThemeIndex) -> Vec<LeanStr> {
    // Registries list matching definitions newest first.
    let mut definitions = theme.matching_utilities(lookup);
    definitions.reverse();
    let mut stillwind = theme.registry().matching_utilities(lookup);
    stillwind.sort_by_key(|definition| definition.position);
    definitions.extend(stillwind);
    // Matching by prefix also returns shorter families, which cannot receive the value.
    definitions.retain(|definition| has_arbitrary_capture(definition, lookup));
    let mut hinted = Vec::new();
    let mut hinted_properties = HashSet::new();
    let mut namespaced = Vec::new();
    for definition in definitions {
        let properties = declaration_property_names(&definition.body);
        let value_types = utility_value_types(definition);
        if !value_types.is_empty() {
            hinted.extend(value_types);
            hinted_properties.extend(properties.iter().copied());
        }
        let mut body = definition.body.to_lean_string();
        let _ = expand_placeholder(&mut body, "--value", |domains| {
            for (namespace, _) in split_top_level(domains, |token| matches!(token, Token::Comma))
                .into_iter()
                .filter_map(|domain| theme_domain_pattern(domain.trim(), theme))
            {
                for &value_type in namespace.value_types() {
                    namespaced.push((value_type, properties.clone()));
                }
            }
            Some(LeanStr::new())
        });
    }
    let mut types = Vec::new();
    for value_type in hinted {
        if !matches!(value_type, ValueType::Any | ValueType::Zero) && !types.contains(&value_type) {
            types.push(value_type);
        }
    }
    for (value_type, properties) in namespaced {
        if !types.contains(&value_type)
            && !properties
                .iter()
                .any(|property| hinted_properties.contains(property))
        {
            types.push(value_type);
        }
    }
    if types.len() < 2 {
        return Vec::new();
    }
    types
        .into_iter()
        .map(|value_type| value_type.hint().to_lean_str())
        .collect()
}

/// The value of an arbitrary capture that carries no type hint, decoded, or the `var()`
/// text of a variable capture.
///
/// [`None`] means the candidate named a hinted arbitrary value or is not an arbitrary
/// capture at all; hinted values are matched by domain instead.
fn unhinted_arbitrary_value(name: &str) -> Option<LeanString> {
    let text = &name[arbitrary_value_start(name)?..];
    if let Some(value) = text.strip_prefix('[') {
        let value = value.strip_suffix(']')?;
        let (hint, value) = value.split_once(':').unwrap_or(("", value));
        return hint.is_empty().then(|| decode_arbitrary_value(value));
    }
    let variable = text.strip_prefix('(')?.strip_suffix(')')?;
    variable
        .starts_with("--")
        .then(|| format_args!("var({variable})").to_lean_string())
}

/// True for CSS-wide keywords and values that contain a `var()` reference, whose
/// type cannot be inferred from their text.
fn stands_for_any_type(value: &str) -> bool {
    value.contains("var(")
        || value.starts_with("--")
        || matches!(
            value.trim(),
            "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "revert-rule"
        )
}

/// Chooses the value type of an unhinted arbitrary value that contains `var()` inside
/// another function or starts with a build-time function, as Tailwind does: the function
/// names the type, so `clamp(1rem, var(--x), 3rem)` and `--spacing(2)` are lengths and
/// `rgb(var(--x))` is a color.
///
/// Returns `None` for another value without `var()`, for a value that starts with `var()`, and
/// for a function that names no type in `available`.
fn infer_function_value_type(
    value: &str,
    available: &[ValueType],
    theme: &ThemeIndex,
) -> Option<ValueType> {
    const COLORS: [&str; 14] = [
        "rgb",
        "rgba",
        "hsl",
        "hsla",
        "hwb",
        "color",
        "lab",
        "lch",
        "oklab",
        "oklch",
        "light-dark",
        "color-mix",
        "contrast-color",
        "device-cmyk",
    ];
    const MATH: [&str; 19] = [
        "calc", "min", "max", "clamp", "mod", "rem", "sin", "cos", "tan", "asin", "acos", "atan",
        "atan2", "pow", "sqrt", "hypot", "log", "exp", "round",
    ];
    const IMAGES: [&str; 11] = [
        "url",
        "element",
        "image",
        "cross-fade",
        "image-set",
        "linear-gradient",
        "radial-gradient",
        "conic-gradient",
        "repeating-linear-gradient",
        "repeating-radial-gradient",
        "repeating-conic-gradient",
    ];
    if !value.contains("var(") && !value.starts_with("--") {
        return None;
    }
    let mut parser = Parser::new(value);
    let Ok(Token::Function(name)) = parser.next() else {
        return None;
    };
    let names = |functions: &[&str]| {
        functions
            .iter()
            .any(|function| name.eq_ignore_ascii_case(function))
    };
    let scale = theme
        .namespaces()
        .scales()
        .any(|namespace| name.strip_prefix("--") == Some(namespace.name.as_str()));
    let types: &[ValueType] = if names(&COLORS) || names(&["--alpha"]) {
        &[ValueType::Color]
    } else if names(&IMAGES) {
        &[ValueType::Image, ValueType::Url]
    } else if scale || names(&MATH) {
        &[
            ValueType::Percentage,
            ValueType::Position,
            ValueType::Length,
            ValueType::LengthPercentage,
            ValueType::LineWidth,
            ValueType::Number,
            ValueType::Angle,
            ValueType::Time,
        ]
    } else {
        return None;
    };
    types
        .iter()
        .copied()
        .find(|value_type| available.contains(value_type))
}

/// Chooses the value type an unhinted arbitrary value most likely means.
///
/// Only types the branch actually accepts are considered, the image and color families
/// are tried before geometry, and values for which [`stands_for_any_type`] holds are
/// never inferred.
fn infer_arbitrary_value_type(value: &str, available: &[ValueType]) -> Option<ValueType> {
    if stands_for_any_type(value) {
        return None;
    }
    [
        ValueType::Zero,
        ValueType::Image,
        ValueType::Color,
        ValueType::Percentage,
        ValueType::Position,
        ValueType::BackgroundSize,
        ValueType::Length,
        ValueType::Url,
    ]
    .into_iter()
    .filter(|value_type| available.contains(value_type))
    .find(|value_type| value_type.accepts(value))
    .or_else(|| {
        available
            .iter()
            .copied()
            .find(|value_type| value_type.accepts(value))
    })
}

/// Adds conditional rules that do not conflict with an existing rule.
///
/// A conflict is the same conditional and placement declaring one of the same
/// properties; the primary rule keeps its position and value.
fn merge_nested_rules(primary: &mut Vec<NestedUtilityRule>, secondary: Vec<NestedUtilityRule>) {
    for rule in secondary {
        let properties = declaration_property_names(&rule.declaration);
        let conflicts = primary.iter().any(|existing| {
            existing.at_rule == rule.at_rule
                && existing.condition == rule.condition
                && existing.parent == rule.parent
                && existing.inside == rule.inside
                && declaration_property_names(&existing.declaration)
                    .iter()
                    .any(|property| properties.contains(property))
        });
        if !conflicts {
            primary.push(rule);
        }
    }
}

/// The property names declared by a declaration list.
fn declaration_property_names(declaration: &str) -> HashSet<&str> {
    property_names(declaration, |_| true)
}

/// Returns the names of the properties that `declaration`, a declaration list, sets with
/// `!important`.
fn important_property_names(declaration: &str) -> HashSet<&str> {
    property_names(declaration, is_important)
}

/// Returns the property names of the declarations in the list `declaration` that
/// `accepts` selects.
fn property_names(declaration: &str, accepts: impl Fn(&str) -> bool) -> HashSet<&str> {
    declaration_ranges(declaration)
        .into_iter()
        .map(|range| &declaration[range])
        .filter(|declaration| accepts(declaration))
        .filter_map(|declaration| declaration.split_once(':'))
        .map(|(property, _)| property.trim())
        .collect()
}

/// Merges independent `@utility` overloads without erasing repeated fallback
/// declarations inside either body. For example `opacity-0` keeps its static
/// declaration instead of also gaining the generic percentage overload.
fn merge_branch_declarations(primary: &str, secondary: &str) -> LeanString {
    let mut properties = declaration_ranges(primary)
        .into_iter()
        .map(|range| &primary[range])
        .filter_map(|declaration| {
            declaration
                .split_once(':')
                .map(|(property, _)| property.trim())
        })
        .collect::<HashSet<_>>();
    let mut merged = primary.to_lean_string();
    for range in declaration_ranges(secondary) {
        let declaration = &secondary[range];
        let Some((property, _)) = declaration.split_once(':') else {
            continue;
        };
        if properties.insert(property.trim()) {
            merged.push_str(declaration);
            merged.push(';');
        }
    }
    merged
}

/// How strongly a branch claims a candidate spelling.
///
/// An exact name contributes a large constant so it outranks any combination of
/// wildcard metadata, and within wildcards the typed arbitrary, theme, and modifier
/// domains add weight. The exact-registration term keeps canonical spellings such as
/// `opacity-60` on their dedicated definition.
fn utility_branch_specificity(utility: &CustomUtility, name: &str) -> usize {
    let body = utility.body.as_str();
    let typed_arbitrary = body
        .matches('[')
        .count()
        .saturating_sub(body.matches("[*]").count());
    let theme_domain = body.matches("--value(--").count();
    let modifier = body.matches("--modifier(").count();
    // An exact registration is a semantic override of a wildcard family. This keeps the
    // canonical Tailwind spelling (`opacity-60`, `bg-none`, …) intact while still
    // letting typed wildcard branches discriminate arbitrary values among themselves.
    usize::from(utility.name == name) * 32 + typed_arbitrary * 4 + theme_domain * 2 + modifier
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DefinitionOrigin, UtilityRole};

    #[test]
    fn branch_merging_keeps_primary_values_and_adds_only_missing_properties() {
        assert_eq!(
            merge_branch_declarations("color:red;display:block;", "color:blue;width:1px;"),
            "color:red;display:block;width:1px;"
        );
        assert_eq!(
            declaration_property_names(" color:red; color:blue; width:1px;"),
            HashSet::from(["color", "width"])
        );
        assert_eq!(unhinted_arbitrary_value("w-[2_px]"), Some("2 px".into()));
        assert_eq!(unhinted_arbitrary_value("w-[length:2px]"), None);
        assert_eq!(
            unhinted_arbitrary_value("w-(--size)"),
            Some("var(--size)".into())
        );
        assert_eq!(
            infer_arbitrary_value_type("var(--x)", &[ValueType::Length]),
            None
        );
        assert_eq!(
            infer_arbitrary_value_type("red", &[ValueType::Length, ValueType::Color]),
            Some(ValueType::Color)
        );
    }

    #[test]
    fn exact_branches_outrank_wildcards_and_value_types_are_deduplicated() {
        let exact = CustomUtility {
            banners: Vec::new(),
            name: "w-1".into(),
            body: "width:--value([length]);x:--value([length]);".into(),
            position: None,
            tw_sort: None,
            role: UtilityRole::default(),
            plugin: false,
            origin: DefinitionOrigin::default(),
            excluded: Vec::new(),
            implementation: false,
        };
        let wildcard = CustomUtility {
            banners: Vec::new(),
            name: "w-*".into(),
            tw_sort: None,
            role: UtilityRole::default(),
            plugin: false,
            origin: DefinitionOrigin::default(),
            excluded: Vec::new(),
            implementation: false,
            ..exact.clone()
        };
        assert_eq!(utility_value_types(&exact), vec![ValueType::Length]);
        assert!(
            utility_branch_specificity(&exact, "w-1")
                > utility_branch_specificity(&wildcard, "w-1")
        );
    }
}
