//! Movies the configured import lists discover.

use radarr_core::client::ImportListMoviesQuery;
use radarr_core::models::{ImportListMoviesResource, MovieResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::read_json_array;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Shown, decode_objects};
#[cfg(feature = "mcp")]
use crate::views::{ImportListMovieSummary, MovieSummary};
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "import-list-movies";

args! {
    /// Arguments choosing which discovery categories to include.
    pub struct ListImportListMoviesArgs {
        /// Include movies recommended from the library.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub recommendations: bool,
        /// Include trending movies.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub trending: bool,
        /// Include popular movies.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub popular: bool,
        /// Return whole movies instead of the compact view.
        #[cfg_attr(feature = "cli", arg(skip))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub verbose: bool,
    }
}

/// CLI arguments adding discovered movies.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliCreateImportListMoviesArgs {
    /// JSON file with an array of movies, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments adding discovered movies.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpCreateImportListMoviesArgs {
    /// A non-empty array of whole movie objects to add.
    pub movies: serde_json::Value,
    /// Return whole movies instead of the compact view.
    #[serde(default)]
    pub verbose: bool,
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<ListImportListMoviesArgs> for ImportListMoviesQuery {
    fn from(args: ListImportListMoviesArgs) -> Self {
        Self {
            recommendations: args.recommendations,
            trending: args.trending,
            popular: args.popular,
        }
    }
}

/// Lists the movies the import lists discover.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ImportListMoviesQuery;
    type Output = Vec<Received<ImportListMoviesResource>>;
    const SPEC: Spec = Spec::new(
        "list_import_list_movies",
        "List import list movies",
        "Preview the movies the configured import lists discover",
        Policy::SEARCH,
        views::IMPORT_LIST_MOVIES,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_import_list_movies",
        "Preview the movies the configured import lists discover, optionally with recommended, trending and popular movies; compact unless verbose. Add them with radarr_create_import_list_movies.",
    );

    async fn call(
        client: &RadarrClient,
        query: ImportListMoviesQuery,
    ) -> radarr_core::Result<Vec<Received<ImportListMoviesResource>>> {
        client.import_list_movies().list(query).await
    }
}

cli!(List, ListImportListMoviesArgs, |args| Ok(args.into()));
mcp!(
    List, ListImportListMoviesArgs => Items<Shown<ImportListMovieSummary, ImportListMoviesResource>>,
    |args| {
        let verbose = args.verbose;
        Ok((args.into(), verbose))
    },
    |output, verbose: bool| Items::from(output).map(|movie| Shown::of(movie, verbose)),
);

/// Adds discovered movies to the library.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = Vec<MovieResource>;
    type Output = Vec<Received<MovieResource>>;
    const SPEC: Spec = Spec::new(
        "create_import_list_movies",
        "Create import list movies",
        "Add movies discovered from import lists to the library, from a JSON array",
        Policy::EXTERNAL_CREATE,
        views::MOVIES,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_import_list_movies",
        "Add movies discovered from import lists to the library from a non-empty array of whole movie objects; returns the added movies.",
    );

    async fn call(
        client: &RadarrClient,
        movies: Vec<MovieResource>,
    ) -> radarr_core::Result<Vec<Received<MovieResource>>> {
        client.import_list_movies().create(movies).await
    }
}

cli!(Create, CliCreateImportListMoviesArgs, |args, stdin| {
    read_json_array(&args.file, stdin)
});
mcp!(
    Create, McpCreateImportListMoviesArgs => Items<Shown<MovieSummary, MovieResource>>,
    |args| Ok((decode_objects("movies", args.movies)?, args.verbose)),
    |output, verbose: bool| Items::from(output).map(|movie| Shown::of(movie, verbose)),
);
