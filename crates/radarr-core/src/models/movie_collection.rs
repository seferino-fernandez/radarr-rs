//! The full TMDB collection record embedded in import-list movie previews.

use crate::models;
use serde::{Deserialize, Serialize};

/// A TMDB collection as Radarr stores it, embedded in an
/// [`models::ImportListMoviesResource`]'s
/// [`collection`](models::ImportListMoviesResource::collection) field.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieCollection {
    /// Radarr's database id for the collection.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::CollectionId>,
    /// The collection's title.
    pub title: Option<String>,
    /// A normalized form of the title used for matching.
    pub clean_title: Option<String>,
    /// The title used for sort ordering.
    pub sort_title: Option<String>,
    /// The collection's TMDB id.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub tmdb_id: Option<models::TmdbId>,
    /// The collection's overview.
    pub overview: Option<String>,
    /// The collection is monitored, so Radarr adds its movies automatically.
    pub monitored: Option<bool>,
    /// The id of the quality profile used for movies added from this
    /// collection.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// The root folder movies added from this collection are placed under.
    pub root_folder_path: Option<String>,
    /// Radarr searches for movies as they are added from this collection.
    pub search_on_add: Option<bool>,
    /// The minimum availability applied to movies added from this
    /// collection.
    pub minimum_availability: Option<models::MovieStatusType>,
    /// When Radarr last refreshed this collection's metadata.
    pub last_info_sync: Option<jiff::Timestamp>,
    /// Cover and fanart images for the collection.
    pub images: Option<Vec<models::MediaCover>>,
    /// When this collection was added to Radarr.
    pub added: Option<jiff::Timestamp>,
    /// Metadata for the movies in this collection.
    pub movies: Option<Vec<models::MovieMetadata>>,
    /// The ids of tags applied to movies added from this collection.
    pub tags: Option<Vec<models::TagId>>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
