//! Collects proven normalization omissions and checker targets from the generated AST.

use lean_string::{LeanStr, ToLeanStr};
use oxc::ast::ast::{
    CallExpression, ComputedMemberExpression, Expression, IdentifierReference, NewExpression,
    ObjectProperty, Program, PropertyKey, StaticMemberExpression, TSQualifiedName,
    TSTypeAliasDeclaration,
};
use oxc::ast_visit::{Visit, walk};
use oxc::span::{GetSpan, Span as OxcSpan};

use stillwind_ir::{CheckerBinding, FrameworkSpec, ProjectionDecision, ProjectionExpression};
use stillwind_source::{ProjectionIndex, SourceFile, Span};

/// Proven omissions, synthetic reads, and AST targets collected in traversal order.
pub(super) struct NormalizationPlan {
    pub(super) omitted: Vec<Span>,
    pub(super) ignored: Vec<Span>,
    pub(super) bindings: Vec<CheckerBinding>,
    pub(super) expressions: Vec<(Span, bool)>,
}

/// Visits generated syntax and returns only candidates accepted by the framework
/// policy.
pub(super) fn collect_plan<'a>(
    source: &'a SourceFile,
    index: &ProjectionIndex<'a>,
    framework: &'static FrameworkSpec,
    program: &Program<'_>,
) -> NormalizationPlan {
    let mut visitor = NormalizationVisitor {
        source,
        index,
        framework,
        omitted: Vec::new(),
        ignored: Vec::new(),
        bindings: Vec::new(),
        expressions: Vec::new(),
    };
    visitor.visit_program(program);
    NormalizationPlan {
        omitted: visitor.omitted,
        ignored: visitor.ignored,
        bindings: visitor.bindings,
        expressions: visitor.expressions,
    }
}

struct NormalizationVisitor<'a, 'b> {
    source: &'a SourceFile,
    index: &'b ProjectionIndex<'a>,
    framework: &'static FrameworkSpec,
    omitted: Vec<Span>,
    ignored: Vec<Span>,
    bindings: Vec<CheckerBinding>,
    expressions: Vec<(Span, bool)>,
}

impl NormalizationVisitor<'_, '_> {
    fn span(&self, span: OxcSpan) -> Span {
        Span::new(self.source.id(), span.start, span.end)
    }

    fn text(&self, span: OxcSpan) -> &str {
        self.source
            .text()
            .get(span.start as usize..span.end as usize)
            .unwrap_or_default()
    }

    fn push_omission(&mut self, mut span: Span) {
        if span.start >= span.end {
            return;
        }
        if let Some(last) = self.omitted.last_mut() {
            if span.start > last.end {
                self.omitted.push(span);
                return;
            }
            if span.start >= last.start {
                last.end = last.end.max(span.end);
                return;
            }
        }
        let first = self
            .omitted
            .partition_point(|existing| existing.end < span.start);
        let mut last = first;
        while last < self.omitted.len() && self.omitted[last].start <= span.end {
            span.start = span.start.min(self.omitted[last].start);
            span.end = span.end.max(self.omitted[last].end);
            last += 1;
        }
        if first == last {
            self.omitted.insert(first, span);
        } else {
            self.omitted[first] = span;
            if first + 1 < last {
                self.omitted.drain(first + 1..last);
            }
        }
    }

    fn fragments(&self, span: Span) -> Vec<Span> {
        let mut cursor = span.start.0;
        let mut fragments = Vec::new();
        let first = self
            .omitted
            .partition_point(|omitted| omitted.end <= span.start);
        for omitted in &self.omitted[first..] {
            if omitted.start >= span.end {
                break;
            }
            let start = omitted.start.0.max(span.start.0);
            let end = omitted.end.0.min(span.end.0);
            if start < end {
                if cursor < start {
                    fragments.push(Span::new(span.file, cursor, start));
                }
                cursor = cursor.max(end);
            }
        }
        if cursor < span.end.0 {
            fragments.push(Span::new(span.file, cursor, span.end.0));
        }
        fragments
    }

    fn keep(&mut self, decision: ProjectionDecision) -> bool {
        let ProjectionDecision::Keep {
            whole,
            retained,
            checker,
        } = decision
        else {
            return false;
        };
        if self.index.verify_fragments(&self.fragments(whole)).is_ok()
            || self
                .index
                .verify_wrapper(whole, &self.fragments(retained))
                .is_err()
        {
            return false;
        }
        if whole.start < retained.start {
            self.push_omission(Span::new(whole.file, whole.start.0, retained.start.0));
        }
        if retained.end < whole.end {
            self.push_omission(Span::new(whole.file, retained.end.0, whole.end.0));
        }
        if let Some(checker) = checker {
            self.expressions.push((checker, false));
        }
        true
    }

    /// Offers a call with a value argument and a type witness to the framework policy.
    ///
    /// `whole` is the span of the call, or of an expression that ends with the call and
    /// contains it, such as an indexed call. The callee must be an identifier or a
    /// static member of an identifier; that identifier becomes a checker binding when
    /// the policy keeps or ignores the call.
    fn helper_call(&mut self, call: &CallExpression<'_>, whole: OxcSpan) {
        if call.optional || call.arguments.len() != 2 {
            return;
        }
        let root: &IdentifierReference<'_> = match &call.callee {
            Expression::Identifier(callee) => callee,
            Expression::StaticMemberExpression(member) if !member.optional => {
                let Expression::Identifier(object) = &member.object else {
                    return;
                };
                object
            }
            _ => return,
        };
        let value = call.arguments[0].span();
        let decision = (self.framework.normalize)(ProjectionExpression::Call {
            callee: self.text(call.callee.span()),
            whole: self.span(whole),
            value: self.span(value),
            witness: self.text(OxcSpan::new(value.end, whole.end)),
        });
        let synthetic = self.index.is_unmapped_syntax(self.span(call.callee.span()));
        let ignored = matches!(decision, ProjectionDecision::IgnoreReferences)
            && synthetic
            && self
                .index
                .is_unmapped_syntax(Span::new(self.source.id(), value.end, whole.end));
        if ignored {
            self.ignored.push(self.span(whole));
        }
        if ignored || self.keep(decision) {
            self.bindings.push(CheckerBinding {
                name: root.name.to_lean_str(),
                span: self.span(root.span),
            });
        }
    }
}

impl<'a> Visit<'a> for NormalizationVisitor<'_, 'a> {
    fn visit_expression(&mut self, expression: &Expression<'a>) {
        walk::walk_expression(self, expression);
        if let Expression::Identifier(reference) = expression
            && matches!(
                (self.framework.normalize)(ProjectionExpression::Reference {
                    name: reference.name.as_str(),
                }),
                ProjectionDecision::BindGlobalHelper
            )
            && self.index.is_unmapped_syntax(self.span(reference.span))
        {
            self.bindings.push(CheckerBinding {
                name: reference.name.to_lean_str(),
                span: self.span(reference.span),
            });
        }
        self.expressions.push((
            self.span(expression.span()),
            matches!(expression, Expression::CallExpression(_)),
        ));
    }

    fn visit_ts_type_alias_declaration(&mut self, declaration: &TSTypeAliasDeclaration<'a>) {
        let definition = declaration.type_annotation.span();
        let decision = (self.framework.normalize)(ProjectionExpression::SyntheticTypeAlias {
            name: declaration.id.name.as_str(),
            definition: self.text(definition),
        });
        if matches!(decision, ProjectionDecision::IgnoreReferences)
            && self.index.is_unmapped_syntax(Span::new(
                self.source.id(),
                declaration.span.start,
                definition.start,
            ))
        {
            self.ignored.push(self.span(declaration.span));
        }
        walk::walk_ts_type_alias_declaration(self, declaration);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        walk::walk_static_member_expression(self, member);
        self.keep((self.framework.normalize)(ProjectionExpression::Member {
            receiver: self.text(member.object.span()),
            object: self.span(member.object.span()),
            whole: self.span(member.span),
            property: self.span(member.property.span),
            property_name: member.property.name.as_str(),
            optional: member.optional,
            runtime: true,
        }));
    }

    fn visit_ts_qualified_name(&mut self, name: &TSQualifiedName<'a>) {
        walk::walk_ts_qualified_name(self, name);
        self.keep((self.framework.normalize)(ProjectionExpression::Member {
            receiver: self.text(name.left.span()),
            object: self.span(name.left.span()),
            whole: self.span(name.span),
            property: self.span(name.right.span),
            property_name: name.right.name.as_str(),
            optional: false,
            runtime: false,
        }));
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk::walk_call_expression(self, call);
        self.helper_call(call, call.span);
    }

    fn visit_computed_member_expression(&mut self, member: &ComputedMemberExpression<'a>) {
        walk::walk_computed_member_expression(self, member);
        // A converter may index the result of a helper call, as in `helper(value, witness)[0]`.
        if !member.optional
            && let Expression::CallExpression(call) = &member.object
        {
            self.helper_call(call, member.span);
        }
    }

    fn visit_new_expression(&mut self, expression: &NewExpression<'a>) {
        walk::walk_new_expression(self, expression);
        let decision = (self.framework.normalize)(ProjectionExpression::Construction {
            callee: self.text(expression.callee.span()),
        });
        if matches!(decision, ProjectionDecision::IgnoreReferences)
            && self
                .index
                .is_unmapped_syntax(self.span(expression.callee.span()))
            && let (Some(first), Some(last)) =
                (expression.arguments.first(), expression.arguments.last())
            && self.index.is_unmapped_syntax(Span::new(
                self.source.id(),
                expression.callee.span().end,
                first.span().start,
            ))
            && self.index.is_unmapped_syntax(Span::new(
                self.source.id(),
                last.span().end,
                expression.span.end,
            ))
        {
            self.ignored.push(self.span(expression.span));
        }
        if let Expression::ParenthesizedExpression(parentheses) = &expression.callee {
            self.keep((self.framework.normalize)(
                ProjectionExpression::ConstructorOperand {
                    whole: self.span(parentheses.span),
                    operand: self.span(parentheses.expression.span()),
                },
            ));
        }
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        walk::walk_object_property(self, property);
        if property.computed || property.method || property.shorthand {
            return;
        }
        let PropertyKey::StaticIdentifier(key) = &property.key else {
            return;
        };
        let fragments = self.fragments(self.span(property.value.span()));
        if self.index.verify_fragments(&fragments).is_ok() {
            let value_name: LeanStr = fragments
                .iter()
                .filter_map(|span| self.source.slice(*span).ok())
                .collect();
            self.keep((self.framework.normalize)(
                ProjectionExpression::ExpandedShorthand {
                    whole: self.span(property.span),
                    key: self.span(key.span),
                    value: self.span(property.value.span()),
                    key_name: key.name.as_str(),
                    value_name: &value_name,
                },
            ));
        }
    }
}

pub(super) fn merge_omissions(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|span| (span.start, span.end));
    let mut merged: Vec<Span> = Vec::new();
    for span in spans {
        if let Some(previous) = merged.last_mut()
            && span.start <= previous.end
        {
            previous.end = previous.end.max(span.end);
        } else {
            merged.push(span);
        }
    }
    merged
}
