//! Variant resolution across the package's variants.
//!
//! Pins attribute, responsive, selector, media, and structural variants against the
//! same definitions the compiler uses, so a registry change that renames or retypes a
//! variant fails here first.

use lean_string::{LeanString, ToLeanStr};

use super::*;

#[test]
fn resolves_state_attribute_responsive_and_selector_variants() {
    let theme = theme();
    assert_eq!(
        resolve_variant(&parse_candidate("hover:flex").unwrap().variants[0], &theme),
        Ok(VariantApplication::SelectorMedia {
            selector: "&:hover".to_lean_str(),
            condition: "(hover: hover)".to_lean_str(),
        })
    );
    assert_eq!(
        resolve_variant(&parse_candidate("md:flex").unwrap().variants[0], &theme),
        Ok(VariantApplication::Media("(width >= 48rem)".to_lean_str()))
    );
    assert_eq!(
        resolve_variant(
            &parse_candidate("aria-[busy=true]:flex").unwrap().variants[0],
            &theme
        ),
        Ok(VariantApplication::SelectorTemplate(
            "&[aria-busy=\"true\"]".to_lean_str()
        ))
    );
    assert_eq!(
        resolve_variant(
            &parse_candidate("[&>svg]:flex").unwrap().variants[0],
            &theme
        ),
        Ok(VariantApplication::SelectorTemplate("&>svg".to_lean_str()))
    );
    assert_eq!(
        resolve_variant(
            &parse_candidate("motion-reduce:flex").unwrap().variants[0],
            &theme
        ),
        Ok(VariantApplication::Media(
            "(prefers-reduced-motion: reduce)".to_lean_str()
        ))
    );
}

#[test]
fn resolves_dynamic_media_structural_and_attribute_variants() {
    let theme = theme();
    let resolve = |candidate: &str| {
        let candidate = parse_candidate(candidate).unwrap();
        resolve_variant(&candidate.variants[0], &theme)
    };

    assert_eq!(
        resolve("min-[40rem]:flex"),
        Ok(VariantApplication::Media("(width >= 40rem)".to_lean_str()))
    );
    assert_eq!(
        resolve("@sm:flex"),
        Ok(VariantApplication::Container(
            "(width >= 24rem)".to_lean_str()
        ))
    );
    assert_eq!(
        resolve("nth-[3n+1]:flex"),
        Ok(VariantApplication::SelectorTemplate(
            "&:nth-child(3n+1)".to_lean_str()
        ))
    );
    let failure = resolve("nth-[not-an-nth]:flex").unwrap_err();
    assert_eq!(failure.range, 4..16);
    assert_eq!(
        failure.reason.to_string(),
        "`nth-` does not accept `not-an-nth`"
    );
    assert_eq!(
        resolve("in-focus:flex"),
        Ok(VariantApplication::SelectorTemplate(
            ":where(:focus) &".to_lean_str()
        ))
    );
    assert_eq!(
        resolve("has-checked:flex"),
        Ok(VariantApplication::SelectorTemplate(
            "&:has(:checked)".to_lean_str()
        ))
    );
    assert_eq!(
        resolve("supports-[display:grid]:flex"),
        Ok(VariantApplication::Supports("(display:grid)".to_lean_str()))
    );
    assert_eq!(
        resolve("aria-checked:flex"),
        Ok(VariantApplication::SelectorTemplate(
            "&[aria-checked=\"true\"]".to_lean_str()
        ))
    );
    assert_eq!(
        resolve("data-[state=open]:flex"),
        Ok(VariantApplication::SelectorTemplate(
            "&[data-state=\"open\"]".to_lean_str()
        ))
    );
    assert_eq!(
        resolve("in-range:flex"),
        Ok(VariantApplication::SelectorTemplate(
            "&:in-range".to_lean_str()
        ))
    );
    assert_eq!(
        resolve("not-focus:flex"),
        Ok(VariantApplication::SelectorTemplate(
            "&:not(:focus)".to_lean_str()
        ))
    );
}

#[test]
fn reports_variant_selectors_that_do_not_depend_on_the_subject() {
    let theme = theme();
    let document_scoped = |candidate: &str| {
        let candidate = parse_candidate(candidate).unwrap();
        resolve_variant(&candidate.variants[0], &theme)
            .ok()
            .and_then(|application| document_scoped_selector(&application).map(LeanString::from))
    };

    assert_eq!(document_scoped("[:host]:flex").as_deref(), Some(":host"));
    assert_eq!(
        document_scoped("[::view-transition-old(*)]:flex").as_deref(),
        Some("::view-transition-old(*)")
    );
    assert_eq!(document_scoped("[:root]:flex").as_deref(), Some(":root"));
    assert_eq!(document_scoped("host:flex").as_deref(), Some(":host"));
    assert_eq!(document_scoped("[&:hover]:flex"), None);
    assert_eq!(document_scoped("[:hover]:flex"), None);
    assert_eq!(document_scoped("hover:flex"), None);
    assert_eq!(document_scoped("motion-reduce:flex"), None);
    assert_eq!(document_scoped("supports-[display:grid]:flex"), None);
}

#[test]
fn negates_resolved_variants_and_passes_modifiers_to_inner_variants() {
    let theme = theme();
    let resolve = |candidate: &str| {
        resolve_variant(&parse_candidate(candidate).unwrap().variants[0], &theme).ok()
    };
    let template = |selector: &str| VariantApplication::SelectorTemplate(selector.to_lean_str());
    let media = |condition: &str| VariantApplication::Media(condition.to_lean_str());

    for (candidate, expected) in [
        ("not-sm:flex", media("not (width >= 40rem)")),
        ("not-not-sm:flex", media("(width >= 40rem)")),
        ("not-print:flex", media("not print")),
        ("not-[@media_not_print]:flex", media("print")),
        (
            "not-supports-[display:grid]:flex",
            VariantApplication::Supports("not (display:grid)".to_lean_str()),
        ),
        (
            "not-@md/side:flex",
            VariantApplication::Container("side not (width >= 28rem)".to_lean_str()),
        ),
        ("not-[.foo_&]:flex", template("&:not(.foo *)")),
        ("not-[:hover]:flex", template("&:not(:is(:hover))")),
        (
            "not-in-data-open:flex",
            template("&:not(:where([data-open]) *)"),
        ),
        (
            "not-hover:flex",
            VariantApplication::Compound(vec![
                template("&:not(:hover)"),
                media("not (hover: hover)"),
            ]),
        ),
        (
            "not-group-hover/menu:flex",
            VariantApplication::Compound(vec![
                template(r"&:not(:is(:where(.group\/menu):hover *))"),
                media("not (hover: hover)"),
            ]),
        ),
        (
            "not-group-has-checked/menu:flex",
            template(r"&:not(:is(:where(.group\/menu):has(:checked) *))"),
        ),
        (
            "has-group-hover/menu:flex",
            VariantApplication::SelectorMedia {
                selector: r"&:has(:is(:where(.group\/menu):hover *))".to_lean_str(),
                condition: "(hover: hover)".to_lean_str(),
            },
        ),
        (
            "in-group-focus/menu:flex",
            template(r":where(:is(:where(.group\/menu):focus *)) &"),
        ),
    ] {
        assert_eq!(resolve(candidate), Some(expected), "{candidate}");
    }
    for candidate in [
        "not-before:flex",
        "not-placeholder:flex",
        "not-file:flex",
        "not-starting:flex",
        "not-hover/menu:flex",
        "not-[&_.foo]:flex",
        "not-*:flex",
        "not-**:flex",
    ] {
        assert_eq!(resolve(candidate), None, "{candidate}");
    }
}

#[test]
fn inner_arbitrary_selectors_without_subject_test_the_named_element() {
    let theme = theme();
    let resolve = |candidate: &str| {
        resolve_variant(&parse_candidate(candidate).unwrap().variants[0], &theme).ok()
    };
    let template = |selector: &str| VariantApplication::SelectorTemplate(selector.to_lean_str());

    for (candidate, expected) in [
        (
            "group-[.is-open]:flex",
            template(":is(:where(.group):is(.is-open) &)"),
        ),
        (
            "peer-[:hover]/menu:flex",
            template(r":is(:where(.peer\/menu):is(:hover) ~ &)"),
        ),
        ("has-[.x]:flex", template("&:has(:is(.x))")),
        ("has-[>img]:flex", template("&:has(>img)")),
        ("has-[~_.x]:flex", template("&:has(~ .x)")),
        ("in-[.x]:flex", template(":where(:is(.x)) &")),
        (
            "group-[&.is-open]:flex",
            template(":is(:where(.group).is-open &)"),
        ),
    ] {
        assert_eq!(resolve(candidate), Some(expected), "{candidate}");
    }
    // A relative selector needs the anchor element that only `:has()` provides.
    for candidate in [
        "[>img]:flex",
        "in-[>img]:flex",
        "group-[>img]:flex",
        "not-[>img]:flex",
    ] {
        assert_eq!(resolve(candidate), None, "{candidate}");
    }
}

#[test]
fn rejects_variants_that_would_emit_invalid_or_never_matching_css() {
    let theme = theme();
    let resolve = |candidate: &str| {
        resolve_variant(&parse_candidate(candidate).unwrap().variants[0], &theme).ok()
    };

    for candidate in [
        "[--x:]:flex",
        "[color:]:flex",
        "[color:red;]:flex",
        "[&:]:flex",
        "group-[color:]:flex",
        "has-[&:]:flex",
        "supports-(--foo):flex",
        "supports-[(--foo)]:flex",
        "supports-[var(--foo)]:flex",
        "not-supports-(--foo):flex",
    ] {
        assert_eq!(resolve(candidate), None, "{candidate}");
    }
    // `:is()`, `:where()`, and `:has()` cannot contain pseudo-elements.
    for relationship in ["group", "peer", "has", "in"] {
        for pseudo_element in [
            "before",
            "after",
            "placeholder",
            "file",
            "marker",
            "selection",
            "backdrop",
            "first-line",
            "first-letter",
            "details-content",
            "[&::before]",
            "[&:after]",
        ] {
            let candidate = format!("{relationship}-{pseudo_element}:flex");
            assert_eq!(resolve(&candidate), None, "{candidate}");
        }
    }
    assert_eq!(
        resolve("supports-[--foo]:flex"),
        Some(VariantApplication::Supports(
            "(--foo: var(--tw))".to_lean_str()
        ))
    );
}

#[test]
fn reports_selectors_that_repeat_the_styled_element() {
    let theme = theme();
    let repeated = |candidate: &str| {
        repeated_subject_selector(&parse_candidate(candidate).unwrap().variants[0], &theme)
    };

    for (candidate, expected) in [
        ("[&+&]:flex", "&+&"),
        ("[&_&]:flex", "& &"),
        ("[&:has(+&)]:flex", "&:has(+&)"),
        ("group-[&+&]:flex", "&+&"),
        ("peer-[&~&]:flex", "&~&"),
        ("not-[&+&]:flex", "&+&"),
        ("not-group-[&+&]:flex", "&+&"),
    ] {
        assert_eq!(
            repeated(candidate).as_deref(),
            Some(expected),
            "{candidate}"
        );
    }
    for candidate in [
        "hover:flex",
        "group-hover:flex",
        "not-group-hover/menu:flex",
        "[&:where(.a,.b)]:flex",
        "[&&]:flex",
        "[&:not(&:hover)]:flex",
        "[.a_&]:flex",
        "ltr:flex",
        "sm:flex",
        "missing-[&+&]:flex",
    ] {
        assert_eq!(repeated(candidate), None, "{candidate}");
    }
}
