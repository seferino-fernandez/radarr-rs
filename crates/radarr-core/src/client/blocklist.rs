//! Blocklisted releases.

use reqwest::Method;

use super::handle::handle;
use super::{Paging, paged};
#[cfg(doc)]
use crate::Error;
use crate::{Received, Result, models};

handle! {
    /// Blocklist operations, from
    /// [`RadarrClient::blocklist`](super::RadarrClient::blocklist).
    ///
    /// A blocklist entry id is a [`BlocklistId`](models::BlocklistId), not a
    /// raw integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.blocklist().delete(9).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Blocklist;
}

/// Filters for [`Blocklist::list`].
#[derive(Clone, Debug, Default)]
pub struct BlocklistQuery {
    /// Repeated `movieIds` values.
    pub movie_ids: Vec<models::MovieId>,
    /// Repeated `protocols` values.
    pub protocols: Vec<models::DownloadProtocol>,
}

/// Only the field needed to collect ids for a blocklist bulk delete.
#[derive(serde::Deserialize)]
struct BlocklistEntryId {
    #[serde(
        default,
        deserialize_with = "crate::models::id::deserialize_optional_id"
    )]
    id: Option<models::BlocklistId>,
}

impl Blocklist<'_> {
    /// `GET /api/v3/blocklist`: returns one page of blocklisted releases.
    pub async fn list(
        &self,
        paging: Paging,
        query: BlocklistQuery,
    ) -> Result<Received<models::Page<models::BlocklistResource>>> {
        paged(self.client.route(Method::GET, "/api/v3/blocklist"), paging)
            .query_each("movieIds", query.movie_ids)
            .query_each("protocols", query.protocols)
            .receive()
            .await
    }

    /// `GET /api/v3/blocklist/movie`: lists the blocklisted releases for one movie.
    pub async fn for_movie(
        &self,
        movie_id: models::MovieId,
    ) -> Result<Vec<Received<models::BlocklistResource>>> {
        self.client
            .route(Method::GET, "/api/v3/blocklist/movie")
            .query("movieId", movie_id)
            .receive_list()
            .await
    }

    /// `DELETE /api/v3/blocklist/{id}`: removes one blocklist entry.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn delete(&self, id: models::BlocklistId) -> Result<()> {
        self.client
            .route(Method::DELETE, "/api/v3/blocklist/{id}")
            .segment(id)
            .not_found("Blocklist item", id)
            .send_empty()
            .await
    }

    /// Clears the entire blocklist and returns the number of entries cleared.
    ///
    /// The bulk endpoint deletes by id, so this pages through every entry
    /// with `GET /api/v3/blocklist`, collects the ids, and removes them in one
    /// `DELETE /api/v3/blocklist/bulk`. When a page read fails, nothing is
    /// deleted. An entry added after its page was read is not cleared.
    pub async fn clear(&self) -> Result<usize> {
        /// Page size used while collecting blocklist ids to clear.
        const PAGE_SIZE: u32 = 250;
        let mut ids: Vec<models::BlocklistId> = Vec::new();
        let mut page = 1;
        loop {
            let resource = paged(
                self.client.route(Method::GET, "/api/v3/blocklist"),
                Paging {
                    page: Some(page),
                    page_size: Some(PAGE_SIZE),
                    ..Paging::default()
                },
            )
            .send::<models::Page<BlocklistEntryId>>()
            .await?;
            let records = resource.records;
            let fetched = records.len();
            ids.extend(records.into_iter().filter_map(|r| r.id));
            let total = usize::try_from(resource.total_records.unwrap_or(0)).unwrap_or(0);
            // The short-page check comes first so a missing `total_records`
            // cannot end the loop early.
            if fetched < usize::try_from(PAGE_SIZE).unwrap_or(usize::MAX)
                || (total > 0 && ids.len() >= total)
            {
                break;
            }
            page = page.saturating_add(1);
        }
        if ids.is_empty() {
            return Ok(0);
        }
        let count = ids.len();
        self.client
            .route(Method::DELETE, "/api/v3/blocklist/bulk")
            .json(&models::BlocklistBulkResource {
                ids: Some(ids),
                ..models::BlocklistBulkResource::default()
            })
            .send_empty()
            .await?;
        Ok(count)
    }
}
