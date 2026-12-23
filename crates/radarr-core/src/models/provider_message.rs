//! A status or configuration message from a provider (metadata,
//! notification, etc.).

use crate::models;
use serde::{Deserialize, Serialize};

/// A message a provider reports about its own configuration or state.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderMessage {
    /// The message text.
    pub message: Option<String>,
    /// The message's severity.
    pub r#type: Option<models::ProviderMessageType>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
