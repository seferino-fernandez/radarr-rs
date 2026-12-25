//! Tags, with the reads that report which resources use each tag.

use reqwest::Method;

use super::Resources;
#[cfg(doc)]
use crate::Error;
use crate::{Result, models};

/// Tag operations, from [`RadarrClient::tags`](super::RadarrClient::tags).
///
/// [`Resources`] supplies [`list`](Resources::list), [`get`](Resources::get),
/// [`create`](Resources::create), [`update`](Resources::update) and
/// [`delete`](Resources::delete);
/// this handle adds [`details`](Resources::details) and
/// [`detail`](Resources::detail).
///
/// A tag id is a [`TagId`](models::TagId), not a raw integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.tags().get(3).await?;
/// # Ok(())
/// # }
/// ```
pub type Tags<'a> = Resources<'a, models::TagResource>;

impl Tags<'_> {
    /// `GET /api/v3/tag/detail`: lists every tag with the resources that
    /// reference it.
    pub async fn details(&self) -> Result<Vec<models::TagDetailsResource>> {
        self.client
            .route(Method::GET, "/api/v3/tag/detail")
            .send()
            .await
    }

    /// `GET /api/v3/tag/detail/{id}`: returns one tag with the resources that
    /// reference it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn detail(&self, id: models::TagId) -> Result<models::TagDetailsResource> {
        self.client
            .route(Method::GET, "/api/v3/tag/detail/{id}")
            .segment(id)
            .not_found("Tag", id)
            .send()
            .await
    }
}
