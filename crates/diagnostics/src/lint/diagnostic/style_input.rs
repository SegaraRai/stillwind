//! Forms of `style()` inputs that the compiler cannot read, and the recovery that each
//! message names.

use std::fmt;

use lean_string::LeanStr;
use serde::{Deserialize, Serialize};

/// The written form of an argument that `style()` cannot compile. The form selects a
/// message that names a supported way to write the same styles.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
pub enum StyleInputErrorKind {
    /// A `const` or `let` binding of the module, such as a string of utilities.
    #[error(
        "style() cannot read utilities from the variable `{name}`; to reuse utilities, store a style() result, as in `const {name} = style(\"…\")`, or write the utilities in this call"
    )]
    LocalVariable {
        /// Binding name as written.
        name: LeanStr,
    },
    /// An imported binding that is not a `style()` result.
    #[error(
        "style() cannot read utilities from the import `{name}`; export a style() result from its module, or pass classes from another stylesheet in a `class` field, such as `{{ class: {name} }}`"
    )]
    ImportedValue {
        /// Local binding name as written.
        name: LeanStr,
    },
    /// A parameter or a property read, such as `className` or `props.className`.
    #[error(
        "style() cannot read utilities from `{expression}`; pass classes from another stylesheet in a `class` field, such as `{{ class: {expression} }}`, or forward component props with style.forward()"
    )]
    ExternalValue {
        /// Source text of the expression.
        expression: LeanStr,
    },
    /// A computed lookup in a table that is not an object literal in the call.
    #[error(
        "style() looks up only tables written in the call; write the table in the call, as in `{{ small: \"p-2\", large: \"p-4\" }}[size]`"
    )]
    StoredTableLookup,
    /// A `+` expression that builds utility text.
    #[error(
        "style() cannot join strings with `+`; write complete utility names in one string literal"
    )]
    Concatenation,
    /// A `style.keyframes()` declaration passed without a use.
    #[error(
        "`{name}` is a keyframes declaration; apply it with a use, such as `{name}(\"duration-300\")`"
    )]
    KeyframesDeclaration {
        /// Binding name as written.
        name: LeanStr,
    },
    /// Any other expression, such as a number.
    #[error(
        "style() accepts literal utility strings, arrays, `condition && \"…\"` branches, and variant wrappers"
    )]
    Other,
}

/// Message of [`super::LintDiagnostic::InvalidStyleKey`]. A `style` key gets the
/// replacement for inline styles, and other keys get a corrected spelling when one
/// is known.
pub(super) struct StyleKeyMessage<'a> {
    pub(super) key: &'a str,
    pub(super) suggestion: Option<&'a str>,
}

impl fmt::Display for StyleKeyMessage<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.key == "style" {
            return formatter.write_str(
                "style() objects cannot set an inline style; write utilities, or set custom properties with `--*` keys and read them in utilities, such as `w-(--width)`",
            );
        }
        formatter.write_str(
            "style() object keys must be `class`, `--*` custom properties, `\"\"`, or variant prefixes ending in `:`",
        )?;
        match self.suggestion {
            Some(suggestion) => write!(formatter, "; did you mean `{suggestion}`?"),
            None => Ok(()),
        }
    }
}
