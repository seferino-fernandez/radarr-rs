//! Grab, import and delete history.

use reqwest::Method;

use super::handle::handle;
use super::{Paging, paged};
use crate::{Error, Received, Result, models};

handle! {
    /// History operations, from
    /// [`RadarrClient::history`](super::RadarrClient::history).
    ///
    /// A history record id is a [`HistoryId`](models::HistoryId), not a raw
    /// integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.history().retry(5).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct History;
}

/// Filters for [`History::list`]; no implicit values are sent.
#[derive(Clone, Debug, Default)]
pub struct HistoryQuery {
    /// Repeated `movieIds` values.
    pub movie_ids: Vec<models::MovieId>,
    /// `includeMovie` option.
    pub include_movie: Option<bool>,
    /// Repeated `eventType` integer codes, resolved through
    /// [`code`](models::MovieHistoryEventType::code).
    pub event_types: Vec<models::MovieHistoryEventType>,
    /// `downloadId` filter.
    pub download_id: Option<String>,
    /// Repeated `languages` ids.
    pub languages: Vec<i32>,
    /// Repeated `quality` ids.
    pub quality: Vec<i32>,
}

/// Filters for [`History::for_movie`]; no implicit values are sent.
#[derive(Clone, Debug, Default)]
pub struct MovieHistoryQuery {
    /// `eventType` filter.
    pub event_type: Option<models::MovieHistoryEventType>,
    /// `includeMovie` option.
    pub include_movie: Option<bool>,
}

impl History<'_> {
    /// `GET /api/v3/history`: returns one page of grab, import and delete
    /// history matching `query`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any request when an event type
    /// has no code.
    pub async fn list(
        &self,
        paging: Paging,
        query: HistoryQuery,
    ) -> Result<Received<models::Page<models::HistoryResource>>> {
        let event_codes = query
            .event_types
            .iter()
            .map(|event| {
                event.code().ok_or_else(|| Error::InvalidInput {
                    field: "event_types",
                    message: format!("history event type {event} has no integer code"),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        paged(self.client.route(Method::GET, "/api/v3/history"), paging)
            .query_opt("includeMovie", query.include_movie)
            .query_each("movieIds", query.movie_ids)
            .query_each("eventType", event_codes)
            .query_opt("downloadId", query.download_id)
            .query_each("languages", query.languages)
            .query_each("quality", query.quality)
            .receive()
            .await
    }

    /// `GET /api/v3/history/movie`: lists the history of one movie.
    pub async fn for_movie(
        &self,
        movie_id: models::MovieId,
        query: MovieHistoryQuery,
    ) -> Result<Vec<Received<models::HistoryResource>>> {
        self.client
            .route(Method::GET, "/api/v3/history/movie")
            .query("movieId", movie_id)
            .query_opt("eventType", query.event_type)
            .query_opt("includeMovie", query.include_movie)
            .receive_list()
            .await
    }

    /// `POST /api/v3/history/failed/{id}`: marks a grab failed so Radarr
    /// searches for an alternative.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn retry(&self, id: models::HistoryId) -> Result<()> {
        self.client
            .route(Method::POST, "/api/v3/history/failed/{id}")
            .segment(id)
            .not_found("History item", id)
            .send_empty()
            .await
    }
}
