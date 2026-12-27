//! Candidate ordering reuses prepared keys for comparisons and relative ranks.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

use lean_string::{LeanStr, ToLeanStr};

use stillwind_design_system::{
    MarkerUse, ThemeIndex, UtilityOrder, UtilityResolutionError, VariantSequenceOrder, marker_use,
    resolve_utility, resolve_variant,
};
use stillwind_syntax::Variant;

use super::DesignSystemQuery;

impl DesignSystemQuery {
    /// Compares candidates using the compiler's variant and utility order.
    /// A candidate that adds a [marker class](stillwind_design_system::MarkerClasses)
    /// and resolves no utility comes before every utility and equals every other such
    /// candidate, as Tailwind sorts classes without CSS first.
    ///
    /// Returns `None` if either candidate cannot resolve and adds no marker class. Each
    /// valid candidate's key and each unresolved spelling are retained for this
    /// immutable query.
    ///
    /// # Errors
    ///
    /// Returns a malformed requirement from a matching utility definition.
    pub fn compare_candidates(
        &self,
        left: &str,
        right: &str,
    ) -> Result<Option<Ordering>, UtilityResolutionError> {
        let theme = self.context.design_system.theme();
        let Some(left_key) = self.ordering.key(left, theme)? else {
            return Ok(None);
        };
        let Some(right_key) = self.ordering.key(right, theme)? else {
            return Ok(None);
        };
        Ok(Some(left_key.compare(left, &right_key, right)))
    }

    /// Assigns relative ranks to `candidates` using one batch of prepared keys. Output
    /// positions match the input. Candidates that add marker classes and resolve no
    /// utility share the first rank. Other unresolved candidates return `None`, and
    /// candidates with equal ordering keys and spellings share a rank. Ranks apply
    /// only to this batch and cannot be compared with ranks from another call.
    ///
    /// # Errors
    ///
    /// Returns the first malformed matching utility requirement in input order.
    pub fn candidate_ranks(
        &self,
        candidates: &[&str],
    ) -> Result<Vec<Option<usize>>, UtilityResolutionError> {
        let theme = self.context.design_system.theme();
        let mut valid = Vec::new();
        for (index, raw) in candidates.iter().enumerate() {
            if let Some(key) = self.ordering.key(raw, theme)? {
                valid.push((index, *raw, key));
            }
        }
        valid.sort_by(|(_, left, a), (_, right, b)| a.compare(left, b, right));
        let mut ranks = vec![None; candidates.len()];
        let mut rank = 0;
        for (position, (index, raw, key)) in valid.iter().enumerate() {
            if position > 0 {
                let (_, previous, previous_key) = &valid[position - 1];
                if previous_key.compare(previous, key, raw) != Ordering::Equal {
                    rank += 1;
                }
            }
            ranks[*index] = Some(rank);
        }
        Ok(ranks)
    }
}

/// Retains candidate keys without holding another reference to their owning snapshot.
#[derive(Clone, Debug, Default)]
pub(super) struct CandidateOrdering {
    keys: RefCell<HashMap<LeanStr, Option<Arc<CandidateOrder>>>>,
    /// Keys of variant prefixes, such as `md:hover:`. The value is `None` when a variant
    /// does not resolve. Many candidates of one batch share a prefix.
    variants: RefCell<HashMap<LeanStr, Option<Arc<VariantSequenceOrder>>>>,
}

impl CandidateOrdering {
    fn key(
        &self,
        raw: &str,
        theme: &ThemeIndex,
    ) -> Result<Option<Arc<CandidateOrder>>, UtilityResolutionError> {
        if let Some(key) = self.keys.borrow().get(raw) {
            return Ok(key.clone());
        }
        let key = resolve_utility(raw, theme)?
            .ok()
            .and_then(|resolved| {
                let variants = &resolved.candidate.variants;
                // Each variant is followed by `:`.
                let end = variants.iter().map(|variant| variant.raw.len() + 1).sum();
                Some(Arc::new(CandidateOrder::Utility {
                    variants: self.variants(raw.get(..end)?, variants, theme)?,
                    utility: resolved.order,
                }))
            })
            .or_else(|| {
                matches!(marker_use(raw, theme), Some(MarkerUse::Class(_)))
                    .then(|| Arc::new(CandidateOrder::Marker))
            });
        self.keys
            .borrow_mut()
            .insert(raw.to_lean_str(), key.clone());
        Ok(key)
    }

    /// Returns the key of `variants`, or `None` when one of them does not resolve.
    /// `prefix` must be the text that `variants` were parsed from.
    fn variants(
        &self,
        prefix: &str,
        variants: &[Variant],
        theme: &ThemeIndex,
    ) -> Option<Arc<VariantSequenceOrder>> {
        if let Some(key) = self.variants.borrow().get(prefix) {
            return key.clone();
        }
        let key = variants
            .iter()
            .all(|variant| resolve_variant(variant, theme).is_ok())
            .then(|| Arc::new(VariantSequenceOrder::new(variants, theme)));
        self.variants
            .borrow_mut()
            .insert(prefix.to_lean_str(), key.clone());
        key
    }
}

/// Holds the resolved metadata needed to compare one candidate.
#[derive(Debug)]
enum CandidateOrder {
    /// The candidate adds a marker class and resolves no utility. It has no CSS to
    /// order, so it precedes every utility and keeps its position among markers.
    Marker,
    /// The candidate resolves a utility, and all its variants resolve.
    Utility {
        variants: Arc<VariantSequenceOrder>,
        utility: UtilityOrder,
    },
}

impl CandidateOrder {
    fn compare(&self, left: &str, other: &Self, right: &str) -> Ordering {
        match (self, other) {
            (Self::Marker, Self::Marker) => Ordering::Equal,
            (Self::Marker, Self::Utility { .. }) => Ordering::Less,
            (Self::Utility { .. }, Self::Marker) => Ordering::Greater,
            (
                Self::Utility { variants, utility },
                Self::Utility {
                    variants: other_variants,
                    utility: other_utility,
                },
            ) => variants
                .compare(other_variants)
                .then_with(|| utility.compare(left, other_utility, right)),
        }
    }
}

#[cfg(test)]
mod tests {
    use lean_string::ToLeanString;

    use stillwind_design_system::{DesignSystemOptions, DesignSystemSnapshot, UtilityOrderMode};
    use stillwind_ir::{ScriptLanguage, ScriptModuleKind};
    use stillwind_js_oxc::OxcSourceAnalyzer;
    use stillwind_source::{CssSourceName, FileId, ModuleId, SourceFile};
    use stillwind_test_support::css_source;

    use super::*;
    use crate::{Compiler, CompilerOptions};

    /// Registration order mixes `@utility` and `@stillwind-utility` definitions without
    /// moving an override, and the ordering fingerprint follows that mode.
    #[test]
    fn registration_order_mixes_tailwind_style_and_stillwind_definitions_without_moving_overrides()
    {
        let css = "@variant before { &:first-child { @slot; } }
        @stillwind-variant middle { &:hover { @slot; } }
        @variant after { &:last-child { @slot; } }
        @variant middle { &:focus { @slot; } }
        @utility early { color:red; }
        @stillwind-utility builtin { color:blue; }
        @utility late { color:green; }
        @utility early { color:purple; }";
        let mut ordering_fingerprints = Vec::new();
        for (mode, expected) in [
            ("authored", ["early", "builtin", "late"]),
            ("tailwind", ["builtin", "early", "late"]),
            ("", ["early", "builtin", "late"]),
        ] {
            let options = CompilerOptions {
                utility_order: if mode == "tailwind" {
                    UtilityOrderMode::Tailwind
                } else {
                    UtilityOrderMode::Authored
                },
                ..Default::default()
            };
            let source = SourceFile::new(
                FileId(1),
                None,
                None,
                (format_args!("{css} @stillwind-slot utilities;").to_lean_string()).as_str(),
            )
            .unwrap();
            let snapshot = DesignSystemSnapshot::from_source(
                &source,
                CssSourceName::from("test.css"),
                options.design_system(),
            )
            .unwrap();
            ordering_fingerprints.push(snapshot.fingerprints().ordering.clone());
            let query = DesignSystemQuery::new(snapshot, options.clone());
            let mut utilities = ["late", "builtin", "early"];
            utilities.sort_by(|a, b| query.compare_candidates(a, b).unwrap().unwrap());
            assert_eq!(utilities, expected);
            let mut variants = ["after:early", "middle:early", "before:early"];
            variants.sort_by(|a, b| query.compare_candidates(a, b).unwrap().unwrap());
            assert_eq!(variants, ["before:early", "middle:early", "after:early"]);
            assert!(
                query
                    .hover_candidate("middle:early")
                    .unwrap()
                    .unwrap()
                    .css
                    .contains(":focus")
            );
            let input = SourceFile::new(
                FileId(2),
                None,
                None,
                "import {style} from 'stillwind/react'; const value=style('late builtin early');",
            )
            .unwrap();
            let compiled = Compiler::compile_source(
                &OxcSourceAnalyzer,
                &input,
                &ModuleId::from("test.tsx"),
                ScriptLanguage::Tsx,
                ScriptModuleKind::Unambiguous,
                &source,
                &CssSourceName::from("stillwind.css"),
                &options,
            );
            assert!(compiled.diagnostics.is_empty(), "{compiled:#?}");
            let blue = compiled.css.find("color:blue").unwrap();
            let purple = compiled.css.find("color:purple").unwrap();
            assert_eq!(purple < blue, mode != "tailwind", "{}", compiled.css);
        }
        assert_ne!(ordering_fingerprints[0], ordering_fingerprints[1]);
        assert_eq!(ordering_fingerprints[0], ordering_fingerprints[2]);
    }

    /// `@utility` definitions outrank `@stillwind-utility` definitions for editor
    /// ordering, and unknown candidates have no order at all.
    #[test]
    fn editor_order_uses_custom_utility_and_variant_precedence() {
        let theme = css_source(
            FileId(1),
            "@utility a { color:red; } @utility b { color:blue; }",
        )
        .unwrap();
        let snapshot = DesignSystemSnapshot::from_source(
            &theme,
            CssSourceName::from("test.css"),
            DesignSystemOptions::default(),
        )
        .unwrap();
        let query = DesignSystemQuery::new(snapshot, CompilerOptions::default());
        let mut candidates = ["hover:b", "b", "hover:a", "a", "flex"];
        candidates.sort_by(|left, right| query.compare_candidates(left, right).unwrap().unwrap());
        assert_eq!(candidates, ["flex", "a", "b", "hover:a", "hover:b"]);
        assert_eq!(
            query.compare_candidates("a", "a").unwrap(),
            Some(std::cmp::Ordering::Equal)
        );
        assert_eq!(query.compare_candidates("unknown:a", "a").unwrap(), None);
        assert_eq!(
            query.compare_candidates("a", "unknown-utility").unwrap(),
            None
        );
        let values = ["hover:b", "a", "b", "a", "unknown:a", "unknown-utility"];
        let ranks = query.candidate_ranks(&values).unwrap();
        assert_eq!(ranks, [Some(2), Some(0), Some(1), Some(0), None, None]);
        for (left, a) in values.iter().enumerate() {
            for (right, b) in values.iter().enumerate() {
                assert_eq!(
                    ranks[left].zip(ranks[right]).map(|(a, b)| a.cmp(&b)),
                    query.compare_candidates(a, b).unwrap()
                );
            }
        }
    }

    #[test]
    fn markers_without_utilities_come_first_and_keep_their_relative_order() {
        let theme = css_source(
            FileId(1),
            "@utility card-title { .card & { color: red; } }
            @utility panel-title { .panel & { color: blue; } }
            @utility a { color: green; }",
        )
        .unwrap();
        let snapshot = DesignSystemSnapshot::from_source(
            &theme,
            CssSourceName::from("test.css"),
            DesignSystemOptions::default(),
        )
        .unwrap();
        let query = DesignSystemQuery::new(snapshot, CompilerOptions::default());
        let values = ["a", "panel", "hover:card", "card", "flex"];
        assert_eq!(
            query.candidate_ranks(&values).unwrap(),
            [Some(2), Some(0), None, Some(0), Some(1)]
        );
        assert_eq!(
            query.compare_candidates("panel", "card").unwrap(),
            Some(std::cmp::Ordering::Equal)
        );
        assert_eq!(
            query.compare_candidates("flex", "card").unwrap(),
            Some(std::cmp::Ordering::Greater)
        );
    }

    /// Candidates share the prepared key of their variant prefix, so a rank must not
    /// depend on which candidate with the prefix came first.
    #[test]
    fn candidates_with_one_variant_prefix_are_ordered_like_separate_queries() {
        let source = css_source(FileId(1), "@import 'stillwind';").unwrap();
        let snapshot = DesignSystemSnapshot::from_source(
            &source,
            CssSourceName::from("theme.css"),
            DesignSystemOptions::default(),
        )
        .unwrap();
        let query = || DesignSystemQuery::new(snapshot.clone(), CompilerOptions::default());
        let candidates = [
            "md:hover:p-4",
            "unknown:p-4",
            "md:hover:unknown",
            "md:hover:p-2",
            "hover:md:p-3",
            "unknown:flex",
            "p-4",
            "lg:p-1",
        ];
        let shared = query();
        for left in candidates {
            for right in candidates {
                assert_eq!(
                    shared.compare_candidates(left, right).unwrap(),
                    query().compare_candidates(left, right).unwrap(),
                    "{left} {right}"
                );
            }
        }
        let ranks = shared.candidate_ranks(&candidates).unwrap();
        assert_eq!(
            ranks.iter().map(Option::is_some).collect::<Vec<_>>(),
            [true, false, false, true, true, false, true, true]
        );
        assert!(ranks[3] < ranks[0]);
    }
}
