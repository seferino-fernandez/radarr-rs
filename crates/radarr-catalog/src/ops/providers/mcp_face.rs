//! The MCP arguments of the merged provider operations, keyed by `kind`.

use radarr_core::models::{ApplyTags, MovieStatusType, QualityProfileId, TagId};
use radarr_core::providers::{
    DownloadClient, ImportList, Indexer, Metadata, Notification, ProviderId, ProviderKind,
};
use serde::Deserialize;

use super::bulk::provider_id;
use super::{
    BulkDeleteProviders, BulkEditProviders, ByBulkKind, ByKind, CreateProvider, DeleteProvider,
    GetProvider, GetProviderSchema, ListProviders, ProviderEdit, TestAllProviders, TestProvider,
    UpdateProvider,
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
    /// The whole provider, edited; a password or API key left `********` keeps its stored value.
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
    Ok(provider_id::<K>("id", id)?)
}

fn ids<K: ProviderKind>(ids: &[i32]) -> Result<Vec<ProviderId<K>>, Failure> {
    ids.iter()
        .map(|&id| Ok(provider_id::<K>("ids", id)?))
        .collect()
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
