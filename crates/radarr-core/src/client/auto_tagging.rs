//! Auto-tagging rules, with the specification template catalog.

use reqwest::Method;

use super::Resources;
use crate::{Received, Result, models};

/// Auto-tagging rule operations, from
/// [`RadarrClient::auto_tagging`](super::RadarrClient::auto_tagging).
///
/// [`Resources`] supplies [`list`](Resources::list), [`get`](Resources::get),
/// [`create`](Resources::create), [`update`](Resources::update) and
/// [`delete`](Resources::delete);
/// this handle adds [`schema`](Resources::schema).
///
/// A rule id is an [`AutoTaggingId`](models::AutoTaggingId), not a raw integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.auto_tagging().delete(3).await?;
/// # Ok(())
/// # }
/// ```
pub type AutoTagging<'a> = Resources<'a, models::AutoTaggingResource>;

impl AutoTagging<'_> {
    /// `GET /api/v3/autotagging/schema`: returns the catalog of auto-tagging
    /// specification templates.
    ///
    /// Fields this crate doesn't type are kept in each template's and each
    /// field's `extra`.
    pub async fn schema(&self) -> Result<Vec<Received<models::AutoTaggingSpecificationSchema>>> {
        self.client
            .route(Method::GET, "/api/v3/autotagging/schema")
            .receive_list()
            .await
    }
}
