//! Rule rendering for one resolved utility.
//!
//! A utility renders to one rule per variant path: the selector starts as the utility's
//! own selector or as the unit's class selector, and each step rewrites it. The
//! at-rules that a step contributes wrap the finished rule in a fixed order
//! (`@supports`, `@media`, `@container`, then `@starting-style`), so output is
//! deterministic and conditions combine by containment instead of being merged into
//! one query. Scope-bearing paths retain authored nesting while their roots bind.
//! Resolved values are emitted without minification.

use lean_string::{LeanString, ToLeanString};

use stillwind_css::{
    append_element_condition, fold_host_conditions, hoist_pseudo_element_conditions,
    instantiate_selector, instantiate_variant_selector, normalize_scopes, selector_cannot_match,
    selector_has_pseudo_element, selector_list_branches, selector_uses_subject,
};
use stillwind_design_system::{
    NestedUtilityAtRule, NestedUtilityRule, ThemeIndex, VariantApplication, VariantContext,
    resolve_variant,
};
use stillwind_diagnostics::CompileDiagnostic;

use super::super::conditionals::guard;
use super::super::rule_boundaries::protect;
use super::super::stylesheet::{fold_nested_host_rules, render_authored_variant_steps};
use super::super::variants::{VariantStep, variant_paths};
use super::declaration_order::prepend_missing_declarations;
use super::resolve::CompiledUtility;
use crate::identifiers::IdentifierContext;

/// Renders one utility as one or more complete rules.
///
/// A utility that carries pre-resolved applications is rendered from those, without
/// re-resolving its variants; otherwise each variant is resolved and every alternative
/// it expands to produces a separate rule. A variant that no longer resolves is skipped
/// rather than failing the rule, which keeps one stale variant from hiding a whole
/// unit. Runtime conditions guard the final declarations, including variant additions,
/// with unresolved `--if` expressions. Callers must finalize rule boundaries in
/// emission order and lower conditionals with compiler options before publishing CSS.
pub(in crate::compiler) fn render_utility_rule(
    class_selector: &str,
    utility: &CompiledUtility,
    theme: &ThemeIndex,
    declaration: &str,
    nested_rule: Option<&NestedUtilityRule>,
    identifiers: &IdentifierContext,
) -> Result<LeanString, CompileDiagnostic> {
    if !utility.variant_applications.is_empty() {
        return utility
            .variant_applications
            .iter()
            .map(|applications| {
                render_utility_rule_path(
                    class_selector,
                    utility,
                    declaration,
                    nested_rule,
                    applications,
                    identifiers,
                )
            })
            .collect();
    }
    let applications = utility
        .variants
        .iter()
        .filter_map(|variant| resolve_variant(variant, theme).ok())
        .collect::<Vec<_>>();
    render_utility_rule_path(
        class_selector,
        utility,
        declaration,
        nested_rule,
        &applications,
        identifiers,
    )
}

/// Renders all alternatives of an already-resolved variant path.
///
/// Runtime guards and their rule boundaries remain unresolved, as in
/// [`render_utility_rule`]; no registry lookup or output-strategy choice occurs here.
pub(in crate::compiler) fn render_utility_rule_path(
    class_selector: &str,
    utility: &CompiledUtility,
    declaration: &str,
    nested_rule: Option<&NestedUtilityRule>,
    applications: &[VariantApplication],
    identifiers: &IdentifierContext,
) -> Result<LeanString, CompileDiagnostic> {
    variant_paths(applications)
        .iter()
        .map(|path| {
            render_utility_steps(
                class_selector,
                utility,
                declaration,
                nested_rule,
                path,
                identifiers,
            )
        })
        .collect()
}

/// Applies the steps of one path to the selector and declaration body.
///
/// Selector steps rewrite the utility element's selector in place, so the reference
/// element's variants stay attached to the reference and the surrounding variants to
/// the target. The utility's own selector, such as `& > span`, is applied last, as the
/// innermost nesting level: `hover:` on that utility selects `.x:hover > span`, as in
/// Tailwind, rather than `.x > span:hover`. Declarations a variant contributes are only
/// prepended when the body does not already set that property. A path that ends with
/// [`VariantStep::Declarations`] renders a rule with those declarations in place of the
/// utility's, and renders nothing for a `nested_rule`, so that the rule occurs once.
///
/// In [`VariantContext::Document`], the rule starts from the element that
/// [`document_rule_target`] finds instead of `class_selector`, and the step that
/// selects it contributes only its declarations and conditions. A path without such a
/// step renders nothing. A path with a scope step renders through
/// [`render_scoped_utility_steps`] instead.
#[allow(clippy::too_many_lines)] // One exhaustive match over the variant steps.
fn render_utility_steps(
    class_selector: &str,
    utility: &CompiledUtility,
    declaration: &str,
    nested_rule: Option<&NestedUtilityRule>,
    applications: &[VariantStep<'_>],
    identifiers: &IdentifierContext,
) -> Result<LeanString, CompileDiagnostic> {
    let replacement = match applications.last() {
        Some(VariantStep::Declarations(_)) if nested_rule.is_some() => {
            return Ok(LeanString::new());
        }
        Some(VariantStep::Declarations(declarations)) => {
            let mut body = LeanString::new();
            prepend_missing_declarations(&mut body, declarations);
            Some(body)
        }
        _ => None,
    };
    let declaration = replacement.as_deref().unwrap_or(declaration);
    let own_selector = utility
        .selector
        .as_deref()
        .filter(|_| replacement.is_none());
    let authored_declaration = declaration;
    let mut declaration = declaration.to_lean_string();
    let Some((mut selector, target)) = rule_start(class_selector, utility, applications) else {
        return Ok(LeanString::new());
    };
    let mut media = Vec::new();
    let mut containers = Vec::new();
    let mut supports = Vec::new();
    let mut layers = Vec::new();
    let mut starting_style = false;
    let mut conditions = Vec::new();
    for (index, &application) in applications.iter().enumerate() {
        // The step that selects the element of a document-level rule keeps the selector.
        let anchored = |template| if target == Some(index) { "&" } else { template };
        match application {
            VariantStep::Conditional(condition) => {
                conditions.push(condition);
            }
            VariantStep::SelectorSuffix(suffix) => {
                selector.push_str(suffix);
            }
            VariantStep::SelectorTemplate(template)
            | VariantStep::BareSelector {
                selector: template, ..
            } => {
                selector = instantiate_variant_selector(anchored(template), &selector);
            }
            VariantStep::SelectorCondition(condition) => {
                selector = append_element_condition(&selector, condition);
            }
            VariantStep::SelectorRule {
                selector: template,
                declarations,
            } => {
                selector = instantiate_variant_selector(anchored(template), &selector);
                prepend_missing_declarations(&mut declaration, declarations);
            }
            VariantStep::SelectorMedia {
                selector: template,
                condition,
            } => {
                selector = instantiate_variant_selector(anchored(template), &selector);
                media.push(condition.to_lean_string());
            }
            VariantStep::SelectorMediaRule {
                selector: template,
                declarations,
                condition,
            } => {
                selector = instantiate_variant_selector(anchored(template), &selector);
                prepend_missing_declarations(&mut declaration, declarations);
                media.push(condition.to_lean_string());
            }
            VariantStep::Media(condition) => {
                media.push(condition.to_lean_string());
            }
            VariantStep::Container(condition) => {
                containers.push(condition.to_lean_string());
            }
            VariantStep::Supports(condition) => {
                supports.push(condition.to_lean_string());
            }
            VariantStep::StartingStyle => {
                starting_style = true;
            }
            VariantStep::Layer(name) => {
                layers.push(name);
            }
            // `declaration` already contains them.
            VariantStep::Declarations(_) => {}
            VariantStep::Scope(_) => {
                return render_scoped_utility_steps(
                    class_selector,
                    utility,
                    authored_declaration,
                    nested_rule,
                    applications,
                    identifiers,
                );
            }
        }
    }
    if let Some(template) = own_selector {
        selector = nested_utility_selector(template, &selector);
        if selector.is_empty() {
            return Ok(LeanString::new());
        }
    }
    let selector = fold_host_conditions(&selector);
    let conditional = !conditions.is_empty();
    declaration = guard_declaration(declaration, &conditions, identifiers)?;
    let mut rule = wrap_nested_rule(
        format_args!("{selector}{{{declaration}}}").to_lean_string(),
        nested_rule,
    );
    for condition in supports.into_iter().rev() {
        rule = format_args!("@supports {condition}{{{rule}}}").to_lean_string();
    }
    for condition in media.into_iter().rev() {
        rule = format_args!("@media {condition}{{{rule}}}").to_lean_string();
    }
    for condition in containers.into_iter().rev() {
        rule = format_args!("@container {condition}{{{rule}}}").to_lean_string();
    }
    if starting_style {
        rule = format_args!("@starting-style{{{rule}}}").to_lean_string();
    }
    for name in layers.into_iter().rev() {
        rule = format_args!("@layer {name}{{{rule}}}").to_lean_string();
    }
    if let Some(container) = &utility.container {
        rule = format_args!("@container {container}{{{rule}}}").to_lean_string();
    }
    Ok(if conditional { protect(&rule) } else { rule })
}

/// Renders scope-bearing paths with selector boundaries intact until scopes bind
/// their roots. Returns a diagnostic when a conditional helper cannot be generated.
fn render_scoped_utility_steps(
    class_selector: &str,
    utility: &CompiledUtility,
    declaration: &str,
    nested_rule: Option<&NestedUtilityRule>,
    applications: &[VariantStep<'_>],
    identifiers: &IdentifierContext,
) -> Result<LeanString, CompileDiagnostic> {
    let Some((selector, target)) = rule_start(class_selector, utility, applications) else {
        return Ok(LeanString::new());
    };
    let steps = applications
        .iter()
        .enumerate()
        .filter_map(|(index, step)| {
            if target != Some(index) {
                return Some(*step);
            }
            Some(match *step {
                VariantStep::SelectorTemplate(_) | VariantStep::BareSelector { .. } => {
                    return None;
                }
                VariantStep::SelectorRule { declarations, .. } => VariantStep::SelectorRule {
                    selector: "&",
                    declarations,
                },
                VariantStep::SelectorMedia { condition, .. } => VariantStep::SelectorMedia {
                    selector: "&",
                    condition,
                },
                VariantStep::SelectorMediaRule {
                    declarations,
                    condition,
                    ..
                } => VariantStep::SelectorMediaRule {
                    selector: "&",
                    declarations,
                    condition,
                },
                _ => *step,
            })
        })
        .collect::<Vec<_>>();
    let body = wrap_nested_rule(
        if let Some(template) = &utility.selector {
            format_args!("{template}{{{declaration}}}").to_lean_string()
        } else {
            declaration.to_lean_string()
        },
        nested_rule,
    );
    let body = render_authored_variant_steps(&body, &steps, identifiers)?;
    let mut nested = format_args!("{selector}{{{body}}}").to_lean_string();
    fold_nested_host_rules(&mut nested);
    if let Some(hoisted) = hoist_pseudo_element_conditions(&nested) {
        nested = hoisted.into();
    }
    let mut rule = normalize_scopes(&nested).css.to_lean_string();
    if let Some(container) = &utility.container {
        rule = format_args!("@container {container}{{{rule}}}").to_lean_string();
    }
    Ok(rule)
}

/// Applies each runtime condition to the declaration body produced by the previous
/// condition. Returns a diagnostic if a condition cannot be lowered.
fn guard_declaration(
    mut declaration: LeanString,
    conditions: &[&str],
    identifiers: &IdentifierContext,
) -> Result<LeanString, CompileDiagnostic> {
    // Each pass includes the gate declarations from earlier passes in its body, so gate
    // names only have to survive this rule's own steps.
    let mut gates = Vec::new();
    for condition in conditions {
        let guarded = guard(&declaration, condition, identifiers, &gates)?;
        declaration = (guarded.css).into();
        gates.extend(guarded.gates);
    }
    Ok(declaration)
}

/// Substitutes `parent` into `template` as CSS Nesting does and drops branches that
/// cannot match after nesting.
///
/// Branches without pseudo-elements are substituted together as `:is(...)`, so
/// `:not(&)` excludes every branch and `& + &` pairs any two branches. `:is()` cannot
/// contain a pseudo-element, so each pseudo-element branch is substituted on its own.
/// Substituting the whole list as text into `& > *` would apply the combinator only to
/// the last branch.
fn nested_utility_selector(template: &str, parent: &str) -> LeanString {
    let branches = selector_list_branches(parent);
    let (elements, pseudo_elements): (Vec<&str>, Vec<&str>) = branches
        .into_iter()
        .partition(|branch| !selector_has_pseudo_element(branch));
    let grouped = match elements.as_slice() {
        [] => None,
        [branch] => Some((*branch).to_owned()),
        _ => Some(format!(":is({})", elements.join(","))),
    };
    let mut output = Vec::new();
    for parent in grouped.iter().map(String::as_str).chain(pseudo_elements) {
        let nested = instantiate_selector(template, parent);
        output.extend(
            selector_list_branches(&nested)
                .into_iter()
                .filter(|branch| !selector_cannot_match(branch))
                .map(str::to_owned),
        );
    }
    output.join(",").into()
}

/// Returns the selector that a rule starts from and, in [`VariantContext::Document`],
/// the index of the step that selects the element. Returns `None` for a document-level
/// path without such a step.
fn rule_start(
    class_selector: &str,
    utility: &CompiledUtility,
    steps: &[VariantStep<'_>],
) -> Option<(LeanString, Option<usize>)> {
    match utility.context {
        VariantContext::Element => Some((class_selector.to_lean_string(), None)),
        VariantContext::Document => {
            let (index, target) = document_rule_target(steps)?;
            Some((
                nesting_parent(target, utility, &steps[index + 1..]),
                Some(index),
            ))
        }
    }
}

/// Returns the index of the step that selects the element of a document-level rule,
/// with the selector of that element.
///
/// The first step with a selector must select the element: a
/// [`VariantStep::BareSelector`] selects it with its top-level form, and another
/// selector step selects it when its selector has no `&`. Returns `None` when a step
/// that refers to `&` comes first or when no step has a selector.
fn document_rule_target<'a>(steps: &[VariantStep<'a>]) -> Option<(usize, &'a str)> {
    steps.iter().enumerate().find_map(|(index, step)| {
        let selector = match *step {
            VariantStep::BareSelector { top_level, .. } => return Some(Some((index, top_level))),
            VariantStep::SelectorTemplate(selector)
            | VariantStep::SelectorRule { selector, .. }
            | VariantStep::SelectorMedia { selector, .. }
            | VariantStep::SelectorMediaRule { selector, .. } => selector,
            VariantStep::SelectorSuffix(_)
            | VariantStep::SelectorCondition(_)
            | VariantStep::Declarations(_)
            | VariantStep::Conditional(_) => return Some(None),
            VariantStep::Media(_)
            | VariantStep::Container(_)
            | VariantStep::Supports(_)
            | VariantStep::Scope(_)
            | VariantStep::StartingStyle
            | VariantStep::Layer(_) => return None,
        };
        Some((!selector_uses_subject(selector)).then_some((index, selector)))
    })?
}

/// Returns the selector that a document-level rule starts from.
///
/// A selector list that later steps or the utility's own selector substitute for `&` is
/// wrapped in `:is()`, so that each later selector applies to every branch, as `&` does
/// in CSS Nesting. A list that is used as written keeps its branches.
fn nesting_parent(
    target: &str,
    utility: &CompiledUtility,
    later: &[VariantStep<'_>],
) -> LeanString {
    let substituted = utility.selector.is_some()
        || later.iter().any(|step| {
            !matches!(
                step,
                VariantStep::Media(_)
                    | VariantStep::Container(_)
                    | VariantStep::Supports(_)
                    | VariantStep::Scope(_)
                    | VariantStep::Declarations(_)
                    | VariantStep::StartingStyle
                    | VariantStep::Layer(_)
            )
        });
    if substituted && selector_list_branches(target).len() > 1 {
        format_args!(":is({target})").to_lean_string()
    } else {
        target.to_lean_string()
    }
}

/// Wraps `rule` in the at-rules of the utility's conditional rule, innermost first.
/// Returns `rule` unchanged when `nested_rule` is `None`.
fn wrap_nested_rule(rule: LeanString, nested_rule: Option<&NestedUtilityRule>) -> LeanString {
    let Some(nested) = nested_rule else {
        return rule;
    };
    let rule = wrap_condition(&rule, nested.at_rule, &nested.condition);
    match &nested.parent {
        Some((at_rule, condition)) => wrap_condition(&rule, *at_rule, condition),
        None => rule,
    }
}

fn wrap_condition(rule: &str, at_rule: NestedUtilityAtRule, condition: &str) -> LeanString {
    match at_rule {
        NestedUtilityAtRule::Media => format_args!("@media {condition}{{{rule}}}").to_lean_string(),
        NestedUtilityAtRule::Supports => {
            format_args!("@supports ({condition}){{{rule}}}").to_lean_string()
        }
    }
}

#[cfg(test)]
mod render_step_tests {
    use lean_string::ToLeanStr;

    use stillwind_css::{CssMinifyOptions, minify_css};
    use stillwind_design_system::{UtilityOrder, VariantDeclaration};

    use super::super::resolve::CompiledUtilityDiagnosticData;
    use super::*;
    use crate::identifiers::{
        DEFAULT_HASH_LENGTH, GeneratorSet, IdentifierContext, IdentifierMode,
    };

    #[test]
    fn nested_utility_selectors_group_element_branches_and_split_pseudo_elements() {
        assert_eq!(
            nested_utility_selector(":not(&)", ".a:hover, .a:focus"),
            ":not(:is(.a:hover,.a:focus))"
        );
        assert_eq!(
            nested_utility_selector("& > *", ".a *::selection, .a:before, .a"),
            ".a > *"
        );
    }

    #[test]
    fn scope_paths_keep_the_utility_inside_absolute_roots_and_bind_explicit_subjects() {
        for (prelude, expected) in [
            (
                "(.card) to (& .stop)",
                "@scope(.card) to (:where(:scope) .stop){.sw_x:hover{color:red}}",
            ),
            (
                "(.card &)",
                "@scope(.card .sw_x:hover){:where(:scope){color:red}}",
            ),
            (
                "(& .card)",
                "@scope(.sw_x:hover .card){:where(:scope){color:red}}",
            ),
        ] {
            let css = render_utility_rule_path(
                ".sw_x",
                &utility(None, "color:red;"),
                "color:red;",
                None,
                &[
                    VariantApplication::SelectorSuffix(":hover"),
                    VariantApplication::Scope(prelude.into()),
                ],
                &identifiers(),
            )
            .unwrap();
            let css = minify_css(
                &css,
                &CssMinifyOptions {
                    include: vec!["Nesting".into()],
                    ..Default::default()
                },
            )
            .unwrap()
            .css;
            assert_eq!(css, expected, "{prelude}");
        }
    }

    fn identifiers() -> IdentifierContext {
        IdentifierContext::new(
            GeneratorSet::default(),
            IdentifierMode::Release,
            DEFAULT_HASH_LENGTH,
        )
    }

    fn utility(selector: Option<&str>, declaration: &str) -> CompiledUtility {
        CompiledUtility {
            banners: Vec::new(),
            diagnostic_data: CompiledUtilityDiagnosticData::default(),
            context: VariantContext::Element,
            variants: Vec::new(),
            variant_applications: Vec::new(),
            declaration: declaration.to_lean_str(),
            required_properties: Vec::new(),
            selector: (selector.map(LeanString::from)).map(Into::into),
            container: None,
            nested: Vec::new(),
            order: UtilityOrder::authored(None),
            candidate: "x".into(),
        }
    }

    /// The class selector is used directly, and a utility selector template is
    /// instantiated against it.
    #[test]
    fn render_utility_steps_uses_the_utility_selector_template() {
        let context = identifiers();
        assert_eq!(
            render_utility_steps(
                ".sw_x",
                &utility(None, "color:red;"),
                "color:red;",
                None,
                &[],
                &context
            )
            .unwrap(),
            ".sw_x{color:red;}"
        );
        assert_eq!(
            render_utility_steps(
                ".sw_x",
                &utility(Some("&:hover"), "color:red;"),
                "color:red;",
                None,
                &[],
                &context
            )
            .unwrap(),
            ".sw_x:hover{color:red;}"
        );
    }

    /// Selector steps rewrite the selector in place.
    #[test]
    fn render_utility_steps_rewrites_the_selector_in_place() {
        let context = identifiers();
        let steps = [VariantStep::SelectorSuffix(":hover")];
        assert_eq!(
            render_utility_steps(
                ".sw_x",
                &utility(None, "color:red;"),
                "color:red;",
                None,
                &steps,
                &context
            )
            .unwrap(),
            ".sw_x:hover{color:red;}"
        );
    }

    /// Condition steps wrap the rule from the inside out.
    #[test]
    fn render_utility_steps_wraps_conditions_in_order() {
        let context = identifiers();
        let steps = [
            VariantStep::Media("(min-width: 40rem)"),
            VariantStep::Supports("(display:grid)"),
            VariantStep::Container("(width > 10px)"),
            VariantStep::StartingStyle,
        ];
        assert_eq!(
            render_utility_steps(
                ".sw_x",
                &utility(None, "color:red;"),
                "color:red;",
                None,
                &steps,
                &context
            )
            .unwrap(),
            "@starting-style{@container (width > 10px){@media (min-width: 40rem){@supports (display:grid){.sw_x{color:red;}}}}}"
        );
    }

    /// A variant's declarations are only prepended when the body does not already set
    /// that property, and a nested rule wraps the whole result.
    #[test]
    fn render_utility_steps_prepends_missing_declarations_and_wraps_nested_rules() {
        let context = identifiers();
        let declarations = [VariantDeclaration {
            property: "color".to_lean_str(),
            value: "blue".to_lean_str(),
        }];
        let steps = [VariantStep::SelectorRule {
            selector: "&:hover",
            declarations: &declarations,
        }];
        assert_eq!(
            render_utility_steps(
                ".sw_x",
                &utility(None, "color:red;"),
                "color:red;",
                None,
                &steps,
                &context
            )
            .unwrap(),
            ".sw_x:hover{color:red;}"
        );
        assert_eq!(
            render_utility_steps(
                ".sw_x",
                &utility(None, "padding:0;"),
                "padding:0;",
                None,
                &steps,
                &context
            )
            .unwrap(),
            ".sw_x:hover{color:blue;padding:0;}"
        );
        let nested = NestedUtilityRule {
            policy_declarations: Vec::new(),
            compatibility: false,
            at_rule: NestedUtilityAtRule::Supports,
            condition: "display:grid".to_lean_str(),
            parent: None,
            declaration: "display:grid;".to_lean_str(),
            inside: false,
        };
        assert_eq!(
            render_utility_steps(
                ".sw_x",
                &utility(None, "color:red;"),
                "color:red;",
                Some(&nested),
                &[],
                &context
            )
            .unwrap(),
            "@supports (display:grid){.sw_x{color:red;}}"
        );
    }
}
