//! Overloaded CSS definitions and compatibility output.
//!
//! Pins that `@utility` definitions use the same value domains as `@stillwind-utility`,
//! that overloads are tried in reverse source order, that CSS fallbacks and extra
//! selector targets survive merging in registration order, that definitions of one name
//! add to each other in the configured order, and that color alpha emits both the sRGB
//! fallback and the oklab upgrade.

use stillwind_test_support::{CssAssertions as _, assert_css_eq, css_source};

use super::*;
use crate::test_support::parse_fixture_theme;

/// Parses project CSS on top of the package CSS.
fn project(css: &str) -> ThemeIndex {
    parse_fixture_theme(&SourceFile::new(FileId(1), None, None, css).unwrap()).unwrap()
}

#[test]
fn definitions_of_one_name_add_to_each_other_in_registration_order() {
    let theme = project(
        r"@utility container { padding-inline: 1rem; }
@utility duration-* { animation-duration: calc(--value(integer) * 1ms); }",
    );
    assert_css_eq!(
        resolve_utility("container", &theme).unwrap().declaration,
        "width: 100%; padding-inline: 1rem;"
    );
    assert_css_eq!(
        resolve_utility("duration-300", &theme).unwrap().declaration,
        "--tw-duration: calc(300 * 1ms); transition-duration: calc(300 * 1ms); \
         animation-duration: calc(300 * 1ms);"
    );
}

/// Parses project CSS on top of the package CSS with the given ordering mode.
fn project_ordered_by(order: crate::UtilityOrderMode, css: &str) -> crate::DesignSystemSnapshot {
    crate::DesignSystemSnapshot::from_source(
        &css_source(FileId(1), css).unwrap(),
        "test.css".into(),
        crate::DesignSystemOptions {
            utility_order: order,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn an_exact_definition_adds_to_the_functional_definitions_of_its_candidate() {
    // The definitions of one utility are ordered like separate rules. For one property,
    // the authored mode keeps the source order and the Tailwind mode puts the exact
    // definition first, as Tailwind does.
    use crate::UtilityOrderMode::{Authored, Tailwind};
    let text_sm = "font-size: var(--text-sm); \
                   line-height: var(--tw-leading, var(--text-sm--line-height));";
    let package = "padding: calc(var(--spacing) * 4);";
    for (order, candidate, expected) in [
        (Authored, "text-sm", [text_sm, "color: red;"]),
        (Tailwind, "text-sm", [text_sm, "color: red;"]),
        (Authored, "p-4", [package, "padding: 3px;"]),
        (Tailwind, "p-4", ["padding: 3px;", package]),
    ] {
        let snapshot = project_ordered_by(
            order,
            "@utility text-sm { color: red; } @utility p-4 { padding: 3px; }",
        );
        let resolved = resolve_utility(candidate, snapshot.theme()).unwrap();
        assert_css_eq!(
            resolved
                .plain_declarations()
                .unwrap()
                .collect::<Vec<_>>()
                .join(" "),
            expected.join(" ")
        );
    }
}

#[test]
fn escaped_wildcards_read_and_reset_namespaces() {
    let theme = project(
        r"@theme { --tone-a: red; --color-brand: red; }
@theme { --color-\*: initial; }
@utility tone-* { color: --value(--tone-\*); }
@utility any-* { top: --value([\*]); }",
    );
    assert_css_eq!(
        resolve_utility("tone-a", &theme).unwrap().declaration,
        "color: var(--tone-a);"
    );
    assert_css_eq!(
        resolve_utility("any-[7]", &theme).unwrap().declaration,
        "top: 7;"
    );
    assert!(resolve_utility("bg-brand", &theme).is_none());
}

#[test]
fn functions_name_the_type_of_values_with_variables() {
    let theme = project("");
    for (candidate, property) in [
        ("text-[clamp(1rem,var(--x),3rem)]", "font-size"),
        ("text-[--spacing(2)]", "font-size"),
        ("text-[rgb(var(--x))]", "color"),
        ("text-[var(--x)]", "color"),
        ("mask-[cover]", "mask-size"),
        ("mask-[linear-gradient(var(--x),red)]", "mask-image"),
        ("mask-(--x)", "mask-image"),
    ] {
        let declaration = resolve_utility(candidate, &theme).unwrap().declaration;
        assert!(
            declaration.starts_with(&format!("{property}:")),
            "{candidate}: {declaration}"
        );
    }
}

#[test]
fn a_default_value_keeps_the_position_of_its_definition() {
    let theme = project("@utility tabs-* { tab-size: --value(integer, --default(4)); }");
    let bare = resolve_utility("tabs", &theme).unwrap();
    let valued = resolve_utility("tabs-4", &theme).unwrap();
    assert_css_eq!(bare.declaration, "tab-size: 4;");
    assert_eq!(bare.order, valued.order);
}

#[test]
fn a_value_without_a_scale_token_does_not_accept_other_values() {
    let css = "@utility foo-* { color: red; margin: --spacing(--value(integer)); }";
    assert!(resolve_utility("foo-3", &project(css)).is_some());
    let theme = project(&format!("@theme {{ --spacing: initial; }} {css}"));
    for candidate in ["foo-3", "foo-nonsense"] {
        assert!(resolve_utility(candidate, &theme).is_none(), "{candidate}");
    }
}

#[test]
fn an_escaped_definition_name_consumes_the_modifier() {
    let theme = project(r"@utility tab-1\/2 { tab-size: 2; }");
    assert_css_eq!(
        resolve_utility("tab-1/2", &theme).unwrap().declaration,
        "tab-size: 2;"
    );
}

#[test]
fn an_undefinition_of_one_name_excludes_it_from_wildcard_definitions() {
    let theme = project(
        r"@stillwind-undef-utility shadow-lg;
@stillwind-undef-utility w-1\/2;
@utility shadow-lg { box-shadow: none; }
@utility tab-* { tab-size: --value(integer); }
@stillwind-undef-utility tab-4;",
    );
    assert_css_eq!(
        resolve_utility("shadow-lg", &theme).unwrap().declaration,
        "box-shadow: none;"
    );
    for removed in ["shadow-lg/50", "w-1/2", "tab-4"] {
        assert!(resolve_utility(removed, &theme).is_none(), "{removed}");
    }
    for kept in ["shadow-md/50", "w-1/3", "w-1", "tab-8"] {
        assert!(resolve_utility(kept, &theme).is_some(), "{kept}");
    }
    let theme = project(
        r"@theme { --spacing-1\/2: 9px; --spacing-1\/3: 6px; } @stillwind-undef-utility w-1\/2;",
    );
    assert!(resolve_utility("w-1/2", &theme).is_none());
    assert_css_eq!(
        resolve_utility("w-1/3", &theme).unwrap().declaration,
        r"width: var(--spacing-1\/3);"
    );
    let theme = project("@stillwind-undef-utility m-4;");
    assert!(resolve_utility("m-4", &theme).is_none());
    assert!(resolve_utility("-m-4", &theme).is_some());
}

#[test]
fn functional_definitions_join_their_root_and_honor_stop_and_fallback() {
    let theme = project(
        r"@utility duration-300 (functional) { animation-duration: 300ms; }
@utility -probe-4\/mirror (functional) { inset: -1rem; }
@utility duration-\[1s\] (functional, stop) {}
@utility duration-\[1s\] (functional) { animation-duration: 1s; }
@utility probe-x (functional, fallback) { color: red; }",
    );
    assert_css_eq!(
        resolve_utility("duration-300", &theme).unwrap().declaration,
        "--tw-duration: calc(300 * 1ms); transition-duration: calc(300 * 1ms); \
         animation-duration: 300ms;"
    );
    assert_css_eq!(
        resolve_utility("-probe-4/mirror", &theme)
            .unwrap()
            .declaration,
        "inset: -1rem;"
    );
    // `(stop)` keeps the `@stillwind-utility` result and skips the later registration.
    assert_css_eq!(
        resolve_utility("duration-[1s]", &theme)
            .unwrap()
            .declaration,
        "--tw-duration: 1s; transition-duration: 1s;"
    );
    // A fallback applies only when nothing else resolves.
    assert_css_eq!(
        resolve_utility("probe-x", &theme).unwrap().declaration,
        "color: red;"
    );
    assert!(resolve_utility("probe-y", &theme).is_none());
}

#[test]
fn resolves_user_utilities_with_the_same_value_domains_as_built_ins() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r"@theme { --color-brand: red; }
@utility tone-* { color: --value(--color-*); }
@utility rail-* { inline-size: --value(--spacing()); }
@utility -rail-* { inline-size: calc(--value(--spacing()) * -1); }
@utility offset-* { inset: --value-map(auto: auto, full: 100%); }
@utility -offset-* { inset: calc(--value-map(full: 100%) * -1); }
@utility stencil-* { mask-size: --value([length]); }
@utility alpha-* { opacity: --modifier(); }
@utility faded-* { color: --value(--color-*); opacity: --modifier(); }",
    )
    .unwrap();
    let theme = parse_fixture_theme(&source).unwrap();

    assert_css_eq!(
        resolve_utility("tone-brand", &theme).unwrap().declaration,
        "color: var(--color-brand);"
    );
    assert_css_eq!(
        resolve_utility("rail-4", &theme).unwrap().declaration,
        "inline-size: calc(var(--spacing) * 4);"
    );
    assert_css_eq!(
        resolve_utility("-rail-4", &theme).unwrap().declaration,
        "inline-size: calc(var(--spacing) * -4);"
    );
    assert_css_eq!(
        resolve_utility("offset-auto", &theme).unwrap().declaration,
        "inset: auto;"
    );
    assert!(resolve_utility("-offset-auto", &theme).is_none());
    assert_css_eq!(
        resolve_utility("-offset-full", &theme).unwrap().declaration,
        "inset: -100%;"
    );
    assert_css_eq!(
        resolve_utility("stencil-[length:12px]", &theme)
            .unwrap()
            .declaration,
        "mask-size: 12px;"
    );
    assert_css_eq!(
        resolve_utility("faded-brand/50", &theme)
            .unwrap()
            .declaration,
        "color: var(--color-brand); opacity: 50;"
    );
    // A definition that does not read the value would accept every value.
    assert!(resolve_utility("alpha-brand/50", &theme).is_none());
}

/// As in Tailwind, one matching `--value()` and one matching `--modifier()` anywhere in the
/// body are sufficient, and other declarations that do not match are left out.
#[test]
fn stylesheet_utilities_check_the_whole_body_for_a_matching_value() {
    let theme = project(
        "@utility inner-* { width: --value(integer); &:hover { line-height: --modifier(integer); } }
@utility outer-* { line-height: --modifier(integer); &:hover { width: --value(integer); } }
@utility typed-* { width: --value(integer); &::before { content: --value([*]); } }
@utility print-* { color: red; @media print { width: --value(integer); } }
@utility grid-only-* { @supports (display: grid) { width: --value(integer); } color: --value([color]); }",
    );
    let css =
        |candidate: &str| {
            let resolved = resolve_utility(candidate, &theme)?;
            let targets = std::iter::once((
                resolved.selector.clone(),
                resolved.declaration.clone(),
                resolved.nested.clone(),
            ))
            .chain(resolved.additional.iter().map(|target| {
                (
                    target.selector.clone(),
                    target.declaration.clone(),
                    target.nested.clone(),
                )
            }));
            Some(
                targets
                    .flat_map(|(selector, declaration, nested)| {
                        let selector =
                            selector.map_or_else(String::new, |selector| selector.to_string());
                        std::iter::once(format!("{selector}{{{declaration}}}"))
                            .chain(nested.into_iter().map(|rule| {
                                format!("({}){{{}}}", rule.condition, rule.declaration)
                            }))
                            .collect::<Vec<_>>()
                    })
                    .filter(|rule| !rule.ends_with("{}"))
                    .collect::<String>()
                    .replace(' ', ""),
            )
        };
    for (candidate, expected) in [
        ("inner-3", Some("{width:3;}")),
        ("inner-3/4", Some("{width:3;}&:hover{line-height:4;}")),
        ("inner-3/x", None),
        ("inner-x", None),
        ("inner-x/4", None),
        ("outer-3", Some("&:hover{width:3;}")),
        ("outer-3/4", Some("{line-height:4;}&:hover{width:3;}")),
        ("typed-3", Some("{width:3;}")),
        ("typed-[a]", Some("&::before{content:a;}")),
        ("print-3", Some("{color:red;}(print){width:3;}")),
        ("print-x", None),
        ("grid-only-3", Some("(display:grid){width:3;}")),
        ("grid-only-[red]", Some("{color:red;}")),
    ] {
        assert_eq!(css(candidate).as_deref(), expected, "{candidate}");
    }
}

/// The definitions of a stylesheet accept only the listed types, as in Tailwind.
#[test]
fn stylesheet_utilities_reject_values_that_match_no_listed_type() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r"@theme { --color-brand: red; }
@utility count-* { order: --value([integer]); }
@utility tone-* { color: --value(--color-*); }
@utility any-* { --any: --value([*]); }",
    )
    .unwrap();
    let theme = parse_fixture_theme(&source).unwrap();
    for (candidate, resolves) in [
        ("count-[3]", true),
        ("count-(integer:--x)", true),
        ("count-(--x)", false),
        ("count-[var(--x)]", false),
        ("count-[1px]", false),
        ("tone-brand", true),
        ("tone-[red]", false),
        ("tone-(--x)", false),
        ("any-(--x)", true),
        ("any-[1px_2px]", true),
    ] {
        assert_eq!(
            resolve_utility(candidate, &theme).is_some(),
            resolves,
            "{candidate}"
        );
    }
}

#[test]
fn tries_overloaded_css_utility_definitions_in_reverse_source_order() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r"@utility token-* { width: --value([length]); }
@utility token-* { color: --value([color]); }",
    )
    .unwrap();
    let theme = parse_fixture_theme(&source).unwrap();

    assert_css_eq!(
        resolve_utility("token-[color:rebeccapurple]", &theme)
            .unwrap()
            .declaration,
        "color: rebeccapurple;"
    );
    assert_css_eq!(
        resolve_utility("token-[length:12px]", &theme)
            .unwrap()
            .declaration,
        "width: 12px;"
    );
}

#[test]
fn preserves_css_fallbacks_and_multiple_selector_targets() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"@utility paint-card { color: red; color: color(display-p3 1 0 0); }
@utility paint-card { &::before { content: "fallback"; } }"#,
    )
    .unwrap();
    let theme = parse_fixture_theme(&source).unwrap();
    let resolved = resolve_utility("paint-card", &theme).unwrap();

    assert!(
        resolved
            .declaration
            .contains_css("color: red; color: color(display-p3 1 0 0);")
            || resolved.additional.iter().any(|target| target
                .declaration
                .contains_css("color: red; color: color(display-p3 1 0 0);")),
        "{resolved:#?}"
    );
    // Targets with distinct selectors follow registration order, as Tailwind emits them.
    assert_eq!(resolved.selector, None);
    assert_eq!(
        resolved.declaration,
        "color: red; color: color(display-p3 1 0 0);"
    );
    assert_eq!(resolved.additional.len(), 1);
    assert_eq!(
        resolved.additional[0].selector.as_deref(),
        Some("&::before")
    );
    assert_eq!(resolved.additional[0].declaration, "content: \"fallback\";");
}

#[test]
fn color_alpha_family_emits_srgb_fallback_and_oklab_upgrade() {
    let resolved = resolve_utility("text-brand/50", &theme()).unwrap();
    assert_eq!(
        resolved.declaration,
        "color:color-mix(in srgb, red 50%, transparent);"
    );
    assert!(resolved.nested.iter().any(|rule| {
        rule.at_rule == NestedUtilityAtRule::Supports
            && rule.condition == "color:color-mix(in lab, red, red)"
            && rule.declaration == "color:color-mix(in oklab, var(--color-brand) 50%, transparent);"
    }));
    assert!(resolve_utility("text-brand/[length:12px]", &theme()).is_none());
}

#[test]
fn shadow_color_alpha_emits_hex_fallback_and_upgrade() {
    let unmodified = resolve_utility("shadow-red-500", &theme()).unwrap();
    assert_eq!(
        unmodified.declaration,
        "--tw-shadow-color:oklch(63.7% 0.237 25.331);"
    );
    assert!(unmodified.nested.iter().any(|rule| {
            rule.declaration.contains_css(
                "--tw-shadow-color:color-mix(in oklab, var(--color-red-500) var(--tw-shadow-alpha), transparent);",
            )
        }));

    let resolved = resolve_utility("shadow-red-500/50", &theme()).unwrap();
    assert!(resolved.declaration.contains_css(
        "--tw-shadow-color:color-mix(in srgb, oklch(63.7% 0.237 25.331) 50%, transparent);"
    ));
    assert!(resolved.nested.iter().any(|rule| {
            rule.at_rule == NestedUtilityAtRule::Supports
                && rule.condition == "color:color-mix(in lab, red, red)"
                && rule.declaration.contains_css(
                    "--tw-shadow-color:color-mix(in oklab, color-mix(in oklab, var(--color-red-500) 50%, transparent) var(--tw-shadow-alpha), transparent);",
                )
        }));
}

#[test]
fn untyped_variables_select_the_earliest_registered_overload() {
    let theme = theme();
    for (candidate, expected) in [
        ("border-(--x)", "border-color:var(--x);"),
        ("border-[var(--x)]", "border-color:var(--x);"),
        ("border-[initial]", "border-color:initial;"),
        ("text-(--x)", "color:var(--x);"),
        ("text-[var(--x)]", "color:var(--x);"),
        ("stroke-(--x)", "stroke:var(--x);"),
        (
            "font-(--x)",
            "--tw-font-weight:var(--x);font-weight:var(--x);",
        ),
        ("font-[Inter]", "font-family:Inter;"),
        ("font-[500]", "--tw-font-weight:500;font-weight:500;"),
    ] {
        assert_css_eq!(
            resolve_utility(candidate, &theme).unwrap().declaration,
            expected
        );
    }
    let from = resolve_utility("from-(--x)", &theme).unwrap().declaration;
    assert!(from.contains_css("--tw-gradient-from:var(--x);"), "{from}");
    assert!(!from.contains("--tw-gradient-from-position:"), "{from}");
    for (candidate, shadow) in [
        ("shadow-(--x)", "--tw-shadow:var(--x);"),
        ("shadow-[var(--x)]", "--tw-shadow:var(--x);"),
        (
            "drop-shadow-(--x)",
            "--tw-drop-shadow-size:drop-shadow(var(--x));",
        ),
        ("inset-shadow-(--x)", "--tw-inset-shadow:inset var(--x);"),
        (
            "inset-shadow-[0_1px_red]",
            "--tw-inset-shadow:inset 0 1px var(--tw-inset-shadow-color, red);",
        ),
    ] {
        let declaration = resolve_utility(candidate, &theme).unwrap().declaration;
        assert!(
            declaration.contains_css(shadow),
            "{candidate}: {declaration}"
        );
        assert!(
            !declaration.contains("-color:var(--x)"),
            "{candidate}: {declaration}"
        );
    }
    assert!(
        resolve_utility("transition-(--x)", &theme)
            .unwrap()
            .declaration
            .contains_css(
                "transition-duration:var(--tw-duration, var(--default-transition-duration));"
            )
    );

    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r"@stillwind-utility probe-* { tab-size: --value([integer]); }
@stillwind-utility probe-* { outline-color: --value([color]); }",
    )
    .unwrap();
    let theme = parse_fixture_theme(&source).unwrap();
    assert_css_eq!(
        resolve_utility("probe-(--x)", &theme).unwrap().declaration,
        "tab-size:var(--x);"
    );
}

#[test]
fn theme_functions_in_arbitrary_values_inline_token_values() {
    let theme = theme();
    for (candidate, expected) in [
        ("[--x:theme(--color-brand)]", "--x:red;"),
        ("[--x:theme(--color-missing,_blue)]", "--x:blue;"),
        ("bg-[theme(--color-brand)]", "background-color:red;"),
        ("w-[calc(theme(--breakpoint-sm)*2)]", "width:calc(40rem*2);"),
    ] {
        assert_css_eq!(
            resolve_utility(candidate, &theme).unwrap().declaration,
            expected
        );
    }
    assert!(resolve_utility("[--x:theme(--color-missing)]", &theme).is_none());
}
