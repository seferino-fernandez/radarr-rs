//! Movie collections.

use reqwest::Method;

use super::handle::handle;
#[cfg(doc)]
use crate::Error;
use crate::{Received, Result, models};

handle! {
    /// Collection operations, from
    /// [`RadarrClient::collections`](super::RadarrClient::collections).
    ///
    /// A collection id is a [`CollectionId`](models::CollectionId), not a raw
    /// integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.collections().get(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Collections;
}

impl Collections<'_> {
    /// `GET /api/v3/collection`: lists all collections, or only the one
    /// TMDB knows by `tmdb_id`.
    pub async fn list(
        &self,
        tmdb_id: Option<models::TmdbId>,
    ) -> Result<Vec<Received<models::CollectionResource>>> {
        self.client
            .route(Method::GET, "/api/v3/collection")
            .query_opt("tmdbId", tmdb_id)
            .receive_list()
            .await
    }

    /// `GET /api/v3/collection/{id}`: returns one collection.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn get(
        &self,
        id: models::CollectionId,
    ) -> Result<Received<models::CollectionResource>> {
        self.client
            .route(Method::GET, "/api/v3/collection/{id}")
            .segment(id)
            .not_found("Collection", id)
            .receive()
            .await
    }

    /// `PUT /api/v3/collection/{id}`: replaces one collection.
    ///
    /// The body's own id is set to `id` before sending.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn update(
        &self,
        id: models::CollectionId,
        mut collection: models::CollectionResource,
    ) -> Result<Received<models::CollectionResource>> {
        collection.id = Some(id);
        self.client
            .route(Method::PUT, "/api/v3/collection/{id}")
            .segment(id)
            .not_found("Collection", id)
            .json(&collection)
            .receive()
            .await
    }

    /// `PUT /api/v3/collection`: applies monitor and quality settings to many
    /// collections at once.
    ///
    /// Radarr returns the updated collections.
    pub async fn bulk_edit(
        &self,
        update: models::CollectionUpdateResource,
    ) -> Result<Vec<Received<models::CollectionResource>>> {
        self.client
            .route(Method::PUT, "/api/v3/collection")
            .json(&update)
            .receive_list()
            .await
    }
}
