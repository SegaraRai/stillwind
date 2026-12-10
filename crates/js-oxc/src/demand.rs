//! Conservative declaration-level slicing for host semantic reads.
//!
//! A host type checker should not be asked about a whole module when one expression
//! needs its type. This module walks each top-level statement once, records which
//! symbols that statement reads and which bindings it declares, and then answers two
//! questions: which imports the module's type probes can reach, and which imports each
//! exported binding needs.
//!
//! The slice is conservative. It follows symbol references, not control
//! flow, so a statement that merely mentions a symbol contributes it, and it keeps
//! every import reachable from a probe rather than guessing which branch matters. The
//! result can be larger than necessary, but never smaller.

use std::collections::{BTreeSet, HashMap, HashSet};

use lean_string::{LeanStr, ToLeanStr};
use oxc::ast::ast::{
    BindingIdentifier, IdentifierReference, ImportDeclaration, ImportDeclarationSpecifier, Program,
};
use oxc::ast_visit::{Visit, walk};
use oxc::semantic::{ReferenceId, Scoping, SymbolId};

use stillwind_ir::from_macro_import;
use stillwind_semantic::{ImportBinding, ModuleSummary};

use crate::local_span::LocalSpan;

/// The bindings and references of one top-level statement.
#[derive(Default)]
struct StatementReads {
    /// Bound names paired with their symbols, in source order.
    bindings: Vec<(LeanStr, SymbolId)>,
    /// Identifier reads as span plus reference id, in source order.
    references: Vec<(LocalSpan, ReferenceId)>,
    /// Non-macro import bindings paired with their local symbols, including imports
    /// nested in converter-generated functions. Symbol identity distinguishes equal
    /// local names in separate scopes when resolving semantic dependencies.
    imports: Vec<(SymbolId, ImportBinding)>,
}

impl<'a> Visit<'a> for StatementReads {
    /// Records non-macro specifiers with resolved local symbols as dependency targets,
    /// then walks the declaration to collect its bindings. Default and namespace
    /// imports use `default` and `*` as their imported names.
    fn visit_import_declaration(&mut self, declaration: &ImportDeclaration<'a>) {
        if declaration
            .source
            .value
            .as_str()
            .and_then(from_macro_import)
            .is_none()
        {
            for specifier in declaration.specifiers.iter().flatten() {
                let (local, imported) = match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(specifier) => {
                        (&specifier.local, specifier.imported.name().to_lean_str())
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(specifier) => {
                        (&specifier.local, "default".into())
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(specifier) => {
                        (&specifier.local, "*".into())
                    }
                };
                if let Some(symbol) = local.symbol_id.get() {
                    self.imports.push((
                        symbol,
                        ImportBinding {
                            source: declaration
                                .source
                                .value
                                .as_str()
                                .unwrap_or_default()
                                .to_lean_str(),
                            imported,
                            local: local.name.to_lean_str(),
                        },
                    ));
                }
            }
        }
        walk::walk_import_declaration(self, declaration);
    }

    /// Records one declared binding.
    fn visit_binding_identifier(&mut self, node: &BindingIdentifier<'a>) {
        if let Some(symbol) = node.symbol_id.get() {
            self.bindings.push((node.name.to_lean_str(), symbol));
        }
    }

    /// Records one identifier read with its span.
    fn visit_identifier_reference(&mut self, node: &IdentifierReference<'a>) {
        if let Some(reference) = node.reference_id.get() {
            self.references
                .push((LocalSpan::from(node.span), reference));
        }
    }
}

/// Fills [`ModuleSummary::probe_imports`] and [`ModuleSummary::export_imports`] on
/// `summary`.
///
/// `program`, `scoping`, and `probes` must describe the same analysis buffer. `probes`
/// contains the ranges the project asked about. `exports` contains the
/// `(symbol, exported name)` pairs whose dependencies are needed. Both results are
/// sorted by `(source, imported, local)`, so callers must not read them as source
/// order.
pub(crate) fn collect(
    program: &Program<'_>,
    scoping: &Scoping,
    probes: &BTreeSet<LocalSpan>,
    exports: &[(SymbolId, LeanStr)],
    summary: &mut ModuleSummary,
) {
    if probes.is_empty() && exports.is_empty() {
        summary.probe_imports.clear();
        return;
    }
    // A symbol links to the statements that write or bind it, and a statement links to
    // the symbols it reads. Linking each written symbol directly to every read symbol
    // adds writes × reads edges per statement, which grows quadratically for a long
    // declaration list.
    let mut statement_symbols = Vec::<Vec<SymbolId>>::new();
    let mut symbol_statements = HashMap::<SymbolId, Vec<usize>>::new();
    let mut imports = HashMap::<SymbolId, ImportBinding>::new();
    let mut roots = Vec::new();
    for statement in &program.body {
        let mut references = StatementReads::default();
        references.visit_statement(statement);
        let mut symbols: Vec<_> = references
            .references
            .iter()
            .filter_map(|(_, reference)| scoping.get_reference(*reference).symbol_id())
            .collect();
        symbols.sort_unstable();
        symbols.dedup();
        if !probes.is_empty() {
            for (span, reference) in &references.references {
                if probes
                    .iter()
                    .any(|probe| probe.start <= span.start && span.end <= probe.end)
                    && let Some(symbol) = scoping.get_reference(*reference).symbol_id()
                {
                    roots.push(symbol);
                }
            }
        }
        if !symbols.is_empty() {
            let index = statement_symbols.len();
            let mut linked = false;
            for (_, reference) in &references.references {
                let reference = scoping.get_reference(*reference);
                if (reference.is_write() || references.bindings.is_empty())
                    && let Some(symbol) = reference.symbol_id()
                {
                    let statements = symbol_statements.entry(symbol).or_default();
                    if statements.last() != Some(&index) {
                        statements.push(index);
                    }
                    linked = true;
                }
            }
            for (_, symbol) in &references.bindings {
                let statements = symbol_statements.entry(*symbol).or_default();
                if statements.last() != Some(&index) {
                    statements.push(index);
                }
                linked = true;
            }
            if linked {
                statement_symbols.push(symbols);
            }
        }
        imports.extend(references.imports);
    }
    let slice = |roots: Vec<SymbolId>| {
        let mut pending = roots;
        let mut visited_symbols = HashSet::new();
        let mut visited_statements = vec![false; statement_symbols.len()];
        let mut result = Vec::new();
        while let Some(symbol) = pending.pop() {
            if !visited_symbols.insert(symbol) {
                continue;
            }
            if let Some(import) = imports.get(&symbol) {
                result.push(import.clone());
            }
            for &statement in symbol_statements.get(&symbol).into_iter().flatten() {
                if !visited_statements[statement] {
                    visited_statements[statement] = true;
                    pending.extend(&statement_symbols[statement]);
                }
            }
        }
        result.sort_by(|a, b| {
            (&a.source, &a.imported, &a.local).cmp(&(&b.source, &b.imported, &b.local))
        });
        result
    };
    summary.probe_imports = slice(roots);
    for (symbol, name) in exports {
        summary
            .export_imports
            .insert(name.clone(), slice(vec![*symbol]));
    }
}
