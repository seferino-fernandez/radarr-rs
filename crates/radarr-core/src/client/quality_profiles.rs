//! Quality profiles, with the blank template to author one from.

use reqwest::Method;

use super::Resources;
use crate::{Received, Result, models};

/// Quality profile operations, from
/// [`RadarrClient::quality_profiles`](super::RadarrClient::quality_profiles).
///
/// [`Resources`] supplies [`list`](Resources::list), [`get`](Resources::get),
/// [`create`](Resources::create), [`update`](Resources::update) and
/// [`delete`](Resources::delete);
/// this handle adds [`schema`](Resources::schema).
///
/// A profile id is a [`QualityProfileId`](models::QualityProfileId), not a
/// raw integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.quality_profiles().get(3).await?;
/// # Ok(())
/// # }
/// ```
pub type QualityProfiles<'a> = Resources<'a, models::QualityProfileResource>;

impl QualityProfiles<'_> {
    /// `GET /api/v3/qualityprofile/schema`: returns a blank quality-profile
    /// template to author from.
    pub async fn schema(&self) -> Result<Received<models::QualityProfileResource>> {
        self.client
            .route(Method::GET, "/api/v3/qualityprofile/schema")
            .receive()
            .await
    }
}
