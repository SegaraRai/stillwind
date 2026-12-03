//! Specificity of selectors, including the nesting selector `&`.

use std::ops::Add;

use cssparser::{ParseError, Parser, Token};

use super::list::selector_list_branches;

/// Specificity of a complex selector.
///
/// The derived order compares IDs, then classes, then types, as the cascade does.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Specificity {
    /// Number of ID selectors.
    pub ids: u32,
    /// Number of class, attribute, and pseudo-class selectors.
    pub classes: u32,
    /// Number of type and pseudo-element selectors.
    pub types: u32,
}

impl Add for Specificity {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            ids: self.ids.saturating_add(other.ids),
            classes: self.classes.saturating_add(other.classes),
            types: self.types.saturating_add(other.types),
        }
    }
}

/// The specificity that the nesting selector contributes in a selector.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NestingContext {
    /// Specificity of each `&` in a branch.
    pub ampersand: Specificity,
    /// Specificity that a branch without `&` receives, because it is relative to an
    /// implicit leading selector. Outside nested rules this is zero.
    pub implicit: Specificity,
}

impl NestingContext {
    /// The context of a rule that is not nested: `&` represents `:scope`.
    pub const TOP: Self = Self {
        ampersand: Specificity {
            ids: 0,
            classes: 1,
            types: 0,
        },
        implicit: Specificity {
            ids: 0,
            classes: 0,
            types: 0,
        },
    };

    /// The context of a rule nested in a style rule whose `&` has `parent` specificity.
    #[must_use]
    pub fn nested(parent: Specificity) -> Self {
        Self {
            ampersand: parent,
            implicit: parent,
        }
    }
}

/// Returns the specificity of each top-level branch of the selector list `selector`, in
/// order.
///
/// `:is()`, `:not()`, `:has()`, and `:nth-child(… of S)` add the largest specificity of
/// their arguments, and `:where()` adds none. Legacy pseudo-elements written with one
/// colon, such as `:before`, count as types. Unknown pseudo-classes count as classes.
/// The function does not validate the selector.
#[must_use]
pub fn selector_specificities(selector: &str, context: NestingContext) -> Vec<Specificity> {
    selector_list_branches(selector)
        .into_iter()
        .map(|branch| {
            let (specificity, nesting) = branch_specificity(branch, context.ampersand);
            if nesting {
                specificity
            } else {
                specificity + context.implicit
            }
        })
        .collect()
}

/// Returns the specificity of one complex selector and whether it contains `&` at any
/// depth.
fn branch_specificity(selector: &str, ampersand: Specificity) -> (Specificity, bool) {
    let mut parser = Parser::new(selector);
    let mut specificity = Specificity::default();
    let mut nesting = false;
    let mut after_colon = 0;
    while let Ok(token) = parser.next_including_whitespace() {
        let colons = std::mem::take(&mut after_colon);
        match token {
            Token::Colon => {
                after_colon = colons + 1;
            }
            Token::IDHash(_) | Token::Hash(_) => {
                specificity.ids += 1;
            }
            Token::Delim('.') => {
                if matches!(parser.next_including_whitespace(), Ok(Token::Ident(_))) {
                    specificity.classes += 1;
                }
            }
            Token::Delim('&') => {
                nesting = true;
                specificity = specificity + ampersand;
            }
            Token::SquareBracketBlock => {
                specificity.classes += 1;
                skip_block(&mut parser);
            }
            Token::Ident(_) if colons == 0 => {
                // A name before `|` is a namespace prefix.
                let state = parser.state();
                if matches!(parser.next_including_whitespace(), Ok(Token::Delim('|'))) {
                    parser.reset(&state);
                    continue;
                }
                parser.reset(&state);
                specificity.types += 1;
            }
            Token::Ident(name) => {
                let legacy = ["before", "after", "first-line", "first-letter"]
                    .iter()
                    .any(|element| name.eq_ignore_ascii_case(element));
                if colons >= 2 || legacy {
                    specificity.types += 1;
                } else {
                    specificity.classes += 1;
                }
            }
            Token::Function(name) if colons > 0 => {
                let name = name.to_ascii_lowercase();
                let arguments = block_text(&mut parser);
                let (inner, inner_nesting) =
                    function_specificity(&name, colons, arguments, ampersand);
                nesting |= inner_nesting;
                specificity = specificity + inner;
            }
            Token::Function(_) | Token::ParenthesisBlock | Token::CurlyBracketBlock => {
                skip_block(&mut parser);
            }
            _ => {}
        }
    }
    (specificity, nesting)
}

/// Returns the specificity that the pseudo-class or pseudo-element function `name`
/// with `arguments` adds, and whether the arguments contain `&`. `colons` is the number
/// of colons before the name.
fn function_specificity(
    name: &str,
    colons: usize,
    arguments: &str,
    ampersand: Specificity,
) -> (Specificity, bool) {
    let largest = |list: &str| {
        selector_list_branches(list)
            .into_iter()
            .map(|branch| branch_specificity(branch, ampersand))
            .fold(
                (Specificity::default(), false),
                |(max, any), (one, nesting)| (max.max(one), any || nesting),
            )
    };
    let one = |field: fn(&mut Specificity)| {
        let mut specificity = Specificity::default();
        field(&mut specificity);
        specificity
    };
    if colons >= 2 {
        let element = one(|specificity| specificity.types += 1);
        return if name == "slotted" {
            let (inner, nesting) = largest(arguments);
            (element + inner, nesting)
        } else {
            (element, false)
        };
    }
    let class = one(|specificity| specificity.classes += 1);
    match name {
        "is" | "matches" | "not" | "has" | "-webkit-any" | "-moz-any" => largest(arguments),
        "where" => (Specificity::default(), largest(arguments).1),
        "nth-child" | "nth-last-child" => match of_selector(arguments) {
            Some(list) => {
                let (inner, nesting) = largest(list);
                (class + inner, nesting)
            }
            None => (class, false),
        },
        "host" | "host-context" => {
            let (inner, nesting) = largest(arguments);
            (class + inner, nesting)
        }
        _ => (class, false),
    }
}

/// Returns the selector list after the `of` keyword of an `An+B of S` argument.
fn of_selector(arguments: &str) -> Option<&str> {
    let mut parser = Parser::new(arguments);
    while let Ok(token) = parser.next() {
        if matches!(token, Token::Ident(name) if name.eq_ignore_ascii_case("of")) {
            return Some(&arguments[parser.position().byte_index()..]);
        }
    }
    None
}

/// Returns the text of the block that the parser has just opened.
fn block_text<'i>(parser: &mut Parser<'i>) -> &'i str {
    parser
        .parse_nested_block(|inner| {
            let start = inner.position();
            while inner.next_including_whitespace_and_comments().is_ok() {}
            Ok::<_, ParseError<()>>(inner.slice_from(start))
        })
        .unwrap_or_default()
}

/// Consumes the block that the parser has just opened.
fn skip_block(parser: &mut Parser<'_>) {
    let _ = block_text(parser);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specificity(ids: u32, classes: u32, types: u32) -> Specificity {
        Specificity {
            ids,
            classes,
            types,
        }
    }

    #[test]
    fn counts_simple_selectors_and_functional_pseudo_classes() {
        let top = NestingContext::TOP;
        assert_eq!(
            selector_specificities(
                "#a.b[c]:hover div::before, svg|a:before, *|*, :where(#x).y",
                top
            ),
            [
                specificity(1, 3, 2),
                specificity(0, 0, 2),
                specificity(0, 0, 0),
                specificity(0, 1, 0)
            ]
        );
        assert_eq!(
            selector_specificities(
                ":is(.a, #b) :not(p) :has(> .c .d) :nth-child(2n of .e, f) ::slotted(.g)",
                top
            ),
            [specificity(1, 5, 2)]
        );
    }

    #[test]
    fn nesting_selectors_add_the_parent_specificity() {
        let nested = NestingContext::nested(specificity(0, 1, 0));
        assert_eq!(
            selector_specificities("&:hover, .a, :where(&) .b, & &", nested),
            [
                specificity(0, 2, 0),
                specificity(0, 2, 0),
                specificity(0, 1, 0),
                specificity(0, 2, 0)
            ]
        );
        assert_eq!(
            selector_specificities("&", NestingContext::TOP),
            [specificity(0, 1, 0)]
        );
    }
}
