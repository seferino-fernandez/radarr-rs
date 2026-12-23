//! A release's past grab and failure, embedded in an interactive-search
//! result.

use crate::models;
use serde::{Deserialize, Serialize};

/// When a release was last grabbed and when it last failed, as embedded in
/// [`ReleaseResource`](crate::models::ReleaseResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseHistoryResource {
    /// When this release was last grabbed.
    pub grabbed: Option<jiff::Timestamp>,
    /// When a download of this release last failed.
    pub failed: Option<jiff::Timestamp>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
