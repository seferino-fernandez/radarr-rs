//! A flag an indexer can attach to a release (e.g. freeleech).

use crate::models;
use serde::{Deserialize, Serialize};

/// A flag an indexer may attach to a release.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerFlagResource {
    /// Radarr's database id for this flag.
    pub id: Option<i32>,
    /// The flag's display name.
    pub name: Option<String>,
    /// The flag's name in lowercase, used for matching.
    pub name_lower: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
