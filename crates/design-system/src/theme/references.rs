//! Replaces the build-time functions of CSS values and at-rule conditions.
//!
//! Tailwind replaces `--theme()`, `theme()`, `--alpha()`, and the scale functions such
//! as `--spacing()` at build time, not in the browser, so the result depends on which
//! tokens are active. [`resolve_theme_references`] replaces the references to tokens,
//! and [`ReferenceContext`] decides whether a reference becomes a `var()` reference or
//! the value of the token. [`resolve_css_functions`] replaces the other functions.
//!
//! An undefined token with a fallback becomes the fallback. An undefined token without
//! one removes the declaration or rule that contains it, which the functions report
//! with `None`.
//!
//! `theme()` with a v3 path, such as `theme(colors.red.500)`, has no value. It stays
//! unchanged in a declaration, and stylesheet lint reports it.

use cssparser::{Parser, Token};
use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{find_css_functions, split_once_top_level};

use super::declarations::{ThemeValue, ThemeValueMode};

/// Lowers scale functions such as `--spacing(<value>)` and Tailwind's public
/// `--alpha(<color> / <alpha>)` function outside CSS strings, as Tailwind 4.3 lowers
/// them.
///
/// Each entry of `scales` names a scale function, such as `--spacing`, and the text
/// that refers to its scale token, such as `var(--spacing)`, or `None` when the scale
/// token is not active. `--spacing(n)` becomes `calc(<scale> * n)`, except that `0`
/// becomes `0px` and `1` becomes the scale itself. Empty `--spacing()` is the value
/// domain of `--value()` and `--modifier()`, so it is kept. `--alpha()` without a
/// top-level `/` is Stillwind's alpha placeholder of utility bodies, so it is also
/// kept.
///
/// Returns `None` for a malformed call, for a scale function without an active scale,
/// and for expansion beyond the size or nesting limits.
pub(crate) fn resolve_css_functions(
    value: &str,
    scales: &[(LeanString, Option<LeanString>)],
) -> Option<LeanString> {
    let names = std::iter::once("--alpha")
        .chain(scales.iter().map(|(name, _)| name.as_str()))
        .collect::<Vec<_>>();
    let mut output = LeanString::from(value);
    for _ in 0..32 {
        let mut changed = false;
        let calls = find_css_functions(&output, &names, 0);
        let leaves: Vec<_> = calls
            .iter()
            .enumerate()
            .filter(|(index, call)| {
                calls
                    .get(index + 1)
                    .is_none_or(|next| next.start >= call.end.unwrap_or(output.len()))
            })
            .map(|(_, call)| call.clone())
            .collect();
        for call in leaves.into_iter().rev() {
            let end = call.end?;
            let arguments = output[call.arguments.clone()].trim();
            let replacement = if let Some((_, scale)) = call
                .name_index
                .checked_sub(1)
                .and_then(|index| scales.get(index))
            {
                if arguments.is_empty() {
                    continue;
                }
                let scale = scale.as_deref()?;
                // Tailwind replaces 0 with `0px` to keep a <length> for `calc()`, and 1
                // with the scale itself, also when a unit follows the number.
                // Other values keep the authored argument text.
                match leading_number(arguments) {
                    Some(0.0) => "0px".to_owned(),
                    Some(1.0) => scale.to_owned(),
                    _ => format!("calc({scale} * {arguments})"),
                }
            } else {
                let (color, opacity) =
                    split_once_top_level(arguments, |token| matches!(token, Token::Delim('/')));
                let Some(opacity) = opacity else {
                    continue;
                };
                let color = color.trim();
                let opacity = opacity.trim();
                if color.is_empty() || opacity.is_empty() {
                    return None;
                }
                // Tailwind's `withAlpha()` multiplies every plain number by 100, so
                // `--alpha(red / 50)` means 5000%, which `color-mix()` rejects, so the
                // declaration is dropped by the browser. Stillwind's own alpha modifiers
                // treat a number above 1 as a percentage instead; this function keeps
                // Tailwind's result because CSS packages are written against it.
                let percentage = opacity.parse::<f64>().map_or_else(
                    |_| opacity.to_owned(),
                    |value| format!("{}%", value * 100.0),
                );
                if percentage == "100%" {
                    color.to_owned()
                } else {
                    format!("color-mix(in oklab, {color} {percentage}, transparent)")
                }
            };
            output.replace_range(call.start..end, &replacement);
            changed = true;
        }
        if !changed {
            return Some(output);
        }
        if output.len() > 1_048_576 {
            return None;
        }
    }
    None
}

/// Returns the number of `value` when it is one number, percentage, or dimension.
fn leading_number(value: &str) -> Option<f64> {
    let mut parser = Parser::new(value);
    let number = match parser.next().ok()? {
        Token::Number { value, .. } | Token::Dimension { value, .. } => f64::from(*value),
        Token::Percentage { unit_value, .. } => f64::from(*unit_value) * 100.0,
        _ => return None,
    };
    parser.is_exhausted().then_some(number)
}

/// A malformed `--theme()` reference and its byte offset within a value.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ThemeReferenceError {
    /// The function starting at the byte offset has no closing parenthesis.
    #[error("`--theme()` has no closing parenthesis")]
    Unterminated {
        /// Zero-based byte offset within the value.
        offset: usize,
    },
    /// The function does not name a custom property.
    #[error("`{reference}` is not a custom property name")]
    InvalidProperty {
        /// Zero-based byte offset within the value.
        offset: usize,
        /// Name supplied as the first function argument.
        reference: LeanStr,
    },
}

impl ThemeReferenceError {
    /// Byte offset of the failing function within its input value.
    pub const fn offset(&self) -> usize {
        match self {
            Self::Unterminated { offset } | Self::InvalidProperty { offset, .. } => *offset,
        }
    }

    /// Replaces the offset with `offset`, for a value whose own offsets do not address the
    /// input.
    #[must_use]
    pub(super) fn at(mut self, offset: usize) -> Self {
        match &mut self {
            Self::Unterminated { offset: current }
            | Self::InvalidProperty {
                offset: current, ..
            } => *current = offset,
        }
        self
    }

    /// Moves the offset by `base`, for a value that starts at `base` in a longer input.
    #[must_use]
    pub(super) fn shifted(mut self, base: usize) -> Self {
        match &mut self {
            Self::Unterminated { offset } | Self::InvalidProperty { offset, .. } => *offset += base,
        }
        self
    }
}

/// Where a value with theme references appears, which decides what replaces them.
///
/// A token of an `@theme inline` block and a `--theme()` reference with the `inline`
/// keyword, such as `--theme(--color-red inline)`, become the value of the token in
/// every context.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReferenceContext {
    /// A declaration of authored CSS or of a definition. Both functions become `var()`
    /// references.
    Declaration,
    /// The value of a `@theme` token. Both functions become `var()` references, and the
    /// fallback `initial` of an undefined token omits the token.
    Token,
    /// An arbitrary value of a candidate. `--theme()` becomes a `var()` reference, and
    /// `theme()` becomes the value of the token.
    ArbitraryValue,
    /// The condition of an at-rule such as `@media`, which cannot contain `var()`. Both
    /// functions become the value of the token.
    Condition,
}

impl ReferenceContext {
    /// Whether the function `legacy`, `theme()` if true and `--theme()` otherwise,
    /// becomes the value of the token.
    const fn inlines(self, legacy: bool) -> bool {
        match self {
            Self::Declaration | Self::Token => false,
            Self::ArbitraryValue => legacy,
            Self::Condition => true,
        }
    }
}

/// Replaces every `--theme()` reference and every `theme()` reference to a custom
/// property in `value`. `token` returns the active token with a complete name.
///
/// Scanning respects CSS syntax, so a reference inside a string is left alone. A
/// modifier such as `/ 50%` applies the opacity to the token and not to the fallback.
/// The value of a token can contain further references, which are replaced in the same
/// context.
///
/// Returns `Ok(None)` when an undefined token has no usable fallback, when `theme()`
/// reads a v3 path in a context that requires a value, or when references are nested
/// deeper than 64 levels.
///
/// # Errors
///
/// Returns the offset and syntax cause for an invalid reference or argument list.
pub(crate) fn resolve_theme_references<'a>(
    value: &str,
    context: ReferenceContext,
    token: &impl Fn(&str) -> Option<&'a ThemeValue>,
) -> Result<Option<LeanString>, ThemeReferenceError> {
    resolve_references(value, context, token, 0, 0)
}

/// Replaces the references in `value` in the same way as [`resolve_theme_references`].
/// `depth` is the nesting level of fallback arguments and token values. `base_offset`
/// is the offset of `value` in the original input, and error offsets include it.
///
/// # Errors
///
/// Returns the offset and the cause of an invalid reference or argument list.
fn resolve_references<'a>(
    value: &str,
    context: ReferenceContext,
    token: &impl Fn(&str) -> Option<&'a ThemeValue>,
    depth: usize,
    base_offset: usize,
) -> Result<Option<LeanString>, ThemeReferenceError> {
    if depth > 64 {
        return Ok(None);
    }

    let mut output = LeanString::with_capacity(value.len());
    let mut cursor = 0;
    for found in find_css_functions(value, &["--theme", "theme"], 0) {
        let start = found.start;
        if start < cursor {
            continue;
        }
        let legacy = found.name_index == 1;
        if legacy && !names_custom_property(&value[found.arguments.clone()]) {
            if context.inlines(true) {
                return Ok(None);
            }
            continue;
        }
        output.push_str(&value[cursor..start]);
        let offset = base_offset + start;
        let end = found
            .end
            .ok_or(ThemeReferenceError::Unterminated { offset })?;
        let arguments_start = found.arguments.start;
        let arguments = &value[found.arguments];
        let reference = ThemeReference::parse(arguments).map_err(|reference| {
            ThemeReferenceError::InvalidProperty {
                offset,
                reference: reference.to_lean_str(),
            }
        })?;
        let fallback = match reference.fallback {
            None => None,
            Some("initial") => {
                (context != ReferenceContext::Token).then(|| LeanString::from("initial"))
            }
            Some(fallback) => resolve_references(
                fallback,
                context,
                token,
                depth + 1,
                // The fallback ends the arguments, apart from trailing whitespace.
                base_offset + arguments_start + arguments.trim_end().len() - fallback.len(),
            )?,
        };
        let replacement = match token(reference.name) {
            None => fallback,
            Some(token_value) => {
                let text = if reference.inline
                    || context.inlines(legacy)
                    || token_value.mode == ThemeValueMode::Inline
                {
                    // The value of the token is not part of the input, so an invalid
                    // reference in it has no offset to report.
                    let value =
                        resolve_references(&token_value.value.value, context, token, depth + 1, 0)
                            .unwrap_or_default();
                    if context == ReferenceContext::Condition {
                        // The value of an alias such as `--theme(--breakpoint-md)` already
                        // is a `var()` reference, which a condition cannot contain.
                        value.map(|value| follow_token_references(&value, token))
                    } else {
                        value
                    }
                } else if token_value.reference {
                    // No rule declares the token, so its value is the fallback.
                    resolve_references(
                        &token_value.value.value,
                        ReferenceContext::Declaration,
                        token,
                        depth + 1,
                        0,
                    )
                    .unwrap_or_default()
                    .map(|value| {
                        format_args!("var({}, {value})", token_value.name.value).to_lean_string()
                    })
                } else {
                    Some(token_value.reference_text().into())
                };
                text.map(|text| {
                    if let Some(opacity) = reference.opacity {
                        with_opacity(&text, opacity)
                    } else if let Some(fallback) = fallback
                        .as_deref()
                        .filter(|fallback| *fallback != "initial")
                    {
                        with_variable_fallback(&text, fallback)
                    } else {
                        text
                    }
                })
            }
        };
        let Some(replacement) = replacement else {
            // Later references are still checked, so that the caller can report a
            // malformed one.
            resolve_references(&value[end..], context, token, depth, base_offset + end)?;
            return Ok(None);
        };
        output.push_str(&replacement);
        cursor = end;
    }
    output.push_str(&value[cursor..]);
    Ok(Some(output))
}

/// Replaces each `var()` reference to a token in `value` with the value of that token.
/// References to other custom properties remain. Returns `value` unchanged when more than
/// 32 replacements are necessary, as for tokens that refer to themselves.
pub(super) fn follow_token_references<'a>(
    value: &str,
    token: &impl Fn(&str) -> Option<&'a ThemeValue>,
) -> LeanString {
    let mut output = value.to_lean_string();
    for _ in 0..32 {
        let reference = find_css_functions(&output, &["var"], 0)
            .into_iter()
            .find_map(|call| {
                let (name, _) = split_once_top_level(&output[call.arguments], |token| {
                    matches!(token, Token::Comma)
                });
                let token = token(name.trim())?;
                Some((call.start..call.end?, token.value.value.clone()))
            });
        let Some((range, replacement)) = reference else {
            return output;
        };
        output.replace_range(range, &replacement);
    }
    value.to_lean_string()
}

/// Whether the arguments of `theme()` name a custom property, with or without quotes,
/// and not a v3 path.
fn names_custom_property(arguments: &str) -> bool {
    arguments
        .trim_start()
        .trim_start_matches(['"', '\''])
        .starts_with("--")
}

/// Returns the name of the custom property that the arguments of a `theme()` or
/// `--theme()` call refer to, without an opacity modifier, the `inline` keyword, and
/// the fallback. Returns `None` for malformed arguments and for a v3 path.
#[must_use]
pub fn theme_reference_name(arguments: &str) -> Option<&str> {
    ThemeReference::parse(arguments)
        .ok()
        .map(|reference| reference.name)
}

/// The arguments of one `--theme()` call, or of a `theme()` call that names a custom
/// property.
struct ThemeReference<'a> {
    /// Complete name of the custom property, with the escapes as written.
    name: &'a str,
    /// Whether the `inline` keyword follows the name.
    inline: bool,
    /// Nonempty opacity after `/`.
    opacity: Option<&'a str>,
    /// Nonempty text after the first top-level comma, without surrounding whitespace.
    fallback: Option<&'a str>,
}

impl<'a> ThemeReference<'a> {
    /// Parses the text between the parentheses of a call.
    ///
    /// # Errors
    ///
    /// Returns the text that must be a custom property name but is not one.
    fn parse(arguments: &'a str) -> Result<Self, &'a str> {
        let (reference, fallback) =
            split_once_top_level(arguments, |token| matches!(token, Token::Comma));
        let reference = reference.trim();
        let reference = ['"', '\'']
            .into_iter()
            .find_map(|quote| reference.strip_prefix(quote)?.strip_suffix(quote))
            .unwrap_or(reference);
        let (target, opacity) =
            split_once_top_level(reference, |token| matches!(token, Token::Delim('/')));
        let opacity = opacity.map(str::trim);
        if opacity.is_some_and(str::is_empty) {
            return Err(reference.trim());
        }
        // `inline` ends the reference, so it follows the opacity when there is one.
        let strip_inline = |text: &'a str| {
            text.strip_suffix("inline")
                .filter(|rest| rest.ends_with(char::is_whitespace))
                .map(str::trim_end)
        };
        let (target, opacity, inline) = match opacity {
            Some(opacity) => match strip_inline(opacity) {
                Some(opacity) => (target, Some(opacity), true),
                None => (target, Some(opacity), false),
            },
            None => match strip_inline(target.trim_end()) {
                Some(target) => (target, None, true),
                None => (target, None, false),
            },
        };
        Ok(Self {
            name: property_reference(target).ok_or_else(|| target.trim())?,
            inline,
            opacity,
            fallback: fallback.map(str::trim).filter(|text| !text.is_empty()),
        })
    }
}

/// Mixes `color` with `transparent`. As in Tailwind, a number such as `0.5` is a
/// fraction. A number above 1, which Tailwind turns into a percentage above 100%, is a
/// percentage instead. An opacity of 100% keeps `color`.
fn with_opacity(color: &str, opacity: &str) -> LeanString {
    let percentage = opacity.parse::<f64>().map_or_else(
        |_| opacity.to_lean_string(),
        |number| {
            let number = if number > 1.0 { number } else { number * 100.0 };
            format_args!("{number}%").to_lean_string()
        },
    );
    if percentage == "100%" {
        color.to_lean_string()
    } else {
        format_args!("color-mix(in oklab, {color} {percentage}, transparent)").to_lean_string()
    }
}

/// Adds `fallback` to the `var()` reference `value`. The innermost reference receives
/// it when the fallbacks are themselves references. The value `initial`, which a token has
/// when its own reference has no value, becomes `fallback`. Any other value, including a
/// reference with a different fallback, is returned unchanged.
fn with_variable_fallback(value: &str, fallback: &str) -> LeanString {
    if value.trim() == "initial" {
        return fallback.to_lean_string();
    }
    let Some(call) = find_css_functions(value, &["var"], 0)
        .into_iter()
        .next()
        .filter(|call| call.start == 0 && call.end == Some(value.len()))
    else {
        return value.to_lean_string();
    };
    let (name, present) = split_once_top_level(&value[call.arguments], |token| {
        matches!(token, Token::Comma)
    });
    match present.map(str::trim) {
        None | Some("initial") => format_args!("var({name}, {fallback})").to_lean_string(),
        Some(present) => format_args!("var({name}, {})", with_variable_fallback(present, fallback))
            .to_lean_string(),
    }
}

/// Returns the custom property name in `value`, such as `--color-red` for
/// ` --color-red `. Whitespace and comments around the name are ignored, and escapes in
/// the name are kept. Returns `None` when `value` is not exactly one custom property
/// name.
fn property_reference(value: &str) -> Option<&str> {
    let mut parser = Parser::new(value);
    loop {
        let start = parser.position().byte_index();
        match parser
            .next_including_whitespace_and_comments()
            .cloned()
            .ok()?
        {
            Token::WhiteSpace(_) | Token::Comment(_) => {}
            Token::Ident(name) if name.starts_with("--") && name.len() > 2 => {
                let end = parser.position().byte_index();
                return parser.next().is_err().then_some(&value[start..end]);
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use stillwind_source::FileId;

    use super::super::declarations::extract_theme_declarations;
    use super::*;

    /// Resolves `value` with `--red`, the inline token `--brand`, and the token
    /// `--alias`, whose value refers to `--red`.
    fn resolve(
        value: &str,
        context: ReferenceContext,
    ) -> Result<Option<LeanString>, ThemeReferenceError> {
        let block = |css, mode| extract_theme_declarations(FileId(1), css, 0, mode).unwrap();
        let mut tokens = block(
            "--red: oklch(60% 0.2 25); --alias: --theme(--red); --unset: --theme(--absent inline, initial);",
            ThemeValueMode::Default,
        );
        tokens.extend(block(
            "--brand: blue; --linked: var(--outside);",
            ThemeValueMode::Inline,
        ));
        resolve_theme_references(value, context, &|name| {
            tokens.iter().find(|token| token.name.value == name)
        })
    }

    #[test]
    fn contexts_select_references_or_values() {
        use ReferenceContext::{ArbitraryValue, Condition, Declaration, Token};
        for (value, context, expected) in [
            ("--theme(--red)", Declaration, Some("var(--red)")),
            ("theme(--red)", Declaration, Some("var(--red)")),
            ("theme('--red')", Declaration, Some("var(--red)")),
            (
                "theme(colors.red.500)",
                Declaration,
                Some("theme(colors.red.500)"),
            ),
            ("--theme(--red)", ArbitraryValue, Some("var(--red)")),
            ("theme(--red)", ArbitraryValue, Some("oklch(60% 0.2 25)")),
            ("theme(colors.red.500)", ArbitraryValue, None),
            ("--theme(--alias)", Condition, Some("oklch(60% 0.2 25)")),
            ("theme(--red)", Condition, Some("oklch(60% 0.2 25)")),
            ("theme(screens.md)", Condition, None),
            (
                "--theme(--red inline)",
                Declaration,
                Some("oklch(60% 0.2 25)"),
            ),
            ("--theme(--brand)", Declaration, Some("blue")),
            ("--theme(--linked, red)", Token, Some("var(--outside, red)")),
            ("'--theme(--red)'", Condition, Some("'--theme(--red)'")),
        ] {
            assert_eq!(
                resolve(value, context).unwrap().as_deref(),
                expected,
                "{value} {context:?}"
            );
        }
    }

    #[test]
    fn opacity_applies_to_the_token_and_not_to_the_fallback() {
        for (value, expected) in [
            (
                "--theme(--red / 0.5)",
                "color-mix(in oklab, var(--red) 50%, transparent)",
            ),
            (
                "--theme(--red/50)",
                "color-mix(in oklab, var(--red) 50%, transparent)",
            ),
            ("--theme(--red/100%)", "var(--red)"),
            (
                "--theme(--red / 50% inline)",
                "color-mix(in oklab, oklch(60% 0.2 25) 50%, transparent)",
            ),
            (
                "--theme(--missing,--theme(--red/25%))",
                "color-mix(in oklab, var(--red) 25%, transparent)",
            ),
            ("--theme(--missing / 50%, green)", "green"),
            (
                "--theme(--red/var(--opacity))",
                "color-mix(in oklab, var(--red) var(--opacity), transparent)",
            ),
        ] {
            assert_eq!(
                resolve(value, ReferenceContext::Declaration)
                    .unwrap()
                    .as_deref(),
                Some(expected),
                "{value}"
            );
        }
    }

    #[test]
    fn missing_tokens_use_the_fallback_or_omit_the_value() {
        use ReferenceContext::{Declaration, Token};
        for (value, context, expected) in [
            (
                "--theme(--red, blue)",
                Declaration,
                Some("var(--red, blue)"),
            ),
            ("--theme(--red, initial)", Declaration, Some("var(--red)")),
            ("--theme(--red/* , */)", Declaration, Some("var(--red)")),
            (
                "--theme(--missing, rgb(1, 2, 3))",
                Declaration,
                Some("rgb(1, 2, 3)"),
            ),
            ("--theme(--missing, initial)", Declaration, Some("initial")),
            (
                "--theme(--unset inline, Arial, serif)",
                Declaration,
                Some("Arial, serif"),
            ),
            ("--theme(--missing, initial)", Token, None),
            ("--theme(--missing)", Declaration, None),
            (r"--theme(--missing\,part)", Declaration, None),
        ] {
            assert_eq!(
                resolve(value, context).unwrap().as_deref(),
                expected,
                "{value} {context:?}"
            );
        }
    }

    #[test]
    fn malformed_references_report_the_offset_of_the_call() {
        for (value, call) in [
            ("--theme(x)", "--theme(x)"),
            (
                "red --theme(--missing,  --theme(invalid)  )",
                "--theme(invalid)",
            ),
            ("--theme(--missing) --theme(bad)", "--theme(bad)"),
            ("--theme(--red / )", "--theme(--red"),
        ] {
            let error = resolve(value, ReferenceContext::Declaration).unwrap_err();
            assert_eq!(Some(error.offset()), value.find(call), "{value}");
            assert!(matches!(error, ThemeReferenceError::InvalidProperty { .. }));
        }
        assert_eq!(
            resolve("--theme(--red", ReferenceContext::Declaration),
            Err(ThemeReferenceError::Unterminated { offset: 0 })
        );
    }

    #[test]
    fn public_css_functions_respect_nesting_strings_and_opacity() {
        let scale = |value: Option<&str>| [("--spacing".into(), value.map(Into::into))];
        let spacing = scale(Some("var(--spacing)"));
        for (source, expected) in [
            ("--spacing(4)", "calc(var(--spacing) * 4)"),
            ("--spacing(0)", "0px"),
            ("--spacing(1)", "var(--spacing)"),
            (
                "--spacing(--spacing(2))",
                "calc(var(--spacing) * calc(var(--spacing) * 2))",
            ),
            (
                "--alpha(rgb(1 2 3 / .5) / .25)",
                "color-mix(in oklab, rgb(1 2 3 / .5) 25%, transparent)",
            ),
            (
                "--alpha(red / 50)",
                "color-mix(in oklab, red 5000%, transparent)",
            ),
            ("--alpha(red / 1)", "red"),
            ("'--spacing(4)'", "'--spacing(4)'"),
            ("--alpha(50)", "--alpha(50)"),
            (
                "--value(--spacing-*, --spacing())",
                "--value(--spacing-*, --spacing())",
            ),
        ] {
            assert_eq!(
                resolve_css_functions(source, &spacing).as_deref(),
                Some(expected),
                "{source}"
            );
        }
        assert_eq!(
            resolve_css_functions("--spacing(4)", &scale(Some("0.25rem"))).as_deref(),
            Some("calc(0.25rem * 4)")
        );
        assert_eq!(
            resolve_css_functions("--gap(4)", &spacing).as_deref(),
            Some("--gap(4)")
        );
        assert!(resolve_css_functions("--spacing(4)", &scale(None)).is_none());
        assert!(resolve_css_functions("--spacing(", &spacing).is_none());
        assert!(resolve_css_functions("--alpha(red / )", &spacing).is_none());
    }
}
