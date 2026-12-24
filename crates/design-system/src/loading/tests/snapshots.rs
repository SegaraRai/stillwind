//! Checks pinned revisions, resolved configuration, and registry contents.

use lean_string::ToLeanString;

use stillwind_source::ReplaceText;

use super::*;
use crate::resolve_utility;

#[test]
fn snapshot_reports_unresolved_requests_and_invalid_options_without_flattening() {
    let source = SourceFile::new(FileId(1), None, None, "@import 'child';").unwrap();
    let error = DesignSystemSnapshot::from_source(
        &source,
        CssSourceName::from("test.css"),
        DesignSystemOptions::default(),
    )
    .unwrap_err();
    assert!(
        matches!(error, DesignSystemError::UnresolvedImports { requests } if requests.len() == 1 && requests[0].id == 1 && requests[0].specifier == "child")
    );
    let source = SourceFile::new(FileId(1), None, None, "").unwrap();
    let options = DesignSystemOptions {
        prefix: "bad".into(),
        ..DesignSystemOptions::default()
    };
    assert!(matches!(
        DesignSystemSnapshot::from_source(&source, CssSourceName::from("test.css"), options),
        Err(DesignSystemError::Load(
            DesignSystemLoadError::InvalidOptions(CompileDiagnostic::InvalidPropertyPrefix {
                option,
                ..
            })
        )) if option == "prefix"
    ));
}

#[test]
fn ignored_function_modifiers_do_not_fail_the_import() {
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    let step = loader.provide(
        0,
        CssSourceName::from("root.css"),
        None,
        None,
        "@import 'child.css' layer(a) theme(static) source(none) prefix(tw);".into(),
    );
    assert!(matches!(step, DesignSystemLoadStep::NeedFile(_)));
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide(
        1,
        CssSourceName::from("child.css"),
        None,
        None,
        ".a { color: red; }".into(),
    ) else {
        panic!("expected loaded snapshot");
    };
    assert!(snapshot.theme().custom_css().contains(".a { color: red; }"));
}

#[test]
fn imported_variant_blocks_obey_later_shorthand_overrides() {
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    let step = loader.provide(
        0,
        CssSourceName::from("root.css"),
        None,
        None,
        "@import 'child.css'; @custom-variant state (&:focus);".into(),
    );
    assert!(matches!(step, DesignSystemLoadStep::NeedFile(_)));
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide(
        1,
        CssSourceName::from("child.css"),
        None,
        None,
        "@variant state { &:hover { @slot; } }".into(),
    ) else {
        panic!("expected loaded snapshot");
    };
    let candidate = parse_candidate("state:x").unwrap();
    let variant = resolve_variant(&candidate.variants[0], snapshot.theme()).unwrap();
    assert!(
        format_args!("{variant:?}")
            .to_lean_string()
            .contains(":focus")
    );
    assert!(
        !format_args!("{variant:?}")
            .to_lean_string()
            .contains(":hover")
    );
}

#[test]
fn snapshot_validates_css_resolved_configuration() {
    let options = DesignSystemOptions {
        prefix: "bad".into(),
        ..DesignSystemOptions::default()
    };
    assert!(
        DesignSystemSnapshot::from_source(
            &SourceFile::new(FileId(0), None, None, "").unwrap(),
            CssSourceName::from("test.css"),
            options
        )
        .is_err()
    );
}

/// Importing the package selects the package's definitions; authoring a theme alone
/// does not.
#[test]
fn resolved_registries_include_package_definitions_and_authored_overloads() {
    let snapshot = DesignSystemSnapshot::from_source(
        &SourceFile::new(
            FileId(1), None, None,
            "@stillwind-utility flex { display: flex; } @utility custom { color: red; } @utility custom { background: blue; }",
        )
        .unwrap(),
        CssSourceName::from("test.css"),
        DesignSystemOptions::default(),
    )
    .unwrap();
    assert!(snapshot.utilities().get("flex").is_some());
    assert_eq!(snapshot.utilities().get("custom").unwrap().len(), 2);
    assert!(snapshot.fingerprints().utilities.contains_key("flex"));
    assert!(Arc::ptr_eq(
        &snapshot.utilities().get("flex").unwrap()[0],
        &snapshot.stillwind_definitions().utilities()[0]
    ));
    let unselected = DesignSystemSnapshot::from_source(
        &SourceFile::new(FileId(1), None, None, "@theme { --color-brand:red; }").unwrap(),
        CssSourceName::from("test.css"),
        DesignSystemOptions::default(),
    )
    .unwrap();
    assert_eq!(
        unselected.stillwind_definitions().utilities(),
        [] as [Arc<CustomUtility>; 0]
    );
    assert!(unselected.utilities().get("flex").is_none());
}

/// Token spans point into the exact buffer the host supplied for that file, not into a
/// concatenated or re-generated copy.
#[test]
fn imported_token_spans_refer_to_the_original_supplied_buffer() {
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    loader.provide(
        0,
        CssSourceName::from("root"),
        None,
        None,
        "@import 'child'; @theme { --color-root: red; }".into(),
    );
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide(
        1,
        CssSourceName::from("child id"),
        None,
        None,
        "/* 日本語 */ @theme { --color-child: blue; }".into(),
    ) else {
        panic!("expected snapshot")
    };
    let token = &snapshot.tokens().get("--color-child").unwrap()[0];
    let child = snapshot
        .sources()
        .sources
        .iter()
        .find(|source| source.name.as_str() == "child id")
        .unwrap();
    assert_eq!(
        child.source.slice(token.name.span).unwrap(),
        "--color-child"
    );
    assert_eq!(child.source.slice(token.value.span).unwrap(), "blue");
    assert!(!snapshot.sources().mappings.is_empty());
}

/// A revision is pinned per snapshot; fingerprints hash content without spans, so the
/// same bytes under a different file ID keep the same content fingerprint.
#[test]
fn snapshots_pin_revisions_and_fingerprint_content_without_source_spans() {
    let first = DesignSystemSnapshot::from_source(
        &SourceFile::new(FileId(1), None, None, "@theme { --color-brand: red; }").unwrap(),
        CssSourceName::from("test.css"),
        DesignSystemOptions::default(),
    )
    .unwrap();
    let identical = DesignSystemSnapshot::from_source(
        &SourceFile::new(FileId(87), None, None, "@theme { --color-brand: red; }").unwrap(),
        CssSourceName::from("test.css"),
        DesignSystemOptions::default(),
    )
    .unwrap();
    let next = DesignSystemSnapshot::from_source(
        &SourceFile::new(FileId(1), None, None, "@theme { --color-brand: blue; }").unwrap(),
        CssSourceName::from("test.css"),
        DesignSystemOptions::default(),
    )
    .unwrap();
    let pinned = first.clone();
    assert_eq!(pinned.revision(), first.revision());
    assert_ne!(first.revision(), identical.revision());
    assert_eq!(first.fingerprints(), identical.fingerprints());
    assert_ne!(first.fingerprints().content, next.fingerprints().content);
    assert_eq!(first.fingerprints().config, next.fingerprints().config);
}

/// Updating one package file replaces the loaded definitions instead of merging with
/// them, and importing nothing supplies no implicit defaults.
#[test]
fn package_updates_replace_loaded_definitions_without_implicit_defaults() {
    fn load(display: &str) -> DesignSystemSnapshot {
        use std::path::Path;

        let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/core/index.css")
            .canonicalize()
            .unwrap();
        let mut loader =
            DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
        let mut step = loader.provide(
            0,
            CssSourceName::from(entry.to_string_lossy().as_ref()),
            None,
            None,
            std::fs::read_to_string(&entry).unwrap().into(),
        );
        loop {
            match step {
                DesignSystemLoadStep::Complete(result) => {
                    return result.unwrap();
                }
                DesignSystemLoadStep::NeedFile(requests) => {
                    let files = requests
                        .into_iter()
                        .map(|request| {
                            let file = Path::new(request.importer.as_str())
                                .parent()
                                .unwrap()
                                .join(request.specifier.as_str())
                                .canonicalize()
                                .unwrap();
                            let source = std::fs::read_to_string(&file).unwrap().replace_text(
                                "display: flex;",
                                &format_args!("display: {display};").to_lean_string(),
                            );
                            input(request.id, file.to_string_lossy().as_ref(), &source)
                        })
                        .collect::<Vec<_>>();
                    step = loader.provide_many(files);
                }
            }
        }
    }

    let first = load("flex");
    let changed = load("grid");
    assert!(first.sources().sources.len() > 20);
    assert!(
        first.utilities().get("container").is_some(),
        "manifest documentation must not consume the first utility definition"
    );
    assert!(
        first.utilities().get("flex").unwrap()[0]
            .body
            .contains("display: flex;")
    );
    assert!(
        changed.utilities().get("flex").unwrap()[0]
            .body
            .contains("display: grid;")
    );
    assert_ne!(first.fingerprints().content, changed.fingerprints().content);
    let bare = DesignSystemSnapshot::from_source(
        &SourceFile::new(FileId(1), None, None, "").unwrap(),
        CssSourceName::from("test.css"),
        DesignSystemOptions::default(),
    )
    .unwrap();
    assert!(bare.utilities().get("flex").is_none());
    assert!(bare.tokens().get("--spacing").is_none());
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    let DesignSystemLoadStep::NeedFile(requests) = loader.provide(
        0,
        CssSourceName::from("entry"),
        None,
        None,
        "@import 'stillwind' layer(app) supports(display:grid) print;".into(),
    ) else {
        panic!("package must be resolved by the host")
    };
    assert_eq!(requests[0].specifier, "stillwind");
}

#[test]
fn plugin_definitions_precede_stillwind_definitions_and_the_stylesheet() {
    for root in [
        "@stillwind-utility size-full { width: 100%; } @utility probe { color: blue; } @plugin 'p';",
        "@stillwind-utility size-full { width: 100%; } @plugin 'p'; @utility probe { color: blue; }",
    ] {
        let mut loader =
            DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
        let request = requests(loader.provide(0, "root.css".into(), None, None, root.into()));
        let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide(
            request[0].id,
            "plugin".into(),
            None,
            None,
            "@utility icon { width: 1em; } @utility probe { color: red; }".into(),
        ) else {
            panic!("expected loaded snapshot");
        };
        let theme = snapshot.theme();
        let positions = theme.utility_positions();
        assert!(positions["icon"] < positions["size-full"], "{root}");
        assert!(positions["probe"] < positions["size-full"], "{root}");
        let probe = resolve_utility("probe", theme).unwrap().unwrap();
        let declaration = probe.declaration.replace(' ', "");
        assert!(
            declaration.find("color:red").unwrap() < declaration.find("color:blue").unwrap(),
            "{root}: {declaration}"
        );
    }
}

#[test]
fn stylesheet_variants_replace_plugin_variants_at_any_position() {
    for root in [
        "@custom-variant state (&:focus); @plugin 'p';",
        "@plugin 'p'; @custom-variant state (&:focus);",
    ] {
        let mut loader =
            DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
        let request = requests(loader.provide(0, "root.css".into(), None, None, root.into()));
        let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide(
            request[0].id,
            "plugin".into(),
            None,
            None,
            "@custom-variant state (&:hover);".into(),
        ) else {
            panic!("expected loaded snapshot");
        };
        let candidate = parse_candidate("state:x").unwrap();
        let variant = format_args!(
            "{:?}",
            resolve_variant(&candidate.variants[0], snapshot.theme()).unwrap()
        )
        .to_lean_string();
        assert!(variant.contains(":focus"), "{root}: {variant}");
        assert!(!variant.contains(":hover"), "{root}: {variant}");
    }
}

#[test]
fn trailing_plugin_answer_follows_the_root_text() {
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    assert!(loader.request_trailing_plugin("\0settings".into()));
    let request = requests(loader.provide(
        0,
        "root.css".into(),
        None,
        None,
        "@plugin 'p'; @utility probe { color: blue; }".into(),
    ));
    assert!(!loader.request_trailing_plugin("\0other".into()));
    let specifiers = request
        .iter()
        .map(|request| request.specifier.as_str())
        .collect::<Vec<_>>();
    assert_eq!(specifiers, ["p", "\0settings"]);
    assert!(matches!(
        &request[1].kind,
        CssDependencyKind::Plugin { options } if options.is_empty()
    ));
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide_many([
        input(request[0].id, "plugin", ""),
        input(
            request[1].id,
            "settings",
            "@custom-variant state (&:hover); @utility icon { width: 1em; }",
        ),
    ]) else {
        panic!("expected loaded snapshot");
    };
    let theme = snapshot.theme();
    assert!(theme.utility_positions()["icon"] < theme.utility_positions()["probe"]);
    let candidate = parse_candidate("state:x").unwrap();
    assert!(resolve_variant(&candidate.variants[0], theme).is_ok());
    assert!(
        snapshot
            .sources()
            .edges
            .iter()
            .any(|edge| edge.request.specifier == "\0settings" && edge.target == "settings".into())
    );
}

#[test]
fn config_statements_are_removed_from_the_expansion() {
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide(
        0,
        "root.css".into(),
        None,
        None,
        ".a { color: red; } @config './tailwind.config.js'; .b { color: blue; }".into(),
    ) else {
        panic!("expected loaded snapshot");
    };
    let css = snapshot.theme().custom_css();
    assert!(!css.contains("@config"), "{css}");
    assert!(css.contains(".a") && css.contains(".b"), "{css}");
}

/// Browsers ignore an `@import` after other rules, and an import in a block. The layers keep
/// the order in which the stylesheet names them.
#[test]
fn external_imports_move_to_the_start_with_their_conditions_and_layer_order() {
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    let request = requests(loader.provide(
        0,
        "root.css".into(),
        None,
        None,
        "@layer first; @import 'a.css' layer(second) print; @import url(//b.test/b.css) layer(third); .c { color: red; }".into(),
    ));
    assert_eq!(request.len(), 1);
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide(
        request[0].id,
        "a.css".into(),
        None,
        None,
        "@import 'https://a.test/a.css'; .a { color: blue; }".into(),
    ) else {
        panic!("expected loaded snapshot");
    };
    let css = snapshot.theme().custom_css();
    let (imports, rest) = css.split_once('\n').unwrap();
    assert_eq!(
        imports,
        "@layer first, second, third;\
         @import \"data:text/css,@import%20%22https://a.test/a.css%22;\" layer(second) print;\
         @import \"//b.test/b.css\" layer(third);"
    );
    assert!(!rest.contains("@import"), "{rest}");
    assert_eq!(snapshot.sources().skipped, []);
}

/// Browsers register a layer where its name first stands, so a layer that a condition or
/// another layer encloses also needs its place in the statement.
#[test]
fn external_imports_keep_the_order_of_enclosed_and_adjacent_layers() {
    for (root, imported, expected) in [
        (
            "@layer x;@import 'https://a.test/a.css' layer(a);@import 'https://b.test/b.css' layer(b);@import 'v.css';",
            "",
            "@layer x, a, b;\
             @import \"https://a.test/a.css\" layer(a);@import \"https://b.test/b.css\" layer(b);",
        ),
        (
            "@import 'v.css' layer(vendor);",
            "@layer base; @import '//a.test/a.css' layer(fonts); @layer base { a { top: 0; } }",
            "@layer vendor, vendor.base, vendor.fonts;\
             @import \"data:text/css,@import%20%22https://a.test/a.css%22%20layer(fonts);\" layer(vendor);",
        ),
        (
            "@import 'v.css' screen; @import 'https://a.test/a.css' layer(a);",
            "@layer z { a { top: 0; } } @utility b { @layer unused { top: 0; } }",
            "@layer z, a;@import \"https://a.test/a.css\" layer(a);",
        ),
    ] {
        let mut loader =
            DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
        let request = requests(loader.provide(0, "root.css".into(), None, None, root.into()));
        let DesignSystemLoadStep::Complete(Ok(snapshot)) =
            loader.provide(request[0].id, "v.css".into(), None, None, imported.into())
        else {
            panic!("expected loaded snapshot");
        };
        let css = snapshot.theme().custom_css();
        assert!(css.starts_with(expected), "{root}\n{css}");
    }
}

#[test]
fn imports_nested_in_a_rule_expand_in_place() {
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    let request = requests(loader.provide(
        0,
        "root.css".into(),
        None,
        None,
        ".scope { @import 'reset.css' layer(base); }".into(),
    ));
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide(
        request[0].id,
        "reset.css".into(),
        None,
        None,
        "* { margin: 0; }".into(),
    ) else {
        panic!("expected loaded snapshot");
    };
    assert_eq!(
        snapshot.theme().custom_css(),
        ".scope { @layer base{* { margin: 0; }} }"
    );
}

#[test]
fn rejected_declarations_record_the_origin_of_their_definition() {
    let root = "@import 'pkg';
        @utility fg-* { color: --value(integer); }
        @utility bad { color: 12px; }
        @utility fine-* { opacity: --value(integer); }";
    let package = "@utility pkg-* { color: --value(integer); }";
    let mut loader =
        DesignSystemLoader::new(DesignSystemOptions::default(), SourceRegistry::default());
    let request = requests(loader.provide_many([CssFileInput {
        lint: true,
        ..input(0, "root.css", root)
    }]));
    let DesignSystemLoadStep::Complete(Ok(snapshot)) = loader.provide_many([CssFileInput {
        origin: Some(DefinitionOrigin::Library {
            package: Some("pkg".into()),
        }),
        ..input(request[0].id, "pkg", package)
    }]) else {
        panic!("expected loaded snapshot");
    };
    let theme = snapshot.theme();
    let invalid = |raw: &str| {
        resolve_utility(raw, theme)
            .unwrap()
            .unwrap()
            .diagnostic_data
            .invalid_value
            .map(|invalid| {
                (
                    invalid.property.to_string(),
                    invalid.value.to_string(),
                    invalid.origin,
                )
            })
    };
    // A source marked for lint without an explicit origin is the user's own.
    let own = Some(DefinitionOrigin::Own);
    assert_eq!(
        invalid("fg-5"),
        Some(("color".into(), "5".into(), own.clone()))
    );
    assert_eq!(invalid("bad"), Some(("color".into(), "12px".into(), own)));
    assert_eq!(invalid("fine-5"), None);
    assert_eq!(
        invalid("pkg-5"),
        Some((
            "color".into(),
            "5".into(),
            Some(DefinitionOrigin::Library {
                package: Some("pkg".into()),
            }),
        ))
    );
}
