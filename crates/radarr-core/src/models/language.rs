//! A language Radarr recognizes, as carried on movies, releases, and history
//! records.

use crate::models;
use serde::{Deserialize, Serialize};

/// A language Radarr recognizes.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Language {
    /// Radarr's id for this language.
    pub id: Option<i32>,
    /// The language's display name.
    pub name: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
