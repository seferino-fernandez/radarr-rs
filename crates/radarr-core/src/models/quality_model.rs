//! A release's quality together with its proper/repack revision.

use crate::models;
use serde::{Deserialize, Serialize};

/// A quality paired with the revision info (version, proper, repack) of
/// the specific release.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityModel {
    /// The release's quality.
    pub quality: Option<models::Quality>,
    /// The release's revision (proper/repack status).
    pub revision: Option<models::Revision>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
