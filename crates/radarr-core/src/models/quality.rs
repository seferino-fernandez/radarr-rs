//! A quality definition (source, resolution, and modifier).

use crate::models;
use serde::{Deserialize, Serialize};

/// A named quality, combining a source, resolution, and modifier.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    /// The quality's id.
    pub id: Option<i32>,
    /// The quality's display name.
    pub name: Option<String>,
    /// The source the release came from (e.g. web, Blu-ray).
    pub source: Option<models::QualitySource>,
    /// The vertical resolution, in pixels.
    pub resolution: Option<i32>,
    /// A modifier that further qualifies the source (e.g. remux).
    pub modifier: Option<models::Modifier>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
