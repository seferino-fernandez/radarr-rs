//! Movies Radarr still wants: missing, or below their quality cutoff.

use radarr_core::RadarrClient;
use radarr_core::client::{Paging, WantedQuery};
use radarr_core::models::MovieResource;

#[cfg(feature = "cli")]
use crate::cli::PageArgs;
use crate::macros::{cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{PageNumber, PageSize, Shown, paging};
#[cfg(feature = "mcp")]
use crate::views::MovieSummary;
use crate::{Items, Operation, Policy, Spec, views};

const GROUP: &str = "wanted";

/// What [`Missing`] and [`Cutoff`] read.
#[derive(Clone, Debug, Default)]
pub struct ListWanted {
    /// Only monitored (`true`) or unmonitored (`false`) movies; without it,
    /// Radarr lists only monitored ones.
    pub monitored: Option<bool>,
    /// The page.
    pub paging: Paging,
}

/// CLI arguments of the `wanted` lists.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliWantedArgs {
    /// Only monitored (`true`) or unmonitored (`false`) movies; without it, only monitored ones.
    #[arg(long)]
    pub monitored: Option<bool>,
    /// The page.
    #[command(flatten)]
    pub page: PageArgs,
}

/// MCP arguments of the wanted lists.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpWantedArgs {
    /// Only monitored (`true`) or unmonitored (`false`) movies; without it, only monitored ones.
    pub monitored: Option<bool>,
    /// Page to return.
    #[serde(default)]
    pub page: PageNumber,
    /// Movies per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Return whole movies instead of the compact view.
    #[serde(default)]
    pub verbose: bool,
}

#[cfg(feature = "cli")]
impl From<CliWantedArgs> for ListWanted {
    fn from(args: CliWantedArgs) -> Self {
        Self {
            monitored: args.monitored,
            paging: args.page.paging(),
        }
    }
}

#[cfg(feature = "mcp")]
impl From<McpWantedArgs> for ListWanted {
    fn from(args: McpWantedArgs) -> Self {
        Self {
            monitored: args.monitored,
            paging: paging(args.page, args.page_size),
        }
    }
}

/// Lists movies without a file.
#[derive(Debug)]
pub struct Missing;

impl Operation for Missing {
    type Params = ListWanted;
    type Output = Items<MovieResource>;
    const SPEC: Spec = Spec::new(
        "list_wanted_missing",
        "List wanted missing",
        "List monitored movies without a file, or unmonitored ones on request",
        Policy::READ,
        views::MOVIE_PAGE,
    )
    .cli(GROUP, "missing")
    .mcp(
        "radarr_list_wanted_missing",
        "List movies without a file, one page at a time, as compact summaries unless verbose. Only monitored movies are listed unless monitored is false.",
    );

    async fn call(
        client: &RadarrClient,
        params: ListWanted,
    ) -> radarr_core::Result<Items<MovieResource>> {
        let query = WantedQuery {
            monitored: params.monitored,
        };
        let page = client.wanted().missing(params.paging, query).await?;
        Ok(Items::from_page(page))
    }
}

cli!(Missing, CliWantedArgs, |args| Ok(args.into()));
mcp!(
    Missing, McpWantedArgs => Items<Shown<MovieSummary, MovieResource>>,
    |args| {
        let verbose = args.verbose;
        Ok((args.into(), verbose))
    },
    |output, verbose: bool| output.map(|movie| Shown::of(movie, verbose)),
);

/// Lists movies whose file is below the quality cutoff.
#[derive(Debug)]
pub struct Cutoff;

impl Operation for Cutoff {
    type Params = ListWanted;
    type Output = Items<MovieResource>;
    const SPEC: Spec = Spec::new(
        "list_wanted_cutoff",
        "List wanted cutoff",
        "List monitored movies whose file is below the quality cutoff, or unmonitored ones on request",
        Policy::READ,
        views::MOVIE_PAGE,
    )
    .cli(GROUP, "cutoff")
    .mcp(
        "radarr_list_wanted_cutoff",
        "List movies whose file is below the quality profile's cutoff, one page at a time, as compact summaries unless verbose. Only monitored movies are listed unless monitored is false.",
    );

    async fn call(
        client: &RadarrClient,
        params: ListWanted,
    ) -> radarr_core::Result<Items<MovieResource>> {
        let query = WantedQuery {
            monitored: params.monitored,
        };
        let page = client.wanted().cutoff(params.paging, query).await?;
        Ok(Items::from_page(page))
    }
}

cli!(Cutoff, CliWantedArgs, |args| Ok(args.into()));
mcp!(
    Cutoff, McpWantedArgs => Items<Shown<MovieSummary, MovieResource>>,
    |args| {
        let verbose = args.verbose;
        Ok((args.into(), verbose))
    },
    |output, verbose: bool| output.map(|movie| Shown::of(movie, verbose)),
);
