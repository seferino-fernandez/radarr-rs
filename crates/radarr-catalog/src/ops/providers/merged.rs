//! The merged provider operations: one per verb, which runs the operation of
//! the kind its input names.

use radarr_core::RadarrClient;
use radarr_core::providers::{DownloadClient, ImportList, Indexer, Metadata, Notification};

use super::{BulkDelete, BulkEdit, Create, Delete, Get, List, Schema, Test, TestAll, Update};
use crate::macros::one_of;
use crate::{Operation, Policy, Spec, views};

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
/// the kind on the output; `dispatch!($op::$method, $params)` calls one of its
/// other functions with the parameters.
macro_rules! dispatch {
    ($op:ident::$method:ident, $params:ident) => {
        match $params {
            ByKind::Indexer(p) => $op::<Indexer>::$method(p),
            ByKind::DownloadClient(p) => $op::<DownloadClient>::$method(p),
            ByKind::ImportList(p) => $op::<ImportList>::$method(p),
            ByKind::Notification(p) => $op::<Notification>::$method(p),
            ByKind::Metadata(p) => $op::<Metadata>::$method(p),
        }
    };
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
    ($op:ident::$method:ident, $params:ident) => {
        match $params {
            ByBulkKind::Indexer(p) => $op::<Indexer>::$method(p),
            ByBulkKind::DownloadClient(p) => $op::<DownloadClient>::$method(p),
            ByBulkKind::ImportList(p) => $op::<ImportList>::$method(p),
        }
    };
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

            fn target(params: &Self::Params) -> Option<String> {
                $dispatch!($op::target, params)
            }

            fn check(params: &Self::Params) -> radarr_core::Result<()> {
                $dispatch!($op::check, params)
            }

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
        "List the configured indexers, download clients, import lists, notifications or metadata consumers, by kind, as compact summaries unless verbose.",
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
        "Get one provider of the given kind by id, with all its fields; Radarr shows a stored password or API key as ********.",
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
        "Replace a provider by id with the whole object from radarr_get_provider, edited; a password or API key left as ******** keeps its stored value. Radarr tests the connection first unless force_save.",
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
        "Change settings or tags of many indexers, download clients or import lists by id; give only the settings of that kind, omitted settings stay as they are. Returns them as compact summaries.",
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
