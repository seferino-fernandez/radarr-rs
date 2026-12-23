//! Release profiles.

use super::Resources;
use crate::models;

/// Release profile operations, from
/// [`RadarrClient::release_profiles`](super::RadarrClient::release_profiles).
///
/// [`Resources`] supplies [`list`](Resources::list), [`get`](Resources::get),
/// [`create`](Resources::create), [`update`](Resources::update) and
/// [`delete`](Resources::delete).
///
/// A release profile id is a [`ReleaseProfileId`](models::ReleaseProfileId),
/// not a raw integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.release_profiles().delete(3).await?;
/// # Ok(())
/// # }
/// ```
pub type ReleaseProfiles<'a> = Resources<'a, models::ReleaseProfileResource>;
