//! A tag that can be attached to movies and other resources.

use crate::models;
use serde::{Deserialize, Serialize};

/// A label used to group and filter resources such as movies, indexers,
/// and notifications.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagResource {
    /// Radarr's database id for this tag.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::TagId>,
    /// The tag's label.
    pub label: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
