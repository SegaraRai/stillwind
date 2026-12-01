//! Suggestions in lint messages that a project session publishes.

mod support;

use support::{analysis, brand_snapshot};

use stillwind_compiler::{CompilerOptions, Identifiers};
use stillwind_project::{ProjectSession, SessionMode};
use stillwind_source::{ModuleId, SourceRegistry};

fn messages(source: &str) -> Vec<String> {
    let mut session = ProjectSession::new(
        brand_snapshot("red"),
        &SourceRegistry::default(),
        SessionMode::Watch,
        CompilerOptions::default(),
        Identifiers::default(),
    );
    session.update_module(analysis("app.tsx", source));
    session
        .artifacts()
        .get(&ModuleId::from("app.tsx"))
        .expect("published")
        .lint_findings
        .iter()
        .map(|finding| finding.diagnostic.to_string())
        .collect()
}

#[test]
fn a_variant_key_without_its_colon_suggests_the_prefix() {
    let messages = messages(
        r"import { style } from 'stillwind/react';
export const a = style({ hover: 'underline' });
",
    );
    assert!(
        messages
            .iter()
            .any(|message| message.ends_with("did you mean `hover:`?")),
        "{messages:?}"
    );
}

#[test]
fn an_unknown_utility_suggests_its_canonical_name() {
    let messages = messages(
        r"import { style } from 'stillwind/react';
export const a = style('overflow-ellipsis');
",
    );
    assert!(
        messages
            .iter()
            .any(|message| message.ends_with("did you mean `text-ellipsis`?")),
        "{messages:?}"
    );
}
