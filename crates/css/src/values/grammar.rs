//! Matches CSS values against the formal value syntax that Webref publishes.
//!
//! [`matches_property`] is the entry point. It decides values that Lightning CSS cannot
//! parse: the syntax of the property, and of each type that it uses, comes from the
//! generated Webref tables. The module only implements the notation of those syntaxes
//! and the types that Webref describes in prose, such as `<length>` and
//! `<custom-ident>`.
//!
//! The syntaxes follow specification drafts, so a match does not prove that a released
//! browser supports the value. The matcher does not check rules that a specification
//! states only in prose.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, OnceLock, RwLock};

use cssparser::{ParseError, Parser, Token};
use lightningcss::traits::Parse;
use lightningcss::values::angle::{Angle, AnglePercentage};
use lightningcss::values::color::CssColor;
use lightningcss::values::image::Image;
use lightningcss::values::length::{Length, LengthPercentage};
use lightningcss::values::number::CSSNumber;
use lightningcss::values::percentage::Percentage;
use lightningcss::values::time::Time;

use super::domain::is_css_wide_keyword;
use super::syntax::MATH_FUNCTIONS;
use super::webref::{WEBREF_TYPES, webref_property};
use crate::functions::find_css_functions;

/// Syntaxes that are accepted in addition to the Webref syntax of the same type.
///
/// - `calc-size()` uses the `size` keyword in its calculation, which Webref describes
///   only in prose.
/// - Browsers implement `contrast-color()` with one color.
/// - `light-dark()` also takes images where an image is expected.
const SUPPLEMENTS: &[(&str, &str)] = &[
    (
        "calc-size()",
        "calc-size( <calc-size-basis> , <size-calculation> )",
    ),
    ("contrast-color()", "contrast-color( <color> )"),
    (
        "image",
        "light-dark( [ <image> | none ] , [ <image> | none ] )",
    ),
];

/// Math functions that Lightning CSS does not parse, in addition to [`MATH_FUNCTIONS`].
const UNTYPED_MATH_FUNCTIONS: &[&str] = &["progress", "random"];

/// Functions without arguments that stand for an integer.
const TREE_COUNTING_FUNCTIONS: &[&str] = &["sibling-index", "sibling-count"];

/// Whether `value` matches the Webref syntax of `property`.
///
/// Returns `false` for a property without a Webref syntax, and for a malformed value.
/// CSS-wide keywords match only where the syntax names them.
pub(super) fn matches_property(property: &str, value: &str) -> bool {
    let Some(syntax) = webref_property(property).and_then(|found| parsed_syntax(found.syntax))
    else {
        return false;
    };
    let Some(tokens) = tokenize(value) else {
        return false;
    };
    if tokens.is_empty() {
        return false;
    }
    let mut matcher = Matcher {
        source: value,
        tokens: &tokens,
        memo: HashMap::new(),
    };
    matcher.ends(syntax, 0).contains(&tokens.len())
}

/// One node of a parsed value definition syntax.
#[derive(Debug)]
enum Syntax {
    /// A keyword, compared ASCII case-insensitively.
    Keyword(&'static str),
    /// A function name with its opening parenthesis. The arguments and the closing
    /// parenthesis follow in the surrounding [`Syntax::Sequence`].
    Function(&'static str),
    /// A delimiter or bracket that the value contains literally.
    Literal(char),
    /// A comma, which the value omits when the terms on one of its sides are omitted.
    Comma,
    /// A type such as `<length [0,∞]>` or `<circle()>`.
    Type {
        /// Name without angle brackets. Functional types end with `()`.
        name: &'static str,
        /// Inclusive range for a literal number.
        range: Option<Range>,
    },
    /// The syntax of another property, such as `<'width'>`.
    Property(&'static str),
    /// Terms in the given order.
    Sequence(Vec<Self>),
    /// `&&`: all terms in any order.
    AllOf(Vec<Self>),
    /// `||`: one or more terms in any order.
    AnyOf(Vec<Self>),
    /// `|`: exactly one term.
    OneOf(Vec<Self>),
    /// A repeated term.
    Repeat {
        /// The repeated term.
        term: Box<Self>,
        /// Smallest number of occurrences.
        min: usize,
        /// Largest number of occurrences, or `None` for no limit.
        max: Option<usize>,
        /// Whether commas separate the occurrences.
        commas: bool,
    },
    /// `[ … ]!`: a group that must match at least one token.
    NonEmpty(Box<Self>),
}

/// Inclusive bounds of a numeric type.
#[derive(Clone, Copy, Debug)]
struct Range {
    /// Lower bound in the unit that the syntax writes.
    min: f32,
    /// Upper bound in the unit that the syntax writes.
    max: f32,
}

impl Range {
    /// Parses the text between the brackets, such as `0,∞` or `0deg,90deg`.
    fn parse(text: &str) -> Option<Self> {
        let bound = |text: &str| match text.trim() {
            "∞" | "+∞" => Some(f32::INFINITY),
            "-∞" | "−∞" => Some(f32::NEG_INFINITY),
            number => number
                .trim_end_matches(|character: char| {
                    character.is_ascii_alphabetic() || character == '%'
                })
                .parse()
                .ok(),
        };
        let (min, max) = text.split_once(',')?;
        Some(Self {
            min: bound(min)?,
            max: bound(max)?,
        })
    }

    /// Whether `value` is within the bounds. `unit_is_known` is false when the value
    /// may use another unit than the bounds, so that only its sign can be compared.
    fn contains(self, value: f32, unit_is_known: bool) -> bool {
        if unit_is_known {
            return (self.min..=self.max).contains(&value);
        }
        !(self.min == 0.0 && value < 0.0 || self.max == 0.0 && value > 0.0)
    }
}

/// Returns the parsed form of a syntax from the Webref tables or from [`SUPPLEMENTS`],
/// or `None` when the syntax uses notation that [`SyntaxParser`] does not support.
///
/// Each syntax is parsed once and kept for the lifetime of the process.
fn parsed_syntax(text: &'static str) -> Option<&'static Syntax> {
    type Parsed = HashMap<&'static str, &'static OnceLock<Option<Syntax>>>;
    static PARSED: LazyLock<RwLock<Parsed>> = LazyLock::new(RwLock::default);

    let known = PARSED
        .read()
        .ok()
        .and_then(|parsed| parsed.get(text).copied());
    let cell = match known {
        Some(cell) => cell,
        None => PARSED
            .write()
            .ok()?
            .entry(text)
            .or_insert_with(|| Box::leak(Box::default())),
    };
    cell.get_or_init(|| SyntaxParser { rest: text }.parse())
        .as_ref()
}

/// Recursive-descent parser for the CSS value definition syntax.
struct SyntaxParser {
    /// Syntax text that is not parsed yet.
    rest: &'static str,
}

impl SyntaxParser {
    /// Parses the complete text.
    fn parse(mut self) -> Option<Syntax> {
        let syntax = self.alternatives()?;
        self.skip_whitespace();
        self.rest.is_empty().then_some(syntax)
    }

    fn skip_whitespace(&mut self) {
        self.rest = self.rest.trim_start();
    }

    /// Consumes `text` after optional whitespace.
    fn eat(&mut self, text: &str) -> bool {
        self.skip_whitespace();
        self.rest
            .strip_prefix(text)
            .map(|rest| self.rest = rest)
            .is_some()
    }

    /// Parses terms joined by `|`, the combinator with the lowest precedence.
    fn alternatives(&mut self) -> Option<Syntax> {
        let mut terms = vec![self.any_of()?];
        while self.eat("|") {
            terms.push(self.any_of()?);
        }
        Some(single_or(terms, Syntax::OneOf))
    }

    /// Parses terms joined by `||`.
    fn any_of(&mut self) -> Option<Syntax> {
        let mut terms = vec![self.all_of()?];
        while self.eat("||") {
            terms.push(self.all_of()?);
        }
        Some(single_or(terms, Syntax::AnyOf))
    }

    /// Parses terms joined by `&&`.
    fn all_of(&mut self) -> Option<Syntax> {
        let mut terms = vec![self.sequence()?];
        while self.eat("&&") {
            terms.push(self.sequence()?);
        }
        Some(single_or(terms, Syntax::AllOf))
    }

    /// Parses juxtaposed terms. A function continues until its closing parenthesis, so
    /// its arguments may use every combinator.
    fn sequence(&mut self) -> Option<Syntax> {
        let mut terms = Vec::new();
        loop {
            self.skip_whitespace();
            match self.rest.chars().next() {
                None | Some('|' | '&' | ']' | ')') => break,
                Some(_) => terms.push(self.repeated_term()?),
            }
        }
        (!terms.is_empty()).then(|| single_or(terms, Syntax::Sequence))
    }

    /// Parses one term and the multipliers that follow it.
    fn repeated_term(&mut self) -> Option<Syntax> {
        let mut term = self.term()?;
        loop {
            let (min, max, commas) = match self.rest.chars().next() {
                Some('*') => (0, None, false),
                Some('+') => (1, None, false),
                Some('?') => (0, Some(1), false),
                Some('#') => {
                    if self.rest[1..].starts_with('{') {
                        self.rest = &self.rest[1..];
                        let (min, max) = self.counts()?;
                        term = repeat(term, min, max, true);
                        continue;
                    }
                    (1, None, true)
                }
                Some('{') => {
                    let (min, max) = self.counts()?;
                    term = repeat(term, min, max, false);
                    continue;
                }
                Some('!') => {
                    self.rest = &self.rest[1..];
                    term = Syntax::NonEmpty(Box::new(term));
                    continue;
                }
                _ => return Some(term),
            };
            self.rest = &self.rest[1..];
            term = repeat(term, min, max, commas);
        }
    }

    /// Parses `{n}`, `{min,}`, or `{min,max}`.
    fn counts(&mut self) -> Option<(usize, Option<usize>)> {
        let (counts, rest) = self.rest.strip_prefix('{')?.split_once('}')?;
        self.rest = rest;
        Some(match counts.split_once(',') {
            None => {
                let count = counts.trim().parse().ok()?;
                (count, Some(count))
            }
            Some((min, max)) if max.trim().is_empty() => (min.trim().parse().ok()?, None),
            Some((min, max)) => (min.trim().parse().ok()?, Some(max.trim().parse().ok()?)),
        })
    }

    /// Parses one term without multipliers.
    fn term(&mut self) -> Option<Syntax> {
        if self.eat("[") {
            let group = self.alternatives()?;
            return self.eat("]").then_some(group);
        }
        if let Some(rest) = self.rest.strip_prefix("<'") {
            let (name, rest) = rest.split_once('\'')?;
            self.rest = rest.split_once('>')?.1;
            return Some(Syntax::Property(name));
        }
        if let Some(rest) = self.rest.strip_prefix('<') {
            let (body, rest) = rest.split_once('>')?;
            self.rest = rest;
            let (name, range) = match body.split_once('[') {
                Some((name, range)) => (name, Some(Range::parse(range.trim_end_matches(']'))?)),
                None => (body, None),
            };
            return Some(Syntax::Type {
                name: name.trim(),
                range,
            });
        }
        if let Some(rest) = self.rest.strip_prefix('\'') {
            let (literal, rest) = rest.split_once('\'')?;
            self.rest = rest;
            let mut characters = literal.chars();
            let character = characters.next()?;
            return characters
                .next()
                .is_none()
                .then_some(Syntax::Literal(character));
        }
        if self.eat("(") {
            return self.parenthesized(Syntax::Literal('('));
        }
        let length = self
            .rest
            .find(|character: char| {
                !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
            })
            .unwrap_or(self.rest.len());
        if length == 0 {
            let character = self.rest.chars().next()?;
            self.rest = &self.rest[character.len_utf8()..];
            return match character {
                ',' => Some(Syntax::Comma),
                '/' | ':' | '=' => Some(Syntax::Literal(character)),
                _ => None,
            };
        }
        let (word, rest) = self.rest.split_at(length);
        self.rest = rest;
        if let Some(rest) = self.rest.strip_prefix('(') {
            self.rest = rest;
            return self.parenthesized(Syntax::Function(word));
        }
        Some(Syntax::Keyword(word))
    }

    /// Parses the contents and the closing parenthesis of the block that `open` starts.
    fn parenthesized(&mut self, open: Syntax) -> Option<Syntax> {
        let mut terms = vec![open];
        if !self.eat(")") {
            terms.push(self.alternatives()?);
            if !self.eat(")") {
                return None;
            }
        }
        terms.push(Syntax::Literal(')'));
        Some(Syntax::Sequence(terms))
    }
}

/// Returns the only term, or `combine` applied to several terms.
fn single_or(mut terms: Vec<Syntax>, combine: fn(Vec<Syntax>) -> Syntax) -> Syntax {
    if terms.len() == 1 {
        terms.remove(0)
    } else {
        combine(terms)
    }
}

fn repeat(term: Syntax, min: usize, max: Option<usize>, commas: bool) -> Syntax {
    Syntax::Repeat {
        term: Box::new(term),
        min,
        max,
        commas,
    }
}

/// One token of a value. The tokens inside a block follow its opening token.
struct ValueToken<'a> {
    /// The token without its block contents.
    token: Token<'a>,
    /// Byte offset of the token in the value.
    start: usize,
    /// Byte offset after the token, or after the closing delimiter for a block.
    end: usize,
    /// Index after the token, or after the closing token for a block.
    next: usize,
    /// Whether whitespace or a comment precedes the token.
    spaced: bool,
}

/// Splits `value` into tokens. Returns `None` for a bad token, a closing delimiter
/// without an opening one, or an unclosed block.
fn tokenize(value: &str) -> Option<Vec<ValueToken<'_>>> {
    let mut tokens = Vec::new();
    tokenize_block(&mut Parser::new(value), value, &mut tokens).then_some(tokens)
}

/// Appends the tokens that `parser` reads from `source`. Returns whether all of them
/// are well formed.
fn tokenize_block<'a>(
    parser: &mut Parser<'a>,
    source: &'a str,
    tokens: &mut Vec<ValueToken<'a>>,
) -> bool {
    let mut spaced = false;
    loop {
        let start = parser.position().byte_index();
        let Ok(token) = parser.next_including_whitespace_and_comments().cloned() else {
            return true;
        };
        let close = match &token {
            Token::WhiteSpace(_) | Token::Comment(_) => {
                spaced = true;
                continue;
            }
            Token::Function(_) | Token::ParenthesisBlock => Some((Token::CloseParenthesis, ')')),
            Token::SquareBracketBlock => Some((Token::CloseSquareBracket, ']')),
            Token::CurlyBracketBlock => Some((Token::CloseCurlyBracket, '}')),
            token if token.is_parse_error() => return false,
            _ => None,
        };
        let index = tokens.len();
        tokens.push(ValueToken {
            token,
            start,
            end: parser.position().byte_index(),
            next: index + 1,
            spaced,
        });
        spaced = false;
        if let Some((close, delimiter)) = close {
            let mut well_formed = false;
            let nested: Result<(), ParseError<()>> = parser.parse_nested_block(|inner| {
                well_formed = tokenize_block(inner, source, tokens);
                Ok(())
            });
            let end = parser.position().byte_index();
            if !well_formed || nested.is_err() || !source[..end].ends_with(delimiter) {
                return false;
            }
            let next = tokens.len() + 1;
            tokens.push(ValueToken {
                token: close,
                start: end - 1,
                end,
                next,
                spaced: false,
            });
            tokens[index].end = end;
            tokens[index].next = next;
        }
    }
}

/// Matches syntaxes against the tokens of one value.
///
/// A syntax can match several token runs from one position, so each method returns every
/// position at which a match can end, in ascending order and without duplicates.
struct Matcher<'a> {
    /// The complete value.
    source: &'a str,
    /// Tokens of the value.
    tokens: &'a [ValueToken<'a>],
    /// End positions of the types and property references that were already matched.
    memo: HashMap<MemoKey, Vec<usize>>,
}

/// Identifies one match of a type or a property reference: the name of the type or the
/// syntax of the property, the bits of the range bounds, and the start position.
type MemoKey = (&'static str, Option<[u32; 2]>, usize);

impl Matcher<'_> {
    /// Returns the end positions of `syntax` from `position`.
    fn ends(&mut self, syntax: &'static Syntax, position: usize) -> Vec<usize> {
        let token = self.tokens.get(position).map(|token| &token.token);
        let one = |matched: bool| {
            if matched {
                vec![position + 1]
            } else {
                Vec::new()
            }
        };
        match syntax {
            Syntax::Keyword(keyword) => {
                one(matches!(token, Some(Token::Ident(name)) if name.eq_ignore_ascii_case(keyword)))
            }
            Syntax::Function(function) => one(
                matches!(token, Some(Token::Function(name)) if name.eq_ignore_ascii_case(function)),
            ),
            Syntax::Literal(literal) => one(self.is_literal(*literal, position)),
            Syntax::Comma => self.comma(position),
            Syntax::Type { name, range } => {
                let key = range.map(|range| [range.min.to_bits(), range.max.to_bits()]);
                self.remembered((name, key, position), |matcher| {
                    matcher.type_ends(name, *range, position)
                })
            }
            Syntax::Property(name) => {
                let Some(property) = webref_property(name) else {
                    return Vec::new();
                };
                let Some(syntax) = parsed_syntax(property.syntax) else {
                    return Vec::new();
                };
                self.remembered((property.syntax, None, position), |matcher| {
                    matcher.ends(syntax, position)
                })
            }
            Syntax::Sequence(terms) => {
                let mut positions = vec![position];
                for term in terms {
                    positions = self.ends_of_all(term, &positions);
                }
                positions
            }
            Syntax::OneOf(terms) => {
                let mut positions = Vec::new();
                for term in terms {
                    positions.extend(self.ends(term, position));
                }
                sorted(positions)
            }
            Syntax::AllOf(terms) => self.unordered(terms, true, position),
            Syntax::AnyOf(terms) => self.unordered(terms, false, position),
            Syntax::Repeat {
                term,
                min,
                max,
                commas,
            } => self.repeated(term, *min, *max, *commas, position),
            Syntax::NonEmpty(term) => {
                let mut positions = self.ends(term, position);
                positions.retain(|end| *end > position);
                positions
            }
        }
    }

    /// Returns the end positions of `syntax` from each of `positions`.
    fn ends_of_all(&mut self, syntax: &'static Syntax, positions: &[usize]) -> Vec<usize> {
        let mut ends = Vec::new();
        for position in positions {
            ends.extend(self.ends(syntax, *position));
        }
        sorted(ends)
    }

    /// Returns the result of `compute`, which runs once for each `key`. A syntax that
    /// refers to itself without consuming a token matches nothing.
    fn remembered(
        &mut self,
        key: MemoKey,
        compute: impl FnOnce(&mut Self) -> Vec<usize>,
    ) -> Vec<usize> {
        if let Some(ends) = self.memo.get(&key) {
            return ends.clone();
        }
        self.memo.insert(key, Vec::new());
        let ends = compute(self);
        self.memo.insert(key, ends.clone());
        ends
    }

    /// Whether the token at `position` is the delimiter or bracket `literal`. `+` and
    /// `-` need whitespace on both sides, as in `calc(1px + 2px)`.
    fn is_literal(&self, literal: char, position: usize) -> bool {
        let Some(token) = self.tokens.get(position) else {
            return false;
        };
        match &token.token {
            Token::Delim(delimiter) => {
                *delimiter == literal
                    && (!matches!(literal, '+' | '-')
                        || token.spaced
                            && self
                                .tokens
                                .get(position + 1)
                                .is_some_and(|next| next.spaced))
            }
            Token::Colon => literal == ':',
            Token::ParenthesisBlock => literal == '(',
            Token::CloseParenthesis => literal == ')',
            Token::SquareBracketBlock => literal == '[',
            Token::CloseSquareBracket => literal == ']',
            _ => false,
        }
    }

    /// Matches a comma of the syntax. The value omits it at the start or end of a block
    /// and after another comma, because the terms on that side are omitted.
    fn comma(&self, position: usize) -> Vec<usize> {
        let starts_run = position == 0
            || matches!(
                self.tokens[position - 1].token,
                Token::Comma
                    | Token::Function(_)
                    | Token::ParenthesisBlock
                    | Token::SquareBracketBlock
            );
        if starts_run || self.ends_run(position) {
            return vec![position];
        }
        let separates = matches!(self.tokens[position].token, Token::Comma)
            && !self.ends_run(position + 1)
            && !matches!(self.tokens[position + 1].token, Token::Comma);
        if separates {
            vec![position + 1]
        } else {
            Vec::new()
        }
    }

    /// Whether `position` is at the end of the value or of a block.
    fn ends_run(&self, position: usize) -> bool {
        self.tokens.get(position).is_none_or(|token| {
            matches!(
                token.token,
                Token::CloseParenthesis | Token::CloseSquareBracket
            )
        })
    }

    /// Matches `terms` in any order, each at most once. `all` requires every term;
    /// otherwise one term is enough, and each matched term consumes a token.
    fn unordered(&mut self, terms: &'static [Syntax], all: bool, position: usize) -> Vec<usize> {
        let complete = (1_u64 << terms.len()) - 1;
        let mut ends = Vec::new();
        let mut seen = HashSet::from([(0_u64, position)]);
        let mut pending = vec![(0_u64, position)];
        while let Some((used, position)) = pending.pop() {
            if used == complete || !all && used != 0 {
                ends.push(position);
            }
            for (index, term) in terms.iter().enumerate() {
                if used & (1 << index) != 0 {
                    continue;
                }
                for end in self.ends(term, position) {
                    let state = (used | (1 << index), end);
                    if (all || end > position) && seen.insert(state) {
                        pending.push(state);
                    }
                }
            }
        }
        sorted(ends)
    }

    /// Matches `term` between `min` and `max` times.
    fn repeated(
        &mut self,
        term: &'static Syntax,
        min: usize,
        max: Option<usize>,
        commas: bool,
        position: usize,
    ) -> Vec<usize> {
        let mut ends = Vec::new();
        let mut positions = vec![position];
        let mut count = 0;
        loop {
            if count >= min {
                ends.extend(&positions);
            }
            if positions.is_empty() || max.is_some_and(|max| count >= max) {
                return sorted(ends);
            }
            if commas && count > 0 {
                positions = positions
                    .iter()
                    .filter(|position| {
                        matches!(
                            self.tokens.get(**position).map(|token| &token.token),
                            Some(Token::Comma)
                        )
                    })
                    .map(|position| position + 1)
                    .collect();
            }
            let mut next = self.ends_of_all(term, &positions);
            // Above the minimum, an empty occurrence adds nothing and would not end.
            if count >= min {
                next.retain(|end| *end > positions[0]);
            }
            positions = next;
            count += 1;
        }
    }

    /// Matches the type `name`: first as one of the types that Webref describes in
    /// prose, then through its Webref syntax and its supplement.
    fn type_ends(
        &mut self,
        name: &'static str,
        range: Option<Range>,
        position: usize,
    ) -> Vec<usize> {
        if let Some(end) = self.prose_type(name, range, position) {
            return vec![end];
        }
        if name == "font-family-name" && self.starts_with_generic_family(position) {
            return Vec::new();
        }
        if is_numeric(name) {
            return self.untyped_math(position).unwrap_or_default();
        }
        let supplement = SUPPLEMENTS
            .iter()
            .find(|(supplemented, _)| *supplemented == name)
            .map(|(_, syntax)| *syntax);
        let mut ends = Vec::new();
        for text in [WEBREF_TYPES.get(name).copied(), supplement]
            .into_iter()
            .flatten()
        {
            if let Some(syntax) = parsed_syntax(text) {
                ends.extend(self.ends(syntax, position));
            }
        }
        sorted(ends)
    }

    /// Matches a type whose definition is prose, or that Lightning CSS parses as one
    /// component value. Returns the end position.
    fn prose_type(&self, name: &str, range: Option<Range>, position: usize) -> Option<usize> {
        if name == "size-calculation" {
            return self.size_calculation(position);
        }
        let token = self.tokens.get(position)?;
        let text = &self.source[token.start..token.end];
        let in_range =
            |value: f32, known: bool| range.is_none_or(|range| range.contains(value, known));
        let matched = match (&token.token, name) {
            (Token::Function(function), _) if is_math_function(function) => {
                math_has_type(text, name) == Some(true)
            }
            (Token::Function(function), "number" | "integer" | "number-token") => {
                is_tree_counting_function(function) && token.next == position + 2
            }
            (Token::Number { value, .. }, "number" | "number-token") => in_range(*value, true),
            (
                Token::Number {
                    value, int_value, ..
                },
                "integer",
            ) => int_value.is_some() && in_range(*value, true),
            (Token::Number { value, .. }, "zero" | "length" | "length-percentage") => *value == 0.0,
            (Token::Percentage { unit_value, .. }, "percentage" | "percentage-token") => {
                in_range(*unit_value * 100.0, true)
            }
            (
                Token::Percentage { unit_value, .. },
                "length-percentage" | "angle-percentage" | "time-percentage",
            ) => in_range(*unit_value, false),
            (Token::Dimension { value, unit, .. }, _) => {
                let units: &[&str] = match name {
                    "dimension" | "dimension-token" => return Some(position + 1),
                    "length" | "length-percentage" => {
                        return (Length::parse_string(text).is_ok() && in_range(*value, false))
                            .then_some(position + 1);
                    }
                    "angle" | "angle-percentage" => &["deg", "grad", "rad", "turn"],
                    "time" | "time-percentage" => &["s", "ms"],
                    "frequency" => &["hz", "khz"],
                    "resolution" => &["dpi", "dpcm", "dppx", "x"],
                    "flex" => &["fr"],
                    "decibel" => &["db"],
                    "semitones" => &["st"],
                    _ => return None,
                };
                units.iter().any(|known| unit.eq_ignore_ascii_case(known))
                    && in_range(*value, false)
            }
            (Token::Ident(ident), "custom-ident" | "animation-action") => {
                !is_css_wide_keyword(ident) && !ident.eq_ignore_ascii_case("default")
            }
            (Token::Ident(ident), "dashed-ident") => ident.len() > 2 && ident.starts_with("--"),
            (
                Token::Ident(_),
                "ident" | "ident-token" | "voice-family-name" | "target-name" | "url-modifier",
            )
            | (Token::Function(_), "url-modifier")
            | (Token::QuotedString(_), "string" | "string-token" | "target-name")
            | (Token::UnquotedUrl(_), "url-token")
            | (Token::IDHash(_), "id" | "hash-token")
            | (Token::Hash(_), "hash-token") => true,
            (Token::Ident(ident), "timeline-range-name") => [
                "cover",
                "contain",
                "entry",
                "exit",
                "entry-crossing",
                "exit-crossing",
                "scroll",
            ]
            .iter()
            .any(|range| ident.eq_ignore_ascii_case(range)),
            (Token::Ident(ident), "size-keyword") => [
                "auto",
                "content",
                "min-content",
                "max-content",
                "fit-content",
                "stretch",
                "contain",
            ]
            .iter()
            .any(|keyword| ident.eq_ignore_ascii_case(keyword)),
            (Token::IDHash(_) | Token::Hash(_) | Token::Ident(_) | Token::Function(_), "color") => {
                CssColor::parse_string(text).is_ok()
            }
            (Token::Function(_) | Token::UnquotedUrl(_), "image") => {
                Image::parse_string(text).is_ok()
            }
            _ => false,
        };
        matched.then_some(token.next)
    }

    /// Whether an unquoted family name of several words begins with a generic family,
    /// as in `serif Georgia`. Browsers reject such a name, which usually lacks a comma.
    fn starts_with_generic_family(&self, position: usize) -> bool {
        const GENERIC: &[&str] = &[
            "cursive",
            "fantasy",
            "math",
            "monospace",
            "sans-serif",
            "serif",
            "system-ui",
        ];
        let ident = |position: usize| match self.tokens.get(position).map(|token| &token.token) {
            Some(Token::Ident(name)) => Some(name),
            _ => None,
        };
        ident(position + 1).is_some()
            && ident(position).is_some_and(|name| {
                GENERIC
                    .iter()
                    .any(|family| name.eq_ignore_ascii_case(family))
            })
    }

    /// Matches the second argument of `calc-size()` up to the closing parenthesis: a
    /// calculation in which the `size` keyword is a length.
    fn size_calculation(&self, position: usize) -> Option<usize> {
        let mut end = position;
        let mut calculation = String::from("calc(");
        let mut offset = self.tokens.get(position)?.start;
        while !self.ends_run(end) {
            let component_end = self.tokens[end].next;
            for token in &self.tokens[end..component_end] {
                if matches!(&token.token, Token::Ident(name) if name.eq_ignore_ascii_case("size")) {
                    calculation.push_str(&self.source[offset..token.start]);
                    calculation.push_str("1px");
                    offset = token.end;
                }
            }
            end = component_end;
        }
        calculation.push_str(&self.source[offset..self.tokens[end - 1].end]);
        calculation.push(')');
        (math_has_type(&calculation, "length-percentage") == Some(true)).then_some(end)
    }

    /// Matches a math function that Lightning CSS cannot parse, such as
    /// `clamp(none, 1px, 2px)`, through its Webref syntax.
    ///
    /// The result type of such a function is unknown, so it matches every numeric type.
    /// Returns `None` when the token is another value.
    fn untyped_math(&mut self, position: usize) -> Option<Vec<usize>> {
        let token = self.tokens.get(position)?;
        let Token::Function(function) = &token.token else {
            return None;
        };
        let text = &self.source[token.start..token.end];
        if !is_math_function(function) || math_has_type(text, "number").is_some() {
            return None;
        }
        let (_, syntax) = WEBREF_TYPES.entries().find(|(name, _)| {
            name.strip_suffix("()")
                .is_some_and(|name| name.eq_ignore_ascii_case(function))
        })?;
        Some(self.ends(parsed_syntax(syntax)?, position))
    }
}

fn sorted(mut positions: Vec<usize>) -> Vec<usize> {
    positions.sort_unstable();
    positions.dedup();
    positions
}

/// Whether `name` is a numeric type that a math function can stand for.
fn is_numeric(name: &str) -> bool {
    matches!(
        name,
        "number"
            | "integer"
            | "percentage"
            | "dimension"
            | "length"
            | "length-percentage"
            | "angle"
            | "angle-percentage"
            | "time"
            | "time-percentage"
            | "frequency"
            | "resolution"
            | "flex"
    )
}

fn is_math_function(name: &str) -> bool {
    MATH_FUNCTIONS
        .iter()
        .chain(UNTYPED_MATH_FUNCTIONS)
        .any(|function| name.eq_ignore_ascii_case(function))
}

fn is_tree_counting_function(name: &str) -> bool {
    TREE_COUNTING_FUNCTIONS
        .iter()
        .any(|function| name.eq_ignore_ascii_case(function))
}

/// Whether the math function `text` results in the type `name`.
///
/// Returns `None` when Lightning CSS cannot determine the type of the function. A
/// number is accepted as an integer, because browsers round it.
fn math_has_type(text: &str, name: &str) -> Option<bool> {
    let text = replace_tree_counting_functions(text);
    let text = text.as_str();
    let number = CSSNumber::parse_string(text).is_ok();
    let length = LengthPercentage::parse_string(text).is_ok();
    let angle = AnglePercentage::parse_string(text).is_ok();
    let time = Time::parse_string(text).is_ok();
    (number || length || angle || time).then(|| match name {
        "number" | "integer" => number,
        "dimension" => !number,
        "percentage" => Percentage::parse_string(text).is_ok(),
        "length" => !number && Length::parse_string(text).is_ok(),
        "length-percentage" => !number && length,
        "angle" => !number && Angle::parse_string(text).is_ok(),
        "angle-percentage" => !number && angle,
        "time" | "time-percentage" => !number && time,
        _ => false,
    })
}

/// Replaces `sibling-index()` and `sibling-count()` with `1`, because Lightning CSS
/// does not parse them.
fn replace_tree_counting_functions(text: &str) -> String {
    let mut replaced = String::with_capacity(text.len());
    let mut offset = 0;
    for function in find_css_functions(text, TREE_COUNTING_FUNCTIONS, 0) {
        let Some(end) = function.end else { continue };
        if text[function.arguments.clone()].trim().is_empty() {
            replaced.push_str(&text[offset..function.start]);
            replaced.push('1');
            offset = end;
        }
    }
    replaced.push_str(&text[offset..]);
    replaced
}

#[cfg(test)]
mod tests {
    use super::super::webref::WEBREF_PROPERTIES;
    use super::*;

    #[test]
    fn parses_every_webref_syntax() {
        let properties = WEBREF_PROPERTIES
            .iter()
            .map(|property| (property.name, property.syntax));
        let types = WEBREF_TYPES
            .entries()
            .map(|(name, syntax)| (*name, *syntax));
        let unsupported = properties
            .chain(types)
            .filter(|(_, syntax)| parsed_syntax(syntax).is_none())
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        assert_eq!(unsupported, Vec::<&str>::new());
    }
}
