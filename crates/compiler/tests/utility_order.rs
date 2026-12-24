//! Differential ordering against the pinned Tailwind compiler's unoptimized AST.

use std::cmp::Ordering;

use stillwind_compiler::{Compiler, CompilerOptions};
use stillwind_design_system::{
    DesignSystemOptions, DesignSystemSnapshot, UtilityOrder, UtilityOrderMode, resolve_utility,
};
use stillwind_ir::{ScriptLanguage, ScriptModuleKind};
use stillwind_js_oxc::OxcSourceAnalyzer;
use stillwind_source::{CssSourceName, FileId, ModuleId, SourceFile};
use stillwind_test_support::css_source;

#[test]
fn tailwind_resolved_property_sort_matches_upstream() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/tailwind-v4/utility-order.json"
    ))
    .unwrap();
    let source = css_source(FileId(1), fixture["stillwindCss"].as_str().unwrap()).unwrap();
    let snapshot = DesignSystemSnapshot::from_source(
        &source,
        CssSourceName::from("test.css"),
        DesignSystemOptions {
            utility_order: UtilityOrderMode::Tailwind,
            ..Default::default()
        },
    )
    .unwrap();
    let mut failures = Vec::new();
    let mut unresolved = Vec::new();
    let mut candidates = Vec::new();
    for expected in fixture["keys"].as_array().unwrap() {
        let candidate = expected["candidate"].as_str().unwrap();
        let Ok(resolved) = resolve_utility(candidate, snapshot.theme()).unwrap() else {
            unresolved.push(candidate);
            continue;
        };
        let UtilityOrder::Tailwind(actual) = &resolved.order else {
            panic!("ordering mode")
        };
        let order: Vec<usize> = serde_json::from_value(expected["order"].clone()).unwrap();
        let count = usize::try_from(expected["count"].as_u64().unwrap()).unwrap();
        if actual.properties != order || actual.count != count {
            failures.push(format!(
                "{candidate}: {actual:?}; expected {order:?}, {count}"
            ));
        }
        candidates.push((candidate, resolved.order));
    }
    // Tailwind generates invalid CSS for these candidates.
    assert_eq!(
        unresolved,
        ["justify-baseline", "mask-conic-from-0", "mask-conic-to-0"]
    );
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
    candidates.reverse();
    candidates.sort_by(|(a, ka), (b, kb)| ka.compare(a, kb, b));
    let expected: Vec<_> = fixture["ordered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .filter(|candidate| !unresolved.contains(candidate))
        .collect();
    assert_eq!(
        candidates.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn authored_order_groups_utilities_with_a_shared_name_by_property() {
    let source = css_source(FileId(1), "").unwrap();
    let snapshot = DesignSystemSnapshot::from_source(
        &source,
        CssSourceName::from("test.css"),
        DesignSystemOptions::default(),
    )
    .unwrap();
    for expected in [
        "text-base text-sm text-sm/6 text-xs text-[13px] text-red-50 text-red-100",
        "border-2 border-10 border-red-50 border-red-100",
    ] {
        let mut candidates: Vec<_> = expected
            .split(' ')
            .map(|candidate| {
                let resolved = resolve_utility(candidate, snapshot.theme())
                    .unwrap()
                    .unwrap();
                (candidate, resolved.order)
            })
            .collect();
        candidates.reverse();
        candidates.sort_by(|(a, left), (b, right)| left.compare(a, right, b));
        let actual: Vec<_> = candidates.iter().map(|(name, _)| *name).collect();
        assert_eq!(actual.join(" "), expected);
    }
}

#[test]
fn reverse_utilities_come_after_every_utility_that_resets_their_variable() {
    let source = css_source(FileId(1), "").unwrap();
    for utility_order in [UtilityOrderMode::Authored, UtilityOrderMode::Tailwind] {
        let snapshot = DesignSystemSnapshot::from_source(
            &source,
            CssSourceName::from("test.css"),
            DesignSystemOptions {
                utility_order,
                ..Default::default()
            },
        )
        .unwrap();
        let order = |candidate: &str| {
            resolve_utility(candidate, snapshot.theme())
                .unwrap()
                .unwrap()
                .order
        };
        for (reverse, resets) in [
            (
                "space-x-reverse",
                "space-x-0 space-x-4 space-x-[3px] -space-x-0 -space-x-4",
            ),
            (
                "space-y-reverse",
                "space-y-0 space-y-4 space-y-[3px] -space-y-0 -space-y-4",
            ),
            (
                "divide-x-reverse",
                "divide-x divide-x-2 divide-x-[3px] divide-x-[initial]",
            ),
            (
                "divide-y-reverse",
                "divide-y divide-y-2 divide-y-[3px] divide-y-[initial]",
            ),
        ] {
            for reset in resets.split(' ') {
                assert_eq!(
                    order(reset).compare(reset, &order(reverse), reverse),
                    Ordering::Less,
                    "{reset} {reverse}"
                );
            }
        }
    }
}

#[test]
fn emitted_precedence_uses_property_sequences_counts_and_numeric_names() {
    let theme = css_source(
        FileId(1),
        "
        @utility a-single { color:red; }
        @utility z-many { color:blue; --extra:; }
        @utility a-prefix { display:flex; }
        @utility z-long { display:block; color:green; }
        @utility item-2 { opacity:.2; }
        @utility item-10 { opacity:1; }
        @utility ordered-last (tw-sort: color) { z-index:7; }
        @utility ordered-first { display:grid; }
    ",
    )
    .unwrap();
    for utilities in [
        "a-single z-many a-prefix z-long item-10 item-2 ordered-last ordered-first",
        "ordered-first ordered-last item-2 item-10 z-long a-prefix z-many a-single",
    ] {
        let source = SourceFile::new(
            FileId(2),
            None,
            None,
            format!("import {{style}} from 'stillwind/react'; const value=style('{utilities}');"),
        )
        .unwrap();
        let output = Compiler::compile_source(
            &OxcSourceAnalyzer,
            &source,
            &ModuleId::from("test.tsx"),
            ScriptLanguage::Tsx,
            ScriptModuleKind::Unambiguous,
            &theme,
            &CssSourceName::from("stillwind.css"),
            &CompilerOptions {
                utility_order: UtilityOrderMode::Tailwind,
                ..Default::default()
            },
        );
        assert!(output.diagnostics.is_empty(), "{output:#?}");
        let position = |text| output.css.find(text).unwrap();
        assert!(position("display:grid") < position("z-index:7"));
        assert!(position("display:block") < position("display:flex"));
        assert!(position("color:blue") < position("color:red"));
        assert!(position("opacity:.2") < position("opacity:1"));
        assert!(!output.css.contains("--tw-sort:"));
    }
}
