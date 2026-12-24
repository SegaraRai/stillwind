//! Classification of an authored variant body.
//!
//! A body must contain `@slot`, which marks where the utility's declarations go; a body
//! without a slot cannot produce a rule and is not a variant. The body is then
//! classified by its outermost construct: a media, container, or support condition,
//! a scope, a layer, a starting-style block, a nested `@variant`, or a selector rule.
//! Nested wrappers retain their authored order.
//!
//! A selector rule is a nested style rule, so a selector without `&` is relative to the
//! styled element as in CSS Nesting: `:hover { @slot; }` styles hovered descendants in
//! every context. A definition with [`VariantScope::Document`] keeps its selectors as
//! written, and an `&`-less selector of such a definition resolves to
//! [`VariantApplication::BareSelector`], which selects the element of a variant stack
//! that has not selected one yet.
//!
//! A selector rule may also declare properties of its own (for example a `group`
//! variant that also sets a custom property). Those declarations are kept separate from
//! the utility's declarations so the emitter can place them correctly. Declarations of a
//! rule without a direct slot, beside a rule that has one, apply on their own.

use std::ops::Range;

use cssparser::{Parser, Token};
use lean_string::ToLeanStr;

use stillwind_css::{
    CssBlock, CssNode, CssNodeKind, absolutize_nested_selector, parse_scope_prelude,
    parse_structure, selector_is_valid, selector_uses_subject, validate_css_syntax,
};

use super::application::{VariantApplication, VariantDeclaration};
use crate::VariantScope;

/// Resolves the comma-separated variant sequences of a `@variant` prelude inside a
/// definition to one application for each sequence. Returns `None` when a sequence does
/// not resolve.
type NestedVariants<'a> = &'a dyn Fn(&str) -> Option<Vec<VariantApplication>>;

/// Classifies one variant body whose `&`-less selectors are nested style rules.
///
/// The body cannot contain `@variant`. See [`resolve_definition_body`].
pub(in crate::evaluation) fn resolve_variant_body(body: &str) -> Option<VariantApplication> {
    resolve_definition_body(body, VariantScope::Nested, &|_| None)
}

/// Classifies one variant body of a definition with the declared `scope`.
///
/// A body with several top-level blocks, and a rule with several slots, is a compound
/// application and is resolved per slot, in authored order. `nested` resolves the
/// `@variant` blocks of the body, which wrap their slots in the variants. [`None`] means
/// the body has no slot, is empty, or is not a construct the emitter can place.
///
/// A selector rule without declarations resolves to
/// [`VariantApplication::BareSelector`] when `scope` is [`VariantScope::Document`] and
/// no branch of its selector contains `&`. A selector rule inside `@media` resolves to
/// [`VariantApplication::SelectorMedia`] with the same selector.
pub(in crate::evaluation) fn resolve_definition_body(
    body: &str,
    scope: VariantScope,
    nested: NestedVariants<'_>,
) -> Option<VariantApplication> {
    let nodes = parse_structure(body);
    if !has_slot(&nodes) {
        return None;
    }
    validate_css_syntax(body).ok()?;
    let definition = DefinitionBody {
        css: body,
        scope,
        nested,
    };
    definition.resolve(&nodes, 0..body.len())
}

/// A definition body whose structure is parsed. The ranges of its nodes address `css`.
struct DefinitionBody<'a> {
    css: &'a str,
    scope: VariantScope,
    nested: NestedVariants<'a>,
}

impl DefinitionBody<'_> {
    /// Classifies `nodes`, which are all nodes of the text in `contents`.
    fn resolve(&self, nodes: &[CssNode], contents: Range<usize>) -> Option<VariantApplication> {
        if nodes.is_empty() || self.has_stray_text(nodes, contents) {
            return None;
        }
        if !nodes.iter().all(is_block) {
            return self.resolve_mixed_contents(nodes);
        }
        let [node] = nodes else {
            return nodes
                .iter()
                .map(|node| self.resolve(std::slice::from_ref(node), node.range.clone()))
                .collect::<Option<Vec<_>>>()
                .map(VariantApplication::Compound);
        };
        match &node.kind {
            CssNodeKind::AtRule {
                name,
                prelude,
                block: Some(block),
            } => self.resolve_at_rule(name, self.css[prelude.clone()].trim(), block),
            CssNodeKind::StyleRule { selector, block } => {
                self.resolve_style_rule(&self.css[selector.clone()], block)
            }
            _ => None,
        }
    }

    /// Whether `contents` has text that belongs to none of `nodes`, which are all nodes
    /// of the text, or a block that is not closed. Whitespace, comments, and semicolons
    /// do not count.
    fn has_stray_text(&self, nodes: &[CssNode], contents: Range<usize>) -> bool {
        let stray = |range: Range<usize>| {
            let mut parser = Parser::new(&self.css[range]);
            std::iter::from_fn(|| Some(*parser.next().ok()? != Token::Semicolon)).any(|text| text)
        };
        let mut cursor = contents.start;
        for node in nodes {
            let unclosed = matches!(
                &node.kind,
                CssNodeKind::StyleRule { block, .. }
                    | CssNodeKind::AtRule { block: Some(block), .. }
                    if block.close.is_none()
            );
            if unclosed || stray(cursor..node.range.start) {
                return true;
            }
            cursor = node.range.end;
        }
        stray(cursor..contents.end)
    }

    /// Resolves the at-rule `name` with the trimmed prelude `condition`.
    fn resolve_at_rule(
        &self,
        name: &str,
        condition: &str,
        block: &CssBlock,
    ) -> Option<VariantApplication> {
        let wrapper = match name {
            "media" if !condition.is_empty() => VariantApplication::Media(condition.to_lean_str()),
            "container" if !condition.is_empty() => {
                VariantApplication::Container(condition.to_lean_str())
            }
            "supports" if !condition.is_empty() => {
                VariantApplication::Supports(condition.to_lean_str())
            }
            "starting-style" if condition.is_empty() => VariantApplication::StartingStyle,
            "layer" if !condition.contains(',') => {
                VariantApplication::Layer(condition.to_lean_str())
            }
            "scope" if parse_scope_prelude(condition).is_some() => {
                VariantApplication::Scope(condition.to_lean_str())
            }
            "variant" => match (self.nested)(condition)?.as_slice() {
                [application] => application.clone(),
                applications => VariantApplication::Compound(applications.to_vec()),
            },
            _ => return None,
        };
        if is_slot(&block.children) {
            return Some(wrapper);
        }
        let inner = self.resolve(&block.children, block.contents.clone())?;
        let VariantApplication::Media(condition) = &wrapper else {
            return Some(nest(wrapper, inner));
        };
        if name != "media" {
            return Some(nest(wrapper, inner));
        }
        Some(match inner {
            VariantApplication::SelectorTemplate(selector)
            | VariantApplication::BareSelector { selector, .. }
                if selector != "&" =>
            {
                VariantApplication::SelectorMedia {
                    selector,
                    condition: condition.clone(),
                }
            }
            VariantApplication::SelectorRule {
                selector,
                declarations,
            } if selector != "&" => VariantApplication::SelectorMediaRule {
                selector,
                declarations,
                condition: condition.clone(),
            },
            inner => nest(wrapper, inner),
        })
    }

    /// Resolves a rule with the selector as written. Nested rules in its block apply
    /// inside the selector.
    fn resolve_style_rule(&self, selector: &str, block: &CssBlock) -> Option<VariantApplication> {
        if block.children.iter().any(is_block) {
            let outer = selector_application(selector, Vec::new(), self.scope)?;
            let inner = self.resolve(&block.children, block.contents.clone())?;
            return Some(nest(outer, inner));
        }
        let (slot, declarations) = self.slot_and_declarations(&block.children)?;
        if slot {
            return selector_application(selector, declarations, self.scope);
        }
        if declarations.is_empty() {
            return None;
        }
        let outer = selector_application(selector, Vec::new(), self.scope)?;
        Some(nest(outer, VariantApplication::Declarations(declarations)))
    }

    /// Resolves the contents of a rule that has `@slot` or declarations beside nested
    /// rules with slots, such as `@slot; &:hover { @slot; }`.
    ///
    /// The direct slot applies to `&` with the declarations of the contents, and each
    /// nested rule adds its own applications after it. Declarations without a direct
    /// slot become [`VariantApplication::Declarations`].
    fn resolve_mixed_contents(&self, nodes: &[CssNode]) -> Option<VariantApplication> {
        let (rules, statements): (Vec<&CssNode>, Vec<&CssNode>) =
            nodes.iter().partition(|node| is_block(node));
        let (slot, declarations) = self.slot_and_declarations(statements)?;
        let mut applications = Vec::with_capacity(rules.len() + 1);
        if slot {
            let selector = "&".to_lean_str();
            applications.push(if declarations.is_empty() {
                VariantApplication::SelectorTemplate(selector)
            } else {
                VariantApplication::SelectorRule {
                    selector,
                    declarations,
                }
            });
        } else if !declarations.is_empty() {
            applications.push(VariantApplication::Declarations(declarations));
        }
        for rule in rules {
            applications.push(self.resolve(std::slice::from_ref(rule), rule.range.clone())?);
        }
        Some(if applications.len() == 1 {
            applications.swap_remove(0)
        } else {
            VariantApplication::Compound(applications)
        })
    }

    /// Reads the nodes of a rule without nested blocks: whether they contain `@slot`, and
    /// the declarations. Returns `None` for another statement and for a declaration
    /// without a property or value.
    fn slot_and_declarations<'n>(
        &self,
        nodes: impl IntoIterator<Item = &'n CssNode>,
    ) -> Option<(bool, Vec<VariantDeclaration>)> {
        let mut slot = false;
        let mut declarations = Vec::new();
        for node in nodes {
            match &node.kind {
                CssNodeKind::Declaration { property, value } => {
                    let property = self.css[property.clone()].trim();
                    let value = self.css[value.clone()].trim();
                    if property.is_empty() || value.is_empty() {
                        return None;
                    }
                    declarations.push(VariantDeclaration {
                        property: property.to_lean_str(),
                        value: value.to_lean_str(),
                    });
                }
                _ if is_slot(std::slice::from_ref(node)) => slot = true,
                _ => return None,
            }
        }
        Some((slot, declarations))
    }
}

/// Returns the application of a rule with `selector` as written and the `declarations`
/// beside its slot, or `None` for an empty or invalid selector.
///
/// With [`VariantScope::Nested`], `&` is inserted as [`absolutize_nested_selector`]
/// describes. A selector of a [`VariantScope::Document`] definition stays as written. It
/// can also stand without an enclosing rule when no branch contains `&`.
fn selector_application(
    selector: &str,
    declarations: Vec<VariantDeclaration>,
    scope: VariantScope,
) -> Option<VariantApplication> {
    if selector.is_empty() {
        return None;
    }
    let template = match scope {
        VariantScope::Nested => absolutize_nested_selector(selector).to_lean_str(),
        VariantScope::Document => selector.to_lean_str(),
    };
    if !selector_is_valid(&template) {
        return None;
    }
    Some(if !declarations.is_empty() {
        VariantApplication::SelectorRule {
            selector: template,
            declarations,
        }
    } else if scope == VariantScope::Document && !selector_uses_subject(selector) {
        VariantApplication::BareSelector {
            selector: template,
            top_level: selector.to_lean_str(),
        }
    } else {
        VariantApplication::SelectorTemplate(template)
    })
}

/// Applies `inner` inside `outer`.
///
/// Each alternative of a compound application is nested on its own, so the result keeps
/// one sequence for each slot. The template `&` in `inner` adds nothing to `outer`, and
/// the declarations of a rule for `&` move to the selector of `outer`.
fn nest(outer: VariantApplication, inner: VariantApplication) -> VariantApplication {
    match (outer, inner) {
        (VariantApplication::Compound(outer), inner) => VariantApplication::Compound(
            outer
                .into_iter()
                .map(|outer| nest(outer, inner.clone()))
                .collect(),
        ),
        (outer, VariantApplication::Compound(inner)) => VariantApplication::Compound(
            inner
                .into_iter()
                .map(|inner| nest(outer.clone(), inner))
                .collect(),
        ),
        (outer, _) if ends_with_declarations(&outer) => outer,
        (outer, VariantApplication::SelectorTemplate(selector)) if selector == "&" => outer,
        (
            VariantApplication::SelectorTemplate(selector),
            VariantApplication::SelectorRule {
                selector: inner,
                declarations,
            },
        ) if inner == "&" => VariantApplication::SelectorRule {
            selector,
            declarations,
        },
        (outer, inner) => {
            let mut sequence = Vec::new();
            for application in [outer, inner] {
                match application {
                    VariantApplication::Sequence(children) => sequence.extend(children),
                    application => sequence.push(application),
                }
            }
            VariantApplication::Sequence(sequence)
        }
    }
}

/// Whether `application` replaces the declarations of the utility, so that no
/// application can follow it.
fn ends_with_declarations(application: &VariantApplication) -> bool {
    match application {
        VariantApplication::Declarations(_) => true,
        VariantApplication::Sequence(children) => {
            children.last().is_some_and(ends_with_declarations)
        }
        _ => false,
    }
}

/// Whether `node` is a rule with a block, and not a statement or declaration.
fn is_block(node: &CssNode) -> bool {
    matches!(
        node.kind,
        CssNodeKind::StyleRule { .. } | CssNodeKind::AtRule { block: Some(_), .. }
    )
}

/// Whether `nodes` or their descendants contain a `@slot;` statement.
fn has_slot(nodes: &[CssNode]) -> bool {
    nodes.iter().any(|node| {
        matches!(&node.kind, CssNodeKind::AtRule { name, prelude, block: None } if name == "slot" && prelude.is_empty())
            || has_slot(node.children())
    })
}

/// Whether `nodes` consists of one `@slot;` statement.
fn is_slot(nodes: &[CssNode]) -> bool {
    matches!(nodes, [CssNode { kind: CssNodeKind::AtRule { name, prelude, block: None }, .. }] if name == "slot" && prelude.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_blocks_adjacent_to_parentheses_and_brackets() {
        for (body, expected) in [
            (
                "@media (hover:hover){&:hover{@slot;}}",
                VariantApplication::SelectorMedia {
                    selector: "&:hover".into(),
                    condition: "(hover:hover)".into(),
                },
            ),
            (
                "@supports (display:grid){@slot;}",
                VariantApplication::Supports("(display:grid)".into()),
            ),
            (
                "@container panel (width>1px){@slot;}",
                VariantApplication::Container("panel (width>1px)".into()),
            ),
            (
                "&:is(:hover,:focus){@slot;}",
                VariantApplication::SelectorTemplate("&:is(:hover,:focus)".into()),
            ),
            (
                r#"&[data-value="{"]{@slot;}"#,
                VariantApplication::SelectorTemplate(r#"&[data-value="{"]"#.into()),
            ),
        ] {
            assert_eq!(resolve_variant_body(body), Some(expected), "{body}");
        }
    }

    #[test]
    fn slots_beside_nested_rules_add_applications_in_authored_order() {
        let selector = |text: &str| VariantApplication::SelectorTemplate(text.into());
        for (body, expected) in [
            (
                "@slot; &:hover { @slot; }",
                VariantApplication::Compound(vec![selector("&"), selector("&:hover")]),
            ),
            (
                "&:hover { @slot; &:focus { @slot; } }",
                VariantApplication::Compound(vec![
                    selector("&:hover"),
                    VariantApplication::Sequence(vec![selector("&:hover"), selector("&:focus")]),
                ]),
            ),
            (
                "@layer inner { &:hover { @slot; } }",
                VariantApplication::Sequence(vec![
                    VariantApplication::Layer("inner".into()),
                    selector("&:hover"),
                ]),
            ),
            (
                "@media print { color: red; @slot; }",
                VariantApplication::Sequence(vec![
                    VariantApplication::Media("print".into()),
                    VariantApplication::SelectorRule {
                        selector: "&".into(),
                        declarations: vec![VariantDeclaration {
                            property: "color".into(),
                            value: "red".into(),
                        }],
                    },
                ]),
            ),
        ] {
            assert_eq!(resolve_variant_body(body), Some(expected), "{body}");
        }
        let declarations = || {
            VariantApplication::Declarations(vec![VariantDeclaration {
                property: "color".into(),
                value: "red".into(),
            }])
        };
        for (body, expected) in [
            (
                "@slot; & .a { color: red; }",
                vec![
                    selector("&"),
                    VariantApplication::Sequence(vec![selector("& .a"), declarations()]),
                ],
            ),
            (
                "color: red; &:hover { @slot; }",
                vec![declarations(), selector("&:hover")],
            ),
            (
                "@media print { color: red; } @media screen { @slot; }",
                vec![
                    VariantApplication::Sequence(vec![
                        VariantApplication::Media("print".into()),
                        declarations(),
                    ]),
                    VariantApplication::Media("screen".into()),
                ],
            ),
        ] {
            assert_eq!(
                resolve_variant_body(body),
                Some(VariantApplication::Compound(expected)),
                "{body}"
            );
        }
    }

    #[test]
    fn nested_variants_wrap_each_slot() {
        let nested = |prelude: &str| match prelude {
            "wide" => Some(vec![VariantApplication::Media("(width > 1px)".into())]),
            "hover, print" => Some(vec![
                VariantApplication::SelectorTemplate("&:hover".into()),
                VariantApplication::Media("print".into()),
            ]),
            _ => None,
        };
        let resolve = |body| resolve_definition_body(body, VariantScope::Nested, &nested);
        assert_eq!(
            resolve("@variant wide { &:focus { @slot; } }"),
            Some(VariantApplication::Sequence(vec![
                VariantApplication::Media("(width > 1px)".into()),
                VariantApplication::SelectorTemplate("&:focus".into()),
            ]))
        );
        assert_eq!(
            resolve("&:focus { @variant hover, print { @slot; } }"),
            Some(VariantApplication::Compound(vec![
                VariantApplication::Sequence(vec![
                    VariantApplication::SelectorTemplate("&:focus".into()),
                    VariantApplication::SelectorTemplate("&:hover".into()),
                ]),
                VariantApplication::Sequence(vec![
                    VariantApplication::SelectorTemplate("&:focus".into()),
                    VariantApplication::Media("print".into()),
                ]),
            ]))
        );
        assert_eq!(resolve("@variant nope { @slot; }"), None);
    }

    #[test]
    fn subject_dependency_comes_from_selector_tokens_inside_retained_wrappers() {
        for (body, expected) in [
            (
                "@media print { @supports (display:grid) { &:hover { @slot; } } }",
                true,
            ),
            (
                "@container panel (width > 1px) { @media print { @slot; } }",
                false,
            ),
            (r#":is(&, [data-value="&"]) { @slot; }"#, true),
        ] {
            let application = resolve_variant_body(body).unwrap();
            assert_eq!(
                application.uses_subject(),
                expected,
                "{body}: {application:?}"
            );
        }
    }

    #[test]
    fn recognizes_selector_media_supports_and_rejects_missing_slots() {
        assert_eq!(
            resolve_variant_body("&:hover { @slot; }"),
            Some(VariantApplication::SelectorTemplate("&:hover".into()))
        );
        assert_eq!(
            resolve_variant_body("@media (hover:hover) { @slot; }"),
            Some(VariantApplication::Media("(hover:hover)".into()))
        );
        assert_eq!(
            resolve_variant_body("@supports (display:grid) { @slot; }"),
            Some(VariantApplication::Supports("(display:grid)".into()))
        );
        assert_eq!(resolve_variant_body("&:hover {color:red;}"), None);
        for body in ["color: { @slot; }", "&: { @slot; }", ".a, { @slot; }"] {
            assert_eq!(resolve_variant_body(body), None, "{body}");
        }
        for (body, selector) in [
            (":hover { @slot; }", "& :hover"),
            ("> .item { @slot; }", "& > .item"),
            (":hover, .open { @slot; }", "& :hover, & .open"),
            ("&:hover, .open { @slot; }", "&:hover, & .open"),
            (
                r#"[data-value="&{"] .\& { @slot; }"#,
                r#"& [data-value="&{"] .\&"#,
            ),
            (
                "::view-transition-old(*) { @slot; }",
                "& ::view-transition-old(*)",
            ),
        ] {
            assert_eq!(
                resolve_variant_body(body),
                Some(VariantApplication::SelectorTemplate(selector.into())),
                "{body}"
            );
        }
        assert_eq!(
            resolve_variant_body("@media print { .open { @slot; } }"),
            Some(VariantApplication::SelectorMedia {
                selector: "& .open".into(),
                condition: "print".into(),
            })
        );
        assert_eq!(
            resolve_definition_body(":host { @slot; }", VariantScope::Document, &|_| None),
            Some(VariantApplication::BareSelector {
                selector: ":host".into(),
                top_level: ":host".into(),
            })
        );
        assert_eq!(
            resolve_definition_body(
                "@media print { :host { @slot; } }",
                VariantScope::Document,
                &|_| None
            ),
            Some(VariantApplication::SelectorMedia {
                selector: ":host".into(),
                condition: "print".into(),
            })
        );
        for body in ["& {", "& { @slot; } trailing"] {
            assert_eq!(resolve_variant_body(body), None, "{body}");
        }
    }
}
