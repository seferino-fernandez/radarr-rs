//! Global media management settings.

use crate::models;
use serde::{Deserialize, Serialize};

/// Radarr's file and folder management settings.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaManagementConfigResource {
    /// Radarr's database id for this settings record.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ConfigId>,
    /// Unmonitor a movie automatically once a previously downloaded file
    /// for it is deleted.
    pub auto_unmonitor_previously_downloaded_movies: Option<bool>,
    /// The recycle bin folder path used instead of permanently deleting files.
    pub recycle_bin: Option<String>,
    /// The number of days after which files in the recycle bin are cleaned
    /// up.
    pub recycle_bin_cleanup_days: Option<i32>,
    /// How Radarr handles proper and repack releases.
    pub download_propers_and_repacks: Option<models::ProperDownloadTypes>,
    /// Create a folder for a movie even before it has any files.
    pub create_empty_movie_folders: Option<bool>,
    /// Delete a movie's folder when it becomes empty.
    pub delete_empty_folders: Option<bool>,
    /// Which date is applied to an imported movie file.
    pub file_date: Option<models::FileDateType>,
    /// When Radarr rescans a movie folder after a refresh.
    pub rescan_after_refresh: Option<models::RescanAfterRefreshType>,
    /// Automatically rename movie folders to match the naming format.
    pub auto_rename_folders: Option<bool>,
    /// Root folder paths are static and should not be renamed.
    pub paths_default_static: Option<bool>,
    /// Set Unix file/folder permissions after importing on Linux.
    pub set_permissions_linux: Option<bool>,
    /// The chmod permissions applied to imported folders.
    pub chmod_folder: Option<String>,
    /// The group ownership applied to imported files and folders.
    pub chown_group: Option<String>,
    /// Skip the free disk space check when importing.
    pub skip_free_space_check_when_importing: Option<bool>,
    /// The minimum free disk space, in megabytes, required before
    /// importing.
    pub minimum_free_space_when_importing: Option<i32>,
    /// Use hardlinks instead of copying files when importing.
    pub copy_using_hardlinks: Option<bool>,
    /// Run a custom script as part of the import process.
    pub use_script_import: Option<bool>,
    /// The path to the custom import script.
    pub script_import_path: Option<String>,
    /// Import extra files (subtitles, nfo, etc.) alongside the movie file.
    pub import_extra_files: Option<bool>,
    /// The extra file extensions to import, comma separated.
    pub extra_file_extensions: Option<String>,
    /// Extract technical media info from imported files.
    pub enable_media_info: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
