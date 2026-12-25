//! Blocklisted releases.

use radarr_core::RadarrClient;
use radarr_core::client::{BlocklistQuery, Paging};
use radarr_core::models::{BlocklistId, BlocklistResource, MovieId};

#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, WholeListPageArgs};
use crate::items::newest_first;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{NoArgs as McpNoArgs, PageNumber, PageSize, Shown, paging};
#[cfg(feature = "mcp")]
use crate::views::BlocklistSummary;
use crate::{Items, Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "blocklist";

/// What [`List`] reads: one movie's blocklist or everyone's, newest first.
#[derive(Clone, Debug, Default)]
pub struct ListBlocklist {
    /// Only this movie's blocklisted releases.
    pub movie_id: Option<MovieId>,
    /// The page, sorted newest first by date unless it names a sort. With no
    /// page or size, returns every record only when `movie_id` is set.
    pub paging: Paging,
}

/// CLI arguments of `blocklist list`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliListBlocklistArgs {
    /// Only this movie's blocklisted releases.
    #[arg(long)]
    pub movie_id: Option<MovieId>,
    /// The page.
    #[command(flatten)]
    pub page: WholeListPageArgs,
}

/// MCP arguments of `radarr_list_blocklist`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpListBlocklistArgs {
    /// Only this movie's blocklisted releases.
    pub movie_id: Option<MovieId>,
    /// Page to return.
    #[serde(default)]
    pub page: PageNumber,
    /// Entries per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Return whole entries instead of the compact view.
    #[serde(default)]
    pub verbose: bool,
}

args! {
    /// Arguments naming one blocklist entry.
    pub struct BlocklistIdArgs {
        /// Blocklist entry id.
        pub id: BlocklistId,
    }
}

/// Lists blocklisted releases, newest first.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ListBlocklist;
    type Output = Items<BlocklistResource>;
    const SPEC: Spec = Spec::new(
        "list_blocklist",
        "List blocklist",
        "List blocklisted releases, newest first",
        Policy::READ,
        views::BLOCKLIST_PAGE,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_blocklist",
        "List blocklisted releases newest first, one page at a time; movie_id narrows to one movie. Compact unless verbose.",
    );

    async fn call(
        client: &RadarrClient,
        params: ListBlocklist,
    ) -> radarr_core::Result<Items<BlocklistResource>> {
        let ListBlocklist { movie_id, paging } = params;
        if let Some(movie_id) = movie_id {
            let entries = client.blocklist().for_movie(movie_id).await?;
            return Ok(Items::cut(entries, &paging));
        }
        let page = client
            .blocklist()
            .list(newest_first(paging), BlocklistQuery::default())
            .await?;
        Ok(Items::from_page(page))
    }
}

cli!(List, CliListBlocklistArgs, |args| Ok(ListBlocklist {
    movie_id: args.movie_id,
    paging: if args.movie_id.is_some() {
        args.page.paging()
    } else {
        args.page.paged()
    },
}));
mcp!(
    List, McpListBlocklistArgs => Items<Shown<BlocklistSummary, BlocklistResource>>,
    |args| Ok((
        ListBlocklist {
            movie_id: args.movie_id,
            paging: paging(args.page, args.page_size),
        },
        args.verbose,
    )),
    |output, verbose: bool| output.map(|entry| Shown::of(entry, verbose)),
);

/// Removes one release from the blocklist.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = BlocklistId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "remove_blocklist_item",
        "Remove blocklist item",
        "Remove one release from the blocklist, so it can be grabbed again",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_remove_blocklist_item",
        "Remove one release from the blocklist by entry id, so it can be grabbed again.",
    );

    fn target(id: &BlocklistId) -> Option<String> {
        Some(format!("Remove blocklist item {id}"))
    }

    async fn call(client: &RadarrClient, id: BlocklistId) -> radarr_core::Result<Receipt> {
        client.blocklist().delete(id).await?;
        Ok(Receipt::ids("delete", "blocklistIds", [id]))
    }
}

cli!(Delete, BlocklistIdArgs, |args| Ok(args.id));
mcp!(
    Delete, BlocklistIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Empties the blocklist.
#[derive(Debug)]
pub struct Clear;

impl Operation for Clear {
    type Params = ();
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "clear_blocklist",
        "Clear blocklist",
        "Remove every release from the blocklist",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "clear")
    .mcp(
        "radarr_clear_blocklist",
        "Remove every release from the blocklist; returns how many were removed.",
    );

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Receipt> {
        let cleared = client.blocklist().clear().await?;
        Ok(Receipt::count("clear", cleared))
    }
}

cli!(Clear, CliNoArgs, |_args| Ok(()));
mcp!(
    Clear, McpNoArgs => Receipt,
    |_args| Ok(((), ())),
    |output, _shape: ()| output,
);
