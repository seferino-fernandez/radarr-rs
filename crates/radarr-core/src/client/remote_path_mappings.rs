//! Remote path mappings between download-client and Radarr paths.

use super::Resources;
use crate::models;

/// Remote path mapping operations, from
/// [`RadarrClient::remote_path_mappings`](super::RadarrClient::remote_path_mappings).
///
/// [`Resources`] supplies [`list`](Resources::list), [`get`](Resources::get),
/// [`create`](Resources::create), [`update`](Resources::update) and
/// [`delete`](Resources::delete).
///
/// A mapping id is a [`RemotePathMappingId`](models::RemotePathMappingId),
/// not a raw integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.remote_path_mappings().get(3).await?;
/// # Ok(())
/// # }
/// ```
pub type RemotePathMappings<'a> = Resources<'a, models::RemotePathMappingResource>;
