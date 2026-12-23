//! Lossless rule occurrences and conservative declaration scheduling.
//!
//! Parsing preserves opaque syntax. Optimization crosses only declaration blocks
//! whose property effects are understood. Conditional and registration rules remain
//! barriers. [`CssRule::parse`] records source ranges, [`optimize_rules`] merges and
//! schedules rules, [`stylesheet_fragments`] splits transportable fragments, and
//! [`split_cascade`] separates declarations by importance and specificity.

use std::collections::BTreeMap;
use std::ops::Range;

use cssparser::{ParseError, Parser, Token};
use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use crate::{
    NestingContext, Specificity, csswg_formal_syntax, declaration_ranges, parse_scope_prelude,
    properties_interfere, selector_list_branches, selector_specificities,
};

/// One rule occurrence in a stylesheet, independent of its content identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CssRule {
    /// Original UTF-8 byte range. Merging expands it to cover contributing occurrences.
    pub range: Range<usize>,
    /// Lossless selector, at-rule header, or complete statement.
    pub prelude: LeanStr,
    /// Contents of a brace block, when present.
    pub body: Option<LeanStr>,
}

impl CssRule {
    /// Serializes a rule without changing tokens or whitespace.
    pub fn to_css(&self) -> LeanStr {
        self.body.as_ref().map_or_else(
            || self.prelude.clone(),
            |body| format_args!("{}{{{body}}}", self.prelude).to_lean_str(),
        )
    }

    /// Parses top-level occurrences while preserving nested blocks as indivisible units.
    ///
    /// # Errors
    ///
    /// Returns the start byte of the block contents if nested-block parsing fails.
    pub fn parse(css: &str) -> Result<Vec<Self>, usize> {
        let mut parser = Parser::new(css);
        let mut start = 0;
        let mut rules = Vec::new();
        while let Ok(token) = parser.next_including_whitespace_and_comments() {
            if matches!(token, Token::CurlyBracketBlock) {
                let body_start = parser.position().byte_index();
                let body_end = parser
                    .parse_nested_block(|nested| {
                        while nested.next_including_whitespace_and_comments().is_ok() {}
                        Ok::<_, ParseError<()>>(nested.position().byte_index())
                    })
                    .map_err(|_| body_start)?;
                let end = parser.position().byte_index();
                rules.push(Self {
                    range: start..end,
                    prelude: css[start..body_start - 1].into(),
                    body: Some(css[body_start..body_end].into()),
                });
                start = end;
            } else if matches!(token, Token::Semicolon) {
                let end = parser.position().byte_index();
                rules.push(Self {
                    range: start..end,
                    prelude: css[start..end].into(),
                    body: None,
                });
                start = end;
            }
        }
        if start < css.len() {
            rules.push(Self {
                range: start..css.len(),
                prelude: css[start..].into(),
                body: None,
            });
        }
        Ok(rules)
    }

    /// Returns understood declarations for a simple generated class rule.
    /// Arbitrary selectors and nested syntax conservatively block scheduling.
    pub fn declarations(&self) -> Option<Vec<Declaration>> {
        let mut selector = Parser::new(self.prelude.trim());
        if !matches!(selector.next().ok()?, Token::Delim('.'))
            || !matches!(selector.next().ok()?, Token::Ident(_))
            || !selector.is_exhausted()
        {
            return None;
        }
        Declaration::parse(self.body.as_deref()?)
    }
}

/// A declaration with its original token spelling and property effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Declaration {
    /// Standard properties are lowercase; custom properties preserve case.
    pub property: LeanStr,
    /// Complete declaration without its terminating semicolon.
    pub css: LeanStr,
}

impl Declaration {
    /// Parses flat declaration lists. Unsupported syntax is an optimization barrier.
    pub fn parse(css: &str) -> Option<Vec<Self>> {
        declaration_ranges(css)
            .into_iter()
            .filter_map(|range| {
                let text = css[range].trim();
                (!text.is_empty()).then_some(text)
            })
            .map(|text| {
                let mut parser = Parser::new(text);
                let Token::Ident(name) = parser.next().ok()? else {
                    return None;
                };
                let property = if name.starts_with("--") {
                    name.to_lean_string()
                } else {
                    name.to_lean_string().to_ascii_lowercase()
                };
                if !property.starts_with("--") && csswg_formal_syntax(&property).is_none() {
                    return None;
                }
                if !matches!(parser.next().ok()?, Token::Colon) {
                    return None;
                }
                while let Ok(token) = parser.next() {
                    if matches!(token, Token::CurlyBracketBlock | Token::AtKeyword(_)) {
                        return None;
                    }
                }
                Some(Self {
                    property: (property).into(),
                    css: text.into(),
                })
            })
            .collect()
    }

    /// Whether swapping these declarations could change a cascaded property.
    pub fn interferes(&self, other: &Self) -> bool {
        if self.property.starts_with("--") || other.property.starts_with("--") {
            return self.property == other.property;
        }
        properties_interfere(&self.property, &other.property)
    }
}

/// Orders declarations by property name where adjacent declarations do not interfere.
fn schedule_declarations(declarations: &mut [Declaration]) {
    for index in 1..declarations.len() {
        let mut cursor = index;
        while cursor > 0
            && declarations[cursor].property < declarations[cursor - 1].property
            && !declarations[cursor].interferes(&declarations[cursor - 1])
        {
            declarations.swap(cursor - 1, cursor);
            cursor -= 1;
        }
    }
}

/// Optimizes understood rule lists using a bounded look-back window. Unknown
/// selectors, at-rules and overlapping properties retain their reference order.
pub fn optimize_rules(rules: &mut Vec<CssRule>) {
    optimize_nested(rules, 0);
}

fn optimize_nested(rules: &mut Vec<CssRule>, depth: usize) {
    if depth >= 64 {
        return;
    }
    for rule in rules.iter_mut() {
        let header = rule.prelude.trim_start();
        let group = [
            "@layer ",
            "@media ",
            "@supports ",
            "@container ",
            "@scope ",
            "@starting-style",
        ]
        .iter()
        .any(|prefix| header.starts_with(prefix));
        if group {
            if let Some(body) = &rule.body
                && let Ok(mut children) = CssRule::parse(body)
            {
                optimize_nested(&mut children, depth + 1);
                rule.body = Some(children.iter().map(CssRule::to_css).collect());
            }
        } else if let Some(mut declarations) = rule.declarations() {
            schedule_declarations(&mut declarations);
            rule.body = Some(
                declarations
                    .iter()
                    .fold(LeanString::new(), |mut text, declaration| {
                        text.push_str(&declaration.css);
                        text.push(';');
                        text
                    })
                    .into(),
            );
        }
    }
    let mut index = 0;
    while index < rules.len() {
        let Some(declarations) = rules[index].declarations() else {
            index += 1;
            continue;
        };
        let mut previous = index;
        let mut merged = false;
        while previous > index.saturating_sub(64) {
            previous -= 1;
            let Some(other) = rules[previous].declarations() else {
                break;
            };
            if rules[previous].body == rules[index].body {
                // A comma list is safe for the plain class selectors accepted above.
                if rules[previous].prelude.trim() != rules[index].prelude.trim() {
                    rules[previous].prelude = format_args!(
                        "{},{}",
                        rules[previous].prelude.trim(),
                        rules[index].prelude.trim()
                    )
                    .to_lean_str();
                }
                rules[previous].range.end = rules[index].range.end;
                rules.remove(index);
                merged = true;
                break;
            }
            if declarations
                .iter()
                .any(|a| other.iter().any(|b| a.interferes(b)))
            {
                break;
            }
        }
        if !merged {
            index += 1;
        }
    }
}

/// One transportable rule of a stylesheet with its complete enclosing context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StylesheetFragment {
    /// The rule wrapped in every enclosing group, ready to load on its own.
    pub css: LeanString,
    /// Byte range of the rule in the original stylesheet, without its wrappers.
    pub range: Range<usize>,
    /// Headers of the enclosing groups, outermost first, such as `@layer utilities`.
    pub wrappers: Vec<LeanString>,
}

/// Splits named conditional groups into complete, independently transportable rules.
/// Anonymous layers and unknown constructs remain atomic because splitting them can
/// change their identity or interpretation. Ranges address the original stylesheet.
///
/// # Errors
///
/// Returns the start byte of the block contents if nested-block parsing fails.
pub fn stylesheet_fragments(css: &str) -> Result<Vec<StylesheetFragment>, usize> {
    fn visit(
        css: &str,
        offset: usize,
        wrappers: &[LeanString],
        depth: usize,
        output: &mut Vec<StylesheetFragment>,
    ) -> Result<(), usize> {
        for rule in CssRule::parse(css)? {
            let header = rule.prelude.trim_start();
            let splittable = ["@layer ", "@media ", "@supports ", "@container "]
                .iter()
                .any(|prefix| header.starts_with(prefix));
            if depth < 64
                && splittable
                && let Some(body) = &rule.body
                && !body.trim().is_empty()
            {
                let mut nested = wrappers.to_vec();
                nested.push((rule.prelude.clone()).into());
                visit(
                    body,
                    offset + rule.range.start + rule.prelude.len() + 1,
                    &nested,
                    depth + 1,
                    output,
                )?;
            } else {
                output.push(StylesheetFragment {
                    css: wrap_rule(wrappers, &rule.to_css()),
                    range: offset + rule.range.start..offset + rule.range.end,
                    wrappers: wrappers.to_vec(),
                });
            }
        }
        Ok(())
    }
    // Namespace bindings apply to one stylesheet, including default namespaces used
    // by selectors without a prefix. Keep that scope intact across transport modes.
    if CssRule::parse(css)?.iter().any(|rule| {
        matches!(Parser::new(&rule.prelude).next(), Ok(Token::AtKeyword(name)) if name.eq_ignore_ascii_case("namespace"))
    }) {
        return Ok(vec![StylesheetFragment {
            css: css.into(),
            range: 0..css.len(),
            wrappers: Vec::new(),
        }]);
    }
    let mut output = Vec::new();
    visit(css, 0, &[], 0, &mut output)?;
    Ok(output)
}

/// Returns `rule` inside the group headers of `wrappers`, outermost first.
pub fn wrap_rule(wrappers: &[impl AsRef<str>], rule: &str) -> LeanString {
    let mut text = LeanString::from(rule);
    for wrapper in wrappers.iter().rev() {
        text = format_args!("{}{{{text}}}", wrapper.as_ref()).to_lean_string();
    }
    text
}

/// The cascade precedence that every declaration of one [`CascadeCopy`] shares, apart
/// from its layer and source order.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CascadeKey {
    /// Whether the declarations are `!important`.
    pub important: bool,
    /// Specificity of the selector that applies the declarations.
    pub specificity: Specificity,
}

/// A copy of the rules of a fragment that keeps only the declarations of one
/// [`CascadeKey`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CascadeCopy {
    /// Importance and specificity of every declaration in the copy.
    pub key: CascadeKey,
    /// The rules of the copy, with the enclosing groups and selectors that the
    /// declarations need.
    pub css: LeanString,
}

/// Separates the declarations of `css` into one copy of its rules for each importance
/// and specificity, ordered by [`CascadeKey`].
///
/// Style rules and the groups `@media`, `@supports`, `@container`, `@layer`, `@scope`,
/// and `@starting-style` are split at every nesting depth. Each copy keeps the order of
/// its own declarations and nested rules, and omits a rule whose block becomes empty.
/// When the branches of a selector list have different specificities, the declarations
/// of the rule move to rules with the branches of each specificity, while nested style
/// rules keep the complete list, because `&` refers to all branches. A nested style
/// rule adds the largest specificity of its parent list for `&`, and a declaration
/// directly in `@scope` has zero specificity. Other at-rules, such as `@keyframes`,
/// stay whole in the normal copy with zero specificity, because importance and
/// specificity do not take part in their cascade. When every declaration has one key,
/// the only copy is `css` unchanged.
///
/// # Errors
///
/// Returns the start byte of the block contents if nested-block parsing fails.
pub fn split_cascade(css: &str) -> Result<Vec<CascadeCopy>, usize> {
    let mut pieces = Vec::new();
    cascade_pieces(
        css,
        &CascadeContext::default(),
        &mut Vec::new(),
        0,
        &mut pieces,
    )?;
    let mut copies: BTreeMap<CascadeKey, (LeanString, Vec<LeanString>)> = BTreeMap::new();
    for piece in pieces {
        let (output, open) = copies.entry(piece.key).or_default();
        let common = open
            .iter()
            .zip(&piece.path)
            .take_while(|(open, next)| open == next)
            .count();
        for _ in common..open.len() {
            output.push('}');
        }
        open.truncate(common);
        for header in &piece.path[common..] {
            output.push_str(header);
            output.push('{');
            open.push(header.clone());
        }
        output.push_str(&piece.text);
    }
    if copies.len() <= 1 {
        let key = copies.keys().next().copied().unwrap_or_default();
        return Ok(vec![CascadeCopy {
            key,
            css: css.into(),
        }]);
    }
    Ok(copies
        .into_iter()
        .map(|(key, (mut css, open))| {
            for _ in &open {
                css.push('}');
            }
            CascadeCopy { key, css }
        })
        .collect())
}

/// One item of a fragment with the cascade key of its declarations and the headers
/// that enclose it, outermost first.
struct CascadePiece {
    key: CascadeKey,
    path: Vec<LeanString>,
    text: LeanString,
}

/// The enclosing rules that decide the key of a declaration.
#[derive(Clone, Default)]
struct CascadeContext {
    /// Specificity of `&` and of the implicit selector for nested style rules, or
    /// `None` outside every style rule and `@scope`.
    nesting: Option<NestingContext>,
    /// The innermost style rule: the index of its selector in the path and its
    /// branches, grouped by specificity in order of first occurrence. Declarations
    /// replace that selector with the branches of their group when there are several
    /// groups. `None` outside style rules, where declarations have zero specificity.
    style: Option<(usize, Vec<(Specificity, LeanString)>)>,
}

/// Appends the pieces of the items in `css` to `pieces`. `path` holds the headers that
/// enclose `css`.
fn cascade_pieces(
    css: &str,
    context: &CascadeContext,
    path: &mut Vec<LeanString>,
    depth: usize,
    pieces: &mut Vec<CascadePiece>,
) -> Result<(), usize> {
    let declarations = context.nesting.is_some();
    let mut rules = CssRule::parse(css)?.into_iter().peekable();
    while let Some(rule) = rules.next() {
        let header = rule.prelude.trim_start();
        // A custom property can hold a `{}` block, which the rule parser reads as a body
        // and ends there. The rest of the declaration follows as the next item.
        let custom_property = declarations
            && header.starts_with("--")
            && matches!(Parser::new(header).next(), Ok(Token::Ident(_)));
        let Some(body) = rule.body.as_deref().filter(|_| !custom_property) else {
            let mut text = rule.to_css().to_lean_string();
            if custom_property && let Some(next) = rules.next_if(|next| next.body.is_none()) {
                text.push_str(&next.prelude);
            }
            let important = declarations && is_important(&text);
            push_declaration(context, path, important, text, pieces);
            continue;
        };
        let group = [
            "@layer ",
            "@media ",
            "@supports ",
            "@container ",
            "@scope",
            "@starting-style",
        ]
        .iter()
        .any(|prefix| header.starts_with(prefix));
        let style = !header.starts_with('@');
        if depth >= 64 || !(group || style) {
            pieces.push(CascadePiece {
                key: CascadeKey::default(),
                path: path.clone(),
                text: rule.to_css().to_lean_string(),
            });
            continue;
        }
        let inner = if style {
            style_context(&rule.prelude, context, path.len())
        } else if header.starts_with("@scope") {
            let start = parse_scope_prelude(&rule.prelude)
                .and_then(|scope| scope.start)
                .map_or(Specificity::default(), |start| {
                    selector_specificities(start, context.nesting.unwrap_or(NestingContext::TOP))
                        .into_iter()
                        .max()
                        .unwrap_or_default()
                });
            CascadeContext {
                nesting: Some(NestingContext {
                    ampersand: start,
                    implicit: Specificity::default(),
                }),
                style: None,
            }
        } else {
            context.clone()
        };
        path.push(rule.prelude.to_lean_string());
        cascade_pieces(body, &inner, path, depth + 1, pieces)?;
        path.pop();
    }
    Ok(())
}

/// Appends the pieces of the declaration `text` for each specificity of the
/// innermost style rule in `context`.
fn push_declaration(
    context: &CascadeContext,
    path: &[LeanString],
    important: bool,
    text: LeanString,
    pieces: &mut Vec<CascadePiece>,
) {
    let Some((index, groups)) = &context.style else {
        pieces.push(CascadePiece {
            key: CascadeKey {
                important,
                specificity: Specificity::default(),
            },
            path: path.to_vec(),
            text,
        });
        return;
    };
    for (specificity, selector) in groups {
        let mut path = path.to_vec();
        if groups.len() > 1 {
            path[*index].clone_from(selector);
        }
        pieces.push(CascadePiece {
            key: CascadeKey {
                important,
                specificity: *specificity,
            },
            path,
            text: text.clone(),
        });
    }
}

/// Returns the context inside the style rule with the selector `prelude`, which will
/// be at `index` in the path.
fn style_context(prelude: &str, context: &CascadeContext, index: usize) -> CascadeContext {
    let nesting = context.nesting.unwrap_or(NestingContext::TOP);
    let mut groups: Vec<(Specificity, Vec<&str>)> = Vec::new();
    for (branch, specificity) in selector_list_branches(prelude)
        .into_iter()
        .zip(selector_specificities(prelude, nesting))
    {
        match groups.iter_mut().find(|(group, _)| *group == specificity) {
            Some((_, members)) => members.push(branch),
            None => groups.push((specificity, vec![branch])),
        }
    }
    let parent = groups
        .iter()
        .map(|(specificity, _)| *specificity)
        .max()
        .unwrap_or_default();
    CascadeContext {
        nesting: Some(NestingContext::nested(parent)),
        style: Some((
            index,
            groups
                .into_iter()
                .map(|(specificity, members)| (specificity, members.join(",").into()))
                .collect(),
        )),
    }
}

/// Whether a declaration, with or without its semicolon, ends with `!important`.
#[must_use]
pub fn is_important(declaration: &str) -> bool {
    let mut parser = Parser::new(declaration);
    let mut previous_bang = false;
    let mut important = false;
    while let Ok(token) = parser.next() {
        if matches!(token, Token::Semicolon) {
            continue;
        }
        important = previous_bang
            && matches!(token, Token::Ident(name) if name.eq_ignore_ascii_case("important"));
        previous_bang = matches!(token, Token::Delim('!'));
    }
    important
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn namespace_bindings_keep_the_entire_stylesheet_in_one_fragment() {
        let css = "/* scope */ @NAMESPACE svg url(http://www.w3.org/2000/svg); svg|a{fill:red}.x{color:blue}";
        assert_eq!(
            stylesheet_fragments(css).unwrap(),
            vec![StylesheetFragment {
                css: css.into(),
                range: 0..css.len(),
                wrappers: Vec::new(),
            }]
        );
    }

    fn copies(css: &str) -> Vec<(bool, [u32; 3], String)> {
        split_cascade(css)
            .unwrap()
            .into_iter()
            .map(|copy| {
                let Specificity {
                    ids,
                    classes,
                    types,
                } = copy.key.specificity;
                (
                    copy.key.important,
                    [ids, classes, types],
                    copy.css.to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn cascade_split_keeps_each_copy_in_order_at_every_depth() {
        assert_eq!(
            copies(
                ".a{color:red!important;margin:0;&:hover{color:blue ! IMPORTANT}padding:1px}@media x{.b{--x:{a:1}!important;width:1px}}"
            ),
            [
                (
                    false,
                    [0, 1, 0],
                    ".a{margin:0;padding:1px}@media x{.b{width:1px}}".to_owned()
                ),
                (
                    true,
                    [0, 1, 0],
                    ".a{color:red!important;}@media x{.b{--x:{a:1}!important;}}".to_owned()
                ),
                (
                    true,
                    [0, 2, 0],
                    ".a{&:hover{color:blue ! IMPORTANT}}".to_owned()
                ),
            ]
        );
        let unchanged = ".a{content:'!';color:red}";
        assert_eq!(
            copies(unchanged),
            [(false, [0, 1, 0], unchanged.to_owned())]
        );
        let keyframes = "@keyframes k{from{color:red!important}}";
        assert_eq!(
            copies(keyframes),
            [(false, [0, 0, 0], keyframes.to_owned())]
        );
    }

    #[test]
    fn cascade_split_separates_branches_by_specificity_and_keeps_nesting_whole() {
        assert_eq!(
            copies(".a,.b:hover,.c{color:red;.d &{margin:0}}@scope (#s){width:0;.e{top:0}}"),
            [
                (false, [0, 0, 0], "@scope (#s){width:0;}".to_owned()),
                (
                    false,
                    [0, 1, 0],
                    ".a,.c{color:red;}@scope (#s){.e{top:0}}".to_owned()
                ),
                (false, [0, 2, 0], ".b:hover{color:red;}".to_owned()),
                (
                    false,
                    [0, 3, 0],
                    ".a,.b:hover,.c{.d &{margin:0}}".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn fragments_keep_anonymous_layers_and_unknown_groups_atomic() {
        let css = "@layer a,b;@layer a{@media screen{.a{color:red}.b{color:blue}}}@layer{.a{color:red}.b{color:blue}}";
        let parts = stylesheet_fragments(css).unwrap();
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[1].css, "@layer a{@media screen{.a{color:red}}}");
        assert_eq!(parts[1].wrappers, ["@layer a", "@media screen"]);
        assert_eq!(parts[3].css, "@layer{.a{color:red}.b{color:blue}}");
        assert_eq!(&css[parts[1].range.clone()], ".a{color:red}");
    }

    #[test]
    fn occurrences_roundtrip_opaque_syntax_and_unicode() {
        for css in [
            "",
            "@layer base;",
            "/* 🧭 */.x{content:'}';color:red;}\n",
            "@unknown x{.y{a:b}}",
            ".x{color:red}.x{color:blue}.x{color:red}",
        ] {
            assert_eq!(
                CssRule::parse(css)
                    .unwrap()
                    .iter()
                    .map(CssRule::to_css)
                    .collect::<LeanString>(),
                css
            );
        }
    }

    fn optimize(css: &str) -> LeanString {
        let mut rules = CssRule::parse(css).unwrap();
        optimize_rules(&mut rules);
        rules.iter().map(CssRule::to_css).collect()
    }

    #[test]
    fn conflicting_occurrences_and_fallbacks_survive() {
        let css = ".x{color:red;}.x{color:blue;}.x{color:red;}";
        assert_eq!(optimize(css), css);
        let css =
            ".x{margin-left:2px;margin:1px;margin-inline-start:3px;color:red;color:var(--x);}";
        let optimized = optimize(css);
        assert!(optimized.find("margin-left").unwrap() < optimized.find("margin:1px").unwrap());
        assert!(optimized.find("margin:1px").unwrap() < optimized.find("margin-inline").unwrap());
        assert!(optimized.find("color:red").unwrap() < optimized.find("color:var").unwrap());
    }

    #[test]
    fn independent_rules_share_declarations_without_crossing_conditions() {
        assert_eq!(
            optimize(".a{color:red}.b{width:1px}.c{color:red}"),
            ".a,.c{color:red;}.b{width:1px;}"
        );
        let css = ".a:hover{color:red}.a:focus{color:blue}.a:hover{color:red}";
        assert_eq!(optimize(css), css);
        assert_eq!(
            optimize(".a{future-prop:x}.b{color:red}.c{future-prop:x}"),
            ".a{future-prop:x}.b{color:red;}.c{future-prop:x}"
        );
    }

    fn cascade(css: &str, classes: &[&str]) -> BTreeMap<LeanStr, LeanStr> {
        let mut result = BTreeMap::new();
        for rule in CssRule::parse(css).unwrap() {
            if rule
                .prelude
                .split(',')
                .any(|selector| classes.contains(&selector.trim().trim_start_matches('.')))
            {
                for declaration in Declaration::parse(rule.body.as_deref().unwrap()).unwrap() {
                    result.insert(declaration.property, declaration.css);
                }
            }
        }
        result
    }

    proptest::proptest! {
        #[test]
        fn scheduling_preserves_every_class_combination(values in proptest::collection::vec((0u8..3, 0u8..3, 0u8..9), 0..25)) {
            let names = ["a", "b", "c"];
            let properties = ["color", "width", "height"];
            let css = values.into_iter().fold(LeanString::new(), |mut css, (class, property, value)| {
                use std::fmt::Write;
                write!(css, ".{}{{{}:{}px;}}", names[class as usize], properties[property as usize], value).unwrap();
                css
            });
            let optimized = optimize(&css);
            for mask in 0..8 {
                let classes: Vec<_> = names.iter().enumerate().filter_map(|(index, name)| (mask & (1 << index) != 0).then_some(*name)).collect();
                proptest::prop_assert_eq!(cascade(&css, &classes), cascade(&optimized, &classes));
            }
        }
    }

    fn optimize_nested_css(css: &str) -> LeanString {
        let mut rules = CssRule::parse(css).unwrap();
        optimize_nested(&mut rules, 0);
        rules.iter().map(CssRule::to_css).collect()
    }

    /// Declarations are re-serialized with one trailing semicolon each, and a group
    /// rule is recursed into instead of being read as declarations.
    #[test]
    fn optimize_nested_normalizes_declarations_and_recurses_into_groups() {
        assert_eq!(optimize_nested_css(".a{color:red}"), ".a{color:red;}");
        assert_eq!(
            optimize_nested_css("@media x{.a{color:red}}"),
            "@media x{.a{color:red;}}"
        );
        assert_eq!(
            optimize_nested_css("@layer a;.b{color:red}"),
            "@layer a;.b{color:red;}"
        );
        assert_eq!(
            optimize_nested_css(".x{color:red;color:blue;}"),
            ".x{color:red;color:blue;}"
        );
    }

    /// Rules with equal bodies merge into a comma list at the earlier position, the
    /// backward search stops at an interfering declaration, and a group rule blocks it.
    #[test]
    fn optimize_nested_merges_equal_bodies_within_the_interference_window() {
        assert_eq!(
            optimize_nested_css(".a{color:red}.b{padding:0}.c{color:red}"),
            ".a,.c{color:red;}.b{padding:0;}"
        );
        assert_eq!(
            optimize_nested_css(".a{color:red}.b{color:blue}.c{color:red}"),
            ".a{color:red;}.b{color:blue;}.c{color:red;}"
        );
        assert_eq!(
            optimize_nested_css(".a{color:red}@media x{.b{padding:0}}.c{color:red}"),
            ".a{color:red;}@media x{.b{padding:0;}}.c{color:red;}"
        );
    }

    /// The backward search is bounded to 64 rules, so a duplicate body further away
    /// stays a separate occurrence.
    #[test]
    fn optimize_nested_merges_only_within_its_lookback_window() {
        let fillers = |count: usize| {
            (0..count).fold(LeanString::new(), |mut css, index| {
                use std::fmt::Write;
                write!(css, ".f{index}{{--v{index}:{index};}}").unwrap();
                css
            })
        };
        let near = format_args!(".a{{color:red}}{}.dup{{color:red}}", fillers(63)).to_lean_string();
        let optimized = optimize_nested_css(&near);
        assert!(
            optimized.contains(".a,.dup{color:red;}"),
            "distance 64 must merge: {optimized}"
        );
        let far = format_args!(".a{{color:red}}{}.dup{{color:red}}", fillers(64)).to_lean_string();
        let optimized = optimize_nested_css(&far);
        assert!(
            optimized.contains(".a{color:red;}") && optimized.contains(".dup{color:red;}"),
            "distance 65 must stay separate: {optimized}"
        );
    }

    /// Recursion stops past the documented depth: one level inside the limit still
    /// merges the equal bodies, one level past it leaves the authored text alone.
    #[test]
    fn optimize_nested_stops_at_the_depth_limit() {
        let body = ".a{color:red}.b{color:red}";
        let shallow =
            format_args!("{}{}{}", "@media a{".repeat(63), body, "}".repeat(63)).to_lean_string();
        assert!(
            optimize_nested_css(&shallow).contains(".a,.b{color:red;}"),
            "at the limit the inner rules are optimized"
        );
        let deep =
            format_args!("{}{}{}", "@media a{".repeat(64), body, "}".repeat(64)).to_lean_string();
        assert_eq!(
            optimize_nested_css(&deep),
            deep,
            "past the limit nothing inside is rewritten"
        );
    }
}
