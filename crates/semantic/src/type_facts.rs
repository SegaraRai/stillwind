//! Expression-level type facts, keyed by source span.
//!
//! A [`TypeFact`] says what one expression in a module denotes after type checking, so
//! the frontend can identify finite asset candidates or a confirmed non-asset without
//! solving TypeScript itself. Facts are keyed by the byte span of
//! the expression in the module's original source; a fact whose span does not slice
//! that source is invalid, and the whole payload is discarded rather than partially
//! applied.

use serde::{Deserialize, Serialize};

use super::{
    identity::AssetKind,
    symbolic::{ExportedValue, SymbolicError, SymbolicValue},
};

/// A checked asset value or confirmation that the expression is not a Stillwind asset.
/// Asset values retain their exported wire shape. `NonAsset` is serialized as `null`.
/// A missing fact means the checker has not established either result.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CheckedValue {
    /// Asset family and its candidate identities, including a nonfinite upper bound.
    Asset(ExportedValue),
    /// A style result that can also be `null`, `undefined`, or `false`. The other asset
    /// families have no such form, because their uses read the value at runtime.
    /// Serialized as the symbolic value without an asset family tag.
    OptionalStyle(SymbolicValue),
    /// The checker confirmed that the expression is not a Stillwind asset.
    NonAsset,
}

impl CheckedValue {
    /// Validates an asset's family and candidate kinds. Confirmed non-assets are valid.
    ///
    /// # Errors
    ///
    /// Returns an error when an asset family disagrees with its symbolic kind.
    pub fn validate(&self) -> Result<(), SymbolicError> {
        match self {
            Self::Asset(value) => value.validate(),
            Self::OptionalStyle(value) if value.kind() != AssetKind::Style => {
                Err(SymbolicError::KindMismatch {
                    expected: AssetKind::Style,
                    actual: value.kind(),
                })
            }
            Self::OptionalStyle(_) | Self::NonAsset => Ok(()),
        }
    }

    /// Returns the candidates of the asset that the expression can hold, or `None` for a
    /// confirmed non-asset.
    pub const fn symbolic(&self) -> Option<&SymbolicValue> {
        match self {
            Self::Asset(value) => Some(value.symbolic()),
            Self::OptionalStyle(value) => Some(value),
            Self::NonAsset => None,
        }
    }
}

impl From<ExportedValue> for CheckedValue {
    fn from(value: ExportedValue) -> Self {
        Self::Asset(value)
    }
}

/// What one checked expression denotes.
///
/// The fact is a claim by the host checker; consumers must check the enclosing
/// [`super::TypeFacts`] revisions before trusting it, and must fall back to local
/// analysis when it is missing.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeFact {
    /// UTF-8 byte offset of the expression start in the original source.
    pub start: u32,
    /// UTF-8 byte offset of the expression end, exclusive.
    pub end: u32,
    /// Checked asset value, or `null` for a confirmed non-asset.
    pub value: CheckedValue,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_non_asset_facts_use_explicit_null_and_require_a_value() {
        let fact = TypeFact {
            start: 1,
            end: 2,
            value: CheckedValue::NonAsset,
        };
        let json = serde_json::json!({"start":1,"end":2,"value":null});
        assert_eq!(serde_json::to_value(&fact).unwrap(), json);
        assert_eq!(serde_json::from_value::<TypeFact>(json).unwrap(), fact);
        assert!(
            serde_json::from_value::<TypeFact>(serde_json::json!({"start":1,"end":2})).is_err()
        );
    }

    #[test]
    fn optional_style_facts_stay_distinct_from_required_styles() {
        let styles = SymbolicValue::universe(AssetKind::Style);
        for value in [
            CheckedValue::OptionalStyle(styles.clone()),
            ExportedValue::Styles(styles).into(),
        ] {
            let json = serde_json::to_value(&value).unwrap();
            assert_eq!(serde_json::from_value::<CheckedValue>(json).unwrap(), value);
            assert!(value.validate().is_ok());
        }
        let refs = CheckedValue::OptionalStyle(SymbolicValue::universe(AssetKind::Ref));
        assert!(refs.validate().is_err());
    }
}
