//! Local records of the values selected while evaluating one declaration or variant.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ops::Deref;

use lean_string::{LeanStr, ToLeanStr, ToLeanString};

use stillwind_css::inspect_css_value;

use crate::ThemeIndex;
use crate::theme::ReferenceContext;

/// How a typed value domain checks an arbitrary value written without a type hint.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::evaluation) enum ArbitraryValueCheck {
    /// The value must match the domain's CSS grammar.
    #[default]
    Grammar,
    /// Every well-formed value is accepted, as Tailwind emits it. Utility resolution
    /// uses this check only after no definition accepted the value by grammar, and it
    /// reports the accepted value as invalid for its property.
    WellFormed,
}

/// Borrows immutable definitions and optionally records direct source selections.
pub(in crate::evaluation) struct EvaluationContext<'a> {
    theme: &'a ThemeIndex,
    selections: Option<RefCell<ValueSelections>>,
    arbitrary_check: ArbitraryValueCheck,
    reference_context: ReferenceContext,
    requires_fraction: bool,
    strict_types: bool,
}

impl<'a> EvaluationContext<'a> {
    /// Creates a context that checks arbitrary values by grammar and discards
    /// selections.
    pub(in crate::evaluation) fn untracked(theme: &'a ThemeIndex) -> Self {
        Self {
            theme,
            selections: None,
            arbitrary_check: ArbitraryValueCheck::Grammar,
            reference_context: ReferenceContext::ArbitraryValue,
            requires_fraction: false,
            strict_types: false,
        }
    }

    /// Creates a context for the values of a variant, which discards selections. The
    /// theme references of an arbitrary value become the values of tokens, because
    /// conditions and selectors cannot contain `var()`.
    pub(in crate::evaluation) fn condition(theme: &'a ThemeIndex) -> Self {
        Self {
            reference_context: ReferenceContext::Condition,
            ..Self::untracked(theme)
        }
    }

    /// Creates an empty selection recorder using `arbitrary_check` for unhinted values.
    pub(in crate::evaluation) fn tracked(
        theme: &'a ThemeIndex,
        arbitrary_check: ArbitraryValueCheck,
    ) -> Self {
        Self {
            theme,
            selections: Some(RefCell::new(ValueSelections::default())),
            arbitrary_check,
            reference_context: ReferenceContext::ArbitraryValue,
            requires_fraction: false,
            strict_types: false,
        }
    }

    /// Sets whether every `--value()` must read the value and the modifier of the candidate
    /// as one fraction. Tailwind then leaves out the declarations that do not, because the
    /// modifier would have no effect.
    pub(in crate::evaluation) const fn with_required_fraction(mut self, required: bool) -> Self {
        self.requires_fraction = required;
        self
    }

    /// Returns whether a `--value()` without a fraction does not resolve.
    pub(in crate::evaluation) const fn requires_fraction(&self) -> bool {
        self.requires_fraction
    }

    /// Sets whether the domains accept only what Tailwind accepts for the `@utility`
    /// definitions of a stylesheet, which excludes the CSS of plugins: a typed domain rejects a variable without a type hint,
    /// and a theme namespace rejects arbitrary values and variables.
    pub(in crate::evaluation) const fn with_strict_types(mut self, strict: bool) -> Self {
        self.strict_types = strict;
        self
    }

    /// Returns whether the domains follow the rules for the definitions of a stylesheet.
    pub(in crate::evaluation) const fn strict_types(&self) -> bool {
        self.strict_types
    }

    /// Returns how the theme references of an arbitrary value are replaced.
    pub(in crate::evaluation) const fn reference_context(&self) -> ReferenceContext {
        self.reference_context
    }

    /// Returns how typed domains check unhinted arbitrary values in this evaluation.
    pub(in crate::evaluation) const fn arbitrary_check(&self) -> ArbitraryValueCheck {
        self.arbitrary_check
    }

    /// Records a complete custom-property name without following aliases.
    /// Untracked contexts discard the record.
    pub(in crate::evaluation) fn record_token(&self, name: &str) {
        if let Some(selections) = &self.selections {
            selections.borrow_mut().tokens.insert(name.to_lean_str());
        }
    }

    /// Records direct custom-property references in a CSS value when tracking is
    /// enabled.
    pub(in crate::evaluation) fn record_value_tokens(&self, value: &str) {
        if self.selections.is_some() {
            for name in inspect_css_value(value).1 {
                self.record_token(&name);
            }
        }
    }

    /// Records references in a variable capture when tracking is enabled.
    /// `name` is a `var()` argument list and may include a fallback.
    pub(in crate::evaluation) fn record_variable_token(&self, name: &str) {
        if self.selections.is_some() {
            // Wrapping the capture lets CSS inspection include references in variable
            // fallbacks, such as `--a, var(--b)`.
            self.record_value_tokens(&format_args!("var({name})").to_lean_string());
        }
    }

    /// Appends a decoded capture before expansion when tracking is enabled.
    /// `color` identifies a capture accepted by a color value domain.
    pub(in crate::evaluation) fn record_arbitrary_value(&self, value: &str, color: bool) {
        if let Some(selections) = &self.selections {
            selections
                .borrow_mut()
                .values
                .push(ArbitraryValueSelection {
                    value: value.to_lean_str(),
                    color,
                });
        }
    }

    /// Retains the first emitted alpha percentage outside `0%` to `100%` when tracking
    /// is enabled.
    pub(in crate::evaluation) fn record_out_of_range_alpha(&self, value: &str) {
        if let Some(selections) = &self.selections {
            selections
                .borrow_mut()
                .out_of_range_alpha
                .get_or_insert_with(|| value.to_lean_str());
        }
    }

    /// Removes the current selections and transfers ownership to the caller.
    /// Returns empty selections when tracking is disabled.
    pub(in crate::evaluation) fn take_selections(&self) -> ValueSelections {
        self.selections.as_ref().map_or_default(RefCell::take)
    }
}

impl Deref for EvaluationContext<'_> {
    type Target = ThemeIndex;

    fn deref(&self) -> &Self::Target {
        self.theme
    }
}

/// Direct source selections before expansion and declaration formatting.
#[derive(Default)]
pub(in crate::evaluation) struct ValueSelections {
    /// Complete custom-property names, sorted and deduplicated without alias traversal.
    pub(in crate::evaluation) tokens: BTreeSet<LeanStr>,
    /// Accepted arbitrary captures in evaluation order, including repeated values.
    pub(in crate::evaluation) values: Vec<ArbitraryValueSelection>,
    /// The first alpha percentage outside `0%` to `100%`, as emitted.
    pub(in crate::evaluation) out_of_range_alpha: Option<LeanStr>,
}

/// An accepted arbitrary capture before theme expansion and declaration formatting.
pub(in crate::evaluation) struct ArbitraryValueSelection {
    /// Decoded CSS text before theme expansion and declaration formatting.
    pub(in crate::evaluation) value: LeanStr,
    /// Whether a color value domain accepted the capture.
    pub(in crate::evaluation) color: bool,
}
