//! Color opacity expressions, compatibility branches, and theme shadow modifiers.

use std::collections::BTreeSet;

use cssparser::{ParseError, Parser, Token};
use lean_string::{LeanString, ToLeanString};

use stillwind_css::{
    find_css_functions, shadow_with_color_fallback, shadow_with_color_override,
    split_once_top_level, split_top_level,
};
use stillwind_source::JoinText;

use super::super::context::EvaluationContext;
use super::super::stillwind::COMPAT_COLOR_MODERN_SPACE;
use super::domains::resolve_value_domains;
use super::theme::{bare_token_literal, bare_token_value, theme_value, theme_value_literal};
use crate::ThemeIndex;

/// Resolves a color and an alpha, optionally followed by another alpha, to oklab
/// mixing. A 100% first alpha keeps the original color. Compatibility emission follows
/// resolution.
pub(in crate::evaluation) fn resolve_compat_color(arguments: &str) -> Option<LeanString> {
    let arguments = split_top_level(arguments, |token| matches!(token, Token::Comma));
    let (color, alpha, modern_alpha) = match arguments.as_slice() {
        [color, alpha] => (*color, *alpha, None),
        [color, alpha, modern_alpha] => (*color, *alpha, Some(modern_alpha.trim())),
        _ => return None,
    };
    let color = color.trim();
    let alpha = alpha.trim();
    if color.is_empty() || alpha.is_empty() {
        return None;
    }
    if color.eq_ignore_ascii_case("inherit") && alpha == "100%" {
        return Some(color.to_lean_string());
    }
    let mixed = if alpha == "100%" {
        color.to_lean_string()
    } else {
        format_args!("color-mix(in {COMPAT_COLOR_MODERN_SPACE}, {color} {alpha}, transparent)")
            .to_lean_string()
    };
    if let Some(modern_alpha) = modern_alpha {
        return Some(
            format_args!(
                "color-mix(in {COMPAT_COLOR_MODERN_SPACE}, {mixed} {modern_alpha}, transparent)"
            )
            .to_lean_string(),
        );
    }
    Some(mixed)
}

/// Returns a fallback declaration when mixing depends on variables or currentcolor.
/// Known theme values are expanded only in the fallback. Unknown values keep the
/// first color without its opacity, matching Tailwind's compatibility transform.
/// Mixes without an explicit interpolation method are preserved without a fallback.
/// Fully supported targets keep the original declaration without a capability query.
pub(crate) fn color_fallback(declaration: &str, theme: &ThemeIndex) -> Option<LeanString> {
    if !declaration.contains("color-mix(") {
        return None;
    }
    let (property, value) = declaration.split_once(':')?;
    let mut transform = ColorFallback {
        theme,
        required: false,
        runtime_color: false,
    };
    let fallback = transform.mixes(value, 0, false);
    (transform.required && !theme.target().supports_color_mix(transform.runtime_color))
        .then(|| format_args!("{property}:{fallback}").to_lean_string())
}

struct ColorFallback<'a> {
    theme: &'a ThemeIndex,
    required: bool,
    runtime_color: bool,
}

impl ColorFallback<'_> {
    fn mixes(&mut self, value: &str, depth: usize, inside_mix: bool) -> LeanString {
        if depth >= 32 {
            return value.to_lean_string();
        }

        let mut output = LeanString::new();
        let mut cursor = 0;
        let functions: &[&str] = if inside_mix {
            &["color-mix", "var"]
        } else {
            &["color-mix"]
        };
        for function in find_css_functions(value, functions, 0) {
            if function.start < cursor {
                continue;
            }
            let Some(end) = function.end else {
                continue;
            };
            output.push_str(&value[cursor..function.start]);
            if function.name_index == 1 {
                let original = &value[function.start..end];
                output.push_str(self.variable(original).unwrap_or(original));
                cursor = end;
                continue;
            }
            let arguments = &value[function.arguments];
            let parts = split_top_level(arguments, |token| matches!(token, Token::Comma));
            if parts.len() != 3 || !explicit_interpolation_method(parts[0]) {
                output.push_str(&value[function.start..end]);
                cursor = end;
                continue;
            }
            let runtime_color = parts
                .iter()
                .skip(1)
                .any(|part| !find_css_functions(first_component(part), &["var"], 0).is_empty());
            let (variables, unresolved) = self.variables(arguments);
            let current_color = contains_current_color(arguments);
            self.required |= variables || current_color;
            self.runtime_color |= runtime_color || current_color;
            if unresolved || current_color {
                output.push_str(&self.mixes(first_component(parts[1]), depth + 1, true));
            } else {
                let space = if self.required
                    && matches!(
                        parts[0].trim(),
                        "in oklab" | "in oklch" | "in lab" | "in lch"
                    ) {
                    "in srgb"
                } else {
                    parts[0].trim()
                };
                let first = self.mixes(parts[1].trim(), depth + 1, true);
                let second = self.mixes(parts[2].trim(), depth + 1, true);
                output.push_str(
                    &format_args!("color-mix({space}, {first}, {second})").to_lean_string(),
                );
            }
            cursor = end;
        }
        output.push_str(&value[cursor..]);
        output
    }

    fn variables(&self, value: &str) -> (bool, bool) {
        let mut cursor = 0;
        let mut found = false;
        let mut unresolved = false;
        for function in find_css_functions(value, &["var"], 0) {
            if function.start < cursor {
                continue;
            }
            let Some(end) = function.end else {
                continue;
            };
            found = true;
            unresolved |= self.variable(&value[function.start..end]).is_none();
            cursor = end;
        }
        (found, unresolved)
    }

    fn variable<'a>(&'a self, value: &str) -> Option<&'a str> {
        let mut variable = value;
        let mut seen = BTreeSet::new();
        loop {
            let function = find_css_functions(variable, &["var"], 0)
                .into_iter()
                .next()?;
            let name = split_top_level(&variable[function.arguments], |token| {
                matches!(token, Token::Comma)
            })
            .first()?
            .trim();
            if !seen.insert(name.to_owned()) {
                return None;
            }
            let token = self.theme.custom_property(name)?;
            let value = token.value.value.as_str();
            if value.eq_ignore_ascii_case("currentcolor") {
                return None;
            }
            if !value.starts_with("var(") {
                return Some(value);
            }
            variable = value;
        }
    }
}

/// Whether `method` starts with `in` and a color-space identifier, ignoring whitespace
/// and comments. The identifier may name a custom color space.
fn explicit_interpolation_method(method: &str) -> bool {
    let mut parser = Parser::new(method);
    matches!(parser.next(), Ok(Token::Ident(name)) if name.eq_ignore_ascii_case("in"))
        && matches!(parser.next(), Ok(Token::Ident(_)))
}

fn first_component(value: &str) -> &str {
    let value = value.trim_start();
    let mut parser = Parser::new(value);
    if let Ok(Token::Function(_)) = parser.next() {
        let _ = parser.parse_nested_block(|nested| {
            while nested.next().is_ok() {}
            Ok::<_, ParseError<()>>(())
        });
    }
    &value[..parser.position().byte_index()]
}

fn contains_current_color(value: &str) -> bool {
    fn scan(parser: &mut Parser<'_>) -> bool {
        while let Ok(token) = parser.next() {
            let found = match token {
                Token::Ident(name) => name.eq_ignore_ascii_case("currentcolor"),
                Token::Function(_) | Token::ParenthesisBlock | Token::SquareBracketBlock => parser
                    .parse_nested_block(|nested| Ok::<_, ParseError<()>>(scan(nested)))
                    .unwrap_or(false),
                _ => false,
            };
            if found {
                return true;
            }
        }
        false
    }
    scan(&mut Parser::new(value))
}

/// CSS-first extension for shadow utilities, whose shadow color a color utility
/// overrides. `--value()` emits the normal `var(--shadow-*)` reference; this function
/// reads the authored shadow and writes `var(<property>, <color>)` in place of its
/// color.
///
/// The first argument names the source: a theme namespace, such as `--shadow-*`, the
/// bare token that a utility without a capture reads, such as `--shadow`, or `[shadow]`
/// for an arbitrary value. A word before the source changes each shadow of the list:
/// `inset` adds the keyword, and `drop-shadow` writes each shadow as its own
/// `drop-shadow()`. The second argument names the custom property that holds the
/// overriding color, and the optional third is an alpha that the authored color
/// receives.
///
/// With the source alone, the shadow stays as the token or value writes it.
pub(in crate::evaluation) fn resolve_shadow_color(
    arguments: &str,
    capture: Option<&str>,
    theme: &EvaluationContext<'_>,
) -> Option<LeanString> {
    let arguments = split_top_level(arguments, |token| matches!(token, Token::Comma));
    let (source, override_color) = match arguments.as_slice() {
        [source] => (*source, None),
        [source, property] => (*source, Some((property.trim(), None))),
        [source, property, alpha] => (*source, Some((property.trim(), Some(alpha.trim())))),
        _ => return None,
    };
    let source = source.trim();
    let (wrapper, source) = source
        .split_once(char::is_whitespace)
        .map_or((None, source), |(wrapper, source)| {
            (Some(wrapper), source.trim_start())
        });
    let value = if source == "[shadow]" {
        resolve_value_domains(source, capture, theme)?
    } else {
        // A theme branch reads tokens only, so an arbitrary value reaches the `[shadow]`
        // branch.
        let pattern = source.strip_prefix("--")?;
        match (pattern.strip_suffix("-*"), capture) {
            (Some(name), Some(capture)) => {
                theme.token_in(name, capture)?;
                let namespace = theme.namespaces().get(name)?;
                if override_color.is_some() {
                    theme_value_literal(namespace, capture, theme)?
                } else {
                    theme_value(namespace, capture, theme)?
                }
            }
            (None, None) if override_color.is_some() => bare_token_literal(pattern, theme)?,
            (None, None) => bare_token_value(pattern, theme)?,
            _ => return None,
        }
    };
    let value = match override_color {
        // A variable hides the shadow's color, so it has no color to override.
        Some(_) if is_single_var_reference(&value) => value,
        Some((property, alpha)) => {
            property.strip_prefix("--").filter(|name| {
                !name.is_empty()
                    && name.chars().all(|character| {
                        character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
                    })
            })?;
            match alpha {
                Some(alpha) => shadow_with_color_fallback(&value, property, alpha),
                None => shadow_with_color_override(&value, property, None),
            }
            .into()
        }
        None => value,
    };
    let shadows = || split_top_level(&value, |token| matches!(token, Token::Comma)).into_iter();
    Some(match wrapper {
        None => value.into(),
        Some("inset") => shadows()
            .map(|shadow| format_args!("inset {}", shadow.trim()).to_lean_string())
            .collect::<Vec<_>>()
            .join_text(", "),
        Some("drop-shadow") => shadows()
            .map(|shadow| format_args!("drop-shadow({})", shadow.trim()).to_lean_string())
            .collect::<Vec<_>>()
            .join_text(" "),
        Some(_) => return None,
    })
}

/// Returns a fallback for relative colors that only the browser can compute, such as
/// `oklab(from var(--x) l a b / 25%)`: the declaration with the base color in place of
/// each relative color. Returns `None` when each relative color has a known base and
/// alpha, or when every target supports relative colors.
pub(in crate::evaluation) fn relative_color_fallback(
    declaration: &str,
    theme: &ThemeIndex,
) -> Option<LeanString> {
    if !declaration.contains("(from ") || theme.target().supports_relative_color() {
        return None;
    }
    let mut output = declaration.to_lean_string();
    let mut runtime = false;
    for call in find_css_functions(declaration, &["oklab"], 0)
        .into_iter()
        .rev()
    {
        let Some(base) = declaration[call.arguments.clone()].strip_prefix("from ") else {
            continue;
        };
        let (base, alpha) = split_once_top_level(base, |token| matches!(token, Token::Delim('/')));
        let base = base.trim().strip_suffix("l a b")?.trim_end();
        runtime |= base.starts_with("var(")
            || alpha.is_some_and(|alpha| alpha.trim_start().starts_with("var("));
        output.replace_range(call.start..call.end?, base);
    }
    runtime.then_some(output)
}

/// True when `value` consists of exactly one `var()` function.
fn is_single_var_reference(value: &str) -> bool {
    find_css_functions(value, &["var"], 0)
        .first()
        .is_some_and(|function| function.start == 0 && function.end == Some(value.len()))
}

#[cfg(test)]
mod tests {
    use stillwind_source::{CssSourceName, FileId};
    use stillwind_test_support::{assert_css_eq, css_source, fixture_css};

    use super::*;
    use crate::{BrowserTargets, DesignSystemOptions, DesignSystemSnapshot, resolve_utility};

    fn snapshot(target: &[&str]) -> DesignSystemSnapshot {
        let source = css_source(
            FileId(1),
            fixture_css("@import \"tailwindcss\"; @theme {--color-linked:var(--external);}"),
        )
        .unwrap();
        DesignSystemSnapshot::from_source(
            &source,
            CssSourceName::from("test.css"),
            DesignSystemOptions {
                target: BrowserTargets::parse(target).unwrap(),
                ..DesignSystemOptions::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn fallback_values_match_tailwind_for_theme_arbitrary_and_runtime_values() {
        let snapshot = snapshot(&[]);
        let theme = snapshot.theme();
        for (candidate, expected, conditional) in [
            (
                "bg-[red]/50",
                "background-color:color-mix(in oklab, red 50%, transparent);",
                false,
            ),
            (
                "bg-red-500/100",
                "background-color:var(--color-red-500);",
                false,
            ),
            ("bg-(--brand)/50", "background-color:var(--brand);", true),
            (
                "bg-linked/50",
                "background-color:var(--color-linked);",
                true,
            ),
            ("bg-[red]/(--opacity)", "background-color:red;", true),
            ("bg-current/0", "background-color:currentcolor;", true),
            (
                "shadow-[color:red]/50",
                "--tw-shadow-color:color-mix(in srgb, red 50%, transparent);",
                true,
            ),
        ] {
            let output = resolve_utility(candidate, theme).unwrap().unwrap();
            assert_css_eq!(output.declaration, expected);
            assert_eq!(
                output.nested.iter().any(|rule| rule.compatibility),
                conditional,
                "{candidate}"
            );
        }
    }

    #[test]
    fn only_fully_supported_targets_remove_generated_compatibility() {
        for (target, fallback) in [
            (vec![], true),
            (vec!["chrome110"], true),
            (vec!["chrome111", "firefox112"], true),
            (vec!["safari16.2"], true),
            (vec!["safari16.6"], true),
            (vec!["chrome111", "firefox113", "safari17", "ios17"], false),
        ] {
            let snapshot = snapshot(&target);
            for candidate in [
                "bg-red-500/50",
                "bg-current/0",
                "bg-(--brand)/50",
                "shadow-red-500/50",
            ] {
                let output = resolve_utility(candidate, snapshot.theme())
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    output.nested.iter().any(|rule| rule.compatibility),
                    fallback,
                    "{target:?}: {candidate}"
                );
                if !fallback {
                    assert!(output.declaration.contains("color-mix(in oklab"));
                    assert!(!output.declaration.contains("color-mix(in srgb"));
                }
            }
        }
    }

    #[test]
    fn arbitrary_color_mix_uses_the_same_fallback_transform() {
        let snapshot = snapshot(&[]);
        let output = resolve_utility(
            "[color:color-mix(in_oklab,var(--external)_50%,transparent)]",
            snapshot.theme(),
        )
        .unwrap()
        .unwrap();
        assert_css_eq!(output.declaration, "color:var(--external);");
        assert_eq!(output.nested.len(), 1);
    }

    #[test]
    fn color_fallback_requires_an_explicit_interpolation_method_and_two_colors() {
        let snapshot = snapshot(&[]);
        for value in [
            "color-mix(currentcolor 50%,transparent)",
            "color-mix(var(--external),red)",
            "color-mix(var(--color-red-500))",
            "color-mix(in)",
            "color-mix(in,var(--external),red)",
            "color-mix(in oklab,currentcolor,red,blue)",
        ] {
            assert_eq!(
                color_fallback(&format!("color:{value}"), snapshot.theme()),
                None,
                "{value}"
            );
        }
        for method in ["in oklab", " IN oklab", "/* note, blue */ in oklab"] {
            assert_css_eq!(
                color_fallback(
                    &format!("color:color-mix({method},currentcolor 50%,transparent)"),
                    snapshot.theme()
                )
                .unwrap(),
                "color:currentcolor"
            );
        }
    }

    #[test]
    fn relative_colors_of_variables_fall_back_to_their_base() {
        let snapshot = snapshot(&[]);
        for (declaration, expected) in [
            (
                "--s:0 1px oklab(from var(--x) l a b / 25%)",
                Some("--s:0 1px var(--x)"),
            ),
            (
                "--s:0 1px oklab(from red l a b / var(--a))",
                Some("--s:0 1px red"),
            ),
            ("--s:0 1px oklab(from red l a b / 25%)", None),
        ] {
            assert_eq!(
                relative_color_fallback(declaration, snapshot.theme()).as_deref(),
                expected,
                "{declaration}"
            );
        }
    }

    #[test]
    fn single_var_references_cover_the_whole_value() {
        assert!(is_single_var_reference("var(--x)"));
        assert!(is_single_var_reference("var(--x, 0 1px red)"));
        assert!(!is_single_var_reference("0 1px var(--x)"));
        assert!(!is_single_var_reference("var(--x) var(--y)"));
    }

    #[test]
    fn opacity_expressions_handle_keywords_and_explicit_alpha() {
        assert_eq!(
            resolve_compat_color("red, 50%"),
            Some("color-mix(in oklab, red 50%, transparent)".into())
        );
        assert_eq!(
            resolve_compat_color("inherit, 100%"),
            Some("inherit".into())
        );
        assert_eq!(resolve_compat_color("red"), None);
        assert_eq!(resolve_compat_color(", 50%"), None);
    }
}
