//! Editor requests for JavaScript, answered with the compiler's resolution, lint
//! settings, and reporting.
//!
//! Each module that adds requests also defines the types that those requests exchange
//! with JavaScript.
//!
//! Modules:
//!
//! - [`candidates`] adds candidate requests: canonical spellings, previews, completion,
//!   marker classes, ordering, and colors.
//! - [`lint`] adds requests that report lint findings and check suppression comments.
//! - [`query`] defines [`NativeEditorQuery`], which answers requests for one design
//!   system.
//! - [`stylesheet`] adds requests for authored stylesheets.
//! - [`syntax`] parses scripts and binds their identifiers for the host's source
//!   features.
//! - [`theme`] adds requests for the theme tokens and shared assets that JavaScript
//!   plugins read.

mod candidates;
mod lint;
mod query;
mod stylesheet;
mod syntax;
mod theme;

pub use candidates::{NativeCandidateContext, candidate_segments, decode_arbitrary_value};
pub use lint::NativeEditorLintEdit;
pub use query::NativeEditorQuery;
pub use stylesheet::{
    NativeStylesheetPluginPath, completion_detail, custom_property_references, editor_css_source,
    stylesheet_catalog_input, stylesheet_plugin_paths,
};
pub use syntax::{NativeEditorSyntax, editor_syntax};
