//! Indexer searches for a movie's releases, and grabs.

use radarr_core::models::{IndexerId, MovieId, ReleaseResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::Shown;
#[cfg(feature = "mcp")]
use crate::views::ReleaseSummary;
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "releases";

/// What [`Grab`] sends to the download client.
#[derive(Clone, Debug)]
pub struct GrabRelease {
    /// The release's guid, from a search.
    pub guid: String,
    /// The indexer that returned it.
    pub indexer_id: IndexerId,
}

args! {
    /// Arguments of a release search.
    pub struct SearchReleasesArgs {
        /// Movie to search releases for.
        #[cfg_attr(feature = "cli", arg(long))]
        pub movie_id: MovieId,
        /// Return whole releases instead of the compact view.
        #[cfg_attr(feature = "cli", arg(skip))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub verbose: bool,
    }
}

args! {
    /// Arguments naming the release to grab.
    pub struct GrabReleaseArgs {
        /// Release guid, from a release search.
        #[cfg_attr(feature = "cli", arg(long))]
        pub guid: String,
        /// Indexer id the search returned with the release.
        #[cfg_attr(feature = "cli", arg(long))]
        pub indexer_id: IndexerId,
    }
}

/// Searches every indexer for one movie's releases.
#[derive(Debug)]
pub struct Search;

impl Operation for Search {
    type Params = MovieId;
    type Output = Vec<Received<ReleaseResource>>;
    const SPEC: Spec = Spec::new(
        "search_releases",
        "Search releases",
        "Search the indexers for a movie's releases",
        Policy::SEARCH,
        views::RELEASES,
    )
    .cli(GROUP, "search")
    .mcp(
        "radarr_search_releases",
        "Search every indexer live for one movie's releases (slow), as compact summaries unless verbose. Grab one with radarr_grab_release and its guid and indexerId.",
    );

    async fn call(
        client: &RadarrClient,
        movie_id: MovieId,
    ) -> radarr_core::Result<Vec<Received<ReleaseResource>>> {
        client.releases().search(movie_id).await
    }
}

cli!(Search, SearchReleasesArgs, |args| Ok(args.movie_id));
mcp!(
    Search, SearchReleasesArgs => Items<Shown<ReleaseSummary, ReleaseResource>>,
    |args| Ok((args.movie_id, args.verbose)),
    |output, verbose: bool| Items::from(output).map(|release| Shown::of(release, verbose)),
);

/// Sends a release from a search to the download client.
#[derive(Debug)]
pub struct Grab;

impl Operation for Grab {
    type Params = GrabRelease;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "grab_release",
        "Grab release",
        "Send a release from a search to the download client",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "grab")
    .mcp(
        "radarr_grab_release",
        "Send a release to the download client by the guid and indexerId a radarr_search_releases row shows.",
    );

    async fn call(client: &RadarrClient, grab: GrabRelease) -> radarr_core::Result<Receipt> {
        client
            .releases()
            .grab(grab.guid.clone(), grab.indexer_id)
            .await?;
        Ok(Receipt::guids("grab", "releaseGuids", [grab.guid]))
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<GrabReleaseArgs> for GrabRelease {
    fn from(args: GrabReleaseArgs) -> Self {
        Self {
            guid: args.guid,
            indexer_id: args.indexer_id,
        }
    }
}

cli!(Grab, GrabReleaseArgs, |args| Ok(args.into()));
mcp!(
    Grab, GrabReleaseArgs => Receipt,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| output,
);
