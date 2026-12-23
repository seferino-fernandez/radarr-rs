//! A single option in a UI select/dropdown field.

use crate::models;
use serde::{Deserialize, Serialize};

/// One choice offered by a select-style configuration field.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectOption {
    /// The value submitted when this option is selected.
    pub value: Option<i32>,
    /// The option's display name.
    pub name: Option<String>,
    /// The option's position among its siblings.
    pub order: Option<i32>,
    /// Supplementary help text shown alongside the option.
    pub hint: Option<String>,
    /// Whether a visual divider should be rendered after this option.
    pub divider_after: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
