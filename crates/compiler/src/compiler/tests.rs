//! Integration of frontend and theme loading, registries and final compiler output.

use lean_string::{ToLeanStr, ToLeanString};

use stillwind_design_system::UtilityOrderMode;
use stillwind_ir::{ScriptLanguage, ScriptModuleKind};
use stillwind_js_oxc::OxcSourceAnalyzer;
use stillwind_source::{CssSourceName, FileId, ModuleId, SourceFile};
use stillwind_test_support::css_source;

use super::Compiler;
use crate::CompilerOptions;

#[test]
fn resolves_default_theme_aliases_without_font_name_special_cases() {
    let source = css_source(
        FileId(1),
        r#"
                @import "stillwind/theme.css" layer(theme);
                @import "stillwind/preflight.css" layer(base);
                @theme { --font-sans--font-feature-settings: "cv02"; }
            "#,
    )
    .unwrap();
    let css = Compiler::render_stylesheet(
        &source,
        &CssSourceName::from("stillwind.css"),
        "",
        &CompilerOptions::default(),
    )
    .unwrap();

    assert!(
        css.contains("--default-font-feature-settings:var(--font-sans--font-feature-settings);")
    );
    assert!(css.contains("--font-sans--font-feature-settings:\"cv02\";"));

    let without_feature = css_source(
        FileId(2),
        r#"
                @import "stillwind/theme.css" layer(theme);
                @import "stillwind/preflight.css" layer(base);
            "#,
    )
    .unwrap();
    let css = Compiler::render_stylesheet(
        &without_feature,
        &CssSourceName::from("stillwind.css"),
        "",
        &CompilerOptions::default(),
    )
    .unwrap();
    assert!(!css.contains("--default-font-feature-settings:"));
}

#[test]
fn compiles_theme_backed_styles_through_the_source_analyzer() {
    let js = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react"; export const props = style("bg-accent");"#,
    )
    .unwrap();
    let theme = css_source(FileId(2), "@theme { --color-accent: red; }").unwrap();
    let result = Compiler::compile_source(
        &OxcSourceAnalyzer,
        &js,
        &ModuleId::from("test.tsx"),
        ScriptLanguage::Tsx,
        ScriptModuleKind::Unambiguous,
        &theme,
        &CssSourceName::from("stillwind.css"),
        &CompilerOptions::default(),
    );
    assert!(result.diagnostics.is_empty(), "{result:?}");
    assert!(result.css.contains("--color-accent:red;"), "{}", result.css);
    assert!(
        result.css.contains("background-color:var(--color-accent)"),
        "{}",
        result.css
    );
    assert_eq!(result.classes.len(), 1);
    let class = &result.classes[0].class_name;
    assert!(
        result
            .css
            .contains(format_args!(".{class}").to_lean_string().as_str())
    );
    let transformed = result.apply_to_source(&js).unwrap();
    assert!(transformed.contains((class).as_str()), "{transformed}");
    assert!(transformed.contains("className"), "{transformed}");
    assert!(!transformed.contains("style("), "{transformed}");
    assert_eq!(
        transformed,
        format_args!(" export const props = {{className:\"{class}\"}};").to_lean_string()
    );
}

#[test]
fn emits_only_used_compiler_owned_property_registrations() {
    let theme = css_source(
        FileId(2),
        r#"
                @stillwind-property --example-used {
                  syntax: "<number>";
                  inherits: false;
                  initial-value: 0;
                }
                @stillwind-property --example-unused {
                  syntax: "<number>";
                  inherits: false;
                  initial-value: 0;
                }
                .example { --example-used: 1; color: var(--example-used); }
            "#,
    )
    .unwrap();

    let css = Compiler::render_stylesheet(
        &theme,
        &CssSourceName::from("stillwind.css"),
        "",
        &CompilerOptions::default(),
    )
    .unwrap();
    assert!(css.contains("@property --example-used"));
    assert!(!css.contains("--example-unused"));
    assert!(!css.contains("@stillwind-property"));
}

#[test]
fn preserves_authored_property_rules_over_compiler_defaults() {
    let theme = css_source(
        FileId(2),
        r#"
                @property --tw-shadow {
                  syntax: "<color>";
                  inherits: true;
                  initial-value: red;
                }
                .example { color: var(--tw-shadow); }
            "#,
    )
    .unwrap();

    let css = Compiler::render_stylesheet(
        &theme,
        &CssSourceName::from("stillwind.css"),
        "",
        &CompilerOptions::default(),
    )
    .unwrap();
    assert_eq!(css.matches("@property --tw-shadow").count(), 1);
    assert!(css.contains("inherits: true"));
    assert!(!css.contains("initial-value: 0 0 #0000"));
}

#[test]
fn filters_and_rewrites_stillwind_properties_for_generated_utility_css() {
    let theme = css_source(FileId(2), "@theme {}").unwrap();
    let options = CompilerOptions {
        tailwind_prefix: "--internal-".to_lean_str(),
        ..CompilerOptions::default()
    };

    let css = Compiler::render_stylesheet(
        &theme,
        &CssSourceName::from("stillwind.css"),
        ".example{--internal-translate-x:0;translate:var(--internal-translate-x);}",
        &options,
    )
    .unwrap();

    assert!(css.contains("@property --internal-translate-x"));
    assert!(css.contains("@property --internal-translate-y"));
    assert!(css.contains("@property --internal-translate-z"));
    assert!(!css.contains("@property --internal-gradient-from"));
}

#[test]
fn makes_margin_utility_order_independent() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react"; export const props = style("ml-2 mx-3 m-4");"#,
    )
    .unwrap();
    let theme = css_source(
        FileId(2),
        "@theme { --spacing-2: 0.5rem; --spacing-3: 0.75rem; --spacing-4: 1rem; }",
    )
    .unwrap();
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
    assert!(result.diagnostics.is_empty(), "{result:?}");
    let margin = result.css.find("margin:").expect("margin shorthand");
    let inline = result.css.find("margin-inline:").expect("margin axis");
    let left = result.css.find("margin-left:").expect("margin side");
    assert!(margin < inline && inline < left, "{0}", result.css);
}

#[test]
fn exact_and_functional_definitions_of_one_utility_keep_their_own_positions() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react"; export const props = style("px-2 p-4");"#,
    )
    .unwrap();
    let theme = css_source(
        FileId(2),
        "@import \"stillwind\"; @utility p-4 { padding: 3px; color: red; }",
    )
    .unwrap();
    // The axis padding of `px-2` stays after the padding of the package's `p-*`.
    for (utility_order, expected) in [
        (
            UtilityOrderMode::Authored,
            ["padding:calc(", "padding-inline:", "padding: 3px"],
        ),
        (
            UtilityOrderMode::Tailwind,
            ["padding: 3px", "padding:calc(", "padding-inline:"],
        ),
    ] {
        let result = Compiler::compile_source(
            &OxcSourceAnalyzer,
            &source,
            &ModuleId::from("test.tsx"),
            ScriptLanguage::Tsx,
            ScriptModuleKind::Unambiguous,
            &theme,
            &CssSourceName::from("stillwind.css"),
            &CompilerOptions {
                utility_order,
                ..CompilerOptions::default()
            },
        );
        assert!(result.diagnostics.is_empty(), "{result:?}");
        let rule = &result.css[result.css.find("padding").unwrap()..];
        let positions = expected.map(|text| rule.find(text).expect(text));
        assert!(positions.is_sorted(), "{utility_order:?}: {rule}");
    }
}

#[test]
fn orders_whole_stillwind_utilities_instead_of_individual_properties() {
    let source = SourceFile::new(
        FileId(1),
        None,
        None,
        r#"import { style } from "stillwind/react"; export const props = style("h-2 w-3 size-4");"#,
    )
    .unwrap();
    let theme = css_source(
        FileId(2),
        "@theme { --spacing-2: 0.5rem; --spacing-3: 0.75rem; --spacing-4: 1rem; }",
    )
    .unwrap();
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
    assert!(result.diagnostics.is_empty(), "{result:?}");
    let size_width = result
        .css
        .find("width:var(--spacing-4)")
        .expect("size width");
    let size_height = result
        .css
        .find("height:var(--spacing-4)")
        .expect("size height");
    let height = result.css.find("height:var(--spacing-2)").expect("height");
    let width = result.css.find("width:var(--spacing-3)").expect("width");
    assert!(
        size_width < size_height && size_height < height && height < width,
        "{}",
        result.css
    );
}
