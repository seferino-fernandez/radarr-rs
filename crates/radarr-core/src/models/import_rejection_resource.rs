//! A reason a manual import candidate was rejected.

use crate::models;
use serde::{Deserialize, Serialize};

/// One reason a manual import candidate was rejected.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRejectionResource {
    /// The human-readable rejection reason.
    pub reason: Option<String>,
    /// Whether the rejection can be overridden.
    pub r#type: Option<models::RejectionType>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
