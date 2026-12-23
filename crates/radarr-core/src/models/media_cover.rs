//! An image (poster, banner, fanart, etc.) associated with a movie or
//! collection.

use crate::models;
use serde::{Deserialize, Serialize};

/// One cover or fanart image.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaCover {
    /// What kind of image this is.
    pub cover_type: Option<models::MediaCoverTypes>,
    /// The image's URL as served by this Radarr instance.
    pub url: Option<String>,
    /// The image's original remote URL.
    pub remote_url: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
