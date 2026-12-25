//! The download queue.

use radarr_core::client::{Paging, QueueQuery, QueueRemoval};
#[cfg(any(feature = "cli", feature = "mcp"))]
use radarr_core::models::{DownloadProtocol, MovieId, QueueStatus};
use radarr_core::models::{Page, QueueItemId, QueueResource, QueueStatusResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, PageArgs};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs, PageNumber, PageSize, ShownPage, paging};
use crate::operation::needs_ids;
use crate::question::{listed, named};
#[cfg(feature = "mcp")]
use crate::views::QueueItemSummary;
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "queue";

/// What [`List`] reads: filters and the page.
#[derive(Clone, Debug, Default)]
pub struct ListQueue {
    /// Filters Radarr applies.
    pub query: QueueQuery,
    /// The page.
    pub paging: Paging,
}

/// What [`Delete`] removes, and how.
#[derive(Clone, Debug)]
pub struct RemoveQueueItems {
    /// The queue items.
    pub ids: Vec<QueueItemId>,
    /// What happens to the downloads.
    pub removal: QueueRemoval,
}

/// CLI arguments of `queue list`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliListQueueArgs {
    /// Only downloads of these movies.
    #[arg(long, value_delimiter = ',')]
    pub movie_ids: Vec<MovieId>,
    /// Only downloads in these states.
    #[arg(long, value_delimiter = ',')]
    pub status: Vec<QueueStatus>,
    /// Only usenet or only torrent downloads.
    #[arg(long)]
    pub protocol: Option<DownloadProtocol>,
    /// Include downloads Radarr cannot match to a movie.
    #[arg(long)]
    pub include_unknown_movie_items: bool,
    /// The page.
    #[command(flatten)]
    pub page: PageArgs,
}

/// MCP arguments of `radarr_list_queue`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpListQueueArgs {
    /// Only downloads of these movies.
    #[serde(default)]
    pub movie_ids: Vec<MovieId>,
    /// Only downloads in these states.
    #[serde(default)]
    pub status: Vec<QueueStatus>,
    /// Only usenet or only torrent downloads.
    pub protocol: Option<DownloadProtocol>,
    /// Include downloads Radarr cannot match to a movie.
    #[serde(default)]
    pub include_unknown_movie_items: bool,
    /// Page to return.
    #[serde(default)]
    pub page: PageNumber,
    /// Queue items per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Return whole queue items instead of the compact view.
    #[serde(default)]
    pub verbose: bool,
}

args! {
    /// Arguments removing queue items.
    pub struct RemoveQueueItemsArgs {
        /// Queue item ids.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<QueueItemId>,
        /// Delete the downloads from the download client too; `true` when omitted.
        #[cfg_attr(feature = "cli", arg(long))]
        pub remove_from_client: Option<bool>,
        /// Blocklist the releases, so they are not grabbed again.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub blocklist: bool,
        /// Do not search for replacements.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub skip_redownload: bool,
        /// Move the downloads to the post-import category; only applies while they stay in the client.
        #[cfg_attr(feature = "cli", arg(long))]
        pub change_category: Option<bool>,
    }
}

args! {
    /// Arguments naming queue items.
    pub struct QueueItemIdsArgs {
        /// Queue item ids.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<QueueItemId>,
    }
}

/// Lists the download queue.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ListQueue;
    type Output = Received<Page<QueueResource>>;
    const SPEC: Spec = Spec::new(
        "list_queue",
        "List queue",
        "List the download queue",
        Policy::READ,
        views::QUEUE_PAGE,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_queue",
        "List the download queue, one page at a time, as compact summaries unless verbose.",
    );

    async fn call(
        client: &RadarrClient,
        params: ListQueue,
    ) -> radarr_core::Result<Received<Page<QueueResource>>> {
        client.queue().list(params.paging, params.query).await
    }
}

cli!(List, CliListQueueArgs, |args| Ok(ListQueue {
    query: QueueQuery {
        movie_ids: args.movie_ids,
        status: args.status,
        protocol: args.protocol,
        include_unknown_movie_items: args.include_unknown_movie_items.then_some(true),
        ..QueueQuery::default()
    },
    paging: args.page.paging(),
}));
mcp!(
    List, McpListQueueArgs => ShownPage<QueueItemSummary, QueueResource>,
    |args| Ok((
        ListQueue {
            query: QueueQuery {
                movie_ids: args.movie_ids,
                status: args.status,
                protocol: args.protocol,
                include_unknown_movie_items: args.include_unknown_movie_items.then_some(true),
                ..QueueQuery::default()
            },
            paging: paging(args.page, args.page_size),
        },
        args.verbose,
    )),
    |output, verbose: bool| ShownPage::of(output, verbose),
);

/// Shows the queue's counts.
#[derive(Debug)]
pub struct Status;

impl Operation for Status {
    type Params = ();
    type Output = Received<QueueStatusResource>;
    const SPEC: Spec = Spec::new(
        "get_queue_status",
        "Get queue status",
        "Show how many downloads are queued and whether any have errors or warnings",
        Policy::READ,
        views::QUEUE_STATUS,
    )
    .cli(GROUP, "status")
    .mcp(
        "radarr_get_queue_status",
        "Get the queue's counts and whether any download has errors or warnings.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Received<QueueStatusResource>> {
        client.queue().status().await
    }
}

cli!(Status, CliNoArgs, |_args| Ok(()));
mcp!(
    Status, McpNoArgs => Full<QueueStatusResource>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Full(output),
);

/// Removes items from the queue.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = RemoveQueueItems;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "remove_queue_items",
        "Remove queue items",
        "Remove downloads from the queue, optionally blocklisting them",
        Policy::EXTERNAL_DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_remove_queue_items",
        "Remove downloads from the queue by id, deleting them from the download client unless remove_from_client is false; blocklist keeps the releases from being grabbed again.",
    );

    fn target(remove: &RemoveQueueItems) -> Option<String> {
        let RemoveQueueItems { ids, removal } = remove;
        let (its, download, release) = if ids.len() == 1 {
            ("its", "download", "release")
        } else {
            ("their", "downloads", "releases")
        };
        let mut effects = vec![format!("Remove {}", named("queue item", ids))];
        effects.push(if removal.remove_from_client {
            format!("delete {its} {download} from the download client")
        } else if removal.change_category == Some(true) {
            format!("move {its} {download} to the post-import category")
        } else {
            format!("leave {its} {download} in the download client")
        });
        if removal.blocklist {
            let search = if removal.skip_redownload {
                " without searching for a replacement"
            } else {
                ", letting Radarr search for a replacement"
            };
            effects.push(format!("blocklist {its} {release}{search}"));
        }
        Some(listed(&effects))
    }

    fn check(remove: &RemoveQueueItems) -> radarr_core::Result<()> {
        needs_ids("ids", &remove.ids, "queue item to remove")
    }

    async fn call(client: &RadarrClient, remove: RemoveQueueItems) -> radarr_core::Result<Receipt> {
        Self::check(&remove)?;
        match remove.ids.as_slice() {
            [id] => client.queue().delete(*id, remove.removal).await?,
            _ => {
                client
                    .queue()
                    .bulk_delete(remove.ids.clone(), remove.removal)
                    .await?;
            }
        }
        Ok(Receipt::ids("delete", "queueItemIds", remove.ids))
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<RemoveQueueItemsArgs> for RemoveQueueItems {
    fn from(args: RemoveQueueItemsArgs) -> Self {
        Self {
            ids: args.ids,
            removal: QueueRemoval {
                remove_from_client: args.remove_from_client.unwrap_or(true),
                blocklist: args.blocklist,
                skip_redownload: args.skip_redownload,
                change_category: args.change_category,
            },
        }
    }
}

cli!(Delete, RemoveQueueItemsArgs, |args| Ok(args.into()));
mcp!(
    Delete, RemoveQueueItemsArgs => Receipt,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| output,
);

/// Forces pending queue items to download now.
#[derive(Debug)]
pub struct Grab;

impl Operation for Grab {
    type Params = Vec<QueueItemId>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "grab_queue_items",
        "Grab queue items",
        "Send pending or delayed queue items to the download client now",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "grab")
    .mcp(
        "radarr_grab_queue_items",
        "Send pending or delayed queue items to the download client now, by id.",
    );

    fn check(ids: &Vec<QueueItemId>) -> radarr_core::Result<()> {
        needs_ids("ids", ids, "queue item to grab")
    }

    async fn call(client: &RadarrClient, ids: Vec<QueueItemId>) -> radarr_core::Result<Receipt> {
        Self::check(&ids)?;
        match ids.as_slice() {
            [id] => client.queue().grab(*id).await?,
            _ => client.queue().bulk_grab(ids.clone()).await?,
        }
        Ok(Receipt::ids("grab", "queueItemIds", ids))
    }
}

cli!(Grab, QueueItemIdsArgs, |args| Ok(args.ids));
mcp!(
    Grab, QueueItemIdsArgs => Receipt,
    |args| Ok((args.ids, ())),
    |output, _shape: ()| output,
);
