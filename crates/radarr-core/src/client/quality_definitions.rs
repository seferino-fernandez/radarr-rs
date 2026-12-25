//! Quality definitions: the size limits Radarr applies per quality.

use reqwest::Method;

use super::handle::handle;
#[cfg(doc)]
use crate::Error;
use crate::{Received, Result, models};

handle! {
    /// Quality definition operations, from
    /// [`RadarrClient::quality_definitions`](super::RadarrClient::quality_definitions).
    ///
    /// Radarr seeds one definition per quality; they are read and edited,
    /// never created or deleted.
    ///
    /// A definition id is a
    /// [`QualityDefinitionId`](models::QualityDefinitionId), not a raw
    /// integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.quality_definitions().get(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct QualityDefinitions;
}

impl QualityDefinitions<'_> {
    /// `GET /api/v3/qualitydefinition`: lists every quality definition.
    pub async fn list(&self) -> Result<Vec<Received<models::QualityDefinitionResource>>> {
        self.client
            .route(Method::GET, "/api/v3/qualitydefinition")
            .receive_list()
            .await
    }

    /// `GET /api/v3/qualitydefinition/{id}`: returns one quality definition.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn get(
        &self,
        id: models::QualityDefinitionId,
    ) -> Result<Received<models::QualityDefinitionResource>> {
        self.client
            .route(Method::GET, "/api/v3/qualitydefinition/{id}")
            .segment(id)
            .not_found("Quality definition", id)
            .receive()
            .await
    }

    /// `GET /api/v3/qualitydefinition/limits`: returns the valid minimum and
    /// maximum definition sizes.
    pub async fn limits(&self) -> Result<Received<models::QualityDefinitionLimitsResource>> {
        self.client
            .route(Method::GET, "/api/v3/qualitydefinition/limits")
            .receive()
            .await
    }

    /// `PUT /api/v3/qualitydefinition/{id}`: replaces one quality definition
    /// and returns Radarr's updated copy.
    ///
    /// The body's own id is set to `id` before sending.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn update(
        &self,
        id: models::QualityDefinitionId,
        mut definition: models::QualityDefinitionResource,
    ) -> Result<Received<models::QualityDefinitionResource>> {
        definition.id = Some(id);
        self.client
            .route(Method::PUT, "/api/v3/qualitydefinition/{id}")
            .segment(id)
            .not_found("Quality definition", id)
            .json(&definition)
            .receive()
            .await
    }

    /// `PUT /api/v3/qualitydefinition/update`: replaces many quality
    /// definitions in one request, the shape the web UI saves.
    ///
    /// Radarr returns every quality definition after the update, not only the
    /// ones sent.
    pub async fn bulk_update(
        &self,
        definitions: Vec<models::QualityDefinitionResource>,
    ) -> Result<Vec<Received<models::QualityDefinitionResource>>> {
        self.client
            .route(Method::PUT, "/api/v3/qualitydefinition/update")
            .json(&definitions)
            .receive_list()
            .await
    }
}
