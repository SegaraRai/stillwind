//! Resolves roles, resets, and value replacements once during theme construction.

use std::collections::BTreeMap;
use std::sync::Arc;

use lean_string::{LeanStr, ToLeanStr, ToLeanString};

use stillwind_css::decode_css_escapes;

use crate::{ThemeNamespaces, ThemeValue, ThemeValueMode, ThemeValueRole};

/// Positions of active values and design-token namespace members.
#[derive(Debug)]
pub(super) struct TokenLookup {
    /// Active definition of each custom-property name.
    pub(super) active: BTreeMap<LeanStr, usize>,
    /// Active named tokens of each declared namespace, by namespace name and then by
    /// key within the namespace. A key has decoded CSS escapes, so the key of
    /// `--spacing-1\.5` is `1.5`.
    pub(super) named: BTreeMap<LeanStr, BTreeMap<LeanStr, usize>>,
    /// Active scale token of each declared namespace, by namespace name.
    pub(super) scales: BTreeMap<LeanStr, usize>,
    /// Whether the name of an active token contains `/`, such as `--spacing-1\/2`, so a
    /// value and its modifier together can name it.
    pub(super) fraction_names: bool,
    /// Whether an active shared asset requests inline substitution.
    pub(super) inline_assets: bool,
}

impl TokenLookup {
    /// Applies `tokens` in authored order. A definition replaces an earlier definition
    /// of the same name unless the earlier one has higher precedence. `--*: initial`,
    /// `--namespace-*: initial`, and `--name: initial` remove the earlier definitions
    /// of the same or lower precedence and the same role, as in Tailwind. A namespace
    /// reset keeps the tokens of the narrower namespaces that `namespaces` excludes, so
    /// `--text-*: initial` keeps `--text-shadow-sm`. Replacements select the winning
    /// value's role.
    ///
    /// `namespaces` classifies each active token: a namespace's bare name is its scale,
    /// and a longer name is a named token of the longest matching namespace.
    pub(super) fn new(tokens: &[Arc<ThemeValue>], namespaces: &ThemeNamespaces) -> Self {
        let mut values = BTreeMap::new();
        let mut clear_all = false;
        for (index, token) in tokens.iter().enumerate() {
            if token.name.value == "--*" && token.value.value == "initial" {
                values.retain(|_, previous: &mut usize| {
                    tokens[*previous].role != token.role
                        || tokens[*previous].precedence > token.precedence
                });
                clear_all = true;
                continue;
            }
            if let Some(namespace) = token
                .name
                .value
                .strip_prefix("--")
                .and_then(|value| value.strip_suffix("-*"))
                && token.value.value == "initial"
            {
                values.retain(|name: &LeanStr, previous: &mut usize| {
                    !name.starts_with(format_args!("--{namespace}-").to_lean_string().as_str())
                        || namespaces.excludes(namespace, name)
                        || tokens[*previous].role != token.role
                        || tokens[*previous].precedence > token.precedence
                });
                continue;
            }
            if token.value.value == "initial" {
                if values
                    .get(&token.name.value)
                    .is_some_and(|previous: &usize| {
                        tokens[*previous].role == token.role
                            && tokens[*previous].precedence <= token.precedence
                    })
                {
                    values.remove(&token.name.value);
                }
                continue;
            }
            if clear_all || token.name.value.starts_with("--") {
                if values
                    .get(&token.name.value)
                    .is_some_and(|previous: &usize| tokens[*previous].precedence > token.precedence)
                {
                    continue;
                }
                values.insert(token.name.value.clone(), index);
            }
        }

        let mut named: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
        let mut scales = BTreeMap::new();
        for index in values.values() {
            if tokens[*index].role != ThemeValueRole::Token {
                continue;
            }
            match namespaces.classify(&tokens[*index].name.value) {
                Some((namespace, Some(key))) => {
                    named.entry(namespace.name.clone()).or_default().insert(
                        decode_css_escapes(key).unwrap_or_else(|| key.to_lean_str()),
                        *index,
                    );
                }
                Some((namespace, None)) => {
                    scales.insert(namespace.name.clone(), *index);
                }
                None => {}
            }
        }
        Self {
            fraction_names: values.keys().any(|name| name.contains('/')),
            inline_assets: values.values().any(|index| {
                tokens[*index].role == ThemeValueRole::Asset
                    && tokens[*index].mode == ThemeValueMode::Inline
            }),
            active: values,
            named,
            scales,
        }
    }
}
