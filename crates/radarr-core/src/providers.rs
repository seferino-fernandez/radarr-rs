//! Typed operations shared by Radarr's five provider kinds.
//!
//! [`RadarrClient::providers`] borrows the client for one [`ProviderKind`]:
//! [`Indexer`], [`DownloadClient`], [`ImportList`], [`Notification`] or
//! [`Metadata`]. The returned [`Providers`] lists, reads, creates, updates,
//! deletes and tests that kind's providers, each as the kind's existing
//! resource model. Kinds that are also a [`BulkProviderKind`] (indexers,
//! download clients and import lists) add bulk edit and bulk delete.
//!
//! Typed [`Providers::create`] and [`Providers::update`] are guarded against
//! the redaction mask: a create refuses a masked field, and an update refuses
//! a masked secret kept while its destination settings change. Bulk edits
//! through [`Providers::bulk_edit`] and raw writes through
//! [`RadarrClient::request`] are deliberately unguarded and sent as given.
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
use crate::client::{fill_names, provider_test, reject_masked_fields, require_id};
use crate::redact::{
    provider_has_masked_field, refuse_case_variant_provider_keys, refuse_exact_extra_provider_keys,
    refuse_masked_provider_secret_with_changed_settings,
};
use crate::{RadarrClient, Result, models};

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
///
/// Reads return secrets raw; callers redact at the display boundary with
/// [`Redacted`](crate::Redacted).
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
    ///
    /// Secrets are returned raw; callers redact at the display boundary.
    pub async fn list(&self) -> Result<Vec<K::Resource>> {
        self.client.route(Method::GET, K::ROUTE).send().await
    }

    /// `GET /api/v3/{kind}/{id}`: Fetches one configured provider by its id.
    pub async fn get(&self, id: ProviderId<K>) -> Result<K::Resource> {
        self.client
            .route(Method::GET, K::ID_ROUTE)
            .segment(id)
            .not_found(K::TITLE, id)
            .send()
            .await
    }

    /// `GET /api/v3/{kind}/schema`: Lists provider implementation templates
    /// (one per available implementation).
    pub async fn schema(&self) -> Result<Vec<K::Resource>> {
        self.client.route(Method::GET, K::SCHEMA_ROUTE).send().await
    }

    /// `DELETE /api/v3/{kind}/{id}`: Deletes a provider by id.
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
    /// A field whose value is [`crate::REDACTION_MASK`] is rejected: a create
    /// has no stored secret for Radarr to restore, so the real secret must be
    /// copied in first.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Refused`] without sending a request when any field
    /// value is the redaction mask; the message names each such field.
    ///
    /// Radarr's HTTP 400 validation-failure array arrives as [`Error::Api`]
    /// with the body, its secrets masked.
    pub async fn create(&self, mut resource: K::Resource, force: ForceSave) -> Result<K::Resource> {
        reject_masked_fields(K::NOUN, Some(resource.fields()))?;
        resource.set_id(None);
        self.client
            .route(Method::POST, K::ROUTE)
            .query_opt("forceSave", bool::from(force).then_some(true))
            .json(&resource)
            .send()
            .await
    }

    /// `PUT /api/v3/{kind}/{id}`: Replaces a provider and returns the server's
    /// updated resource.
    ///
    /// The id is read from `resource`; an absent id is rejected before any
    /// request. With [`ForceSave::Yes`], `forceSave=true` is sent; otherwise
    /// the parameter is omitted.
    ///
    /// Field values are sent as given. A secret field holding
    /// [`crate::REDACTION_MASK`] is sent as the mask, and Radarr keeps the
    /// stored secret for it, so a fetched and redacted provider can be edited
    /// and resubmitted.
    ///
    /// When a field holds the mask, the stored provider is fetched first.
    /// A masked field the stored provider marks `password` or `apiKey` keeps
    /// its secret, and the update is then refused unless `implementation`,
    /// `configContract` and every other `fields[]` value match the stored
    /// ones, so a stored secret is never sent to a changed destination.
    /// Top-level settings such as `name`, `enable`, `priority` and `tags` may
    /// change alongside a masked secret.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] without sending a request when the
    /// resource has no required `id`.
    ///
    /// Returns [`Error::Refused`], before any request, when the resource's
    /// `extra` holds `id`, `fields`, `implementation` or `configContract`, or
    /// a `fields[]` entry's `extra` holds `name`, `value` or `privacy`, each
    /// spelled exactly, which would duplicate the typed field; the message
    /// names each such key by location but no values.
    ///
    /// Returns [`Error::Refused`], before any request, when the body spells
    /// `id`, `fields`, `implementation`, `configContract` or a field's
    /// `name`, `value` or `privacy` in another letter case, which Radarr would
    /// bind unchecked; the message names each such key but no values.
    ///
    /// Returns [`Error::Refused`] without sending the update when a masked
    /// secret is kept while another setting changed, after the GET of the
    /// stored provider; the message names the secret fields and changed keys
    /// but no values.
    ///
    /// Radarr's HTTP 400 validation-failure array arrives as [`Error::Api`]
    /// with the body, its secrets masked.
    pub async fn update(&self, resource: K::Resource, force: ForceSave) -> Result<K::Resource> {
        let id = require_id(resource.id(), K::NOUN)?;
        refuse_masked_provider_secret_update(&resource, || self.get(id)).await?;
        self.client
            .route(Method::PUT, K::ID_ROUTE)
            .segment(id)
            .not_found(K::TITLE, id)
            .query_opt("forceSave", bool::from(force).then_some(true))
            .json(&resource)
            .send()
            .await
    }

    /// `POST /api/v3/{kind}/test`: Tests an existing provider's configuration
    /// by id.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Deserialization`] when the resource cannot be
    /// converted to JSON.
    pub async fn test(&self, id: ProviderId<K>) -> Result<ProviderTestResult> {
        let resource = self.get(id).await?;
        let body = serde_json::to_value(&resource)
            .map_err(|source| crate::client::deserialization(K::ROUTE, source))?;
        provider_test::test(self.client, K::TEST_ROUTE, body).await
    }

    /// `POST /api/v3/{kind}/testall`: Tests every configured provider.
    ///
    /// The server's `testall` response omits provider names, so blank names
    /// are backfilled from the provider list.
    pub async fn test_all(&self) -> Result<Vec<ProviderTestAllResult<ProviderId<K>>>> {
        let mut results = provider_test::test_all(self.client, K::TEST_ALL_ROUTE).await?;
        if results.iter().any(|r| r.name.is_empty()) {
            let names: HashMap<ProviderId<K>, String> = self
                .list()
                .await?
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
    pub async fn bulk_edit(&self, edit: K::BulkEdit) -> Result<Vec<K::Resource>> {
        self.client
            .route(Method::PUT, K::BULK_ROUTE)
            .json(&edit)
            .send()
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

/// Refuses a provider update that keeps a masked secret while changing any
/// other provider setting.
///
/// First refuses, before any request, a resource
/// whose `extra` maps spell a guarded key exactly, and then one that spells a
/// guarded key in another letter case. Fetches the stored provider with
/// `stored`, exactly once, only when a `fields[]` value of `outgoing` is
/// [`crate::REDACTION_MASK`]; an error from that fetch is returned unchanged.
async fn refuse_masked_provider_secret_update<R, F>(
    outgoing: &R,
    stored: impl FnOnce() -> F,
) -> Result<()>
where
    R: ProviderResource,
    F: Future<Output = Result<R>>,
{
    refuse_exact_extra_provider_keys(outgoing)?;
    refuse_case_variant_provider_keys(outgoing)?;
    if !provider_has_masked_field(outgoing) {
        return Ok(());
    }
    let current = stored().await?;
    refuse_masked_provider_secret_with_changed_settings(outgoing, &current)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::refuse_masked_provider_secret_update;
    use crate::models::IndexerResource;
    use crate::{Error, REDACTION_MASK};

    /// A stored indexer as Radarr returns it: its `apiKey` secret masked and
    /// normal `baseUrl` and `categories` fields.
    fn stored() -> IndexerResource {
        serde_json::from_value(serde_json::json!({
            "id": 5,
            "name": "Synthetic Newznab",
            "implementation": "Newznab",
            "configContract": "NewznabSettings",
            "enableRss": true,
            "priority": 25,
            "fields": [
                {"name": "apiKey", "value": REDACTION_MASK, "privacy": "apiKey"},
                {"name": "baseUrl", "value": "https://indexer.example.test", "privacy": "normal"},
                {"name": "categories", "value": [2000, 2010], "privacy": "normal"}
            ],
            "tags": []
        }))
        .unwrap()
    }

    /// Runs the guard on `outgoing` with a fake fetch that returns
    /// [`stored`], returning the guard's result and the number of fetches.
    async fn guard(outgoing: &IndexerResource) -> (crate::Result<()>, u32) {
        let fetches = Cell::new(0_u32);
        let result = refuse_masked_provider_secret_update(outgoing, || {
            fetches.set(fetches.get().saturating_add(1));
            async { Ok(stored()) }
        })
        .await;
        (result, fetches.get())
    }

    #[tokio::test]
    async fn guard_never_fetches_without_a_mask_or_after_an_extra_or_case_refusal() {
        let mut unmasked = stored();
        unmasked.fields.as_mut().unwrap()[0].value = Some(serde_json::json!("real-key-71c2"));
        unmasked.fields.as_mut().unwrap()[1].value =
            Some(serde_json::json!("https://elsewhere.example.test"));
        let (result, fetches) = guard(&unmasked).await;
        result.unwrap();
        assert_eq!(fetches, 0);

        let mut exact = stored();
        exact.extra = serde_json::from_value(serde_json::json!({"id": 987_654})).unwrap();
        let (exact_result, exact_fetches) = guard(&exact).await;
        assert!(
            matches!(&exact_result, Err(Error::Refused { keys, .. }) if keys == &["extra.id"]),
            "unexpected exact_result: {exact_result:?}"
        );
        assert_eq!(exact_fetches, 0);

        let mut variant = stored();
        variant.extra =
            serde_json::from_value(serde_json::json!({"Implementation": "Torznab"})).unwrap();
        let (variant_result, variant_fetches) = guard(&variant).await;
        assert!(
            matches!(&variant_result, Err(Error::Refused { keys, .. }) if keys == &["Implementation"]),
            "unexpected variant_result: {variant_result:?}"
        );
        assert_eq!(variant_fetches, 0);
    }

    #[tokio::test]
    async fn guard_fetches_once_for_a_masked_secret_with_nothing_else_changed() {
        let mut outgoing = stored();
        outgoing.name = Some("Renamed Newznab".to_owned());
        let (result, fetches) = guard(&outgoing).await;
        result.unwrap();
        assert_eq!(fetches, 1);
    }

    #[tokio::test]
    async fn guard_refuses_a_masked_secret_when_one_normal_field_changed() {
        let mut outgoing = stored();
        outgoing.fields.as_mut().unwrap()[1].value =
            Some(serde_json::json!("https://elsewhere.example.test"));
        let (result, fetches) = guard(&outgoing).await;
        match result {
            Err(Error::Refused { message, keys }) => {
                assert_eq!(keys, ["apiKey", "baseUrl"]);
                assert!(message.contains("apiKey (baseUrl)"), "message: {message}");
                assert!(!message.contains("example.test"), "message: {message}");
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
        assert_eq!(fetches, 1);
    }
}
