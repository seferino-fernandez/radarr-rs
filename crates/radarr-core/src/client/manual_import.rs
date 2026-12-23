//! Manual import: candidate files and their re-evaluation.

use reqwest::Method;

use super::handle::handle;
use crate::{Result, models};

handle! {
    /// Manual-import operations, from
    /// [`RadarrClient::manual_import`](super::RadarrClient::manual_import).
    ///
    /// The movie scope is a [`MovieId`](models::MovieId), not a raw integer:
    ///
    /// ```compile_fail,E0308
    /// use radarr_core::client::ManualImportQuery;
    ///
    /// let query = ManualImportQuery {
    ///     movie_id: Some(7),
    ///     ..ManualImportQuery::default()
    /// };
    /// ```
    pub struct ManualImport;
}

/// Filters candidates returned by [`ManualImport::list`].
#[derive(Clone, Debug, Default)]
pub struct ManualImportQuery {
    /// Folder to scan for importable files.
    pub folder: Option<String>,
    /// Download-client download id to scope candidates to.
    pub download_id: Option<String>,
    /// Movie id to scope candidates to.
    pub movie_id: Option<models::MovieId>,
    /// Whether to filter out files already imported.
    pub filter_existing_files: Option<bool>,
}

impl ManualImport<'_> {
    /// `GET /api/v3/manualimport`: lists candidate files for a manual import.
    pub async fn list(
        &self,
        query: ManualImportQuery,
    ) -> Result<Vec<models::ManualImportResource>> {
        self.client
            .route(Method::GET, "/api/v3/manualimport")
            .query_opt("folder", query.folder)
            .query_opt("downloadId", query.download_id)
            .query_opt("movieId", query.movie_id)
            .query_opt("filterExistingFiles", query.filter_existing_files)
            .send()
            .await
    }

    /// `POST /api/v3/manualimport`: re-evaluates manual-import items after
    /// their movie, quality, languages or release group change.
    ///
    /// Returns the items with Radarr's updated match, custom formats and
    /// rejections. Nothing is imported; queue the import with
    /// [`Commands::manual_import`](super::Commands::manual_import).
    pub async fn reprocess(
        &self,
        items: Vec<models::ManualImportReprocessResource>,
    ) -> Result<Vec<models::ManualImportReprocessResource>> {
        self.client
            .route(Method::POST, "/api/v3/manualimport")
            .json(&items)
            .send()
            .await
    }
}
