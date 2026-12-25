//! The indexer-flag catalogue.

use reqwest::Method;

use super::handle::handle;
use crate::{Received, Result, models};

handle! {
    /// The indexer-flag catalogue, from
    /// [`RadarrClient::indexer_flags`](super::RadarrClient::indexer_flags).
    ///
    /// Its only read takes no id, so it accepts no argument at all:
    ///
    /// ```compile_fail,E0061
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.indexer_flags().list(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct IndexerFlags;
}

impl IndexerFlags<'_> {
    /// `GET /api/v3/indexerflag`: lists the indexer flags, whose ids are the
    /// bit values summed into `indexerFlags`.
    pub async fn list(&self) -> Result<Vec<Received<models::IndexerFlagResource>>> {
        self.client
            .route(Method::GET, "/api/v3/indexerflag")
            .receive_list()
            .await
    }
}
