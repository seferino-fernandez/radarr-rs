//! Grab, import and delete history.

use radarr_core::RadarrClient;
use radarr_core::client::{HistoryQuery, MovieHistoryQuery, Paging};
use radarr_core::models::{HistoryId, HistoryResource, MovieHistoryEventType, MovieId};

#[cfg(feature = "cli")]
use crate::cli::WholeListPageArgs;
use crate::items::newest_first;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{PageNumber, PageSize, Shown, paging};
use crate::operation::refused;
#[cfg(feature = "mcp")]
use crate::views::HistorySummary;
use crate::{Items, Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "history";

/// What [`List`] reads: one movie's history or everyone's, newest first.
#[derive(Clone, Debug, Default)]
pub struct ListHistory {
    /// Only this movie's history.
    pub movie_id: Option<MovieId>,
    /// Only events of this type.
    pub event_type: Option<MovieHistoryEventType>,
    /// Only events of this download; not combinable with `movie_id`.
    pub download_id: Option<String>,
    /// The page, sorted newest first by date unless it names a sort. With no
    /// page or size, returns every record only when `movie_id` is set.
    pub paging: Paging,
}

/// CLI arguments of `history list`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliListHistoryArgs {
    /// Only this movie's history.
    #[arg(long)]
    pub movie_id: Option<MovieId>,
    /// Only events of this type.
    #[arg(long)]
    pub event_type: Option<MovieHistoryEventType>,
    /// Only events of this download client download id.
    #[arg(long, conflicts_with = "movie_id")]
    pub download_id: Option<String>,
    /// The page.
    #[command(flatten)]
    pub page: WholeListPageArgs,
}

/// MCP arguments of `radarr_list_history`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpListHistoryArgs {
    /// Only this movie's history.
    pub movie_id: Option<MovieId>,
    /// Only events of this type.
    pub event_type: Option<MovieHistoryEventType>,
    /// Only events of this download client download id; not with `movie_id`.
    pub download_id: Option<String>,
    /// Page to return.
    #[serde(default)]
    pub page: PageNumber,
    /// Records per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Return whole records instead of the compact view.
    #[serde(default)]
    pub verbose: bool,
}

args! {
    /// Arguments naming one history record.
    pub struct HistoryIdArgs {
        /// History record id of the grab.
        pub id: HistoryId,
    }
}

/// Lists history, newest first.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ListHistory;
    type Output = Items<HistoryResource>;
    const SPEC: Spec = Spec::new(
        "list_history",
        "List history",
        "List grab, import and delete history, newest first",
        Policy::READ,
        views::HISTORY_PAGE,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_history",
        "List grab, import and delete history newest first, one page at a time; movie_id narrows to one movie. Compact unless verbose.",
    );

    fn check(list: &ListHistory) -> radarr_core::Result<()> {
        // Radarr filters the whole history by the type's code, and one movie's
        // by its name.
        let uncoded = list
            .event_type
            .as_ref()
            .is_some_and(|event| event.code().is_none());
        if uncoded && list.movie_id.is_none() {
            return Err(refused(
                "event_type",
                "not an event type Radarr can filter by",
            ));
        }
        Ok(())
    }

    async fn call(
        client: &RadarrClient,
        params: ListHistory,
    ) -> radarr_core::Result<Items<HistoryResource>> {
        let ListHistory {
            movie_id,
            event_type,
            download_id,
            paging,
        } = params;
        if let Some(movie_id) = movie_id {
            if download_id.is_some() {
                return Err(radarr_core::Error::InvalidInput {
                    field: "download_id",
                    message: "one movie's history cannot also be narrowed to a download".into(),
                });
            }
            let records = client
                .history()
                .for_movie(
                    movie_id,
                    MovieHistoryQuery {
                        event_type,
                        include_movie: None,
                    },
                )
                .await?;
            return Ok(Items::cut(records, &paging));
        }
        let query = HistoryQuery {
            event_types: event_type.into_iter().collect(),
            download_id,
            ..HistoryQuery::default()
        };
        Ok(Items::from_page(
            client.history().list(newest_first(paging), query).await?,
        ))
    }
}

cli!(List, CliListHistoryArgs, |args| Ok(ListHistory {
    movie_id: args.movie_id,
    event_type: args.event_type,
    download_id: args.download_id,
    paging: if args.movie_id.is_some() {
        args.page.paging()
    } else {
        args.page.paged()
    },
}));
mcp!(
    List, McpListHistoryArgs => Items<Shown<HistorySummary, HistoryResource>>,
    |args| Ok((
        ListHistory {
            movie_id: args.movie_id,
            event_type: args.event_type,
            download_id: args.download_id,
            paging: paging(args.page, args.page_size),
        },
        args.verbose,
    )),
    |output, verbose: bool| output.map(|record| Shown::of(record, verbose)),
);

/// Marks a grab failed so Radarr looks for another release.
#[derive(Debug)]
pub struct Retry;

impl Operation for Retry {
    type Params = HistoryId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "retry_history_item",
        "Retry history item",
        "Mark a grab failed so Radarr searches for another release",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "retry")
    .mcp(
        "radarr_retry_history_item",
        "Mark the grab in this history record failed so Radarr searches for another release.",
    );

    async fn call(client: &RadarrClient, id: HistoryId) -> radarr_core::Result<Receipt> {
        client.history().retry(id).await?;
        Ok(Receipt::ids("retry", "historyIds", [id]))
    }
}

cli!(Retry, HistoryIdArgs, |args| Ok(args.id));
mcp!(
    Retry, HistoryIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);
