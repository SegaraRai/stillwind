//! Module declarations in the client scripts of an Astro projection.
//!
//! The projection inserts each client script body as `{() => {body}}` into its `script`
//! element, so the top level of an original script becomes the body of a generated
//! function. The parser reports the `import` and `export` declarations there, although
//! they are valid in the original script. [`ClientModuleDeclarations`] recognizes these
//! reports. Declarations nested deeper in a client script stay errors.

use oxc::ast::ast::{ArrowFunctionBody, JSXChild, JSXElement, JSXExpression, Program, Statement};
use oxc::ast_visit::{Visit, walk};
use oxc::diagnostics::OxcDiagnostic;
use oxc::span::GetSpan;

use stillwind_ir::AdapterKind;

/// UTF-8 length of both the `import` and the `export` keyword.
const KEYWORD_LENGTH: u32 = 6;

/// Start offsets of the module declarations at the top level of client scripts.
#[derive(Default)]
pub(crate) struct ClientModuleDeclarations {
    /// UTF-8 offsets in the parsed buffer.
    starts: Vec<u32>,
}

impl ClientModuleDeclarations {
    /// Collects the declarations of `program`, which the converter for `adapter`
    /// generated. The result is empty for direct input and for adapters other than Astro.
    pub(crate) fn collect(program: &Program<'_>, adapter: Option<AdapterKind>) -> Self {
        let mut declarations = Self::default();
        if adapter == Some(AdapterKind::Astro) {
            declarations.visit_program(program);
        }
        declarations
    }

    /// Returns whether `diagnostic` reports only the placement of a collected
    /// declaration. The parser labels such a report with the `import` or `export` keyword.
    pub(crate) fn permits(&self, diagnostic: &OxcDiagnostic) -> bool {
        diagnostic.labels.first().is_some_and(|label| {
            label.len() == KEYWORD_LENGTH && self.starts.contains(&label.offset())
        })
    }
}

impl<'a> Visit<'a> for ClientModuleDeclarations {
    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        if element
            .opening_element
            .name
            .get_identifier_name()
            .is_some_and(|name| name == "script")
            && let [JSXChild::ExpressionContainer(container)] = element.children.as_slice()
            && let JSXExpression::ArrowFunctionExpression(function) = &container.expression
            && let ArrowFunctionBody::FunctionBody(body) = &function.body
        {
            self.starts.extend(
                body.statements
                    .iter()
                    .filter(|statement| {
                        statement.is_module_declaration()
                            || matches!(statement, Statement::TSImportEqualsDeclaration(_))
                    })
                    .map(|statement| statement.span().start),
            );
        }
        walk::walk_jsx_element(self, element);
    }
}
