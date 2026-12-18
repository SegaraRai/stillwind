//! Syntax trees and bindings that the host's editor features read.

use napi_derive::napi;

use stillwind_ir::ScriptSyntax;

use crate::source_input::NativeScriptSyntax;

/// One parsed buffer with its symbol table. Every offset counts UTF-16 code units.
#[napi(object, object_from_js = false)]
pub struct NativeEditorSyntax {
    /// TS-ESTree JSON of the program with `start` and `end` offsets, or undefined when
    /// the parser stopped at a fatal error. A recoverable error still yields a program.
    pub program: Option<String>,
    /// Start of the first error when the parser stopped at a fatal error.
    pub error: Option<u32>,
    /// Start of the declaring binding identifier of each symbol, indexed by symbol.
    pub symbols: Vec<u32>,
    /// Whether an assignment, update, or other write reference targets each symbol,
    /// indexed by symbol.
    pub mutated: Vec<bool>,
    /// Pairs of the start of a resolved identifier reference and the index of its
    /// symbol, flattened as `[start, symbol, start, symbol, ...]`.
    pub references: Vec<u32>,
}

/// Parses `text` with the dialect and module grammar of `syntax`, and binds its
/// identifiers. Imports are not resolved.
#[napi]
#[allow(clippy::needless_pass_by_value)] // Node-API decodes JavaScript strings as owned Rust values.
pub fn editor_syntax(text: String, syntax: NativeScriptSyntax) -> NativeEditorSyntax {
    let syntax = ScriptSyntax::from(syntax);
    let result = stillwind_js_oxc::editor_syntax(&text, syntax.language(), syntax.module_kind());
    NativeEditorSyntax {
        program: result.program,
        error: result.error,
        symbols: result.symbols,
        mutated: result.mutated,
        references: result.references,
    }
}
