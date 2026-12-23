//! `overridden-definition`: `@utility` definitions whose declarations a functional
//! definition of the same utility sets again.
//!
//! `@utility p-4 { padding: 3px; }` adds to the package's `p-*` instead of replacing it.
//! With `utilityOrder: "tailwind"`, the declarations of `p-*` for the same property come
//! last, as in Tailwind, so the written declaration has no effect.
//! `@stillwind-undef-utility p-4;` before the definition removes the name from `p-*`. In
//! the default order, only a functional definition that is written later overrides an
//! exact one.
//!
//! Definitions with a capture and definitions that set other properties are not
//! reported.

use lean_string::{LeanStr, ToLeanStr};

use stillwind_css::decode_css_escapes;
use stillwind_design_system::{UtilityOrderMode, overridden_utility};
use stillwind_diagnostics::{LintDiagnostic, LintFinding, LintKind};
use stillwind_source::JoinText;

use super::analysis::Checker;
use super::definitions::{Definition, DefinitionKind};

/// Reports `definition` when a functional definition overrides one of its declarations,
/// as [`overridden_utility`] describes. The finding covers the definition name.
pub(super) fn check_overridden_definition(checker: &mut Checker<'_>, definition: &Definition<'_>) {
    let text = checker.source.text();
    if definition.kind != DefinitionKind::Utility
        || definition.has_capture(text)
        || !checker.enabled(LintKind::OverriddenDefinition)
    {
        return;
    }
    let written = &text[definition.name.clone()];
    let name = decode_css_escapes(written).unwrap_or_else(|| LeanStr::from(written));
    let Some(overridden) = overridden_utility(&name, checker.theme) else {
        return;
    };
    let finding = LintFinding::new(
        LintDiagnostic::OverriddenDefinition {
            name: written.to_lean_str(),
            definition: overridden.definition,
            properties: overridden.properties.join_text(", ").to_lean_str(),
            source_order: checker.theme.utility_order() == UtilityOrderMode::Authored,
        },
        checker.span(definition.name.clone()),
    );
    checker.report(finding);
}

#[cfg(test)]
mod tests {
    use stillwind_design_system::UtilityOrderMode;
    use stillwind_diagnostics::LintKind;

    use super::super::tests::{default_findings, finding, findings};
    use crate::CompilerOptions;

    #[test]
    fn package_definitions_override_exact_ones_only_in_tailwind_order() {
        let tailwind = CompilerOptions {
            utility_order: UtilityOrderMode::Tailwind,
            ..CompilerOptions::default()
        };
        let css = "@utility p-4 { padding: 3px; }\
                   @utility -mt-2 { margin-top: 0; }\
                   @utility text-sm { color: red; }\
                   @utility bg-red-500 { outline: none; }\
                   @utility flex { display: grid; }\
                   @utility card { padding: 1px; }";
        assert_eq!(default_findings(css), []);
        assert_eq!(
            findings(css, &tailwind),
            [
                finding(LintKind::OverriddenDefinition, "p-4"),
                finding(LintKind::OverriddenDefinition, "-mt-2"),
            ]
        );
        assert_eq!(
            findings(
                "@stillwind-undef-utility p-4; @utility p-4 { padding: 3px; }",
                &tailwind
            ),
            []
        );
        assert_eq!(
            findings("@utility p-4 { padding: 3px !important; }", &tailwind),
            []
        );
    }

    #[test]
    fn a_later_functional_definition_overrides_an_exact_one() {
        let exact = "@utility box-4 { tab-size: 2; }";
        let functional = "@utility box-* { tab-size: --value(integer); }";
        assert_eq!(
            default_findings(&format!("{exact} {functional}")),
            [finding(LintKind::OverriddenDefinition, "box-4")]
        );
        assert_eq!(default_findings(&format!("{functional} {exact}")), []);
    }
}
