//! Extraction of authored keyframes for the emitted theme block.
//!
//! Only the keyframes the used tokens ask for are emitted, and each requested rule is
//! copied verbatim, including its whitespace and nested frames. The name comparison is
//! exact and anchored at `@keyframes`, so a request for `spin` does not select
//! `spin-fast`. A rule whose braces never close contributes nothing rather than a
//! truncated rule that would change the animation.

use cssparser::{ParseError, Parser, Token};
use lean_string::{LeanStr, LeanString};

use stillwind_css::{CssNode, CssNodeKind, parse_structure};

/// One complete `@keyframes` rule.
pub(in crate::compiler) struct KeyframesRule<'a> {
    pub(in crate::compiler) name: &'a str,
    /// The rule as written.
    pub(in crate::compiler) css: &'a str,
}

/// Returns the top-level `@keyframes` rules of `css` in authored order.
pub(in crate::compiler) fn keyframes_rules(css: &str) -> Vec<KeyframesRule<'_>> {
    parse_structure(css)
        .into_iter()
        .filter_map(|node| match node.kind {
            CssNodeKind::AtRule {
                name,
                prelude,
                block: Some(block),
            } if name == "keyframes" && block.close.is_some() => Some(KeyframesRule {
                name: &css[prelude],
                css: &css[node.range],
            }),
            _ => None,
        })
        .collect()
}

/// Copies the `@keyframes` rules of `css` that `names` lists, in authored order.
///
/// A name that does not appear is skipped silently: a theme may reference a keyframe
/// declared by the host's own CSS, and that is not an error here.
pub(in crate::compiler) fn extract_authored_keyframes(css: &str, names: &[LeanStr]) -> LeanString {
    if names.is_empty() {
        return LeanString::new();
    }
    keyframes_rules(css)
        .into_iter()
        .filter(|rule| names.iter().any(|name| name.as_str() == rule.name))
        .map(|rule| rule.css)
        .collect()
}

/// Whether `value`, an `animation` or `animation-name` value, contains the keyframes name
/// `name` in any of its animations, also in the arguments of a function such as `var()`.
pub(in crate::compiler) fn animation_names_keyframes(value: &str, name: &str) -> bool {
    fn contains_ident(parser: &mut Parser<'_>, name: &str) -> bool {
        let mut found = false;
        while let Ok(token) = parser.next() {
            match token {
                Token::Ident(ident) => found |= ident.as_ref() == name,
                Token::Function(_) | Token::ParenthesisBlock => {
                    found |= parser
                        .parse_nested_block(|inner| {
                            Ok::<_, ParseError<()>>(contains_ident(inner, name))
                        })
                        .unwrap_or_default();
                }
                _ => {}
            }
        }
        found
    }
    contains_ident(&mut Parser::new(value), name)
}

/// Returns the `names` that a declaration of `animation` or `animation-name` in `css`
/// contains, as Tailwind selects the keyframes of a theme.
///
/// A name in a `var()` fallback counts, so an animation that refers to an undeclared
/// token selects its keyframes.
pub(in crate::compiler) fn referenced_keyframes<'a>(
    css: &str,
    names: impl IntoIterator<Item = &'a str>,
) -> Vec<LeanStr> {
    fn collect<'a>(css: &'a str, nodes: &[CssNode], values: &mut Vec<&'a str>) {
        for node in nodes {
            if let CssNodeKind::Declaration { property, value } = &node.kind
                && ["animation", "animation-name"]
                    .iter()
                    .any(|name| css[property.clone()].trim().eq_ignore_ascii_case(name))
            {
                values.push(&css[value.clone()]);
            }
            collect(css, node.children(), values);
        }
    }

    let names = names
        .into_iter()
        .filter(|name| css.contains(name))
        .collect::<Vec<_>>();
    if names.is_empty() {
        return Vec::new();
    }
    let mut values = Vec::new();
    collect(css, &parse_structure(css), &mut values);
    names
        .into_iter()
        .filter(|name| {
            values
                .iter()
                .any(|value| animation_names_keyframes(value, name))
        })
        .map(LeanStr::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_stands_anywhere_in_each_animation_of_a_list() {
        for (value, expected) in [
            ("500ms both fade-in, 1s linear slide", true),
            ("1s slide, var(--x, fade-in 1s)", true),
            ("1s fade-in-up, 'fade-in'", false),
        ] {
            assert_eq!(
                animation_names_keyframes(value, "fade-in"),
                expected,
                "{value}"
            );
        }
    }

    #[test]
    fn animation_declarations_select_keyframes_by_name() {
        assert_eq!(
            referenced_keyframes(
                ".x{animation:1s a;&:hover{animation-name:none, b}}\
                 .y{animation:var(--animate-c, c 1s);transition:d 1s;content:'d'}",
                ["a", "b", "c", "d"]
            ),
            ["a", "b", "c"]
        );
    }

    #[test]
    fn selects_requested_frames_and_preserves_non_frame_css() {
        let css = "a{}@keyframes spin {from{x:0}to{x:1}}b{}@keyframes fade {to{x:0}}";
        assert_eq!(
            extract_authored_keyframes(css, &["fade".into(), "missing".into()]),
            "@keyframes fade {to{x:0}}"
        );

        assert_eq!(
            extract_authored_keyframes("@keyframes x {", &["x".into()]),
            ""
        );
    }
}
