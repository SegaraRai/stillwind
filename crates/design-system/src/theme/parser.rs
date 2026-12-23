//! Parsing one supplied CSS buffer into a [`ThemeIndex`].
//!
//! This is the syntactic entry point used both for a single file
//! ([`crate::DesignSystemSnapshot::from_source`]) and for each source the loader
//! accepts. It reads declared semantics only: no package name, default theme, reset, or
//! package CSS is injected, so the definitions a snapshot ends up with are exactly the
//! ones the host supplied, expanded in authored import order.
//!
//! Because directives are found textually, the buffer is first checked for an
//! unterminated block, and the retained authored CSS is re-parsed by Lightning CSS so
//! that a syntax error surfaces as a typed [`CompileError`].

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use lean_string::{LeanStr, LeanString, ToLeanStr};
use lightningcss::stylesheet::{ParserOptions, StyleSheet};

use stillwind_css::{
    CssNodeKind, CssOutputTemplate, CssSyntaxErrorKind, MAX_VALUE_NESTING,
    extract_authored_properties, extract_named_blocks, extract_named_statements,
    parenthesis_nesting_overflow, parse_property_definitions, parse_structure, unterminated_block,
    validate_css_syntax_recovering,
};
use stillwind_diagnostics::{CompileDiagnostic, CompileError};
use stillwind_source::{CssSourceName, FileId, SourceFile, Span};

use super::banners::extract_stylesheet_banners;
use super::builder::ThemeBuilder;
use super::declarations::{
    ThemeValueMode, ThemeValueRole, extract_theme_declarations, has_reference_modifier,
    has_static_modifier,
};
use super::index::ThemeIndex;
use super::lowering::mask_build_time_syntax;
use crate::output::{parse_css_templates, parse_output_template, theme_blocks};
use crate::registry::{
    RegistryContext, RegistryStatements, mask_registry_blocks, parse_declaration_formats,
    parse_relationship_patterns, parse_utility_definitions, registration_positions,
};
use crate::skipped::SkippedRange;
use crate::{
    BrowserTargets, DefinitionOrigin, MarkerClasses, SkipReason, StillwindDefinitions,
    UtilityOrderMode,
};

/// Parses only host-supplied definitions and retains their authored output positions.
/// No package names, default theme, reset, or registry are injected here.
///
/// Directive text inside comments and strings is not a definition, and spans in the
/// returned template and tokens refer to `source`. The Stillwind definitions are taken
/// from the same buffer, so a caller that supplies no Stillwind definitions receives an
/// empty registry.
///
/// # Errors
///
/// Returns malformed CSS, unterminated blocks, values or blocks nested past the
/// supported depth, invalid output slots or contexts, conditional compile-time
/// definitions, or positions outside the source-coordinate limit. The error retains the
/// cause. Its primary label is the failing character for an unterminated block, a
/// nesting overflow, or a syntax error, and `source.full_span()` otherwise. Cause
/// offsets refer to this buffer.
pub fn parse_theme(
    source: &SourceFile,
    source_identity: &CssSourceName,
) -> Result<ThemeIndex, CompileError> {
    parse_theme_builder(source, source_identity, &[], &[]).map(ThemeBuilder::finish)
}

/// Collects declarations from `source` without preparing evaluation data. The loader
/// can map token and template spans before freezing the result.
///
/// `plugin_ranges` contains the byte ranges of `source` that answer `@plugin`
/// statements. The `@utility` definitions inside them become plugin definitions, as
/// [`crate::CustomUtility::plugin`] describes. `origins` contains the byte ranges of
/// `source` that come from supplied sources with their origins, as
/// [`crate::CustomUtility::origin`] describes. Other offsets have the default origin.
///
/// # Errors
///
/// Returns the same CSS and definition failures as [`parse_theme`].
pub(crate) fn parse_theme_builder(
    source: &SourceFile,
    source_identity: &CssSourceName,
    plugin_ranges: &[Range<usize>],
    origins: &[(Range<usize>, DefinitionOrigin)],
) -> Result<ThemeBuilder, CompileError> {
    validate_structure(source)?;
    parse_theme_contents(source, source_identity, plugin_ranges, origins)
        .map_err(|kind| CompileError::new(kind, source.full_span()))
}

/// Rejects block, nesting, and syntax failures with a label at the failing character.
///
/// # Errors
///
/// Returns an unterminated block, a value or block nested past [`MAX_VALUE_NESTING`],
/// or a CSS syntax error. The primary label covers the character at the cause offset,
/// or is empty at the end of `source`.
fn validate_structure(source: &SourceFile) -> Result<(), CompileError> {
    let located = |diagnostic, offset: usize| {
        let text = source.text();
        let end = text
            .get(offset..)
            .and_then(|rest| rest.chars().next())
            .map_or(offset, |character| offset + character.len_utf8());
        // Offsets come from scans of `text`, whose length fits the u32 source limit.
        let span = match (u32::try_from(offset), u32::try_from(end)) {
            (Ok(start), Ok(end)) => Span::new(source.id(), start, end),
            _ => source.full_span(),
        };
        CompileError::new(diagnostic, span)
    };
    if let Some(offset) = unterminated_block(source.text()) {
        return Err(located(
            CompileDiagnostic::UnterminatedCssBlock { offset },
            offset,
        ));
    }
    if let Some(offset) = parenthesis_nesting_overflow(source.text(), MAX_VALUE_NESTING) {
        return Err(located(
            CompileDiagnostic::CssNestingTooDeep {
                offset,
                limit: MAX_VALUE_NESTING,
            },
            offset,
        ));
    }
    validate_css_syntax_recovering(source.text()).map_err(|error| {
        let diagnostic = match error.kind {
            CssSyntaxErrorKind::NestingLimit => CompileDiagnostic::CssNestingTooDeep {
                offset: error.offset,
                limit: MAX_VALUE_NESTING,
            },
            _ => CompileDiagnostic::CssParse {
                detail: error.to_lean_str(),
            },
        };
        located(diagnostic, error.offset)
    })
}

/// Checks that a CSS parser accepts the authored `css`, in which build-time syntax may
/// stand where CSS does not allow it.
///
/// # Errors
///
/// Returns the first CSS syntax error outside the build-time syntax.
fn validate_authored_css(css: &str) -> Result<(), CompileDiagnostic> {
    let parse = |css: &str| {
        StyleSheet::parse(css, ParserOptions::default())
            .map(|_| ())
            .map_err(|error| CompileDiagnostic::CssParse {
                detail: error.to_lean_str(),
            })
    };
    // Most stylesheets are valid as written, so only a failure looks for the syntax.
    parse(css).or_else(|error| mask_build_time_syntax(css).map_or(Err(error), |css| parse(&css)))
}

/// Parses definitions and output positions from `source` without a reporting wrapper.
///
/// # Errors
///
/// Returns the definition and output-template failures documented by [`parse_theme`]
/// for a buffer that `validate_structure` accepted.
fn parse_theme_contents(
    source: &SourceFile,
    source_identity: &CssSourceName,
    plugin_ranges: &[Range<usize>],
    origins: &[(Range<usize>, DefinitionOrigin)],
) -> Result<ThemeBuilder, CompileDiagnostic> {
    let (banner_css, banners) = extract_stylesheet_banners(source.text())?;
    let mut theme = extract_theme_tokens(source.id(), source.text())?;
    theme.banners = banners;
    let mut skipped = Vec::new();
    let mut template = parse_output_template(&banner_css, &theme.tokens, &mut skipped)?;
    template.map_origins(|span| Some(Span::new(source.id(), span.start.0, span.end.0)));
    template.source_identity = source_identity.clone();
    theme.custom_css = (template.authored_css()).into();
    theme.output_template = template;
    theme.css_templates = parse_css_templates(&banner_css, &mut skipped)?;
    theme.dynamic_utilities = extract_dynamic_utilities(source.text(), &mut skipped);
    theme.important = extract_important(source.text());
    for template in theme.css_templates.values_mut() {
        template.map_origins(|span| Some(Span::new(source.id(), span.start.0, span.end.0)));
        template.source_identity = source_identity.clone();
    }
    let in_plugin = |offset: usize| plugin_ranges.iter().any(|range| range.contains(&offset));
    let origin_at = |offset: usize| {
        origins
            .iter()
            .find(|(range, _)| range.contains(&offset))
            .map_or_default(|(_, origin)| origin.clone())
    };
    // Stylesheet-wide metadata ignores the statements inside `@stillwind-registry`
    // blocks, so its parsers read a copy in which the blocks are blank.
    let masked = mask_registry_blocks(source.text());
    let definitions = masked.as_deref().unwrap_or(source.text());
    let statements = RegistryStatements::parse(source.text(), in_plugin, origin_at, &mut skipped);
    let defaults = statements.definitions(RegistryContext::Default);
    theme.registry = Arc::new(StillwindDefinitions::from_parts(
        source.text(),
        definitions,
        defaults.stillwind_utilities,
        defaults.stillwind_variants,
    ));
    theme.registry_statements = statements;
    validate_authored_css(&theme.custom_css)?;
    // The output template and the theme blocks read the same text, so a statement can
    // be recorded twice.
    skipped.sort_by_key(|(range, _)| (range.start, range.end));
    skipped.dedup();
    theme.skipped = skipped;
    let mut plugin_positions = BTreeMap::<LeanStr, usize>::new();
    let mut utility_names = BTreeSet::new();
    for (offset, utility) in parse_utility_definitions(source.text()) {
        utility_names.insert(utility.name.clone());
        if in_plugin(offset) {
            plugin_positions
                .entry(utility.name)
                .and_modify(|position| *position = (*position).min(offset))
                .or_insert(offset);
        }
    }
    // Plugin statements register first, so the variants of `@plugin` answers precede
    // the stylesheet's. Variant lookup takes the last definition of a name, so an
    // authored `@custom-variant` replaces a plugin's variant wherever the `@plugin`
    // statement stands, as in Tailwind.
    theme.utilities = defaults.utilities;
    theme.variants = defaults.variants;
    theme.arbitrary_property_rules = defaults.arbitrary_properties;
    theme.properties = parse_property_definitions(definitions);
    // `theme.registry` reads the marker statements of the same text.
    theme.markers = MarkerClasses::selected_by(
        theme.utilities.iter().map(|utility| &**utility),
        theme.variants.iter().map(|variant| &**variant),
    );
    theme.declaration_formats = parse_declaration_formats(source.text());
    theme.relationship_patterns = parse_relationship_patterns(source.text());
    theme.authored_properties = extract_authored_properties(source.text());
    if !theme.authored_properties.is_empty() {
        // Rules inside definitions are not part of the document.
        theme.document_properties = extract_authored_properties(&theme.custom_css);
    }
    theme.variant_positions = registration_positions(
        source.text(),
        &["@stillwind-variant", "@custom-variant", "@variant"],
    );
    theme.utility_positions =
        registration_positions(source.text(), &["@stillwind-utility", "@utility"]);
    // A plugin supplies defaults that Stillwind definitions and the stylesheet can
    // override, so its utilities take positions before every other utility. Offsets
    // stay below the length of the text, which therefore separates the two groups.
    if !plugin_positions.is_empty() {
        theme.utility_position_base = source.text().len();
        for (name, position) in &mut theme.utility_positions {
            *position = plugin_positions
                .get(name)
                .copied()
                .unwrap_or_else(|| position.saturating_add(theme.utility_position_base));
        }
    }
    // A `--default()` value also defines the name without a value, such as `tabs` for
    // `tabs-*`. No header contains that name, so it takes the position of the wildcard.
    for name in utility_names {
        if !theme.utility_positions.contains_key(&name)
            && let Some(position) = theme
                .utility_positions
                .get(format_args!("{name}-*").to_lean_str().as_str())
                .copied()
        {
            theme.utility_positions.insert(name, position);
        }
    }

    Ok(theme)
}

/// A utility family that a host plugin defines on demand, declared by
/// `@stillwind-dynamic <prefix>*;` for named candidates such as `icon-mdi--close`, and
/// by `@stillwind-dynamic <prefix>[*];` for bracket candidates such as
/// `icon-[mdi--close]`.
///
/// A family that accepts both forms resolves a bracket candidate like its named
/// spelling, so both spellings share one definition. A family that accepts only the
/// bracket form leaves named candidates to other definitions, and the plugin defines
/// each bracket candidate under its bracket name, such as `@utility icon-[mdi--close]`.
///
/// The Tailwind plugin adapter declares its families with `@stillwind-plugin-family
/// utility <root>;` and `@stillwind-plugin-family variant <root>;`. Their prefix is the
/// root without a trailing `-`, and they accept both forms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DynamicFamily {
    /// Registration protocol and whether the host resolves utilities or variants.
    pub kind: DynamicFamilyKind,
    /// Nonempty name prefix without whitespace, `*`, `[`, or `]`, such as `icon-`.
    pub prefix: LeanStr,
    /// Whether named candidates belong to the family.
    pub named: bool,
    /// Whether bracket candidates belong to the family.
    pub bracket: bool,
}

/// The `important` setting of a Tailwind plugin configuration, declared by
/// `@stillwind-plugin-important;` for `true` and by `@stillwind-plugin-important
/// <selector>;` for a selector. It applies to the class utilities that the compiler
/// generates, including Stillwind definitions, and not to `@apply`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UtilityImportance {
    /// Every declaration of a class utility is `!important`.
    Declarations,
    /// Each class utility rule is nested in a rule with this selector, so `#app`
    /// selects `.x` as `#app .x`. The text is trimmed and nonempty.
    Selector(LeanStr),
}

/// Reads the last `@stillwind-plugin-important` statement, because a later Tailwind
/// configuration replaces the `important` setting of an earlier one.
fn extract_important(css: &str) -> Option<UtilityImportance> {
    extract_named_statements(css, "@stillwind-plugin-important")
        .pop()
        .map(|(_, header)| {
            let selector = header.trim();
            if selector.is_empty() {
                UtilityImportance::Declarations
            } else {
                UtilityImportance::Selector(selector.to_lean_str())
            }
        })
}

/// Host protocols for dynamically registered candidates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DynamicFamilyKind {
    /// Native plugin utility names, normalized according to the family's accepted
    /// forms.
    Native,
    /// Tailwind utility keys with negative values and modifiers retained.
    Utility,
    /// Tailwind variant names with values and modifiers retained.
    Variant,
}

/// Extracts the families of `@stillwind-dynamic` statements in the order of their first
/// statements, followed by one family for each `@stillwind-plugin-family` statement.
/// `@stillwind-dynamic` statements with the same prefix merge into one family.
///
/// Pushes a [`SkipReason::DirectiveForm`] range to `skipped` and leaves the statement
/// out for a `@stillwind-dynamic` block, for a `@stillwind-dynamic` header that is not
/// one name ending in `*` or `[*]` after a nonempty prefix, and for a
/// `@stillwind-plugin-family` header that is not `utility` or `variant` followed by
/// one root.
fn extract_dynamic_utilities(css: &str, skipped: &mut Vec<SkippedRange>) -> Vec<DynamicFamily> {
    let invalid = |offset: usize, directive: &str| {
        (
            offset..offset + 1 + directive.len(),
            SkipReason::DirectiveForm {
                directive: directive.into(),
            },
        )
    };
    for (offset, _, _) in extract_named_blocks(css, DYNAMIC) {
        skipped.push(invalid(offset, "stillwind-dynamic"));
    }
    let mut families: Vec<DynamicFamily> = Vec::new();
    for (offset, header) in extract_named_statements(css, DYNAMIC) {
        let Some((prefix, bracket)) = header
            .strip_suffix("[*]")
            .map(|prefix| (prefix, true))
            .or_else(|| header.strip_suffix('*').map(|prefix| (prefix, false)))
            .filter(|(prefix, _)| {
                !prefix.is_empty()
                    && !prefix.contains(|character: char| {
                        character.is_whitespace() || matches!(character, '*' | '[' | ']')
                    })
            })
        else {
            skipped.push(invalid(offset, "stillwind-dynamic"));
            continue;
        };
        let index = families
            .iter()
            .position(|family| family.prefix == prefix)
            .unwrap_or_else(|| {
                families.push(DynamicFamily {
                    kind: DynamicFamilyKind::Native,
                    prefix: prefix.to_lean_str(),
                    named: false,
                    bracket: false,
                });
                families.len() - 1
            });
        if bracket {
            families[index].bracket = true;
        } else {
            families[index].named = true;
        }
    }
    for (offset, header) in extract_named_statements(css, "@stillwind-plugin-family") {
        let words = header.split_whitespace().collect::<Vec<_>>();
        let kind = match words.first().copied() {
            Some("utility") => DynamicFamilyKind::Utility,
            Some("variant") => DynamicFamilyKind::Variant,
            _ => {
                skipped.push(invalid(offset, "stillwind-plugin-family"));
                continue;
            }
        };
        let Some(prefix) = words.get(1).filter(|_| words.len() == 2) else {
            skipped.push(invalid(offset, "stillwind-plugin-family"));
            continue;
        };
        families.push(DynamicFamily {
            kind,
            prefix: (*prefix).into(),
            named: true,
            bracket: true,
        });
    }
    families
}

/// At-rule that declares a utility family defined on demand by a host plugin.
const DYNAMIC: &str = "@stillwind-dynamic";

/// Extracts the top-level `@keyframes` rules of a `@theme` body, in authored order.
///
/// Keyframes cannot be represented as custom properties, so they are copied textually
/// and emitted with the theme layer. An unterminated keyframes block ends the scan
/// rather than being emitted partially.
pub(crate) fn extract_keyframes_blocks(css: &str) -> LeanString {
    let mut output = LeanString::new();
    for node in parse_structure(css) {
        if let CssNodeKind::AtRule {
            name,
            block: Some(block),
            ..
        } = node.kind
            && name == "keyframes"
            && block.close.is_some()
        {
            output.push_str(&css[node.range]);
        }
    }
    output
}

/// Converts a byte offset to the 32-bit source coordinate space.
///
/// # Errors
///
/// Returns an invalid-offset error when the value does not fit, so no caller can
/// truncate a span silently.
pub(crate) fn offset(value: usize) -> Result<u32, CompileDiagnostic> {
    u32::try_from(value).map_err(|_| CompileDiagnostic::CssOffsetTooLarge { offset: value })
}

/// Collects the tokens of every `@theme` block, applying each block's mode to the
/// declarations it contains.
///
/// Only tokens are filled in; the remaining builder fields are defaults, because
/// they depend on the whole buffer and are assembled by [`parse_theme`].
///
/// # Errors
///
/// Returns a block or offset error, or an unterminated `@theme` block error.
fn extract_theme_tokens(file: FileId, css: &str) -> Result<ThemeBuilder, CompileDiagnostic> {
    let mut tokens = Vec::new();
    for (range, modifier, precedence) in theme_blocks(css)? {
        let mode = ThemeValueMode::parse(&modifier);
        let mut declarations =
            extract_theme_declarations(file, &css[range.clone()], range.start, mode)?;
        for token in &mut declarations {
            token.precedence = precedence;
            token.role = ThemeValueRole::parse(&modifier);
            token.reference = has_reference_modifier(&modifier);
            token.always_declared = has_static_modifier(&modifier);
        }
        tokens.extend(declarations);
    }
    Ok(ThemeBuilder {
        banners: Vec::new(),
        variant_positions: BTreeMap::new(),
        utility_positions: BTreeMap::new(),
        utility_position_base: 0,
        output_template: CssOutputTemplate::default(),
        css_templates: BTreeMap::new(),
        dynamic_utilities: Vec::new(),
        important: None,
        registry: Arc::default(),
        tokens,
        custom_css: (LeanString::new()).into(),
        utilities: Vec::new(),
        registry_statements: RegistryStatements::default(),
        skipped: Vec::new(),
        arbitrary_property_rules: Vec::new(),
        variants: Vec::new(),
        properties: Vec::new(),
        markers: MarkerClasses::default(),
        declaration_formats: BTreeMap::new(),
        relationship_patterns: BTreeSet::new(),
        authored_properties: Vec::new(),
        document_properties: Vec::new(),
        utility_order: UtilityOrderMode::default(),
        target: BrowserTargets::default(),
    })
}

#[cfg(test)]
mod tests {
    use stillwind_css::strip_css_comments;
    use stillwind_test_support::PACKAGE_CSS;

    use super::*;
    use crate::ThemeValuePrecedence;

    #[test]
    fn resolved_css_uses_only_supplied_definitions_and_ignores_directive_text() {
        let source = SourceFile::new(FileId(1), None, None, std::format!("{PACKAGE_CSS}\n/* @theme {{ --fake: red; }} */ .x{{content:'@theme';}} @theme {{ --color-local: blue; }} @stillwind-slot utilities;")).unwrap();
        let theme = parse_theme(&source, &CssSourceName::from("test.css")).unwrap();
        assert_eq!(theme.values().len(), 1);
        assert_eq!(theme.values()[0].name.value, "--color-local");
        assert!(
            theme
                .registry()
                .utilities()
                .iter()
                .any(|utility| utility.name == "flex")
        );
        assert!(theme.custom_css().contains("content:'@theme'"));
        assert!(
            !strip_css_comments(theme.custom_css()).contains("@stillwind"),
            "{}",
            theme.custom_css()
        );
    }

    #[test]
    fn dynamic_families_merge_their_forms_and_normalize_only_shared_brackets() {
        let source = SourceFile::new(
            FileId(1),
            None,
            None,
            "@stillwind-dynamic icon-*; @stillwind-dynamic i-[*]; @stillwind-dynamic icon-[*]; @stillwind-dynamic icon-*; @stillwind-slot utilities;",
        )
        .unwrap();
        let theme = parse_theme(&source, &CssSourceName::from("test.css")).unwrap();
        let family = |prefix: &str, named, bracket| DynamicFamily {
            kind: DynamicFamilyKind::Native,
            prefix: prefix.into(),
            named,
            bracket,
        };
        assert_eq!(
            theme.dynamic_utilities(),
            [family("icon-", true, true), family("i-", false, true)]
        );
        assert!(!theme.custom_css().contains("@stillwind-dynamic"));
        assert_eq!(
            theme.dynamic_named_utility("icon-[mdi--close]").as_deref(),
            Some("icon-mdi--close")
        );
        assert_eq!(
            theme.dynamic_family("i-[mdi--close]"),
            Some((&family("i-", false, true), true))
        );
        for name in [
            "i-[mdi--close]",
            "icon-mdi--close",
            "icon-[]",
            "icon-[url:x]",
            "icon-[a_b c]",
            "other-[mdi--close]",
        ] {
            assert_eq!(theme.dynamic_named_utility(name), None, "{name}");
        }
        for name in ["i-mdi--close", "i-", "icon-", "i-[]"] {
            assert_eq!(theme.dynamic_family(name), None, "{name}");
        }
    }

    #[test]
    fn token_precedence_outranks_source_order() {
        let value = |css: &str| {
            let source = SourceFile::new(FileId(1), None, None, css).unwrap();
            parse_theme(&source, &CssSourceName::from("test.css"))
                .unwrap()
                .token("color", "brand")
                .map(|token| token.value.value.to_string())
        };
        assert_eq!(
            value("@theme { --color-brand: red; } @theme default { --color-brand: blue; }"),
            Some("red".into())
        );
        assert_eq!(
            value(
                "@theme default { --color-brand: blue; } @stillwind-plugin-theme { --color-brand: green; }"
            ),
            Some("green".into())
        );
        assert_eq!(
            value(
                "@theme { --color-brand: red; } @stillwind-plugin-theme { --color-brand: green; }"
            ),
            Some("red".into())
        );
        let source = SourceFile::new(
            FileId(1),
            None,
            None,
            "@theme default { --color-brand: blue; }              @stillwind-plugin-theme inline { --color-brand: var(--color-brand); }",
        )
        .unwrap();
        let theme = parse_theme(&source, &CssSourceName::from("test.css")).unwrap();
        let token = theme.token("color", "brand").unwrap();
        assert_eq!(token.value.value, "var(--color-brand)");
        assert_eq!(token.mode, ThemeValueMode::Inline);
        assert_eq!(token.precedence, ThemeValuePrecedence::Plugin);
        // A reset removes definitions of its own and lower precedence only.
        assert_eq!(
            value("@theme { --color-brand: red; } @theme default { --color-*: initial; }"),
            Some("red".into())
        );
        assert_eq!(
            value("@theme default { --color-brand: blue; } @theme { --color-*: initial; }"),
            None
        );
    }

    #[test]
    fn malformed_dynamic_directives_are_rejected() {
        for css in [
            "@stillwind-dynamic icon-;",
            "@stillwind-dynamic *;",
            "@stillwind-dynamic [*];",
            "@stillwind-dynamic icon-[x*];",
            "@stillwind-dynamic icon- *;",
            "@stillwind-dynamic icon-* { }",
        ] {
            let source = SourceFile::new(FileId(1), None, None, css).unwrap();
            let builder =
                parse_theme_builder(&source, &CssSourceName::from("test.css"), &[], &[]).unwrap();
            assert!(builder.dynamic_utilities.is_empty(), "{css}");
            assert!(
                matches!(
                    builder.skipped.as_slice(),
                    [(_, SkipReason::DirectiveForm { .. })]
                ),
                "{css}: {:?}",
                builder.skipped
            );
        }
    }

    #[test]
    fn keyframes_extraction_keeps_nested_blocks_and_ignores_other_rules() {
        assert_eq!(
            extract_keyframes_blocks("a{}@keyframes spin {from{x:1}to{x:2}}b{}"),
            "@keyframes spin {from{x:1}to{x:2}}"
        );
        assert_eq!(extract_keyframes_blocks("@keyframes broken {"), "");
    }
}

#[cfg(test)]
mod panic_regressions {
    use lean_string::ToLeanString;

    use super::*;

    #[test]
    fn unclosed_definition_blocks_return_errors() {
        for directive in ["@utility x", "@custom-variant x", "@stillwind-variant x"] {
            for body in ["", " color:red;", " &:hover {color:red;}"] {
                let css = format_args!("{directive} {{{body}").to_lean_string();
                let source = SourceFile::new(FileId(1), None, None, css.as_str()).unwrap();
                for result in [
                    parse_theme(&source, &CssSourceName::from("test.css")),
                    parse_theme(&source, &CssSourceName::from("test.css")),
                ] {
                    assert!(
                        matches!(result, Err(CompileError { diagnostic: CompileDiagnostic::UnterminatedCssBlock { offset }, .. })
                        if offset == directive.len() + 1),
                        "{css}: {result:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn closed_blocks_with_braces_in_comments_and_strings_are_accepted() {
        let source = SourceFile::new(
            FileId(1),
            None,
            None,
            r#"/* { */ .x { content: "{"; /* } */ &:hover { content: "}"; } }"#,
        )
        .unwrap();
        assert!(parse_theme(&source, &CssSourceName::from("test.css")).is_ok());
        assert!(parse_theme(&source, &CssSourceName::from("test.css")).is_ok());
        let source = SourceFile::new(
            FileId(1),
            None,
            None,
            "@utility x { color:red; &:hover { color:blue; } }",
        )
        .unwrap();
        assert_eq!(
            parse_theme(&source, &CssSourceName::from("test.css"))
                .unwrap()
                .utilities()
                .len(),
            1
        );
    }

    #[test]
    fn nested_values_and_groups_past_the_limit_return_errors() {
        let levels = MAX_VALUE_NESTING + 1;
        let css = format_args!(
            "@theme {{ --x: calc({}1{}); }}",
            "(".repeat(levels),
            ")".repeat(levels)
        )
        .to_lean_string();
        let source = SourceFile::new(FileId(1), None, None, css.as_str()).unwrap();
        assert!(
            matches!(
                parse_theme(&source, &CssSourceName::from("test.css")),
                Err(CompileError {
                    diagnostic: CompileDiagnostic::CssNestingTooDeep { .. },
                    ..
                })
            ),
            "{css}"
        );

        let depth = 200;
        let mut css = LeanString::from("@theme { --x: red; }");
        css.push_str(&"@layer x {".repeat(depth));
        css.push_str(&"}".repeat(depth));
        let source = SourceFile::new(FileId(1), None, None, css.as_str()).unwrap();
        assert!(
            matches!(
                parse_theme(&source, &CssSourceName::from("test.css")),
                Err(CompileError {
                    diagnostic: CompileDiagnostic::CssNestingTooDeep { .. },
                    ..
                })
            ),
            "{css}"
        );
    }
}
