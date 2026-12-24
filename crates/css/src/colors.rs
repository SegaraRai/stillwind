//! CSS color conversion, declaration colors, and rewriting for shadow utilities.
//!
//! Lightning CSS supplies color and shadow parsing. [`color_rgba`] and [`color_hex`]
//! resolve concrete colors for editor displays, and [`select_color_scheme`] removes the
//! `light-dark()` choice before that resolution. Shadow rewriting preserves
//! custom-property overrides and relative-color fallbacks.
//!
//! Authored text is preserved where it matters: a shadow whose color is written last
//! keeps its exact spelling inside the fallback, so precision the author wrote is not
//! lost to a reprint.

use cssparser::{Parser, Token};
use lean_string::{LeanString, ToLeanString};
use lightningcss::traits::Parse;
use lightningcss::values::color::{CssColor, SRGB};

use stillwind_source::JoinText;

use crate::functions::find_css_functions;
use crate::lists::{split_top_level, whitespace_separated_ranges};
use crate::parser::validate_css_syntax;

/// Rewrites box-shadow colors with a custom-property override and CSS Color 5
/// relative-color fallback. This is the semantic operation Tailwind uses for
/// `shadow-*/opacity` families, while the parser owns the shadow grammar.
#[must_use]
pub fn shadow_with_color_fallback(value: &str, color_property: &str, alpha: &str) -> LeanString {
    shadow_with_color_override(value, color_property, Some(alpha))
}

/// Rewrites every shadow in a comma-separated shadow list so a utility color can
/// override the authored color. When `alpha` is present, the authored color is
/// additionally converted to Tailwind's relative-color fallback.
///
/// Each shadow is rewritten on its own, as [`rewrite_shadow_color`] describes. Text that
/// is not a shadow stays unchanged.
#[must_use]
pub fn shadow_with_color_override(
    value: &str,
    color_property: &str,
    alpha: Option<&str>,
) -> LeanString {
    split_top_level(value, |token| matches!(token, Token::Comma))
        .into_iter()
        .map(|shadow| rewrite_shadow_color(shadow.trim(), color_property, alpha))
        .collect::<Vec<_>>()
        .join_text(", ")
}

/// Rewrites the color of one shadow as Tailwind does, and keeps the other text.
///
/// The color is a component that can only be a color, or the one component that is
/// neither a keyword, a length, nor a length function when two lengths are present. A
/// shadow without such a component uses `currentcolor`. A shadow with fewer than two
/// lengths, or with several unknown components, can hide its color in a variable and
/// stays unchanged.
fn rewrite_shadow_color(value: &str, color_property: &str, alpha: Option<&str>) -> LeanString {
    let replacement = |color: &str| {
        let color = match alpha {
            None => color.to_lean_string(),
            // `color-mix()` has more browser support, and its fallback is added later.
            Some(alpha) if color.to_ascii_lowercase().starts_with("current") => {
                format_args!("color-mix(in oklab, {color} {alpha}, transparent)").to_lean_string()
            }
            Some(alpha) => format_args!("oklab(from {color} l a b / {alpha})").to_lean_string(),
        };
        format_args!("var({color_property}, {color})").to_lean_string()
    };
    let mut lengths = 0;
    let mut unknown = Vec::new();
    let mut color = None;
    for range in whitespace_separated_ranges(value) {
        match shadow_component(&value[range.clone()]) {
            ShadowComponent::Keyword => {}
            ShadowComponent::Length => lengths += 1,
            ShadowComponent::Color => {
                color = Some(range);
                break;
            }
            ShadowComponent::Unknown => unknown.push(range),
        }
    }
    if color.is_none() && lengths >= 2 {
        if unknown.is_empty() {
            return format_args!("{value} {}", replacement("currentcolor")).to_lean_string();
        }
        if unknown.len() == 1 {
            color = unknown.pop();
        }
    }
    let mut output = value.to_lean_string();
    if let Some(range) = color {
        output.replace_range(range.clone(), &replacement(&value[range]));
    }
    output
}

/// What one whitespace-separated component of a shadow can be.
enum ShadowComponent {
    /// `inset` or a CSS-wide keyword.
    Keyword,
    /// A number, a dimension, or a function that returns a length.
    Length,
    /// A named color, a hexadecimal color, or a color function.
    Color,
    /// Any other component, such as `var(--x)`.
    Unknown,
}

fn shadow_component(component: &str) -> ShadowComponent {
    const COLOR_FUNCTIONS: [&str; 15] = [
        "color",
        "color-mix",
        "contrast-color",
        "device-cmyk",
        "hsl",
        "hsla",
        "hwb",
        "lab",
        "lch",
        "light-dark",
        "oklab",
        "oklch",
        "rgb",
        "rgba",
        "--alpha",
    ];
    const LENGTH_FUNCTIONS: [&str; 5] = ["calc", "clamp", "max", "min", "--spacing"];
    let is =
        |name: &str, names: &[&str]| names.iter().any(|other| name.eq_ignore_ascii_case(other));
    match Parser::new(component).next() {
        Ok(Token::Number { .. } | Token::Dimension { .. } | Token::Percentage { .. }) => {
            ShadowComponent::Length
        }
        Ok(Token::Function(name)) if is(name, &COLOR_FUNCTIONS) => ShadowComponent::Color,
        Ok(Token::Function(name)) if is(name, &LENGTH_FUNCTIONS) => ShadowComponent::Length,
        Ok(Token::Ident(name)) if is(name, &["inset", "inherit", "initial", "revert", "unset"]) => {
            ShadowComponent::Keyword
        }
        _ if CssColor::parse_string(component).is_ok() => ShadowComponent::Color,
        _ => ShadowComponent::Unknown,
    }
}

/// Converts a fully determined CSS color to sRGB components in the inclusive range
/// 0..=1.
///
/// Returns `None` for contextual colors, invalid values, or unsupported conversions.
#[must_use]
pub fn color_rgba(value: &str) -> Option<[f64; 4]> {
    let CssColor::RGBA(color) = CssColor::parse_string(value).ok()?.to_rgb().ok()? else {
        return None;
    };
    Some([color.red, color.green, color.blue, color.alpha].map(|value| f64::from(value) / 255.0))
}

/// A color scheme that selects one argument of `light-dark()`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorScheme {
    /// Selects the first argument.
    Light,
    /// Selects the second argument.
    Dark,
}

/// Replaces each complete `light-dark()` call in `value` with its argument for `scheme`,
/// including calls inside the selected argument. Function names match ASCII
/// case-insensitively.
///
/// A call without a closing parenthesis or without exactly two top-level arguments
/// keeps its spelling, so [`color_rgba`] still rejects the result.
#[must_use]
pub fn select_color_scheme(value: &str, scheme: ColorScheme) -> LeanString {
    let mut selected = LeanString::new();
    let mut copied = 0;
    for call in find_css_functions(value, &["light-dark"], 0) {
        let Some(end) = call.end else { continue };
        if call.start < copied {
            continue;
        }
        let [light, dark] = split_top_level(&value[call.arguments], |token| {
            matches!(token, Token::Comma)
        })[..] else {
            continue;
        };
        selected.push_str(&value[copied..call.start]);
        selected.push_str(&select_color_scheme(
            match scheme {
                ColorScheme::Light => light.trim(),
                ColorScheme::Dark => dark.trim(),
            },
            scheme,
        ));
        copied = end;
    }
    selected.push_str(&value[copied..]);
    selected
}

/// A fully determined CSS color serialized as hexadecimal sRGB.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HexColor {
    /// Lowercase `#rrggbb`, or `#rrggbbaa` when the color is not fully opaque.
    pub hex: LeanString,
    /// False when the source color lies outside the sRGB gamut. The hex value then
    /// contains the CSS Color 4 gamut-mapped color, which [`color_rgba`] also returns.
    pub in_gamut: bool,
}

/// Converts a fully determined CSS color to hexadecimal sRGB.
/// Returns `None` for contextual colors, invalid values, or unsupported conversions.
#[must_use]
pub fn color_hex(value: &str) -> Option<HexColor> {
    // Components within half of one 8-bit step serialize to the same hex digits as the
    // exact color, so they count as inside the gamut.
    const TOLERANCE: f32 = 0.5 / 255.0;
    let color = CssColor::parse_string(value).ok()?;
    let srgb = SRGB::try_from(&color).ok()?;
    let in_gamut = [srgb.r, srgb.g, srgb.b]
        .iter()
        .all(|component| (-TOLERANCE..=1.0 + TOLERANCE).contains(component));
    let CssColor::RGBA(rgba) = color.to_rgb().ok()? else {
        return None;
    };
    let mut hex =
        format_args!("#{:02x}{:02x}{:02x}", rgba.red, rgba.green, rgba.blue).to_lean_string();
    if rgba.alpha != u8::MAX {
        hex.push_str(&format_args!("{:02x}", rgba.alpha).to_lean_string());
    }
    Some(HexColor { hex, in_gamut })
}

/// Accepts one complete CSS string token with no trailing tokens.
pub(super) fn is_css_string(value: &str) -> bool {
    let mut parser = Parser::new(value);
    matches!(
        parser.next_including_whitespace_and_comments(),
        Ok(Token::QuotedString(_))
    ) && parser.position().byte_index() == value.len()
        && validate_css_syntax(value).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colors_report_whether_gamut_mapping_was_needed() {
        assert_eq!(
            color_hex("oklch(63.7% 0.237 25.331)"),
            Some(HexColor {
                hex: "#fb2c36".into(),
                in_gamut: true,
            })
        );
        assert_eq!(
            color_hex("rgb(255 0 0 / 50%)"),
            Some(HexColor {
                hex: "#ff000080".into(),
                in_gamut: true,
            })
        );
        // The mapped hex matches the gamut-mapped components that color swatches use.
        assert_eq!(
            color_hex("oklch(72.3% 0.219 149.579)"),
            Some(HexColor {
                hex: "#00c758".into(),
                in_gamut: false,
            })
        );
        assert_eq!(
            color_rgba("oklch(72.3% 0.219 149.579)"),
            Some([0.0, 199.0 / 255.0, 88.0 / 255.0, 1.0])
        );
        assert_eq!(color_hex("currentColor"), None);
        assert_eq!(color_hex("1rem"), None);
    }

    #[test]
    fn color_schemes_select_nested_light_dark_arguments() {
        let value = "color-mix(in oklab, light-dark(light-dark(red, lime), blue) 50%, transparent)";
        assert_eq!(
            select_color_scheme(value, ColorScheme::Light),
            "color-mix(in oklab, red 50%, transparent)"
        );
        assert_eq!(
            select_color_scheme(value, ColorScheme::Dark),
            "color-mix(in oklab, blue 50%, transparent)"
        );
        assert_eq!(
            select_color_scheme("light-dark(red, lime, blue)", ColorScheme::Dark),
            "light-dark(red, lime, blue)"
        );
        assert_eq!(
            select_color_scheme("LIGHT-DARK(red, blue)", ColorScheme::Dark),
            "blue"
        );
        assert_eq!(color_rgba("light-dark(red, blue)"), None);
    }

    #[test]
    fn rewrites_each_authored_color_in_a_shadow_list() {
        assert_eq!(
            shadow_with_color_override(
                "0 0 1px rgb(255 0 0 / 0.4), 0 0 3px rgb(0 0 255 / 0.2)",
                "--tw-shadow-color",
                None,
            ),
            "0 0 1px var(--tw-shadow-color, rgb(255 0 0 / 0.4)), 0 0 3px var(--tw-shadow-color, rgb(0 0 255 / 0.2))"
        );
    }

    #[test]
    fn preserves_authored_shadow_color_when_applying_an_alpha_modifier() {
        assert_eq!(
            shadow_with_color_fallback(
                "inset 0 2px 4px rgb(0 0 0 / 0.05)",
                "--tw-inset-shadow-color",
                "50%",
            ),
            "inset 0 2px 4px var(--tw-inset-shadow-color, oklab(from rgb(0 0 0 / 0.05) l a b / 50%))"
        );
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::*;

    #[test]
    fn css_strings_are_one_complete_token() {
        assert!(is_css_string("'a b'"));
        assert!(!is_css_string("'a"));
        assert!(!is_css_string("a"));
    }

    #[test]
    fn shadow_colors_are_found_beside_variables_and_length_functions() {
        for (shadow, expected) in [
            (
                "0 0 calc(var(--spacing) * 1) black",
                "0 0 calc(var(--spacing) * 1) var(--c, black)",
            ),
            ("0 1px var(--brand)", "0 1px var(--c, var(--brand))"),
            ("inset 0 1px 2px", "inset 0 1px 2px var(--c, currentcolor)"),
            (
                "0 1px var(--blur) var(--brand)",
                "0 1px var(--blur) var(--brand)",
            ),
            ("var(--shadow)", "var(--shadow)"),
        ] {
            assert_eq!(
                shadow_with_color_override(shadow, "--c", None),
                expected,
                "{shadow}"
            );
        }
    }
}
