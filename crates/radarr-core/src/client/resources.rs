//! Serves every plain CRUD resource through one generic handle.
//!
//! [`Resources`] writes [`list`](Resources::list), [`get`](Resources::get),
//! [`create`](Resources::create), [`update`](Resources::update) and
//! [`delete`](Resources::delete) once for any [`Resource`]; `update` needs an [`UpdatableResource`], since
//! Radarr cannot edit every resource in place (root folders are only added
//! and removed). Reads and writes only some resources have, such as
//! [`Tags::details`](super::Tags::details), live in inherent impls on the
//! concrete handle.

use std::fmt;
use std::marker::PhantomData;

use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::RadarrClient;
#[cfg(doc)]
use crate::Error;
use crate::{Received, Result, models};

mod sealed {
    /// Seals [`Resource`](super::Resource) to this crate.
    pub trait Sealed {}
}

/// A resource served by the generic [`Resources`] handle.
///
/// The trait is sealed. Its implementors are
/// [`TagResource`](models::TagResource),
/// [`AutoTaggingResource`](models::AutoTaggingResource),
/// [`QualityProfileResource`](models::QualityProfileResource),
/// [`CustomFormatResource`](models::CustomFormatResource),
/// [`DelayProfileResource`](models::DelayProfileResource),
/// [`ReleaseProfileResource`](models::ReleaseProfileResource),
/// [`RootFolderResource`](models::RootFolderResource),
/// [`RemotePathMappingResource`](models::RemotePathMappingResource) and
/// [`ImportListExclusionResource`](models::ImportListExclusionResource).
pub trait Resource: sealed::Sealed + Serialize + DeserializeOwned + Send + Sync + 'static {
    /// Typed identifier of a persisted resource.
    type Id: Copy + fmt::Display + Send + Sync + 'static;

    /// The collection route, such as `/api/v3/tag`.
    const ROUTE: &'static str;

    /// The route of one resource, such as `/api/v3/tag/{id}`.
    const ID_ROUTE: &'static str;

    /// The resource title named by [`Error::NotFound`](crate::Error::NotFound).
    const TITLE: &'static str;
}

/// A [`Resource`] Radarr replaces in place with `PUT {ROUTE}/{id}`.
///
/// Every [`Resource`] but [`RootFolderResource`](models::RootFolderResource)
/// implements it.
pub trait UpdatableResource: Resource {
    /// Points the resource at `id`, so an update's body names the row its
    /// route targets.
    fn set_id(&mut self, id: Self::Id);
}

macro_rules! resource {
    ($resource:ty, $id:ty, $route:literal, $title:literal) => {
        resource!($resource, $id, $route, $title, no_update);

        impl UpdatableResource for $resource {
            fn set_id(&mut self, id: $id) {
                self.id = Some(id);
            }
        }
    };
    ($resource:ty, $id:ty, $route:literal, $title:literal, no_update) => {
        impl sealed::Sealed for $resource {}

        impl Resource for $resource {
            type Id = $id;
            const ROUTE: &'static str = $route;
            const ID_ROUTE: &'static str = concat!($route, "/{id}");
            const TITLE: &'static str = $title;
        }
    };
}

resource!(models::TagResource, models::TagId, "/api/v3/tag", "Tag");
resource!(
    models::AutoTaggingResource,
    models::AutoTaggingId,
    "/api/v3/autotagging",
    "Auto-tagging rule"
);
resource!(
    models::QualityProfileResource,
    models::QualityProfileId,
    "/api/v3/qualityprofile",
    "Quality profile"
);
resource!(
    models::CustomFormatResource,
    models::CustomFormatId,
    "/api/v3/customformat",
    "Custom format"
);
resource!(
    models::DelayProfileResource,
    models::DelayProfileId,
    "/api/v3/delayprofile",
    "Delay profile"
);
resource!(
    models::ReleaseProfileResource,
    models::ReleaseProfileId,
    "/api/v3/releaseprofile",
    "Release profile"
);
resource!(
    models::RootFolderResource,
    models::RootFolderId,
    "/api/v3/rootfolder",
    "Root folder",
    no_update
);
resource!(
    models::RemotePathMappingResource,
    models::RemotePathMappingId,
    "/api/v3/remotepathmapping",
    "Remote path mapping"
);
resource!(
    models::ImportListExclusionResource,
    models::ImportListExclusionId,
    "/api/v3/exclusions",
    "Exclusion"
);

/// Reads and persistence operations for resource `R`, from
/// [`RadarrClient::resources`] or a named accessor such as
/// [`RadarrClient::tags`].
pub struct Resources<'a, R> {
    pub(super) client: &'a RadarrClient,
    resource: PhantomData<fn() -> R>,
}

impl<R> Clone for Resources<'_, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Resources<'_, R> {}

impl<R> fmt::Debug for Resources<'_, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resources")
            .field("resource", &std::any::type_name::<R>())
            .field("client", self.client)
            .finish()
    }
}

impl<'a, R> Resources<'a, R> {
    pub(crate) const fn new(client: &'a RadarrClient) -> Self {
        Self {
            client,
            resource: PhantomData,
        }
    }
}

impl<R: Resource> Resources<'_, R> {
    /// `GET {ROUTE}`: lists every persisted resource.
    pub async fn list(&self) -> Result<Vec<Received<R>>> {
        self.client
            .route(Method::GET, R::ROUTE)
            .receive_list()
            .await
    }

    /// `GET {ROUTE}/{id}`: returns one persisted resource.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn get(&self, id: R::Id) -> Result<Received<R>> {
        self.client
            .route(Method::GET, R::ID_ROUTE)
            .segment(id)
            .not_found(R::TITLE, id)
            .receive()
            .await
    }

    /// `POST {ROUTE}`: creates a resource and returns it with its
    /// server-assigned id.
    ///
    /// The body should carry no id; it is sent as given.
    pub async fn create(&self, resource: R) -> Result<Received<R>> {
        self.client
            .route(Method::POST, R::ROUTE)
            .json(&resource)
            .receive()
            .await
    }

    /// `DELETE {ROUTE}/{id}`: deletes one resource.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn delete(&self, id: R::Id) -> Result<()> {
        self.client
            .route(Method::DELETE, R::ID_ROUTE)
            .segment(id)
            .not_found(R::TITLE, id)
            .send_empty()
            .await
    }
}

impl<R: UpdatableResource> Resources<'_, R> {
    /// `PUT {ROUTE}/{id}`: replaces the resource `id` and returns Radarr's
    /// updated copy.
    ///
    /// The body's own id is set to `id` before sending.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn update(&self, id: R::Id, mut resource: R) -> Result<Received<R>> {
        resource.set_id(id);
        self.client
            .route(Method::PUT, R::ID_ROUTE)
            .segment(id)
            .not_found(R::TITLE, id)
            .json(&resource)
            .receive()
            .await
    }
}
