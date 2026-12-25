//! Movies in the library: reads, lookups, adds, edits and deletes.

use radarr_core::client::{
    AddImportExclusion, DeleteFiles, MoveFiles, MovieListQuery, MovieScope, Paging,
};
use radarr_core::models::ApplyTags;
#[cfg(any(feature = "cli", feature = "mcp"))]
use radarr_core::models::TagId;
use radarr_core::models::{
    AddMovieOptions, AlternativeTitleResource, CreditResource, ExtraFileResource,
    MovieEditorResource, MovieId, MovieResource, MovieStatusType, QualityProfileId,
    RenameMovieResource, TmdbId,
};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{WholeListPageArgs, read_json, read_json_array};
use crate::listing::{CutPage, positions};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{
    Full, PageNumber, PageSize, Shown, ShownPage, decode_object, decode_objects, paging,
};
use crate::operation::{needs_change, needs_ids, needs_tag_pair};
use crate::question::{named, quoted};
#[cfg(feature = "mcp")]
use crate::views::MovieSummary;
use crate::{Listing, Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "movies";

/// A list item: the compact movie, or the whole movie when verbose.
#[cfg(feature = "mcp")]
type Movie = Shown<MovieSummary, MovieResource>;

/// What [`List`] reads: filters and the page.
#[derive(Clone, Debug, Default)]
pub struct ListMovies {
    /// Filters Radarr applies.
    pub query: MovieListQuery,
    /// The page cut from the library. With no page or size, returns every movie.
    pub paging: Paging,
}

/// What [`Create`] adds: the TMDB movie and how the library keeps it.
#[derive(Clone, Debug)]
pub struct AddMovie {
    /// The movie on TMDB.
    pub tmdb_id: TmdbId,
    /// Quality profile the movie gets.
    pub quality_profile_id: QualityProfileId,
    /// Root folder the movie's folder goes in.
    pub root_folder_path: String,
    /// Whether Radarr searches for and upgrades the movie.
    pub monitored: bool,
    /// When the movie counts as available to search for.
    pub minimum_availability: MovieStatusType,
    /// Whether to search for the movie as soon as it is added.
    pub search_for_movie: bool,
}

/// What [`Update`] writes.
#[derive(Clone, Debug)]
pub struct UpdateMovie {
    /// The movie.
    pub id: MovieId,
    /// The whole movie, edited.
    pub movie: MovieResource,
    /// Whether to move the files when the path changes.
    pub move_files: MoveFiles,
}

/// What [`Delete`] and [`BulkDelete`] remove.
#[derive(Clone, Debug)]
pub struct DeleteMovies<I> {
    /// The movie or movies.
    pub ids: I,
    /// Whether the files go too.
    pub delete_files: DeleteFiles,
    /// Whether import lists are kept from adding the movies back.
    pub add_import_exclusion: AddImportExclusion,
}

/// CLI arguments of `movies list`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliListMoviesArgs {
    /// Only the movie with this TMDB id.
    #[arg(long)]
    pub tmdb_id: Option<TmdbId>,
    /// Only movies in this original language id.
    #[arg(long)]
    pub language_id: Option<i32>,
    /// The page.
    #[command(flatten)]
    pub page: WholeListPageArgs,
}

/// MCP arguments of `radarr_list_movies`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpListMoviesArgs {
    /// Only the movie with this TMDB id.
    pub tmdb_id: Option<TmdbId>,
    /// Only movies in this original language id.
    pub language_id: Option<i32>,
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

args! {
    /// Arguments naming one movie.
    pub struct MovieIdArgs {
        /// Movie id.
        pub id: MovieId,
    }
}

args! {
    /// Arguments of a TMDB lookup.
    pub struct LookupArgs {
        /// Title, `tmdb:<id>` or `imdb:<id>` to look up.
        pub term: String,
        /// Return whole movies instead of the compact view.
        #[cfg_attr(feature = "cli", arg(skip))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub verbose: bool,
    }
}

args! {
    /// Arguments adding a movie by its TMDB id.
    pub struct AddMovieArgs {
        /// TMDB id of the movie, as a lookup returns it.
        #[cfg_attr(feature = "cli", arg(long))]
        pub tmdb_id: TmdbId,
        /// Quality profile id.
        #[cfg_attr(feature = "cli", arg(long))]
        pub quality_profile_id: QualityProfileId,
        /// Root folder path on the Radarr host.
        #[cfg_attr(feature = "cli", arg(long))]
        pub root_folder_path: String,
        /// Monitor the movie, so Radarr searches for and upgrades it.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub monitored: bool,
        /// When the movie counts as available to search for; `released` when omitted.
        #[cfg_attr(feature = "cli", arg(long))]
        pub minimum_availability: Option<MovieStatusType>,
        /// Search for the movie as soon as it is added.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub search_for_movie: bool,
    }
}

/// CLI arguments of `movies update`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateMovieArgs {
    /// Movie id.
    pub id: MovieId,
    /// JSON file with the whole movie, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
    /// Move the movie's files when its path changes.
    #[arg(long)]
    pub move_files: bool,
}

/// MCP arguments of `radarr_update_movie`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateMovieArgs {
    /// Movie id.
    pub id: MovieId,
    /// The whole movie from `radarr_get_movie`, edited.
    pub resource: serde_json::Value,
    /// Move the movie's files when its path changes.
    #[serde(default)]
    pub move_files: bool,
}

args! {
    /// Arguments setting whether a movie is monitored.
    pub struct SetMonitoredArgs {
        /// Movie id.
        pub id: MovieId,
        /// Whether Radarr searches for and upgrades the movie.
        #[cfg_attr(feature = "cli", arg(long, action = clap::ArgAction::Set))]
        pub monitored: bool,
    }
}

args! {
    /// Arguments deleting one movie.
    pub struct DeleteMovieArgs {
        /// Movie id.
        pub id: MovieId,
        /// Delete the movie's folder and files from disk too.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub delete_files: bool,
        /// Keep import lists from adding the movie back.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub add_import_exclusion: bool,
    }
}

args! {
    /// Arguments editing many movies at once; omitted settings stay as they are.
    pub struct BulkEditMoviesArgs {
        /// Movie ids to edit.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<MovieId>,
        /// Monitor or unmonitor the movies.
        #[cfg_attr(feature = "cli", arg(long))]
        pub monitored: Option<bool>,
        /// Quality profile id the movies get.
        #[cfg_attr(feature = "cli", arg(long))]
        pub quality_profile_id: Option<QualityProfileId>,
        /// When the movies count as available to search for.
        #[cfg_attr(feature = "cli", arg(long))]
        pub minimum_availability: Option<MovieStatusType>,
        /// Root folder path the movies move to.
        #[cfg_attr(feature = "cli", arg(long))]
        pub root_folder_path: Option<String>,
        /// Tag ids, applied as `apply_tags` says; give both or neither.
        #[cfg_attr(feature = "cli", arg(long, value_delimiter = ','))]
        pub tags: Option<Vec<TagId>>,
        /// How `tags` combine with the movies' tags.
        #[cfg_attr(feature = "cli", arg(long))]
        pub apply_tags: Option<ApplyTags>,
        /// Move the files when the root folder changes.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub move_files: bool,
        /// Return whole movies instead of the compact view.
        #[cfg_attr(feature = "cli", arg(skip))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub verbose: bool,
    }
}

args! {
    /// Arguments deleting many movies at once.
    pub struct BulkDeleteMoviesArgs {
        /// Movie ids to delete.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<MovieId>,
        /// Delete the movies' folders and files from disk too.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub delete_files: bool,
        /// Keep import lists from adding the movies back.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub add_import_exclusion: bool,
    }
}

args! {
    /// Arguments naming the movies whose renames are previewed.
    pub struct RenamePreviewArgs {
        /// Movie ids.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub movie_ids: Vec<MovieId>,
    }
}

args! {
    /// Arguments naming a movie by library id or metadata id, or every movie when both are omitted.
    pub struct MovieScopeArgs {
        /// Library movie id; without an id, the list covers every movie in the library.
        #[cfg_attr(feature = "cli", arg(long))]
        pub movie_id: Option<MovieId>,
        /// The movie's metadata id; without an id, the list covers every movie in the library.
        #[cfg_attr(feature = "cli", arg(long))]
        pub movie_metadata_id: Option<i32>,
    }
}

args! {
    /// Arguments naming the movie whose extra files are listed.
    pub struct ExtraFilesArgs {
        /// Movie id.
        pub movie_id: MovieId,
    }
}

/// CLI arguments of `movies import`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliImportMoviesArgs {
    /// JSON file with an array of movies, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of `radarr_import_movies`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpImportMoviesArgs {
    /// A non-empty array of whole movie objects whose files are already on disk.
    pub movies: serde_json::Value,
    /// Return whole movies instead of the compact view.
    #[serde(default)]
    pub verbose: bool,
}

/// Lists the movies in the library.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ListMovies;
    type Output = Listing<MovieResource>;
    const SPEC: Spec = Spec::new(
        "list_movies",
        "List movies",
        "List the movies in the library",
        Policy::READ,
        views::MOVIE_PAGE,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_movies",
        "List the movies in the library, one page at a time, as compact summaries unless verbose.",
    );

    async fn call(
        client: &RadarrClient,
        params: ListMovies,
    ) -> radarr_core::Result<Listing<MovieResource>> {
        let ListMovies { query, paging } = params;
        if paging.page.is_none() && paging.page_size.is_none() {
            return client.movies().list(query).await.map(Listing::Whole);
        }
        // Decoding only the page keeps a large library cheap to page through.
        let range = client
            .movies()
            .list_range(query, positions(&paging))
            .await?;
        Ok(Listing::Cut(CutPage::new(
            range.records,
            range.total_records,
            &paging,
        )))
    }
}

cli!(List, CliListMoviesArgs, |args| Ok(ListMovies {
    query: MovieListQuery {
        tmdb_id: args.tmdb_id,
        language_id: args.language_id,
        ..MovieListQuery::default()
    },
    paging: args.page.paging(),
}));
mcp!(
    List, McpListMoviesArgs => ShownPage<MovieSummary, MovieResource>,
    |args| Ok((
        ListMovies {
            query: MovieListQuery {
                tmdb_id: args.tmdb_id,
                language_id: args.language_id,
                ..MovieListQuery::default()
            },
            paging: paging(args.page, args.page_size),
        },
        args.verbose,
    )),
    |output, verbose: bool| ShownPage::of(output, verbose),
);

/// Shows one movie.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = MovieId;
    type Output = Received<MovieResource>;
    const SPEC: Spec = Spec::new(
        "get_movie",
        "Get movie",
        "Show one movie",
        Policy::READ,
        views::MOVIE,
    )
    .cli(GROUP, "get")
    .mcp("radarr_get_movie", "Get one library movie by id, whole.");

    async fn call(
        client: &RadarrClient,
        id: MovieId,
    ) -> radarr_core::Result<Received<MovieResource>> {
        client.movies().get(id).await
    }
}

cli!(Get, MovieIdArgs, |args| Ok(args.id));
mcp!(
    Get, MovieIdArgs => Full<MovieResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Looks movies up on TMDB.
#[derive(Debug)]
pub struct Lookup;

impl Operation for Lookup {
    type Params = String;
    type Output = Vec<Received<MovieResource>>;
    const SPEC: Spec = Spec::new(
        "lookup_movie",
        "Look up movies",
        "Look movies up on TMDB to find one to add",
        Policy::SEARCH,
        views::MOVIES,
    )
    .cli(GROUP, "lookup")
    .mcp(
        "radarr_lookup_movie",
        "Search TMDB for movies by title (or tmdb:<id>, imdb:<id>) without changing the library. Add one with radarr_add_movie and its tmdbId.",
    );

    async fn call(
        client: &RadarrClient,
        term: String,
    ) -> radarr_core::Result<Vec<Received<MovieResource>>> {
        client.movies().lookup(&term).await
    }
}

cli!(Lookup, LookupArgs, |args| Ok(args.term));
mcp!(
    Lookup, LookupArgs => Items<Movie>,
    |args| Ok((args.term, args.verbose)),
    |output, verbose: bool| Items::from(output).map(|movie| Shown::of(movie, verbose)),
);

/// Adds a movie to the library by its TMDB id.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = AddMovie;
    type Output = Received<MovieResource>;
    const SPEC: Spec = Spec::new(
        "add_movie",
        "Add movie",
        "Add a movie to the library by its TMDB id",
        Policy::EXTERNAL_CREATE,
        views::MOVIE,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_add_movie",
        "Add the movie with this TMDB id to the library (find the id with radarr_lookup_movie), with a quality profile and root folder.",
    );

    async fn call(
        client: &RadarrClient,
        add: AddMovie,
    ) -> radarr_core::Result<Received<MovieResource>> {
        let mut movie = client.movies().lookup_tmdb(add.tmdb_id).await?.into_inner();
        movie.quality_profile_id = Some(add.quality_profile_id);
        movie.root_folder_path = Some(add.root_folder_path);
        movie.monitored = Some(add.monitored);
        movie.minimum_availability = Some(add.minimum_availability);
        movie.add_options = Some(AddMovieOptions {
            search_for_movie: Some(add.search_for_movie),
            ..AddMovieOptions::default()
        });
        client.movies().create(movie).await
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<AddMovieArgs> for AddMovie {
    fn from(args: AddMovieArgs) -> Self {
        Self {
            tmdb_id: args.tmdb_id,
            quality_profile_id: args.quality_profile_id,
            root_folder_path: args.root_folder_path,
            monitored: args.monitored,
            minimum_availability: args
                .minimum_availability
                .unwrap_or(MovieStatusType::Released),
            search_for_movie: args.search_for_movie,
        }
    }
}

cli!(Create, AddMovieArgs, |args| Ok(args.into()));
mcp!(
    Create, AddMovieArgs => Full<MovieResource>,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| Full(output),
);

/// Replaces a movie.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = UpdateMovie;
    type Output = Received<MovieResource>;
    const SPEC: Spec = Spec::new(
        "update_movie",
        "Update movie",
        "Replace a movie with a JSON body",
        Policy::CLOSED_UPDATE,
        views::MOVIE,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_movie",
        "Replace a movie by id with the whole object from radarr_get_movie, edited; move_files moves its files when the path changes.",
    );

    async fn call(
        client: &RadarrClient,
        update: UpdateMovie,
    ) -> radarr_core::Result<Received<MovieResource>> {
        client
            .movies()
            .update(update.id, update.movie, update.move_files)
            .await
    }
}

cli!(Update, CliUpdateMovieArgs, |args, stdin| Ok(UpdateMovie {
    id: args.id,
    movie: read_json(&args.file, stdin)?,
    move_files: args.move_files.into(),
}));
mcp!(
    Update, McpUpdateMovieArgs => Full<MovieResource>,
    |args| Ok((
        UpdateMovie {
            id: args.id,
            movie: decode_object("resource", args.resource)?,
            move_files: args.move_files.into(),
        },
        (),
    )),
    |output, _shape: ()| Full(output),
);

/// Sets whether a movie is monitored.
#[derive(Debug)]
pub struct SetMonitored;

impl Operation for SetMonitored {
    type Params = (MovieId, bool);
    type Output = Received<MovieResource>;
    const SPEC: Spec = Spec::new(
        "set_movie_monitored",
        "Set movie monitored",
        "Set whether a movie is monitored",
        Policy::CLOSED_UPDATE,
        views::MOVIE,
    )
    .cli(GROUP, "set-monitored")
    .mcp(
        "radarr_set_movie_monitored",
        "Set whether a movie is monitored, leaving the rest of it unchanged.",
    );

    async fn call(
        client: &RadarrClient,
        (id, monitored): (MovieId, bool),
    ) -> radarr_core::Result<Received<MovieResource>> {
        let mut movie = client.movies().get(id).await?.into_inner();
        movie.monitored = Some(monitored);
        client.movies().update(id, movie, MoveFiles::No).await
    }
}

cli!(SetMonitored, SetMonitoredArgs, |args| Ok((
    args.id,
    args.monitored
)));
mcp!(
    SetMonitored, SetMonitoredArgs => Full<MovieResource>,
    |args| Ok(((args.id, args.monitored), ())),
    |output, _shape: ()| Full(output),
);

/// Deletes a movie.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = DeleteMovies<MovieId>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_movie",
        "Delete movie",
        "Remove a movie from the library, optionally with its files",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_movie",
        "Remove a movie from the library by id; delete_files also deletes its folder from disk.",
    );

    fn target(delete: &DeleteMovies<MovieId>) -> Option<String> {
        Some(deletion(
            std::slice::from_ref(&delete.ids),
            delete.delete_files,
            delete.add_import_exclusion,
        ))
    }

    async fn call(
        client: &RadarrClient,
        delete: DeleteMovies<MovieId>,
    ) -> radarr_core::Result<Receipt> {
        client
            .movies()
            .delete(delete.ids, delete.delete_files, delete.add_import_exclusion)
            .await?;
        Ok(Receipt::ids("delete", "movieIds", [delete.ids]))
    }
}

cli!(Delete, DeleteMovieArgs, |args| Ok(DeleteMovies {
    ids: args.id,
    delete_files: args.delete_files.into(),
    add_import_exclusion: args.add_import_exclusion.into(),
}));
mcp!(
    Delete, DeleteMovieArgs => Receipt,
    |args| Ok((
        DeleteMovies {
            ids: args.id,
            delete_files: args.delete_files.into(),
            add_import_exclusion: args.add_import_exclusion.into(),
        },
        (),
    )),
    |output, _shape: ()| output,
);

/// Says that the movies `ids` are deleted, and what happens to their files.
fn deletion(
    ids: &[MovieId],
    delete_files: DeleteFiles,
    add_import_exclusion: AddImportExclusion,
) -> String {
    let (its, it) = if ids.len() == 1 {
        ("its", "it")
    } else {
        ("their", "them")
    };
    let files = if delete_files.into() {
        format!(" and {its} files")
    } else {
        format!(" and leave {its} files on disk")
    };
    let exclusion = if add_import_exclusion.into() {
        format!(", and exclude {it} from import lists")
    } else {
        String::new()
    };
    format!("Delete {}{files}{exclusion}", named("movie", ids))
}

/// Edits many movies at once.
#[derive(Debug)]
pub struct BulkEdit;

impl Operation for BulkEdit {
    type Params = MovieEditorResource;
    type Output = Vec<Received<MovieResource>>;
    const SPEC: Spec = Spec::new(
        "bulk_edit_movies",
        "Bulk edit movies",
        "Change monitoring, quality profile, root folder or tags of many movies",
        Policy::DESTRUCTIVE_UPDATE,
        views::MOVIES,
    )
    .cli(GROUP, "bulk-edit")
    .mcp(
        "radarr_bulk_edit_movies",
        "Change monitoring, quality profile, availability, root folder or tags of many movies by id; omitted settings stay as they are.",
    );

    fn target(editor: &MovieEditorResource) -> Option<String> {
        let ids = editor.movie_ids.as_deref().unwrap_or_default();
        let movies = named("movie", ids);
        let changes = edits(editor, if ids.len() == 1 { "its" } else { "their" });
        Some(format!("Edit {movies}: {}", changes.join("; ")))
    }

    fn check(editor: &MovieEditorResource) -> radarr_core::Result<()> {
        needs_ids(
            "ids",
            editor.movie_ids.as_deref().unwrap_or_default(),
            "movie to edit",
        )?;
        needs_tag_pair(editor.tags.is_some(), editor.apply_tags.is_some())?;
        needs_change(!edits(editor, "their").is_empty())
    }

    async fn call(
        client: &RadarrClient,
        editor: MovieEditorResource,
    ) -> radarr_core::Result<Vec<Received<MovieResource>>> {
        Self::check(&editor)?;
        client.movies().bulk_edit(editor).await
    }
}

/// Each change `editor` makes to its movies, with its new value; `their` is
/// `its` for one movie.
fn edits(editor: &MovieEditorResource, their: &str) -> Vec<String> {
    let mut changes = Vec::new();
    if let Some(monitored) = editor.monitored {
        changes.push(format!("set monitored to {monitored}"));
    }
    if let Some(profile) = editor.quality_profile_id {
        changes.push(format!("set quality profile to {profile}"));
    }
    if let Some(availability) = &editor.minimum_availability {
        changes.push(format!(
            "set minimum availability to {}",
            quoted(availability.as_str())
        ));
    }
    if let Some(folder) = &editor.root_folder_path {
        let files = if editor.move_files == Some(true) {
            format!("move {their} files there")
        } else {
            format!("leave {their} files where they are")
        };
        changes.push(format!("set root folder to {} and {files}", quoted(folder)));
    }
    if let Some(tags) = &editor.tags {
        let tags = named("tag", tags);
        changes.push(match &editor.apply_tags {
            None | Some(ApplyTags::Add) => format!("add {tags}"),
            Some(ApplyTags::Remove) => format!("remove {tags}"),
            Some(ApplyTags::Replace) => format!("replace {their} tags with {tags}"),
            Some(ApplyTags::Other(how)) => format!("apply {tags} as {}", quoted(how)),
        });
    }
    changes
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<BulkEditMoviesArgs> for MovieEditorResource {
    fn from(args: BulkEditMoviesArgs) -> Self {
        Self {
            movie_ids: Some(args.ids),
            monitored: args.monitored,
            quality_profile_id: args.quality_profile_id,
            minimum_availability: args.minimum_availability,
            root_folder_path: args.root_folder_path,
            tags: args.tags,
            apply_tags: args.apply_tags,
            move_files: Some(args.move_files),
            ..Self::default()
        }
    }
}

cli!(BulkEdit, BulkEditMoviesArgs, |args| Ok(args.into()));
mcp!(
    BulkEdit, BulkEditMoviesArgs => Items<Movie>,
    |args| {
        let verbose = args.verbose;
        Ok((args.into(), verbose))
    },
    |output, verbose: bool| Items::from(output).map(|movie| Shown::of(movie, verbose)),
);

/// Deletes many movies at once.
#[derive(Debug)]
pub struct BulkDelete;

impl Operation for BulkDelete {
    type Params = DeleteMovies<Vec<MovieId>>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "bulk_delete_movies",
        "Bulk delete movies",
        "Remove many movies from the library, optionally with their files",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "bulk-delete")
    .mcp(
        "radarr_bulk_delete_movies",
        "Remove many movies from the library by id; delete_files also deletes their folders from disk.",
    );

    fn target(delete: &DeleteMovies<Vec<MovieId>>) -> Option<String> {
        Some(deletion(
            &delete.ids,
            delete.delete_files,
            delete.add_import_exclusion,
        ))
    }

    fn check(delete: &DeleteMovies<Vec<MovieId>>) -> radarr_core::Result<()> {
        needs_ids("ids", &delete.ids, "movie to delete")
    }

    async fn call(
        client: &RadarrClient,
        delete: DeleteMovies<Vec<MovieId>>,
    ) -> radarr_core::Result<Receipt> {
        Self::check(&delete)?;
        client
            .movies()
            .bulk_delete(
                delete.ids.clone(),
                delete.delete_files,
                delete.add_import_exclusion,
            )
            .await?;
        Ok(Receipt::ids("bulk-delete", "movieIds", delete.ids))
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<BulkDeleteMoviesArgs> for DeleteMovies<Vec<MovieId>> {
    fn from(args: BulkDeleteMoviesArgs) -> Self {
        Self {
            ids: args.ids,
            delete_files: args.delete_files.into(),
            add_import_exclusion: args.add_import_exclusion.into(),
        }
    }
}

cli!(BulkDelete, BulkDeleteMoviesArgs, |args| Ok(args.into()));
mcp!(
    BulkDelete, BulkDeleteMoviesArgs => Receipt,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| output,
);

/// Previews the renames Radarr would apply.
#[derive(Debug)]
pub struct RenamePreview;

impl Operation for RenamePreview {
    type Params = Vec<MovieId>;
    type Output = Vec<Received<RenameMovieResource>>;
    const SPEC: Spec = Spec::new(
        "preview_movie_rename",
        "Preview movie rename",
        "Preview the file renames Radarr would apply to movies",
        Policy::READ,
        views::RENAMES,
    )
    .cli(GROUP, "rename-preview")
    .mcp(
        "radarr_preview_movie_rename",
        "Preview the file renames Radarr would apply to the given movies, without renaming anything.",
    );

    fn check(movie_ids: &Vec<MovieId>) -> radarr_core::Result<()> {
        needs_ids("movie_ids", movie_ids, "movie to preview")
    }

    async fn call(
        client: &RadarrClient,
        movie_ids: Vec<MovieId>,
    ) -> radarr_core::Result<Vec<Received<RenameMovieResource>>> {
        Self::check(&movie_ids)?;
        client.movies().rename_preview(&movie_ids).await
    }
}

cli!(RenamePreview, RenamePreviewArgs, |args| Ok(args.movie_ids));
mcp!(
    RenamePreview, RenamePreviewArgs => Items<Full<RenameMovieResource>>,
    |args| Ok((args.movie_ids, ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<MovieScopeArgs> for MovieScope {
    fn from(args: MovieScopeArgs) -> Self {
        Self {
            movie_id: args.movie_id,
            movie_metadata_id: args.movie_metadata_id,
        }
    }
}

/// Lists the alternative titles of one movie, or of every movie.
#[derive(Debug)]
pub struct AlternativeTitles;

impl Operation for AlternativeTitles {
    type Params = MovieScope;
    type Output = Vec<Received<AlternativeTitleResource>>;
    const SPEC: Spec = Spec::new(
        "list_movie_alternative_titles",
        "List movie alternative titles",
        "List the alternative titles of one movie, or of every movie",
        Policy::READ,
        views::ALTERNATIVE_TITLES,
    )
    .cli(GROUP, "alternative-titles")
    .mcp(
        "radarr_list_movie_alternative_titles",
        "List a movie's alternative titles by movie_id, movie_metadata_id or both; without an id, those of every movie in the library.",
    );

    async fn call(
        client: &RadarrClient,
        scope: MovieScope,
    ) -> radarr_core::Result<Vec<Received<AlternativeTitleResource>>> {
        client.movies().alternative_titles(scope).await
    }
}

cli!(AlternativeTitles, MovieScopeArgs, |args| Ok(args.into()));
mcp!(
    AlternativeTitles, MovieScopeArgs => Items<Full<AlternativeTitleResource>>,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Lists a movie's extra files.
#[derive(Debug)]
pub struct ExtraFiles;

impl Operation for ExtraFiles {
    type Params = MovieId;
    type Output = Vec<Received<ExtraFileResource>>;
    const SPEC: Spec = Spec::new(
        "list_movie_extra_files",
        "List movie extra files",
        "List a movie's extra files, such as subtitles",
        Policy::READ,
        views::EXTRA_FILES,
    )
    .cli(GROUP, "extra-files")
    .mcp(
        "radarr_list_movie_extra_files",
        "List a movie's extra files, such as subtitles and metadata.",
    );

    async fn call(
        client: &RadarrClient,
        movie_id: MovieId,
    ) -> radarr_core::Result<Vec<Received<ExtraFileResource>>> {
        client.movies().extra_files(movie_id).await
    }
}

cli!(ExtraFiles, ExtraFilesArgs, |args| Ok(args.movie_id));
mcp!(
    ExtraFiles, ExtraFilesArgs => Items<Full<ExtraFileResource>>,
    |args| Ok((args.movie_id, ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Lists the cast and crew of one movie, or of every movie.
#[derive(Debug)]
pub struct Credits;

impl Operation for Credits {
    type Params = MovieScope;
    type Output = Vec<Received<CreditResource>>;
    const SPEC: Spec = Spec::new(
        "list_movie_credits",
        "List movie credits",
        "List the cast and crew of one movie, or of every movie",
        Policy::READ,
        views::CREDITS,
    )
    .cli(GROUP, "credits")
    .mcp(
        "radarr_list_movie_credits",
        "List a movie's cast and crew by movie_id, movie_metadata_id or both; without an id, those of every movie in the library.",
    );

    async fn call(
        client: &RadarrClient,
        scope: MovieScope,
    ) -> radarr_core::Result<Vec<Received<CreditResource>>> {
        client.movies().credits(scope).await
    }
}

cli!(Credits, MovieScopeArgs, |args| Ok(args.into()));
mcp!(
    Credits, MovieScopeArgs => Items<Full<CreditResource>>,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Imports movies whose files are already on disk.
#[derive(Debug)]
pub struct Import;

impl Operation for Import {
    type Params = Vec<MovieResource>;
    type Output = Vec<Received<MovieResource>>;
    const SPEC: Spec = Spec::new(
        "import_movies",
        "Import movies",
        "Add movies whose files are already on disk",
        Policy::EXTERNAL_CREATE,
        views::MOVIES,
    )
    .cli(GROUP, "import")
    .mcp(
        "radarr_import_movies",
        "Add movies whose files are already on disk, from an array of whole movie objects; returns the imported movies.",
    );

    async fn call(
        client: &RadarrClient,
        movies: Vec<MovieResource>,
    ) -> radarr_core::Result<Vec<Received<MovieResource>>> {
        client.movies().import(movies).await
    }
}

cli!(Import, CliImportMoviesArgs, |args, stdin| read_json_array(
    &args.file, stdin
));
mcp!(
    Import, McpImportMoviesArgs => Items<Movie>,
    |args| Ok((decode_objects("movies", args.movies)?, args.verbose)),
    |output, verbose: bool| Items::from(output).map(|movie| Shown::of(movie, verbose)),
);
