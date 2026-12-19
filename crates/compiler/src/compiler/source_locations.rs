//! Source locations of `style()` calls in development output.
//!
//! [`call_location`] formats the location of one call. [`declare_location`] adds it to
//! the generated style rules of the call, and [`with_location_attribute`] adds it to the
//! props that the call returns. The pipeline decides which calls receive a location and
//! applies [`declare_location`] after prefix substitution, so the substitution does not
//! rewrite the custom property name or the module path in CSS. The `@property`
//! registration of the custom property belongs to stylesheet assembly.

use std::ops::Range;

use cssparser::serialize_string;
use lean_string::{LeanString, ToLeanString};

use stillwind_css::{CssNode, CssNodeKind, parse_structure};
use stillwind_source::{BytePos, ModuleId, SourceFile};

use crate::generated::{Code, code, js_string};

/// Returns `module:line:column` for the call that starts at `start`.
///
/// The module is `module_id` before its first `?`, so the copies of a file that a
/// bundler loads with different queries report the same location. The line and the
/// UTF-16 column count from 1. Returns `None` when `start` is not a character boundary
/// of `source`.
pub(super) fn call_location(
    source: &SourceFile,
    module_id: &ModuleId,
    start: BytePos,
) -> Option<LeanString> {
    let position = source.position(start).ok()?;
    let module = module_id
        .as_str()
        .split_once('?')
        .map_or(module_id.as_str(), |(path, _)| path);
    Some(
        format_args!(
            "{module}:{}:{}",
            u64::from(position.line) + 1,
            u64::from(position.utf16_column) + 1
        )
        .to_lean_string(),
    )
}

/// Inserts `property: "location";` as the first declaration of each style rule in
/// `css` that directly contains a declaration.
///
/// Rules that contain only nested rules or at-rules are unchanged, so a nested rule
/// receives its own declaration and a wrapping selector, such as the selector of a
/// Tailwind `important` setting, receives none. `property` must be a valid custom
/// property name. The location is written as a CSS string.
pub(super) fn declare_location(css: &str, property: &str, location: &str) -> LeanString {
    /// Collects the block starts of the style rules in `nodes` that directly contain a
    /// declaration.
    fn visit(nodes: &[CssNode], starts: &mut Vec<usize>) {
        for node in nodes {
            if let CssNodeKind::StyleRule { block, .. } = &node.kind
                && block
                    .children
                    .iter()
                    .any(|child| matches!(child.kind, CssNodeKind::Declaration { .. }))
            {
                starts.push(block.contents.start);
            }
            visit(node.children(), starts);
        }
    }
    let mut starts = Vec::new();
    visit(&parse_structure(css), &mut starts);
    if starts.is_empty() {
        return css.to_lean_string();
    }
    starts.sort_unstable();
    let mut declaration = LeanString::new();
    declaration.push_str(property);
    declaration.push(':');
    let _ = serialize_string(location, &mut declaration);
    declaration.push(';');
    let mut output = LeanString::new();
    let mut cursor = 0;
    for start in starts {
        output.push_str(&css[cursor..start]);
        output.push_str(&declaration);
        cursor = start;
    }
    output.push_str(&css[cursor..]);
    output
}

/// Returns an object expression with the props of `props` and `attribute` set to
/// `location`.
///
/// `props` must be an expression that evaluates to a props object. The result spreads
/// it, so it evaluates `props` once and keeps its source mappings. The attribute comes
/// last and replaces a prop with the same name.
pub(super) fn with_location_attribute(props: Code, attribute: &str, location: &str) -> Code {
    code![
        "{...",
        props,
        ",",
        js_string(attribute),
        ":",
        js_string(location),
        "}"
    ]
}

/// Contributions of one call, as a range of the module's contribution list, with the
/// location of the call.
pub(super) struct LocatedContributions {
    /// Positions in the module's contribution list. The pipeline shifts the range when
    /// it inserts contributions before it.
    pub(super) range: Range<usize>,
    /// Text from [`call_location`].
    pub(super) location: LeanString,
}

#[cfg(test)]
mod tests {
    use stillwind_source::{BytePos, FileId, ModuleId, SourceFile};

    use super::{call_location, declare_location};

    #[test]
    fn locations_count_lines_and_utf16_columns_from_one() {
        let source = SourceFile::new(FileId(1), None, None, "a\n\u{1F600}style()").unwrap();
        let location = call_location(&source, &ModuleId::from("src/a.tsx?v=1"), BytePos(6));
        assert_eq!(location.as_deref(), Some("src/a.tsx:2:3"));
    }

    #[test]
    fn declarations_precede_the_rule_body_of_each_rule_with_declarations() {
        let css = declare_location(
            ".a{color:red}@media (width>=1px){.a{color:blue}}.b{.a{color:green}}",
            "--sw-source",
            "src/\"a\".tsx:1:1",
        );
        assert_eq!(
            css,
            ".a{--sw-source:\"src/\\\"a\\\".tsx:1:1\";color:red}@media (width>=1px){.a{--sw-source:\"src/\\\"a\\\".tsx:1:1\";color:blue}}.b{.a{--sw-source:\"src/\\\"a\\\".tsx:1:1\";color:green}}"
        );
    }
}
