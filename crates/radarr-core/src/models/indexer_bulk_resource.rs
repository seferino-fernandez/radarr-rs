//! Bulk-edit envelope for applying the same settings to several indexers
//! at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// A bulk edit applied to the indexers identified by [`ids`](Self::ids).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerBulkResource {
    /// The ids of the indexers to edit.
    pub ids: Option<Vec<models::IndexerId>>,
    /// The tag ids to apply, per [`apply_tags`](Self::apply_tags).
    pub tags: Option<Vec<models::TagId>>,
    /// How to combine [`tags`](Self::tags) with each indexer's existing tags.
    pub apply_tags: Option<models::ApplyTags>,
    /// Enable or disable RSS sync for the indexers.
    pub enable_rss: Option<bool>,
    /// Enable or disable automatic search for the indexers.
    pub enable_automatic_search: Option<bool>,
    /// Enable or disable interactive search for the indexers.
    pub enable_interactive_search: Option<bool>,
    /// The indexer priority to set.
    pub priority: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
