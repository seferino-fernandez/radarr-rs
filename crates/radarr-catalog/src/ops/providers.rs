//! Indexers, download clients, import lists, notifications and metadata
//! consumers.
//!
//! Every verb is declared once, generic over the core [`ProviderKind`]. The
//! CLI gets one command group per kind from the generic operations; the MCP
//! server gets one tool per verb, keyed by `kind`, from the merged
//! operations that dispatch to them.

mod bulk;
#[cfg(feature = "cli")]
mod cli_face;
#[cfg(feature = "mcp")]
mod mcp_face;
mod merged;
mod operations;

use radarr_core::providers::{
    DownloadClient, ImportList, Indexer, Metadata, Notification, ProviderKind,
};

use crate::{Policy, Spec, View};

pub use bulk::{BulkCatalogueKind, BulkVerbs, ProviderEdit};
#[cfg(feature = "cli")]
pub use cli_face::{
    CliDownloadClientEditArgs, CliImportListEditArgs, CliIndexerEditArgs, CliProviderBodyArgs,
    CliProviderIdArgs, CliProviderIdsArgs, CliProviderSchemaArgs, CliProviderUpdateArgs,
};
#[cfg(feature = "mcp")]
pub use mcp_face::{
    BulkKind, Kind, McpBulkDeleteProvidersArgs, McpBulkEditProvidersArgs, McpCreateProviderArgs,
    McpKindArgs, McpListProvidersArgs, McpProviderArgs, McpProviderSchemaArgs,
    McpUpdateProviderArgs,
};
pub use merged::{
    BulkDeleteProviders, BulkEditProviders, ByBulkKind, ByKind, CreateProvider, DeleteProvider,
    GetProvider, GetProviderSchema, ListProviders, TestAllProviders, TestProvider, UpdateProvider,
};
pub use operations::{
    BulkDelete, BulkEdit, Create, Delete, Get, List, Schema, Templates, Test, TestAll, Update,
};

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

/// A provider kind as the catalogue names it.
pub trait CatalogueKind: ProviderKind + Send + Sync + 'static {
    /// CLI command group.
    const GROUP: &'static str;
    /// Receipt key of the kind's ids, such as `indexerIds`.
    const IDS_KEY: &'static str;
    /// Names and help of the kind's operations.
    const VERBS: Verbs;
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
                    about: concat!("Show one ", $one),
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
                        "Save the template that `radarr ", $group, " schema --implementation <NAME> -o json` prints, then ",
                        "give it a name and fill in the real values: a field still holding `********` is refused ",
                        "before any request."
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
                        "Start from `radarr ", $group, " get <ID> -o json`. Radarr shows a stored password or API key ",
                        "as `********`; leave it in place to keep the stored value."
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
