//! `repeated-nesting-selector` in `@utility` definitions: selectors that use `&` for
//! more than one element.
//!
//! Each `style()` call generates its own class for the element of a utility, so `& + &`
//! matches only elements that the same call styles. The utility's own class is a marker
//! class when the body writes it, so `.item + &` in `@utility item` matches every
//! element that uses the utility without a variant. No fix writes the class, because the
//! fixed selector matches more elements.

use std::ops::Range;

use lean_string::{LeanStr, ToLeanStr, ToLeanString};

use stillwind_css::{
    CssNode, CssNodeKind, SelectorTarget, absolutize_nested_selector, decode_css_escapes,
    selector_is_valid, selector_relates_subjects, selector_target,
};
use stillwind_design_system::{ThemeIndex, resolve_variant};
use stillwind_diagnostics::{LintDiagnostic, LintFinding, LintKind};

use super::super::authored_directives::{parse_variant_sequence, variant_sequences};
use super::analysis::Checker;
use super::definitions::{Definition, DefinitionKind};
use crate::compiler::expand_prefix;
use crate::compiler::variants::{VariantStep, path_selector, variant_paths};
use crate::identifiers::escaped_identifier;

/// Reports the selectors in the `@utility` definition `definition` that use `&` for more
/// than one element, as [`selector_relates_subjects`] describes.
///
/// Only rules whose `&` stands for the element of the utility are checked. In
/// `& > li { & + & { ... } }`, `&` stands for the list items of one element, so the
/// selector does not depend on which call styles it. Variant definitions are checked
/// where a candidate uses them.
pub(super) fn check_repeated_nesting(checker: &mut Checker<'_>, definition: &Definition<'_>) {
    let Some(block) = definition
        .block
        .filter(|_| definition.kind == DefinitionKind::Utility)
    else {
        return;
    };
    if !checker.enabled(LintKind::RepeatedNestingSelector) {
        return;
    }
    let text = checker.source.text();
    let class = (!definition.has_capture(text)).then(|| {
        let written = &text[definition.name.clone()];
        let name = decode_css_escapes(written).unwrap_or_else(|| LeanStr::from(written));
        format_args!(".{}", escaped_identifier(&name)).to_lean_str()
    });
    check_nodes(checker, &block.children, class.as_ref());
}

/// Checks the style rules among `nodes` and their descendants while `&` stands for the
/// element of the utility. `class` is the class selector of the utility.
fn check_nodes(checker: &mut Checker<'_>, nodes: &[CssNode], class: Option<&LeanStr>) {
    for node in nodes {
        match &node.kind {
            CssNodeKind::StyleRule { selector, block } => {
                let nested = absolutize_nested_selector(&checker.source.text()[selector.clone()]);
                if !selector_is_valid(&nested) {
                    continue;
                }
                if selector_relates_subjects(&nested) {
                    report(checker, selector.clone(), &nested, class);
                }
                if selector_target(&nested) == SelectorTarget::Attachment {
                    check_nodes(checker, &block.children, class);
                }
            }
            CssNodeKind::AtRule {
                name,
                prelude,
                block: Some(block),
            } => {
                let keeps_element = match name.as_str() {
                    "variant" => variants_keep_element(
                        &checker.source.text()[prelude.clone()],
                        checker.theme,
                    ),
                    // `&` stands for the scope root inside `@scope`.
                    "scope" => false,
                    _ => true,
                };
                if keeps_element {
                    check_nodes(checker, &block.children, class);
                }
            }
            _ => {}
        }
    }
}

/// Reports the selector at `range`, whose nested form is `nested`.
fn report(checker: &mut Checker<'_>, range: Range<usize>, nested: &str, class: Option<&LeanStr>) {
    let finding = LintFinding::new(
        LintDiagnostic::RepeatedUtilityNestingSelector {
            selector: nested.to_lean_str(),
            class: class.cloned(),
        },
        checker.span(range),
    );
    checker.report(finding);
}

/// Returns whether every sequence of the `@variant` prelude `prelude` resolves and
/// selects the element that the block applies to, unlike `*` or a variant with `@scope`.
fn variants_keep_element(prelude: &str, theme: &ThemeIndex) -> bool {
    variant_sequences(prelude).into_iter().all(|sequence| {
        let prefix = format_args!("{}:", &prelude[sequence]).to_lean_string();
        expand_prefix(&prefix, theme).is_ok_and(|prefixes| {
            prefixes.iter().all(|prefix| {
                parse_variant_sequence(prefix.trim_end_matches(':'))
                    .and_then(|variants| {
                        variants
                            .iter()
                            .map(|variant| resolve_variant(variant, theme).ok())
                            .collect::<Option<Vec<_>>>()
                    })
                    .is_some_and(|applications| {
                        variant_paths(&applications).iter().all(|path| {
                            !path
                                .iter()
                                .any(|step| matches!(step, VariantStep::Scope(_)))
                                && selector_target(&path_selector(path))
                                    == SelectorTarget::Attachment
                        })
                    })
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use stillwind_diagnostics::LintKind;

    use super::super::lint_stylesheets;
    use super::super::tests::{default_findings, finding, snapshot};
    use crate::CompilerOptions;

    #[test]
    fn selectors_that_relate_elements_of_the_utility_are_reported() {
        for (css, covered) in [
            ("@utility item { & + & { margin: 0; } }", "& + &"),
            ("@utility item { + & { margin: 0; } }", "+ &"),
            ("@utility item { &:has(+ &) { margin: 0; } }", "&:has(+ &)"),
            (
                "@utility item { &:hover { @media print { & ~ & { margin: 0; } } } }",
                "& ~ &",
            ),
            (
                "@utility item { @variant hover, or(focus,dark) { & & { margin: 0; } } }",
                "& &",
            ),
            (
                "@utility item-* { & + & { margin: --value([length]); } }",
                "& + &",
            ),
        ] {
            assert_eq!(
                default_findings(css),
                [finding(LintKind::RepeatedNestingSelector, covered)],
                "{css}"
            );
        }
    }

    #[test]
    fn selectors_that_do_not_depend_on_the_generated_class_are_not_reported() {
        assert_eq!(
            default_findings(
                "@utility item { .item + & { margin: 0; } }\
                 @utility both { :is(&, .both) + & { margin: 0; } }\
                 @utility strong { && { margin: 0; } }\
                 @utility list { & > li { & + & { margin: 0; } } }\
                 @utility kids { @variant * { & + & { margin: 0; } } }\
                 .card { & + & { margin: 0; } }"
            ),
            []
        );
    }

    #[test]
    fn the_message_names_the_class_of_a_utility_without_a_capture() {
        let options = CompilerOptions::default();
        for (css, expected) in [
            (
                "@utility item-1\\/2 { + & { margin: 0; } }",
                "write `.item-1\\/2` for",
            ),
            (
                "@utility item-* { + & { margin: --value([length]); } }",
                "write a class name for",
            ),
        ] {
            let message = lint_stylesheets(&snapshot(css, &options), &options).findings[0]
                .diagnostic
                .to_string();
            assert!(
                message.starts_with("`& + &` uses `&`") && message.contains(expected),
                "{message}"
            );
        }
    }
}
