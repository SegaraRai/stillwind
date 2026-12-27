//! Findings of stylesheet lint at CSS ranges and the CSS that their fixes produce.

use std::sync::Arc;

use stillwind_css::WritingMode;
use stillwind_design_system::{
    CssFileInput, DesignSystemLoadStep, DesignSystemLoader, DesignSystemSnapshot,
};
use stillwind_diagnostics::{ConflictingUtilitiesOverride, LintKind, LintOverrides, LintSeverity};
use stillwind_source::{SourceRegistry, SourceUri};
use stillwind_test_support::expand_css;

use super::lint_stylesheets;
use crate::{CompilerOptions, StylesheetSortOptions};

/// Text that the user source starts with before the CSS under test.
const IMPORT: &str = "@import 'stillwind';\n";

/// Loads `css` as a marked user source that imports the unmarked package.
pub(super) fn snapshot(css: &str, options: &CompilerOptions) -> DesignSystemSnapshot {
    let file = |id, name: &str, uri: &str, content: String, lint| CssFileInput {
        id,
        name: name.into(),
        uri: Some(SourceUri::parse(uri).unwrap()),
        source_map_source: None,
        content: content.into(),
        lint,
        origin: None,
        unresolved: false,
    };
    let mut loader = DesignSystemLoader::new(options.design_system(), SourceRegistry::default());
    let DesignSystemLoadStep::NeedFile(requests) = loader.provide_many([file(
        0,
        "app.css",
        "file:///project/app.css",
        format!("{IMPORT}{css}"),
        true,
    )]) else {
        panic!("the user source imports the package");
    };
    let step = loader.provide_many([file(
        requests[0].id,
        "stillwind",
        "file:///project/node_modules/stillwind/index.css",
        expand_css(IMPORT),
        false,
    )]);
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = step else {
        panic!("{step:?}");
    };
    snapshot
}

/// Returns the rule, covered text, and fixed CSS of each finding for `css`.
pub(super) fn findings(
    css: &str,
    options: &CompilerOptions,
) -> Vec<(LintKind, String, Option<String>)> {
    let snapshot = snapshot(css, options);
    let source = Arc::clone(&snapshot.sources().sources[0].source);
    lint_stylesheets(&snapshot, options)
        .findings
        .iter()
        .map(|finding| {
            let fixed = finding.actions.first().map(|action| {
                let mut text = source.text().to_owned();
                for edit in action.edits.iter().rev() {
                    text.replace_range(
                        edit.range.start() as usize..edit.range.end() as usize,
                        &edit.replacement,
                    );
                }
                text[IMPORT.len()..].to_owned()
            });
            (
                finding.kind(),
                source.slice(finding.labels[0].span).unwrap().to_owned(),
                fixed,
            )
        })
        .collect()
}

/// Returns [`findings`] under the default options.
pub(super) fn default_findings(css: &str) -> Vec<(LintKind, String, Option<String>)> {
    findings(css, &CompilerOptions::default())
}

pub(super) fn finding(kind: LintKind, covered: &str) -> (LintKind, String, Option<String>) {
    (kind, covered.to_owned(), None)
}

pub(super) fn fixed(
    kind: LintKind,
    covered: &str,
    css: &str,
) -> (LintKind, String, Option<String>) {
    (kind, covered.to_owned(), Some(css.to_owned()))
}

#[test]
fn unresolved_candidates_and_variants_are_reported_at_their_text() {
    assert_eq!(
        default_findings(".btn { @apply unknown-x flex hover:nope:flex; }"),
        [
            finding(LintKind::UnknownUtility, "unknown-x"),
            finding(LintKind::UnknownVariant, "nope"),
        ]
    );
    assert_eq!(
        default_findings(".card { @variant hover:nope, print, { color: red; } }"),
        [
            finding(LintKind::UnknownVariant, "nope"),
            finding(LintKind::InvalidVariant, ""),
        ]
    );
}

#[test]
fn applied_marker_classes_are_reported_as_marker_uses() {
    assert_eq!(
        default_findings(".btn { @apply group hover:peer; }"),
        [
            finding(LintKind::InvalidMarkerUse, "group"),
            finding(LintKind::InvalidMarkerUse, "hover:peer"),
        ]
    );
    assert_eq!(
        default_findings(
            "@utility tab { .tabs & { color: red; } } @utility tabs { gap: 0; }
             .nav { @apply tabs; }"
        ),
        [finding(LintKind::InvalidMarkerUse, "tabs")]
    );
}

#[test]
fn css_mixin_applications_are_not_candidates() {
    assert_eq!(default_findings(".x { @apply --card; }"), []);
    assert_eq!(
        default_findings(".x { @apply --card flex; }"),
        [finding(LintKind::UnknownUtility, "--card")]
    );
}

#[test]
fn utility_bodies_are_checked_and_other_definitions_are_not() {
    assert_eq!(
        default_findings(
            "@utility thing { @apply unknown-x; &:hover { @apply unknown-y; } }
             @custom-variant nope { &.x { } }"
        ),
        [
            finding(LintKind::UnknownUtility, "unknown-x"),
            finding(LintKind::UnknownUtility, "unknown-y"),
        ]
    );
    assert_eq!(
        default_findings("@variant nope { .x { @apply unknown-x; } }"),
        [
            finding(LintKind::UnknownVariant, "nope"),
            finding(LintKind::UnknownUtility, "unknown-x"),
        ]
    );
    assert_eq!(
        default_findings("@utility thing { @variant hover { @apply hover:flex; } }"),
        [fixed(
            LintKind::RedundantVariant,
            "hover",
            "@utility thing { @variant hover { @apply flex; } }"
        )]
    );
}

#[test]
fn application_variants_are_checked() {
    assert_eq!(
        default_findings(".a { @apply hover:hover:flex; }"),
        [fixed(
            LintKind::RedundantVariant,
            "hover",
            ".a { @apply hover:flex; }"
        )]
    );
}

#[test]
fn nested_variant_blocks_form_one_condition_stack() {
    assert_eq!(
        default_findings(".a { @variant hover { @variant focus:hover { color: red; } } }"),
        [fixed(
            LintKind::RedundantVariant,
            "hover",
            ".a { @variant hover { @variant focus { color: red; } } }"
        )]
    );
    assert_eq!(
        default_findings(".a { @variant hover { @apply hover:flex; } }"),
        [fixed(
            LintKind::RedundantVariant,
            "hover",
            ".a { @variant hover { @apply flex; } }"
        )]
    );
    assert_eq!(
        default_findings(".a { @variant hover { .b { @apply hover:flex; } } }"),
        [],
        "a style rule selects a new element"
    );
}

#[test]
fn candidates_of_one_application_are_compared() {
    let found = default_findings(".a { @apply flex flex block; } .b { @apply flex; }");
    assert_eq!(
        found
            .iter()
            .map(|(kind, covered, _)| (*kind, covered.as_str()))
            .collect::<Vec<_>>(),
        [
            (LintKind::DuplicateUtility, "flex"),
            (LintKind::ConflictingUtilities, "block"),
            (LintKind::ConflictingUtilities, "block"),
        ],
        "each earlier `flex` conflicts with `block`"
    );
}

#[test]
fn applied_utilities_compete_through_their_own_applications_and_nested_rules() {
    let definitions = "@utility row { @apply mb-4; opacity: 0.9; }
        @utility nested { &:hover { margin-bottom: 1rem; } }
        @utility varied { @variant focus { margin-bottom: 1rem; } }";
    for (application, conflicts) in [
        ("row mb-2", true),
        ("hover:row hover:mb-2", true),
        ("varied focus:mb-2", true),
        ("nested [&:hover]:mb-2", true),
        ("row hover:mb-2", false),
        ("row mb-4", false),
    ] {
        let found = default_findings(&format!("{definitions} .a {{ @apply {application}; }}"));
        assert_eq!(
            found
                .iter()
                .any(|(kind, _, _)| *kind == LintKind::ConflictingUtilities),
            conflicts,
            "{application}: {found:?}"
        );
    }
}

#[test]
fn conflict_findings_of_an_application_name_the_utility_without_an_effect() {
    let options = CompilerOptions::default();
    let snapshot = snapshot(
        "@utility row { @apply mb-4; opacity: 0.9; } .a { @apply row mb-2; }",
        &options,
    );
    let lint = lint_stylesheets(&snapshot, &options);
    let [finding] = lint.findings.as_slice() else {
        panic!("{:?}", lint.findings);
    };
    assert_eq!(
        finding.diagnostic.to_string(),
        "`mb-2` has no effect, because `row` overrides it; they overlap `margin-bottom`"
    );
    assert_eq!(
        finding.info.notes,
        [
            "remove `mb-2` if you do not need it; to override `row`, write the declarations of `mb-2` after the `@apply` statement"
        ]
    );
}

#[test]
fn a_utility_that_reads_a_variable_and_one_that_sets_it_do_not_compete() {
    assert_eq!(
        default_findings(
            ".a { @apply border-t border-dashed; } .b { @apply divide-y divide-dashed; } .c { @apply text-sm leading-relaxed; }"
        ),
        []
    );
    assert_eq!(
        default_findings(".a { @apply border-dashed border-dotted; }")
            .iter()
            .filter(|(kind, _, _)| *kind == LintKind::ConflictingUtilities)
            .map(|(kind, covered, _)| (*kind, covered.as_str()))
            .collect::<Vec<_>>(),
        [(LintKind::ConflictingUtilities, "border-dotted")]
    );
}

#[test]
fn a_utility_that_adjusts_a_variable_of_another_one_does_not_compete() {
    assert_eq!(
        default_findings(
            ".a { @apply space-x-4 space-x-reverse; } .b { @apply divide-y-reverse divide-y-2; } .c { @apply md:space-y-4! md:space-y-reverse!; }"
        ),
        []
    );
    for css in [
        ".a { @apply space-x-4 space-x-8; }",
        ".a { @apply space-x-4! space-x-reverse; }",
    ] {
        assert!(
            default_findings(css)
                .iter()
                .any(|(kind, _, _)| *kind == LintKind::ConflictingUtilities),
            "{css}"
        );
    }
}

#[test]
fn conflict_findings_of_an_application_offer_a_named_logical_utility() {
    let options = CompilerOptions {
        lint: LintOverrides {
            conflicting_utilities: Some(ConflictingUtilitiesOverride {
                writing_modes: Some(WritingMode::ALL.to_vec()),
                ..ConflictingUtilitiesOverride::default()
            }),
            ..LintOverrides::default()
        },
        ..CompilerOptions::default()
    };
    let snapshot = snapshot(".a { @apply px-2 pt-2; }", &options);
    let notes: Vec<_> = lint_stylesheets(&snapshot, &options)
        .findings
        .iter()
        .filter(|finding| finding.kind() == LintKind::ConflictingUtilities)
        .flat_map(|finding| finding.notes.clone())
        .collect();
    assert!(
        notes
            .iter()
            .any(|note| note.ends_with("to use logical properties, replace `pt-2` with `pbs-2`, which sets `padding-block-start` in place of `padding-top` in horizontal left-to-right writing modes")),
        "{notes:?}"
    );
}

#[test]
fn an_application_does_not_report_pairs_with_an_ignored_utility() {
    let options = CompilerOptions {
        lint: LintOverrides {
            conflicting_utilities: Some(ConflictingUtilitiesOverride {
                ignored_utilities: Some(vec!["p-2".into()]),
                ..ConflictingUtilitiesOverride::default()
            }),
            ..LintOverrides::default()
        },
        ..CompilerOptions::default()
    };
    assert_eq!(
        findings(
            ".a { @apply md:p-2! md:px-4; } .b { @apply p-2 px-4 px-6; }",
            &options,
        )
        .into_iter()
        .filter(|(kind, _, _)| *kind == LintKind::ConflictingUtilities)
        .collect::<Vec<_>>(),
        [finding(LintKind::ConflictingUtilities, "px-6")]
    );
}

#[test]
fn selector_variants_are_checked_against_the_rule_selector() {
    assert_eq!(
        default_findings(".a { @apply [:root]:flex; @variant [:root] { color: red; } }"),
        [
            finding(LintKind::DocumentScopedSelector, "[:root]"),
            finding(LintKind::DocumentScopedSelector, "[:root]"),
        ]
    );
}

#[test]
fn fixes_edit_the_stylesheet() {
    let options = CompilerOptions {
        lint: LintOverrides {
            prefer_sorted_utilities: Some(LintSeverity::Warn),
            ..LintOverrides::default()
        },
        ..CompilerOptions::default()
    };
    assert_eq!(
        findings(".a { @apply p-4 [display:flex]; }", &options),
        [
            fixed(
                LintKind::PreferSortedUtilities,
                "p-4 [display:flex]",
                ".a { @apply [display:flex] p-4; }"
            ),
            fixed(
                LintKind::PreferCanonicalUtilities,
                "[display:flex]",
                ".a { @apply p-4 flex; }"
            ),
        ]
    );
}

#[test]
fn sorting_targets_control_reports_and_fixes_independently_of_other_rules() {
    let css = ".a { @apply p-4; @apply flex; } .b { @apply p-4 flex; @apply unknown-x; }";
    let mut options = CompilerOptions {
        stylesheet_sort: StylesheetSortOptions {
            apply_utilities: false,
            apply_statements: true,
            variant_blocks: false,
        },
        lint: LintOverrides {
            prefer_sorted_utilities: Some(LintSeverity::Warn),
            ..LintOverrides::default()
        },
        ..CompilerOptions::default()
    };
    assert_eq!(
        findings(css, &options),
        [
            fixed(
                LintKind::PreferSortedUtilities,
                "@apply p-4; @apply flex;",
                ".a { @apply flex; @apply p-4; } .b { @apply p-4 flex; @apply unknown-x; }"
            ),
            finding(LintKind::UnknownUtility, "unknown-x"),
        ]
    );
    options.stylesheet_sort.apply_statements = false;
    assert_eq!(
        findings(css, &options),
        [finding(LintKind::UnknownUtility, "unknown-x")]
    );
    options.stylesheet_sort.apply_statements = true;
    options.lint.prefer_sorted_utilities = Some(LintSeverity::Off);
    assert_eq!(
        findings(css, &options),
        [finding(LintKind::UnknownUtility, "unknown-x")]
    );
}

#[test]
fn suppression_comments_use_stylesheet_syntax() {
    assert_eq!(
        default_findings(
            ".a {\n  /* swlint-disable-next-line unknown-utility -- reason */\n  @apply unknown-x;\n}"
        ),
        []
    );
    // A backtick would start a template literal in a script and hide the comment.
    assert_eq!(
        default_findings(
            ".a {
  --tick: `;
  /* swlint-disable-next-line unknown-utility */
  @apply unknown-x;
}"
        ),
        []
    );
}

#[test]
fn one_analysis_is_shared_per_snapshot_and_options() {
    let options = CompilerOptions::default();
    let snapshot = snapshot(".a { @apply unknown-x; }", &options);
    assert!(Arc::ptr_eq(
        &lint_stylesheets(&snapshot, &options),
        &lint_stylesheets(&snapshot.clone(), &options)
    ));
}

#[test]
fn value_and_condition_rules_report_inside_the_candidate() {
    let options = CompilerOptions {
        lint: LintOverrides {
            prefer_typed_variables: Some(LintSeverity::Warn),
            ..LintOverrides::default()
        },
        ..CompilerOptions::default()
    };
    assert_eq!(
        findings(
            ".a { @apply bg-red-500/[150%] opacity-[150%]; }\n\
             .b { @variant motion-safe { @apply motion-reduce:flex; } }\n\
             .c { @apply bg-(--brand); }",
            &options
        ),
        [
            fixed(
                LintKind::PreferCanonicalUtilities,
                "bg-red-500/[150%]",
                ".a { @apply bg-red-500/150 opacity-[150%]; }\n\
                 .b { @variant motion-safe { @apply motion-reduce:flex; } }\n\
                 .c { @apply bg-(--brand); }"
            ),
            finding(LintKind::IncompatiblePropertyValue, "[150%]"),
            finding(LintKind::ClampedValue, "[150%]"),
            finding(LintKind::UnsatisfiableVariants, "motion-reduce"),
            fixed(
                LintKind::PreferTypedVariables,
                "(--brand)",
                ".a { @apply bg-red-500/[150%] opacity-[150%]; }\n\
                 .b { @variant motion-safe { @apply motion-reduce:flex; } }\n\
                 .c { @apply bg-(color:--brand); }"
            ),
        ]
    );
}

#[test]
fn variant_directive_expands_or_alternatives_for_lint() {
    assert_eq!(
        default_findings(
            ".a { @variant md:or(hover,focus) { color: red; } }\n\
             .b { @variant or(hover,unknown-x) { color: blue; } }\n\
             .c { @variant or(hover,motion-safe) { @variant motion-reduce { color: green; } } }"
        ),
        [
            finding(LintKind::UnknownVariant, "or(hover,unknown-x)"),
            finding(LintKind::UnsatisfiableVariants, "motion-reduce"),
        ]
    );
}
