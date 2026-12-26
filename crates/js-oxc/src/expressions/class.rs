//! Lowers class trees and object entries without changing expression evaluation order.

use lean_string::{LeanStr, ToLeanStr};
use oxc::ast::ast::{
    ArrayExpressionElement, Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind,
};
use oxc::span::GetSpan;
use oxc::syntax::number::ToJsString;
use oxc::syntax::operator::{LogicalOperator, UnaryOperator};

use stillwind_diagnostics::{CheckerFactsSubject, CompileDiagnostic, LintDiagnostic, LintFinding};
use stillwind_ir::{
    ClassExpression, ConditionalBranches, CustomPropertyEntry, GroupEntry, RuleExpression,
    StyleInput, StyleVariant,
};
use stillwind_source::Span;

use crate::local_span::LocalSpan;
use crate::resolution::ResolutionFailure;
use crate::state::MacroExtractor;
use crate::stored_variants::StoredVariantUse;
use stillwind_semantic::AssetKind;

impl<'a> MacroExtractor<'a> {
    /// Lowers one class-valued expression while mirroring the source structure.
    ///
    /// Returns `None` when the expression contributes no class, such as `null`,
    /// `undefined`, or `false`. Conditional tests remain even when both branches are
    /// empty.
    ///
    /// Literal array spreads are expanded; empty slots contribute no class.
    #[allow(clippy::too_many_lines)] // One exhaustive match over the class expression.
    pub(super) fn class_expression(
        &mut self,
        expression: &Expression<'a>,
    ) -> Option<ClassExpression> {
        if self.omit_kept_macros(expression) {
            return None;
        }
        match expression {
            Expression::StringLiteral(literal) => {
                Some(RuleExpression::Utilities(self.string_literal(literal)).into())
            }
            Expression::TemplateLiteral(template) => {
                let mut expressions = self.utility_template_expressions(template)?;
                match expressions.len() {
                    0 => None,
                    1 => expressions.pop(),
                    _ => Some(ClassExpression::Array(expressions)),
                }
            }
            Expression::LogicalExpression(expression)
                if expression.operator == LogicalOperator::And =>
            {
                let test = self.source_span(expression.left.span());
                self.record_conditional_label(&expression.left);
                let consequent = self.class_expression_sequence(&expression.right);
                Some(ClassExpression::Conditional {
                    test,
                    branches: ConditionalBranches::And { consequent },
                })
            }
            Expression::ConditionalExpression(expression) => {
                let test = self.source_span(expression.test.span());
                self.record_conditional_label(&expression.test);
                let consequent = self.class_expression_sequence(&expression.consequent);
                let alternate = self.class_expression_sequence(&expression.alternate);
                Some(ClassExpression::Conditional {
                    test,
                    branches: ConditionalBranches::Ternary {
                        consequent,
                        alternate,
                    },
                })
            }
            Expression::ParenthesizedExpression(parenthesized) => {
                self.class_expression(&parenthesized.expression)
            }
            Expression::ArrayExpression(array) => {
                let mut elements = Vec::new();
                for element in &array.elements {
                    match element {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            if matches!(
                                spread.argument.get_inner_expression(),
                                Expression::ArrayExpression(_)
                            ) {
                                elements.extend(self.class_expression_sequence(&spread.argument));
                            } else {
                                self.omit_input(spread.span);
                                self.lint_findings.push(LintFinding::new(
                                    LintDiagnostic::StyleArraySpread,
                                    self.source_span(spread.span),
                                ));
                            }
                        }
                        ArrayExpressionElement::Elision(_) => {}
                        _ => {
                            if let Some(expression) = element.as_expression()
                                && let Some(value) = self.class_expression(expression)
                            {
                                elements.push(value);
                            }
                        }
                    }
                }
                if elements.is_empty() {
                    None
                } else {
                    Some(ClassExpression::Array(elements))
                }
            }
            Expression::ObjectExpression(object) => self.object_class_expression(object),
            Expression::NullLiteral(_) => None,
            Expression::BooleanLiteral(value) if !value.value || self.in_recipe => None,
            Expression::Identifier(value) if value.name == "undefined" => None,
            Expression::Identifier(_) => {
                let failure = self
                    .asset_candidates(expression, AssetKind::Style)
                    .err()
                    .unwrap_or(ResolutionFailure::Unsupported);
                self.omit_input(expression.span());
                self.report_resolution_failure(
                    expression,
                    failure,
                    LintDiagnostic::InvalidStyleInput {
                        form: self.style_input_error(expression),
                    },
                    CompileDiagnostic::CheckerFactsRequired {
                        subject: CheckerFactsSubject::StyleInput,
                    },
                );
                None
            }
            _ => {
                if let Some(mut rules) = self.table_lookup(expression) {
                    return match rules.len() {
                        0 => None,
                        1 => rules.pop().map(Into::into),
                        _ => Some(RuleExpression::Array(rules).into()),
                    };
                }
                if let Some(StyleInput::Class(class)) = self.collect_ref_projection(expression) {
                    return Some(class);
                }
                if let Some(keyframes) = self.keyframes_use(expression) {
                    return Some(keyframes);
                }
                if let Some(transition) = self.view_transition_use(expression) {
                    return match transition {
                        StyleInput::ViewTransitionUse { transition, name } => {
                            Some(RuleExpression::ViewTransitionUse { transition, name }.into())
                        }
                        StyleInput::DynamicViewTransitionUse {
                            value,
                            transitions,
                            name,
                        } => Some(
                            RuleExpression::DynamicViewTransitionUse {
                                value,
                                transitions,
                                name,
                            }
                            .into(),
                        ),
                        _ => None,
                    };
                }
                if self
                    .consumed_use_spans
                    .contains(&LocalSpan::from(expression.span()))
                {
                    self.omit_input(expression.span());
                    return None;
                }
                let previous_errors = self.diagnostics.len();
                self.report_unconsumed_expression(expression);
                if let Expression::CallExpression(call) = expression
                    && self.asset_candidates(&call.callee, AssetKind::Style)
                        != Err(ResolutionFailure::MissingFacts)
                {
                    self.report_unconsumed_call(call);
                }
                self.omit_input(expression.span());
                if self.diagnostics.len() != previous_errors {
                    return None;
                }
                let failure = self
                    .asset_candidates(expression, AssetKind::Style)
                    .err()
                    .unwrap_or(ResolutionFailure::Unsupported);
                self.report_resolution_failure(
                    expression,
                    failure,
                    LintDiagnostic::InvalidStyleInput {
                        form: self.style_input_error(expression),
                    },
                    CompileDiagnostic::CheckerFactsRequired {
                        subject: CheckerFactsSubject::StyleInput,
                    },
                );
                None
            }
        }
    }

    /// Lowers an expression to the sequence of class expressions it contributes.
    ///
    /// Returns zero or one expression in source order. An empty vector means the source
    /// expression contributes no class.
    fn class_expression_sequence(&mut self, expression: &Expression<'a>) -> Vec<ClassExpression> {
        self.class_expression(expression).into_iter().collect()
    }

    /// Lowers a `style({...})` object into class entries, custom properties, and
    /// wrappers.
    ///
    /// Keys are interpreted by shape: `class` passes a user value through, `--*` keys
    /// become inline custom properties, and a key ending in `:` becomes a variant
    /// wrapper. The keys `""` and `":"` group rule inputs without adding variants.
    /// Computed keys resolve to literal names or ref variants. Literal object spreads
    /// are expanded with the last value of each known key.
    fn object_class_expression(
        &mut self,
        object: &ObjectExpression<'a>,
    ) -> Option<ClassExpression> {
        let mut entries = Vec::new();
        let mut properties = Vec::new();
        self.collect_object_properties(object, &mut properties);
        for property in properties {
            let name = self.static_property_name(&property.key);
            if property.key.is_computed()
                && let Some(key) = property.key.as_expression()
                && self.omit_nested_macro(key, property.span)
            {
                continue;
            }
            // Class and custom-property values are kept as JavaScript; rule-group
            // values are lowered as inputs.
            if name
                .as_ref()
                .is_some_and(|name| name.value == "class" || name.value.starts_with("--"))
                && self.omit_nested_macro(&property.value, property.span)
            {
                continue;
            }
            if property.key.is_computed() && name.is_none() {
                if let Some(entry) = self.computed_variant_entry(property) {
                    entries.push(entry);
                }
                continue;
            }
            if name.as_ref().is_some_and(|name| name.value == "class") {
                let mut arguments = Vec::new();
                self.collect_class_arguments(&property.value, &mut arguments);
                entries.push(GroupEntry::Class(Box::new(ClassExpression::ClassValue {
                    span: self.source_span(property.value.span()),
                    arguments,
                })));
                continue;
            }
            let Some(name) = name else {
                self.omit_input(property.span);
                let key = property.key.span();
                self.lint_findings.push(LintFinding::new(
                    LintDiagnostic::InvalidStyleKey {
                        key: self
                            .source
                            .text()
                            .get(key.start as usize..key.end as usize)
                            .unwrap_or_default()
                            .into(),
                        suggestion: None,
                    },
                    self.source_span(key),
                ));
                continue;
            };
            if name.value.starts_with("--") {
                entries.push(GroupEntry::CustomProperty(CustomPropertyEntry {
                    name,
                    value: self.source_span(property.value.span()),
                    static_value: static_css_value(&property.value),
                    optional: may_be_nullish(&property.value),
                }));
                continue;
            }
            if name.value.is_empty() || name.value == ":" {
                if let Some(entry) = self.rule_entry(None, &property.value) {
                    entries.push(entry);
                }
                continue;
            }
            if !name.value.ends_with(':') {
                self.omit_input(property.span);
                self.lint_findings.push(LintFinding::new(
                    LintDiagnostic::InvalidStyleKey {
                        key: name.value,
                        suggestion: None,
                    },
                    name.span,
                ));
                continue;
            }
            if let Some(entry) = self.rule_entry(Some(StyleVariant::Prefix(name)), &property.value)
            {
                entries.push(entry);
            }
        }
        if entries.is_empty() {
            None
        } else {
            Some(ClassExpression::Group {
                span: self.source_span(object.span),
                entries,
            })
        }
    }

    /// Resolves a computed variant key and omits its property when the key is unusable.
    ///
    /// The key is a ref variant or a stored variant. A stored variant expands into one
    /// wrapper for each of its variants, nested from the outermost.
    fn computed_variant_entry(&mut self, property: &ObjectProperty<'a>) -> Option<GroupEntry> {
        // Nested receivers need checker queries even when this key cannot resolve yet.
        let inputs = self.rule_inputs(&property.value);
        let key = property.key.as_expression();
        let variants = match key.map(|key| self.template_substitution(key)) {
            Some(StoredVariantUse::Variants(variants)) => variants,
            Some(StoredVariantUse::Omitted) => {
                self.omit_input(property.span);
                return None;
            }
            Some(StoredVariantUse::NotStored) | None => {
                self.omit_input(property.span);
                let diagnostic = match key.map(Expression::get_inner_expression) {
                    Some(Expression::Identifier(identifier)) if self.is_local_ref(identifier) => {
                        LintDiagnostic::UncalledRefKey {
                            name: identifier.name.as_str().into(),
                        }
                    }
                    _ => LintDiagnostic::InvalidComputedStyleKey,
                };
                self.lint_findings.push(LintFinding::new(
                    diagnostic,
                    self.source_span(property.key.span()),
                ));
                return None;
            }
        };
        let mut variants = variants.into_iter().rev();
        let mut expression = RuleExpression::Variant {
            variant: variants.next()?,
            inputs: inputs?,
        };
        for variant in variants {
            expression = RuleExpression::Variant {
                variant,
                inputs: vec![expression],
            };
        }
        Some(GroupEntry::Class(Box::new(expression.into())))
    }

    /// Keeps the first key position and last value when literal objects overwrite keys.
    fn collect_object_properties<'b>(
        &mut self,
        object: &'b ObjectExpression<'a>,
        properties: &mut Vec<&'b ObjectProperty<'a>>,
    ) {
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Expression::ObjectExpression(object) =
                        spread.argument.get_inner_expression()
                    {
                        self.collect_object_properties(object, properties);
                    } else {
                        self.omit_input(spread.span);
                        self.lint_findings.push(LintFinding::new(
                            LintDiagnostic::StyleObjectSpread,
                            self.source_span(spread.span),
                        ));
                    }
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    // A later method replaces an earlier property with the same key at
                    // runtime, so the earlier value must not be lowered.
                    if let Some(name) = self.static_property_name(&method.key)
                        && let Some(index) = properties.iter().position(|other| {
                            self.static_property_name(&other.key)
                                .is_some_and(|other| other.value == name.value)
                        })
                    {
                        properties.remove(index);
                    }
                    self.omit_input(method.span);
                    self.lint_findings.push(LintFinding::new(
                        LintDiagnostic::InvalidStyleProperty,
                        self.source_span(method.span),
                    ));
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    let previous = self.static_property_name(&property.key).and_then(|name| {
                        properties.iter().position(|other| {
                            self.static_property_name(&other.key)
                                .is_some_and(|other| other.value == name.value)
                        })
                    });
                    if let Some(index) = previous {
                        properties[index] = property;
                    } else {
                        properties.push(property);
                    }
                }
            }
        }
    }

    /// Expands external class arrays into original-source argument spans.
    /// Spread arrays stay intact because iteration and clsx consumption accept
    /// different values. Guarded arrays remain inside their original expression.
    fn collect_class_arguments(&self, expression: &Expression<'a>, arguments: &mut Vec<Span>) {
        if let Expression::ArrayExpression(array) = expression.get_inner_expression()
            && !array
                .elements
                .iter()
                .any(|element| matches!(element, ArrayExpressionElement::SpreadElement(_)))
        {
            for element in &array.elements {
                if let Some(value) = element.as_expression() {
                    self.collect_class_arguments(value, arguments);
                }
            }
        } else {
            arguments.push(self.source_span(expression.span()));
        }
    }
}

/// Preconverts a custom-property literal to the text produced by the CSS-value helper.
///
/// Unwraps source parentheses and type wrappers. Strings and expression-free templates
/// use their decoded text, numbers use JavaScript number formatting, and booleans
/// become one space or `initial`. Unary negation is supported only for a numeric
/// literal operand. Returns `None` for other expressions, an unavailable cooked
/// template value, or a lone surrogate. These values retain their runtime conversion.
fn static_css_value(expression: &Expression<'_>) -> Option<LeanStr> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(value) => value.value.as_str().map(ToLeanStr::to_lean_str),
        Expression::BooleanLiteral(value) => Some(if value.value { " " } else { "initial" }.into()),
        Expression::NumericLiteral(value) => Some(value.value.to_js_string().to_lean_str()),
        Expression::UnaryExpression(value) if value.operator == UnaryOperator::UnaryNegation => {
            if let Expression::NumericLiteral(number) = value.argument.get_inner_expression() {
                Some((-number.value).to_js_string().to_lean_str())
            } else {
                None
            }
        }
        Expression::TemplateLiteral(value) if value.expressions.is_empty() => value
            .quasis
            .first()?
            .value
            .cooked
            .as_ref()
            .and_then(|value| value.as_str())
            .map(ToLeanStr::to_lean_str),
        _ => None,
    }
}

/// Returns whether an expression can evaluate to null or undefined, judging only by its
/// syntax. An identifier, a call, and a member access always can, whatever their type.
fn may_be_nullish(expression: &Expression<'_>) -> bool {
    match expression.get_inner_expression() {
        Expression::StringLiteral(_)
        | Expression::TemplateLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::BinaryExpression(_)
        | Expression::NewExpression(_) => false,
        Expression::UnaryExpression(value) => value.operator == UnaryOperator::Void,
        Expression::ConditionalExpression(value) => {
            may_be_nullish(&value.consequent) || may_be_nullish(&value.alternate)
        }
        Expression::LogicalExpression(value) => match value.operator {
            // The left operand is the result only when it is neither null nor undefined.
            LogicalOperator::Coalesce | LogicalOperator::Or => may_be_nullish(&value.right),
            LogicalOperator::And => may_be_nullish(&value.left) || may_be_nullish(&value.right),
        },
        _ => true,
    }
}
