//! Sample names Radarr renders from the current naming configuration.

use crate::models;
use serde::{Deserialize, Serialize};

/// The movie file and folder names Radarr would produce for a sample movie
/// under the given naming configuration.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamingExampleResource {
    /// A sample movie file name.
    pub movie_example: Option<String>,
    /// A sample movie folder name.
    pub movie_folder_example: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
