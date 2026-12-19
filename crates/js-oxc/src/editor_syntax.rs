//! Syntax trees and bindings for the host's editor features.
//!
//! The host indexes style inputs, resolves aliases, and answers cursor queries in
//! JavaScript. This module parses one buffer for that work. It returns the `ESTree` form
//! of the program and a table of the symbols that Oxc's semantic analysis binds, so the
//! host needs no JavaScript parser of its own.
//!
//! The module neither recovers from fatal syntax errors nor resolves imports between
//! modules. The host repairs a truncated buffer and parses it again, and it links
//! imports with the module graph that it already holds.

use oxc::allocator::Allocator;
use oxc::ast::AstKind;
use oxc::ast_visit::utf8_to_utf16::Utf8ToUtf16;
use oxc::diagnostics::LabeledSpan;
use oxc::parser::Parser;
use oxc::semantic::{SemanticBuilder, SymbolFlags};
use oxc::span::GetSpan;

use stillwind_ir::{ScriptLanguage, ScriptModuleKind};

use crate::entry::source_type;

/// One parsed buffer with its symbol table. Every offset counts UTF-16 code units.
#[derive(Debug, Default)]
pub struct EditorSyntax {
    /// TS-ESTree JSON of the program with `start` and `end` offsets, or `None` when the
    /// parser stopped at a fatal error. A recoverable error still yields a program.
    pub program: Option<String>,
    /// Start of the first error's first label when the parser stopped at a fatal error.
    pub error: Option<u32>,
    /// Start of the declaring binding identifier of each symbol, indexed by symbol.
    pub symbols: Vec<u32>,
    /// Whether an assignment, update, or other write reference targets each symbol,
    /// indexed by symbol.
    pub mutated: Vec<bool>,
    /// Pairs of the start of a resolved identifier reference and the index of its symbol,
    /// flattened as `[start, symbol, start, symbol, ...]`.
    pub references: Vec<u32>,
}

/// Parses `text` and binds its identifiers.
///
/// # Returns
///
/// The program and symbol table. When the parser stops at a fatal error, the result
/// holds only [`EditorSyntax::error`].
#[must_use]
pub fn editor_syntax(
    text: &str,
    language: ScriptLanguage,
    module_kind: ScriptModuleKind,
) -> EditorSyntax {
    let allocator = Allocator::default();
    let result = Parser::new(&allocator, text, source_type(language, module_kind)).parse();
    let table = Utf8ToUtf16::new(text);
    if result.fatal_error {
        let mut error = result
            .diagnostics
            .errors()
            .find_map(|diagnostic| diagnostic.labels.first())
            .map_or(0, LabeledSpan::offset);
        if let Some(mut converter) = table.converter() {
            converter.convert_offset(&mut error);
        }
        return EditorSyntax {
            error: Some(error),
            ..EditorSyntax::default()
        };
    }

    let mut program = result.program;
    let mut symbols = Vec::new();
    let mut mutated = Vec::new();
    let mut references = Vec::new();
    {
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(&program)
            .semantic;
        let scoping = semantic.scoping();
        for (index, symbol) in scoping.symbol_ids().enumerate() {
            let index = u32::try_from(index).unwrap_or(u32::MAX);
            // When a type and a value share a name, prefer the value declaration so callers can
            // resolve the runtime binding rather than the type alias or interface.
            let span = if scoping.symbol_flags(symbol).intersects(SymbolFlags::Value)
                && matches!(
                    semantic
                        .nodes()
                        .get_node(scoping.symbol_declaration(symbol))
                        .kind(),
                    AstKind::TSTypeAliasDeclaration(_) | AstKind::TSInterfaceDeclaration(_)
                ) {
                scoping
                    .symbol_redeclarations(symbol)
                    .iter()
                    .find(|redeclaration| redeclaration.flags.intersects(SymbolFlags::Value))
                    .map_or_else(
                        || scoping.symbol_span(symbol),
                        |redeclaration| redeclaration.span,
                    )
            } else {
                scoping.symbol_span(symbol)
            };
            symbols.push(span.start);
            let mut written = false;
            for reference in scoping.get_resolved_references(symbol) {
                written |= reference.is_write();
                references.push(semantic.nodes().get_node(reference.node_id()).span().start);
                references.push(index);
            }
            mutated.push(written);
        }
    }

    if let Some(mut converter) = table.converter() {
        for offset in &mut symbols {
            converter.convert_offset(offset);
        }
        for offset in references.iter_mut().step_by(2) {
            converter.convert_offset(offset);
        }
    }
    table.convert_program(&mut program);
    EditorSyntax {
        program: Some(program.to_estree_json(true, false)),
        error: None,
        symbols,
        mutated,
        references,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_references_and_marks_writes_in_utf16_offsets() {
        let syntax = editor_syntax(
            "const é = 1; let a = é; a = 2; a++;",
            ScriptLanguage::Ts,
            ScriptModuleKind::Module,
        );
        assert!(syntax.program.is_some());
        assert_eq!(syntax.symbols, [6, 17]);
        assert_eq!(syntax.mutated, [false, true]);
        assert_eq!(syntax.references, [21, 0, 24, 1, 31, 1]);
    }

    #[test]
    fn reports_the_first_fatal_error() {
        let syntax = editor_syntax(
            "const é = style(\"a",
            ScriptLanguage::Tsx,
            ScriptModuleKind::Module,
        );
        assert!(syntax.program.is_none());
        assert_eq!(syntax.error, Some(16));
    }

    #[test]
    fn prefers_value_declaration_when_type_precedes_value() {
        let source = "type Foo = string; const Foo = 1; const x = Foo;";
        let syntax = editor_syntax(source, ScriptLanguage::Ts, ScriptModuleKind::Module);
        assert!(syntax.program.is_some());
        let value_foo = u32::try_from(source.find("const Foo").unwrap() + "const ".len()).unwrap();
        let ref_foo = u32::try_from(source.rfind("Foo").unwrap()).unwrap();
        let symbol_index = syntax
            .symbols
            .iter()
            .position(|&start| start == value_foo)
            .expect("value Foo declaration should be recorded");
        assert!(
            syntax
                .references
                .as_chunks::<2>()
                .0
                .iter()
                .any(|pair| pair[0] == ref_foo && pair[1] as usize == symbol_index)
        );
    }
}
