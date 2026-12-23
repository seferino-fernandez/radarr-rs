//! Indexers, download clients, import lists, notifications and metadata
//! consumers.
//!
//! Every verb is declared once, generic over the core [`ProviderKind`]. The
//! CLI gets one command group per kind from the generic operations; the MCP
//! server gets one tool per verb, keyed by `kind`, from the merged
//! operations that dispatch to them.

use std::marker::PhantomData;

use radarr_core::RadarrClient;
use radarr_core::models::{
    ApplyTags, DownloadClientBulkResource, ImportListBulkResource, IndexerBulkResource,
    MovieStatusType, QualityProfileId, TagId,
};
use radarr_core::providers::{
    BulkProviderKind, DownloadClient, ForceSave, ImportList, Indexer, Metadata, Notification,
    ProviderId, ProviderKind, ProviderResource,
};

use crate::macros::one_of;
use crate::views::{ProviderTest, ProviderTestOutcome};
use crate::{Operation, Policy, Receipt, Spec, View, views};

/// The name, title and help of one verb for one kind.
#[derive(Clone, Copy, Debug)]
pub struct Verb {
    /// Operation name.
    pub name: &'static str,
    /// Sentence-case title.
    pub title: &'static str,
    /// One-line help.
    pub about: &'static str,
    /// Long help shown by `--help`, when it says more than `about`.
    pub long_about: Option<&'static str>,
}

impl Verb {
    const fn spec(
        self,
        group: &'static str,
        command: &'static str,
        policy: Policy,
        view: View,
    ) -> Spec {
        let spec = Spec::new(self.name, self.title, self.about, policy, view).cli(group, command);
        match self.long_about {
            Some(long_about) => spec.long_about(long_about),
            None => spec,
        }
    }
}

/// The verbs every provider kind has.
#[derive(Clone, Copy, Debug)]
pub struct Verbs {
    /// The verb that lists the configured providers.
    pub list: Verb,
    /// The verb that shows one provider.
    pub get: Verb,
    /// The verb that lists the implementation templates.
    pub schema: Verb,
    /// The verb that creates a provider.
    pub create: Verb,
    /// The verb that replaces a provider.
    pub update: Verb,
    /// The verb that deletes a provider.
    pub delete: Verb,
    /// The verb that tests a saved provider.
    pub test: Verb,
    /// The verb that tests every saved provider.
    pub test_all: Verb,
}

/// The verbs only bulk-capable kinds have.
#[derive(Clone, Copy, Debug)]
pub struct BulkVerbs {
    /// The verb that edits many providers.
    pub bulk_edit: Verb,
    /// The verb that deletes many providers.
    pub bulk_delete: Verb,
}

/// A provider kind as the catalogue names it.
pub trait CatalogueKind: ProviderKind + Send + Sync + 'static {
    /// CLI command group.
    const GROUP: &'static str;
    /// Receipt key of the kind's ids, such as `indexerIds`.
    const IDS_KEY: &'static str;
    /// Names and help of the kind's operations.
    const VERBS: Verbs;
}

/// A provider kind with bulk edit and bulk delete.
pub trait BulkCatalogueKind: CatalogueKind + BulkProviderKind {
    /// Names and help of the kind's bulk operations.
    const BULK_VERBS: BulkVerbs;

    /// Builds the kind's bulk-edit body from the settings to change.
    ///
    /// # Errors
    ///
    /// Returns [`radarr_core::Error::InvalidInput`] when a setting does not
    /// apply to the kind, when only one of `tags` and `apply_tags` is given,
    /// when `ids` is empty or holds an id that is not positive, or when no
    /// setting would change.
    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<Self::BulkEdit>;

    /// The CLI arguments of the kind's bulk edit.
    #[cfg(feature = "cli")]
    type CliEditArgs: clap::Args
        + clap::FromArgMatches
        + Clone
        + Into<ProviderEdit>
        + Send
        + 'static;
}

macro_rules! catalogue_kind {
    (
        $kind:ty, group: $group:literal, ids: $ids:literal,
        one: $one:literal, many: $many:literal, a: $a:literal,
        snake_one: $snake_one:literal, snake_many: $snake_many:literal $(,)?
    ) => {
        impl CatalogueKind for $kind {
            const GROUP: &'static str = $group;
            const IDS_KEY: &'static str = $ids;
            const VERBS: Verbs = Verbs {
                list: Verb {
                    name: concat!("list_", $snake_many),
                    long_about: None,
                    title: concat!("List ", $many),
                    about: concat!("List the configured ", $many),
                },
                get: Verb {
                    name: concat!("get_", $snake_one),
                    long_about: None,
                    title: concat!("Get ", $one),
                    about: concat!("Show one ", $one, ", secrets masked"),
                },
                schema: Verb {
                    name: concat!("get_", $snake_one, "_schema"),
                    long_about: None,
                    title: concat!("Get ", $one, " schema"),
                    about: concat!("List the templates ", $a, " ", $one, " is created from"),
                },
                create: Verb {
                    name: concat!("create_", $snake_one),
                    long_about: Some(concat!(
                        "Create ", $a, " ", $one, " from a JSON body, read from a file or `-` for stdin; Radarr tests it first.\n\n",
                        "Build the JSON from `radarr ", $group, " schema --implementation <NAME> -o json` and fill in ",
                        "the real secret values: a field still holding `********` is refused before any request."
                    )),
                    title: concat!("Create ", $one),
                    about: concat!(
                        "Create ",
                        $a,
                        " ",
                        $one,
                        " from a JSON body; Radarr tests it first"
                    ),
                },
                update: Verb {
                    name: concat!("update_", $snake_one),
                    long_about: Some(concat!(
                        "Replace ", $a, " ", $one, " with a JSON body, read from a file or `-` for stdin; Radarr tests it first.\n\n",
                        "Start from `radarr ", $group, " get <ID> -o json` and leave `********` in place to keep a ",
                        "stored secret. A masked secret is refused before any request when the settings it would ",
                        "be sent with change."
                    )),
                    title: concat!("Update ", $one),
                    about: concat!(
                        "Replace ",
                        $a,
                        " ",
                        $one,
                        " with a JSON body; Radarr tests it first"
                    ),
                },
                delete: Verb {
                    name: concat!("delete_", $snake_one),
                    long_about: None,
                    title: concat!("Delete ", $one),
                    about: concat!("Delete ", $a, " ", $one),
                },
                test: Verb {
                    name: concat!("test_", $snake_one),
                    long_about: None,
                    title: concat!("Test ", $one),
                    about: concat!("Test a saved ", $one, "'s connection"),
                },
                test_all: Verb {
                    name: concat!("test_all_", $snake_many),
                    long_about: None,
                    title: concat!("Test all ", $many),
                    about: concat!("Test every saved ", $one),
                },
            };
        }
    };
}

catalogue_kind!(
    Indexer, group: "indexers", ids: "indexerIds",
    one: "indexer", many: "indexers", a: "an",
    snake_one: "indexer", snake_many: "indexers",
);
catalogue_kind!(
    DownloadClient, group: "download-clients", ids: "downloadClientIds",
    one: "download client", many: "download clients", a: "a",
    snake_one: "download_client", snake_many: "download_clients",
);
catalogue_kind!(
    ImportList, group: "import-lists", ids: "importListIds",
    one: "import list", many: "import lists", a: "an",
    snake_one: "import_list", snake_many: "import_lists",
);
catalogue_kind!(
    Notification, group: "notifications", ids: "notificationIds",
    one: "notification", many: "notifications", a: "a",
    snake_one: "notification", snake_many: "notifications",
);
catalogue_kind!(
    Metadata, group: "metadata", ids: "metadataIds",
    one: "metadata consumer", many: "metadata consumers", a: "a",
    snake_one: "metadata_consumer", snake_many: "metadata_consumers",
);

macro_rules! bulk_verbs {
    ($many:literal, $snake_many:literal) => {
        BulkVerbs {
            bulk_edit: Verb {
                name: concat!("bulk_edit_", $snake_many),
                long_about: None,
                title: concat!("Bulk edit ", $many),
                about: concat!("Change settings or tags of many ", $many, " at once"),
            },
            bulk_delete: Verb {
                name: concat!("bulk_delete_", $snake_many),
                long_about: None,
                title: concat!("Bulk delete ", $many),
                about: concat!("Delete many ", $many, " at once"),
            },
        }
    };
}

/// The settings a provider bulk edit changes; omitted settings stay as they
/// are. Which settings apply depends on the kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderEdit {
    /// Ids of the providers to edit.
    pub ids: Vec<i32>,
    /// Enable or disable download clients and import lists.
    pub enable: Option<bool>,
    /// Use indexers for RSS sync.
    pub enable_rss: Option<bool>,
    /// Use indexers for automatic searches.
    pub enable_automatic_search: Option<bool>,
    /// Use indexers for interactive searches.
    pub enable_interactive_search: Option<bool>,
    /// Priority of indexers and download clients; lower is preferred.
    pub priority: Option<i32>,
    /// Remove completed downloads from download clients after import.
    pub remove_completed_downloads: Option<bool>,
    /// Remove failed downloads from download clients.
    pub remove_failed_downloads: Option<bool>,
    /// Add import lists' movies automatically.
    pub enable_auto: Option<bool>,
    /// Root folder import lists add movies to.
    pub root_folder_path: Option<String>,
    /// Quality profile import lists add movies with.
    pub quality_profile_id: Option<QualityProfileId>,
    /// Minimum availability import lists add movies with.
    pub minimum_availability: Option<MovieStatusType>,
    /// Tag ids, combined as `apply_tags` says.
    pub tags: Option<Vec<TagId>>,
    /// How `tags` combine with each provider's tags.
    pub apply_tags: Option<ApplyTags>,
}

impl ProviderEdit {
    /// Returns the typed ids, refusing a setting `K` does not have, `tags`
    /// without `apply_tags` or the reverse, and an empty or non-positive id.
    fn checked<K: BulkCatalogueKind>(
        &self,
        foreign: &[(&'static str, bool)],
    ) -> radarr_core::Result<Vec<ProviderId<K>>> {
        let noun = K::VERBS
            .list
            .name
            .trim_start_matches("list_")
            .replace('_', " ");
        if let Some((field, _)) = foreign.iter().find(|(_, given)| *given) {
            return Err(radarr_core::Error::InvalidInput {
                field,
                message: format!("{field} does not apply to {noun}"),
            });
        }
        if self.tags.is_some() != self.apply_tags.is_some() {
            return Err(radarr_core::Error::InvalidInput {
                field: "tags",
                message: "tags and apply_tags go together".to_owned(),
            });
        }
        if self.ids.is_empty() {
            return Err(radarr_core::Error::InvalidInput {
                field: "ids",
                message: format!("name at least one of the {noun} to edit"),
            });
        }
        self.ids
            .iter()
            .map(|&id| ProviderId::<K>::try_from(id))
            .collect()
    }
}

/// Whether each setting is given, by name.
macro_rules! given {
    ($edit:ident: $($field:ident),+) => {
        [$((stringify!($field), $edit.$field.is_some())),+]
    };
}

impl BulkCatalogueKind for Indexer {
    const BULK_VERBS: BulkVerbs = bulk_verbs!("indexers", "indexers");
    #[cfg(feature = "cli")]
    type CliEditArgs = CliIndexerEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<IndexerBulkResource> {
        let foreign = given!(edit: enable, remove_completed_downloads, remove_failed_downloads, enable_auto, root_folder_path, quality_profile_id, minimum_availability);
        let ids = edit.checked::<Self>(&foreign)?;
        unchanged(&[
            edit.enable_rss.is_some(),
            edit.enable_automatic_search.is_some(),
            edit.enable_interactive_search.is_some(),
            edit.priority.is_some(),
            edit.tags.is_some(),
        ])?;
        Ok(IndexerBulkResource {
            ids: Some(ids),
            tags: edit.tags,
            apply_tags: edit.apply_tags,
            enable_rss: edit.enable_rss,
            enable_automatic_search: edit.enable_automatic_search,
            enable_interactive_search: edit.enable_interactive_search,
            priority: edit.priority,
            ..IndexerBulkResource::default()
        })
    }
}

impl BulkCatalogueKind for DownloadClient {
    const BULK_VERBS: BulkVerbs = bulk_verbs!("download clients", "download_clients");
    #[cfg(feature = "cli")]
    type CliEditArgs = CliDownloadClientEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<DownloadClientBulkResource> {
        let foreign = given!(edit: enable_rss, enable_automatic_search, enable_interactive_search, enable_auto, root_folder_path, quality_profile_id, minimum_availability);
        let ids = edit.checked::<Self>(&foreign)?;
        unchanged(&[
            edit.enable.is_some(),
            edit.priority.is_some(),
            edit.remove_completed_downloads.is_some(),
            edit.remove_failed_downloads.is_some(),
            edit.tags.is_some(),
        ])?;
        Ok(DownloadClientBulkResource {
            ids: Some(ids),
            tags: edit.tags,
            apply_tags: edit.apply_tags,
            enable: edit.enable,
            priority: edit.priority,
            remove_completed_downloads: edit.remove_completed_downloads,
            remove_failed_downloads: edit.remove_failed_downloads,
            ..DownloadClientBulkResource::default()
        })
    }
}

impl BulkCatalogueKind for ImportList {
    const BULK_VERBS: BulkVerbs = bulk_verbs!("import lists", "import_lists");
    #[cfg(feature = "cli")]
    type CliEditArgs = CliImportListEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<ImportListBulkResource> {
        let foreign = given!(edit: enable_rss, enable_automatic_search, enable_interactive_search, priority, remove_completed_downloads, remove_failed_downloads);
        let ids = edit.checked::<Self>(&foreign)?;
        unchanged(&[
            edit.enable.is_some(),
            edit.enable_auto.is_some(),
            edit.root_folder_path.is_some(),
            edit.quality_profile_id.is_some(),
            edit.minimum_availability.is_some(),
            edit.tags.is_some(),
        ])?;
        Ok(ImportListBulkResource {
            ids: Some(ids),
            tags: edit.tags,
            apply_tags: edit.apply_tags,
            enabled: edit.enable,
            enable_auto: edit.enable_auto,
            root_folder_path: edit.root_folder_path,
            quality_profile_id: edit.quality_profile_id,
            minimum_availability: edit.minimum_availability,
            ..ImportListBulkResource::default()
        })
    }
}

fn unchanged(given: &[bool]) -> radarr_core::Result<()> {
    if given.contains(&true) {
        Ok(())
    } else {
        Err(radarr_core::Error::InvalidInput {
            field: "ids",
            message: "name at least one setting to change".to_owned(),
        })
    }
}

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
    /// Lists one kind's implementation templates, optionally only one
    /// implementation's.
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
    type Output = Vec<K::Resource>;
    const SPEC: Spec = K::VERBS
        .list
        .spec(K::GROUP, "list", Policy::READ, views::PROVIDERS);

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Vec<K::Resource>> {
        client.providers::<K>().list().await
    }
}

impl<K: CatalogueKind> Operation for Get<K> {
    type Params = ProviderId<K>;
    type Output = K::Resource;
    const SPEC: Spec = K::VERBS
        .get
        .spec(K::GROUP, "get", Policy::READ, views::PROVIDER);

    async fn call(client: &RadarrClient, id: ProviderId<K>) -> radarr_core::Result<K::Resource> {
        client.providers::<K>().get(id).await
    }
}

impl<K: CatalogueKind> Operation for Schema<K> {
    type Params = Option<String>;
    type Output = Vec<K::Resource>;
    const SPEC: Spec =
        K::VERBS
            .schema
            .spec(K::GROUP, "schema", Policy::READ, views::PROVIDER_SCHEMA);

    async fn call(
        client: &RadarrClient,
        implementation: Option<String>,
    ) -> radarr_core::Result<Vec<K::Resource>> {
        let mut templates = client.providers::<K>().schema().await?;
        if let Some(wanted) = implementation {
            templates.retain(|template| {
                template
                    .implementation()
                    .is_some_and(|name| name.eq_ignore_ascii_case(&wanted))
            });
        }
        Ok(templates)
    }
}

impl<K: CatalogueKind> Operation for Create<K> {
    type Params = (K::Resource, ForceSave);
    type Output = K::Resource;
    const SPEC: Spec =
        K::VERBS
            .create
            .spec(K::GROUP, "create", Policy::EXTERNAL_CREATE, views::PROVIDER);

    async fn call(
        client: &RadarrClient,
        (provider, force): (K::Resource, ForceSave),
    ) -> radarr_core::Result<K::Resource> {
        client.providers::<K>().create(provider, force).await
    }
}

impl<K: CatalogueKind> Operation for Update<K> {
    type Params = (ProviderId<K>, K::Resource, ForceSave);
    type Output = K::Resource;
    const SPEC: Spec =
        K::VERBS
            .update
            .spec(K::GROUP, "update", Policy::EXTERNAL_UPDATE, views::PROVIDER);

    async fn call(
        client: &RadarrClient,
        (id, mut provider, force): (ProviderId<K>, K::Resource, ForceSave),
    ) -> radarr_core::Result<K::Resource> {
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
        Ok(results.into_iter().map(Into::into).collect())
    }
}

impl<K: BulkCatalogueKind> Operation for BulkEdit<K> {
    type Params = ProviderEdit;
    type Output = Vec<K::Resource>;
    const SPEC: Spec = K::BULK_VERBS.bulk_edit.spec(
        K::GROUP,
        "bulk-edit",
        Policy::CLOSED_UPDATE,
        views::PROVIDERS,
    );

    async fn call(
        client: &RadarrClient,
        edit: ProviderEdit,
    ) -> radarr_core::Result<Vec<K::Resource>> {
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

    async fn call(client: &RadarrClient, ids: Vec<ProviderId<K>>) -> radarr_core::Result<Receipt> {
        if ids.is_empty() {
            return Err(radarr_core::Error::InvalidInput {
                field: "ids",
                message: "name at least one provider to delete".to_owned(),
            });
        }
        client.providers::<K>().bulk_delete(ids.clone()).await?;
        Ok(Receipt::ids("bulk-delete", K::IDS_KEY, ids))
    }
}

one_of! {
    /// One value per provider kind: a merged operation's input or output.
    pub enum ByKind {
        /// For indexers.
        Indexer(I),
        /// For download clients.
        DownloadClient(D),
        /// For import lists.
        ImportList(L),
        /// For notifications.
        Notification(N),
        /// For metadata consumers.
        Metadata(M),
    }
}

one_of! {
    /// One value per bulk-capable provider kind: a merged bulk operation's
    /// input.
    pub enum ByBulkKind {
        /// For indexers.
        Indexer(I),
        /// For download clients.
        DownloadClient(D),
        /// For import lists.
        ImportList(L),
    }
}

/// `ByKind` of operation `$op`'s associated type `$assoc` for every kind.
macro_rules! each {
    ($op:ident::$assoc:ident) => {
        ByKind<
            <$op<Indexer> as Operation>::$assoc,
            <$op<DownloadClient> as Operation>::$assoc,
            <$op<ImportList> as Operation>::$assoc,
            <$op<Notification> as Operation>::$assoc,
            <$op<Metadata> as Operation>::$assoc,
        >
    };
}

/// `ByBulkKind` of operation `$op`'s associated type `$assoc`.
macro_rules! each_bulk {
    ($op:ident::$assoc:ident) => {
        ByBulkKind<
            <$op<Indexer> as Operation>::$assoc,
            <$op<DownloadClient> as Operation>::$assoc,
            <$op<ImportList> as Operation>::$assoc,
        >
    };
}

/// Runs the generic operation `$op` for the kind `$params` holds, keeping
/// the kind on the output.
macro_rules! dispatch {
    ($op:ident, $client:ident, $params:ident) => {
        Ok(match $params {
            ByKind::Indexer(p) => ByKind::Indexer($op::<Indexer>::call($client, p).await?),
            ByKind::DownloadClient(p) => {
                ByKind::DownloadClient($op::<DownloadClient>::call($client, p).await?)
            }
            ByKind::ImportList(p) => ByKind::ImportList($op::<ImportList>::call($client, p).await?),
            ByKind::Notification(p) => {
                ByKind::Notification($op::<Notification>::call($client, p).await?)
            }
            ByKind::Metadata(p) => ByKind::Metadata($op::<Metadata>::call($client, p).await?),
        })
    };
}

/// [`dispatch!`] for a bulk operation.
macro_rules! dispatch_bulk {
    ($op:ident, $client:ident, $params:ident) => {
        Ok(match $params {
            ByBulkKind::Indexer(p) => ByBulkKind::Indexer($op::<Indexer>::call($client, p).await?),
            ByBulkKind::DownloadClient(p) => {
                ByBulkKind::DownloadClient($op::<DownloadClient>::call($client, p).await?)
            }
            ByBulkKind::ImportList(p) => {
                ByBulkKind::ImportList($op::<ImportList>::call($client, p).await?)
            }
        })
    };
}

/// Declares a merged operation: one MCP tool over every kind of a generic
/// operation.
macro_rules! merged {
    (
        $(#[$doc:meta])* $name:ident => $op:ident, $each:ident, $dispatch:ident,
        $spec:expr $(,)?
    ) => {
        $(#[$doc])*
        #[derive(Debug)]
        pub struct $name;

        impl Operation for $name {
            type Params = $each!($op::Params);
            type Output = $each!($op::Output);
            const SPEC: Spec = $spec;

            async fn call(
                client: &RadarrClient,
                params: Self::Params,
            ) -> radarr_core::Result<Self::Output> {
                $dispatch!($op, client, params)
            }
        }
    };
}

merged!(
    /// Lists the configured providers of the given kind.
    ListProviders => List, each, dispatch,
    Spec::new(
        "list_providers",
        "List providers",
        "List the configured providers of one kind",
        Policy::READ,
        views::PROVIDERS,
    )
    .mcp(
        "radarr_list_providers",
        "List the configured indexers, download clients, import lists, notifications or metadata consumers, by kind, as compact summaries unless verbose; secrets are masked.",
    ),
);

merged!(
    /// Shows one provider of the given kind.
    GetProvider => Get, each, dispatch,
    Spec::new(
        "get_provider",
        "Get provider",
        "Show one provider",
        Policy::READ,
        views::PROVIDER,
    )
    .mcp(
        "radarr_get_provider",
        "Get one provider of the given kind by id, with all its fields; secrets are masked as ********.",
    ),
);

merged!(
    /// Lists the implementation templates of the given kind.
    GetProviderSchema => Schema, each, dispatch,
    Spec::new(
        "get_provider_schema",
        "Get provider schema",
        "List the templates a provider of one kind is created from",
        Policy::READ,
        views::PROVIDER_SCHEMA,
    )
    .mcp(
        "radarr_get_provider_schema",
        "List the implementations a provider of the given kind can use, as compact summaries; pass implementation for that one whole template to fill in and send to radarr_create_provider.",
    ),
);

merged!(
    /// Creates a provider of the given kind.
    CreateProvider => Create, each, dispatch,
    Spec::new(
        "create_provider",
        "Create provider",
        "Create a provider from a JSON body",
        Policy::EXTERNAL_CREATE,
        views::PROVIDER,
    )
    .mcp(
        "radarr_create_provider",
        "Create a provider of the given kind from a template of radarr_get_provider_schema with real values filled in; Radarr tests the connection first unless force_save.",
    ),
);

merged!(
    /// Replaces a provider of the given kind.
    UpdateProvider => Update, each, dispatch,
    Spec::new(
        "update_provider",
        "Update provider",
        "Replace a provider with a JSON body",
        Policy::EXTERNAL_UPDATE,
        views::PROVIDER,
    )
    .mcp(
        "radarr_update_provider",
        "Replace a provider by id with the whole object from radarr_get_provider, edited; secrets left as ******** keep their stored value. Radarr tests the connection first unless force_save.",
    ),
);

merged!(
    /// Deletes a provider of the given kind.
    DeleteProvider => Delete, each, dispatch,
    Spec::new(
        "delete_provider",
        "Delete provider",
        "Delete a provider",
        Policy::DELETE,
        views::RECEIPT,
    )
    .mcp(
        "radarr_delete_provider",
        "Delete one provider of the given kind by id.",
    ),
);

merged!(
    /// Tests a saved provider of the given kind.
    TestProvider => Test, each, dispatch,
    Spec::new(
        "test_provider",
        "Test provider",
        "Test a saved provider's connection",
        Policy::EXTERNAL_ACTION,
        views::PROVIDER_TEST,
    )
    .mcp(
        "radarr_test_provider",
        "Test a saved provider of the given kind by id; reports whether it is valid and which settings failed.",
    ),
);

merged!(
    /// Tests every saved provider of the given kind.
    TestAllProviders => TestAll, each, dispatch,
    Spec::new(
        "test_all_providers",
        "Test all providers",
        "Test every saved provider of one kind",
        Policy::EXTERNAL_ACTION,
        views::PROVIDER_TESTS,
    )
    .mcp(
        "radarr_test_all_providers",
        "Test every saved provider of the given kind; reports, per provider, whether it is valid and which settings failed.",
    ),
);

merged!(
    /// Edits many providers of the given bulk-capable kind.
    BulkEditProviders => BulkEdit, each_bulk, dispatch_bulk,
    Spec::new(
        "bulk_edit_providers",
        "Bulk edit providers",
        "Change settings or tags of many providers of one kind",
        Policy::CLOSED_UPDATE,
        views::PROVIDERS,
    )
    .mcp(
        "radarr_bulk_edit_providers",
        "Change settings or tags of many indexers, download clients or import lists by id; give only the settings of that kind, omitted settings stay as they are.",
    ),
);

merged!(
    /// Deletes many providers of the given bulk-capable kind.
    BulkDeleteProviders => BulkDelete, each_bulk, dispatch_bulk,
    Spec::new(
        "bulk_delete_providers",
        "Bulk delete providers",
        "Delete many providers of one kind",
        Policy::DELETE,
        views::RECEIPT,
    )
    .mcp(
        "radarr_bulk_delete_providers",
        "Delete many indexers, download clients or import lists by id.",
    ),
);

#[cfg(feature = "cli")]
pub use cli_face::{
    CliDownloadClientEditArgs, CliImportListEditArgs, CliIndexerEditArgs, CliProviderBodyArgs,
    CliProviderIdArgs, CliProviderIdsArgs, CliProviderSchemaArgs, CliProviderUpdateArgs,
};

#[cfg(feature = "cli")]
mod cli_face {
    use std::io::Read;

    use serde_json::Value;

    use radarr_core::models::{
        ApplyTags, DownloadClientId, ImportListId, IndexerId, MovieStatusType, QualityProfileId,
        TagId,
    };
    use radarr_core::providers::ProviderId;

    use super::{
        BulkCatalogueKind, BulkDelete, BulkEdit, CatalogueKind, Create, Delete, Get, List,
        ProviderEdit, Schema, Test, TestAll, Update,
    };
    use crate::Failure;
    use crate::cli::{CliOperation, NoArgs, read_json};

    /// Parses a positive provider id.
    fn parse_id<I: TryFrom<i32, Error = radarr_core::Error>>(value: &str) -> Result<I, String> {
        let number: i32 = value
            .trim()
            .parse()
            .map_err(|_parse| format!("{value:?} is not a positive 32-bit integer"))?;
        I::try_from(number).map_err(|error| error.to_string())
    }

    /// Arguments naming one provider.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliProviderIdArgs<
        I: TryFrom<i32, Error = radarr_core::Error> + Clone + Send + Sync + 'static,
    > {
        /// Provider id.
        #[arg(value_parser = parse_id::<I>)]
        pub id: I,
    }

    /// Arguments naming many providers.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliProviderIdsArgs<
        I: TryFrom<i32, Error = radarr_core::Error> + Clone + Send + Sync + 'static,
    > {
        /// Provider ids.
        #[arg(long, required = true, value_delimiter = ',', value_parser = parse_id::<I>)]
        pub ids: Vec<I>,
    }

    /// Arguments of a schema listing.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliProviderSchemaArgs {
        /// Only this implementation's template, matched case-insensitively.
        #[arg(long)]
        pub implementation: Option<String>,
    }

    /// Arguments of a new provider.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliProviderBodyArgs {
        /// JSON file with the whole provider, or `-` for stdin.
        #[arg(long, value_name = "PATH")]
        pub file: String,
        /// Save even when Radarr's connection test fails.
        #[arg(long)]
        pub force_save: bool,
    }

    /// Arguments replacing a provider.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliProviderUpdateArgs<
        I: TryFrom<i32, Error = radarr_core::Error> + Clone + Send + Sync + 'static,
    > {
        /// Provider id.
        #[arg(value_parser = parse_id::<I>)]
        pub id: I,
        /// JSON file with the whole provider, or `-` for stdin.
        #[arg(long, value_name = "PATH")]
        pub file: String,
        /// Save even when Radarr's connection test fails.
        #[arg(long)]
        pub force_save: bool,
    }

    /// Arguments editing many indexers.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliIndexerEditArgs {
        /// Indexer ids.
        #[arg(long, required = true, value_delimiter = ',')]
        pub ids: Vec<IndexerId>,
        /// Use the indexers for RSS sync.
        #[arg(long)]
        pub enable_rss: Option<bool>,
        /// Use the indexers for automatic searches.
        #[arg(long)]
        pub enable_automatic_search: Option<bool>,
        /// Use the indexers for interactive searches.
        #[arg(long)]
        pub enable_interactive_search: Option<bool>,
        /// Priority; lower is preferred.
        #[arg(long)]
        pub priority: Option<i32>,
        /// Tag ids, combined as `--apply-tags` says.
        #[arg(long, value_delimiter = ',', requires = "apply_tags")]
        pub tags: Option<Vec<TagId>>,
        /// How `--tags` combine with each indexer's tags.
        #[arg(long, requires = "tags")]
        pub apply_tags: Option<ApplyTags>,
    }

    impl From<CliIndexerEditArgs> for ProviderEdit {
        fn from(args: CliIndexerEditArgs) -> Self {
            Self {
                ids: args.ids.into_iter().map(i32::from).collect(),
                enable_rss: args.enable_rss,
                enable_automatic_search: args.enable_automatic_search,
                enable_interactive_search: args.enable_interactive_search,
                priority: args.priority,
                tags: args.tags,
                apply_tags: args.apply_tags,
                ..Self::default()
            }
        }
    }

    /// Arguments editing many download clients.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliDownloadClientEditArgs {
        /// Download client ids.
        #[arg(long, required = true, value_delimiter = ',')]
        pub ids: Vec<DownloadClientId>,
        /// Enable or disable the download clients.
        #[arg(long)]
        pub enable: Option<bool>,
        /// Priority; lower is preferred.
        #[arg(long)]
        pub priority: Option<i32>,
        /// Remove completed downloads from the clients after import.
        #[arg(long)]
        pub remove_completed_downloads: Option<bool>,
        /// Remove failed downloads from the clients.
        #[arg(long)]
        pub remove_failed_downloads: Option<bool>,
        /// Tag ids, combined as `--apply-tags` says.
        #[arg(long, value_delimiter = ',', requires = "apply_tags")]
        pub tags: Option<Vec<TagId>>,
        /// How `--tags` combine with each download client's tags.
        #[arg(long, requires = "tags")]
        pub apply_tags: Option<ApplyTags>,
    }

    impl From<CliDownloadClientEditArgs> for ProviderEdit {
        fn from(args: CliDownloadClientEditArgs) -> Self {
            Self {
                ids: args.ids.into_iter().map(i32::from).collect(),
                enable: args.enable,
                priority: args.priority,
                remove_completed_downloads: args.remove_completed_downloads,
                remove_failed_downloads: args.remove_failed_downloads,
                tags: args.tags,
                apply_tags: args.apply_tags,
                ..Self::default()
            }
        }
    }

    /// Arguments editing many import lists.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliImportListEditArgs {
        /// Import list ids.
        #[arg(long, required = true, value_delimiter = ',')]
        pub ids: Vec<ImportListId>,
        /// Enable or disable the import lists.
        #[arg(long)]
        pub enable: Option<bool>,
        /// Add the lists' movies automatically.
        #[arg(long)]
        pub enable_auto: Option<bool>,
        /// Root folder the lists add movies to.
        #[arg(long)]
        pub root_folder_path: Option<String>,
        /// Quality profile the lists add movies with.
        #[arg(long)]
        pub quality_profile_id: Option<QualityProfileId>,
        /// Minimum availability the lists add movies with.
        #[arg(long)]
        pub minimum_availability: Option<MovieStatusType>,
        /// Tag ids, combined as `--apply-tags` says.
        #[arg(long, value_delimiter = ',', requires = "apply_tags")]
        pub tags: Option<Vec<TagId>>,
        /// How `--tags` combine with each import list's tags.
        #[arg(long, requires = "tags")]
        pub apply_tags: Option<ApplyTags>,
    }

    impl From<CliImportListEditArgs> for ProviderEdit {
        fn from(args: CliImportListEditArgs) -> Self {
            Self {
                ids: args.ids.into_iter().map(i32::from).collect(),
                enable: args.enable,
                enable_auto: args.enable_auto,
                root_folder_path: args.root_folder_path,
                quality_profile_id: args.quality_profile_id,
                minimum_availability: args.minimum_availability,
                tags: args.tags,
                apply_tags: args.apply_tags,
                ..Self::default()
            }
        }
    }

    impl<K: CatalogueKind> CliOperation for List<K> {
        type Args = NoArgs;

        fn params(_args: &NoArgs, _stdin: &mut dyn Read) -> Result<(), Failure> {
            Ok(())
        }
    }

    impl<K: CatalogueKind> CliOperation for Get<K> {
        type Args = CliProviderIdArgs<ProviderId<K>>;

        fn params(args: &Self::Args, _stdin: &mut dyn Read) -> Result<ProviderId<K>, Failure> {
            Ok(args.id)
        }
    }

    impl<K: CatalogueKind> CliOperation for Schema<K> {
        type Args = CliProviderSchemaArgs;

        fn params(
            args: &CliProviderSchemaArgs,
            _stdin: &mut dyn Read,
        ) -> Result<Option<String>, Failure> {
            Ok(args.implementation.clone())
        }
    }

    impl<K: CatalogueKind> CliOperation for Create<K> {
        type Args = CliProviderBodyArgs;

        fn params(
            args: &CliProviderBodyArgs,
            stdin: &mut dyn Read,
        ) -> Result<Self::Params, Failure> {
            Ok((read_json(&args.file, stdin)?, args.force_save.into()))
        }
    }

    impl<K: CatalogueKind> CliOperation for Update<K> {
        type Args = CliProviderUpdateArgs<ProviderId<K>>;

        fn params(args: &Self::Args, stdin: &mut dyn Read) -> Result<Self::Params, Failure> {
            Ok((
                args.id,
                read_json(&args.file, stdin)?,
                args.force_save.into(),
            ))
        }
    }

    impl<K: CatalogueKind> CliOperation for Delete<K> {
        type Args = CliProviderIdArgs<ProviderId<K>>;

        fn params(args: &Self::Args, _stdin: &mut dyn Read) -> Result<ProviderId<K>, Failure> {
            Ok(args.id)
        }
    }

    impl<K: CatalogueKind> CliOperation for Test<K> {
        type Args = CliProviderIdArgs<ProviderId<K>>;

        fn params(args: &Self::Args, _stdin: &mut dyn Read) -> Result<ProviderId<K>, Failure> {
            Ok(args.id)
        }

        fn failed_check(output: &Value) -> Option<String> {
            (output.get("isValid") == Some(&Value::Bool(false)))
                .then(|| format!("the {} failed its test", K::NOUN))
        }
    }

    impl<K: CatalogueKind> CliOperation for TestAll<K> {
        type Args = NoArgs;

        fn params(_args: &NoArgs, _stdin: &mut dyn Read) -> Result<(), Failure> {
            Ok(())
        }

        fn failed_check(output: &Value) -> Option<String> {
            let results = output.as_array()?;
            let failed = results
                .iter()
                .filter(|result| result.get("isValid") == Some(&Value::Bool(false)))
                .count();
            (failed > 0).then(|| format!("{failed} of {} {} tests failed", results.len(), K::NOUN))
        }
    }

    impl<K: BulkCatalogueKind> CliOperation for BulkEdit<K> {
        type Args = K::CliEditArgs;

        fn params(args: &K::CliEditArgs, _stdin: &mut dyn Read) -> Result<ProviderEdit, Failure> {
            Ok(args.clone().into())
        }
    }

    impl<K: BulkCatalogueKind> CliOperation for BulkDelete<K> {
        type Args = CliProviderIdsArgs<ProviderId<K>>;

        fn params(args: &Self::Args, _stdin: &mut dyn Read) -> Result<Vec<ProviderId<K>>, Failure> {
            Ok(args.ids.clone())
        }
    }
}

#[cfg(feature = "mcp")]
pub use mcp_face::{
    BulkKind, Kind, McpBulkDeleteProvidersArgs, McpBulkEditProvidersArgs, McpCreateProviderArgs,
    McpKindArgs, McpListProvidersArgs, McpProviderArgs, McpProviderSchemaArgs,
    McpUpdateProviderArgs,
};

#[cfg(feature = "mcp")]
mod mcp_face {
    use radarr_core::models::{ApplyTags, MovieStatusType, QualityProfileId, TagId};
    use radarr_core::providers::{
        DownloadClient, ImportList, Indexer, Metadata, Notification, ProviderId, ProviderKind,
    };
    use serde::Deserialize;

    use super::{
        BulkDeleteProviders, BulkEditProviders, ByBulkKind, ByKind, CreateProvider, DeleteProvider,
        GetProvider, GetProviderSchema, ListProviders, ProviderEdit, TestAllProviders,
        TestProvider, UpdateProvider,
    };
    use crate::mcp::{Full, McpOperation, Shown, decode_object};
    use crate::views::{ProviderSummary, ProviderTest, ProviderTestOutcome};
    use crate::{Failure, Items, Receipt};

    /// A provider kind.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
    #[serde(rename_all = "snake_case")]
    pub enum Kind {
        /// Indexers.
        Indexer,
        /// Download clients.
        DownloadClient,
        /// Import lists.
        ImportList,
        /// Notifications.
        Notification,
        /// Metadata consumers.
        Metadata,
    }

    /// A provider kind with bulk edit and bulk delete.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
    #[serde(rename_all = "snake_case")]
    pub enum BulkKind {
        /// Indexers.
        Indexer,
        /// Download clients.
        DownloadClient,
        /// Import lists.
        ImportList,
    }

    /// Arguments listing one kind's providers.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpListProvidersArgs {
        /// Provider kind.
        pub kind: Kind,
        /// Return whole providers instead of the compact view.
        #[serde(default)]
        pub verbose: bool,
    }

    /// Arguments naming one kind.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpKindArgs {
        /// Provider kind.
        pub kind: Kind,
    }

    /// Arguments naming one provider.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpProviderArgs {
        /// Provider kind.
        pub kind: Kind,
        /// Provider id.
        #[schemars(range(min = 1))]
        pub id: i32,
    }

    /// Arguments listing one kind's templates.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpProviderSchemaArgs {
        /// Provider kind.
        pub kind: Kind,
        /// Only this implementation's whole template, matched case-insensitively.
        pub implementation: Option<String>,
        /// Return whole templates instead of the compact view.
        #[serde(default)]
        pub verbose: bool,
    }

    /// Arguments of a new provider.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpCreateProviderArgs {
        /// Provider kind.
        pub kind: Kind,
        /// The whole provider without an id; a secret still `********` is refused.
        pub resource: serde_json::Value,
        /// Save even when Radarr's connection test fails.
        #[serde(default)]
        pub force_save: bool,
    }

    /// Arguments replacing a provider.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpUpdateProviderArgs {
        /// Provider kind.
        pub kind: Kind,
        /// Provider id.
        #[schemars(range(min = 1))]
        pub id: i32,
        /// The whole provider, edited; secrets left `********` keep their stored value.
        pub resource: serde_json::Value,
        /// Save even when Radarr's connection test fails.
        #[serde(default)]
        pub force_save: bool,
    }

    /// Arguments editing many providers of one kind; give only that kind's settings.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpBulkEditProvidersArgs {
        /// Provider kind.
        pub kind: BulkKind,
        /// Provider ids.
        #[schemars(length(min = 1))]
        pub ids: Vec<i32>,
        /// Download clients and import lists: enable or disable them.
        pub enable: Option<bool>,
        /// Indexers: use them for RSS sync.
        pub enable_rss: Option<bool>,
        /// Indexers: use them for automatic searches.
        pub enable_automatic_search: Option<bool>,
        /// Indexers: use them for interactive searches.
        pub enable_interactive_search: Option<bool>,
        /// Indexers and download clients: priority, lower is preferred.
        pub priority: Option<i32>,
        /// Download clients: remove completed downloads after import.
        pub remove_completed_downloads: Option<bool>,
        /// Download clients: remove failed downloads.
        pub remove_failed_downloads: Option<bool>,
        /// Import lists: add their movies automatically.
        pub enable_auto: Option<bool>,
        /// Import lists: root folder they add movies to.
        pub root_folder_path: Option<String>,
        /// Import lists: quality profile they add movies with.
        pub quality_profile_id: Option<QualityProfileId>,
        /// Import lists: minimum availability they add movies with.
        pub minimum_availability: Option<MovieStatusType>,
        /// Tag ids, combined as `apply_tags` says; give both or neither.
        pub tags: Option<Vec<TagId>>,
        /// How `tags` combine with each provider's tags.
        pub apply_tags: Option<ApplyTags>,
    }

    /// Arguments deleting many providers of one kind.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpBulkDeleteProvidersArgs {
        /// Provider kind.
        pub kind: BulkKind,
        /// Provider ids.
        #[schemars(length(min = 1))]
        pub ids: Vec<i32>,
    }

    fn id<K: ProviderKind>(id: i32) -> Result<ProviderId<K>, Failure> {
        Ok(ProviderId::<K>::try_from(id)?)
    }

    fn ids<K: ProviderKind>(ids: &[i32]) -> Result<Vec<ProviderId<K>>, Failure> {
        ids.iter().map(|&value| id::<K>(value)).collect()
    }

    /// The kind's value of `$build`, run with the kind's type as `$k`.
    macro_rules! by_kind {
        ($kind:expr, |$k:ident| $build:expr) => {
            match $kind {
                Kind::Indexer => {
                    type $k = Indexer;
                    ByKind::Indexer($build)
                }
                Kind::DownloadClient => {
                    type $k = DownloadClient;
                    ByKind::DownloadClient($build)
                }
                Kind::ImportList => {
                    type $k = ImportList;
                    ByKind::ImportList($build)
                }
                Kind::Notification => {
                    type $k = Notification;
                    ByKind::Notification($build)
                }
                Kind::Metadata => {
                    type $k = Metadata;
                    ByKind::Metadata($build)
                }
            }
        };
        ($kind:expr, $value:expr) => {
            match $kind {
                Kind::Indexer => ByKind::Indexer($value),
                Kind::DownloadClient => ByKind::DownloadClient($value),
                Kind::ImportList => ByKind::ImportList($value),
                Kind::Notification => ByKind::Notification($value),
                Kind::Metadata => ByKind::Metadata($value),
            }
        };
    }

    /// [`by_kind!`] for a bulk-capable kind.
    macro_rules! by_bulk_kind {
        ($kind:expr, |$k:ident| $build:expr) => {
            match $kind {
                BulkKind::Indexer => {
                    type $k = Indexer;
                    ByBulkKind::Indexer($build)
                }
                BulkKind::DownloadClient => {
                    type $k = DownloadClient;
                    ByBulkKind::DownloadClient($build)
                }
                BulkKind::ImportList => {
                    type $k = ImportList;
                    ByBulkKind::ImportList($build)
                }
            }
        };
        ($kind:expr, $value:expr) => {
            match $kind {
                BulkKind::Indexer => ByBulkKind::Indexer($value),
                BulkKind::DownloadClient => ByBulkKind::DownloadClient($value),
                BulkKind::ImportList => ByBulkKind::ImportList($value),
            }
        };
    }

    /// Applies `$shape` to the value whatever its kind.
    macro_rules! shaped {
        ($output:expr, |$value:ident| $shape:expr) => {
            match $output {
                ByKind::Indexer($value) => ByKind::Indexer($shape),
                ByKind::DownloadClient($value) => ByKind::DownloadClient($shape),
                ByKind::ImportList($value) => ByKind::ImportList($shape),
                ByKind::Notification($value) => ByKind::Notification($shape),
                ByKind::Metadata($value) => ByKind::Metadata($shape),
            }
        };
    }

    /// The one value whatever its kind, when every kind has the same type.
    macro_rules! any_kind {
        ($output:expr) => {
            match $output {
                ByKind::Indexer(value)
                | ByKind::DownloadClient(value)
                | ByKind::ImportList(value)
                | ByKind::Notification(value)
                | ByKind::Metadata(value) => value,
            }
        };
    }

    /// One kind's compact or whole providers.
    type Listed<R> = Items<Shown<ProviderSummary, R>>;

    /// `$wrap` applied to each kind's resource type.
    macro_rules! per_kind {
        ($wrap:ident) => {
            ByKind<
                $wrap<<Indexer as ProviderKind>::Resource>,
                $wrap<<DownloadClient as ProviderKind>::Resource>,
                $wrap<<ImportList as ProviderKind>::Resource>,
                $wrap<<Notification as ProviderKind>::Resource>,
                $wrap<<Metadata as ProviderKind>::Resource>,
            >
        };
    }

    /// `$wrap` applied to each bulk-capable kind's resource type.
    macro_rules! per_bulk_kind {
        ($wrap:ident) => {
            ByBulkKind<
                $wrap<<Indexer as ProviderKind>::Resource>,
                $wrap<<DownloadClient as ProviderKind>::Resource>,
                $wrap<<ImportList as ProviderKind>::Resource>,
            >
        };
    }

    impl McpOperation for ListProviders {
        type Args = McpListProvidersArgs;
        type Shape = bool;
        type Result = per_kind!(Listed);

        fn params(args: McpListProvidersArgs) -> Result<(Self::Params, bool), Failure> {
            Ok((by_kind!(args.kind, ()), args.verbose))
        }

        fn result(output: Self::Output, verbose: bool) -> Self::Result {
            shaped!(output, |providers| Items::from(providers)
                .map(|provider| Shown::of(provider, verbose)))
        }
    }

    impl McpOperation for GetProvider {
        type Args = McpProviderArgs;
        type Shape = ();
        type Result = per_kind!(Full);

        fn params(args: McpProviderArgs) -> Result<(Self::Params, ()), Failure> {
            Ok((by_kind!(args.kind, |K| id::<K>(args.id)?), ()))
        }

        fn result(output: Self::Output, (): ()) -> Self::Result {
            shaped!(output, |provider| Full(provider))
        }
    }

    impl McpOperation for GetProviderSchema {
        type Args = McpProviderSchemaArgs;
        type Shape = bool;
        type Result = per_kind!(Listed);

        fn params(args: McpProviderSchemaArgs) -> Result<(Self::Params, bool), Failure> {
            let whole = args.verbose || args.implementation.is_some();
            let implementation = args.implementation;
            Ok((by_kind!(args.kind, implementation), whole))
        }

        fn result(output: Self::Output, whole: bool) -> Self::Result {
            shaped!(output, |templates| Items::from(templates)
                .map(|template| Shown::of(template, whole)))
        }
    }

    impl McpOperation for CreateProvider {
        type Args = McpCreateProviderArgs;
        type Shape = ();
        type Result = per_kind!(Full);

        fn params(args: McpCreateProviderArgs) -> Result<(Self::Params, ()), Failure> {
            let force = args.force_save.into();
            let resource = args.resource;
            Ok((
                by_kind!(args.kind, (decode_object("resource", resource)?, force)),
                (),
            ))
        }

        fn result(output: Self::Output, (): ()) -> Self::Result {
            shaped!(output, |provider| Full(provider))
        }
    }

    impl McpOperation for UpdateProvider {
        type Args = McpUpdateProviderArgs;
        type Shape = ();
        type Result = per_kind!(Full);

        fn params(args: McpUpdateProviderArgs) -> Result<(Self::Params, ()), Failure> {
            let force = args.force_save.into();
            let resource = args.resource;
            Ok((
                by_kind!(args.kind, |K| (
                    id::<K>(args.id)?,
                    decode_object("resource", resource)?,
                    force
                )),
                (),
            ))
        }

        fn result(output: Self::Output, (): ()) -> Self::Result {
            shaped!(output, |provider| Full(provider))
        }
    }

    impl McpOperation for DeleteProvider {
        type Args = McpProviderArgs;
        type Shape = ();
        type Result = Receipt;

        fn params(args: McpProviderArgs) -> Result<(Self::Params, ()), Failure> {
            Ok((by_kind!(args.kind, |K| id::<K>(args.id)?), ()))
        }

        fn result(output: Self::Output, (): ()) -> Receipt {
            any_kind!(output)
        }
    }

    impl McpOperation for TestProvider {
        type Args = McpProviderArgs;
        type Shape = ();
        type Result = ProviderTest;

        fn params(args: McpProviderArgs) -> Result<(Self::Params, ()), Failure> {
            Ok((by_kind!(args.kind, |K| id::<K>(args.id)?), ()))
        }

        fn result(output: Self::Output, (): ()) -> ProviderTest {
            any_kind!(output)
        }
    }

    impl McpOperation for TestAllProviders {
        type Args = McpKindArgs;
        type Shape = ();
        type Result = Items<ProviderTestOutcome>;

        fn params(args: McpKindArgs) -> Result<(Self::Params, ()), Failure> {
            Ok((by_kind!(args.kind, ()), ()))
        }

        fn result(output: Self::Output, (): ()) -> Items<ProviderTestOutcome> {
            Items::from(any_kind!(output))
        }
    }

    impl McpOperation for BulkEditProviders {
        type Args = McpBulkEditProvidersArgs;
        type Shape = ();
        type Result = per_bulk_kind!(Listed);

        fn params(args: McpBulkEditProvidersArgs) -> Result<(Self::Params, ()), Failure> {
            let kind = args.kind;
            let edit = ProviderEdit {
                ids: args.ids,
                enable: args.enable,
                enable_rss: args.enable_rss,
                enable_automatic_search: args.enable_automatic_search,
                enable_interactive_search: args.enable_interactive_search,
                priority: args.priority,
                remove_completed_downloads: args.remove_completed_downloads,
                remove_failed_downloads: args.remove_failed_downloads,
                enable_auto: args.enable_auto,
                root_folder_path: args.root_folder_path,
                quality_profile_id: args.quality_profile_id,
                minimum_availability: args.minimum_availability,
                tags: args.tags,
                apply_tags: args.apply_tags,
            };
            Ok((by_bulk_kind!(kind, edit), ()))
        }

        fn result(output: Self::Output, (): ()) -> Self::Result {
            match output {
                ByBulkKind::Indexer(providers) => {
                    ByBulkKind::Indexer(Items::from(providers).map(|p| Shown::of(p, false)))
                }
                ByBulkKind::DownloadClient(providers) => {
                    ByBulkKind::DownloadClient(Items::from(providers).map(|p| Shown::of(p, false)))
                }
                ByBulkKind::ImportList(providers) => {
                    ByBulkKind::ImportList(Items::from(providers).map(|p| Shown::of(p, false)))
                }
            }
        }
    }

    impl McpOperation for BulkDeleteProviders {
        type Args = McpBulkDeleteProvidersArgs;
        type Shape = ();
        type Result = Receipt;

        fn params(args: McpBulkDeleteProvidersArgs) -> Result<(Self::Params, ()), Failure> {
            Ok((by_bulk_kind!(args.kind, |K| ids::<K>(&args.ids)?), ()))
        }

        fn result(output: Self::Output, (): ()) -> Receipt {
            match output {
                ByBulkKind::Indexer(receipt)
                | ByBulkKind::DownloadClient(receipt)
                | ByBulkKind::ImportList(receipt) => receipt,
            }
        }
    }
}
