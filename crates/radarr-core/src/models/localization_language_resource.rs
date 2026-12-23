//! A UI language Radarr's web frontend can be localized to.

use crate::models;
use serde::{Deserialize, Serialize};

/// A UI localization language identifier.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalizationLanguageResource {
    /// The language's locale identifier (e.g. `en`).
    pub identifier: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
