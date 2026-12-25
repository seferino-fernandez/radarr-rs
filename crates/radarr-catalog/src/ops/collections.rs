//! TMDB collections and how their movies are added.

use radarr_core::models::{CollectionId, CollectionResource, CollectionUpdateResource, TmdbId};
#[cfg(any(feature = "cli", feature = "mcp"))]
use radarr_core::models::{MovieStatusType, QualityProfileId};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::read_json;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, Shown, decode_object};
use crate::operation::{needs_change, needs_ids};
#[cfg(feature = "mcp")]
use crate::views::CollectionSummary;
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "collections";

/// A list item: the compact collection, or the whole collection when verbose.
#[cfg(feature = "mcp")]
type Collection = Shown<CollectionSummary, CollectionResource>;

args! {
    /// Arguments of a collection list.
    pub struct ListCollectionsArgs {
        /// Only the collection with this TMDB id.
        #[cfg_attr(feature = "cli", arg(long))]
        pub tmdb_id: Option<TmdbId>,
        /// Return whole collections instead of the compact view.
        #[cfg_attr(feature = "cli", arg(skip))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub verbose: bool,
    }
}

args! {
    /// Arguments naming one collection.
    pub struct CollectionIdArgs {
        /// Collection id.
        pub id: CollectionId,
    }
}

/// CLI arguments of `collections update`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateCollectionArgs {
    /// Collection id.
    pub id: CollectionId,
    /// JSON file with the whole collection, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of `radarr_update_collection`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateCollectionArgs {
    /// Collection id.
    pub id: CollectionId,
    /// The whole collection from `radarr_get_collection`, edited.
    pub resource: serde_json::Value,
}

args! {
    /// Arguments changing many collections at once; omitted settings stay as they are.
    pub struct BulkEditCollectionsArgs {
        /// Collection ids to edit.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<CollectionId>,
        /// Monitor or unmonitor the collections.
        #[cfg_attr(feature = "cli", arg(long))]
        pub monitored: Option<bool>,
        /// Monitor or unmonitor the collections' movies.
        #[cfg_attr(feature = "cli", arg(long))]
        pub monitor_movies: Option<bool>,
        /// Search for movies as they are added.
        #[cfg_attr(feature = "cli", arg(long))]
        pub search_on_add: Option<bool>,
        /// Quality profile id added movies get.
        #[cfg_attr(feature = "cli", arg(long))]
        pub quality_profile_id: Option<QualityProfileId>,
        /// Root folder path added movies go in.
        #[cfg_attr(feature = "cli", arg(long))]
        pub root_folder_path: Option<String>,
        /// When added movies count as available to search for.
        #[cfg_attr(feature = "cli", arg(long))]
        pub minimum_availability: Option<MovieStatusType>,
        /// Return whole collections instead of the compact view.
        #[cfg_attr(feature = "cli", arg(skip))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub verbose: bool,
    }
}

/// Lists TMDB collections.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = Option<TmdbId>;
    type Output = Vec<Received<CollectionResource>>;
    const SPEC: Spec = Spec::new(
        "list_collections",
        "List collections",
        "List the TMDB collections of library movies",
        Policy::READ,
        views::COLLECTIONS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_collections",
        "List TMDB collections as compact summaries unless verbose; tmdb_id narrows to one.",
    );

    async fn call(
        client: &RadarrClient,
        tmdb_id: Option<TmdbId>,
    ) -> radarr_core::Result<Vec<Received<CollectionResource>>> {
        client.collections().list(tmdb_id).await
    }
}

cli!(List, ListCollectionsArgs, |args| Ok(args.tmdb_id));
mcp!(
    List, ListCollectionsArgs => Items<Collection>,
    |args| Ok((args.tmdb_id, args.verbose)),
    |output, verbose: bool| Items::from(output).map(|collection| Shown::of(collection, verbose)),
);

/// Shows one collection.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = CollectionId;
    type Output = Received<CollectionResource>;
    const SPEC: Spec = Spec::new(
        "get_collection",
        "Get collection",
        "Show one TMDB collection",
        Policy::READ,
        views::COLLECTION,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_collection",
        "Get one collection by id, whole, with its movies.",
    );

    async fn call(
        client: &RadarrClient,
        id: CollectionId,
    ) -> radarr_core::Result<Received<CollectionResource>> {
        client.collections().get(id).await
    }
}

cli!(Get, CollectionIdArgs, |args| Ok(args.id));
mcp!(
    Get, CollectionIdArgs => Full<CollectionResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Replaces a collection.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (CollectionId, CollectionResource);
    type Output = Received<CollectionResource>;
    const SPEC: Spec = Spec::new(
        "update_collection",
        "Update collection",
        "Replace a TMDB collection with a JSON body",
        Policy::CLOSED_UPDATE,
        views::COLLECTION,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_collection",
        "Replace a collection by id with the whole object from radarr_get_collection, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, collection): (CollectionId, CollectionResource),
    ) -> radarr_core::Result<Received<CollectionResource>> {
        client.collections().update(id, collection).await
    }
}

cli!(Update, CliUpdateCollectionArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateCollectionArgs => Full<CollectionResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Changes many collections at once.
#[derive(Debug)]
pub struct BulkEdit;

impl Operation for BulkEdit {
    type Params = CollectionUpdateResource;
    type Output = Vec<Received<CollectionResource>>;
    const SPEC: Spec = Spec::new(
        "bulk_edit_collections",
        "Bulk edit collections",
        "Change monitoring and how movies are added for many collections",
        Policy::CLOSED_UPDATE,
        views::COLLECTIONS,
    )
    .cli(GROUP, "bulk-edit")
    .mcp(
        "radarr_bulk_edit_collections",
        "Change monitoring, search-on-add, quality profile, root folder or availability of many collections by id; omitted settings stay as they are.",
    );

    fn check(update: &CollectionUpdateResource) -> radarr_core::Result<()> {
        needs_ids(
            "ids",
            update.collection_ids.as_deref().unwrap_or_default(),
            "collection to edit",
        )?;
        needs_change(
            update.monitored.is_some()
                || update.monitor_movies.is_some()
                || update.search_on_add.is_some()
                || update.quality_profile_id.is_some()
                || update.root_folder_path.is_some()
                || update.minimum_availability.is_some(),
        )
    }

    async fn call(
        client: &RadarrClient,
        update: CollectionUpdateResource,
    ) -> radarr_core::Result<Vec<Received<CollectionResource>>> {
        Self::check(&update)?;
        client.collections().bulk_edit(update).await
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<BulkEditCollectionsArgs> for CollectionUpdateResource {
    fn from(args: BulkEditCollectionsArgs) -> Self {
        Self {
            collection_ids: Some(args.ids),
            monitored: args.monitored,
            monitor_movies: args.monitor_movies,
            search_on_add: args.search_on_add,
            quality_profile_id: args.quality_profile_id,
            root_folder_path: args.root_folder_path,
            minimum_availability: args.minimum_availability,
            ..Self::default()
        }
    }
}

cli!(BulkEdit, BulkEditCollectionsArgs, |args| Ok(args.into()));
mcp!(
    BulkEdit, BulkEditCollectionsArgs => Items<Collection>,
    |args| {
        let verbose = args.verbose;
        Ok((args.into(), verbose))
    },
    |output, verbose: bool| Items::from(output).map(|collection| Shown::of(collection, verbose)),
);
