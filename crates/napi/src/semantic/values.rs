//! Checked symbolic candidate values and host type facts.
//!
//! Conversions validate that exported tags, value kinds, and candidate kinds agree.

use napi::{
    Error,
    bindgen_prelude::{Either, Null},
};
use napi_derive::napi;
use serde::Serialize;

use stillwind_semantic::{
    AssetKind, Candidates, CheckedValue, ExportedValue, SymbolicValue, TypeFact,
};

use super::identity::{NativeAssetKind, NativeIdentity};

/// The candidate set of a symbolic value.
#[napi(discriminant = "kind", discriminant_case = "lowercase")]
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum NativeCandidates {
    /// Every identity of the kind is reachable.
    Universe,
    /// Only these identities are reachable.
    Finite {
        /// The reachable identities.
        values: Vec<NativeIdentity>,
    },
}

/// A value whose exact runtime identity may not be known statically.
#[napi(object)]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeSymbolicValue {
    /// Asset kind the value can hold.
    pub kind: NativeAssetKind,
    /// Which identities of that kind are reachable.
    pub candidates: NativeCandidates,
}

impl TryFrom<NativeSymbolicValue> for SymbolicValue {
    type Error = Error;

    fn try_from(value: NativeSymbolicValue) -> napi::Result<Self> {
        let kind = value.kind.into();
        match value.candidates {
            NativeCandidates::Universe => Ok(Self::universe(kind)),
            NativeCandidates::Finite { values } => {
                Self::finite(kind, values.into_iter().map(Into::into))
                    .map_err(|error| Error::from_reason(error.to_string()))
            }
        }
    }
}

impl From<SymbolicValue> for NativeSymbolicValue {
    fn from(value: SymbolicValue) -> Self {
        let (kind, candidates) = value.into_parts();
        Self {
            kind: kind.into(),
            candidates: match candidates {
                Candidates::Universe => NativeCandidates::Universe,
                Candidates::Finite(values) => NativeCandidates::Finite {
                    values: values.into_iter().map(Into::into).collect(),
                },
            },
        }
    }
}

/// A value an analyzed module can export.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NativeExportedValue {
    /// Exported `style(...)` payload.
    Styles {
        /// Reachable style identities.
        value: NativeSymbolicValue,
    },
    /// Exported ref.
    Refs {
        /// Reachable ref identities.
        value: NativeSymbolicValue,
    },
    /// Exported keyframes.
    Keyframes {
        /// Reachable keyframes identities.
        value: NativeSymbolicValue,
    },
    /// Exported view transition.
    ViewTransitions {
        /// Reachable transition identities.
        value: NativeSymbolicValue,
    },
    /// Exported `style.when()` declaration.
    StoredVariants {
        /// Reachable stored-variant identities.
        value: NativeSymbolicValue,
    },
}

impl TryFrom<NativeExportedValue> for ExportedValue {
    type Error = Error;

    fn try_from(input: NativeExportedValue) -> napi::Result<Self> {
        let (value, expected) = match input {
            NativeExportedValue::Styles { value } => {
                (Self::Styles(value.try_into()?), AssetKind::Style)
            }
            NativeExportedValue::Keyframes { value } => {
                (Self::Keyframes(value.try_into()?), AssetKind::Keyframes)
            }
            NativeExportedValue::ViewTransitions { value } => (
                Self::ViewTransitions(value.try_into()?),
                AssetKind::ViewTransition,
            ),
            NativeExportedValue::Refs { value } => (Self::Refs(value.try_into()?), AssetKind::Ref),
            NativeExportedValue::StoredVariants { value } => (
                Self::StoredVariants(value.try_into()?),
                AssetKind::StoredVariant,
            ),
        };
        let actual = match &value {
            Self::Styles(value)
            | Self::Refs(value)
            | Self::Keyframes(value)
            | Self::ViewTransitions(value)
            | Self::StoredVariants(value) => value.kind(),
        };
        if actual != expected {
            return Err(Error::from_reason(
                "Exported value has a mismatched asset kind",
            ));
        }
        Ok(value)
    }
}

impl From<ExportedValue> for NativeExportedValue {
    fn from(input: ExportedValue) -> Self {
        match input {
            ExportedValue::Styles(value) => Self::Styles {
                value: value.into(),
            },
            ExportedValue::Keyframes(value) => Self::Keyframes {
                value: value.into(),
            },
            ExportedValue::ViewTransitions(value) => Self::ViewTransitions {
                value: value.into(),
            },
            ExportedValue::Refs(value) => Self::Refs {
                value: value.into(),
            },
            ExportedValue::StoredVariants(value) => Self::StoredVariants {
                value: value.into(),
            },
        }
    }
}

/// One expression span and the type the host resolved for it.
#[napi(object)]
pub struct NativeTypeFact {
    /// Byte start of the expression in the original source.
    pub start: u32,
    /// Byte end of the expression in the original source.
    pub end: u32,
    /// Checked asset value, or `null` for a confirmed non-asset.
    pub value: Either<NativeExportedValue, Null>,
    /// True when the expression can also be `null`, `undefined`, or `false`. Only a
    /// `styles` value accepts it. Omission means that the expression always holds the
    /// asset.
    pub nullable: Option<bool>,
}

impl TryFrom<NativeTypeFact> for TypeFact {
    type Error = Error;

    fn try_from(value: NativeTypeFact) -> napi::Result<Self> {
        Ok(Self {
            start: value.start,
            end: value.end,
            value: match (value.value, value.nullable.unwrap_or_default()) {
                (Either::A(value), false) => CheckedValue::Asset(value.try_into()?),
                (Either::A(NativeExportedValue::Styles { value }), true) => {
                    CheckedValue::OptionalStyle(value.try_into()?)
                }
                (Either::B(_), false) => CheckedValue::NonAsset,
                (_, true) => {
                    return Err(Error::from_reason(
                        "Only a style result can have a nullable type fact",
                    ));
                }
            },
        })
    }
}
