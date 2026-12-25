//! Delay profiles, with their priority reordering.

use reqwest::Method;

use super::Resources;
#[cfg(doc)]
use crate::Error;
use crate::{Received, Result, models};

/// Delay profile operations, from
/// [`RadarrClient::delay_profiles`](super::RadarrClient::delay_profiles).
///
/// [`Resources`] supplies [`list`](Resources::list) (in priority order),
/// [`get`](Resources::get), [`create`](Resources::create),
/// [`update`](Resources::update) and [`delete`](Resources::delete); this
/// handle adds [`reorder`](Resources::reorder).
///
/// A delay profile id is a [`DelayProfileId`](models::DelayProfileId), not a
/// raw integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.delay_profiles().get(3).await?;
/// # Ok(())
/// # }
/// ```
pub type DelayProfiles<'a> = Resources<'a, models::DelayProfileResource>;

impl DelayProfiles<'_> {
    /// `PUT /api/v3/delayprofile/reorder/{id}`: moves delay profile `id` in
    /// the priority order, directly after `after`, or to the top when `after`
    /// is `None`.
    ///
    /// Returns the full reordered list the server sends back.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn reorder(
        &self,
        id: models::DelayProfileId,
        after: Option<models::DelayProfileId>,
    ) -> Result<Vec<Received<models::DelayProfileResource>>> {
        self.client
            .route(Method::PUT, "/api/v3/delayprofile/reorder/{id}")
            .segment(id)
            .not_found("Delay profile", id)
            .query_opt("after", after)
            .receive_list()
            .await
    }
}
