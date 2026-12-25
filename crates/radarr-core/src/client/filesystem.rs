//! Browsing the Radarr host's filesystem.

use reqwest::Method;

use super::handle::handle;
use crate::{Received, Result, models};

handle! {
    /// Host filesystem reads, from
    /// [`RadarrClient::filesystem`](super::RadarrClient::filesystem).
    ///
    /// A path is text, not a number:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.filesystem().kind(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Filesystem;
}

/// Options for [`Filesystem::browse`]; Radarr's defaults apply to each
/// `None`.
#[derive(Clone, Debug, Default)]
pub struct BrowseQuery {
    /// `path`: the directory to list; the filesystem roots when absent.
    pub path: Option<String>,
    /// `includeFiles`: lists files as well as directories.
    pub include_files: Option<bool>,
    /// `allowFoldersWithoutTrailingSlashes`: treats a path without a trailing
    /// slash as a folder.
    pub allow_folders_without_trailing_slashes: Option<bool>,
}

impl Filesystem<'_> {
    /// `GET /api/v3/filesystem`: browses host directories and optionally files.
    pub async fn browse(&self, query: BrowseQuery) -> Result<Received<models::FileSystemResult>> {
        self.client
            .route(Method::GET, "/api/v3/filesystem")
            .query_opt("path", query.path)
            .query_opt("includeFiles", query.include_files)
            .query_opt(
                "allowFoldersWithoutTrailingSlashes",
                query.allow_folders_without_trailing_slashes,
            )
            .receive()
            .await
    }

    /// `GET /api/v3/filesystem/type`: identifies a host path's kind.
    pub async fn kind(&self, path: &str) -> Result<Received<models::FileSystemTypeResource>> {
        self.client
            .route(Method::GET, "/api/v3/filesystem/type")
            .query("path", path)
            .receive()
            .await
    }

    /// `GET /api/v3/filesystem/mediafiles`: lists media files at a host path.
    pub async fn media_files(
        &self,
        path: &str,
    ) -> Result<Vec<Received<models::FileSystemMediaFileResource>>> {
        self.client
            .route(Method::GET, "/api/v3/filesystem/mediafiles")
            .query("path", path)
            .receive_list()
            .await
    }
}
