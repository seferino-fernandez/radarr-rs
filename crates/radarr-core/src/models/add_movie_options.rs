//! Options controlling monitoring and search when adding a movie.

use crate::models;
use serde::{Deserialize, Serialize};

/// Options applied when adding a new movie to the library.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddMovieOptions {
    /// Sonarr's option to leave episodes with files unmonitored.
    ///
    /// Carried over from Sonarr: movies have no episodes, and Radarr's add path
    /// does not read this field.
    pub ignore_episodes_with_files: Option<bool>,
    /// Sonarr's option to leave episodes without files unmonitored.
    ///
    /// Carried over from Sonarr: movies have no episodes, and Radarr's add path
    /// does not read this field.
    pub ignore_episodes_without_files: Option<bool>,
    /// Which monitoring state to apply to the movie after it is added.
    pub monitor: Option<models::MonitorTypes>,
    /// Trigger a search for the movie after adding.
    pub search_for_movie: Option<bool>,
    /// How the movie was (or should be) added.
    pub add_method: Option<models::AddMovieMethod>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
