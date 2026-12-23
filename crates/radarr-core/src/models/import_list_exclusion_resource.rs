//! A movie excluded from all import lists.

use crate::models;
use serde::{Deserialize, Serialize};

/// A movie that import lists must never re-add to the library.
///
/// `Debug` masks credentials by the same rules as [`crate::Redacted`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListExclusionResource {
    /// Radarr's database id for this exclusion.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ImportListExclusionId>,
    /// The exclusion's display name.
    pub name: Option<String>,
    /// Present on the shared provider schema but unused by import list
    /// exclusions.
    pub fields: Option<Vec<models::Field>>,
    /// Present on the shared provider schema but unused by import list
    /// exclusions.
    pub implementation_name: Option<String>,
    /// Present on the shared provider schema but unused by import list
    /// exclusions.
    pub implementation: Option<String>,
    /// Present on the shared provider schema but unused by import list
    /// exclusions.
    pub config_contract: Option<String>,
    /// Present on the shared provider schema but unused by import list
    /// exclusions.
    pub info_link: Option<String>,
    /// Present on the shared provider schema but unused by import list
    /// exclusions.
    pub message: Option<models::ProviderMessage>,
    /// Present on the shared provider schema but unused by import list
    /// exclusions.
    pub tags: Option<Vec<models::TagId>>,
    /// Present on the shared provider schema but unused by import list
    /// exclusions.
    pub presets: Option<Vec<ImportListExclusionResource>>,
    /// The excluded movie's TMDB id.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub tmdb_id: Option<models::TmdbId>,
    /// The excluded movie's title.
    pub movie_title: Option<String>,
    /// The excluded movie's release year.
    pub movie_year: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}

impl std::fmt::Debug for ImportListExclusionResource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::redact::fmt_redacted("ImportListExclusionResource", self, formatter)
    }
}
