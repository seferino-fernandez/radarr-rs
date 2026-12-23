//! An available or installed Radarr update.

use crate::models;
use serde::{Deserialize, Serialize};

/// One entry in Radarr's update history or list of available updates.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResource {
    /// Radarr's database id for this update entry.
    pub id: Option<i32>,
    /// The update's version string.
    pub version: Option<String>,
    /// The update branch this release belongs to.
    pub branch: Option<String>,
    /// When this update was released.
    pub release_date: Option<jiff::Timestamp>,
    /// The update package's file name.
    pub file_name: Option<String>,
    /// The URL to download this update from.
    pub url: Option<String>,
    /// Whether this update is currently installed.
    pub installed: Option<bool>,
    /// When this update was installed, if it was.
    pub installed_on: Option<jiff::Timestamp>,
    /// Whether this update can be installed by Radarr itself.
    pub installable: Option<bool>,
    /// Whether this is the latest available update on its branch.
    pub latest: Option<bool>,
    /// The new features and fixes included in this update.
    pub changes: Option<models::UpdateChanges>,
    /// A hash used to verify the downloaded update package.
    pub hash: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
