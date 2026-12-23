//! A release's version and repack revision.

use crate::models;
use serde::{Deserialize, Serialize};

/// The parsed version and repack status of a release.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    /// The release's version number.
    pub version: Option<i32>,
    /// The repack iteration number (e.g. 2 for a second repack).
    pub real: Option<i32>,
    /// Whether this release is a repack of an earlier release.
    pub is_repack: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
