//! Movie files on disk: reads, edits and deletes.

use std::collections::HashSet;

use reqwest::Method;

use super::group_ids_by_movie;
use super::handle::handle;
use crate::{Error, Received, Result, models};

handle! {
    /// Movie file operations, from
    /// [`RadarrClient::movie_files`](super::RadarrClient::movie_files).
    ///
    /// A movie file id is a [`MovieFileId`](models::MovieFileId), not a raw
    /// integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.movie_files().delete(11).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct MovieFiles;
}

/// Filters for [`MovieFiles::list`]; Radarr requires a movie id or movie-file id.
#[derive(Clone, Debug, Default)]
pub struct MovieFileQuery {
    /// Repeated `movieId` values.
    pub movie_ids: Vec<models::MovieId>,
    /// Repeated `movieFileIds` values.
    pub movie_file_ids: Vec<models::MovieFileId>,
}

/// Most ids one `GET /api/v3/moviefile?movieFileIds=...` lookup carries.
///
/// Each id adds one `movieFileIds=NNNN&` to the request line, so 100 keeps
/// a lookup well under Kestrel's 8 KB default request-line limit. It shapes
/// the requests and doesn't limit how many ids a caller may pass.
const LOOKUP_CHUNK: usize = 100;

impl MovieFiles<'_> {
    /// `GET /api/v3/moviefile`: lists the files of the given movies or
    /// movie-file ids.
    ///
    /// Radarr needs at least one movie id or movie-file id. The request is sent
    /// regardless; Radarr's rejection is returned as [`Error::Api`].
    pub async fn list(
        &self,
        query: MovieFileQuery,
    ) -> Result<Vec<Received<models::MovieFileResource>>> {
        self.client
            .route(Method::GET, "/api/v3/moviefile")
            .query_each("movieId", query.movie_ids)
            .query_each("movieFileIds", query.movie_file_ids)
            .receive_list()
            .await
    }

    /// `GET /api/v3/moviefile/{id}`: returns one movie file.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn get(
        &self,
        id: models::MovieFileId,
    ) -> Result<Received<models::MovieFileResource>> {
        self.client
            .route(Method::GET, "/api/v3/moviefile/{id}")
            .segment(id)
            .not_found("Movie file", id)
            .receive()
            .await
    }

    /// `PUT /api/v3/moviefile/{id}`: updates one movie file and returns it as
    /// Radarr re-reads it.
    ///
    /// The body's own id is set to `id` before sending.
    ///
    /// Radarr always overwrites `indexerFlags`, `quality`, `languages` and
    /// `edition` from the body, so a body without them clears them. It writes
    /// `releaseGroup` only when it is non-null and `sceneName` only when it is
    /// a scene title. Start from [`get`](Self::get)'s output, edit it, and
    /// send the whole object.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn update(
        &self,
        id: models::MovieFileId,
        mut file: models::MovieFileResource,
    ) -> Result<Received<models::MovieFileResource>> {
        file.id = Some(id);
        self.client
            .route(Method::PUT, "/api/v3/moviefile/{id}")
            .segment(id)
            .not_found("Movie file", id)
            .json(&file)
            .receive()
            .await
    }

    /// `PUT /api/v3/moviefile/bulk`: updates many movie files and returns
    /// them as Radarr sends them.
    ///
    /// Radarr applies only the fields that are present (`languages`, dropping
    /// `Any` and `Original`; `quality`; `sceneName` when it is a scene title;
    /// `edition`; `releaseGroup`; `indexerFlags`), so a sparse array of `id`
    /// plus the changed fields is valid. Radarr computes the returned
    /// `customFormats`, `customFormatScore` and `qualityCutoffNotMet` against
    /// the first file's movie; re-get files of other movies for accurate
    /// values.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] without sending a request when
    /// `files` is empty, which Radarr would answer with a server error.
    pub async fn bulk_edit(
        &self,
        files: Vec<models::MovieFileResource>,
    ) -> Result<Vec<Received<models::MovieFileResource>>> {
        if files.is_empty() {
            return Err(Error::InvalidInput {
                field: "files",
                message: "movie file bulk update needs at least one movie file".into(),
            });
        }
        self.client
            .route(Method::PUT, "/api/v3/moviefile/bulk")
            .json(&files)
            .receive_list()
            .await
    }

    /// `DELETE /api/v3/moviefile/{id}`: deletes a movie file from disk.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn delete(&self, id: models::MovieFileId) -> Result<()> {
        self.client
            .route(Method::DELETE, "/api/v3/moviefile/{id}")
            .segment(id)
            .not_found("Movie file", id)
            .send_empty()
            .await
    }

    /// `DELETE /api/v3/moviefile/bulk`: deletes many movie files from disk,
    /// one request per movie, and returns the ids deleted.
    ///
    /// Radarr resolves a single movie from the first file of a bulk delete and
    /// builds every file's path under that movie's folder, so a multi-movie
    /// request deletes the database rows of every file but only the first
    /// movie's file from disk, and may delete a same-named file under the
    /// wrong folder. This first removes duplicate ids (keeping each id's first
    /// occurrence), looks the files up with
    /// `GET /api/v3/moviefile?movieFileIds=...` in chunks of at most 100 ids,
    /// all before any delete, groups the ids
    /// by movie (in order of each movie's first appearance, ids in input order
    /// within a group), and sends one delete per group. A single-movie request
    /// of up to 100 ids is one lookup plus one delete.
    ///
    /// Radarr fails a lookup when any id is unknown, so an unknown id fails the
    /// whole call before anything is deleted. As a defensive fallback, ids the
    /// lookup didn't return join the first group, so Radarr treats them as it
    /// would in a single request.
    ///
    /// Returns the unique ids deleted, in send order: group order, then input
    /// order within each group.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] without sending a request when
    /// `ids` is empty, which Radarr would answer with a server error.
    /// Returns a lookup chunk's error, or the first group's delete error,
    /// unchanged; a lookup error sends no delete. When a later group's delete
    /// fails, returns [`Error::PartialBulkDelete`] carrying the ids already
    /// deleted and that failure.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future cancels local response handling and sends no
    /// further groups. Radarr may already have applied earlier groups' deletes,
    /// or the in-flight one, so reconcile server state before retrying.
    ///
    /// Cancelling the token of
    /// [`with_cancellation`](super::RadarrClient::with_cancellation) sends no
    /// further group either, but lets the in-flight one finish: once a group is
    /// deleted, the error is [`Error::PartialBulkDelete`] with the ids deleted
    /// and [`Error::Cancelled`] as its source.
    pub async fn bulk_delete(
        &self,
        ids: Vec<models::MovieFileId>,
    ) -> Result<Vec<models::MovieFileId>> {
        if ids.is_empty() {
            return Err(Error::InvalidInput {
                field: "ids",
                message: "movie file bulk delete needs at least one id".into(),
            });
        }
        let mut seen = HashSet::new();
        let ids: Vec<models::MovieFileId> = ids.into_iter().filter(|id| seen.insert(*id)).collect();

        let mut files = Vec::new();
        for chunk in ids.chunks(LOOKUP_CHUNK) {
            files.extend(
                self.client
                    .route(Method::GET, "/api/v3/moviefile")
                    .query_each("movieFileIds", chunk)
                    .send::<Vec<models::MovieFileResource>>()
                    .await?,
            );
        }

        let mut deleted_ids = Vec::new();
        for (index, group) in group_ids_by_movie(&ids, &files).into_iter().enumerate() {
            let result = self
                .client
                .route(Method::DELETE, "/api/v3/moviefile/bulk")
                .json(&models::MovieFileListResource {
                    movie_file_ids: Some(group.clone()),
                    ..models::MovieFileListResource::default()
                })
                .send_empty()
                .await;
            match result {
                Ok(()) => deleted_ids.extend(group),
                Err(source) if index == 0 => return Err(source),
                Err(source) => {
                    return Err(Error::PartialBulkDelete {
                        deleted_ids,
                        source: Box::new(source),
                    });
                }
            }
        }
        Ok(deleted_ids)
    }
}
