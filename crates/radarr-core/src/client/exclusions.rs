//! Import-list exclusions, with the paged read and bulk writes.

use reqwest::Method;

use super::{Paging, Resources, paged};
use crate::{Received, Result, models};

/// Import-list exclusion operations, from
/// [`RadarrClient::exclusions`](super::RadarrClient::exclusions).
///
/// [`Resources`] supplies [`list`](Resources::list), [`get`](Resources::get),
/// [`create`](Resources::create), [`update`](Resources::update) and
/// [`delete`](Resources::delete);
/// this handle adds [`page`](Resources::page),
/// [`bulk_create`](Resources::bulk_create) and
/// [`bulk_delete`](Resources::bulk_delete). Radarr has no bulk edit for
/// exclusions.
///
/// An exclusion id is an
/// [`ImportListExclusionId`](models::ImportListExclusionId), not a raw
/// integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.exclusions().delete(3).await?;
/// # Ok(())
/// # }
/// ```
pub type Exclusions<'a> = Resources<'a, models::ImportListExclusionResource>;

impl Exclusions<'_> {
    /// `GET /api/v3/exclusions/paged`: returns one page of exclusions.
    pub async fn page(
        &self,
        paging: Paging,
    ) -> Result<Received<models::Page<models::ImportListExclusionResource>>> {
        paged(
            self.client.route(Method::GET, "/api/v3/exclusions/paged"),
            paging,
        )
        .receive()
        .await
    }

    /// `POST /api/v3/exclusions/bulk`: adds many exclusions in one call.
    ///
    /// Radarr returns the exclusions it stored.
    pub async fn bulk_create(
        &self,
        exclusions: Vec<models::ImportListExclusionResource>,
    ) -> Result<Vec<Received<models::ImportListExclusionResource>>> {
        self.client
            .route(Method::POST, "/api/v3/exclusions/bulk")
            .json(&exclusions)
            .receive_list()
            .await
    }

    /// `DELETE /api/v3/exclusions/bulk`: deletes many exclusions.
    pub async fn bulk_delete(&self, ids: Vec<models::ImportListExclusionId>) -> Result<()> {
        self.client
            .route(Method::DELETE, "/api/v3/exclusions/bulk")
            .json(&models::ImportListExclusionBulkResource {
                ids: Some(ids),
                ..Default::default()
            })
            .send_empty()
            .await
    }
}
