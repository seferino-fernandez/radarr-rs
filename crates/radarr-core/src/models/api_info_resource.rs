//! API version information served by the API info endpoint.

use crate::models;
use serde::{Deserialize, Serialize};

/// The set of API versions the server supports.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiInfoResource {
    /// The current (recommended) API version.
    pub current: Option<String>,
    /// API versions that are deprecated.
    pub deprecated: Option<Vec<String>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
