//! Live indexer search and release grabs.

use reqwest::Method;

use super::handle::handle;
use crate::{Received, Result, models};

handle! {
    /// Release search and grab, from
    /// [`RadarrClient::releases`](super::RadarrClient::releases).
    ///
    /// A movie id is a [`MovieId`](models::MovieId), not a raw integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.releases().search(7).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Releases;
}

impl Releases<'_> {
    /// `GET /api/v3/release?movieId=`: runs a live indexer search for one
    /// movie.
    ///
    /// Slow and potentially large: the results come from external indexers.
    pub async fn search(
        &self,
        movie_id: models::MovieId,
    ) -> Result<Vec<Received<models::ReleaseResource>>> {
        self.client
            .route(Method::GET, "/api/v3/release")
            .query("movieId", movie_id)
            .receive_list()
            .await
    }

    /// `POST /api/v3/release`: grabs the release a [`search`](Self::search)
    /// row identifies by `guid` and `indexer_id`.
    ///
    /// Radarr echoes the posted resource back, so only `guid` and
    /// `indexer_id` are meaningful in the result.
    pub async fn grab(
        &self,
        guid: String,
        indexer_id: models::IndexerId,
    ) -> Result<Received<models::ReleaseResource>> {
        let release = models::ReleaseResource {
            guid: Some(guid),
            indexer_id: Some(indexer_id),
            ..models::ReleaseResource::default()
        };
        self.client
            .route(Method::POST, "/api/v3/release")
            .json(&release)
            .receive()
            .await
    }
}
