//! Replaces build-time functions in the parts of a stylesheet that can contain them.
//!
//! [`ThemeIndex::lower_css_functions`] walks the structure of authored CSS or of a
//! definition body and resolves each declaration and each condition in its own
//! context. [`resolve_token_values`] resolves the values of tokens once, when an index
//! is built, so every reader of a token sees CSS that a browser accepts.

use std::ops::Range;
use std::sync::Arc;

use cssparser::{ParseError, Parser, Token};
use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_css::{
    CssNode, CssNodeKind, find_css_functions, parse_structure, split_once_top_level,
};
use stillwind_source::AsciiCase;

use super::declarations::{ThemeValue, ThemeValueRole};
use super::index::ThemeIndex;
use super::references::{
    ReferenceContext, ThemeReferenceError, follow_token_references, resolve_css_functions,
    resolve_theme_references,
};
use super::tokens::TokenLookup;
use crate::loading::{import_stylesheet_url, stylesheet_url_import};
use crate::{ThemeNamespaces, ThemeValueMode};

/// At-rules whose conditions cannot refer to tokens with `var()`. Tailwind replaces the
/// functions in the preludes of the same at-rules. An `@import` statement is separate,
/// because its prelude also contains a URL.
const CONDITION_RULES: [&str; 4] = ["media", "container", "custom-media", "supports"];

/// Whether `name`, a lowercase at-rule name without `@`, has a condition in which
/// [`ThemeIndex::lower_css_functions`] writes the values of tokens.
pub(super) fn is_condition_rule(name: &str) -> bool {
    CONDITION_RULES.contains(&name)
}

/// Whether `css` can contain a function that [`ThemeIndex::lower_css_functions`]
/// replaces. `namespaces` names the scale functions.
fn may_contain_functions(css: &str, namespaces: &ThemeNamespaces) -> bool {
    css.contains_ignore_ascii_case("theme(")
        || css.contains("--alpha(")
        || namespaces.scales().any(|namespace| {
            css.match_indices(namespace.name.as_str())
                .any(|(index, name)| {
                    css[..index].ends_with("--") && css[index + name.len()..].starts_with('(')
                })
        })
}

/// Appends the ranges of the outermost functions in `css[range]` that `matches`
/// accepts by name, with the text that masks the start of each.
fn mask_functions(
    css: &str,
    range: &Range<usize>,
    mask: &'static str,
    matches: &dyn Fn(&str) -> bool,
    masks: &mut Vec<(Range<usize>, &'static str)>,
) {
    let mut parser = Parser::new(&css[range.clone()]);
    // Skipping only the function token enters its arguments, and a match skips them.
    while let Ok(token) = parser.next_including_whitespace_and_comments() {
        let (name, nested) = match token {
            Token::Function(name) => (Some(name.to_lean_string()), true),
            Token::ParenthesisBlock => (None, true),
            _ => (None, false),
        };
        if !nested {
            continue;
        }
        let start = parser.position().byte_index() - name.as_ref().map_or(1, |name| name.len() + 1);
        let masked = name.as_deref().is_some_and(matches);
        let _ = parser.parse_nested_block(|inner| {
            let contents = inner.position().byte_index();
            while inner.next_including_whitespace_and_comments().is_ok() {}
            let end = inner.position().byte_index();
            if !masked {
                mask_functions(
                    css,
                    &(range.start + contents..range.start + end),
                    mask,
                    matches,
                    masks,
                );
            }
            Ok::<_, ParseError<()>>(())
        });
        if masked {
            masks.push((
                range.start + start..range.start + parser.position().byte_index(),
                mask,
            ));
        }
    }
}

/// Whether the token at the byte offset `offset` of `prelude` is outside parentheses,
/// brackets, and functions.
fn is_top_level(prelude: &str, offset: usize) -> bool {
    let mut parser = Parser::new(prelude);
    loop {
        let start = parser.position().byte_index();
        if start >= offset {
            return start == offset;
        }
        let Ok(token) = parser.next_including_whitespace_and_comments() else {
            return false;
        };
        if matches!(
            token,
            Token::Function(_) | Token::ParenthesisBlock | Token::SquareBracketBlock
        ) {
            let _ = parser.parse_nested_block(|inner| {
                while inner.next_including_whitespace_and_comments().is_ok() {}
                Ok::<_, ParseError<()>>(())
            });
        }
    }
}

/// Returns `css` with the build-time syntax masked that a CSS parser rejects, or `None`
/// when there is none. Every byte offset and line break stays in place.
///
/// A length replaces each `theme()` call and each dashed function, such as `--theme()`
/// and `--spacing()`, in the conditions of `@media`, `@container`, and `@custom-media`, and
/// a condition replaces a call that is not inside one.
/// Spaces replace the `@apply` statements of an `@page` rule and the functions among the
/// modifiers of an `@import` statement, such as `theme(static)`, which loading ignores.
pub(super) fn mask_build_time_syntax(css: &str) -> Option<LeanString> {
    fn collect(
        css: &str,
        nodes: &[CssNode],
        in_page: bool,
        masks: &mut Vec<(Range<usize>, &'static str)>,
    ) {
        for node in nodes {
            let mut page = in_page;
            if let CssNodeKind::AtRule { name, prelude, .. } = &node.kind {
                match name.as_str() {
                    "media" | "container" | "custom-media" => {
                        let build_time = |name: &str| {
                            name.starts_with("--") || name.eq_ignore_ascii_case("theme")
                        };
                        // A function that stands for a whole condition, as in
                        // `@media theme(inline)`, cannot become a length.
                        let first = masks.len();
                        mask_functions(css, prelude, "1px", &build_time, masks);
                        for (range, mask) in &mut masks[first..] {
                            if is_top_level(&css[prelude.clone()], range.start - prelude.start) {
                                *mask = "(x)";
                            }
                        }
                    }
                    "import" => mask_functions(
                        css,
                        prelude,
                        "",
                        &|name| {
                            ["theme", "prefix", "source"]
                                .iter()
                                .any(|modifier| name.eq_ignore_ascii_case(modifier))
                        },
                        masks,
                    ),
                    "page" => page = true,
                    "apply" if in_page => masks.push((node.range.clone(), "")),
                    _ => {}
                }
            }
            collect(css, node.children(), page, masks);
        }
    }

    let mut masks = Vec::new();
    collect(css, &parse_structure(css), false, &mut masks);
    if masks.is_empty() {
        return None;
    }
    let mut output = css.to_lean_string();
    for (range, mask) in masks {
        let rest = css[range.start + mask.len()..range.end]
            .bytes()
            .map(|byte| if byte == b'\n' { '\n' } else { ' ' })
            .collect::<String>();
        output.replace_range(range, &format_args!("{mask}{rest}").to_lean_string());
    }
    Some(output)
}

/// Replaces the functions in the values of the active `tokens`, which `lookup` selects.
///
/// A value whose functions do not resolve stays as written. Its use then omits the
/// declaration or reports the malformed reference.
pub(super) fn resolve_token_values(
    tokens: &mut [Arc<ThemeValue>],
    lookup: &TokenLookup,
    namespaces: &ThemeNamespaces,
) {
    let resolved = lookup
        .active
        .values()
        .filter(|index| may_contain_functions(&tokens[**index].value.value, namespaces))
        .filter_map(|index| {
            let token = |name: &str| {
                let token = tokens[*lookup.active.get(name)?].as_ref();
                (token.role == ThemeValueRole::Token).then_some(token)
            };
            let value = resolve_theme_references(
                &tokens[*index].value.value,
                ReferenceContext::Token,
                &token,
            )
            .ok()??;
            let scales = scales(namespaces, |namespace| {
                let scale = lookup.scales.get(namespace)?;
                Some(token_text(&tokens[*scale]).into())
            });
            Some((*index, resolve_css_functions(&value, &scales)?))
        })
        .collect::<Vec<_>>();
    for (index, value) in resolved {
        Arc::make_mut(&mut tokens[index]).value.value = value.into();
    }
}

/// Returns the text that refers to `token` in a declaration: the value of an inline
/// token, and a `var()` reference otherwise.
pub(super) fn token_text(token: &ThemeValue) -> LeanStr {
    if token.mode == ThemeValueMode::Inline {
        token.value.value.clone()
    } else {
        token.reference_text()
    }
}

/// Pairs the name of each scale function in `namespaces` with the text that `text`
/// returns for its namespace.
pub(super) fn scales(
    namespaces: &ThemeNamespaces,
    text: impl Fn(&str) -> Option<LeanString>,
) -> Vec<(LeanString, Option<LeanString>)> {
    namespaces
        .scales()
        .map(|namespace| (namespace.scale_token(), text(&namespace.name)))
        .collect()
}

/// Whether declarations at one position of a stylesheet receive color fallbacks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ColorFallbacks {
    /// The caller requested none, or an enclosing rule excludes them.
    Disabled,
    /// No style rule encloses the position yet.
    OutsideRule,
    /// Declarations receive fallbacks.
    InRule,
}

impl ColorFallbacks {
    /// Returns the state inside the block of `node`, whose ranges address `css`.
    fn inside(self, css: &str, node: &CssNode) -> Self {
        match (&node.kind, self) {
            (_, Self::Disabled) => Self::Disabled,
            (CssNodeKind::StyleRule { .. }, _) => Self::InRule,
            (CssNodeKind::AtRule { name, prelude, .. }, _)
                if name.ends_with("keyframes")
                    || (name == "supports" && css[prelude.clone()].contains("color-mix(")) =>
            {
                Self::Disabled
            }
            _ => self,
        }
    }
}

impl ThemeIndex {
    /// Replaces `--theme()`, `theme()`, `--alpha()`, and the scale functions such as
    /// `--spacing()` in authored CSS or in the body of a definition.
    ///
    /// Declarations refer to tokens with `var()`. The conditions of `@media`,
    /// `@container`, `@custom-media`, `@supports`, and `@import` receive the values of
    /// tokens. The candidates of `@apply` stay unchanged, because they resolve on their
    /// own.
    ///
    /// A declaration whose functions have no value is removed, and so is a rule with
    /// its block when its selector or condition contains such a function. Returns
    /// `None` when `css` contains nothing to replace.
    ///
    /// # Errors
    ///
    /// Returns a malformed theme reference with its byte offset in `css`.
    pub fn lower_css_functions(
        &self,
        css: &str,
    ) -> Result<Option<LeanString>, ThemeReferenceError> {
        if !may_contain_functions(css, self.namespaces()) {
            return Ok(None);
        }
        self.rewrite(css, ColorFallbacks::Disabled)
    }

    /// Replaces each `--stillwind-builtin-token(<name>, <default>)` in the package
    /// definition `css` with the text that refers to the token, or with the default when
    /// the token is not active. Unlike `--theme()`, the reference receives no fallback.
    pub(crate) fn lower_builtin_tokens(&self, css: &str) -> LeanString {
        let mut output = css.to_lean_string();
        for call in find_css_functions(css, &["--stillwind-builtin-token"], 0)
            .into_iter()
            .rev()
        {
            let (name, default) =
                split_once_top_level(&css[call.arguments], |token| matches!(token, Token::Comma));
            let text = self.token_property(name.trim()).map_or_else(
                || default.unwrap_or_default().trim().to_lean_str(),
                token_text,
            );
            if let Some(end) = call.end {
                output.replace_range(call.start..end, &text);
            }
        }
        output
    }

    /// Replaces functions as [`Self::lower_css_functions`] does, and adds the fallbacks of
    /// `color-mix()` for older browsers to style rules, as Tailwind does.
    ///
    /// A declaration that mixes a runtime color receives a declaration without
    /// `color-mix()` before it, and moves into an `@supports` rule. Declarations inside
    /// `@keyframes`, inside an `@supports` rule that tests `color-mix()`, and with a
    /// runtime conditional receive no fallback.
    ///
    /// # Errors
    ///
    /// Returns a malformed theme reference with its byte offset in `css`.
    pub fn lower_authored_css(&self, css: &str) -> Result<Option<LeanString>, ThemeReferenceError> {
        if !may_contain_functions(css, self.namespaces()) && !css.contains("color-mix(") {
            return Ok(None);
        }
        self.rewrite(css, ColorFallbacks::OutsideRule)
    }

    /// Applies the edits of [`Self::collect_edits`] to `css`. Returns `None` when there
    /// are none.
    ///
    /// # Errors
    ///
    /// Returns a malformed theme reference with its byte offset in `css`.
    fn rewrite(
        &self,
        css: &str,
        fallbacks: ColorFallbacks,
    ) -> Result<Option<LeanString>, ThemeReferenceError> {
        let mut edits = Vec::new();
        self.collect_edits(css, &parse_structure(css), fallbacks, &mut edits)?;
        if edits.is_empty() {
            return Ok(None);
        }
        let mut output = LeanString::with_capacity(css.len());
        let mut cursor = 0;
        for (range, replacement) in edits {
            output.push_str(&css[cursor..range.start]);
            output.push_str(&replacement);
            cursor = range.end;
        }
        output.push_str(&css[cursor..]);
        Ok(Some(output))
    }

    /// Appends the edits that replace the functions of `nodes` and add color fallbacks,
    /// in source order and without overlap.
    ///
    /// # Errors
    ///
    /// Returns a malformed theme reference with its byte offset in `css`.
    fn collect_edits(
        &self,
        css: &str,
        nodes: &[CssNode],
        fallbacks: ColorFallbacks,
        edits: &mut Vec<(Range<usize>, LeanString)>,
    ) -> Result<(), ThemeReferenceError> {
        for node in nodes {
            let (part, block, condition) = match &node.kind {
                CssNodeKind::Declaration { value, .. } => (value, None, None),
                CssNodeKind::StyleRule { selector, block } => (selector, Some(block), None),
                CssNodeKind::AtRule { name, .. } if name == "apply" => continue,
                CssNodeKind::AtRule { name, prelude, .. } if name == "import" => {
                    let text = &css[prelude.clone()];
                    match self
                        .lower_import(text)
                        .map_err(|error| error.shifted(prelude.start))?
                    {
                        None => edits.push((removed_range(css, node), LeanString::new())),
                        Some(lowered) if lowered != text => edits.push((prelude.clone(), lowered)),
                        Some(_) => {}
                    }
                    continue;
                }
                CssNodeKind::AtRule {
                    name,
                    prelude,
                    block,
                } => (
                    prelude,
                    block.as_ref(),
                    is_condition_rule(name).then_some(name.as_str()),
                ),
            };
            let text = &css[part.clone()];
            let mut lowered = None;
            if may_contain_functions(text, self.namespaces()) {
                let resolved = match condition {
                    Some(at_rule) => self.lower_condition(at_rule, text),
                    None => self.lower_value(text, ReferenceContext::Declaration),
                }
                .map_err(|error| error.shifted(part.start))?;
                let Some(resolved) = resolved else {
                    edits.push((removed_range(css, node), LeanString::new()));
                    continue;
                };
                lowered = (resolved != text).then_some(resolved);
            }
            if fallbacks == ColorFallbacks::InRule
                && let CssNodeKind::Declaration { property, .. } = &node.kind
                && let Some(declaration) = self.declaration_with_fallback(
                    &css[property.clone()],
                    lowered.as_deref().unwrap_or(text),
                )
            {
                edits.push((node.range.clone(), declaration));
                continue;
            }
            if let Some(lowered) = lowered {
                edits.push((part.clone(), lowered));
            }
            if let Some(block) = block {
                self.collect_edits(css, &block.children, fallbacks.inside(css, node), edits)?;
            }
        }
        Ok(())
    }

    /// Returns the declaration in an `@supports` rule after its fallback without
    /// `color-mix()`, or `None` when it needs no fallback.
    fn declaration_with_fallback(&self, property: &str, value: &str) -> Option<LeanString> {
        if !value.contains("color-mix(") || value.contains("--if(") {
            return None;
        }
        let declaration = format_args!("{property}:{value};").to_lean_string();
        let fallback = self.color_fallback(&declaration)?;
        Some(
            format_args!("{fallback}@supports (color:color-mix(in lab,red,red)){{{declaration}}}")
                .to_lean_string(),
        )
    }

    /// Replaces the functions of a declaration value or an arbitrary value. Returns
    /// `Ok(None)` when a function has no value.
    ///
    /// # Errors
    ///
    /// Returns a malformed theme reference with its byte offset in `value`.
    pub(crate) fn lower_value(
        &self,
        value: &str,
        context: ReferenceContext,
    ) -> Result<Option<LeanString>, ThemeReferenceError> {
        Ok(
            resolve_theme_references(value, context, &|name| self.token_property(name))?
                .and_then(|value| self.resolve_css_functions(&value)),
        )
    }

    /// Replaces the functions in the condition of the at-rule `at_rule`, such as
    /// `media`, with the values of tokens. Returns `Ok(None)` when a function has no
    /// value.
    ///
    /// `@supports` accepts `var()`, so its scale functions keep the reference to the
    /// scale token, as in Tailwind.
    ///
    /// # Errors
    ///
    /// Returns a malformed theme reference with its byte offset in `condition`.
    pub(crate) fn lower_condition(
        &self,
        at_rule: &str,
        condition: &str,
    ) -> Result<Option<LeanString>, ThemeReferenceError> {
        let Some(condition) =
            resolve_theme_references(condition, ReferenceContext::Condition, &|name| {
                self.token_property(name)
            })?
        else {
            return Ok(None);
        };
        if at_rule == "supports" {
            return Ok(self.resolve_css_functions(&condition));
        }
        Ok(resolve_css_functions(
            &condition,
            &scales(self.namespaces(), |namespace| {
                self.scale(namespace)
                    .map(|scale| self.condition_value(scale))
            }),
        ))
    }

    /// Replaces the functions in the conditions of an `@import` statement with the
    /// values of tokens. `prelude` is the text between `@import` and the semicolon.
    ///
    /// Loading puts an import with several sets of conditions into the `data:` URL of
    /// another import, so the conditions in such a URL are also replaced. Returns
    /// `Ok(None)` when a function has no value.
    ///
    /// # Errors
    ///
    /// Returns a malformed theme reference with its byte offset in `prelude`. A
    /// reference inside a URL has the offset of the URL.
    fn lower_import(&self, prelude: &str) -> Result<Option<LeanString>, ThemeReferenceError> {
        if !may_contain_functions(prelude, self.namespaces()) {
            return Ok(Some(prelude.to_lean_string()));
        }
        let mut parser = Parser::new(prelude);
        let nested = match parser.next() {
            Ok(Token::QuotedString(url)) => stylesheet_url_import(url),
            _ => None,
        };
        let Some(nested) = nested else {
            return self.lower_condition("import", prelude);
        };
        let end = parser.position().byte_index();
        let start = prelude.len() - prelude.trim_start().len();
        let inner = nested
            .strip_prefix("@import ")
            .and_then(|nested| nested.strip_suffix(';'))
            .unwrap_or_default();
        let Some(inner) = self.lower_import(inner).map_err(|error| error.at(start))? else {
            return Ok(None);
        };
        let Some(conditions) = self
            .lower_condition("import", &prelude[end..])
            .map_err(|error| error.shifted(end))?
        else {
            return Ok(None);
        };
        let url = import_stylesheet_url(&format_args!("@import {inner};").to_lean_string());
        Ok(Some(
            format_args!("{}\"{url}\"{conditions}", &prelude[..start]).to_lean_string(),
        ))
    }

    /// Returns the value of `token` for the condition of an at-rule, which cannot
    /// contain `var()`: each reference to another token is replaced with the value of
    /// that token. References to other custom properties and to tokens that refer to
    /// themselves remain.
    #[must_use]
    pub fn condition_value(&self, token: &ThemeValue) -> LeanString {
        follow_token_references(&token.value.value, &|name| self.token_property(name))
    }
}

/// Returns the range of `node` with the semicolon that ends a declaration.
fn removed_range(css: &str, node: &CssNode) -> Range<usize> {
    let end = node.range.end;
    let terminated = matches!(node.kind, CssNodeKind::Declaration { .. })
        && css[end..].starts_with(';')
        && !css[node.range.clone()].ends_with(';');
    node.range.start..end + usize::from(terminated)
}

#[cfg(test)]
mod tests {
    use stillwind_source::{CssSourceName, FileId, SourceFile};

    use super::mask_build_time_syntax;
    use crate::{ThemeIndex, parse_theme};

    fn theme(css: &str) -> ThemeIndex {
        parse_theme(
            &SourceFile::new(FileId(1), None, None, css).unwrap(),
            &CssSourceName::from("test.css"),
        )
        .unwrap()
    }

    const TOKENS: &str = "@stillwind-theme-namespace --spacing-* [length] scale;\
        @theme { --spacing: 0.25rem; --color-red: red; --breakpoint-md: 48rem; }";

    #[test]
    fn masks_keep_offsets_and_leave_valid_css_unchanged() {
        for (css, expected) in [
            (
                "@media (width >= calc(--theme(--a, theme(--b)) + 1px)) { .a { color: --theme(--c) } }",
                "@media (width >= calc(1px                      + 1px)) { .a { color: --theme(--c) } }",
            ),
            (
                "@import 'a.css' layer(a) theme(static);@page { @apply m-4; size: a4 }",
                "@import 'a.css' layer(a)              ;@page {             size: a4 }",
            ),
        ] {
            assert_eq!(mask_build_time_syntax(css).as_deref(), Some(expected));
        }
        for css in [
            "@media (--wide) { .a { color: var(--c) } }",
            "@container style(--a: b) { .a { @apply flex; } }",
            "@supports (color: --theme(--c)) { .a { color: red } }",
        ] {
            assert_eq!(mask_build_time_syntax(css), None, "{css}");
        }
    }

    #[test]
    fn functions_resolve_by_position_and_unresolved_parts_are_removed() {
        let theme = theme(TOKENS);
        for (css, expected) in [
            (
                ".a{color:theme(--color-red);fill:theme(--nope);stroke:theme(colors.red.500)}",
                Some(".a{color:var(--color-red);stroke:theme(colors.red.500)}"),
            ),
            (
                ".a{color:--alpha(--theme(--color-red) / 50%);margin:--spacing(2)}",
                Some(
                    ".a{color:color-mix(in oklab, var(--color-red) 50%, transparent);margin:calc(var(--spacing) * 2)}",
                ),
            ),
            (
                ".a{&:hover{color:--theme(--nope)}}.b{color:red}",
                Some(".a{&:hover{}}.b{color:red}"),
            ),
            (
                "@media (width >= --theme(--breakpoint-md)) { .a{color:red} }",
                Some("@media (width >= 48rem) { .a{color:red} }"),
            ),
            (
                "@media (width >= --theme(--breakpoint-nope)) { .a{color:red} } .b{}",
                Some(" .b{}"),
            ),
            (
                "@media (width >= theme(screens.md)) { .a{color:red} } .b{}",
                Some(" .b{}"),
            ),
            (
                "@media (width >= --spacing(100)) { .a{color:red} }",
                Some("@media (width >= calc(0.25rem * 100)) { .a{color:red} }"),
            ),
            (
                "@supports (width: --spacing(4)) { .a{color:red} }",
                Some("@supports (width: calc(var(--spacing) * 4)) { .a{color:red} }"),
            ),
            (
                "@import \"https://a.test/a.css\" layer(a) (width >= theme(--breakpoint-md));",
                Some("@import \"https://a.test/a.css\" layer(a) (width >= 48rem);"),
            ),
            (
                "@import \"data:text/css,@import%20%22https://a.test/a.css%22%20(width%20%3E=%20theme(--breakpoint-md));\" (height >= theme(--breakpoint-md));",
                Some(
                    "@import \"data:text/css,@import%20%22https://a.test/a.css%22%20(width%20%3E=%2048rem);\" (height >= 48rem);",
                ),
            ),
            (
                "@import \"https://a.test/a.css\" (width >= theme(--breakpoint-nope));.b{}",
                Some(".b{}"),
            ),
            (".a{@apply w-[--theme(--color-red)]}", None),
            (".a{content:'--theme(--nope)'}", None),
        ] {
            assert_eq!(
                theme.lower_css_functions(css).unwrap().as_deref(),
                expected,
                "{css}"
            );
        }
        assert_eq!(
            theme
                .lower_css_functions(".a{color:--theme(nope)}")
                .unwrap_err()
                .offset(),
            9
        );
    }

    #[test]
    fn token_values_resolve_once_and_conditions_follow_references() {
        let theme = theme(&format!(
            "{TOKENS} @theme {{ --radius-a: --spacing(4); --breakpoint-a: --theme(--breakpoint-md);\
             --breakpoint-b: calc(theme(--breakpoint-a) + 1px); --loop: var(--loop); --gone: --theme(--nope, initial); }}"
        ));
        let value = |name| theme.token_property(name).unwrap().value.value.as_str();
        assert_eq!(value("--radius-a"), "calc(var(--spacing) * 4)");
        assert_eq!(value("--breakpoint-a"), "var(--breakpoint-md)");
        assert_eq!(value("--gone"), "--theme(--nope, initial)");
        let condition = |name| theme.condition_value(theme.token_property(name).unwrap());
        assert_eq!(
            theme
                .lower_css_functions("@media (width >= --theme(--breakpoint-a)) { .a{top:0} }")
                .unwrap()
                .as_deref(),
            Some("@media (width >= 48rem) { .a{top:0} }")
        );
        assert_eq!(condition("--breakpoint-b"), "calc(48rem + 1px)");
        assert_eq!(condition("--loop"), "var(--loop)");
    }

    #[test]
    fn runtime_color_mixes_in_style_rules_receive_fallbacks() {
        let theme = theme("@theme { --color-red: red; }");
        let mix = "color-mix(in oklab, var(--color-red) 50%, transparent)";
        let fallback = format!(
            "color:color-mix(in srgb, red 50%, transparent);@supports (color:color-mix(in lab,red,red)){{color:{mix};}}"
        );
        for (css, expected) in [
            (
                format!(".a{{color:{mix};top:0}}"),
                format!(".a{{{fallback}top:0}}"),
            ),
            (
                format!("@media print{{.a{{color:{mix}}}}}"),
                format!("@media print{{.a{{{fallback}}}}}"),
            ),
            (
                format!("@keyframes k{{to{{color:{mix}}}}}"),
                format!("@keyframes k{{to{{color:{mix}}}}}"),
            ),
            (
                format!("@supports (color:color-mix(in lab,red,red)){{.a{{color:{mix}}}}}"),
                format!("@supports (color:color-mix(in lab,red,red)){{.a{{color:{mix}}}}}"),
            ),
        ] {
            let lowered = theme.lower_authored_css(&css).unwrap();
            assert_eq!(lowered.as_deref().unwrap_or(&css), expected);
        }
    }
}
