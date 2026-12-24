//! Utility definition parsing.
//!
//! User-authored `@utility` blocks and compiler-owned `@stillwind-utility` blocks use
//! the same body language but carry different identity: `@stillwind-utility` records
//! the byte offset they were authored at, while user definitions have none. That offset
//! supplies the candidate precedence of authored utility ordering, so it must stay the
//! authored position rather than a counter over parsed definitions. A definition header
//! may also carry a descriptor list such as `(tw-sort: property)`, which supplies the
//! property indices of Tailwind utility ordering, or the [`UtilityRole`] flags that
//! decide how the definitions of one name combine. CSS escapes in a name decode as
//! in Tailwind, so `@utility foo-1\/2` defines `foo-1/2`.
//!
//! Trailing-`*` names are ordinary here; wildcard matching happens when a candidate is
//! resolved. Duplicate names are preserved in source order because they are separate
//! declaration branches, not a replacement.

use std::ops::Range;

use cssparser::Parser;
use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{
    CssBanner, CssNode, CssNodeKind, banner_blocks, decode_css_escapes, extract_named_blocks,
    find_css_functions, parse_structure, strip_css_comments, whitespace_separated_ranges,
    without_banner_blocks,
};

use crate::ThemeIndex;
use crate::evaluation::{default_domain_value, named_domain_values, unescaped_wildcards};

/// Where a definition comes from. Lint checks the declarations that a definition
/// emits when the definition is the user's own, or when the lint settings select its
/// package or plugin.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DefinitionOrigin {
    /// The user's own CSS, including the answer to a `@plugin` statement that the
    /// user's CSS loads by a relative or absolute path.
    Own,
    /// Package CSS, such as the `stillwind` package and files under `node_modules`.
    Library {
        /// Package name, such as `stillwind` or `@scope/name`, or `None` when the host
        /// does not know it.
        package: Option<LeanStr>,
    },
    /// The answer to a `@plugin` statement that loads a package or a plugin configured
    /// for the project.
    Plugin {
        /// Specifier of the `@plugin` statement, which names the package or the
        /// configured plugin.
        name: LeanStr,
    },
}

impl Default for DefinitionOrigin {
    /// Returns a library of an unknown package, the origin of CSS that the host does
    /// not classify.
    fn default() -> Self {
        Self::Library { package: None }
    }
}

/// One registered utility definition with its CSS body, matching role, ordering, and
/// classification for lint policies.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomUtility {
    /// Notices required when the definition contributes declarations.
    pub banners: Vec<CssBanner>,
    /// Decoded utility name. A trailing `*` marks a prefix pattern.
    pub name: LeanStr,
    /// CSS inside the definition's outer braces, including nested rules and placeholder
    /// functions.
    pub body: LeanStr,
    /// Byte offset of a `@stillwind-utility` directive in the parsed CSS, which orders
    /// these definitions. `None` for `@utility`, whose order comes from
    /// [`crate::ThemeIndex::utility_positions`].
    pub position: Option<usize>,
    /// Property name from the header's `(tw-sort: property)` descriptor, which replaces
    /// the resolved property indices in Tailwind ordering mode.
    pub tw_sort: Option<LeanStr>,
    /// How the definition takes part in resolving its name.
    pub role: UtilityRole,
    /// True for an `(implementation)` header. Evaluators classify fixed declarations
    /// and their token uses as implementation CSS. Declarations with executable
    /// placeholders retain ordinary classifications.
    pub implementation: bool,
    /// Whether the answer to a `@plugin` statement contains the definition. Plugin
    /// definitions of a name are evaluated after `@stillwind-utility` definitions and
    /// before the stylesheet's definitions, as Tailwind registers plugins before the
    /// stylesheet's `@utility` rules.
    pub plugin: bool,
    /// Source of the definition, which decides whether lint checks the declarations
    /// that it emits.
    pub origin: DefinitionOrigin,
    /// Names that an undefinition removed from a wildcard definition, such as `shadow-lg`
    /// for `shadow-*` after `@stillwind-undef-utility shadow-lg;`. A name includes a
    /// leading `-` and no modifier, unless the undefinition names one.
    pub excluded: Vec<LeanStr>,
}

impl CustomUtility {
    /// Returns the captures that the `--value()` placeholders of a wildcard definition
    /// accept by name, as [`named_domain_values`] lists them, without the captures of
    /// excluded names. Returns no captures for an exact definition.
    #[must_use]
    pub fn named_values(&self, theme: &ThemeIndex) -> Vec<LeanString> {
        let Some(prefix) = self.name.strip_suffix('*') else {
            return Vec::new();
        };
        let mut values = named_domain_values(&self.body, theme);
        values.retain(|value| {
            !self
                .excluded
                .iter()
                .any(|name| name.strip_prefix(prefix) == Some(value.as_str()))
        });
        values
    }
}

/// Header flags that decide how a definition combines with the other definitions of
/// its name. A Tailwind plugin adapter registers the CSS that a `matchUtilities`
/// callback returned for one candidate with `functional`, because the callback cannot
/// be expressed as a `--value()` body.
// Each flag is an independent header descriptor, and every combination that the parser
// accepts is valid.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct UtilityRole {
    /// `(functional)`: the name is one complete candidate, including a leading `-` and
    /// a `/modifier`, and the definition belongs to the functional utility of its root.
    /// An exact definition of the same name hides it, as it hides wildcard definitions.
    pub functional: bool,
    /// `(fallback)`: the definition applies only when no other definition of the
    /// candidate resolves. Tailwind treats a `matchUtilities` registration whose types
    /// include `any` and at least one other type this way.
    pub fallback: bool,
    /// `(stop)`: the definition contributes nothing and ends the evaluation of the
    /// definitions that Tailwind registers after it. Tailwind stops this way when a
    /// typed `matchUtilities` callback rejects an arbitrary value.
    pub stop: bool,
    /// `(exclusive)`: for a named value, the definitions of a name in one registration
    /// group with this flag read the value from one source, as one Tailwind functional
    /// utility returns the first source that matches. The first of them in
    /// registration order whose `--value()` accepts the value decides the source, such
    /// as `--shadow` for `shadow-md`. The others apply only when they read the value
    /// from the same source. Definitions without the flag, arbitrary values, and
    /// variables are not affected.
    pub exclusive: bool,
    /// `(named)`: the definition accepts no arbitrary value and no variable.
    pub named: bool,
    /// `(typed)`: an arbitrary value must match the grammar of a listed type. Without the
    /// flag, a value that no definition accepts by its type is emitted as written.
    pub typed: bool,
}

/// Parsed definition header: the decoded name and its descriptors.
struct UtilityHeader {
    name: LeanStr,
    tw_sort: Option<LeanStr>,
    role: UtilityRole,
    implementation: bool,
}

/// Splits a definition header into its decoded name and its optional descriptor list.
///
/// The name is the first whitespace-delimited token. The descriptor list, when present,
/// is one parenthesized, comma-separated list of `tw-sort: <identifier>`, `functional`,
/// `fallback`, `stop`, `exclusive`, `named`, `typed`, and `implementation`. `tw-sort` can occur
/// only once. `fallback` and `stop` require `functional`. Returns `None` when the header
/// is empty, its name cannot be decoded, or its descriptor list is invalid or
/// unsupported. Callers omit rejected definitions from the registry.
fn parse_utility_header(header: &str) -> Option<UtilityHeader> {
    let end = whitespace_separated_ranges(header).first()?.end;
    let mut parsed = UtilityHeader {
        name: decode_css_escapes(&header[..end])?,
        tw_sort: None,
        role: UtilityRole::default(),
        implementation: false,
    };
    let descriptors = header[end..].trim();
    if descriptors.is_empty() {
        return Some(parsed);
    }
    for descriptor in descriptors.strip_prefix('(')?.strip_suffix(')')?.split(',') {
        match descriptor.split_once(':') {
            Some((key, value)) if key.trim() == "tw-sort" && parsed.tw_sort.is_none() => {
                let value = value.trim();
                let mut parser = Parser::new(value);
                parser.expect_ident().ok()?;
                parser.is_exhausted().then_some(())?;
                parsed.tw_sort = Some(value.to_lean_str());
            }
            None if descriptor.trim() == "functional" => {
                parsed.role.functional = true;
            }
            None if descriptor.trim() == "fallback" => {
                parsed.role.fallback = true;
            }
            None if descriptor.trim() == "stop" => {
                parsed.role.stop = true;
            }
            None if descriptor.trim() == "exclusive" => {
                parsed.role.exclusive = true;
            }
            None if descriptor.trim() == "named" => {
                parsed.role.named = true;
            }
            None if descriptor.trim() == "typed" => {
                parsed.role.typed = true;
            }
            None if descriptor.trim() == "implementation" => {
                parsed.implementation = true;
            }
            _ => {
                return None;
            }
        }
    }
    ((!parsed.role.fallback && !parsed.role.stop) || parsed.role.functional).then_some(parsed)
}

/// Parses compiler-owned `@stillwind-utility` definitions in source order.
///
/// `position` is the byte offset of each directive in `css`, which positions these
/// definitions relative to one another and to arbitrary-property positions in authored
/// utility mode. Definitions whose headers cannot be parsed are skipped.
#[must_use]
pub fn parse_stillwind_utility_definitions(css: &str) -> Vec<CustomUtility> {
    extract_named_blocks(css, "@stillwind-utility")
        .into_iter()
        .filter_map(|(position, header, body)| {
            let UtilityHeader {
                name,
                tw_sort,
                role,
                implementation,
            } = parse_utility_header(&header)?;
            let banners = banner_blocks(&body)
                .ok()?
                .into_iter()
                .map(|block| block.banner)
                .collect();
            let body = without_banner_blocks(&body).ok()?.into();
            Some(CustomUtility {
                banners,
                name,
                body,
                position: Some(position),
                tw_sort,
                role,
                implementation,
                plugin: false,
                origin: DefinitionOrigin::default(),
                excluded: Vec::new(),
            })
        })
        .collect()
}

/// Parses user-authored `@utility` definitions without requiring a complete theme
/// stylesheet. Returns each definition with the byte offset of its directive in `css`.
/// Commented example CSS cannot register a definition, and comments inside a header or
/// body are removed. A definition with a `--default()` value also returns the definition
/// of its name without a value, as [`bare_definition`] describes.
///
/// Returned definitions carry no `position`: authored ordering reads a definition's
/// position from [`crate::ThemeIndex::utility_positions`], and Tailwind ordering
/// derives its key from the resolved declarations instead.
pub(crate) fn parse_utility_definitions(css: &str) -> Vec<(usize, CustomUtility)> {
    extract_named_blocks(css, "@utility")
        .into_iter()
        .flat_map(|(offset, header, body)| {
            let definition = parse_utility_definition(&header, &body);
            let bare = definition.as_ref().and_then(bare_definition);
            definition
                .into_iter()
                .chain(bare)
                .map(move |definition| (offset, definition))
        })
        .collect()
}

/// Returns the definition of the name without a value, such as `tabs` for
/// `@utility tabs-* { tab-size: --value(integer, --default(4)); }`, or `None` when no
/// `--value()` of `utility` has a `--default()` domain.
///
/// The body has the default values in place of their `--value()` calls. A declaration or
/// rule header whose `--value()` has no default does not apply without a value, so it is
/// left out.
fn bare_definition(utility: &CustomUtility) -> Option<CustomUtility> {
    /// Appends the edits for `nodes` and returns whether one inserts a default value.
    fn collect(css: &str, nodes: &[CssNode], edits: &mut Vec<(Range<usize>, LeanString)>) -> bool {
        let mut found = false;
        for node in nodes {
            let (part, block) = match &node.kind {
                CssNodeKind::Declaration { value, .. } => (value, None),
                CssNodeKind::StyleRule { selector, block } => (selector, Some(block)),
                CssNodeKind::AtRule { prelude, block, .. } => (prelude, block.as_ref()),
            };
            let calls = find_css_functions(&css[part.clone()], &["--value"], 0)
                .into_iter()
                .map(|call| {
                    let arguments =
                        part.start + call.arguments.start..part.start + call.arguments.end;
                    let value = default_domain_value(&css[arguments])?;
                    Some((
                        part.start + call.start..part.start + call.end?,
                        value.into(),
                    ))
                })
                .collect::<Option<Vec<_>>>();
            let Some(calls) = calls else {
                edits.push((node.range.clone(), LeanString::new()));
                continue;
            };
            found |= !calls.is_empty();
            edits.extend(calls);
            if let Some(block) = block {
                found |= collect(css, &block.children, edits);
            }
        }
        found
    }

    if !utility.body.contains("--default(") || utility.role != UtilityRole::default() {
        return None;
    }
    let name = utility.name.strip_suffix("-*")?;
    let mut edits = Vec::new();
    if !collect(&utility.body, &parse_structure(&utility.body), &mut edits) {
        return None;
    }
    let mut body = utility.body.to_lean_string();
    for (range, replacement) in edits.into_iter().rev() {
        body.replace_range(range, &replacement);
    }
    Some(CustomUtility {
        name: name.into(),
        body: body.trim().into(),
        ..utility.clone()
    })
}

/// Parses the header and body of one `@utility` block, or returns `None` for an invalid
/// header or body.
fn parse_utility_definition(header: &str, body: &str) -> Option<CustomUtility> {
    let UtilityHeader {
        name,
        tw_sort,
        role,
        implementation,
    } = parse_utility_header(strip_css_comments(header).trim())?;
    let banners = banner_blocks(body)
        .ok()?
        .into_iter()
        .map(|block| block.banner)
        .collect();
    let body = without_banner_blocks(body).ok()?;
    Some(CustomUtility {
        banners,
        name,
        body: unescaped_wildcards(strip_css_comments(&body).trim()).into(),
        position: None,
        tw_sort,
        role,
        implementation,
        plugin: false,
        origin: DefinitionOrigin::default(),
        excluded: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use lean_string::ToLeanString;

    use super::*;
    use crate::test_support::utility_definitions;

    #[test]
    fn parses_sort_metadata_without_adding_css_declarations() {
        for directive in ["@utility", "@stillwind-utility"] {
            let css = format_args!("{directive} space-x-* (tw-sort: row-gap) {{ margin:0; }}")
                .to_lean_string();
            let utilities = if directive == "@utility" {
                utility_definitions(&css)
            } else {
                parse_stillwind_utility_definitions(&css)
            };
            assert_eq!(utilities.len(), 1);
            assert_eq!(utilities[0].name, "space-x-*");
            assert_eq!(utilities[0].tw_sort.as_deref(), Some("row-gap"));
            assert_eq!(utilities[0].body.trim(), "margin:0;");
        }
        for header in [
            "",
            "x (tw-sort:)",
            "x (tw-sort: row-gap color)",
            "x (other: color)",
        ] {
            assert!(parse_utility_header(header).is_none());
        }
    }

    #[test]
    fn parses_implementation_with_other_header_descriptors() {
        for directive in ["@utility", "@stillwind-utility"] {
            let css = format!("{directive} icon (implementation, tw-sort: width) {{ width:1em; }}");
            let utilities = if directive == "@utility" {
                utility_definitions(&css)
            } else {
                parse_stillwind_utility_definitions(&css)
            };
            assert_eq!(utilities.len(), 1);
            assert!(utilities[0].implementation);
            assert_eq!(utilities[0].tw_sort.as_deref(), Some("width"));
        }
    }

    #[test]
    fn separates_stillwind_utilities_from_tailwind_style_utilities() {
        let css = "@utility user-* { color:red; }\
                       @stillwind-utility builtin-* { color:blue; }\
                       @variant user-state { &:hover { @slot; } }\
                       @stillwind-variant builtin-state { &:focus { @slot; } }";

        let user_utilities = utility_definitions(css);
        let stillwind_utilities = parse_stillwind_utility_definitions(css);
        assert_eq!(user_utilities.len(), 1);
        assert_eq!(user_utilities[0].name, "user-*");
        assert_eq!(user_utilities[0].position, None);
        assert_eq!(stillwind_utilities.len(), 1);
        assert_eq!(stillwind_utilities[0].name, "builtin-*");
        assert_eq!(
            stillwind_utilities[0].position,
            css.find("@stillwind-utility")
        );
    }

    #[test]
    fn default_values_define_the_name_without_a_value() {
        let utilities = utility_definitions(
            "@utility tabs-* { tab-size: --value(integer, --default(4)); top: --value(integer);\
             left: --modifier(integer); &:hover { width: --value([length], --default(calc(1px + 2px))); } }\
             @utility plain-* { top: --value(integer); left: --modifier(integer, --default(1)); }",
        );
        assert_eq!(
            utilities
                .iter()
                .map(|utility| utility.name.as_str())
                .collect::<Vec<_>>(),
            ["tabs-*", "tabs", "plain-*"]
        );
        let body = utilities[1]
            .body
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            body,
            "tab-size: 4; left: --modifier(integer); &:hover { width: calc(1px + 2px); }"
        );
    }

    #[test]
    fn preserves_explicit_color_modifier_bodies() {
        let utilities = utility_definitions(
            "@utility border { border-color:color-mix(in oklab,currentcolor --alpha(--modifier()),transparent); } @utility outline { outline-color:color-mix(in oklab,currentcolor --alpha(--modifier()),transparent); }",
        );

        assert_eq!(utilities.len(), 2);
        assert_eq!(utilities[0].name, "border");
        assert!(utilities[0].body.contains("border-color:color-mix"));
        assert_eq!(utilities[1].name, "outline");
        assert!(utilities[1].body.contains("outline-color:color-mix"));
    }

    #[test]
    fn preserves_repeated_mask_utility_definitions_in_source_order() {
        let utilities = utility_definitions(
            "@utility mask-x-from-* { --tw-mask-left-from-position:--value(--spacing-*); } @utility mask-x-from-* { --tw-mask-right-from-color:--value(--color-*); } @utility mask-x-from-* { --alpha(--modifier()); }",
        );

        assert_eq!(utilities.len(), 3);
        assert!(
            utilities
                .iter()
                .all(|utility| utility.name == "mask-x-from-*")
        );
        assert!(
            utilities[0]
                .body
                .contains("--tw-mask-left-from-position:--value(--spacing-*")
        );
        assert!(
            utilities[1]
                .body
                .contains("--tw-mask-right-from-color:--value(--color-*")
        );
        assert!(utilities[2].body.contains("--alpha(--modifier())"));
    }

    #[test]
    fn named_and_ordered_utilities_preserve_bodies_and_exclude_prefix_collisions() {
        let css = "@utility user { color:red; } @stillwind-utility builtin {color:blue;}";
        let users = utility_definitions(css);
        let stillwind = parse_stillwind_utility_definitions(css);
        assert_eq!(users[0].name, "user");
        assert_eq!(users[0].position, None);
        assert_eq!(stillwind[0].body, "color:blue;");
        assert_eq!(stillwind[0].position, css.find("@stillwind-utility"));
        assert_eq!(
            parse_stillwind_utility_definitions("@stillwind-utility-other x {x:y;}"),
            [] as [CustomUtility; 0]
        );
    }
}
