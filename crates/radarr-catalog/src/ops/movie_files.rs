//! The files on disk that belong to library movies.

use radarr_core::client::MovieFileQuery;
#[cfg(any(feature = "cli", feature = "mcp"))]
use radarr_core::models::MovieId;
use radarr_core::models::{MovieFileId, MovieFileResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{read_json, read_json_array};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, Shown, decode_object, decode_objects};
use crate::operation::{needs_ids, refused};
use crate::question::named;
#[cfg(feature = "mcp")]
use crate::views::MovieFileSummary;
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "movie-files";

/// A list item: the compact movie file, or the whole file when verbose.
#[cfg(feature = "mcp")]
type MovieFile = Shown<MovieFileSummary, MovieFileResource>;

args! {
    /// Arguments selecting movie files by movie or by id; give one of the two.
    pub struct ListMovieFilesArgs {
        /// Files of these movies; not with movie file ids.
        #[cfg_attr(feature = "cli", arg(long, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub movie_ids: Vec<MovieId>,
        /// Files with these ids; not with movie ids.
        #[cfg_attr(feature = "cli", arg(long, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub movie_file_ids: Vec<MovieFileId>,
        /// Return whole movie files instead of the compact view.
        #[cfg_attr(feature = "cli", arg(skip))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub verbose: bool,
    }
}

args! {
    /// Arguments naming one movie file.
    pub struct MovieFileIdArgs {
        /// Movie file id.
        pub id: MovieFileId,
    }
}

args! {
    /// Arguments naming many movie files.
    pub struct MovieFileIdsArgs {
        /// Movie file ids.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<MovieFileId>,
    }
}

/// CLI arguments of `movie-files update`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateMovieFileArgs {
    /// Movie file id.
    pub id: MovieFileId,
    /// JSON file with the whole movie file, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of `radarr_update_movie_file`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateMovieFileArgs {
    /// Movie file id.
    pub id: MovieFileId,
    /// The whole movie file from `radarr_get_movie_file`, edited.
    pub resource: serde_json::Value,
}

/// CLI arguments of `movie-files bulk-edit`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliBulkEditMovieFilesArgs {
    /// JSON file with an array of whole movie files, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of `radarr_bulk_edit_movie_files`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpBulkEditMovieFilesArgs {
    /// A non-empty array of whole movie files, edited.
    pub resource: serde_json::Value,
    /// Return whole movie files instead of the compact view.
    #[serde(default)]
    pub verbose: bool,
}

/// Lists movie files.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = MovieFileQuery;
    type Output = Vec<Received<MovieFileResource>>;
    const SPEC: Spec = Spec::new(
        "list_movie_files",
        "List movie files",
        "List the files of some movies, or files by id",
        Policy::READ,
        views::MOVIE_FILES,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_movie_files",
        "List movie files by movie_ids or by movie_file_ids, one of the two, as compact summaries unless verbose.",
    );

    fn check(query: &MovieFileQuery) -> radarr_core::Result<()> {
        match (query.movie_ids.is_empty(), query.movie_file_ids.is_empty()) {
            (true, true) => Err(refused(
                "movie_ids",
                "name at least one movie or movie file",
            )),
            (false, false) => Err(refused(
                "movie_file_ids",
                "Radarr ignores them next to movie ids; give one or the other",
            )),
            _ => Ok(()),
        }
    }

    async fn call(
        client: &RadarrClient,
        query: MovieFileQuery,
    ) -> radarr_core::Result<Vec<Received<MovieFileResource>>> {
        Self::check(&query)?;
        client.movie_files().list(query).await
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<ListMovieFilesArgs> for MovieFileQuery {
    fn from(args: ListMovieFilesArgs) -> Self {
        Self {
            movie_ids: args.movie_ids,
            movie_file_ids: args.movie_file_ids,
        }
    }
}

cli!(List, ListMovieFilesArgs, |args| Ok(args.into()));
mcp!(
    List, ListMovieFilesArgs => Items<MovieFile>,
    |args| {
        let verbose = args.verbose;
        Ok((args.into(), verbose))
    },
    |output, verbose: bool| Items::from(output).map(|file| Shown::of(file, verbose)),
);

/// Shows one movie file.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = MovieFileId;
    type Output = Received<MovieFileResource>;
    const SPEC: Spec = Spec::new(
        "get_movie_file",
        "Get movie file",
        "Show one movie file",
        Policy::READ,
        views::MOVIE_FILE,
    )
    .cli(GROUP, "get")
    .mcp("radarr_get_movie_file", "Get one movie file by id, whole.");

    async fn call(
        client: &RadarrClient,
        id: MovieFileId,
    ) -> radarr_core::Result<Received<MovieFileResource>> {
        client.movie_files().get(id).await
    }
}

cli!(Get, MovieFileIdArgs, |args| Ok(args.id));
mcp!(
    Get, MovieFileIdArgs => Full<MovieFileResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Replaces a movie file's details.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (MovieFileId, MovieFileResource);
    type Output = Received<MovieFileResource>;
    const SPEC: Spec = Spec::new(
        "update_movie_file",
        "Update movie file",
        "Replace a movie file's details with a JSON body",
        Policy::CLOSED_UPDATE,
        views::MOVIE_FILE,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_movie_file",
        "Replace a movie file's details (quality, languages, release group, edition) by id with the whole object from radarr_get_movie_file, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, file): (MovieFileId, MovieFileResource),
    ) -> radarr_core::Result<Received<MovieFileResource>> {
        client.movie_files().update(id, file).await
    }
}

cli!(Update, CliUpdateMovieFileArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateMovieFileArgs => Full<MovieFileResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Replaces the details of many movie files at once.
#[derive(Debug)]
pub struct BulkEdit;

impl Operation for BulkEdit {
    type Params = Vec<MovieFileResource>;
    type Output = Vec<Received<MovieFileResource>>;
    const SPEC: Spec = Spec::new(
        "bulk_edit_movie_files",
        "Bulk edit movie files",
        "Replace the details of many movie files with a JSON array",
        Policy::CLOSED_UPDATE,
        views::MOVIE_FILES,
    )
    .cli(GROUP, "bulk-edit")
    .mcp(
        "radarr_bulk_edit_movie_files",
        "Replace the details of several movie files from a non-empty array of whole movie files, each with its id.",
    );

    async fn call(
        client: &RadarrClient,
        files: Vec<MovieFileResource>,
    ) -> radarr_core::Result<Vec<Received<MovieFileResource>>> {
        client.movie_files().bulk_edit(files).await
    }
}

cli!(BulkEdit, CliBulkEditMovieFilesArgs, |args, stdin| {
    read_json_array(&args.file, stdin)
});
mcp!(
    BulkEdit, McpBulkEditMovieFilesArgs => Items<MovieFile>,
    |args| Ok((decode_objects("resource", args.resource)?, args.verbose)),
    |output, verbose: bool| Items::from(output).map(|file| Shown::of(file, verbose)),
);

/// Deletes a movie file from disk.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = MovieFileId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_movie_file",
        "Delete movie file",
        "Delete a movie file from disk",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_movie_file",
        "Delete a movie file from disk by id.",
    );

    fn target(id: &MovieFileId) -> Option<String> {
        Some(format!("Delete movie file {id} from disk"))
    }

    async fn call(client: &RadarrClient, id: MovieFileId) -> radarr_core::Result<Receipt> {
        client.movie_files().delete(id).await?;
        Ok(Receipt::ids("delete", "movieFileIds", [id]))
    }
}

cli!(Delete, MovieFileIdArgs, |args| Ok(args.id));
mcp!(
    Delete, MovieFileIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Deletes many movie files from disk.
#[derive(Debug)]
pub struct BulkDelete;

impl Operation for BulkDelete {
    type Params = Vec<MovieFileId>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "bulk_delete_movie_files",
        "Bulk delete movie files",
        "Delete many movie files from disk",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "bulk-delete")
    .mcp(
        "radarr_bulk_delete_movie_files",
        "Delete several movie files from disk by id, one request per movie; duplicate ids count once.",
    );

    fn target(ids: &Vec<MovieFileId>) -> Option<String> {
        Some(format!("Delete {} from disk", named("movie file", ids)))
    }

    fn check(ids: &Vec<MovieFileId>) -> radarr_core::Result<()> {
        needs_ids("ids", ids, "movie file to delete")
    }

    async fn call(client: &RadarrClient, ids: Vec<MovieFileId>) -> radarr_core::Result<Receipt> {
        let deleted = client.movie_files().bulk_delete(ids).await?;
        Ok(Receipt::ids("bulk-delete", "movieFileIds", deleted))
    }
}

cli!(BulkDelete, MovieFileIdsArgs, |args| Ok(args.ids));
mcp!(
    BulkDelete, MovieFileIdsArgs => Receipt,
    |args| Ok((args.ids, ())),
    |output, _shape: ()| output,
);
