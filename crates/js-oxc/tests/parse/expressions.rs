//! Checks class, object, array, and variant expression lowering.

use stillwind_diagnostics::{LintDiagnostic, RuleGroupInputErrorKind, StyleInputErrorKind};

use super::*;

fn rule(expression: &ClassExpression) -> &RuleExpression {
    let ClassExpression::Rule(rule) = expression else {
        panic!("rule")
    };
    rule.as_ref()
}

/// Only the macro-bound callee is a style call, and literal utilities cost no probe.
#[test]
fn extracts_only_an_import_bound_style_call_with_literal_spans() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style as s } from "stillwind/react";
const props = s("px-4 text-center", "hover:bg-accent");
function local(s: (value: string) => unknown) { s("not-a-style-call"); }"#,
    )
    .unwrap();

    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );
    assert!(
        parsed.type_probes.is_empty(),
        "literal utilities need no checker queries"
    );

    assert_eq!(parsed.diagnostics, [] as [CompileError; 0]);
    assert_eq!(parsed.module.style_calls.len(), 1);
    let Some(StyleInput::Class(expression)) = parsed.module.style_calls[0].inputs.first() else {
        panic!("the first input should be a static utility string");
    };
    let RuleExpression::Utilities(first) = rule(expression) else {
        panic!("utility")
    };
    assert_eq!(first.value, "px-4 text-center");
    assert_eq!(source.slice(first.span).unwrap(), "px-4 text-center");
}

/// Arrays stay arrays and variant wrappers keep their prefix text.
#[test]
fn flattens_arrays_and_retains_variant_prefixes() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react";
declare const loading: boolean;
const props = style(["px-4", loading && "opacity-60"], { "hover:": "bg-accent" });"#,
    )
    .unwrap();

    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );

    assert!(parsed.diagnostics.is_empty(), "{:#?}", parsed.diagnostics);
    let StyleInput::Class(ClassExpression::Array(elements)) =
        &parsed.module.style_calls[0].inputs[0]
    else {
        panic!("the array should stay an array");
    };
    assert!(matches!(rule(&elements[0]), RuleExpression::Utilities(_)));
    assert!(matches!(elements[1], ClassExpression::Conditional { .. }));
    let Some(StyleInput::Class(ClassExpression::Group { entries, .. })) =
        parsed.module.style_calls[0].inputs.get(1)
    else {
        panic!("the wrapper object should be preserved in the style IR");
    };
    let GroupEntry::Class(inner) = &entries[0] else {
        panic!("expected a variant wrapper");
    };
    let RuleExpression::Variant {
        variant: StyleVariant::Prefix(prefix),
        inputs,
    } = rule(inner)
    else {
        panic!("expected a variant wrapper");
    };
    assert_eq!(prefix.value, "hover:");
    let RuleExpression::Utilities(value) = &inputs[0] else {
        panic!("expected utility")
    };
    assert_eq!(value.value, "bg-accent");
}

#[test]
fn invalid_object_entries_report_errors_or_omit_variant_values_with_lints() {
    for (argument, reason) in [
        (r#"{ "&:hover": "flex" }"#, None),
        (
            r#"{ "hover:": { class: "external" } }"#,
            Some(RuleGroupInputErrorKind::ExternalClass),
        ),
    ] {
        let source = SourceFile::new(
            FileId(1),
            None,
            None,
            format!(
                "import {{ style }} from \"stillwind/react\"; const props = style({argument});"
            ),
        )
        .unwrap();
        let parsed = parse(
            &source,
            &ModuleId::from("test.tsx"),
            &[],
            &BTreeMap::default(),
            ScriptLanguage::Tsx,
            ScriptModuleKind::Unambiguous,
        );
        if let Some(reason) = reason {
            assert!(parsed.diagnostics.is_empty(), "{argument}");
            assert_eq!(parsed.lint_findings.len(), 1);
            assert_eq!(
                parsed.lint_findings[0].diagnostic,
                LintDiagnostic::InvalidRuleGroupInput { reason }
            );
            assert_eq!(parsed.module.style_calls[0].inputs, []);
        } else {
            assert_eq!(parsed.lint_findings.len(), 1);
            assert_eq!(
                parsed.lint_findings[0].diagnostic,
                LintDiagnostic::InvalidStyleKey {
                    key: "&:hover".into(),
                    suggestion: None,
                }
            );
        }
    }
}

/// Nested wrappers keep each utility's own source span.
#[test]
fn nested_variant_wrappers_preserve_utility_source_spans() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react";
const props = style({ "hover:": ["text-red", { "[&:where(.mod)]:": "text-blue" }] });"#,
    )
    .unwrap();
    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );
    assert!(parsed.diagnostics.is_empty(), "{:#?}", parsed.diagnostics);
    let StyleInput::Class(ClassExpression::Group { entries, .. }) =
        &parsed.module.style_calls[0].inputs[0]
    else {
        panic!("wrapper object")
    };
    let GroupEntry::Class(inner) = &entries[0] else {
        panic!("outer wrapper");
    };
    let RuleExpression::Variant {
        variant: StyleVariant::Prefix(outer),
        inputs: wrapped,
    } = rule(inner)
    else {
        panic!("outer wrapper")
    };
    let [wrapped] = wrapped.as_slice() else {
        panic!("one wrapped array")
    };
    let RuleExpression::Array(elements) = wrapped else {
        panic!("wrapper array")
    };
    let RuleExpression::Group {
        inputs: inner_entries,
        ..
    } = &elements[1]
    else {
        panic!("inner wrapper object")
    };
    let RuleExpression::Variant {
        variant: StyleVariant::Prefix(inner),
        inputs,
    } = &inner_entries[0]
    else {
        panic!("inner wrapper")
    };
    let RuleExpression::Utilities(value) = &inputs[0] else {
        panic!("utility")
    };
    assert_eq!(outer.value, "hover:");
    assert_eq!(inner.value, "[&:where(.mod)]:");
    assert_eq!(value.value, "text-blue");
    assert_eq!(source.slice(value.span).unwrap(), "text-blue");
}

#[test]
fn external_class_arrays_keep_leaf_occurrences_and_spread_boundaries() {
    let source = SourceFile::new(FileId(1), None, None, "import {style} from 'stillwind/react'; const props = style({class: [first, [,, second, []], flag ? [third] : [], [...values], (fourth, fifth)]});").unwrap();
    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let StyleInput::Class(ClassExpression::Group { entries, .. }) =
        &parsed.module.style_calls[0].inputs[0]
    else {
        panic!("class group")
    };
    let GroupEntry::Class(value) = &entries[0] else {
        panic!("class entry")
    };
    let ClassExpression::ClassValue { span, arguments } = value.as_ref() else {
        panic!("external class")
    };
    assert!(source.slice(*span).unwrap().starts_with("[first,"));
    assert_eq!(
        arguments
            .iter()
            .map(|span| source.slice(*span).unwrap())
            .collect::<Vec<_>>(),
        [
            "first",
            "second",
            "flag ? [third] : []",
            "[...values]",
            "(fourth, fifth)"
        ]
    );
    let relocated = parsed
        .module
        .try_map_spans(|span| Ok::<_, ()>(Span::new(FileId(2), span.start.0 + 10, span.end.0 + 10)))
        .unwrap();
    let restored = relocated
        .try_map_spans(|span| Ok::<_, ()>(Span::new(FileId(1), span.start.0 - 10, span.end.0 - 10)))
        .unwrap();
    assert_eq!(restored, parsed.module);
}

#[test]
fn decoded_unicode_utilities_preserve_values_and_original_spans() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react";
const props = style("content-['\uD83D\uDE00']", `content-['😀']`, "content-['\uFFFD']", "content-['\\ud800']");"#,
    ).unwrap();
    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    for (input, (value, spelling)) in parsed.module.style_calls[0].inputs.iter().zip([
        ("content-['😀']", r"content-['\uD83D\uDE00']"),
        ("content-['😀']", r"content-['😀']"),
        ("content-['�']", r"content-['\uFFFD']"),
        (r"content-['\ud800']", r"content-['\\ud800']"),
    ]) {
        let StyleInput::Class(expression) = input else {
            panic!("expected a class input")
        };
        let RuleExpression::Utilities(utilities) = rule(expression) else {
            panic!("expected utilities")
        };
        assert_eq!(utilities.value, value);
        assert_eq!(source.slice(utilities.span).unwrap(), spelling);
    }
    assert_eq!(parsed.module.style_calls[0].inputs.len(), 4);
}

#[test]
fn compiled_strings_report_lone_surrogates_at_their_source() {
    for statement in [
        r#"style("\uD800");"#,
        r"style(`\uDFFF`);",
        r#"style.css("\uD800");"#,
        r"style.css(`\uD800`);",
        r"style.media(`\uD800`);",
        r#"const ref = style.ref("\uD800");"#,
        r#"const frames = style.keyframes({from: "\uD800"});"#,
        r#"const transition = style.viewTransition({label: "\uD800"});"#,
        r#"style({"\uD800": "flex"});"#,
        r#"const variants = style.recipe("flex", {variants: {"\uD800": {normal: "grid"}}});"#,
    ] {
        let source = SourceFile::new(
            FileId(1),
            None,
            None,
            format!("import {{ style }} from 'stillwind/react'; {statement}"),
        )
        .unwrap();
        let parsed = parse(
            &source,
            &ModuleId::from("test.tsx"),
            &[],
            &BTreeMap::default(),
            ScriptLanguage::Tsx,
            ScriptModuleKind::Unambiguous,
        );
        let errors: Vec<_> = parsed
            .diagnostics
            .iter()
            .filter(|error| error.diagnostic == CompileDiagnostic::InvalidUnicodeString)
            .collect();
        assert_eq!(errors.len(), 1, "{statement}: {:?}", parsed.diagnostics);
        let text = source.slice(errors[0].labels[0].span).unwrap();
        assert!(
            text.contains(r"\uD800") || text.contains(r"\uDFFF"),
            "{text}"
        );
    }
}

#[test]
fn unrelated_javascript_strings_can_contain_lone_surrogates() {
    let source = SourceFile::new(FileId(1), None, None, r#"import { style } from 'stillwind/react'; const unrelated = "\uD800"; const props = style("flex");"#).unwrap();
    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.module.style_calls[0].inputs.len(), 1);
}

#[test]
fn custom_property_lone_surrogates_keep_the_runtime_expression() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from 'stillwind/react'; const props = style({"--value": "\uD800"});"#,
    )
    .unwrap();
    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let StyleInput::Class(ClassExpression::Group { entries, .. }) =
        &parsed.module.style_calls[0].inputs[0]
    else {
        panic!("expected a group")
    };
    let GroupEntry::CustomProperty(property) = &entries[0] else {
        panic!("expected a custom property")
    };
    assert_eq!(property.static_value, None);
    assert_eq!(source.slice(property.value).unwrap(), r#""\uD800""#);
}

/// Preview labels place parentheses by operator precedence, so punctuation inside
/// strings, regular expressions, and comments does not change them. A test such as
/// `(h) || (i)` starts and ends with parentheses that do not enclose it, so a conjunct
/// cannot be derived from the plain label by adding or removing outer parentheses.
#[test]
fn conditional_labels_parenthesize_by_operator_precedence() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react";
style(a || b ? "p-1" : null, /[)(]/.test(c) ? "p-2" : null, (d ?? e) && "p-3", ({ x: "p-4" })[f ?? g], (h) || (i) ? "p-5" : null, (j || k) && (l || m) ? "p-6" : null);"#,
    )
    .unwrap();
    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );
    let labels = parsed
        .module
        .conditional_labels
        .iter()
        .map(|label| {
            [
                label.truthy.as_str(),
                label.falsy.as_str(),
                label.truthy_conjunct.as_str(),
                label.falsy_conjunct.as_str(),
                label.comparand.as_str(),
            ]
        })
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        [
            ["a || b", "!(a || b)", "(a || b)", "!(a || b)", "(a || b)"],
            [
                "/[)(]/.test(c)",
                "!/[)(]/.test(c)",
                "/[)(]/.test(c)",
                "!/[)(]/.test(c)",
                "/[)(]/.test(c)"
            ],
            ["d ?? e", "!(d ?? e)", "(d ?? e)", "!(d ?? e)", "(d ?? e)"],
            ["f ?? g", "!(f ?? g)", "(f ?? g)", "!(f ?? g)", "(f ?? g)"],
            [
                "(h) || (i)",
                "!((h) || (i))",
                "((h) || (i))",
                "!((h) || (i))",
                "((h) || (i))"
            ],
            [
                "(j || k) && (l || m)",
                "!((j || k) && (l || m))",
                "(j || k) && (l || m)",
                "!((j || k) && (l || m))",
                "((j || k) && (l || m))"
            ],
        ]
    );
}

/// The finding for an unreadable argument names the written form, so its message can
/// name a supported way to write the same styles.
#[test]
fn unreadable_style_arguments_report_their_written_form() {
    for (argument, form) in [
        (
            "text",
            StyleInputErrorKind::LocalVariable {
                name: "text".into(),
            },
        ),
        (
            "shared",
            StyleInputErrorKind::ImportedValue {
                name: "shared".into(),
            },
        ),
        (
            "className",
            StyleInputErrorKind::ExternalValue {
                expression: "className".into(),
            },
        ),
        (
            "props.className",
            StyleInputErrorKind::ExternalValue {
                expression: "props.className".into(),
            },
        ),
        ("tones[tone]", StyleInputErrorKind::StoredTableLookup),
        (r#""flex " + "p-4""#, StyleInputErrorKind::Concatenation),
        (
            "fade",
            StyleInputErrorKind::KeyframesDeclaration {
                name: "fade".into(),
            },
        ),
        ("42", StyleInputErrorKind::Other),
    ] {
        let source = SourceFile::new(
            FileId(1),
            None,
            None,
            format!(
                r#"import {{ style }} from "stillwind/react";
import {{ shared }} from "./shared";
declare const tone: "a" | "b";
const text = "flex";
const tones = {{ a: "p-1", b: "p-2" }};
const fade = style.keyframes({{ to: "opacity-100" }});
export function C({{ className, props }}: {{ className: string; props: {{ className: string }} }}) {{
  return style({argument});
}}"#
            ),
        )
        .unwrap();
        // The checker reports that the argument holds no style value.
        let start = source.text().rfind(argument).unwrap();
        let facts = [TypeFact {
            start: u32::try_from(start).unwrap(),
            end: u32::try_from(start + argument.len()).unwrap(),
            value: CheckedValue::NonAsset,
        }];
        let parsed = parse(
            &source,
            &ModuleId::from("test.tsx"),
            &facts,
            &BTreeMap::default(),
            ScriptLanguage::Tsx,
            ScriptModuleKind::Unambiguous,
        );
        let forms = parsed
            .lint_findings
            .iter()
            .filter_map(|finding| match &finding.diagnostic {
                LintDiagnostic::InvalidStyleInput { form } => Some(form.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(forms, [form], "{argument}: {:?}", parsed.diagnostics);
    }
}

/// A computed key that names a ref without a variant reports the uncalled ref, and a
/// template substitution that is not a ref builds utility text at runtime.
#[test]
fn uncalled_ref_keys_and_runtime_utility_names_report_their_cause() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react";
declare const tone: string;
const card = style.ref("card");
const key = style({ [card]: "underline" });
const text = style(`bg-${tone}-600`);"#,
    )
    .unwrap();
    let parsed = parse(
        &source,
        &ModuleId::from("test.tsx"),
        &[],
        &BTreeMap::default(),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
    );
    let diagnostics = parsed
        .lint_findings
        .iter()
        .map(|finding| finding.diagnostic.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        diagnostics,
        [
            LintDiagnostic::UncalledRefKey {
                name: "card".into()
            },
            LintDiagnostic::RuntimeUtilityName,
        ],
        "{:?}",
        parsed.diagnostics
    );
}
