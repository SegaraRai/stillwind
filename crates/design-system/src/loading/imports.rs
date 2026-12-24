//! Lexical discovery of `@import` and `@plugin` statements and the conditional wrappers
//! of imports.
//!
//! Only the authored spelling is interpreted here: which name a specifier denotes
//! belongs to the host. Tokenization skips comments, strings, and nested blocks, and
//! decodes CSS escapes, so `"@import 'x';"` inside a string or a prelude is not a
//! dependency.
//!
//! Classless CSS import modifiers are normalized into the wrapper at-rule text that
//! expansion emits: `layer(...)`, `supports(...)`, and a trailing media query, in that
//! order. Tailwind's modifiers that change how the imported file is interpreted
//! (`theme`, `prefix`, `source`, `reference`, `important`) and its top-level `@config`,
//! `@source`, and `@reference` statements are skipped and recorded as
//! [`IgnoredTailwindFeature`]s, which stylesheet lint reports. An `@import` or
//! `@plugin` statement with an invalid specifier, options, or modifiers is removed from
//! the expansion and recorded as a skipped statement. So is a definition, a Tailwind
//! configuration statement, or a `@layer` statement inside a style rule. The same
//! statements outside style rules mark the buffer as one that an `@import` inside a
//! style rule cannot inline.

use std::ops::Range;

use cssparser::{ParseError, Parser, Token};
use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{ParsedDeclaration, parse_declaration_list};
use stillwind_diagnostics::CompileDiagnostic;

use crate::SkipReason;
use crate::output::MAX_BLOCK_NESTING;
use crate::skipped::SkippedRange;

/// One authored import: its byte range in the buffer, its decoded specifier, and the
/// wrappers derived from its modifiers.
#[derive(Clone, Debug)]
pub(super) struct Import {
    /// Byte offset where the statement starts in the buffer: the first byte of
    /// the token run that ends at the `@import`, so whitespace and comments
    /// before the keyword are included in the replaced range.
    pub(super) start: usize,
    /// Byte offset just past the statement, including the semicolon.
    pub(super) end: usize,
    /// Decoded specifier text, which the host resolves.
    pub(super) specifier: LeanStr,
    /// Wrapper at-rule preludes without braces, outermost first; expansion
    /// nests them in this order, and an empty vector means no condition.
    pub(super) wrappers: Vec<LeanStr>,
    /// Plugin options when the statement is `@plugin`, or `None` for `@import`.
    pub(super) plugin: Option<Vec<ParsedDeclaration>>,
    /// Whether a style rule encloses the statement, directly or through groups.
    pub(super) in_rule: bool,
}

/// A top-level `@import` of a URL that only the browser loads, such as
/// `https://fonts.example/inter.css`.
#[derive(Clone, Debug)]
pub(super) struct ExternalImport {
    /// Byte range of the statement in the buffer, including the semicolon.
    pub(super) range: Range<usize>,
    /// Decoded URL.
    pub(super) url: LeanStr,
    /// The complete statement with only the modifiers that CSS defines.
    pub(super) statement: LeanString,
    /// Name of the cascade layer in the statement, if it has one.
    pub(super) layer: Option<LeanStr>,
}

/// A Tailwind feature in a stylesheet that the loader ignores.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IgnoredTailwindFeature {
    /// Byte range of the statement, including its semicolon, or of the import modifier
    /// or `@theme` option, including its arguments.
    pub range: Range<usize>,
    /// What the range contains.
    pub kind: IgnoredTailwindFeatureKind,
}

/// Kind of an [`IgnoredTailwindFeature`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IgnoredTailwindFeatureKind {
    /// A top-level `@config` statement. Expansion removes it.
    Config,
    /// A top-level `@source` statement. Expansion removes it.
    Source,
    /// A top-level `@reference` statement. Expansion removes it without loading the
    /// file.
    Reference,
    /// An import modifier that changes how Tailwind interprets the imported file. The
    /// import is loaded without it.
    ImportModifier(
        /// Modifier name in lowercase: `important`, `prefix`, `reference`, `source`, or
        /// `theme`.
        LeanStr,
    ),
    /// A `prefix()` option of an `@theme` block. The block is loaded without it.
    ThemePrefix,
}

/// Lists the Tailwind features of one buffer that the loader ignores, in source order.
///
/// Returns an empty list when the loader rejects the top-level CSS of `css`, because
/// the load then fails with that error.
#[must_use]
pub fn ignored_tailwind_features(css: &str) -> Vec<IgnoredTailwindFeature> {
    scan(css).map_or_default(|scan| scan.ignored)
}

/// The dependencies of one buffer and the Tailwind features that loading ignores.
#[derive(Debug, Default)]
pub(super) struct Scan {
    /// `@import` and `@plugin` statements in source order.
    pub(super) imports: Vec<Import>,
    /// Imports that stay in the output, in source order. They are not in `imports`.
    pub(super) external: Vec<ExternalImport>,
    /// Ignored features in source order.
    pub(super) ignored: Vec<IgnoredTailwindFeature>,
    /// Invalid `@import` and `@plugin` statements and the statements ignored inside
    /// style rules, in source order, each with its whole statement range.
    pub(super) skipped: Vec<SkippedRange>,
    /// Lowercase name without `@` of the first statement outside style rules that only
    /// the top level of a stylesheet or a group accepts, such as `theme` or a `layer`
    /// order statement. `None` means that an `@import` inside a style rule may inline
    /// the buffer.
    pub(super) top_level_only: Option<LeanStr>,
}

impl Scan {
    /// Returns the byte ranges that expansion removes, in source order: the top-level
    /// `@config`, `@source`, and `@reference` statements and the skipped statements.
    pub(super) fn removed(&self) -> Vec<Range<usize>> {
        let mut removed = self
            .ignored
            .iter()
            .filter(|feature| {
                matches!(
                    feature.kind,
                    IgnoredTailwindFeatureKind::Config
                        | IgnoredTailwindFeatureKind::Source
                        | IgnoredTailwindFeatureKind::Reference
                )
            })
            .map(|feature| feature.range.clone())
            .chain(self.skipped.iter().map(|(range, _)| range.clone()))
            .collect::<Vec<_>>();
        removed.sort_by_key(|range| range.start);
        removed
    }
}

/// Finds every authored `@import` statement and the top-level `@plugin`, `@config`,
/// `@source`, and `@reference` statements of one buffer, in source order.
///
/// An `@import` is also found inside a style rule or a `@layer`, `@supports`, `@media`,
/// `@container`, `@scope`, or `@starting-style` block, at any depth, so expansion
/// inlines the imported file in place. Other at-rule blocks, such as `@theme` and
/// `@keyframes`, and function arguments are consumed as units, so an `@import` inside
/// them is body text, not a dependency. Unparsable top-level CSS ends the scan with the
/// statements found so far.
///
/// # Errors
///
/// Returns [`CompileDiagnostic::InvalidCssBlock`] for an unbalanced block, and the
/// errors of [`theme_prelude`] and [`plugin`]. An invalid import target or import
/// modifier does not fail the scan; it is recorded in [`Scan::skipped`]. Offsets refer
/// to `css`. This layer does not attach source labels or names.
pub(super) fn scan(css: &str) -> Result<Scan, CompileDiagnostic> {
    let mut parser = Parser::new(css);
    let mut scan = Scan::default();
    scan_block(
        &mut parser,
        Level {
            depth: 0,
            rule: false,
        },
        &mut scan,
    )?;
    Ok(scan)
}

/// Where a block level is in the buffer.
#[derive(Clone, Copy)]
struct Level {
    /// 0 for the top level of the buffer.
    depth: usize,
    /// Whether a style rule encloses the level, directly or through groups.
    rule: bool,
}

/// What the statement read so far is, judged by its first token.
#[derive(Clone, Copy)]
enum Statement {
    /// A style rule, whose block may contain imports.
    Rule,
    /// A grouping at-rule other than `@layer`, whose block may contain imports.
    Group,
    /// A `@layer` rule: a group with a block, or an order statement without one.
    Layer,
    /// Another at-rule, whose block is consumed as a unit.
    Opaque,
}

/// Scans the statements of one block level into `scan`, and recurses into the blocks
/// that may contain an `@import`.
///
/// Only the top level reads `@plugin`, `@config`, `@source`, `@reference`, and `@theme`
/// statements. Inside a style rule, the statements that [`ignored_in_rule`] names and
/// `@layer` order statements are recorded in [`Scan::skipped`] with their whole range.
/// Blocks below [`MAX_BLOCK_NESTING`] are consumed as units, because loading rejects
/// that input later.
///
/// # Errors
///
/// Returns the errors of [`scan`].
fn scan_block(
    parser: &mut Parser<'_>,
    level: Level,
    scan: &mut Scan,
) -> Result<(), CompileDiagnostic> {
    // The start offset and kind of the current statement, or `None` before its first
    // token.
    let mut statement: Option<(usize, Statement)> = None;
    loop {
        let start = parser.position().byte_index();
        let Ok(token) = parser.next_including_whitespace_and_comments() else {
            break;
        };
        match token {
            Token::WhiteSpace(_) | Token::Comment(_) => {}
            Token::Semicolon => {
                if let Some((begin, Statement::Layer)) = statement {
                    let range = begin..parser.position().byte_index();
                    top_level_statement("layer", range, level, scan);
                }
                statement = None;
            }
            Token::CloseCurlyBracket => {
                statement = None;
            }
            Token::CurlyBracketBlock => {
                let child = match statement.map_or(Statement::Rule, |(_, kind)| kind) {
                    Statement::Rule => Some(true),
                    Statement::Group | Statement::Layer => Some(level.rule),
                    Statement::Opaque => None,
                }
                .filter(|_| level.depth < MAX_BLOCK_NESTING)
                .map(|rule| Level {
                    depth: level.depth + 1,
                    rule,
                });
                statement = None;
                let mut result = Ok(());
                parser
                    .parse_nested_block(|block| {
                        if let Some(child) = child {
                            result = scan_block(block, child, scan);
                        }
                        while block.next_including_whitespace_and_comments().is_ok() {}
                        Ok::<_, ParseError<()>>(())
                    })
                    .map_err(|_| CompileDiagnostic::InvalidCssBlock { offset: start })?;
                result?;
            }
            Token::ParenthesisBlock | Token::SquareBracketBlock | Token::Function(_) => {
                statement.get_or_insert((start, Statement::Rule));
                parser
                    .parse_nested_block(|nested| {
                        while nested.next_including_whitespace_and_comments().is_ok() {}
                        Ok::<_, ParseError<()>>(())
                    })
                    .map_err(|_| CompileDiagnostic::InvalidCssBlock { offset: start })?;
            }
            Token::AtKeyword(name) if statement.is_none() => {
                let name = name.to_ascii_lowercase().to_lean_string();
                if !at_rule(parser, start, &name, level, scan)? {
                    let kind = if name == "layer" {
                        Statement::Layer
                    } else if is_group(&name) {
                        Statement::Group
                    } else {
                        Statement::Opaque
                    };
                    statement = Some((start, kind));
                }
            }
            _ => {
                statement.get_or_insert((start, Statement::Rule));
            }
        }
    }
    Ok(())
}

/// Reads the at-rule that starts a statement, after its keyword `name` in lowercase, at
/// offset `start`.
///
/// Returns whether the whole statement was consumed: an `@import`, a statement that
/// [`ignored_in_rule`] names inside a style rule, or a top-level `@plugin`, `@config`,
/// `@source`, `@reference`, or `@theme` statement. Otherwise, the parser stays after the
/// keyword.
///
/// # Errors
///
/// Returns the errors of [`scan`].
fn at_rule(
    parser: &mut Parser<'_>,
    start: usize,
    name: &str,
    level: Level,
    scan: &mut Scan,
) -> Result<bool, CompileDiagnostic> {
    if name == "import" {
        import(parser, start, level, scan);
        return Ok(true);
    }
    if level.rule && ignored_in_rule(name) {
        skip_at_rule(parser, start)?;
        top_level_statement(name, start..parser.position().byte_index(), level, scan);
        return Ok(true);
    }
    if !level.rule && (ignored_in_rule(name) || matches!(name, "stillwind-slot" | "variant")) {
        scan.top_level_only.get_or_insert_with(|| name.into());
    }
    if level.depth > 0 {
        return Ok(false);
    }
    if let Some(kind) = ignored_statement(name) {
        // A block, which these statements never have, ends the statement as well,
        // so the removed range cannot swallow the rules after it.
        while let Ok(token) = parser.next_including_whitespace_and_comments() {
            if matches!(token, Token::Semicolon | Token::CurlyBracketBlock) {
                break;
            }
        }
        scan.ignored.push(IgnoredTailwindFeature {
            range: start..parser.position().byte_index(),
            kind,
        });
    } else if name == "theme" {
        theme_prelude(parser, start, &mut scan.ignored)?;
    } else if name == "plugin" {
        match plugin(parser, start)? {
            Ok(import) => {
                scan.imports.push(import);
            }
            Err(reason) => {
                scan.skipped
                    .push((start..parser.position().byte_index(), reason));
            }
        }
    } else {
        return Ok(false);
    }
    Ok(true)
}

/// Records a statement, at `range`, that only the top level of a stylesheet or a group
/// accepts: skipped inside a style rule, or else as [`Scan::top_level_only`].
fn top_level_statement(name: &str, range: Range<usize>, level: Level, scan: &mut Scan) {
    if level.rule {
        scan.skipped.push((
            range,
            SkipReason::DefinitionInStyleRule {
                directive: name.into(),
            },
        ));
    } else {
        scan.top_level_only.get_or_insert_with(|| name.into());
    }
}

/// Whether loading ignores an at-rule named `name`, in lowercase, inside a style rule:
/// a definition or a Tailwind configuration statement. `@variant`, `@apply`,
/// `@stillwind-slot`, and `@stillwind-require-properties` have meanings inside a style
/// rule and are not named.
fn ignored_in_rule(name: &str) -> bool {
    (name.starts_with("stillwind-")
        && !matches!(name, "stillwind-slot" | "stillwind-require-properties"))
        || matches!(
            name,
            "theme"
                | "utility"
                | "custom-variant"
                | "tailwind"
                | "plugin"
                | "config"
                | "source"
                | "reference"
        )
}

/// Whether an at-rule named `name`, in lowercase, groups rules, so an `@import` in its
/// block is inlined there. `@layer` is handled separately because of its statement form.
pub(super) fn is_group(name: &str) -> bool {
    matches!(
        name,
        "supports" | "media" | "container" | "scope" | "starting-style"
    )
}

/// Reads the rest of an `@import` statement after its keyword into `scan`. `start` is
/// the offset of the keyword, and `level` tells which blocks enclose it. An invalid
/// specifier or invalid modifiers record the statement in [`Scan::skipped`]. An external URL
/// at the top level is recorded in [`Scan::external`]. In a block, where browsers ignore
/// `@import`, the host answers it as unresolved.
fn import(parser: &mut Parser<'_>, start: usize, level: Level, scan: &mut Scan) {
    // A failed parse is rewound, so a misplaced `;` still ends this statement.
    let specifier = parser
        .try_parse(|parser| {
            parser
                .expect_url_or_string()
                .map(|specifier| specifier.to_lean_string())
        })
        .map_err(|error| SkipReason::ImportSpecifier {
            detail: error.kind.to_lean_str(),
        });
    let tail_start = parser.position();
    skip_statement(parser);
    let tail = parser.slice(tail_start..parser.position());
    let end = parser.position().byte_index();
    let import = specifier.and_then(|specifier| {
        Ok(Import {
            start,
            end,
            specifier: specifier.into(),
            wrappers: import_wrappers(
                tail.strip_suffix(';').unwrap_or(tail),
                tail_start.byte_index(),
                &mut scan.ignored,
            )?,
            plugin: None,
            in_rule: level.rule,
        })
    });
    match import {
        Ok(import) if level.depth == 0 && is_external(&import.specifier) => {
            scan.external.push(ExternalImport {
                range: start..end,
                statement: import_statement(&import.specifier, &import.wrappers),
                layer: layer_name(&import.wrappers),
                url: import.specifier,
            });
        }
        Ok(import) => {
            scan.imports.push(import);
        }
        Err(reason) => {
            scan.skipped.push((start..end, reason));
        }
    }
}

/// Whether `specifier` is a URL with a host or a `data:` URL, which a browser loads.
fn is_external(specifier: &str) -> bool {
    let starts = |prefix: &str| {
        specifier
            .get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    };
    ["http://", "https://", "//", "data:"]
        .into_iter()
        .any(starts)
}

/// Returns the name of the cascade layer that `wrappers` start with, or `None` without a
/// layer and for an anonymous one.
pub(super) fn layer_name(wrappers: &[LeanStr]) -> Option<LeanStr> {
    wrappers
        .first()?
        .strip_prefix("@layer ")
        .map(|name| name.trim().into())
}

/// Returns the `@import` statement for `url` with the conditions of `wrappers`, which have
/// the form and the order of [`Import::wrappers`].
pub(super) fn import_statement(url: &str, wrappers: &[LeanStr]) -> LeanString {
    let mut statement = LeanString::from("@import \"");
    for character in url.chars() {
        match character {
            '"' | '\\' => {
                statement.push('\\');
                statement.push(character);
            }
            // The only characters that end a string and cannot be escaped by themselves.
            '\n' => statement.push_str("\\a "),
            _ => statement.push(character),
        }
    }
    statement.push('"');
    for wrapper in wrappers {
        statement.push(' ');
        if let Some(name) = wrapper.strip_prefix("@layer") {
            statement.push_str("layer");
            if !name.is_empty() {
                statement.push_str(&format_args!("({})", name.trim()).to_lean_string());
            }
        } else if let Some(condition) = wrapper.strip_prefix("@supports ") {
            statement.push_str(&format_args!("supports({condition})").to_lean_string());
        } else {
            statement.push_str(wrapper.strip_prefix("@media ").unwrap_or(wrapper));
        }
    }
    statement.push(';');
    statement
}

/// Start of each URL that [`import_stylesheet_url`] returns, up to the imported URL.
const IMPORT_STYLESHEET: &str = "data:text/css,@import%20%22";

/// Returns the `data:` URL of a stylesheet that contains only the `@import` statement
/// `statement`, in the form of [`import_statement`].
///
/// Parentheses stay as written, so build-time functions in the conditions remain visible
/// to a search of the CSS text. A URL such as `//host/a.css` receives `https:`, because
/// it cannot be resolved against a `data:` URL.
pub(crate) fn import_stylesheet_url(statement: &str) -> LeanString {
    let mut url = LeanString::from("data:text/css,");
    let absolute = statement
        .strip_prefix("@import \"//")
        .map(|rest| format_args!("@import \"https://{rest}").to_lean_string());
    for byte in absolute.as_deref().unwrap_or(statement).bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~:/?@!$&*+,;=()".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push_str(&format_args!("%{byte:02X}").to_lean_string());
        }
    }
    url
}

/// Returns the statement from which [`import_stylesheet_url`] made `url`, or `None` for
/// another URL.
pub(crate) fn stylesheet_url_import(url: &str) -> Option<LeanString> {
    if !url.starts_with(IMPORT_STYLESHEET) {
        return None;
    }
    let mut bytes = url.strip_prefix("data:text/css,")?.bytes();
    let mut statement = Vec::with_capacity(url.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            let (high, low) = (digit()?, digit()?);
            statement.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            statement.push(byte);
        }
    }
    let statement = String::from_utf8(statement).ok()?;
    statement.ends_with(';').then(|| statement.into())
}

/// Returns the kind of the ignored Tailwind statement that an at-rule named `name`, in
/// lowercase, starts, if any.
fn ignored_statement(name: &str) -> Option<IgnoredTailwindFeatureKind> {
    match name {
        "config" => Some(IgnoredTailwindFeatureKind::Config),
        "source" => Some(IgnoredTailwindFeatureKind::Source),
        "reference" => Some(IgnoredTailwindFeatureKind::Reference),
        _ => None,
    }
}

/// Consumes one `@theme` statement after its keyword and records its `prefix()`
/// options.
///
/// `start` is the statement's offset, which identifies an unbalanced block.
///
/// # Errors
///
/// Returns [`CompileDiagnostic::InvalidCssBlock`] for an unbalanced block.
fn theme_prelude(
    parser: &mut Parser<'_>,
    start: usize,
    ignored: &mut Vec<IgnoredTailwindFeature>,
) -> Result<(), CompileDiagnostic> {
    loop {
        let option = parser.position().byte_index();
        let Ok(token) = parser.next_including_whitespace_and_comments() else {
            return Ok(());
        };
        let prefix = matches!(token, Token::Function(name) if name.eq_ignore_ascii_case("prefix"));
        let last = matches!(token, Token::CurlyBracketBlock | Token::Semicolon);
        if matches!(
            token,
            Token::CurlyBracketBlock
                | Token::ParenthesisBlock
                | Token::SquareBracketBlock
                | Token::Function(_)
        ) {
            parser
                .parse_nested_block(|nested| {
                    while nested.next_including_whitespace_and_comments().is_ok() {}
                    Ok::<_, ParseError<()>>(())
                })
                .map_err(|_| CompileDiagnostic::InvalidCssBlock { offset: start })?;
        }
        if prefix {
            ignored.push(IgnoredTailwindFeature {
                range: option..parser.position().byte_index(),
                kind: IgnoredTailwindFeatureKind::ThemePrefix,
            });
        }
        if last {
            return Ok(());
        }
    }
}

/// Consumes tokens through the next top-level semicolon or the end of input. A block
/// is consumed as one token.
fn skip_statement(parser: &mut Parser<'_>) {
    while let Ok(token) = parser.next_including_whitespace_and_comments() {
        if matches!(token, Token::Semicolon) {
            break;
        }
    }
}

/// Reads the rest of a `@plugin "specifier";` statement or a
/// `@plugin "specifier" { options }` rule after its keyword. An absent block gives
/// empty options.
///
/// The inner error explains an invalid statement: a missing string specifier, other
/// tokens before the semicolon or block, or an options block with a statement that is
/// not a `name: value` declaration. The parser is then past the whole statement, so the
/// caller can skip it.
///
/// # Errors
///
/// Returns [`CompileDiagnostic::InvalidCssBlock`] for an unbalanced block.
fn plugin(
    parser: &mut Parser<'_>,
    start: usize,
) -> Result<Result<Import, SkipReason>, CompileDiagnostic> {
    let invalid = |detail: &str| SkipReason::ImportSpecifier {
        detail: detail.into(),
    };
    // A failed parse is rewound, so a misplaced `;` still ends this statement.
    let specifier =
        match parser.try_parse(|parser| parser.expect_string().map(ToLeanString::to_lean_string)) {
            Ok(specifier) => specifier,
            Err(error) => {
                let reason = invalid(&error.kind.to_lean_str());
                skip_at_rule(parser, start)?;
                return Ok(Err(reason));
            }
        };
    let options = match parser.next() {
        Ok(Token::Semicolon) | Err(_) => Vec::new(),
        Ok(Token::CurlyBracketBlock) => {
            let block = parser
                .parse_nested_block(|nested| {
                    let block_start = nested.position();
                    while nested.next_including_whitespace_and_comments().is_ok() {}
                    Ok::<_, ParseError<()>>(nested.slice_from(block_start))
                })
                .map_err(|_| CompileDiagnostic::InvalidCssBlock { offset: start })?;
            match parse_declaration_list(block)
                .into_iter()
                .collect::<Result<Vec<_>, _>>()
            {
                Ok(options) => options,
                Err(error) => return Ok(Err(invalid(&error.to_lean_str()))),
            }
        }
        Ok(_) => {
            skip_at_rule(parser, start)?;
            return Ok(Err(invalid(
                "expected `;` or an options block after the plugin",
            )));
        }
    };
    Ok(Ok(Import {
        start,
        end: parser.position().byte_index(),
        specifier: specifier.into(),
        wrappers: Vec::new(),
        plugin: Some(options),
        in_rule: false,
    }))
}

/// Consumes the rest of an at-rule statement through its semicolon or its first block.
///
/// # Errors
///
/// Returns [`CompileDiagnostic::InvalidCssBlock`] for an unbalanced block.
fn skip_at_rule(parser: &mut Parser<'_>, start: usize) -> Result<(), CompileDiagnostic> {
    loop {
        match parser.next_including_whitespace_and_comments() {
            Ok(Token::Semicolon) | Err(_) => {
                return Ok(());
            }
            Ok(Token::CurlyBracketBlock) => {
                return parser
                    .parse_nested_block(|nested| {
                        while nested.next_including_whitespace_and_comments().is_ok() {}
                        Ok::<_, ParseError<()>>(())
                    })
                    .map_err(|_| CompileDiagnostic::InvalidCssBlock { offset: start });
            }
            Ok(_) => {}
        }
    }
}

/// Turns the text after a specifier into the wrapper preludes expansion emits: at most
/// one `layer`, then `supports`, then the media query, in that order. A misplaced or
/// repeated modifier is reported rather than reordered, and the first unrecognized
/// token starts the media prelude, which is kept verbatim. Tailwind's `important`,
/// `prefix`, `reference`, `source`, and `theme` modifiers add no wrapper, and each is
/// appended to `ignored`.
///
/// `base_offset` locates `tail` in the buffer, so `ignored` offsets are absolute.
///
/// # Errors
///
/// Returns [`SkipReason::ImportModifiers`] for a misplaced or repeated modifier, a
/// modifier that cannot be tokenized, a modifier with a malformed block, or an unknown
/// function.
#[allow(clippy::too_many_lines)] // One loop over the ordered modifiers.
fn import_wrappers(
    tail: &str,
    base_offset: usize,
    ignored: &mut Vec<IgnoredTailwindFeature>,
) -> Result<Vec<LeanStr>, SkipReason> {
    let mut parser = Parser::new(tail);
    let mut wrappers: Vec<LeanStr> = Vec::new();
    let mut supports_seen = false;
    while !parser.is_exhausted() {
        parser.skip_whitespace();
        let state = parser.state();
        let token = parser
            .next()
            .map_err(|error| SkipReason::ImportModifiers {
                detail: error.kind.to_lean_str(),
            })?
            .clone();
        match &token {
            Token::Ident(name) if name.eq_ignore_ascii_case("layer") => {
                if !wrappers.is_empty() {
                    return Err(SkipReason::ImportModifiers {
                        detail: "modifiers must be in the order `layer`, `supports`, media query"
                            .into(),
                    });
                }
                wrappers.push("@layer".into());
            }
            Token::Function(name)
                if name.eq_ignore_ascii_case("layer") || name.eq_ignore_ascii_case("supports") =>
            {
                let layer = name.eq_ignore_ascii_case("layer");
                if (layer && !wrappers.is_empty()) || (!layer && supports_seen) {
                    return Err(SkipReason::ImportModifiers {
                        detail: "modifiers must be in the order `layer`, `supports`, media query"
                            .into(),
                    });
                }
                supports_seen |= !layer;
                let condition = parser
                    .parse_nested_block(|nested| {
                        let start = nested.position();
                        if layer {
                            nested.expect_ident()?;
                            while !nested.is_exhausted() {
                                nested.expect_delim('.')?;
                                nested.expect_ident()?;
                            }
                        } else {
                            nested.next()?;
                            while nested.next_including_whitespace_and_comments().is_ok() {}
                        }
                        Ok::<_, ParseError<()>>(nested.slice_from(start).trim().to_lean_string())
                    })
                    .map_err(|error| SkipReason::ImportModifiers {
                        detail: format_args!("{:?}", error.kind).to_lean_str(),
                    })?;
                wrappers.push(if layer {
                    format_args!("@layer {condition}").to_lean_str()
                } else {
                    let mut declaration = Parser::new(&condition);
                    if declaration
                        .try_parse(|p| {
                            p.expect_ident()?;
                            p.expect_colon()
                        })
                        .is_ok()
                    {
                        format_args!("@supports ({condition})").to_lean_str()
                    } else {
                        format_args!("@supports {condition}").to_lean_str()
                    }
                });
            }
            Token::Function(name) | Token::Ident(name)
                if ["important", "prefix", "reference", "source", "theme"]
                    .iter()
                    .any(|modifier| name.eq_ignore_ascii_case(modifier)) =>
            {
                if matches!(token, Token::Function(_)) {
                    // The arguments of a function modifier are skipped with it.
                    let _ = parser.parse_nested_block(|nested| {
                        while nested.next_including_whitespace_and_comments().is_ok() {}
                        Ok::<_, ParseError<()>>(())
                    });
                }
                let name = name.to_ascii_lowercase().to_lean_str();
                ignored.push(IgnoredTailwindFeature {
                    range: base_offset + state.position().byte_index()
                        ..base_offset + parser.position().byte_index(),
                    kind: IgnoredTailwindFeatureKind::ImportModifier(name),
                });
            }
            // CSS reserves other functions for the future, and browsers treat such a condition
            // as false.
            Token::Function(name) if !name.starts_with("--") => {
                return Err(SkipReason::ImportModifiers {
                    detail: format_args!("`{name}()` is not a condition").to_lean_str(),
                });
            }
            _ => {
                wrappers.push(
                    format_args!("@media {}", tail[state.position().byte_index()..].trim())
                        .to_lean_str(),
                );
                break;
            }
        }
    }
    Ok(wrappers)
}

#[cfg(test)]
mod tests {
    use stillwind_diagnostics::LintKind;

    use super::*;

    fn imports(css: &str) -> Vec<Import> {
        scan(css).unwrap().imports
    }

    fn skipped(css: &str) -> Vec<SkippedRange> {
        scan(css).unwrap().skipped
    }

    fn wrappers(tail: &str, base_offset: usize) -> Result<Vec<LeanStr>, SkipReason> {
        import_wrappers(tail, base_offset, &mut Vec::new())
    }

    #[test]
    fn imports_ignore_comments_and_strings_but_resolve_all_packages() {
        let css = "/* @import 'no'; */ .x{content:\"@import 'no';\";} @import 'stillwind'; @import 'a.css'; @import url(\"b.css\");";
        let found = imports(css);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].specifier, "stillwind");
        assert_eq!(found[1].specifier, "a.css");
        assert_eq!(found[2].specifier, "b.css");
        assert_eq!(&css[found[1].start..found[1].end], "@import 'a.css';");
    }

    #[test]
    fn imports_nested_in_rules_and_groups_are_dependencies() {
        let css = ".scope { color: red; @import 'a.css'; &:hover { @import url(b.css) layer(x); } }             @layer base { .x { @import 'c.css'; } } @media print { @import 'd.css'; }             @theme { @import 'no'; } @keyframes k { @import 'no'; }";
        let scan = scan(css).unwrap();
        assert_eq!(
            scan.imports
                .iter()
                .map(|import| import.specifier.as_str())
                .collect::<Vec<_>>(),
            ["a.css", "b.css", "c.css", "d.css"]
        );
        let first = &scan.imports[0];
        assert_eq!(&css[first.start..first.end], "@import 'a.css';");
        assert_eq!(scan.imports[1].wrappers, vec!["@layer x"]);
        assert!(scan.ignored.is_empty() && scan.skipped.is_empty());
        let css = ".a { @import 42; }";
        assert!(
            matches!(skipped(css).as_slice(), [(range, SkipReason::ImportSpecifier { .. })] if &css[range.clone()] == "@import 42;")
        );
    }

    #[test]
    fn statements_that_only_the_top_level_accepts_are_skipped_inside_rules() {
        let css = ".a { @utility u { color: red; } color: blue; @layer x, y;             @layer z { b { @config 'c'; } } @variant hover { e: f; } @apply flex;             @stillwind-slot theme; @stillwind-require-properties --a;             @custom-variant v (&:hover); }";
        let scan = scan(css).unwrap();
        assert_eq!(
            scan.skipped
                .iter()
                .map(|(range, reason)| (&css[range.clone()], reason.clone()))
                .collect::<Vec<_>>(),
            [
                ("@utility u { color: red; }", "utility"),
                ("@layer x, y;", "layer"),
                ("@config 'c';", "config"),
                ("@custom-variant v (&:hover);", "custom-variant"),
            ]
            .map(|(text, directive)| {
                (
                    text,
                    SkipReason::DefinitionInStyleRule {
                        directive: directive.into(),
                    },
                )
            })
        );
        assert_eq!(scan.removed().len(), 4);
        assert!(scan.ignored.is_empty() && scan.top_level_only.is_none());
        for (css, directive) in [
            ("* { margin: 0; } @layer a { b { c: d; } }", None),
            (":root { @stillwind-slot theme; }", None),
            ("@layer a, b; .x {}", Some("layer")),
            ("@media print { @theme { --a: b; } }", Some("theme")),
            ("@stillwind-slot utilities;", Some("stillwind-slot")),
            ("@source './x';", Some("source")),
        ] {
            assert_eq!(
                super::scan(css).unwrap().top_level_only.as_deref(),
                directive,
                "{css}"
            );
        }
    }

    #[test]
    fn invalid_imports_are_skipped_and_removed_from_the_expansion() {
        for css in [
            "@import 42; .a{}",
            "@import; .a{}",
            "@import 'a.css' layer(x) layer(y); .a{}",
            "@import 'a.css' supports(); .a{}",
        ] {
            let scan = scan(css).unwrap();
            assert!(scan.imports.is_empty(), "{css}");
            let [(range, reason)] = scan.skipped.as_slice() else {
                panic!("{css}: {:?}", scan.skipped);
            };
            assert_eq!(reason.lint_kind(), LintKind::InvalidCssImport, "{css}");
            assert!(css[range.clone()].starts_with("@import"), "{css}");
            assert_eq!(scan.removed(), std::slice::from_ref(range), "{css}");
        }
        // A misplaced `;` ends the invalid statement, so the next import still counts.
        assert_eq!(imports("@import; @import 'b.css';").len(), 1);
    }

    #[test]
    fn plugins_are_dependencies_with_their_options() {
        let css = ".a{} @plugin \"@stillwind/plugin-iconify\"; @plugin 'local' { prefix: i; scale: 1.2; } .b{}";
        let found = imports(css);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].specifier, "@stillwind/plugin-iconify");
        assert_eq!(found[0].plugin.as_deref(), Some(&[][..]));
        assert_eq!(
            &css[found[0].start..found[0].end],
            "@plugin \"@stillwind/plugin-iconify\";"
        );
        assert_eq!(
            found[1].plugin.as_deref(),
            Some(&[option("prefix", "i"), option("scale", "1.2")][..])
        );
        assert!(css[found[1].start..found[1].end].ends_with("scale: 1.2; }"));
        for css in ["@plugin;", "@plugin 'a' b;"] {
            assert!(imports(css).is_empty(), "{css}");
            assert!(
                matches!(skipped(css).as_slice(), [(range, SkipReason::ImportSpecifier { .. })] if *range == (0..css.len())),
                "{css}"
            );
        }
    }

    #[test]
    fn plugin_options_reject_statements_that_are_not_declarations() {
        let css = "@plugin 'p' { prefix: i; .a { color: red; } } .b{}";
        assert!(imports(css).is_empty());
        assert!(matches!(
            skipped(css).as_slice(),
            [(range, SkipReason::ImportSpecifier { .. })] if css[range.clone()].ends_with('}') && range.start == 0
        ));
    }

    fn option(name: &str, value: &str) -> ParsedDeclaration {
        ParsedDeclaration {
            name: name.into(),
            value: value.into(),
        }
    }

    #[test]
    fn modifier_wrappers_preserve_layer_supports_and_media_order() {
        assert_eq!(
            wrappers("layer(foo) supports(display:grid) screen", 0).unwrap(),
            vec!["@layer foo", "@supports (display:grid)", "@media screen"]
        );
        assert_eq!(
            imports("@import 'tailwindcss'; @import 'tailwindcss-custom.css';").len(),
            2
        );
    }

    #[test]
    fn supports_conditions_keep_function_and_boolean_syntax() {
        assert_eq!(
            wrappers("supports(selector(:has(*)))", 0).unwrap(),
            vec!["@supports selector(:has(*))"]
        );
        assert_eq!(
            wrappers("supports(not (display:grid))", 0).unwrap(),
            vec!["@supports not (display:grid)"]
        );
        assert_eq!(
            wrappers(
                "layer(a.b) supports((display:grid) and (color:red)) print",
                0
            )
            .unwrap(),
            vec![
                "@layer a.b",
                "@supports (display:grid) and (color:red)",
                "@media print"
            ]
        );
        assert_eq!(wrappers("layer", 0).unwrap(), vec!["@layer"]);
        for invalid in [
            "layer()",
            "layer(a b)",
            "layer(a) layer(b)",
            "supports(display:grid) layer(a)",
            "supports()",
            "supports(display:grid) supports(color:red)",
            "foo(bar)",
        ] {
            assert!(wrappers(invalid, 0).is_err(), "{invalid}");
        }
        let framework = imports("@import 'stillwind' supports(display:grid);");
        assert_eq!(framework[0].specifier, "stillwind");
        assert_eq!(framework[0].wrappers, vec!["@supports (display:grid)"]);
    }

    #[test]
    fn external_urls_keep_their_statement() {
        let css = "@import url('https://a.test/x.css?a=1;b') theme(static) layer(a) supports(display:grid) screen; @import '//b.test/y.css'; @import './z.css'; @media print { @import 'https://c.test/w.css'; }";
        let scan = scan(css).unwrap();
        assert_eq!(
            scan.external
                .iter()
                .map(|import| import.statement.as_str())
                .collect::<Vec<_>>(),
            [
                r#"@import "https://a.test/x.css?a=1;b" layer(a) supports((display:grid)) screen;"#,
                r#"@import "//b.test/y.css";"#,
            ]
        );
        assert_eq!(
            scan.imports
                .iter()
                .map(|import| import.specifier.as_str())
                .collect::<Vec<_>>(),
            ["./z.css", "https://c.test/w.css"]
        );
    }

    #[test]
    fn tailwind_config_and_interpretation_modifiers_are_recorded_and_skipped() {
        let css = "@import 'tailwindcss' layer(a) theme(static) important; @config './tw.js'; .a{}";
        let scan = scan(css).unwrap();
        assert_eq!(scan.imports[0].wrappers, vec!["@layer a"]);
        let ignored = scan
            .ignored
            .iter()
            .map(|feature| (&css[feature.range.clone()], feature.kind.clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            ignored,
            [
                (
                    "theme(static)",
                    IgnoredTailwindFeatureKind::ImportModifier("theme".into())
                ),
                (
                    "important",
                    IgnoredTailwindFeatureKind::ImportModifier("important".into())
                ),
                ("@config './tw.js';", IgnoredTailwindFeatureKind::Config),
            ]
        );
        assert_eq!(scan.removed(), [scan.ignored[2].range.clone()]);
        // A statement inside a rule is skipped as a definition, not recorded as a feature.
        let css = "@source '../x'; .a { @source 'y'; } @source inline('flex'); @reference './a.css'; .b{}";
        let found = super::scan(css).unwrap();
        assert_eq!(
            found
                .ignored
                .iter()
                .map(|feature| (&css[feature.range.clone()], feature.kind.clone()))
                .collect::<Vec<_>>(),
            [
                ("@source '../x';", IgnoredTailwindFeatureKind::Source),
                (
                    "@source inline('flex');",
                    IgnoredTailwindFeatureKind::Source
                ),
                (
                    "@reference './a.css';",
                    IgnoredTailwindFeatureKind::Reference
                ),
            ]
        );
        assert!(matches!(
            found.skipped.as_slice(),
            [(range, SkipReason::DefinitionInStyleRule { .. })] if &css[range.clone()] == "@source 'y';"
        ));
        assert_eq!(found.removed().len(), 4);
        assert_eq!(
            ignored_tailwind_features("@theme static prefix(tw) { --a: prefix(b); }")
                .iter()
                .map(|feature| feature.kind.clone())
                .collect::<Vec<_>>(),
            [IgnoredTailwindFeatureKind::ThemePrefix]
        );
        assert_eq!(
            wrappers("prefix(tw) reference source(none) print", 0).unwrap(),
            vec!["@media print"]
        );
        // A skipped import does not hide the features after it.
        assert_eq!(
            ignored_tailwind_features("@import 42; @config 'x';"),
            [IgnoredTailwindFeature {
                range: 12..24,
                kind: IgnoredTailwindFeatureKind::Config,
            }]
        );
    }
}
