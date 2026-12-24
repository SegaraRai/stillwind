//! Non-compound steps shared by authored and generated CSS renderers.
//!
//! A [`VariantStep`] is one effect a variant has on a rule, expressed without reference
//! to which renderer is applying it: a selector suffix or template, the declarations a
//! variant contributes, and the at-rules that contain everything else. Compound
//! applications are flattened here into alternative paths, so the authored `@variant`
//! path and the generated utility path expand the same inputs through the same code and
//! cannot drift apart.

use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{
    ClassMatcher, ClassTest, append_element_condition, fold_host_conditions,
    instantiate_variant_selector, selector_cannot_match_host, selector_class_tests,
    selector_is_subject_condition, selector_list_branches,
};
use stillwind_design_system::{
    ThemeIndex, VariantApplication, VariantDeclaration, resolve_utility, resolve_variant,
};
use stillwind_diagnostics::LintDiagnostic;
use stillwind_syntax::Variant;

/// One non-compound effect of a variant.
#[derive(Clone, Copy)]
pub(super) enum VariantStep<'a> {
    /// Custom-property test evaluated on the target element or pseudo-element.
    Conditional(
        /// Validated presence test or `--name:value` comparison, optionally prefixed by
        /// one `!`.
        &'a str,
    ),
    /// Appends a selector suffix to the current selector.
    SelectorSuffix(
        /// CSS selector suffix, including its combinators or punctuation; no separator
        /// is inserted.
        &'a str,
    ),
    /// Instantiates a selector template against the current selector.
    SelectorTemplate(
        /// CSS selector template with ampersands marking the current selector.
        &'a str,
    ),
    /// A selector written without `&`. Where an element is selected, it applies like
    /// [`Self::SelectorTemplate`]; otherwise `top_level` selects the element.
    BareSelector {
        /// CSS selector template for use where an element is selected.
        selector: &'a str,
        /// CSS selector list without `&`.
        top_level: &'a str,
    },
    /// Adds a compound selector condition to the final originating element.
    SelectorCondition(
        /// Selector fragment inserted before any pseudo-element in the final compound.
        &'a str,
    ),
    /// Applies a selector and contributes declarations.
    SelectorRule {
        /// CSS selector template with ampersand substitution sites, without braces.
        selector: &'a str,
        /// Variant declarations in their emission order.
        declarations: &'a [VariantDeclaration],
    },
    /// Applies a selector inside a media query.
    SelectorMedia {
        /// CSS selector template with ampersand substitution sites, without braces.
        selector: &'a str,
        /// Media query prelude without @media or braces; internal whitespace is
        /// retained.
        condition: &'a str,
    },
    /// Applies a selector and declarations inside a media query.
    SelectorMediaRule {
        /// CSS selector template with ampersand substitution sites, without braces.
        selector: &'a str,
        /// Variant declarations in their emission order.
        declarations: &'a [VariantDeclaration],
        /// Media query prelude without @media or braces; internal whitespace is
        /// retained.
        condition: &'a str,
    },
    /// Declarations that take the place of the rule's own. It is the last step of its
    /// path.
    Declarations(&'a [VariantDeclaration]),
    /// A CSS `@media` wrapper.
    Media(
        /// Query prelude without `@media` or braces; includes required condition
        /// parentheses.
        &'a str,
    ),
    /// A CSS `@container` wrapper.
    Container(
        /// Container query prelude without `@container` or braces, including any
        /// container name.
        &'a str,
    ),
    /// A CSS `@supports` wrapper.
    Supports(
        /// Support condition without `@supports` or braces, including its outer
        /// parentheses.
        &'a str,
    ),
    /// A scope boundary whose explicit nesting selectors bind when it is rendered.
    Scope(&'a str),
    /// A CSS `@starting-style` wrapper with no prelude.
    StartingStyle,
    /// The name of a cascade layer without `@layer`, which is empty for an anonymous
    /// layer.
    Layer(&'a str),
}

/// Expands alternatives and sequential compositions, preserving authored branch order.
///
/// The returned order is the order a reader sees in the source: alternatives of one
/// compound application keep their written order, and later applications only multiply
/// the paths. The Compound alternatives use an explicit stack; sequential children
/// share this expansion.
///
/// The declarations of a variant such as `before` belong to the element that the variant
/// selects, so they must not depend on later applications. When one follows, they get a
/// path of their own that ends with [`VariantStep::Declarations`]: `before:hover` gives
/// `&::before` with the declarations and `&::before:hover` without them. Such a path is not
/// extended.
pub(super) fn variant_paths(applications: &[VariantApplication]) -> Vec<Vec<VariantStep<'_>>> {
    let mut paths = vec![Vec::new()];
    for application in applications {
        let mut pending = vec![application];
        let mut alternatives = Vec::new();
        while let Some(application) = pending.pop() {
            let step = match application {
                VariantApplication::Compound(children) => {
                    pending.extend(children.iter().rev());
                    continue;
                }
                VariantApplication::Sequence(children) => {
                    alternatives.extend(variant_paths(children));
                    continue;
                }
                VariantApplication::SelectorSuffix(suffix) => VariantStep::SelectorSuffix(suffix),
                VariantApplication::SelectorTemplate(selector) => {
                    VariantStep::SelectorTemplate(selector)
                }
                VariantApplication::BareSelector {
                    selector,
                    top_level,
                } => VariantStep::BareSelector {
                    selector,
                    top_level,
                },
                VariantApplication::SelectorCondition(condition) => {
                    VariantStep::SelectorCondition(condition)
                }
                VariantApplication::SelectorRule {
                    selector,
                    declarations,
                } => VariantStep::SelectorRule {
                    selector,
                    declarations,
                },
                VariantApplication::SelectorMedia {
                    selector,
                    condition,
                } => VariantStep::SelectorMedia {
                    selector,
                    condition,
                },
                VariantApplication::SelectorMediaRule {
                    selector,
                    declarations,
                    condition,
                } => VariantStep::SelectorMediaRule {
                    selector,
                    declarations,
                    condition,
                },
                VariantApplication::Declarations(declarations) => {
                    VariantStep::Declarations(declarations)
                }
                VariantApplication::Media(condition) => VariantStep::Media(condition),
                VariantApplication::Container(condition) => VariantStep::Container(condition),
                VariantApplication::Supports(condition) => VariantStep::Supports(condition),
                VariantApplication::Scope(prelude) => VariantStep::Scope(prelude),
                VariantApplication::Conditional(condition) => VariantStep::Conditional(condition),
                VariantApplication::StartingStyle => VariantStep::StartingStyle,
                VariantApplication::Layer(name) => VariantStep::Layer(name),
            };
            alternatives.push(vec![step]);
        }
        let mut extended = Vec::new();
        for path in paths {
            if matches!(path.last(), Some(VariantStep::Declarations(_))) {
                extended.push(path);
                continue;
            }
            let (declarations, path) = detach_declarations(path);
            extended.extend(declarations);
            extended.extend(alternatives.iter().map(|steps| {
                let mut path = path.clone();
                path.extend(steps);
                path
            }));
        }
        paths = extended;
    }
    paths
}

/// Separates the declarations of the last step of `path`. Returns the path that only has
/// them, when the step declares any, and the path without them.
fn detach_declarations(
    mut path: Vec<VariantStep<'_>>,
) -> (Option<Vec<VariantStep<'_>>>, Vec<VariantStep<'_>>) {
    let (step, declarations) = match path.last() {
        Some(VariantStep::SelectorRule {
            selector,
            declarations,
        }) => (VariantStep::SelectorTemplate(selector), *declarations),
        Some(VariantStep::SelectorMediaRule {
            selector,
            declarations,
            condition,
        }) => (
            VariantStep::SelectorMedia {
                selector,
                condition,
            },
            *declarations,
        ),
        _ => return (None, path),
    };
    path.pop();
    path.push(step);
    let mut separate = path.clone();
    separate.push(VariantStep::Declarations(declarations));
    (Some(separate), path)
}

/// Whether every step of every path is a condition that can wrap a rule without a
/// selector of its own.
///
/// Definition-level rules such as keyframes and view-transition pseudo-elements have no
/// element to select, so only `@media` and `@supports` can contain them.
fn conditions_only(paths: &[Vec<VariantStep<'_>>]) -> bool {
    paths
        .iter()
        .flatten()
        .all(|step| matches!(step, VariantStep::Media(_) | VariantStep::Supports(_)))
}

/// Returns the `document-scoped-selector` diagnostic for `variant` when the rule it
/// produces would apply to the document instead of to the styled element.
///
/// A selector without the nesting subject is live wherever the stylesheet loads, which
/// a `style()` call must not author; document-wide CSS belongs in a stylesheet.
/// Conditions and selectors that keep the subject are unaffected. When some branches of
/// the selector list could test the styled element on their own, as `:hover` in
/// `[:hover,:root]`, the diagnostic names the first other branch, which keeps the whole
/// list document-wide.
pub(super) fn document_scoped_selector(
    variant: &Variant,
    theme: &ThemeIndex,
) -> Option<LintDiagnostic> {
    let application = resolve_variant(variant, theme).ok()?;
    let selector = stillwind_design_system::document_scoped_selector(&application)?;
    let branches = selector_list_branches(selector);
    let mut scoped = branches
        .iter()
        .filter(|branch| !selector_is_subject_condition(branch));
    let branch = scoped
        .next()
        .filter(|_| scoped.count() + 1 < branches.len())
        .map(|branch| (*branch).to_lean_str());
    Some(LintDiagnostic::DocumentScopedSelector {
        selector: selector.to_lean_str(),
        branch,
    })
}

/// Returns the first test of the `class` attribute that names a utility in the selectors
/// that `variant` produces, as the selector spells it, or `None` when no test does.
///
/// A test names a utility when its value is a utility, such as `.border-b`, or, for a
/// test of the start or of any part of the attribute, when a value appended to it gives
/// a utility, such as `size-` in `[class*='size-']`. Generated class names contain
/// neither, so the test does not see the utilities of an element that `style()` styles.
pub(crate) fn utility_class_test(variant: &Variant, theme: &ThemeIndex) -> Option<LeanStr> {
    let application = resolve_variant(variant, theme).ok()?;
    variant_paths(std::slice::from_ref(&application))
        .iter()
        .find_map(|path| {
            let selector = path_selector(path);
            selector_class_tests(&selector)
                .into_iter()
                .find(|test| names_utility(test, theme))
                .map(|test| selector[test.range].to_lean_str())
        })
}

/// Returns whether the value of `test` is a utility or, for a test of the start or of
/// any part of the attribute, the start of a utility with an arbitrary value.
fn names_utility(test: &ClassTest, theme: &ThemeIndex) -> bool {
    let value = test.value.as_str();
    if value.is_empty() || value.contains(|c: char| c.is_whitespace() || c == ':') {
        return false;
    }
    let resolves = |raw: &str| matches!(resolve_utility(raw, theme), Ok(Ok(_)));
    resolves(value)
        || (matches!(
            test.matcher,
            ClassMatcher::Prefix | ClassMatcher::Substring | ClassMatcher::DashPrefix
        ) && ["[1px]", "[red]", "(--value)"]
            .iter()
            .any(|arbitrary| resolves(&format_args!("{value}{arbitrary}").to_lean_string())))
}

/// Returns the selector that one variant path produces from `&`.
pub(super) fn path_selector(path: &[VariantStep<'_>]) -> LeanString {
    let mut selector = "&".to_lean_string();
    for step in path {
        match *step {
            VariantStep::SelectorSuffix(suffix) => {
                selector.push_str(suffix);
            }
            VariantStep::SelectorTemplate(template)
            | VariantStep::BareSelector {
                selector: template, ..
            }
            | VariantStep::SelectorRule {
                selector: template, ..
            }
            | VariantStep::SelectorMedia {
                selector: template, ..
            }
            | VariantStep::SelectorMediaRule {
                selector: template, ..
            } => {
                selector = instantiate_variant_selector(template, &selector);
            }
            VariantStep::SelectorCondition(condition) => {
                selector = append_element_condition(&selector, condition);
            }
            _ => {}
        }
    }
    selector
}

/// Returns the first selector of `variants` that tests a shadow host in a way that
/// cannot match. Variants that do not resolve produce no result.
pub(super) fn unmatched_host_selector(variants: &[Variant], theme: &ThemeIndex) -> Option<LeanStr> {
    let applications = variants
        .iter()
        .map(|variant| resolve_variant(variant, theme).ok())
        .collect::<Option<Vec<_>>>()?;
    variant_paths(&applications).iter().find_map(|path| {
        let selector = fold_host_conditions(&path_selector(path));
        selector_cannot_match_host(&selector).then(|| selector.to_lean_str())
    })
}

/// One condition wrapper a rule is nested under.
#[derive(Debug)]
pub(crate) enum OptionCondition {
    /// `@media <condition>`
    Media(LeanStr),
    /// `@supports <condition>`
    Supports(LeanStr),
}

impl OptionCondition {
    /// The wrapper one resolved variant step produces.
    ///
    /// A step that cannot wrap a rule is not a condition, so the caller drops the utility rather
    /// than emitting it unconditionally.
    fn from_step(step: &VariantStep<'_>) -> Option<Self> {
        match step {
            VariantStep::Media(condition) => Some(Self::Media((*condition).to_lean_str())),
            VariantStep::Supports(condition) => Some(Self::Supports((*condition).to_lean_str())),
            _ => None,
        }
    }

    /// Wraps one rule in this condition.
    fn wrap(&self, rule: &str) -> LeanString {
        match self {
            Self::Media(condition) => format_args!("@media {condition}{{{rule}}}").to_lean_string(),
            Self::Supports(condition) => {
                format_args!("@supports {condition}{{{rule}}}").to_lean_string()
            }
        }
    }
}

/// Wraps one rule in a condition path, outermost condition first.
pub(crate) fn wrap_conditions(rule: &str, path: &[OptionCondition]) -> LeanString {
    path.iter()
        .rev()
        .fold(rule.to_lean_string(), |wrapped, condition| {
            condition.wrap(&wrapped)
        })
}

/// The condition paths one variant list produces, or `None` when a variant cannot wrap
/// a rule.
///
/// A view-transition pseudo-element has no element state of its own and no container
/// ancestor, so only media and supports conditions can wrap it. Any other variant fails
/// the utility rather than dropping its condition silently.
pub(crate) fn condition_paths(
    variants: &[Variant],
    theme: &ThemeIndex,
) -> Option<Vec<Vec<OptionCondition>>> {
    let applications = condition_applications(variants, theme)?;
    application_condition_paths(&applications)
}

/// The condition paths one already-resolved application list produces, or `None` when a
/// step cannot wrap a rule.
pub(super) fn application_condition_paths(
    applications: &[VariantApplication],
) -> Option<Vec<Vec<OptionCondition>>> {
    variant_paths(applications)
        .iter()
        .map(|path| path.iter().map(OptionCondition::from_step).collect())
        .collect()
}

/// Resolves a bucket utility's variants into the applications a pseudo-element rule can
/// carry.
fn condition_applications(
    variants: &[Variant],
    theme: &ThemeIndex,
) -> Option<Vec<VariantApplication>> {
    let mut applications = Vec::new();
    for variant in variants {
        match resolve_variant(variant, theme).ok()? {
            VariantApplication::Compound(children) => {
                applications.extend(children);
            }
            application => {
                applications.push(application);
            }
        }
    }
    conditions_only(&variant_paths(&applications)).then_some(applications)
}

#[cfg(test)]
mod tests {
    use stillwind_design_system::{UtilityOrder, VariantContext};

    use super::super::stylesheet::render_authored_variant_path;
    use super::super::utilities::render_utility_rule_path;
    use super::super::utilities::{CompiledUtility, CompiledUtilityDiagnosticData};
    use super::*;
    use crate::identifiers::{
        DEFAULT_HASH_LENGTH, GeneratorSet, IdentifierContext, IdentifierMode,
    };

    fn identifiers() -> IdentifierContext {
        IdentifierContext::new(
            GeneratorSet::default(),
            IdentifierMode::Release,
            DEFAULT_HASH_LENGTH,
        )
    }

    /// Renders one authored variant path with the compiler's own helper names.
    fn render_variant_path(body: &str, applications: &[VariantApplication]) -> LeanString {
        render_authored_variant_path(body, applications, &identifiers())
            .expect("the default generator cannot reject a name")
    }

    #[test]
    fn variant_declarations_do_not_depend_on_later_variants() {
        let content = [VariantDeclaration {
            property: "content".into(),
            value: "\"\"".into(),
        }];
        let before = VariantApplication::SelectorRule {
            selector: "&::before".into(),
            declarations: content.to_vec(),
        };
        let states = VariantApplication::Compound(vec![
            VariantApplication::SelectorTemplate("&:hover".into()),
            VariantApplication::Media("print".into()),
        ]);
        let paths = |applications: &[VariantApplication]| {
            variant_paths(applications)
                .iter()
                .map(|path| {
                    (
                        path.len(),
                        matches!(path.last(), Some(VariantStep::Declarations(_))),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(paths(std::slice::from_ref(&before)), [(1, false)]);
        assert_eq!(
            paths(&[before, states]),
            [(2, true), (2, false), (2, false)]
        );
    }

    #[test]
    fn sequential_wrappers_retain_every_condition_and_alternative() {
        let applications = [VariantApplication::Sequence(vec![
            VariantApplication::Container("panel (width > 1px)".into()),
            VariantApplication::Supports("(display:grid)".into()),
            VariantApplication::Compound(vec![
                VariantApplication::SelectorTemplate("&:hover".into()),
                VariantApplication::SelectorTemplate("&:focus".into()),
            ]),
        ])];
        let css = render_variant_path("color:red;", &applications);
        assert_eq!(
            css.matches("@container panel (width > 1px)").count(),
            2,
            "{css}"
        );
        assert_eq!(css.matches("@supports (display:grid)").count(), 2, "{css}");
        assert!(css.contains("&:hover") && css.contains("&:focus"), "{css}");
    }

    #[test]
    fn nested_alternatives_render_in_both_css_paths() {
        let applications = [
            VariantApplication::Compound(vec![
                VariantApplication::SelectorSuffix(":hover"),
                VariantApplication::Compound(vec![VariantApplication::SelectorSuffix(":focus")]),
            ]),
            VariantApplication::Media("print".into()),
        ];
        assert_eq!(
            render_variant_path("color:red;", &applications),
            "&:hover{@media print{color:red;}}&:focus{@media print{color:red;}}"
        );
        let utility = CompiledUtility {
            banners: Vec::new(),
            diagnostic_data: CompiledUtilityDiagnosticData::default(),
            context: VariantContext::Element,
            required_properties: Vec::new(),
            variants: Vec::new(),
            variant_applications: Vec::new(),
            declaration: "color:red;".into(),
            selector: None,
            container: None,
            nested: Vec::new(),
            order: UtilityOrder::authored(None),
            candidate: (LeanString::new()).into(),
        };
        assert_eq!(
            render_utility_rule_path(
                ".x",
                &utility,
                "color:red;",
                None,
                &applications,
                &identifiers(),
            )
            .expect("the default generator cannot reject a name"),
            "@media print{.x:hover{color:red;}}@media print{.x:focus{color:red;}}"
        );
        assert_eq!(
            render_variant_path("color:red;", &[VariantApplication::Compound(Vec::new())]),
            ""
        );
    }
}
