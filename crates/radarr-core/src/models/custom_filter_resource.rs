//! A saved custom filter for a UI table view.

use crate::models;
use serde::{Deserialize, Serialize};

/// A user-defined filter saved for a UI list view.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFilterResource {
    /// Radarr's database id for this custom filter.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::CustomFilterId>,
    /// The name of the view this filter applies to.
    pub r#type: Option<String>,
    /// The filter's display label.
    pub label: Option<String>,
    /// The filter's raw rule set, opaque key-value pairs defined by the UI.
    pub filters: Option<Vec<std::collections::HashMap<String, serde_json::Value>>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
