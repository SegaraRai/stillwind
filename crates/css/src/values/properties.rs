//! Property-level value validation for the internal value domains.
//!
//! Property names come from the generated Webref snapshot, so the supported set is
//! whatever the CSSWG publishes rather than a list maintained here. Lightning CSS's
//! parser for the property checks a value first, and the Webref syntax of the property
//! decides the values that the parser rejects. Properties that Lightning CSS does not
//! model, or models with a wrong grammar, have an explicit exception.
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
use super::grammar::matches_property;
use super::webref::webref_property;
use crate::lists::split_top_level;

/// Which validator decides a property's value grammar.
///
/// `LightningCss` is the default for every property in the Webref snapshot. The named
/// variants exist only where Lightning CSS has no parser yet or its parser accepts
/// values that the property does not allow. Each one has accept/reject boundary tests.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CssPropertyGrammar {
    /// The property grammar provided by Lightning CSS.
    LightningCss,
    /// The Webref syntax of the property, without a Lightning CSS parser.
    Webref,
    /// The CSS `object-position` property grammar.
    ObjectPosition,
    /// The CSS `outline-offset` property grammar: `<length>`.
    OutlineOffset,
    /// The CSS `text-underline-offset` property grammar: `auto | <length-percentage>`.
    TextUnderlineOffset,
    /// `<length>{1,n}`, the grammar of the `scroll-margin` properties, with `n` as the
    /// maximum count.
    LengthList(usize),
    /// The CSS `zoom` property grammar.
    Zoom,
}

/// Properties that Webref defines but Lightning CSS cannot parse, or parses with a
/// grammar that accepts invalid values. An entry takes precedence over the Lightning
/// CSS parser.
///
/// Matching is ASCII case-insensitive, and every entry must have a boundary test.
const PROPERTY_GRAMMAR_EXCEPTIONS: &[(&str, CssPropertyGrammar)] = &[
    // These established properties are not represented by the current Lightning CSS
    // property table.
    ("contain", CssPropertyGrammar::Webref),
    ("columns", CssPropertyGrammar::Webref),
    ("font-feature-settings", CssPropertyGrammar::Webref),
    ("object-position", CssPropertyGrammar::ObjectPosition),
    ("outline-offset", CssPropertyGrammar::OutlineOffset),
    (
        "text-underline-offset",
        CssPropertyGrammar::TextUnderlineOffset,
    ),
    ("will-change", CssPropertyGrammar::Webref),
    ("zoom", CssPropertyGrammar::Zoom),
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
    // Lightning CSS has no parsers for CSS Anchor Positioning.
    ("anchor-name", CssPropertyGrammar::Webref),
    ("position-anchor", CssPropertyGrammar::Webref),
    ("anchor-scope", CssPropertyGrammar::Webref),
    ("position-area", CssPropertyGrammar::Webref),
    ("position-try-fallbacks", CssPropertyGrammar::Webref),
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

    /// Checks `value` against the grammar of this property.
    ///
    /// CSS-wide keywords are accepted before the grammar runs. Lightning CSS, or the
    /// exception for the property, decides first. A value that it rejects is accepted
    /// when it matches the Webref syntax of the property, because Lightning CSS does
    /// not parse every value that the specifications define. For this reason, a value
    /// from a specification draft is accepted even when no browser supports it.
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
        let accepted = match self.grammar {
            CssPropertyGrammar::LightningCss => lightning_css_accepts(self.name(), value),
            CssPropertyGrammar::Webref => false,
            CssPropertyGrammar::ObjectPosition => Position::parse_string(value).is_ok(),
            CssPropertyGrammar::OutlineOffset => Length::parse_string(value).is_ok(),
            CssPropertyGrammar::TextUnderlineOffset => {
                value.trim().eq_ignore_ascii_case("auto")
                    || LengthPercentage::parse_string(value).is_ok()
            }
            CssPropertyGrammar::LengthList(max) => length_list(value, max),
            CssPropertyGrammar::Zoom => {
                ["normal", "reset"]
                    .iter()
                    .any(|keyword| value.trim().eq_ignore_ascii_case(keyword))
                    || NumberOrPercentage::parse_string(value).is_ok()
            }
        };
        accepted || matches_property(self.name(), value)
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

/// True for a dashed ident: `--` followed by at least one identifier character.
fn dashed_ident(value: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_anchor_positioning_with_explicit_property_exceptions() {
        let domain = |name| CssProperty::from_name(name).unwrap();

        assert!(domain("anchor-name").accepts("--card, --tooltip"));
        assert!(!domain("anchor-name").accepts("--card --tooltip"));
        assert!(!domain("anchor-name").accepts("card"));
        assert!(domain("position-anchor").accepts("--card"));
        assert!(domain("position-anchor").accepts("auto"));
        assert!(!domain("position-anchor").accepts("card"));
        assert!(domain("anchor-scope").accepts("all"));
        assert!(domain("anchor-scope").accepts("--dialog"));
        assert!(!domain("anchor-scope").accepts("dialog"));
    }

    #[test]
    fn validates_position_area_and_position_try_fallbacks() {
        let domain = |name| CssProperty::from_name(name).unwrap();

        for (property, value) in [
            ("position-area", "none"),
            ("position-area", "top"),
            ("position-area", "top span-right"),
            ("position-area", "span-inline-end block-start"),
            ("position-area", "self-block-end span-all"),
            ("position-area", "start end"),
            ("position-area", "span-self-start self-start"),
            ("position-area", "center center"),
            ("position-try-fallbacks", "none"),
            (
                "position-try-fallbacks",
                "flip-block,flip-inline,flip-block flip-inline",
            ),
            ("position-try-fallbacks", "--fallback, FLIP-X flip-y"),
            ("position-try-fallbacks", "--fallback flip-block flip-start"),
            ("position-try-fallbacks", "flip-block --fallback"),
            ("position-try-fallbacks", "top span-right, flip-block"),
        ] {
            assert!(domain(property).accepts(value), "{property}: {value}");
        }
        for (property, value) in [
            ("position-area", "middle"),
            ("position-area", "left right"),
            ("position-area", "top span-inline-end"),
            ("position-area", "block-start self-inline-start"),
            ("position-area", "start self-end"),
            ("position-area", "none top"),
            ("position-area", "top left center"),
            ("position-try-fallbacks", "fallback"),
            ("position-try-fallbacks", "flip-end"),
            ("position-try-fallbacks", "flip-block flip-block"),
            (
                "position-try-fallbacks",
                "flip-block --fallback flip-inline",
            ),
            ("position-try-fallbacks", "--first --second"),
            ("position-try-fallbacks", "flip-block top"),
            ("position-try-fallbacks", "flip-block, none"),
            ("position-try-fallbacks", "flip-block,"),
        ] {
            assert!(!domain(property).accepts(value), "{property}: {value}");
        }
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
    fn property_grammars_reject_extra_tokens_and_ignore_keyword_case() {
        assert!(dashed_ident("--x"));
        assert!(!dashed_ident("--"));
        for (name, valid, invalid) in [
            ("columns", "2 AUTO", "2 3 4"),
            ("columns", "2 10rem", "1.5"),
            ("columns", "calc(1px + 1rem)", "calc(1px + )"),
            ("contain", "LAYOUT PAINT", "layout LAYOUT"),
            ("contain", "inline-size style", "size layout size"),
            ("font-feature-settings", "\"liga\" ON", "\"liga\" on extra"),
            ("font-feature-settings", "'liga' 0, \"kern\"", "\"liga\","),
            ("will-change", "transform, CONTENTS", "1thing"),
            ("position-area", "LEFT TOP", "LEFT RIGHT"),
            ("position-try-fallbacks", "--fallback, FLIP-BLOCK", ""),
            ("flex-basis", "CONTENT", "CONTENT auto"),
            ("text-underline-offset", "AUTO", "AUTO auto"),
            ("zoom", "NORMAL", "normal normal"),
            ("position-anchor", "NONE", "none auto"),
            ("anchor-scope", "ALL", "all, --one"),
            ("color", "REVERT-RULE", "revert-rules"),
        ] {
            let property = CssProperty::from_name(name).unwrap();
            assert!(property.accepts(valid), "{name}: {valid}");
            assert!(!property.accepts(invalid), "{name}: {invalid}");
        }
        assert!(CssProperty::from_name("unknown-property-xyz").is_none());
    }

    #[test]
    fn webref_syntax_decides_values_that_lightning_css_rejects() {
        for (name, valid, invalid) in [
            ("image-rendering", "pixelated", "pixelated auto"),
            ("box-shadow", "none", "none none"),
            ("text-shadow", "none", "none, 1px 1px"),
            ("transform-style", "preserve-3d", "preserve-2d"),
            ("transform-origin", "center center 1px", "center center 5%"),
            ("grid-template-columns", "subgrid [a] [b]", "subgrid 1fr"),
            ("grid-auto-flow", "dense", "dense dense"),
            ("grid", "none / none", "none /"),
            ("white-space", "preserve nowrap", "preserve collapse"),
            ("font-palette", "dark", "dark light"),
            ("text-overflow", "\"abc\"", "abc"),
            ("font-family", "ui-serif Foo, serif", "serif Foo"),
            ("animation-range", "entry 10% cover", "enter 10%"),
            ("animation-duration", "auto, 1s", "auto,"),
            ("letter-spacing", "5%", "5% 5%"),
            (
                "transition",
                "opacity 1s allow-discrete",
                "opacity 1s 1s 1s",
            ),
            (
                "transition-timing-function",
                "linear(0, 0.5 20%, 1)",
                "linear(0, 0.5 20px, 1)",
            ),
            (
                "background-image",
                "linear-gradient(to right in oklch longer hue, red, blue)",
                "linear-gradient(in oklch)",
            ),
            (
                "background-image",
                "light-dark(url(a.png), none)",
                "light-dark(url(a.png))",
            ),
            (
                "clip-path",
                "xywh(0 0 10px 10px round 5px)",
                "xywh(0 0 10px)",
            ),
            (
                "clip-path",
                "shape(from 0 0, line to 10px 10px, close)",
                "shape(from 0 0)",
            ),
            ("color", "contrast-color(red)", "contrast-color(1px)"),
            (
                "color",
                "color-mix(in display-p3, red 20%, blue)",
                "color-mix(in nowhere, red, blue)",
            ),
            ("z-index", "calc(1 + 1)", "calc(1px + 1px)"),
            ("z-index", "sibling-index()", "sibling-index(1)"),
            (
                "width",
                "calc(1px * sibling-index())",
                "calc(1s * sibling-index())",
            ),
            (
                "width",
                "calc-size(auto, round(up, size, 50px))",
                "calc-size(auto, red)",
            ),
            ("width", "clamp(none, 1px, 2px)", "clamp(none, 1px)"),
        ] {
            let property = CssProperty::from_name(name).unwrap();
            assert!(property.accepts(valid), "{name}: {valid}");
            assert!(!property.accepts(invalid), "{name}: {invalid}");
        }
    }
}
