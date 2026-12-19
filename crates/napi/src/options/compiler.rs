//! Converts host compiler overrides and validates effective configuration.

use napi::Error;
use napi_derive::napi;

use stillwind_compiler::{
    CompilerOptions, RootFontSize, SourceLocationOptions, StylesheetSortOptions,
};
use stillwind_design_system::{BrowserTargets, UtilityOrderMode};

use super::NativeLintOptions;

/// Optional host overrides for prefixes, class identity, and conditional CSS.
/// Conversion validates prefixes; omitted fields retain [`CompilerOptions`] defaults.
#[napi(object)]
#[derive(Default)]
pub struct NativeCompilerOptions {
    /// Project lint settings. Omitted fields retain compiler defaults.
    pub lint: Option<NativeLintOptions>,
    /// Prefix for Stillwind-owned identifiers. Must start with `--` and end with `-`.
    pub prefix: Option<String>,
    /// Prefix for the retained Tailwind-compatibility namespace.
    pub tailwind_prefix: Option<String>,
    /// Prefix that replaces the leading `--` of theme variables. Omission keeps their
    /// authored names.
    pub theme_prefix: Option<String>,
    /// Ordering strategy: authored or tailwind. Defaults to authored.
    pub utility_order: Option<String>,
    /// Independent CSS sorting targets. Omission sorts only @apply arguments.
    pub stylesheet_sort: Option<NativeStylesheetSortOptions>,
    /// Minimum browser versions, for example `["chrome111", "safari17"]`.
    /// Omission or an empty list keeps generated color compatibility branches.
    pub target: Option<Vec<String>>,
    /// Identifier namespace for generated class names.
    pub class_namespace: Option<String>,
    /// Emit native CSS `if()` for experimental conditional values and variants.
    /// Defaults to false; comparisons, negated variants, and CSS-wide helper branches
    /// require true.
    pub use_css_if: Option<bool>,
    /// Hash of the host's identifier generators, used to invalidate cached artifacts.
    pub naming_revision: Option<String>,
    /// Number of base-36 digits a default generated name keeps from its request hash.
    /// Defaults to 5. Values from 1 to 50 are accepted.
    pub hash_length: Option<u32>,
    /// Positive finite pixels per rem in the documents that use the CSS.
    /// Defaults to 16.
    pub root_font_size: Option<f64>,
    /// Custom property that development compilations declare in each generated rule of
    /// a `style()` call, with the call's location. Omission declares none. The name
    /// must start with `--` and contain only ASCII letters, digits, `-`, and `_`.
    pub source_property: Option<String>,
    /// Attribute that development compilations add to the props of a `style()` call,
    /// with the call's location. Omission adds none. The name must start with `data-`
    /// and contain only ASCII lowercase letters, digits, `-`, `_`, and `.`.
    pub source_attribute: Option<String>,
}

impl TryFrom<NativeCompilerOptions> for CompilerOptions {
    type Error = Error;

    fn try_from(input: NativeCompilerOptions) -> napi::Result<Self> {
        let defaults = Self::default();
        let options = Self {
            lint: input
                .lint
                .map(TryInto::try_into)
                .transpose()?
                .unwrap_or_default(),
            prefix: input.prefix.map(Into::into).unwrap_or(defaults.prefix),
            tailwind_prefix: input
                .tailwind_prefix
                .map(Into::into)
                .unwrap_or(defaults.tailwind_prefix),
            theme_prefix: input
                .theme_prefix
                .map(Into::into)
                .unwrap_or(defaults.theme_prefix),
            utility_order: match input.utility_order.as_deref() {
                None | Some("authored") => UtilityOrderMode::Authored,
                Some("tailwind") => UtilityOrderMode::Tailwind,
                Some(_) => {
                    return Err(Error::from_reason(
                        "utilityOrder must be authored or tailwind",
                    ));
                }
            },
            stylesheet_sort: input
                .stylesheet_sort
                .map_or_else(StylesheetSortOptions::default, Into::into),
            class_namespace: input
                .class_namespace
                .map(Into::into)
                .unwrap_or(defaults.class_namespace),
            target: BrowserTargets::parse(input.target.unwrap_or_default())
                .map_err(|error| Error::from_reason(error.to_string()))?,
            use_css_if: input.use_css_if.unwrap_or(defaults.use_css_if),
            naming_revision: input
                .naming_revision
                .map(Into::into)
                .unwrap_or(defaults.naming_revision),
            hash_length: input.hash_length.map_or(defaults.hash_length, |length| {
                usize::try_from(length).unwrap_or(usize::MAX)
            }),
            root_font_size: input
                .root_font_size
                .map(|value| {
                    RootFontSize::new(value).ok_or_else(|| {
                        Error::from_reason("rootFontSize must be positive and finite")
                    })
                })
                .transpose()?
                .unwrap_or(defaults.root_font_size),
            source_locations: SourceLocationOptions {
                property: input
                    .source_property
                    .map(|name| {
                        valid_source_property(&name).then(|| name.into()).ok_or_else(|| {
                            Error::from_reason(
                                "sourceProperty must start with -- and contain only ASCII letters, digits, -, and _",
                            )
                        })
                    })
                    .transpose()?,
                attribute: input
                    .source_attribute
                    .map(|name| {
                        valid_source_attribute(&name).then(|| name.into()).ok_or_else(|| {
                            Error::from_reason(
                                "sourceAttribute must start with data- and contain only ASCII lowercase letters, digits, -, _, and .",
                            )
                        })
                    })
                    .transpose()?,
            },
        };
        options
            .validate()
            .map_err(|error| Error::from_reason(error.to_string()))?;
        Ok(options)
    }
}

/// Whether `name` is a custom property name that needs no escape in CSS.
fn valid_source_property(name: &str) -> bool {
    name.strip_prefix("--").is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

/// Whether `name` is a `data-*` attribute name that every supported framework passes
/// to the element unchanged.
fn valid_source_attribute(name: &str) -> bool {
    name.strip_prefix("data-").is_some_and(|rest| {
        !rest.is_empty()
            && rest.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'-' | b'_' | b'.')
            })
    })
}

/// Independent CSS sorting targets shared by editor queries and stylesheet lint.
#[napi(object)]
pub struct NativeStylesheetSortOptions {
    /// Sorts arguments within each @apply statement. Defaults to true.
    pub apply_utilities: Option<bool>,
    /// Orders adjacent @apply statements while retaining competing writes. Defaults to
    /// false.
    pub apply_statements: Option<bool>,
    /// Orders adjacent applied @variant blocks while retaining competing writes.
    /// Defaults to false.
    pub variant_blocks: Option<bool>,
}

impl From<NativeStylesheetSortOptions> for StylesheetSortOptions {
    fn from(value: NativeStylesheetSortOptions) -> Self {
        Self {
            apply_utilities: value.apply_utilities.unwrap_or(true),
            apply_statements: value.apply_statements.unwrap_or(false),
            variant_blocks: value.variant_blocks.unwrap_or(false),
        }
    }
}

/// Resolves optional host overrides into validated compiler options.
pub(crate) fn compiler_options(
    options: Option<NativeCompilerOptions>,
) -> napi::Result<CompilerOptions> {
    options.unwrap_or_default().try_into()
}
