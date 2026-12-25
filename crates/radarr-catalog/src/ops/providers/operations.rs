//! The operations every provider kind has, and those of the bulk-capable kinds,
//! generic over the kind.

use std::marker::PhantomData;

use radarr_core::providers::{ForceSave, ProviderId, ProviderResource};
use radarr_core::{RadarrClient, Received};

use super::{BulkCatalogueKind, CatalogueKind, ProviderEdit};
#[cfg(feature = "mcp")]
use crate::Items;
use crate::operation::needs_ids;
use crate::question::{named, quoted};
use crate::views::{ProviderTest, ProviderTestOutcome};
use crate::{Operation, Policy, Receipt, Spec, views};

macro_rules! operations {
    ($($(#[$doc:meta])* $name:ident;)+) => {$(
        $(#[$doc])*
        #[derive(Debug)]
        pub struct $name<K>(PhantomData<fn() -> K>);
    )+};
}

operations! {
    /// Lists the configured providers of one kind.
    List;
    /// Shows one provider.
    Get;
    /// Lists one kind's implementation templates, or shows the one of a named
    /// implementation.
    Schema;
    /// Creates a provider.
    Create;
    /// Replaces a provider.
    Update;
    /// Deletes a provider.
    Delete;
    /// Tests a saved provider.
    Test;
    /// Tests every saved provider of one kind.
    TestAll;
    /// Edits many providers of one bulk-capable kind.
    BulkEdit;
    /// Deletes many providers of one bulk-capable kind.
    BulkDelete;
}

impl<K: CatalogueKind> Operation for List<K> {
    type Params = ();
    type Output = Vec<Received<K::Resource>>;
    const SPEC: Spec = K::VERBS
        .list
        .spec(K::GROUP, "list", Policy::READ, views::PROVIDERS);

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<K::Resource>>> {
        client.providers::<K>().list().await
    }
}

impl<K: CatalogueKind> Operation for Get<K> {
    type Params = ProviderId<K>;
    type Output = Received<K::Resource>;
    const SPEC: Spec = K::VERBS
        .get
        .spec(K::GROUP, "get", Policy::READ, views::PROVIDER);

    async fn call(
        client: &RadarrClient,
        id: ProviderId<K>,
    ) -> radarr_core::Result<Received<K::Resource>> {
        client.providers::<K>().get(id).await
    }
}

impl<K: CatalogueKind> Operation for Schema<K> {
    type Params = Option<String>;
    type Output = Templates<Received<K::Resource>>;
    const SPEC: Spec =
        K::VERBS
            .schema
            .spec(K::GROUP, "schema", Policy::READ, views::PROVIDER_SCHEMA);

    async fn call(
        client: &RadarrClient,
        implementation: Option<String>,
    ) -> radarr_core::Result<Templates<Received<K::Resource>>> {
        let templates = client.providers::<K>().schema().await?;
        let Some(wanted) = implementation else {
            return Ok(Templates::All(templates));
        };
        let (matching, others): (Vec<_>, Vec<_>) = templates.into_iter().partition(|template| {
            template
                .implementation()
                .is_some_and(|name| name.eq_ignore_ascii_case(&wanted))
        });
        let message = match <[Received<K::Resource>; 1]>::try_from(matching) {
            Ok([template]) => return Ok(Templates::One(template)),
            Err(none) if none.is_empty() => format!(
                "no {} implementation is named {}; the known ones are {}",
                K::NOUN,
                quoted(&wanted),
                implementations(&others)
            ),
            Err(several) => format!(
                "{} {} templates match {}: {}",
                several.len(),
                K::NOUN,
                quoted(&wanted),
                implementations(&several)
            ),
        };
        Err(radarr_core::Error::Unmatched { message })
    }
}

/// The templates [`Schema`] returns. Serializes as the list, or as the one
/// object that [`Create`] takes.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(untagged)]
pub enum Templates<R> {
    /// Every template of the kind.
    All(Vec<R>),
    /// The template of the named implementation.
    One(R),
}

#[cfg(feature = "mcp")]
impl<R> From<Templates<R>> for Items<R> {
    fn from(templates: Templates<R>) -> Self {
        match templates {
            Templates::All(templates) => templates.into(),
            Templates::One(template) => vec![template].into(),
        }
    }
}

/// The implementation names of `templates`, separated by commas.
fn implementations<R: ProviderResource>(templates: &[Received<R>]) -> String {
    let names: Vec<&str> = templates
        .iter()
        .filter_map(|template| template.implementation())
        .collect();
    names.join(", ")
}

impl<K: CatalogueKind> Operation for Create<K> {
    type Params = (K::Resource, ForceSave);
    type Output = Received<K::Resource>;
    const SPEC: Spec =
        K::VERBS
            .create
            .spec(K::GROUP, "create", Policy::EXTERNAL_CREATE, views::PROVIDER);

    async fn call(
        client: &RadarrClient,
        (provider, force): (K::Resource, ForceSave),
    ) -> radarr_core::Result<Received<K::Resource>> {
        client.providers::<K>().create(provider, force).await
    }
}

impl<K: CatalogueKind> Operation for Update<K> {
    type Params = (ProviderId<K>, K::Resource, ForceSave);
    type Output = Received<K::Resource>;
    const SPEC: Spec =
        K::VERBS
            .update
            .spec(K::GROUP, "update", Policy::EXTERNAL_UPDATE, views::PROVIDER);

    async fn call(
        client: &RadarrClient,
        (id, mut provider, force): (ProviderId<K>, K::Resource, ForceSave),
    ) -> radarr_core::Result<Received<K::Resource>> {
        provider.set_id(Some(id));
        client.providers::<K>().update(provider, force).await
    }
}

impl<K: CatalogueKind> Operation for Delete<K> {
    type Params = ProviderId<K>;
    type Output = Receipt;
    const SPEC: Spec = K::VERBS
        .delete
        .spec(K::GROUP, "delete", Policy::DELETE, views::RECEIPT);

    fn target(id: &ProviderId<K>) -> Option<String> {
        Some(format!("Delete {} {id}", K::NOUN))
    }

    async fn call(client: &RadarrClient, id: ProviderId<K>) -> radarr_core::Result<Receipt> {
        client.providers::<K>().delete(id).await?;
        Ok(Receipt::ids("delete", K::IDS_KEY, [id]))
    }
}

impl<K: CatalogueKind> Operation for Test<K> {
    type Params = ProviderId<K>;
    type Output = ProviderTest;
    const SPEC: Spec = K::VERBS.test.spec(
        K::GROUP,
        "test",
        Policy::EXTERNAL_ACTION,
        views::PROVIDER_TEST,
    );

    async fn call(client: &RadarrClient, id: ProviderId<K>) -> radarr_core::Result<ProviderTest> {
        Ok(client.providers::<K>().test(id).await?.into())
    }
}

impl<K: CatalogueKind> Operation for TestAll<K> {
    type Params = ();
    type Output = Vec<ProviderTestOutcome>;
    const SPEC: Spec = K::VERBS.test_all.spec(
        K::GROUP,
        "test-all",
        Policy::EXTERNAL_ACTION,
        views::PROVIDER_TESTS,
    );

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Vec<ProviderTestOutcome>> {
        let results = client.providers::<K>().test_all().await?;
        results.iter().map(ProviderTestOutcome::new).collect()
    }
}

impl<K: BulkCatalogueKind> Operation for BulkEdit<K> {
    type Params = ProviderEdit;
    type Output = Vec<Received<K::Resource>>;
    const SPEC: Spec = K::BULK_VERBS.bulk_edit.spec(
        K::GROUP,
        "bulk-edit",
        Policy::CLOSED_UPDATE,
        views::PROVIDERS,
    );

    fn check(edit: &ProviderEdit) -> radarr_core::Result<()> {
        edit.typed_ids::<K>().map(drop)
    }

    async fn call(
        client: &RadarrClient,
        edit: ProviderEdit,
    ) -> radarr_core::Result<Vec<Received<K::Resource>>> {
        let body = K::bulk_edit(edit)?;
        client.providers::<K>().bulk_edit(body).await
    }
}

impl<K: BulkCatalogueKind> Operation for BulkDelete<K> {
    type Params = Vec<ProviderId<K>>;
    type Output = Receipt;
    const SPEC: Spec =
        K::BULK_VERBS
            .bulk_delete
            .spec(K::GROUP, "bulk-delete", Policy::DELETE, views::RECEIPT);

    fn target(ids: &Vec<ProviderId<K>>) -> Option<String> {
        Some(format!("Delete {}", named(K::NOUN, ids)))
    }

    fn check(ids: &Vec<ProviderId<K>>) -> radarr_core::Result<()> {
        needs_ids("ids", ids, "provider to delete")
    }

    async fn call(client: &RadarrClient, ids: Vec<ProviderId<K>>) -> radarr_core::Result<Receipt> {
        Self::check(&ids)?;
        client.providers::<K>().bulk_delete(ids.clone()).await?;
        Ok(Receipt::ids("bulk-delete", K::IDS_KEY, ids))
    }
}
