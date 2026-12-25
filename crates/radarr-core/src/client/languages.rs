//! The language catalogue.

use reqwest::Method;

use super::handle::handle;
use crate::{Received, Result, models};

handle! {
    /// The language catalogue, from
    /// [`RadarrClient::languages`](super::RadarrClient::languages).
    ///
    /// Its only read takes no id, so it accepts no argument at all:
    ///
    /// ```compile_fail,E0061
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.languages().list(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Languages;
}

impl Languages<'_> {
    /// `GET /api/v3/language`: lists the languages whose ids appear in
    /// quality-profile, custom-format and movie-file JSON.
    pub async fn list(&self) -> Result<Vec<Received<models::LanguageResource>>> {
        self.client
            .route(Method::GET, "/api/v3/language")
            .receive_list()
            .await
    }
}
