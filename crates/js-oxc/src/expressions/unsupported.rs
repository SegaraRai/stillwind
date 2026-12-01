//! Classification of `style()` arguments that the compiler cannot read.
//!
//! The classification uses only the syntax of the argument and the symbol table, so it
//! adds no checker probes. It selects the recovery that the finding's message names.

use lean_string::LeanStr;
use oxc::ast::ast::{Expression, IdentifierReference};
use oxc::semantic::SymbolFlags;
use oxc::span::{GetSpan, Span as OxcSpan};
use oxc::syntax::operator::BinaryOperator;

use stillwind_diagnostics::StyleInputErrorKind;

use crate::state::MacroExtractor;

/// Longest property text that a message quotes. Longer text, or text on
/// several lines, would make the message harder to read than the source location.
const MAX_QUOTED_LENGTH: usize = 40;

impl<'a> MacroExtractor<'a> {
    /// Returns the written form of a `style()` argument that no supported input form
    /// accepts. Call this only after the argument failed to resolve.
    pub(super) fn style_input_error(&self, expression: &Expression<'a>) -> StyleInputErrorKind {
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.identifier_input_error(identifier),
            Expression::StaticMemberExpression(_) | Expression::PrivateFieldExpression(_) => self
                .quoted_text(expression.span())
                .map_or(StyleInputErrorKind::Other, |expression| {
                    StyleInputErrorKind::ExternalValue { expression }
                }),
            Expression::ComputedMemberExpression(_) => StyleInputErrorKind::StoredTableLookup,
            Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
                StyleInputErrorKind::Concatenation
            }
            _ => StyleInputErrorKind::Other,
        }
    }

    /// Classifies a bare identifier by the declaration of its symbol. A parameter and a
    /// `var` binding share one symbol flag, so both read as values from outside the
    /// call, which is the common case of a `className` prop.
    fn identifier_input_error(&self, identifier: &IdentifierReference<'a>) -> StyleInputErrorKind {
        let name = LeanStr::from(identifier.name.as_str());
        let Some(symbol) = identifier
            .reference_id
            .get()
            .and_then(|reference| self.scoping.get_reference(reference).symbol_id())
        else {
            return StyleInputErrorKind::ExternalValue { expression: name };
        };
        if self.keyframes_symbols.contains_key(&symbol) {
            return StyleInputErrorKind::KeyframesDeclaration { name };
        }
        let flags = self.scoping.symbol_flags(symbol);
        if flags.contains(SymbolFlags::Import) {
            StyleInputErrorKind::ImportedValue { name }
        } else if flags.intersects(SymbolFlags::ConstVariable | SymbolFlags::BlockScopedVariable) {
            StyleInputErrorKind::LocalVariable { name }
        } else {
            StyleInputErrorKind::ExternalValue { expression: name }
        }
    }

    /// Whether `identifier` names a `style.ref()` declaration of this module.
    pub(crate) fn is_local_ref(&self, identifier: &IdentifierReference<'a>) -> bool {
        identifier
            .reference_id
            .get()
            .and_then(|reference| self.scoping.get_reference(reference).symbol_id())
            .is_some_and(|symbol| self.ref_symbols.contains_key(&symbol))
    }

    /// Returns the source text of `span` when it fits on one line and is at most
    /// [`MAX_QUOTED_LENGTH`] bytes long.
    fn quoted_text(&self, span: OxcSpan) -> Option<LeanStr> {
        let text = self
            .source
            .text()
            .get(span.start as usize..span.end as usize)?;
        (text.len() <= MAX_QUOTED_LENGTH && !text.contains(['\n', '\r', '`']))
            .then(|| LeanStr::from(text))
    }
}
