//! Resolves authored CSS before dependency discovery or template emission.
//!
//! [`render_authored`] collects registration requests, expands directives, replaces
//! build-time functions, adds color fallbacks, and lowers conditionals. Use it for both
//! document dependency discovery and included authored nodes. It neither validates
//! requested registration names against the registry nor assigns template placement.

use lean_string::{LeanStr, LeanString, ToLeanStr, ToLeanString};

use stillwind_design_system::{ThemeIndex, take_property_requirements};
use stillwind_diagnostics::CompileDiagnostic;
use stillwind_source::ReplaceText;

use super::super::authored_directives::expand_authored_directives;
use crate::CompilerOptions;
use crate::compiler::conditionals::lower;
use crate::identifiers::{IdentifierContext, IdentifierKind, default_prefix};

/// Returns expanded authored CSS and appends its explicit registration dependencies.
///
/// `required_properties` retains its existing entries and may gain duplicate names.
/// Requirements written in the input precede those collected from `@apply` expansion.
///
/// `options` selects runtime-conditional lowering and the generated conditional-helper
/// prefix. The final rewrite replaces every `--sw-if` substring in the resulting text,
/// including authored occurrences; it is not restricted to generated names. `css` and
/// `theme` are unchanged. Unexpandable directives may remain in the output, so
/// successful rendering does not imply complete CSS validation.
///
/// # Errors
///
/// Returns an error for malformed requirements, malformed theme references, or a
/// conditional unsupported by the chosen strategy. Dependencies already appended
/// remain in the accumulator on error; no partial CSS string is returned.
pub(super) fn render_authored(
    css: &str,
    theme: &ThemeIndex,
    required_properties: &mut Vec<LeanStr>,
    options: &CompilerOptions,
    identifiers: &IdentifierContext,
) -> Result<LeanString, CompileDiagnostic> {
    let (css, requirements) = take_property_requirements(css).map_err(|error| {
        CompileDiagnostic::MalformedPropertyRequirement {
            offset: error.offset,
        }
    })?;
    required_properties.extend(requirements);
    let css = expand_authored_directives(&css, theme, required_properties, identifiers)?;
    let css = theme
        .lower_authored_css(&css)
        .map_err(|error| CompileDiagnostic::InvalidThemeReference {
            offset: error.offset(),
            detail: error.to_lean_str(),
        })?
        .unwrap_or(css);
    let css = theme.inline_asset_references(&css).unwrap_or(css);
    lower(&css, options.use_css_if, identifiers)
        // The helper prefix is the default prefix plus the role letter, so replacing the
        // marker puts every role's spelling under the configured custom-property prefix.
        .map(|lowered| {
            let css = lowered.css;
            let marker = format_args!("--{}", default_prefix(IdentifierKind::ConditionHelper))
                .to_lean_string();
            css.replace_text(
                &marker,
                &format_args!("{}if", options.prefix).to_lean_string(),
            )
        })
}
