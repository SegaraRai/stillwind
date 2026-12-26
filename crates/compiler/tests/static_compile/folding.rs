//! Public compiler contracts for fragment layouts, macro contracts, and source
//! attribution.
//!
//! Cases compile authored calls through the frontend, then inspect output, helper
//! bindings, typed findings, and independently converted source coordinates.

use std::sync::OnceLock;

use stillwind_compiler::{CompileResult, CompilerOptions, SourceTransform, render_transforms};
use stillwind_design_system::DesignSystemSnapshot;
use stillwind_diagnostics::{LintDiagnostic, LintFinding, LintKind, LintSeverity};
use stillwind_ir::{ScriptLanguage, ScriptModuleKind};
use stillwind_js_oxc::OxcSourceAnalyzer;
use stillwind_source::{CssSourceName, FileId, ModuleId, SourceFile};
use stillwind_test_support::css_source;

use super::compile_with_snapshot;
use crate::Compiler;

/// Compiles a TypeScript call body under one framework import and the shared standard
/// theme.
///
/// # Panics
///
/// Panics when a source/fixture cannot be constructed or compilation reports errors.
fn compile(framework: &str, body: &str) -> (SourceFile, CompileResult) {
    static SNAPSHOT: OnceLock<DesignSystemSnapshot> = OnceLock::new();

    let snapshot = SNAPSHOT.get_or_init(|| {
        DesignSystemSnapshot::from_source(
            &css_source(FileId(2), "@theme {}").unwrap(),
            CssSourceName::from("stillwind.css"),
            CompilerOptions::default().design_system(),
        )
        .unwrap()
    });
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        format!("import {{ style }} from 'stillwind/{framework}';\n{body}"),
    )
    .unwrap();
    let result = compile_with_snapshot(&source, snapshot, "test.ts", ScriptLanguage::Ts);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    (source, result)
}

/// Checks the same custom-property call against object-style and string-style framework
/// outputs.
#[test]
fn custom_properties_use_each_framework_style_format() {
    for fw in ["react", "preact", "solid", "vue", "svelte", "astro"] {
        let (source, result) = compile(
            fw,
            r#"const props = style("left-(--progress)", { "--progress": progress });"#,
        );
        result.apply_to_source(&source).unwrap();
        let replacement = &result.transforms[0].replacement;
        assert_eq!(
            replacement.matches("stillwindCssValue(progress)").count(),
            1
        );
        assert!(replacement.contains(if fw == "react" {
            "className:"
        } else {
            "class:"
        }));
        if matches!(fw, "svelte" | "astro") {
            assert!(
                replacement
                    .contains("style:stillwindClassStringStyleValue(stillwindCustomProperties({"),
                "{replacement}"
            );
        } else {
            assert!(
                replacement.contains("style:stillwindCustomProperties({"),
                "{replacement}"
            );
        }
        assert!(result.css.contains("left:var(--progress)"));
        assert!(
            result.lint_findings.is_empty(),
            "{:?}",
            result.lint_findings
        );
    }
}

#[test]
fn ordinary_calls_fold_across_channels_without_pure_annotations() {
    for fw in ["react", "svelte"] {
        let (_, result) = compile(
            fw,
            r#"const props = style({ "--x": f() }, { "--value": g() }, { "--y": h() });"#,
        );
        assert_eq!(result.lint_findings, [] as [LintFinding; 0]);
        let code = &result.transforms[0].replacement;
        for call in ["f()", "g()", "h()"] {
            assert_eq!(code.matches(call).count(), 1);
        }
    }
}

/// Checks duplicate-name serialization limits without losing contributions.
#[test]
fn unimpeded_and_duplicate_records_do_not_report_order_findings() {
    for fw in ["react", "svelte"] {
        for body in [
            "const props = style({ '--x': f() }, { '--y': g() });",
            "const props = style({ '--x': f() }, { '--x': g() });",
        ] {
            let (_, result) = compile(fw, body);
            assert_eq!(result.lint_findings, [] as [LintFinding; 0]);
            let code = &result.transforms[0].replacement;
            assert_eq!(code.matches("f()").count(), 1);
            assert_eq!(code.matches("g()").count(), 1);
            assert!(code.find("f()").unwrap() < code.find("g()").unwrap());
        }
    }
}

/// Checks that a conditional custom-property use keeps one guard and each branch value.
#[test]
fn conditional_custom_properties_keep_one_guard_and_branch_values() {
    let (_, result) = compile(
        "svelte",
        "const props = style(flag ? { '--x': f(), '--y': g() } : { '--x': h() });",
    );
    let code = &result.transforms[0].replacement;
    assert_eq!(code.matches("(flag)").count(), 1);
    for call in ["f()", "g()", "h()"] {
        assert_eq!(code.matches(call).count(), 1, "{code}");
    }
    assert_eq!(result.lint_findings, [] as [LintFinding; 0]);
}

/// Keeps async work outside the macro while preserving source-owned value reads.
#[test]
fn custom_values_use_precomputed_async_results_and_original_this() {
    for body in [
        "async function make() { const value = await read(); return style({ '--x': value }); }",
        "class Component { props = style({ '--x': this.value }); }",
    ] {
        let (source, result) = compile("svelte", body);
        let code = result.apply_to_source(&source).unwrap();
        assert!(code.contains(if body.starts_with("async") {
            "await read()"
        } else {
            "this.value"
        }));
    }
}

/// Compares CSS allocation with and without a runtime custom-property contribution.
#[test]
fn css_and_class_identity_do_not_depend_on_property_folding() {
    let (_, plain) = compile("react", "const props = style('flex');");
    let (_, custom) = compile("react", "const props = style('flex', { '--x': f() });");
    assert_eq!(plain.css, custom.css);
    assert_eq!(plain.classes[0].class_name, custom.classes[0].class_name);
    assert_eq!(plain.classes[0].guard_path, custom.classes[0].guard_path);
}

/// Reserves the default helper name to verify that deferred rendering respects binding
/// collisions.
#[test]
fn deferred_helpers_remain_binding_safe() {
    let (source, result) = compile(
        "react",
        "const stillwindCssValue = 1; const props = style({ '--x': value });",
    );
    let code = result.apply_to_source(&source).unwrap();
    assert!(
        code.contains("stillwindCssValue as stillwindCssValue_1"),
        "{code}"
    );
    assert!(code.contains("stillwindCssValue_1(value)"));
}

/// Drops empty conditions while retaining guards for nonempty contributions.
#[test]
fn empty_branches_keep_only_guards_with_contributions() {
    for expression in [
        "test() ? [] : []",
        "test() && []",
        "test() ? [[], { '--x': value() }] : []",
    ] {
        let (_, result) = compile("react", &format!("const props = style({expression});"));
        let code = &result.transforms[0].replacement;
        assert_eq!(
            code.matches("test()").count(),
            usize::from(expression.contains("value()")),
            "{code}"
        );
        if expression.contains("value()") {
            assert_eq!(code.matches("value()").count(), 1, "{code}");
        }
    }
}

/// Exercises identifiers, property reads, and ordinary calls across interleaved
/// channels in every framework.
#[test]
fn pure_records_can_reorder_evaluations_but_keep_runtime_key_order() {
    for fw in ["react", "preact", "solid", "vue", "svelte", "astro"] {
        for value in ["x", "object.value", "f(x)", "f?.(g())", "new URL(path)"] {
            let (_, result) = compile(
                fw,
                &format!(
                    "const props = style({{ '--x': {value} }}, {{ '--value': data }}, {{ '--y': y }}, 'flex');"
                ),
            );
            let code = &result.transforms[0].replacement;
            assert!(
                result.lint_findings.is_empty(),
                "{value}: {:?}",
                result.lint_findings
            );
            assert!(
                code.find("class").unwrap() < code.find("--value").unwrap(),
                "{code}"
            );
            assert!(
                code.find("style:").unwrap() < code.find("--x").unwrap()
                    && code.find("--x").unwrap() < code.find("--value").unwrap()
                    && code.find("--value").unwrap() < code.find("--y").unwrap(),
                "{code}"
            );
        }
    }
}

/// Removes nested empty guards without requiring annotations on calls.
#[test]
fn empty_conditions_are_removed_recursively_under_the_contract() {
    for test in [
        "flag",
        "object.value",
        "check(flag)",
        "check?.()",
        "check(other())",
    ] {
        for expression in [
            format!("{test} ? [] : []"),
            format!("{test} && []"),
            format!("outer ? [{test} && []] : []"),
            format!("[{test} ? [] : [], 'flex']"),
        ] {
            let (_, result) = compile("react", &format!("const props = style({expression});"));
            let code = &result.transforms[0].replacement;
            assert!(
                !code.contains("flag")
                    && !code.contains("object.value")
                    && !code.contains("check("),
                "{expression}: {code}"
            );
            assert!(!code.contains("outer"), "{expression}: {code}");
        }
    }
}

/// Compares UTF-16 slices independently for reordered duplicates, guards, bases, and
/// Unicode values.
#[test]
fn source_mappings_follow_reordered_occurrences_and_conditional_tests() {
    for fw in ["react", "preact", "solid", "vue", "svelte", "astro"] {
        for body in [
            "// 😀\r\nconst props = style({ '--x': same },\r\n { class: other },\r\n { '--y': same }, 'flex');",
            "const props = style(test() ? { '--x': f() } : { '--y': g() });",
            "const props = style('flex', flag && 'block', { class: classes });",
            "const base = style('flex'); const props = style(base, { '--x': value });",
            "const props = style({ '--x': `😀${value}\n日本語` });",
        ] {
            let (source, result) = compile(fw, body);
            let rendered = render_transforms(&source, &result.transforms).unwrap();
            let source_utf16 = source.text().encode_utf16().collect::<Vec<_>>();
            let generated_utf16 = rendered.code.encode_utf16().collect::<Vec<_>>();
            let expressions = rendered
                .mappings
                .iter()
                .flat_map(|mapping| &mapping.expressions)
                .collect::<Vec<_>>();
            assert!(!expressions.is_empty(), "{body}");
            for expression in &expressions {
                assert!(expression.exact);
                assert_eq!(
                    &generated_utf16
                        [expression.generated_start as usize..expression.generated_end as usize],
                    &source_utf16
                        [expression.original_start as usize..expression.original_end as usize],
                    "{fw}: {body}"
                );
            }
            if body.contains("other") {
                let originals = expressions
                    .iter()
                    .map(|mapping| mapping.original_start)
                    .collect::<Vec<_>>();
                assert!(
                    originals.windows(2).any(|pair| pair[0] > pair[1]),
                    "{originals:?}"
                );
                let same = expressions
                    .iter()
                    .filter(|mapping| {
                        String::from_utf16(
                            &source_utf16
                                [mapping.original_start as usize..mapping.original_end as usize],
                        )
                        .unwrap()
                            == "same"
                    })
                    .collect::<Vec<_>>();
                assert_eq!(same.len(), 2);
                assert_ne!(same[0].original_start, same[1].original_start);
            }
            if body.contains("test()") {
                assert_eq!(expressions.len(), 3);
            }
        }
    }
}

/// Checks authored grouping in a custom-property value remains part of its mapped
/// expression.
#[test]
fn custom_values_keep_authored_parentheses_and_source_mapping() {
    for expression in [
        "(first(), second())",
        "((first(), second()))",
        "(flag ? left : right)",
        "(() => 1)",
    ] {
        let (source, result) = compile(
            "react",
            &format!("const props = style({{ '--x': {expression} }});"),
        );
        let transform = &result.transforms[0];
        assert!(
            transform
                .replacement
                .contains(&format!("stillwindCssValue({expression})")),
            "{}",
            transform.replacement
        );
        assert!(
            transform.replacement.contains("\"--x\":"),
            "{}",
            transform.replacement
        );
        assert_eq!(transform.expressions.len(), 1);
        let mapping = &transform.expressions[0];
        assert_eq!(source.slice(mapping.original).unwrap(), expression);
        assert_eq!(
            &transform.replacement[mapping.start..mapping.end],
            expression
        );
    }
}

#[test]
fn class_arguments_flatten_arrays_and_merge_trailing_clsx() {
    let (source, result) = compile(
        "react",
        r#"const props = style("p-2", ["m-2", [loading && "opacity-50"]], emphasized ? "px-2" : "px-4", { class: ["legacy-button", loading && "is-loading"] });"#,
    );
    let edit = &result.transforms[0];
    assert!(
        edit.replacement
            .contains("\"legacy-button\",loading && \"is-loading\"")
    );
    render_transforms(&source, &result.transforms).unwrap();
}

#[test]
fn flattened_guards_keep_distinct_unicode_source_mappings() {
    let (source, result) = compile(
        "react",
        "const props = style(\"p-2\", [[状態 && \"m-2\"], [状態 && \"px-2\"]]);",
    );
    let edit = &result.transforms[0];
    let guards = edit
        .expressions
        .iter()
        .filter(|m| source.slice(m.original).unwrap() == "状態")
        .collect::<Vec<_>>();
    assert_eq!(guards.len(), 2);
    assert_ne!(guards[0].original, guards[1].original);
    for mapping in guards {
        assert_eq!(&edit.replacement[mapping.start..mapping.end], "状態");
    }
    render_transforms(&source, &result.transforms).unwrap();
}

#[test]
fn external_classes_and_later_guards_keep_authored_values() {
    let (_, result) = compile(
        "react",
        r#"const props = style({ class: ["legacy", loading && "is-loading"] }, check() && "p-2");"#,
    );
    let code = &result.transforms[0].replacement;
    for value in ["loading &&", "check()", "\"legacy\"", "\"is-loading\""] {
        assert_eq!(code.matches(value).count(), 1, "{code}");
    }
}

#[test]
fn nested_conditions_collect_each_regions_rules_once() {
    let (_, result) = compile(
        "react",
        "const props = style(enabled && ['m-2', inner && 'm-4', 'm-8']);",
    );
    assert_eq!(result.classes.len(), 3, "{:?}", result.classes);
    assert_eq!(result.classes[0].guard_path.len(), 1);
    assert_eq!(result.classes[1].guard_path.len(), 2);
    assert_eq!(result.classes[2].guard_path.len(), 1);
    let before = &result.classes[0].class_name;
    let inner = &result.classes[1].class_name;
    let after = &result.classes[2].class_name;
    let before_css = result.css.find(&format!(".{before}{{")).unwrap();
    let inner_css = result.css.find(&format!(".{inner}{{")).unwrap();
    let after_css = result.css.find(&format!(".{after}{{")).unwrap();
    assert!(
        before_css < inner_css && inner_css < after_css,
        "{}",
        result.css
    );
    assert!(result.css[before_css..inner_css].contains("margin:"));
}

#[test]
fn nested_props_condition_splits_surrounding_rule_region() {
    let (_, result) = compile(
        "react",
        "const props = style(enabled && ['m-2', inner && { '--x': size }, 'm-8']);",
    );
    assert_eq!(result.classes.len(), 2, "{:?}", result.classes);
    assert!(
        result
            .classes
            .iter()
            .all(|class| class.guard_path.len() == 1)
    );
    let first = &result.classes[0].class_name;
    let last = &result.classes[1].class_name;
    assert!(
        result.css.find(&format!(".{first}{{")).unwrap()
            < result.css.find(&format!(".{last}{{")).unwrap()
    );
    let output = result.transforms[0].replacement.as_str();
    assert_eq!(output.matches("inner").count(), 1, "{output}");
}

#[test]
fn multiple_clsx_calls_merge_without_losing_source_occurrences() {
    let (source, result) = compile(
        "react",
        "const props = style('flex', {class: getClasses()}, test() && 'p-2', {class: getClasses()});",
    );
    let edit = &result.transforms[0];
    assert_eq!(edit.replacement.matches("getClasses()").count(), 2);
    assert_eq!(edit.replacement.matches("test()").count(), 1);
    let calls = edit
        .expressions
        .iter()
        .filter(|mapping| source.slice(mapping.original).unwrap() == "getClasses()")
        .collect::<Vec<_>>();
    assert_eq!(calls.len(), 2);
    assert_ne!(calls[0].original, calls[1].original);
    render_transforms(&source, &result.transforms).unwrap();
}

#[test]
fn macro_contract_findings_retain_output_even_for_empty_conditions() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        "import {style} from 'stillwind/react'; const props = style(index++ ? [] : []);",
    )
    .unwrap();
    let theme = css_source(FileId(2), "@theme {}").unwrap();
    let result = Compiler::compile_source(
        &OxcSourceAnalyzer,
        &source,
        &ModuleId::from("test.tsx"),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
        &theme,
        &CssSourceName::from("stillwind.css"),
        &CompilerOptions::default(),
    );
    assert!(
        result
            .lint_findings
            .iter()
            .any(|error| error.diagnostic == LintDiagnostic::MutatingMacroArgument)
    );
    assert_ne!(result.transforms, [] as [SourceTransform; 0]);
    assert_eq!(
        result
            .lint_settings
            .reporting_severity(LintKind::MutatingMacroArgument),
        LintSeverity::Deny
    );
}

#[test]
fn external_class_arrays_flatten_with_exact_leaf_mappings() {
    let (source, result) = compile(
        "react",
        "const props = style({class: [same, [,, '日本😀', same, []], flag && ['later']]});",
    );
    let edit = &result.transforms[0];
    assert!(
        edit.replacement
            .contains("stillwindClsx(same,'日本😀',same,flag && ['later'])"),
        "{}",
        edit.replacement
    );
    assert_eq!(edit.expressions.len(), 4);
    assert_ne!(edit.expressions[0].original, edit.expressions[2].original);
    for mapping in &edit.expressions {
        assert_eq!(
            source.slice(mapping.original).unwrap(),
            &edit.replacement[mapping.start..mapping.end]
        );
    }
    render_transforms(&source, &result.transforms).unwrap();
}

#[test]
fn external_empty_arrays_omit_clsx_and_spreads_stay_iterable() {
    for expression in ["[]", "[,,]", "[[], [, []]]", "([[]] as const)"] {
        let (_, result) = compile(
            "react",
            &format!("const props = style({{class: {expression}}});"),
        );
        assert_eq!(result.transforms[0].replacement, "{}");
    }
    for expression in ["[...'ab']", "[...values]", "[first, ...values, [last]]"] {
        let (source, result) = compile(
            "react",
            &format!("const props = style({{class: [{expression}]}});"),
        );
        let edit = &result.transforms[0];
        assert!(
            edit.replacement
                .contains(&format!("stillwindClsx({expression})")),
            "{}",
            edit.replacement
        );
        render_transforms(&source, &result.transforms).unwrap();
    }
}

/// Only a value that can be null or undefined needs the helper that omits it.
#[test]
fn custom_properties_that_are_always_set_render_without_a_filter() {
    for (expression, optional) in [
        ("`${amount}%`", false),
        ("amount * 2", false),
        ("-amount", false),
        ("amount ?? 0", false),
        ("active ? 'a' : 'b'", false),
        ("active ? 'a' : undefined", true),
        ("active && 'a'", true),
        ("amount ?? other", true),
        ("void 0", true),
        ("null", true),
        ("amount", true),
        ("read()", true),
    ] {
        for (framework, direct) in [("react", "style:{"), ("svelte", "style:\"--x:\"+")] {
            let (_, result) = compile(
                framework,
                &format!("const props = style({{ '--x': {expression} }});"),
            );
            let replacement = &result.transforms[0].replacement;
            assert_eq!(
                replacement.contains("stillwindCustomProperties("),
                optional,
                "{replacement}"
            );
            assert_eq!(replacement.contains(direct), !optional, "{replacement}");
        }
    }
}
