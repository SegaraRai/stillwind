//! Evaluation of one registered variant definition for a concrete capture.
//!
//! An untyped definition substitutes its capture into the body. A typed definition
//! reads the capture as a nested variant, an attribute value, an `nth` argument, a
//! support condition, or a runtime condition, and serializes its modifier through the
//! declared modifier type.

use std::cell::RefCell;

use cssparser::{Parser, Token};
use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{find_css_functions, split_top_level};
use stillwind_source::ReplaceText;
use stillwind_syntax::{CandidatePrefix, decode_arbitrary_value, parse_candidate};

use super::super::super::context::EvaluationContext;
use super::super::super::stillwind::stillwind_variants;
use super::super::super::values::bare_number;
use super::super::application::VariantApplication;
use super::super::body::{resolve_definition_body, resolve_variant_body};
use super::super::negation::{negate, negation_obstacle};
use super::super::order::variant_sort_namespace;
use super::super::substitution::{
    apply_nested_variant, apply_relative_selector, nesting_obstacle, registered_variant_candidates,
    resolve_variant_css_placeholders, substitute_quoted_variant_value, substitute_typed_modifier,
    substitute_variant_capture,
};
use super::arbitrary::{
    lower_variant_body, parse_nested_variant, relative_selector, resolve_nested_variant,
};
use super::{ConditionContext, VariantFailure, VariantFailureReason, resolve_variant};
use crate::{CustomVariant, RuntimeCondition, StillwindVariantValueType, ThemeIndex};

/// Visits definitions in resolution order, including the registry's bare token form.
/// Only a successful evaluation stops the search.
pub(in crate::evaluation) fn resolve_named_variant_with<T>(
    value: &str,
    theme: &ThemeIndex,
    mut evaluate: impl FnMut(&CustomVariant, Option<&str>, &str) -> Option<T>,
) -> Option<T> {
    for definitions in [theme.variants(), stillwind_variants(theme)] {
        for (custom, capture) in registered_variant_candidates(definitions, value) {
            if let Some(result) = evaluate(custom, capture, value) {
                return Some(result);
            }
        }
    }
    for custom in stillwind_variants(theme) {
        let Some(namespace) = custom
            .sort
            .as_ref()
            .filter(|sort| sort.bare)
            .and_then(|sort| sort.key.as_deref())
            .and_then(|key| variant_sort_namespace(key, theme))
        else {
            continue;
        };
        if theme.token_in(&namespace.name, value).is_none() {
            continue;
        }
        let Some((prefix, suffix)) = custom.wildcard_parts() else {
            continue;
        };
        if let Some(result) = evaluate(
            custom,
            Some(value),
            &format_args!("{prefix}{value}{suffix}").to_lean_string(),
        ) {
            return Some(result);
        }
    }
    None
}

/// Returns the capture of `value` when an alternatives definition captures it.
///
/// An alternatives definition has the `[variant-list]` value type, no modifier
/// declaration, and a body that is exactly the `builtin-or-variant` intrinsic, such as
/// `@stillwind-variant or\(*\) (value: [variant-list])`. Project definitions are
/// checked before `@stillwind-variant` definitions, in the order that variant
/// resolution uses. Returns [`None`] when no such definition captures `value`.
#[must_use]
pub fn variant_alternatives<'a>(value: &'a str, theme: &ThemeIndex) -> Option<&'a str> {
    [theme.variants(), stillwind_variants(theme)]
        .into_iter()
        .flat_map(|definitions| definitions.iter().rev())
        .filter(|custom| {
            custom.value_type == Some(StillwindVariantValueType::VariantList)
                && custom.modifier_type.is_none()
                && has_intrinsic_body(custom, "builtin-or-variant")
        })
        .find_map(|custom| custom.capture(value))
}

/// Returns whether the variant definition `custom` resolves for its own name.
///
/// A definition without a capture resolves the same way for every use. When it
/// resolves, it hides every earlier definition with the same name, because resolution
/// tries later definitions first and falls back only after a failure. A definition with
/// a capture or a value type returns `false`.
#[must_use]
pub fn exact_variant_definition_resolves(custom: &CustomVariant, theme: &ThemeIndex) -> bool {
    custom.wildcard.is_none()
        && custom.value_type.is_none()
        && resolve_registered_variant_candidate(custom, None, &custom.name, 0, theme).is_ok()
}

/// Resolves one definition for a concrete capture and explains a failure.
///
/// A typed definition delegates to [`resolve_typed_variant`]; otherwise the body is
/// filled in and classified, falling back to the definition's shorthand when the body
/// cannot produce an application. The shorthand resolves as
/// [`CustomVariant::shorthand_rules`] describes.
///
/// `value` is the concrete variant name, and `capture_offset` is the byte offset of
/// `capture` in the variant text as written. Failure ranges are relative to that text.
pub(in crate::evaluation) fn resolve_registered_variant_candidate(
    custom: &CustomVariant,
    capture: Option<&str>,
    value: &str,
    capture_offset: usize,
    theme: &ThemeIndex,
) -> Result<VariantApplication, VariantFailure> {
    if let Some(value_type) = custom.value_type {
        let Some(capture) = capture else {
            return Err(VariantFailure::new(
                0..value.len(),
                VariantFailureReason::InvalidDefinition {
                    variant: custom.name.clone(),
                },
            ));
        };
        return resolve_typed_variant(custom, value_type, capture, capture_offset, theme);
    }
    if let Some(capture) = capture
        && ![&custom.body, &custom.shorthand_rules]
            .into_iter()
            .any(|text| text.contains("modifier"))
    {
        reject_modifier(custom, capture, capture_offset)?;
    }
    let fail = || untyped_value_failure(custom, capture, value, capture_offset);
    let body = substitute_variant_capture(&custom.body, capture).ok_or_else(fail)?;
    let body = resolve_variant_css_placeholders(
        &body,
        &custom.name,
        value,
        &EvaluationContext::condition(theme),
    )
    .and_then(|body| lower_variant_body(body, theme))
    .ok_or_else(fail)?;
    resolve_body(custom, &body, theme)
        .or_else(|| {
            let rules = substitute_variant_capture(&custom.shorthand_rules, capture)?;
            resolve_definition_body(&lower_variant_body(rules, theme)?, custom.scope, &|_| None)
        })
        .ok_or_else(fail)
}

/// Fails when `capture` of `custom`, at the byte offset `capture_offset`, has a
/// modifier. The caller has checked that the definition does not read one.
fn reject_modifier(
    custom: &CustomVariant,
    capture: &str,
    capture_offset: usize,
) -> Result<(), VariantFailure> {
    let Some((value, Some(_))) =
        CandidatePrefix::parse(capture).map(|prefix| prefix.split_once('/'))
    else {
        return Ok(());
    };
    let prefix = custom
        .wildcard_parts()
        .map_or(custom.name.as_str(), |(prefix, _)| prefix);
    Err(VariantFailure::new(
        capture_offset + value.len()..capture_offset + capture.len(),
        VariantFailureReason::UnexpectedModifier {
            variant: format_args!("{prefix}{value}").to_lean_str(),
        },
    ))
}

/// Classifies the expanded `body` of `custom` and resolves its nested `@variant` blocks
/// against `theme`.
///
/// Returns `None` for a body that cannot be placed, for a nested variant that does not
/// resolve, and for a definition whose nested variants lead back to itself.
fn resolve_body(
    custom: &CustomVariant,
    body: &str,
    theme: &ThemeIndex,
) -> Option<VariantApplication> {
    thread_local! {
        /// Names of the definitions whose nested variants are being resolved.
        static ACTIVE: RefCell<Vec<LeanStr>> = const { RefCell::new(Vec::new()) };
    }

    if !body.contains("@variant") {
        return resolve_definition_body(body, custom.scope, &|_| None);
    }
    if ACTIVE.with_borrow(|active| active.contains(&custom.name)) {
        return None;
    }
    ACTIVE.with_borrow_mut(|active| active.push(custom.name.clone()));
    let application = resolve_definition_body(body, custom.scope, &|prelude| {
        let mut applications = Vec::new();
        for sequence in split_top_level(prelude, |token| matches!(token, Token::Comma)) {
            applications.extend(resolve_sequence(sequence.trim(), theme)?);
        }
        Some(applications)
    });
    ACTIVE.with_borrow_mut(Vec::pop);
    application
}

/// Resolves the variant sequence of a nested `@variant`, such as `md:hover`, to one
/// application for each combination of the sequences in its alternatives variants, such
/// as `or(hover,focus)`.
///
/// Returns `None` for malformed text, for a variant that does not resolve, and for more
/// than 32 combinations, which is also the limit for candidates.
fn resolve_sequence(sequence: &str, theme: &ThemeIndex) -> Option<Vec<VariantApplication>> {
    const MAX_COMBINATIONS: usize = 32;

    // The candidate grammar requires a utility after the variants.
    let candidate = parse_candidate(&format_args!("{sequence}:utility").to_lean_string())?;
    let mut paths = vec![Vec::new()];
    for variant in &candidate.variants {
        let alternatives = match variant_alternatives(&variant.raw, theme) {
            Some(list) => {
                let mut alternatives = Vec::new();
                for sequence in split_top_level(list, |token| matches!(token, Token::Comma)) {
                    let sequence = sequence.trim();
                    let sequence = sequence.strip_suffix(':').unwrap_or(sequence);
                    alternatives.extend(resolve_sequence(sequence, theme)?);
                }
                alternatives
            }
            None => vec![resolve_variant(variant, theme).ok()?],
        };
        if paths.len() * alternatives.len() > MAX_COMBINATIONS {
            return None;
        }
        paths = paths
            .iter()
            .flat_map(|path: &Vec<VariantApplication>| {
                alternatives.iter().map(move |application| {
                    let mut path = path.clone();
                    path.push(application.clone());
                    path
                })
            })
            .collect();
    }
    paths
        .into_iter()
        .map(|mut path| match path.len() {
            0 => None,
            1 => path.pop(),
            _ => Some(VariantApplication::Sequence(path)),
        })
        .collect()
}

/// Explains why an untyped definition rejects its capture.
///
/// A `var()` capture names the construct that cannot contain it. A capture written
/// without brackets or parentheses is a name that no theme token or keyword of the
/// definition has. Other captures are invalid
/// values. A definition without a capture produces no application at all.
fn untyped_value_failure(
    custom: &CustomVariant,
    capture: Option<&str>,
    value: &str,
    capture_offset: usize,
) -> VariantFailure {
    let Some(capture) = capture else {
        return VariantFailure::new(
            0..value.len(),
            VariantFailureReason::InvalidDefinition {
                variant: custom.name.clone(),
            },
        );
    };
    let (captured, _) =
        CandidatePrefix::parse(capture).map_or((capture, None), |prefix| prefix.split_once('/'));
    let range = capture_offset..capture_offset + captured.len();
    let prefix = custom
        .wildcard_parts()
        .map_or(custom.name.as_str(), |(prefix, _)| prefix);
    let reason = if is_variable_capture(captured) {
        VariantFailureReason::VariableInCondition {
            context: ConditionContext::of_body(&custom.body),
        }
    } else if captured.starts_with(['[', '(']) {
        VariantFailureReason::InvalidValue {
            variant: prefix.to_lean_str(),
            value: decode_variant_capture(captured).into(),
        }
    } else {
        VariantFailureReason::UnknownValue {
            variant: prefix.to_lean_str(),
            value: captured.to_lean_str(),
        }
    };
    VariantFailure::new(range, reason)
}

/// Whether a capture is a `var()` reference, written as `(--name)` or inside brackets.
fn is_variable_capture(capture: &str) -> bool {
    capture.starts_with("(--") || decode_variant_capture(capture).contains("var(")
}

/// Resolves a definition that declared a value type, which decides how the capture
/// becomes CSS.
///
/// A variant-stack capture is resolved recursively and applied to the body, or negated
/// when the body is exactly the `builtin-not-variant` intrinsic; aria and data captures
/// become attribute selectors; `nth` and support conditions are validated by CSS itself
/// before substitution. A modifier is serialized through the declared modifier type, so
/// a modifier that is not a valid class identifier fails instead of producing a broken
/// selector. A variant-stack definition without a modifier declaration passes the
/// modifier to its inner variant, as described by [`split_typed_capture`].
/// `[if-condition]` captures bypass modifier splitting and become their canonical
/// condition text, which keeps slashes in comparison values. They require an exact
/// `builtin-if-variant` intrinsic body and no modifier declaration.
///
/// `capture_offset` is the byte offset of `capture` in the variant text as written.
/// A failure of an inner variant points at the inner text.
#[allow(clippy::too_many_lines)] // One match explains each value type's failures.
fn resolve_typed_variant(
    custom: &CustomVariant,
    value_type: StillwindVariantValueType,
    capture: &str,
    capture_offset: usize,
    theme: &ThemeIndex,
) -> Result<VariantApplication, VariantFailure> {
    let prefix = custom
        .wildcard_parts()
        .map_or(custom.name.as_str(), |(prefix, _)| prefix)
        .to_lean_str();
    let invalid_definition = || {
        VariantFailure::new(
            capture_offset..capture_offset + capture.len(),
            VariantFailureReason::InvalidDefinition {
                variant: custom.name.clone(),
            },
        )
    };
    if value_type == StillwindVariantValueType::IfCondition {
        if custom.modifier_type.is_some() || !has_intrinsic_body(custom, "builtin-if-variant") {
            return Err(invalid_definition());
        }
        return RuntimeCondition::parse(capture)
            .map(|condition| VariantApplication::Conditional(condition.to_lean_str()))
            .ok_or_else(|| {
                VariantFailure::new(
                    capture_offset..capture_offset + capture.len(),
                    VariantFailureReason::InvalidCondition {
                        condition: capture.to_lean_str(),
                    },
                )
            });
    }
    let (value, modifier) = split_typed_capture(custom, capture);
    if custom.modifier_type.is_none() {
        // A `[variant]` definition leaves the modifier to its inner variant.
        if value.len() < capture.len() {
            reject_modifier(custom, capture, capture_offset)?;
        }
    }
    let value_range = capture_offset..capture_offset + value.len();
    let Some(body) = substitute_typed_modifier(&custom.body, custom.modifier_type, modifier) else {
        return Err(match modifier {
            None => VariantFailure::new(
                value_range,
                VariantFailureReason::MissingModifier { variant: prefix },
            ),
            Some(modifier) => VariantFailure::new(
                value_range.end..capture_offset + capture.len(),
                VariantFailureReason::InvalidModifier {
                    variant: prefix,
                    modifier: modifier.to_lean_str(),
                },
            ),
        });
    };
    let invalid_value = |shown: &str| {
        VariantFailure::new(
            value_range.clone(),
            VariantFailureReason::InvalidValue {
                variant: prefix.clone(),
                value: shown.to_lean_str(),
            },
        )
    };
    match value_type {
        StillwindVariantValueType::IfCondition => Err(invalid_definition()),
        // The compiler expands a direct alternatives variant before resolution, so a
        // resolved one is nested in another variant's value or in `style.media()`.
        StillwindVariantValueType::VariantList => {
            if custom.modifier_type.is_some() || !has_intrinsic_body(custom, "builtin-or-variant") {
                return Err(invalid_definition());
            }
            Err(VariantFailure::new(
                capture_offset..capture_offset + capture.len(),
                VariantFailureReason::InvalidAlternatives {
                    variant: custom.wildcard_parts().map_or_else(
                        || custom.name.clone(),
                        |(start, end)| format_args!("{start}{capture}{end}").to_lean_str(),
                    ),
                    problem: "must be a direct variant of a candidate or variant key".into(),
                },
            ))
        }
        StillwindVariantValueType::Variant => {
            let inner = parse_nested_variant(value);
            if let Some(selector) = relative_selector(&inner) {
                return apply_relative_selector(&body, selector).ok_or_else(|| {
                    VariantFailure::new(
                        value_range.clone(),
                        VariantFailureReason::RelativeSelector {
                            selector: selector.to_lean_str(),
                        },
                    )
                });
            }
            let application = resolve_nested_variant(&inner, theme)
                .map_err(|failure| failure.shifted(capture_offset))?;
            if has_intrinsic_body(custom, "builtin-not-variant") {
                if custom.modifier_type.is_some() {
                    return Err(invalid_definition());
                }
                return negate(&application).ok_or_else(|| {
                    VariantFailure::new(
                        value_range.clone(),
                        VariantFailureReason::CannotNegate {
                            variant: prefix.clone(),
                            inner: value.to_lean_str(),
                            obstacle: negation_obstacle(&application),
                        },
                    )
                });
            }
            apply_nested_variant(&body, &application).ok_or_else(|| {
                VariantFailure::new(
                    value_range.clone(),
                    VariantFailureReason::CannotNest {
                        variant: prefix.clone(),
                        inner: value.to_lean_str(),
                        obstacle: nesting_obstacle(&application),
                    },
                )
            })
        }
        StillwindVariantValueType::Aria | StillwindVariantValueType::Data => {
            let (name, default_true) = if value_type == StillwindVariantValueType::Aria {
                ("aria", true)
            } else {
                ("data", false)
            };
            attribute_variant_selector(name, value, default_true)
                .and_then(|selector| {
                    resolve_variant_body(&body.replace_text(":--value()", &selector))
                })
                .ok_or_else(|| invalid_value(&decode_variant_capture(value)))
        }
        StillwindVariantValueType::Nth | StillwindVariantValueType::SupportsCondition => {
            let decoded = decode_variant_capture(value);
            // Tailwind accepts only nonnegative integers without brackets.
            if value_type == StillwindVariantValueType::Nth
                && !value.starts_with(['[', '('])
                && bare_number(value, 1.0).is_none()
            {
                return Err(invalid_value(&decoded));
            }
            let decoded = if value_type == StillwindVariantValueType::SupportsCondition {
                theme
                    .lower_condition("supports", &decoded)
                    .ok()
                    .flatten()
                    .ok_or_else(|| invalid_value(&decoded))?
            } else {
                decoded
            };
            let css = if value_type == StillwindVariantValueType::SupportsCondition {
                supports_feature_test(decoded.clone())
            } else {
                decoded.clone()
            };
            if !value_type.accepts_css(&css) {
                if is_variable_capture(value) {
                    return Err(VariantFailure::new(
                        value_range,
                        VariantFailureReason::VariableInCondition {
                            context: if value_type == StillwindVariantValueType::Nth {
                                ConditionContext::Selector
                            } else {
                                ConditionContext::Supports
                            },
                        },
                    ));
                }
                return Err(invalid_value(&decoded));
            }
            let body = if value_type == StillwindVariantValueType::Nth {
                substitute_quoted_variant_value(&body, &css)
            } else {
                Some(body.replace_text("--value()", &css))
            };
            body.and_then(|body| resolve_variant_body(&body))
                .ok_or_else(|| invalid_value(&decoded))
        }
    }
}

/// Recognizes a body that consists only of `@stillwind-intrinsic <intrinsic>;`.
fn has_intrinsic_body(custom: &CustomVariant, intrinsic: &str) -> bool {
    let mut parser = Parser::new(&custom.body);
    matches!(parser.next(), Ok(Token::AtKeyword(name)) if name.as_ref() == "stillwind-intrinsic")
        && matches!(parser.next(), Ok(Token::Ident(name)) if name.as_ref() == intrinsic)
        && matches!(parser.next(), Ok(Token::Semicolon))
        && parser.is_exhausted()
}

/// Splits a typed definition's capture into its value and the definition's own
/// modifier.
///
/// A `[variant]` definition without a `modifier:` declaration has no modifier of its
/// own, so the whole capture, including `/modifier`, belongs to the inner variant:
/// `not-group-hover/menu` passes `group-hover/menu` to the inner variant. Other
/// definitions split the capture at its first top-level slash.
pub(in crate::evaluation) fn split_typed_capture<'a>(
    custom: &CustomVariant,
    capture: &'a str,
) -> (&'a str, Option<&'a str>) {
    if custom.value_type == Some(StillwindVariantValueType::Variant)
        && custom.modifier_type.is_none()
    {
        (capture, None)
    } else {
        CandidatePrefix::parse(capture).map_or((capture, None), |prefix| prefix.split_once('/'))
    }
}

/// Decodes a variant capture into CSS text.
///
/// An arbitrary capture is decoded with escape handling; a named capture only has
/// underscores turned into spaces, because its text is a Tailwind spelling rather than
/// CSS.
fn decode_variant_capture(value: &str) -> LeanString {
    value
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .map_or_else(|| value.replace_char('_', " "), decode_arbitrary_value)
}

/// Turns a bare property name in a `@supports` capture into a declaration test.
///
/// `@supports (grid)` is always false, so `grid` becomes `grid: var(--tw)`, which
/// is true when the browser knows the property. A capture that starts with a function,
/// such as `selector(...)`, or that contains `:` is already a condition and is kept.
fn supports_feature_test(value: LeanString) -> LeanString {
    let is_function = value.find('(').is_some_and(|index| {
        value[..index].trim_end().chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
    });
    if is_function {
        spaced_operators(&value)
    } else if value.contains(':') {
        value
    } else {
        format_args!("{value}: var(--tw)").to_lean_string()
    }
}

/// Puts whitespace around each `and`, `or`, and `not` that a parenthesis follows, as in
/// `(display:grid)or(gap:0)`. CSS would read the operator and the parenthesis as a
/// function. The arguments of `selector()` stay unchanged, because `:not()` is a
/// pseudo-class there.
fn spaced_operators(value: &str) -> LeanString {
    let selectors = find_css_functions(value, &["selector"], 0);
    let mut output = value.to_lean_string();
    for call in find_css_functions(value, &["and", "or", "not"], 0)
        .into_iter()
        .rev()
    {
        if selectors
            .iter()
            .any(|selector| selector.arguments.contains(&call.start))
        {
            continue;
        }
        output.insert(call.arguments.start - 1, ' ');
        if call.start > 0 {
            output.insert(call.start, ' ');
        }
    }
    output
}

/// Returns the attribute selector of an `aria-` or `data-` variant. `prefix` is the
/// start of the attribute name, such as `aria-`, and `capture` is the captured name or
/// bracketed value.
///
/// An operator, a quoted value, and a comparison flag in `capture` keep their CSS
/// meaning. When `default_true` is true, a bare name tests `="true"`, as `aria-checked`
/// does. A bracketed capture without an operator tests that the attribute exists.
/// Returns `None` when the attribute name or the value is empty.
fn attribute_variant_selector(
    prefix: &str,
    capture: &str,
    default_true: bool,
) -> Option<LeanString> {
    let arbitrary = capture
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'));
    let value = arbitrary.map_or_else(|| capture.to_lean_string(), decode_arbitrary_value);
    if value.is_empty() {
        return None;
    }
    if let Some((name, expected)) = value.split_once('=') {
        if name.is_empty() || expected.is_empty() {
            return None;
        }
        let (name, operator) = name
            .strip_suffix(['~', '|', '^', '$', '*'])
            .map_or((name, ""), |short| (short, &name[short.len()..]));
        let expected = expected.trim();
        let (expected, flag) = if expected.starts_with(['"', '\'']) {
            let mut parser = Parser::new(expected);
            if !matches!(parser.next(), Ok(Token::QuotedString(_))) {
                return None;
            }
            let end = parser.position().byte_index();
            let flag = expected[end..].trim();
            if !matches!(flag, "" | "i" | "s") {
                return None;
            }
            (expected[..end].to_string(), flag)
        } else {
            let (expected, flag) = expected
                .rsplit_once(' ')
                .filter(|(_, flag)| matches!(*flag, "i" | "s"))
                .map_or((expected, ""), |(value, flag)| (value.trim(), flag));
            if expected.is_empty() {
                return None;
            }
            (format!("\"{}\"", expected.replace('"', "\\\"")), flag)
        };
        let flag = if flag.is_empty() {
            String::new()
        } else {
            format!(" {flag}")
        };
        return Some(format_args!("[{prefix}-{name}{operator}={expected}{flag}]").to_lean_string());
    }
    Some(if default_true && arbitrary.is_none() {
        format_args!("[{prefix}-{value}=\"true\"]").to_lean_string()
    } else {
        format_args!("[{prefix}-{value}]").to_lean_string()
    })
}

#[cfg(test)]
mod tests {
    use stillwind_syntax::VariantKind;

    use super::*;

    #[test]
    fn supports_captures_test_bare_properties_and_keep_conditions() {
        for (capture, expected) in [
            ("grid", "grid: var(--tw)"),
            ("--foo", "--foo: var(--tw)"),
            ("display:grid", "display:grid"),
            ("selector(a:hover)", "selector(a:hover)"),
            ("font-format(woff2)", "font-format(woff2)"),
            ("(display:grid) and (gap:0)", "(display:grid) and (gap:0)"),
            ("(display:grid)and(gap:0)", "(display:grid) and (gap:0)"),
            ("not(display:grid)", "not (display:grid)"),
            (
                "selector(a:not(b))or(gap:0)",
                "selector(a:not(b)) or (gap:0)",
            ),
        ] {
            assert_eq!(supports_feature_test(capture.into()), expected, "{capture}");
        }
    }

    #[test]
    fn modifiers_and_attribute_captures_preserve_nested_syntax() {
        assert_eq!(decode_variant_capture("[a_b]"), "a b");
        assert_eq!(
            attribute_variant_selector("aria", "checked", true),
            Some("[aria-checked=\"true\"]".into())
        );
        assert_eq!(
            attribute_variant_selector("data", "open", false),
            Some("[data-open]".into())
        );
        assert_eq!(
            attribute_variant_selector("data", "[state=on]", false),
            Some("[data-state=\"on\"]".into())
        );
        assert_eq!(attribute_variant_selector("data", "state=", false), None);
        for (capture, expected) in [
            ("[selected=\"true\"]", "[aria-selected=\"true\"]"),
            ("[url$=\".com\"_i]", "[aria-url$=\".com\" i]"),
            ("[label=\"hello_i\"]", "[aria-label=\"hello i\"]"),
            ("[visible]", "[aria-visible]"),
        ] {
            assert_eq!(
                attribute_variant_selector("aria", capture, true).as_deref(),
                Some(expected)
            );
        }
        assert!(matches!(
            parse_nested_variant("[&:hover]").kind,
            VariantKind::Arbitrary(_)
        ));
    }
}
