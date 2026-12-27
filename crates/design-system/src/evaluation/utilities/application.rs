//! `@apply` statements in the CSS of utility definitions and stylesheets.
//!
//! [`apply_candidates`] finds the candidates of a statement. [`important_css`] adds the
//! `!` of a utility to its declarations and to the candidates that its body applies.
//! Expansion of the statements belongs to the compiler.

use std::ops::Range;

use lean_string::LeanString;

use stillwind_css::{
    CssNode, CssNodeKind, important_declarations, parse_structure, whitespace_separated_ranges,
};
use stillwind_syntax::parse_candidate;

/// Returns the candidate ranges of an `@apply` statement that applies utilities. Returns
/// `None` for another node and for a statement whose names all start with `--`, such as
/// `@apply --card;`, which applies CSS mixins that browsers resolve.
pub fn apply_candidates(css: &str, node: &CssNode) -> Option<Vec<Range<usize>>> {
    let CssNodeKind::AtRule {
        name,
        prelude,
        block: None,
    } = &node.kind
    else {
        return None;
    };
    if name != "apply" {
        return None;
    }
    let candidates = whitespace_separated_ranges(&css[prelude.clone()])
        .into_iter()
        .map(|range| prelude.start + range.start..prelude.start + range.end)
        .collect::<Vec<_>>();
    let mixins = !candidates.is_empty()
        && candidates
            .iter()
            .all(|name| css[name.clone()].starts_with("--"));
    (!mixins).then_some(candidates)
}

/// Adds priority to the declarations of a utility at every nesting depth, as
/// [`important_declarations`] does, and adds `!` to each candidate of its `@apply`
/// statements.
///
/// The applied declarations then have the priority of the utility, as in Tailwind.
/// Candidates that already have `!`, text that is not a candidate, and applications of
/// CSS mixins stay unchanged.
#[must_use]
pub fn important_css(css: &str) -> LeanString {
    fn collect(css: &str, nodes: &[CssNode], positions: &mut Vec<usize>) {
        for node in nodes {
            for range in apply_candidates(css, node).unwrap_or_default() {
                if parse_candidate(&css[range.clone()])
                    .is_some_and(|candidate| !candidate.important)
                {
                    positions.push(range.end);
                }
            }
            collect(css, node.children(), positions);
        }
    }
    let mut css = important_declarations(css);
    if css.contains("@apply") {
        let mut positions = Vec::new();
        collect(&css, &parse_structure(&css), &mut positions);
        positions.sort_unstable();
        for position in positions.into_iter().rev() {
            css.insert(position, '!');
        }
    }
    css
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_reaches_declarations_and_applied_candidates() {
        for (css, expected) in [
            (
                "@apply mb-4 hover:flex;opacity:.8;",
                "@apply mb-4! hover:flex!;opacity:.8!important;",
            ),
            (
                "&:focus{@apply p-2;}@variant hover{@apply m-1 bg-[url('a;b')]}",
                "&:focus{@apply p-2!;}@variant hover{@apply m-1! bg-[url('a;b')]!}",
            ),
            ("@apply mb-4! hover:!flex;", "@apply mb-4! hover:!flex;"),
            ("@apply --card --row;", "@apply --card --row;"),
            ("content:'@apply flex';", "content:'@apply flex'!important;"),
        ] {
            assert_eq!(important_css(css), expected, "{css}");
        }
    }
}
