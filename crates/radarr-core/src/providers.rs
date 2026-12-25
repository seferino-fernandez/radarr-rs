//! Typed operations shared by Radarr's five provider kinds.
//!
//! [`RadarrClient::providers`] borrows the client for one [`ProviderKind`]:
//! [`Indexer`], [`DownloadClient`], [`ImportList`], [`Notification`] or
//! [`Metadata`]. The returned [`Providers`] lists, reads, creates, updates,
//! deletes and tests that kind's providers, each as the kind's existing
//! resource model. Kinds that are also a [`BulkProviderKind`] (indexers,
//! download clients and import lists) add bulk edit and bulk delete.
//!
//! Radarr returns `********` in place of a stored password or API key, and
//! keeps the stored value when an update sends that placeholder back.
//! [`Providers::create`] refuses it, because Radarr would save it as the
//! secret itself.
//!
//! # Examples
//!
//! ```no_run
//! use radarr_core::providers::Indexer;
//! use radarr_core::{RadarrClient, Result};
//!
//! async fn list(client: &RadarrClient) -> Result<()> {
//!     let indexers = client.providers::<Indexer>().list().await?;
//!     println!("{} indexers", indexers.len());
//!     Ok(())
//! }
//! ```

use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::marker::PhantomData;

use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;

#[cfg(doc)]
use crate::Error;
use crate::client::{ProviderTestAllResult, ProviderTestResult};
use crate::client::{fill_names, provider_test, reject_placeholder_secrets, require_id};
use crate::{RadarrClient, Received, Result, models};

mod sealed {
    /// Seals [`ProviderKind`](super::ProviderKind) and
    /// [`ProviderResource`](super::ProviderResource) to this crate.
    pub trait Sealed {}

    /// Builds a kind's bulk-delete body from the ids to delete.
    pub trait BulkIds<I> {
        /// The bulk resource carrying only `ids`.
        fn from_ids(ids: Vec<I>) -> Self;
    }
}

/// Shared typed access to a provider's unchanged wire resource.
///
/// This trait is sealed.
pub trait ProviderResource:
    sealed::Sealed + Serialize + DeserializeOwned + Clone + Debug + Send + Sync + 'static
{
    /// The kind's identifier type.
    type Id: Copy
        + Into<i32>
        + TryFrom<i32, Error = crate::Error>
        + Eq
        + std::hash::Hash
        + Serialize
        + DeserializeOwned
        + fmt::Display
        + Debug
        + Send
        + Sync
        + 'static;
    /// Returns the provider's database id.
    fn id(&self) -> Option<Self::Id>;
    /// Sets or clears the provider's database id.
    fn set_id(&mut self, id: Option<Self::Id>);
    /// Returns the provider's display name.
    fn name(&self) -> Option<&str>;
    /// Returns the configuration fields, empty when absent or null.
    fn fields(&self) -> &[models::Field];
    /// Returns the configuration fields for editing, when present.
    fn fields_mut(&mut self) -> Option<&mut Vec<models::Field>>;
    /// Returns the implementation type.
    fn implementation(&self) -> Option<&str>;
    /// Returns the settings contract.
    fn config_contract(&self) -> Option<&str>;
    /// Returns the unknown top-level wire keys preserved on round trips.
    fn extra(&self) -> &models::UnknownFields;
}

macro_rules! provider_resource {
    ($($resource:ty => $id:ty),+ $(,)?) => {$(
        impl sealed::Sealed for $resource {}

        impl ProviderResource for $resource {
            type Id = $id;

            fn id(&self) -> Option<$id> {
                self.id
            }

            fn set_id(&mut self, id: Option<$id>) {
                self.id = id;
            }

            fn name(&self) -> Option<&str> {
                self.name.as_deref()
            }

            fn fields(&self) -> &[models::Field] {
                self.fields.as_deref().unwrap_or_default()
            }

            fn fields_mut(&mut self) -> Option<&mut Vec<models::Field>> {
                self.fields.as_mut()
            }

            fn implementation(&self) -> Option<&str> {
                self.implementation.as_deref()
            }

            fn config_contract(&self) -> Option<&str> {
                self.config_contract.as_deref()
            }

            fn extra(&self) -> &models::UnknownFields {
                &self.extra
            }
        }
    )+};
}

provider_resource!(
    models::IndexerResource => models::IndexerId,
    models::DownloadClientResource => models::DownloadClientId,
    models::ImportListResource => models::ImportListId,
    models::NotificationResource => models::NotificationId,
    models::MetadataResource => models::MetadataId,
);

/// A supported provider endpoint and its resource type.
///
/// This trait is sealed.
pub trait ProviderKind: sealed::Sealed {
    /// The API path segment.
    const PATH: &'static str;
    /// The route, `/api/v3/` followed by [`PATH`](Self::PATH).
    const ROUTE: &'static str;
    /// The route of one provider, `{ROUTE}/{id}`.
    const ID_ROUTE: &'static str;
    /// The route listing implementation templates, `{ROUTE}/schema`.
    const SCHEMA_ROUTE: &'static str;
    /// The route testing one provider's settings, `{ROUTE}/test`.
    const TEST_ROUTE: &'static str;
    /// The route testing every provider, `{ROUTE}/testall`.
    const TEST_ALL_ROUTE: &'static str;
    /// The bulk edit and delete route, `{ROUTE}/bulk`.
    const BULK_ROUTE: &'static str;
    /// The lowercase noun used in [`Error::InvalidInput`] and
    /// [`Error::Refused`] messages.
    const NOUN: &'static str;
    /// The resource title used by [`Error::NotFound`].
    const TITLE: &'static str;
    /// The existing typed wire resource for this kind.
    type Resource: ProviderResource;
}

macro_rules! provider_kind {
    ($kind:ident, $path:literal, $noun:literal, $title:literal, $resource:ty) => {
        #[doc = concat!("The ", $noun, " provider kind, at `/api/v3/", $path, "`.")]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $kind {}

        impl sealed::Sealed for $kind {}

        impl ProviderKind for $kind {
            const PATH: &'static str = $path;
            const ROUTE: &'static str = concat!("/api/v3/", $path);
            const ID_ROUTE: &'static str = concat!("/api/v3/", $path, "/{id}");
            const SCHEMA_ROUTE: &'static str = concat!("/api/v3/", $path, "/schema");
            const TEST_ROUTE: &'static str = concat!("/api/v3/", $path, "/test");
            const TEST_ALL_ROUTE: &'static str = concat!("/api/v3/", $path, "/testall");
            const BULK_ROUTE: &'static str = concat!("/api/v3/", $path, "/bulk");
            const NOUN: &'static str = $noun;
            const TITLE: &'static str = $title;
            type Resource = $resource;
        }
    };
}

provider_kind!(
    Indexer,
    "indexer",
    "indexer",
    "Indexer",
    models::IndexerResource
);
provider_kind!(
    DownloadClient,
    "downloadclient",
    "download client",
    "Download client",
    models::DownloadClientResource
);
provider_kind!(
    ImportList,
    "importlist",
    "import list",
    "Import list",
    models::ImportListResource
);
provider_kind!(
    Notification,
    "notification",
    "notification",
    "Notification",
    models::NotificationResource
);
provider_kind!(
    Metadata,
    "metadata",
    "metadata consumer",
    "Metadata consumer",
    models::MetadataResource
);

/// Provider kinds that support bulk edit and bulk delete: [`Indexer`],
/// [`DownloadClient`] and [`ImportList`].
///
/// ```no_run
/// use radarr_core::models::{IndexerBulkResource, IndexerId, MetadataId, NotificationId};
/// use radarr_core::providers::*;
/// use radarr_core::{RadarrClient, Result};
///
/// async fn bulk(client: &RadarrClient) -> Result<()> {
///     let edit = IndexerBulkResource {
///         ids: Some(vec![IndexerId::try_from(1)?]),
///         priority: Some(10),
///         ..IndexerBulkResource::default()
///     };
///     client.providers::<Indexer>().bulk_edit(edit).await?;
///     client.providers::<Indexer>().bulk_delete(vec![IndexerId::try_from(1)?]).await?;
///     Ok(())
/// }
/// ```
///
/// Metadata consumers have no bulk edit:
///
/// ```compile_fail
/// use radarr_core::models::{IndexerBulkResource, IndexerId, MetadataId, NotificationId};
/// use radarr_core::providers::*;
/// use radarr_core::{RadarrClient, Result};
///
/// async fn bulk(client: &RadarrClient) -> Result<()> {
///     let edit = IndexerBulkResource {
///         ids: Some(vec![IndexerId::try_from(1)?]),
///         priority: Some(10),
///         ..IndexerBulkResource::default()
///     };
///     client.providers::<Metadata>().bulk_edit(edit).await?;
///     Ok(())
/// }
/// ```
///
/// Nor do notifications:
///
/// ```compile_fail
/// use radarr_core::models::{IndexerBulkResource, IndexerId, MetadataId, NotificationId};
/// use radarr_core::providers::*;
/// use radarr_core::{RadarrClient, Result};
///
/// async fn bulk(client: &RadarrClient) -> Result<()> {
///     let edit = IndexerBulkResource {
///         ids: Some(vec![IndexerId::try_from(1)?]),
///         priority: Some(10),
///         ..IndexerBulkResource::default()
///     };
///     client.providers::<Notification>().bulk_edit(edit).await?;
///     Ok(())
/// }
/// ```
///
/// Metadata consumers have no bulk delete:
///
/// ```compile_fail
/// use radarr_core::models::{IndexerBulkResource, IndexerId, MetadataId, NotificationId};
/// use radarr_core::providers::*;
/// use radarr_core::{RadarrClient, Result};
///
/// async fn bulk(client: &RadarrClient) -> Result<()> {
///     let edit = IndexerBulkResource {
///         ids: Some(vec![IndexerId::try_from(1)?]),
///         priority: Some(10),
///         ..IndexerBulkResource::default()
///     };
///     client.providers::<Metadata>().bulk_delete(vec![MetadataId::try_from(1)?]).await?;
///     Ok(())
/// }
/// ```
///
/// Nor do notifications:
///
/// ```compile_fail
/// use radarr_core::models::{IndexerBulkResource, IndexerId, MetadataId, NotificationId};
/// use radarr_core::providers::*;
/// use radarr_core::{RadarrClient, Result};
///
/// async fn bulk(client: &RadarrClient) -> Result<()> {
///     let edit = IndexerBulkResource {
///         ids: Some(vec![IndexerId::try_from(1)?]),
///         priority: Some(10),
///         ..IndexerBulkResource::default()
///     };
///     client.providers::<Notification>().bulk_delete(vec![NotificationId::try_from(1)?]).await?;
///     Ok(())
/// }
/// ```
pub trait BulkProviderKind: ProviderKind {
    /// The kind's bulk-edit model, sent as given by [`Providers::bulk_edit`].
    type BulkEdit: Serialize
        + DeserializeOwned
        + Clone
        + Debug
        + Send
        + Sync
        + 'static
        + sealed::BulkIds<ProviderId<Self>>;
}

macro_rules! bulk_provider_kind {
    ($($kind:ty => $bulk:ty),+ $(,)?) => {$(
        impl BulkProviderKind for $kind {
            type BulkEdit = $bulk;
        }

        impl sealed::BulkIds<ProviderId<$kind>> for $bulk {
            fn from_ids(ids: Vec<ProviderId<$kind>>) -> Self {
                Self {
                    ids: Some(ids),
                    ..Self::default()
                }
            }
        }
    )+};
}

bulk_provider_kind!(
    Indexer => models::IndexerBulkResource,
    DownloadClient => models::DownloadClientBulkResource,
    ImportList => models::ImportListBulkResource,
);

/// A borrowed client for one provider kind, from [`RadarrClient::providers`].
pub struct Providers<'a, K: ProviderKind> {
    client: &'a RadarrClient,
    kind: PhantomData<fn() -> K>,
}

impl<K: ProviderKind> Clone for Providers<'_, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: ProviderKind> Copy for Providers<'_, K> {}

impl<K: ProviderKind> Debug for Providers<'_, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Providers")
            .field("client", self.client)
            .field("kind", &K::PATH)
            .finish()
    }
}

impl<'a, K: ProviderKind> Providers<'a, K> {
    pub(crate) const fn new(client: &'a RadarrClient) -> Self {
        Self {
            client,
            kind: PhantomData,
        }
    }
}

/// Whether a provider save goes ahead when Radarr's connection test fails.
///
/// # Examples
///
/// ```
/// use radarr_core::providers::ForceSave;
///
/// assert!(!bool::from(ForceSave::No));
/// assert!(bool::from(ForceSave::Yes));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceSave {
    /// Rejects a provider whose connection test fails.
    No,
    /// Saves the provider even when its connection test fails.
    Yes,
}

impl From<ForceSave> for bool {
    fn from(force: ForceSave) -> Self {
        matches!(force, ForceSave::Yes)
    }
}

impl From<bool> for ForceSave {
    fn from(force: bool) -> Self {
        if force { Self::Yes } else { Self::No }
    }
}

/// The identifier type of provider kind `K`.
pub type ProviderId<K> = <<K as ProviderKind>::Resource as ProviderResource>::Id;

impl<K: ProviderKind> Providers<'_, K> {
    /// `GET /api/v3/{kind}`: Lists all configured providers.
    pub async fn list(&self) -> Result<Vec<Received<K::Resource>>> {
        self.client
            .route(Method::GET, K::ROUTE)
            .receive_list()
            .await
    }

    /// `GET /api/v3/{kind}/{id}`: Fetches one configured provider by its id.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn get(&self, id: ProviderId<K>) -> Result<Received<K::Resource>> {
        self.client
            .route(Method::GET, K::ID_ROUTE)
            .segment(id)
            .not_found(K::TITLE, id)
            .receive()
            .await
    }

    /// `GET /api/v3/{kind}/schema`: Lists provider implementation templates
    /// (one per available implementation).
    pub async fn schema(&self) -> Result<Vec<Received<K::Resource>>> {
        self.client
            .route(Method::GET, K::SCHEMA_ROUTE)
            .receive_list()
            .await
    }

    /// `DELETE /api/v3/{kind}/{id}`: Deletes a provider by id.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn delete(&self, id: ProviderId<K>) -> Result<()> {
        self.client
            .route(Method::DELETE, K::ID_ROUTE)
            .segment(id)
            .not_found(K::TITLE, id)
            .send_empty()
            .await
    }

    /// `POST /api/v3/{kind}`: Creates a provider and returns it with its
    /// server-assigned id.
    ///
    /// Any `resource` id is cleared so no id is sent. With [`ForceSave::Yes`],
    /// `forceSave=true` is sent so Radarr saves even when its connection test
    /// fails; otherwise the parameter is omitted.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Refused`] without sending a request when any field
    /// value is `********`, which Radarr would save as the secret itself; the
    /// message names each such field.
    ///
    /// Radarr's HTTP 400 validation-failure array arrives as [`Error::Api`]
    /// with the body.
    pub async fn create(
        &self,
        mut resource: K::Resource,
        force: ForceSave,
    ) -> Result<Received<K::Resource>> {
        reject_placeholder_secrets(K::NOUN, resource.fields())?;
        resource.set_id(None);
        self.client
            .route(Method::POST, K::ROUTE)
            .query_opt("forceSave", bool::from(force).then_some(true))
            .json(&resource)
            .receive()
            .await
    }

    /// `PUT /api/v3/{kind}/{id}`: Replaces a provider and returns the server's
    /// updated resource.
    ///
    /// The id is read from `resource`; an absent id is rejected before any
    /// request. With [`ForceSave::Yes`], `forceSave=true` is sent; otherwise
    /// the parameter is omitted.
    ///
    /// Field values are sent as given. Radarr keeps the stored secret of a
    /// field holding `********`, so a fetched provider can be edited and
    /// resubmitted.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] without sending a request when the
    /// resource has no required `id`, and [`Error::NotFound`] when Radarr
    /// answers HTTP 404 for it.
    ///
    /// Radarr's HTTP 400 validation-failure array arrives as [`Error::Api`]
    /// with the body.
    pub async fn update(
        &self,
        resource: K::Resource,
        force: ForceSave,
    ) -> Result<Received<K::Resource>> {
        let id = require_id(resource.id(), K::NOUN)?;
        self.client
            .route(Method::PUT, K::ID_ROUTE)
            .segment(id)
            .not_found(K::TITLE, id)
            .query_opt("forceSave", bool::from(force).then_some(true))
            .json(&resource)
            .receive()
            .await
    }

    /// `POST /api/v3/{kind}/test`: Tests an existing provider's configuration
    /// by id.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id, before anything is
    /// tested, and [`Error::Api`] when Radarr answers HTTP 400 without a list
    /// of validation failures. With one, the result says the provider is not
    /// valid.
    pub async fn test(&self, id: ProviderId<K>) -> Result<ProviderTestResult> {
        let resource = self.get(id).await?;
        provider_test::test(self.client, K::TEST_ROUTE, &resource).await
    }

    /// `POST /api/v3/{kind}/testall`: Tests every configured provider.
    ///
    /// The server's `testall` response omits provider names, so a blank
    /// `name` is filled in from the provider list; [`Received::json`] keeps
    /// what Radarr sent, without it. When that list cannot be read, the
    /// results are returned with their names blank.
    pub async fn test_all(&self) -> Result<Vec<Received<ProviderTestAllResult<ProviderId<K>>>>> {
        let mut results = provider_test::test_all(self.client, K::TEST_ALL_ROUTE).await?;
        if results.iter().any(|r| r.name.is_empty())
            && let Ok(providers) = self.list().await
        {
            let names: HashMap<ProviderId<K>, String> = providers
                .into_iter()
                .filter_map(|p| Some((p.id()?, p.name()?.to_owned())))
                .collect();
            fill_names(&mut results, &names);
        }
        Ok(results)
    }
}

impl<K: BulkProviderKind> Providers<'_, K> {
    /// `PUT /api/v3/{kind}/bulk`: Applies the same edits to many providers and
    /// returns them.
    ///
    /// The body is sent as given: `ids` selects the providers, and `tags` with
    /// `apply_tags` and the other set fields are applied to each.
    pub async fn bulk_edit(&self, edit: K::BulkEdit) -> Result<Vec<Received<K::Resource>>> {
        self.client
            .route(Method::PUT, K::BULK_ROUTE)
            .json(&edit)
            .receive_list()
            .await
    }

    /// `DELETE /api/v3/{kind}/bulk`: Deletes many providers by id.
    pub async fn bulk_delete(&self, ids: Vec<ProviderId<K>>) -> Result<()> {
        let body = <K::BulkEdit as sealed::BulkIds<ProviderId<K>>>::from_ids(ids);
        self.client
            .route(Method::DELETE, K::BULK_ROUTE)
            .json(&body)
            .send_empty()
            .await
    }
}
