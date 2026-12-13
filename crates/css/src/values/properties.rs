//! Property-level value validation for the internal value domains.
//!
//! Property names come from the generated Webref snapshot, so the supported set is
//! whatever the CSSWG publishes rather than a list maintained here. Grammar is
//! delegated to Lightning CSS's parser for the property; only properties that Lightning
//! CSS does not yet model get an explicit exception with a narrow hand-written
//! validator.
//!
//! Property names are not part of the public `--value([type])` grammar: this module
//! backs named value domains that the registry maps to properties.

use std::borrow::Cow;

use cssparser::Token;
use lean_string::{LeanStr, ToLeanStr};
use lightningcss::properties::{Property, PropertyId};
use lightningcss::stylesheet::ParserOptions;
use lightningcss::traits::Parse;
use lightningcss::values::length::{Length, LengthPercentage};
use lightningcss::values::percentage::{NumberOrPercentage, Percentage};
use lightningcss::values::position::Position;

use super::domain::is_css_wide_keyword;
use super::webref::webref_property;
use crate::lists::split_top_level;

/// Which validator decides a property's value grammar.
///
/// `LightningCss` is the default for every property in the Webref snapshot. The named
/// variants exist only where Lightning CSS has no parser yet or its parser rejects
/// values that the Webref grammar defines; each one maps to a narrow function below and
/// has accept/reject boundary tests.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CssPropertyGrammar {
    /// The property grammar provided by Lightning CSS.
    LightningCss,
    /// The CSS `columns` property grammar.
    Columns,
    /// The CSS `contain` property grammar.
    Contain,
    /// The CSS `flex-basis` property grammar: `content` or a `width` value.
    FlexBasis,
    /// The CSS `font-feature-settings` property grammar.
    FontFeatureSettings,
    /// The CSS `object-position` property grammar.
    ObjectPosition,
    /// The CSS `outline-offset` property grammar: `<length>`.
    OutlineOffset,
    /// The CSS `text-underline-offset` property grammar: `auto | <length-percentage>`.
    TextUnderlineOffset,
    /// `<length>{1,n}`, the grammar of the `scroll-margin` properties, with `n` as the
    /// maximum count.
    LengthList(usize),
    /// The CSS `will-change` property grammar.
    WillChange,
    /// The CSS `zoom` property grammar.
    Zoom,
    /// The CSS `anchor-name` property grammar.
    AnchorName,
    /// The CSS `position-anchor` property grammar.
    PositionAnchor,
    /// The CSS `anchor-scope` property grammar.
    AnchorScope,
    /// The CSS `position-area` property grammar.
    PositionArea,
    /// The CSS `position-try-fallbacks` property grammar.
    PositionTryFallbacks,
}

/// Properties that Webref defines but Lightning CSS cannot parse, or parses with a
/// grammar that rejects values that Webref defines. An entry takes precedence over the
/// Lightning CSS parser.
///
/// Matching is ASCII case-insensitive, and every entry must have a narrow validator and
/// a boundary test; an unchecked catch-all would silently accept invalid CSS.
const PROPERTY_GRAMMAR_EXCEPTIONS: &[(&str, CssPropertyGrammar)] = &[
    // These established properties are not represented by the current Lightning
    // CSS property table. Keep their grammar exceptions explicit and covered by
    // acceptance/rejection tests.
    ("contain", CssPropertyGrammar::Contain),
    ("columns", CssPropertyGrammar::Columns),
    (
        "font-feature-settings",
        CssPropertyGrammar::FontFeatureSettings,
    ),
    ("object-position", CssPropertyGrammar::ObjectPosition),
    ("outline-offset", CssPropertyGrammar::OutlineOffset),
    (
        "text-underline-offset",
        CssPropertyGrammar::TextUnderlineOffset,
    ),
    ("will-change", CssPropertyGrammar::WillChange),
    ("zoom", CssPropertyGrammar::Zoom),
    // Lightning CSS parses `flex-basis` as `auto | <length-percentage>`, without
    // `content` and the intrinsic sizes of `width`.
    ("flex-basis", CssPropertyGrammar::FlexBasis),
    // Lightning CSS accepts percentages for the `scroll-margin` properties, whose
    // Webref grammar is `<length>`.
    ("scroll-margin", CssPropertyGrammar::LengthList(4)),
    ("scroll-margin-block", CssPropertyGrammar::LengthList(2)),
    ("scroll-margin-inline", CssPropertyGrammar::LengthList(2)),
    ("scroll-margin-block-end", CssPropertyGrammar::LengthList(1)),
    (
        "scroll-margin-block-start",
        CssPropertyGrammar::LengthList(1),
    ),
    ("scroll-margin-bottom", CssPropertyGrammar::LengthList(1)),
    (
        "scroll-margin-inline-end",
        CssPropertyGrammar::LengthList(1),
    ),
    (
        "scroll-margin-inline-start",
        CssPropertyGrammar::LengthList(1),
    ),
    ("scroll-margin-left", CssPropertyGrammar::LengthList(1)),
    ("scroll-margin-right", CssPropertyGrammar::LengthList(1)),
    ("scroll-margin-top", CssPropertyGrammar::LengthList(1)),
    // CSS Anchor Positioning is intentionally kept here until Lightning CSS exposes
    // property parsers for it. Each exception has a narrow validator below and a
    // boundary test; do not add an unchecked catch-all.
    ("anchor-name", CssPropertyGrammar::AnchorName),
    ("position-anchor", CssPropertyGrammar::PositionAnchor),
    ("anchor-scope", CssPropertyGrammar::AnchorScope),
    ("position-area", CssPropertyGrammar::PositionArea),
    (
        "position-try-fallbacks",
        CssPropertyGrammar::PositionTryFallbacks,
    ),
];

/// A CSSWG-defined property whose value grammar is delegated to Lightning CSS where
/// available, with narrow temporary exceptions where it is not.
///
/// The supported set is generated from W3C Webref's curated CSSWG data, rather than
/// maintained as a partial list. It is an internal validator for named CSS value
/// domains; property names are never part of the public `--value([type])` grammar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CssProperty {
    /// Recognized CSS property name used for value parsing and declaration serialization.
    name: LeanStr,
    /// Parser selected for this property, including local grammars unavailable from Lightning CSS.
    grammar: CssPropertyGrammar,
}

impl CssProperty {
    /// Finds a CSSWG-defined property for an internal value-domain validator.
    ///
    /// Returns `None` for names Webref does not publish, so a caller cannot
    /// accidentally validate against a property that does not exist. A name Lightning
    /// CSS treats as custom must also appear in the exception table.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let webref = webref_property(name)?;
        if let Some((name, grammar)) = PROPERTY_GRAMMAR_EXCEPTIONS
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
        {
            return Some(Self {
                name: (*name).to_lean_str(),
                grammar: *grammar,
            });
        }
        (!matches!(PropertyId::from(name), PropertyId::Custom(_))).then(|| Self {
            name: webref.name.to_lean_str(),
            grammar: CssPropertyGrammar::LightningCss,
        })
    }

    /// The property name as published by Webref.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Validates the value through Lightning CSS's parser for this exact CSS property.
    /// This covers property-specific keyword and shorthand rules that a
    /// generic value type cannot express.
    ///
    /// CSS-wide keywords are accepted before the grammar runs. A value Lightning CSS
    /// parses as unparsed or custom is a rejection, never a pass-through.
    ///
    /// `anchor()` and `anchor-size()` calls are accepted where the Webref syntax of
    /// the property allows them, also inside math functions. Lightning CSS does not
    /// parse them, so each valid call is replaced by a length before the grammar runs.
    #[must_use]
    pub fn accepts(&self, value: &str) -> bool {
        if is_css_wide_keyword(value) {
            return true;
        }
        let Some(value) = substitute_anchor_functions(self.name(), value) else {
            return false;
        };
        let value = value.as_ref();
        match self.grammar {
            CssPropertyGrammar::LightningCss => lightning_css_accepts(self.name(), value),
            CssPropertyGrammar::Columns => columns_value(value),
            CssPropertyGrammar::Contain => contain_value(value),
            CssPropertyGrammar::FlexBasis => {
                value.trim().eq_ignore_ascii_case("content")
                    || lightning_css_accepts("width", value)
            }
            CssPropertyGrammar::FontFeatureSettings => font_feature_settings(value),
            CssPropertyGrammar::ObjectPosition => Position::parse_string(value).is_ok(),
            CssPropertyGrammar::OutlineOffset => Length::parse_string(value).is_ok(),
            CssPropertyGrammar::TextUnderlineOffset => {
                value.trim().eq_ignore_ascii_case("auto")
                    || LengthPercentage::parse_string(value).is_ok()
            }
            CssPropertyGrammar::LengthList(max) => length_list(value, max),
            CssPropertyGrammar::WillChange => will_change(value),
            CssPropertyGrammar::Zoom => {
                ["normal", "reset"]
                    .iter()
                    .any(|keyword| value.trim().eq_ignore_ascii_case(keyword))
                    || NumberOrPercentage::parse_string(value).is_ok()
            }
            CssPropertyGrammar::AnchorName => dashed_ident_list(value, "none"),
            CssPropertyGrammar::PositionAnchor => {
                value.trim().eq_ignore_ascii_case("auto") || dashed_ident(value.trim())
            }
            CssPropertyGrammar::AnchorScope => {
                ["none", "all"]
                    .iter()
                    .any(|keyword| value.trim().eq_ignore_ascii_case(keyword))
                    || dashed_ident_list(value, "")
            }
            CssPropertyGrammar::PositionArea => position_area(value),
            CssPropertyGrammar::PositionTryFallbacks => position_try_fallbacks(value),
        }
    }
}

/// Validates `value` with the Lightning CSS parser for the property `name`. A value
/// that Lightning CSS parses as unparsed or custom is a rejection.
fn lightning_css_accepts(name: &str, value: &str) -> bool {
    matches!(
        Property::parse_string(PropertyId::from(name), value.trim(), ParserOptions::default()),
        Ok(property) if !matches!(property, Property::Unparsed(_) | Property::Custom(_))
    )
}

/// Validates `<length>{1,max}`: one to `max` lengths separated by whitespace.
fn length_list(value: &str, max: usize) -> bool {
    let lengths = split_top_level(value.trim(), |token| matches!(token, Token::WhiteSpace(_)));
    (1..=max).contains(&lengths.len())
        && lengths
            .iter()
            .all(|length| Length::parse_string(length).is_ok())
}

/// Validates the `columns` shorthand: `auto` or `<length>` for the width, and `auto` or
/// a positive integer for the count, at most one of each in any order.
fn columns_value(value: &str) -> bool {
    let values = value.split_whitespace().collect::<Vec<_>>();
    if values.is_empty() || values.len() > 2 {
        return false;
    }
    let mut width = false;
    let mut count = false;
    for value in values {
        if !width && (value.eq_ignore_ascii_case("auto") || Length::parse_string(value).is_ok()) {
            width = true;
        } else if !count
            && (value.eq_ignore_ascii_case("auto")
                || value.parse::<u32>().is_ok_and(|value| value > 0))
        {
            count = true;
        } else {
            return false;
        }
    }
    width || count
}

/// Validates `contain`: one of the single keywords, or up to five component keywords
/// with no two adjacent ones equal.
fn contain_value(value: &str) -> bool {
    const SINGLE: &[&str] = &["none", "strict", "content"];
    const COMPONENTS: &[&str] = &["size", "inline-size", "layout", "style", "paint"];
    let values = value.split_whitespace().collect::<Vec<_>>();
    let trimmed = value.trim();
    SINGLE
        .iter()
        .any(|keyword| trimmed.eq_ignore_ascii_case(keyword))
        || (!values.is_empty()
            && values.len() <= COMPONENTS.len()
            && values.iter().all(|value| {
                COMPONENTS
                    .iter()
                    .any(|keyword| value.eq_ignore_ascii_case(keyword))
            })
            && values
                .windows(2)
                .all(|pair| !pair[0].eq_ignore_ascii_case(pair[1])))
}

/// Validates `font-feature-settings`: `normal`, or a comma-separated list of
/// four-character ASCII tags with an optional `on`/`off`/integer value.
fn font_feature_settings(value: &str) -> bool {
    let value = value.trim();
    value.eq_ignore_ascii_case("normal")
        || value.split(',').all(|feature| {
            let mut parts = feature.split_whitespace();
            let Some(tag) = parts.next() else {
                return false;
            };
            let valid_tag = tag
                .strip_prefix('"')
                .and_then(|tag| tag.strip_suffix('"'))
                .is_some_and(|tag| tag.len() == 4 && tag.is_ascii());
            let valid_value = match parts.next() {
                None => true,
                Some(flag)
                    if flag.eq_ignore_ascii_case("on") || flag.eq_ignore_ascii_case("off") =>
                {
                    true
                }
                Some(number) => number.parse::<i32>().is_ok(),
            };
            valid_tag && valid_value && parts.next().is_none()
        })
}

/// Validates `will-change`: `auto`, or a comma-separated list of `scroll-position`,
/// `contents`, or custom identifiers.
fn will_change(value: &str) -> bool {
    let value = value.trim();
    value.eq_ignore_ascii_case("auto")
        || value.split(',').all(|item| {
            let item = item.trim();
            item.eq_ignore_ascii_case("scroll-position")
                || item.eq_ignore_ascii_case("contents")
                || custom_ident(item)
        })
}

/// Approximate custom-identifier check using character classes and ASCII
/// case-insensitive CSS-wide keyword exclusions. It accepts non-ASCII characters but
/// does not implement CSS escape decoding or the full identifier grammar.
pub(super) fn custom_ident(value: &str) -> bool {
    value
        .chars()
        .next()
        .is_some_and(|character| !character.is_ascii_digit())
        && !is_css_wide_keyword(value)
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '-' | '_')
                || !character.is_ascii()
        })
}

/// A CSS Anchor Positioning function that Lightning CSS does not parse.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AnchorFunction {
    /// `anchor()`, which Webref writes as the `<anchor()>` term.
    Anchor,
    /// `anchor-size()`, which Webref writes as the `<anchor-size()>` term.
    AnchorSize,
}

impl AnchorFunction {
    /// The function name, including the opening parenthesis.
    const fn prefix(self) -> &'static str {
        match self {
            Self::Anchor => "anchor(",
            Self::AnchorSize => "anchor-size(",
        }
    }

    /// The Webref syntax term that allows the function in a property value.
    const fn syntax_term(self) -> &'static str {
        match self {
            Self::Anchor => "<anchor()>",
            Self::AnchorSize => "<anchor-size()>",
        }
    }
}

/// Replaces every `anchor()` and `anchor-size()` call in `value` with `0px`.
///
/// Returns the value unchanged when it has no such call. Returns `None` when a call is
/// not allowed by the Webref syntax of `property`, has unbalanced parentheses, or has
/// invalid arguments. A replaced value still needs the grammar of the property, which
/// rejects, for example, a call that is not a whole component value.
fn substitute_anchor_functions<'a>(property: &str, value: &'a str) -> Option<Cow<'a, str>> {
    let Some((start, function)) = find_anchor_function(value) else {
        return Some(Cow::Borrowed(value));
    };
    if !syntax_allows(property, function.syntax_term(), 4) {
        return None;
    }
    let open = start + function.prefix().len() - 1;
    let close = matching_parenthesis(value, open)?;
    if !anchor_arguments(property, function, &value[open + 1..close]) {
        return None;
    }
    let rest = substitute_anchor_functions(property, &value[close + 1..])?;
    Some(Cow::Owned(format!("{}0px{rest}", &value[..start])))
}

/// Finds the first `anchor(` or `anchor-size(` that starts an identifier, ignoring
/// ASCII case, and returns its byte offset.
fn find_anchor_function(value: &str) -> Option<(usize, AnchorFunction)> {
    let bytes = value.as_bytes();
    (0..bytes.len()).find_map(|start| {
        let starts_identifier = start == 0 || {
            let previous = bytes[start - 1];
            !(previous.is_ascii_alphanumeric()
                || matches!(previous, b'-' | b'_')
                || previous >= 0x80)
        };
        if !starts_identifier {
            return None;
        }
        [AnchorFunction::AnchorSize, AnchorFunction::Anchor]
            .into_iter()
            .find(|function| {
                bytes[start..]
                    .get(..function.prefix().len())
                    .is_some_and(|candidate| {
                        candidate.eq_ignore_ascii_case(function.prefix().as_bytes())
                    })
            })
            .map(|function| (start, function))
    })
}

/// Returns the byte offset of the `)` that closes the `(` at `open`.
fn matching_parenthesis(value: &str, open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (offset, byte) in value.bytes().enumerate().skip(open) {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// True when the Webref syntax of `property` contains `term`, directly or through a
/// `<'property'>` reference up to `depth` levels deep, such as `margin` through
/// `<'margin-top'>`.
fn syntax_allows(property: &str, term: &str, depth: u8) -> bool {
    let Some(webref) = webref_property(property) else {
        return false;
    };
    webref.syntax.contains(term)
        || (depth > 0
            && webref.syntax.split("<'").skip(1).any(|reference| {
                reference
                    .split_once("'>")
                    .is_some_and(|(name, _)| syntax_allows(name, term, depth - 1))
            }))
}

/// Validates the arguments of an anchor function call.
///
/// The grammars are `anchor( <anchor-name>? && <anchor-side>, <length-percentage>? )`
/// and `anchor-size( [ <anchor-name> || <anchor-size> ]? , <length-percentage>? )`. The
/// fallback may contain further anchor function calls that `property` allows.
fn anchor_arguments(property: &str, function: AnchorFunction, arguments: &str) -> bool {
    const SIDES: &[&str] = &[
        "inside",
        "outside",
        "top",
        "left",
        "right",
        "bottom",
        "start",
        "end",
        "self-start",
        "self-end",
        "center",
    ];
    const SIZES: &[&str] = &[
        "width",
        "height",
        "block",
        "inline",
        "self-block",
        "self-inline",
    ];

    let parts = split_top_level(arguments, |token| matches!(token, Token::Comma));
    let (reference, fallback) = match parts.as_slice() {
        [reference] => (*reference, None),
        [reference, fallback] => (*reference, Some(*fallback)),
        _ => return false,
    };
    let fallback_valid = fallback.is_none_or(|fallback| {
        substitute_anchor_functions(property, fallback)
            .is_some_and(|fallback| LengthPercentage::parse_string(fallback.trim()).is_ok())
    });
    let words = reference.split_whitespace().collect::<Vec<_>>();
    let names = words.iter().filter(|word| dashed_ident(word)).count();
    let keywords = words
        .iter()
        .filter(|word| !dashed_ident(word))
        .collect::<Vec<_>>();
    let is = |list: &[&str], word: &str| {
        list.iter()
            .any(|keyword| word.eq_ignore_ascii_case(keyword))
    };
    let reference_valid = names <= 1
        && match function {
            AnchorFunction::Anchor => {
                matches!(keywords.as_slice(), [side] if is(SIDES, side) || Percentage::parse_string(side).is_ok())
            }
            AnchorFunction::AnchorSize => {
                matches!(keywords.as_slice(), [] | [_])
                    && keywords.iter().all(|size| is(SIZES, size))
                    && !(words.is_empty() && fallback.is_some())
            }
        };
    fallback_valid && reference_valid
}

/// Validates a whitespace-separated list of dashed idents, additionally allowing the
/// given keyword (for example `none`).
///
/// An empty list is only valid through the keyword.
fn dashed_ident_list(value: &str, keyword: &str) -> bool {
    let value = value.trim();
    (!keyword.is_empty() && value.eq_ignore_ascii_case(keyword))
        || (!value.is_empty() && value.split_whitespace().all(dashed_ident))
}

/// True for a dashed ident: `--` followed by at least one identifier character.
pub(super) fn dashed_ident(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("--") else {
        return false;
    };
    !rest.is_empty()
        && rest.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '-' | '_')
                || !character.is_ascii()
        })
}

/// Validates `position-area`: one keyword, or a horizontal and a vertical keyword in
/// either order.
///
/// `center` appears in both lists, so `center center` is accepted while two keywords of
/// the same axis are not.
fn position_area(value: &str) -> bool {
    const HORIZONTAL: &[&str] = &[
        "left",
        "center",
        "right",
        "span-left",
        "span-right",
        "x-start",
        "x-end",
        "span-x-start",
        "span-x-end",
        "self-x-start",
        "self-x-end",
        "span-self-x-start",
        "span-self-x-end",
        "span-all",
        "inline-start",
        "inline-end",
        "span-inline-start",
        "span-inline-end",
        "self-inline-start",
        "self-inline-end",
        "span-self-inline-start",
        "span-self-inline-end",
    ];
    const VERTICAL: &[&str] = &[
        "top",
        "center",
        "bottom",
        "span-top",
        "span-bottom",
        "y-start",
        "y-end",
        "span-y-start",
        "span-y-end",
        "self-y-start",
        "self-y-end",
        "span-self-y-start",
        "span-self-y-end",
        "span-all",
        "block-start",
        "block-end",
        "span-block-start",
        "span-block-end",
        "self-block-start",
        "self-block-end",
        "span-self-block-start",
        "span-self-block-end",
    ];

    let is_horizontal = |candidate: &str| {
        HORIZONTAL
            .iter()
            .any(|keyword| candidate.eq_ignore_ascii_case(keyword))
    };
    let is_vertical = |candidate: &str| {
        VERTICAL
            .iter()
            .any(|keyword| candidate.eq_ignore_ascii_case(keyword))
    };
    let values = value.split_whitespace().collect::<Vec<_>>();
    matches!(values.as_slice(), [single] if is_horizontal(single) || is_vertical(single))
        || matches!(values.as_slice(), [first, second] if {
            (is_horizontal(first) && is_vertical(second))
                || (is_vertical(first) && is_horizontal(second))
        })
}

/// Validates `position-try-fallbacks`: a non-empty comma-separated list of dashed
/// idents or flip tactics.
fn position_try_fallbacks(value: &str) -> bool {
    const TACTICS: &[&str] = &["flip-block", "flip-inline", "flip-start", "flip-end"];
    value.split(',').all(|item| {
        let item = item.trim();
        !item.is_empty()
            && (dashed_ident(item)
                || TACTICS
                    .iter()
                    .any(|tactic| item.eq_ignore_ascii_case(tactic)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_anchor_positioning_with_explicit_property_exceptions() {
        let domain = |name| CssProperty::from_name(name).unwrap();

        assert!(domain("anchor-name").accepts("--card --tooltip"));
        assert!(!domain("anchor-name").accepts("card"));
        assert!(domain("position-anchor").accepts("--card"));
        assert!(domain("position-anchor").accepts("auto"));
        assert!(!domain("position-anchor").accepts("card"));
        assert!(domain("anchor-scope").accepts("all"));
        assert!(domain("anchor-scope").accepts("--dialog"));
        assert!(!domain("anchor-scope").accepts("dialog"));
        assert!(domain("position-area").accepts("top span-inline-end"));
        assert!(!domain("position-area").accepts("middle middle"));
        assert!(domain("position-try-fallbacks").accepts("--fallback, flip-block"));
        assert!(!domain("position-try-fallbacks").accepts("fallback"));
    }

    #[test]
    fn accepts_anchor_functions_where_the_property_syntax_allows_them() {
        let domain = |name| CssProperty::from_name(name).unwrap();

        for (property, value) in [
            ("width", "anchor-size(width)"),
            ("width", "anchor-size()"),
            ("max-inline-size", "anchor-size(--card self-inline, 10rem)"),
            ("height", "calc(anchor-size(height) - 2px)"),
            ("margin", "anchor-size(width) 1px"),
            ("margin-left", "ANCHOR-SIZE(inline)"),
            ("top", "anchor(bottom)"),
            ("inset", "anchor(--card top) auto"),
            ("left", "anchor(50%, anchor(right, 4px))"),
            ("left", "calc(anchor(right) + 4px)"),
        ] {
            assert!(domain(property).accepts(value), "{property}: {value}");
        }
        for (property, value) in [
            ("width", "anchor(left)"),
            ("padding-left", "anchor-size(width)"),
            ("width", "anchor-size(width height)"),
            ("width", "anchor-size(, 10px)"),
            ("width", "anchor-size(width, red)"),
            ("width", "anchor-size(width"),
            ("width", "anchor-size(width) anchor-size(height)"),
            ("top", "anchor(--card)"),
            ("top", "anchor(top bottom)"),
            ("top", "my-anchor(top)"),
        ] {
            assert!(!domain(property).accepts(value), "{property}: {value}");
        }
    }

    #[test]
    fn validates_csswg_property_grammars_with_lightningcss_or_exceptions() {
        for (name, valid, invalid) in [
            ("padding", "calc(1rem + 50%)", "red"),
            ("margin", "auto", "red"),
            ("border-width", "thin", "50%"),
            ("transition-duration", "150ms", "red"),
            ("aspect-ratio", "16 / 9", "red"),
            ("opacity", ".5", "red"),
            // This property was deliberately absent from the old hand-written list. Its
            // acceptance proves the domain comes from Lightning CSS's generated
            // property registry, not a fixture-derived list.
            ("text-decoration-line", "underline overline", "12px"),
            ("view-transition-name", "hero", "12px"),
            ("contain", "layout paint", "middle"),
            ("font-feature-settings", "\"liga\" 1", "liga"),
            ("object-position", "left 25%", "middle middle"),
            ("outline-offset", "-2px", "5%"),
            ("text-underline-offset", "auto", "red"),
            ("text-underline-offset", "10%", "auto auto"),
            (
                "scroll-margin",
                "1px calc(2px + 1rem) 3px 4px",
                "1px 2px 3px 4px 5px",
            ),
            ("scroll-margin-top", "-1rem", "5%"),
            ("scroll-margin-inline", "1px 2px", "1px 5%"),
            ("flex-basis", "content", "foo"),
            ("flex-basis", "max-content", "auto auto"),
            ("flex-basis", "calc(50% - 1rem)", "red"),
            ("will-change", "transform, opacity", "1px"),
            ("zoom", "125%", "red"),
        ] {
            let property = CssProperty::from_name(name).unwrap();
            assert!(property.accepts(valid), "{name}: {valid}");
            assert!(!property.accepts(invalid), "{name}: {invalid}");
        }

        assert!(webref_property("padding").is_some());
        assert!(webref_property("grid-template-columns").is_some());
        assert!(webref_property("view-transition-name").is_some());
        assert!(webref_property("not-a-css-property").is_none());
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::*;

    #[test]
    fn property_grammar_helpers_reject_extra_tokens_and_reserved_identifiers() {
        for (valid, invalid, check) in [
            ("2 AUTO", "2 3 4", columns_value as fn(&str) -> bool),
            ("LAYOUT PAINT", "layout LAYOUT", contain_value),
            ("\"liga\" ON", "\"liga\" on extra", font_feature_settings),
            ("transform, CONTENTS", "1thing", will_change),
            ("hello-world", "INHERIT", custom_ident),
            ("--x", "--", dashed_ident),
            ("LEFT TOP", "LEFT RIGHT", position_area),
        ] {
            assert!(check(valid), "{valid}");
            assert!(!check(invalid), "{invalid}");
        }
        assert!(dashed_ident_list("NONE", "none"));
        assert!(dashed_ident_list("--one --two", "none"));
        assert!(!dashed_ident_list("--one two", "none"));
        assert!(position_try_fallbacks("--fallback, FLIP-BLOCK"));
        assert!(!position_try_fallbacks(""));
        assert!(
            CssProperty::from_name("flex-basis")
                .unwrap()
                .accepts("CONTENT")
        );
        assert!(
            CssProperty::from_name("text-underline-offset")
                .unwrap()
                .accepts("AUTO")
        );
        assert!(CssProperty::from_name("zoom").unwrap().accepts("NORMAL"));
        assert!(
            CssProperty::from_name("position-anchor")
                .unwrap()
                .accepts("AUTO")
        );
        assert!(
            CssProperty::from_name("anchor-scope")
                .unwrap()
                .accepts("ALL")
        );
        assert!(CssProperty::from_name("unknown-property-xyz").is_none());
    }
}
