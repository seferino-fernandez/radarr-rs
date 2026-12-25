//! The download queue: listing, removal and forced grabs.

use reqwest::Method;

use super::handle::handle;
use super::{Paging, Request, paged};
#[cfg(doc)]
use crate::Error;
use crate::{Received, Result, models};

handle! {
    /// Download queue operations, from
    /// [`RadarrClient::queue`](super::RadarrClient::queue).
    ///
    /// A queue item id is a [`QueueItemId`](models::QueueItemId), not a raw
    /// integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.queue().grab(42).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Queue;
}

/// Filters for the download queue; no implicit values are sent.
#[derive(Clone, Debug, Default)]
pub struct QueueQuery {
    /// Repeated `movieIds` values.
    pub movie_ids: Vec<models::MovieId>,
    /// `includeUnknownMovieItems` option.
    pub include_unknown_movie_items: Option<bool>,
    /// `includeMovie` option.
    pub include_movie: Option<bool>,
    /// `protocol` filter.
    pub protocol: Option<models::DownloadProtocol>,
    /// Repeated `languages` ids.
    pub languages: Vec<i32>,
    /// Repeated `quality` ids.
    pub quality: Vec<i32>,
    /// Repeated `status` values.
    pub status: Vec<models::QueueStatus>,
}

/// How a removed queue item is handled; every flag is sent explicitly.
///
/// Radarr applies `change_category` only when `remove_from_client` is false.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueueRemoval {
    /// `removeFromClient`: also deletes the download from the download client.
    pub remove_from_client: bool,
    /// `blocklist`: blocklists the release so it is not grabbed again.
    pub blocklist: bool,
    /// `skipRedownload`: skips the search for a replacement.
    pub skip_redownload: bool,
    /// `changeCategory`: moves the download to the client's post-import category.
    pub change_category: Option<bool>,
}

impl Queue<'_> {
    /// `GET /api/v3/queue`: returns one page of the download queue matching
    /// `query`.
    pub async fn list(
        &self,
        paging: Paging,
        query: QueueQuery,
    ) -> Result<Received<models::Page<models::QueueResource>>> {
        paged(self.client.route(Method::GET, "/api/v3/queue"), paging)
            .query_opt("includeMovie", query.include_movie)
            .query_each("movieIds", query.movie_ids)
            .query_opt(
                "includeUnknownMovieItems",
                query.include_unknown_movie_items,
            )
            .query_opt("protocol", query.protocol)
            .query_each("languages", query.languages)
            .query_each("quality", query.quality)
            .query_each("status", query.status)
            .receive()
            .await
    }

    /// `GET /api/v3/queue/status`: returns aggregate queue counts and error
    /// and warning flags.
    pub async fn status(&self) -> Result<Received<models::QueueStatusResource>> {
        self.client
            .route(Method::GET, "/api/v3/queue/status")
            .receive()
            .await
    }

    /// `DELETE /api/v3/queue/{id}`: removes one queue item.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn delete(&self, id: models::QueueItemId, removal: QueueRemoval) -> Result<()> {
        removal_query(
            self.client
                .route(Method::DELETE, "/api/v3/queue/{id}")
                .segment(id)
                .not_found("Queue item", id),
            removal,
        )
        .send_empty()
        .await
    }

    /// `DELETE /api/v3/queue/bulk`: removes several queue items at once.
    pub async fn bulk_delete(
        &self,
        ids: Vec<models::QueueItemId>,
        removal: QueueRemoval,
    ) -> Result<()> {
        removal_query(
            self.client.route(Method::DELETE, "/api/v3/queue/bulk"),
            removal,
        )
        .json(&models::QueueBulkResource {
            ids: Some(ids),
            ..models::QueueBulkResource::default()
        })
        .send_empty()
        .await
    }

    /// `POST /api/v3/queue/grab/{id}`: force-grabs a pending or delayed queue
    /// item.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn grab(&self, id: models::QueueItemId) -> Result<()> {
        self.client
            .route(Method::POST, "/api/v3/queue/grab/{id}")
            .segment(id)
            .not_found("Queue item", id)
            .send_empty()
            .await
    }

    /// `POST /api/v3/queue/grab/bulk`: force-grabs several queue items at once.
    pub async fn bulk_grab(&self, ids: Vec<models::QueueItemId>) -> Result<()> {
        self.client
            .route(Method::POST, "/api/v3/queue/grab/bulk")
            .json(&models::QueueBulkResource {
                ids: Some(ids),
                ..models::QueueBulkResource::default()
            })
            .send_empty()
            .await
    }
}

fn removal_query(request: Request<'_>, removal: QueueRemoval) -> Request<'_> {
    request
        .query("removeFromClient", removal.remove_from_client)
        .query("blocklist", removal.blocklist)
        .query("skipRedownload", removal.skip_redownload)
        .query_opt("changeCategory", removal.change_category)
}
