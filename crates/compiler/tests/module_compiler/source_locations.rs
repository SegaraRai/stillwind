//! Checks the source locations that development compilations record.

use stillwind_compiler::SourceLocationOptions;

use super::*;

/// Compiles `code` in `mode` with both location names set and renders its stylesheet.
fn compile(code: &str, mode: IdentifierMode, prefix: &str) -> CompileResult {
    let theme = css_source(FileId(2), "@theme { --color-red: red; }").unwrap();
    compile_with_theme(code, mode, prefix, &theme)
}

/// Compiles `code` against `theme` in `mode` with both location names set.
fn compile_with_theme(
    code: &str,
    mode: IdentifierMode,
    prefix: &str,
    theme: &SourceFile,
) -> CompileResult {
    let options = CompilerOptions {
        prefix: prefix.into(),
        source_locations: SourceLocationOptions {
            property: Some("--sw-source".into()),
            attribute: Some("data-stillwind-source".into()),
        },
        ..CompilerOptions::default()
    };
    let snapshot =
        DesignSystemSnapshot::from_source(theme, "test.css".into(), options.design_system())
            .unwrap();
    let source = Arc::new(SourceFile::new(FileId(1), None, None, code).unwrap());
    let span = source.full_span();
    let analysis = OxcSourceAnalyzer.finalize(
        OxcSourceAnalyzer.scan(
            source,
            ModuleId::from("src/Button.tsx?v=1"),
            ScriptLanguage::Tsx,
            ScriptModuleKind::Unambiguous,
        ),
        None,
    );
    let identifiers = Identifiers::new(None, mode);
    let module =
        ModuleCompiler::new(snapshot.clone(), options.clone()).compile(&analysis, &identifiers);
    let result = StylesheetRenderer::new(&snapshot, &options, &identifiers)
        .render_compilation(&module, span);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result
}

const SOURCE: &str = "import { style } from 'stillwind/react';\nconst a = style('flex hover:text-red', flag && 'grid');\nconst b = style.recipe('block');";

/// Recipe values report the location of the value.
#[test]
fn development_rules_declare_the_call_location_first() {
    let result = compile(SOURCE, IdentifierMode::Development, "--sw-");
    let location = "--sw-source:\"src/Button.tsx:2:11\";";
    assert!(
        result.css.contains(&format!("{{{location}display:flex")),
        "{}",
        result.css
    );
    assert!(
        result.css.contains(&format!(":hover{{{location}color:")),
        "{}",
        result.css
    );
    assert!(
        result.css.contains(&format!("{{{location}display:grid")),
        "{}",
        result.css
    );
    assert!(
        result
            .css
            .contains("--sw-source:\"src/Button.tsx:3:24\";display:block"),
        "{}",
        result.css
    );
    assert_eq!(
        result.css.matches("@property --sw-source").count(),
        1,
        "{}",
        result.css
    );
    assert!(result.css.contains("inherits: false;"), "{}", result.css);
}

#[test]
fn development_props_carry_the_call_location() {
    let result = compile(SOURCE, IdentifierMode::Development, "--sw-");
    let replacements = result
        .transforms
        .iter()
        .map(|transform| transform.replacement.as_str())
        .collect::<Vec<_>>();
    let props = replacements
        .iter()
        .find(|replacement| replacement.contains("data-stillwind-source"))
        .unwrap_or_else(|| panic!("{replacements:?}"));
    assert!(props.starts_with("{..."), "{props}");
    assert!(
        props.ends_with(",\"data-stillwind-source\":\"src/Button.tsx:2:11\"}"),
        "{props}"
    );
    assert_eq!(
        replacements
            .iter()
            .filter(|replacement| replacement.contains("data-stillwind-source"))
            .count(),
        1,
        "recipe values receive no attribute: {replacements:?}"
    );
}

#[test]
fn configured_names_are_not_rewritten_by_the_prefix() {
    let result = compile(SOURCE, IdentifierMode::Development, "--app-");
    assert!(
        result.css.contains("--sw-source:\"src/Button.tsx:2:11\""),
        "{}",
        result.css
    );
    assert!(
        result.css.contains("@property --sw-source"),
        "{}",
        result.css
    );
}

#[test]
fn release_compilations_record_no_location() {
    let result = compile(SOURCE, IdentifierMode::Release, "--sw-");
    assert!(!result.css.contains("--sw-source"), "{}", result.css);
    assert!(
        result
            .transforms
            .iter()
            .all(|transform| !transform.replacement.contains("data-stillwind-source")),
        "{:?}",
        result.transforms
    );
}

#[test]
fn stylesheets_without_a_properties_slot_omit_the_registration() {
    let theme = SourceFile::new(
        FileId(2),
        None,
        None,
        "@utility flex { display: flex; } @stillwind-slot utilities;",
    )
    .unwrap();
    let result = compile_with_theme(
        "import { style } from 'stillwind/react';\nconst a = style('flex');",
        IdentifierMode::Development,
        "--sw-",
        &theme,
    );
    assert!(
        result
            .css
            .contains("--sw-source:\"src/Button.tsx:2:11\";display: flex"),
        "{}",
        result.css
    );
    assert!(!result.css.contains("@property"), "{}", result.css);
}
