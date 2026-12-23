//! Root folders, the library locations movies are added under.

use super::Resources;
use crate::models;

/// Root folder operations, from
/// [`RadarrClient::root_folders`](super::RadarrClient::root_folders).
///
/// [`Resources`] supplies [`list`](Resources::list), [`get`](Resources::get),
/// [`create`](Resources::create) and [`delete`](Resources::delete). Radarr has no
/// in-place edit, so there is no `update`. A create needs only the `path`:
///
/// ```no_run
/// use radarr_core::models::RootFolderResource;
/// use radarr_core::{RadarrClient, Result};
///
/// async fn add(client: &RadarrClient) -> Result<()> {
///     let folder = RootFolderResource {
///         path: Some("/movies".to_owned()),
///         ..RootFolderResource::default()
///     };
///     client.root_folders().create(folder).await?;
///     Ok(())
/// }
/// ```
///
/// Nor can one be edited through the handle:
///
/// ```compile_fail,E0599
/// # use radarr_core::models::{RootFolderId, RootFolderResource};
/// # async fn f(client: radarr_core::RadarrClient, id: RootFolderId) -> radarr_core::Result<()> {
/// client.root_folders().update(id, RootFolderResource::default()).await?;
/// # Ok(())
/// # }
/// ```
///
/// A root folder id is a [`RootFolderId`](models::RootFolderId), not a raw
/// integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.root_folders().delete(3).await?;
/// # Ok(())
/// # }
/// ```
pub type RootFolders<'a> = Resources<'a, models::RootFolderResource>;
