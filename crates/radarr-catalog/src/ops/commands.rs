//! Radarr's background commands: queuing them, reading them back and
//! cancelling them.
//!
//! Radarr answers a queued command at once and runs it later, so every
//! operation that queues one returns a queued [`Receipt`] carrying the
//! command id to read back.

use radarr_core::RadarrClient;
#[cfg(any(feature = "cli", feature = "mcp"))]
use radarr_core::models::ManualImportReprocessResource;
use radarr_core::models::{
    CommandId, CommandResource, CommandStatus, CommandTrigger, ImportMode, ManualImportFile,
    MovieId,
};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, read_json};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs, decode_objects};
use crate::operation::refused;
use crate::question::{named, quoted, quoted_fields};
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "commands";

/// The receipt of a command Radarr queued: its id under `commandIds`, or
/// only a count of one when Radarr's answer carries no id.
fn queued(operation: &'static str, command: &CommandResource) -> Receipt {
    match command.id {
        Some(id) => Receipt::ids(operation, "commandIds", [id]),
        None => Receipt::count(operation, 1),
    }
    .into_queued()
}

/// Which commands [`List`] keeps.
#[derive(Clone, Debug, Default)]
pub struct CommandFilter {
    /// Only commands with this status.
    pub status: Option<CommandStatus>,
    /// Only commands with this trigger.
    pub trigger: Option<CommandTrigger>,
    /// Only commands whose name contains this text, ignoring case.
    pub name: Option<String>,
}

impl CommandFilter {
    fn keeps(&self, command: &CommandResource) -> bool {
        self.status
            .as_ref()
            .is_none_or(|status| command.status.as_ref() == Some(status))
            && self
                .trigger
                .as_ref()
                .is_none_or(|trigger| command.trigger.as_ref() == Some(trigger))
            && self.name.as_deref().is_none_or(|needle| {
                command
                    .name
                    .as_deref()
                    .is_some_and(|name| name.to_lowercase().contains(&needle.to_lowercase()))
            })
    }
}

args! {
    /// Filters on the listed commands.
    pub struct ListCommandsArgs {
        /// Only commands with this status.
        #[cfg_attr(feature = "cli", arg(long))]
        pub status: Option<CommandStatus>,
        /// Only commands with this trigger; `manual` hides scheduled jobs.
        #[cfg_attr(feature = "cli", arg(long))]
        pub trigger: Option<CommandTrigger>,
        /// Only commands whose name contains this text, ignoring case.
        #[cfg_attr(feature = "cli", arg(long))]
        pub name: Option<String>,
    }
}

args! {
    /// Arguments naming one command.
    pub struct CommandIdArgs {
        /// Command id.
        pub id: CommandId,
    }
}

args! {
    /// Arguments naming the movies to search for.
    pub struct SearchMoviesArgs {
        /// Movie ids.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub movie_ids: Vec<MovieId>,
    }
}

args! {
    /// Arguments naming one movie, or every movie when omitted.
    pub struct OptionalMovieArgs {
        /// Movie id; every movie when omitted.
        #[cfg_attr(feature = "cli", arg(long))]
        pub movie_id: Option<MovieId>,
    }
}

args! {
    /// Arguments naming one movie.
    pub struct MovieArgs {
        /// Movie id.
        #[cfg_attr(feature = "cli", arg(long))]
        pub movie_id: MovieId,
    }
}

/// CLI arguments of `commands run`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliRunCommandArgs {
    /// Command name, such as `Backup` or `DownloadedMoviesScan`.
    pub name: String,
    /// The command's fields as one inline JSON object, such as `{"path":"/downloads"}`.
    #[arg(long)]
    pub body: Option<String>,
}

/// MCP arguments of `radarr_run_command`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpRunCommandArgs {
    /// Command name, such as `Backup`, `CheckHealth`, `RefreshCollections` or `DownloadedMoviesScan`. Must not be blank.
    #[schemars(length(min = 1))]
    pub name: String,
    /// The command's fields as one JSON object, sent next to `name`, such as `{"path": "/downloads"}`.
    pub body: Option<serde_json::Value>,
}

/// CLI arguments of `manual-import commit`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliCommitManualImportArgs {
    /// JSON file with an array of candidates, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
    /// `move` moves the files, `copy` copies or hardlinks them, and `auto` copies files a download client still seeds and moves the rest.
    #[arg(long)]
    pub import_mode: ImportMode,
}

/// MCP arguments of `radarr_commit_manual_import`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpCommitManualImportArgs {
    /// A non-empty array of candidates from `radarr_list_manual_import` or `radarr_reprocess_manual_import`; each needs a `path` and a movie id (`movieId`, or else `movie.id`).
    #[schemars(
        with = "Vec<serde_json::Map<String, serde_json::Value>>",
        length(min = 1)
    )]
    pub files: serde_json::Value,
    /// `move` moves the files, `copy` copies or hardlinks them, and `auto` copies files a download client still seeds and moves the rest.
    pub import_mode: ImportMode,
}

/// What [`CommitManualImport`] imports, and how.
#[derive(Clone, Debug)]
pub struct ManualImport {
    /// The files to import.
    pub files: Vec<ManualImportFile>,
    /// How each file is transferred.
    pub import_mode: ImportMode,
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl ManualImport {
    fn from_candidates(
        candidates: Vec<ManualImportReprocessResource>,
        import_mode: ImportMode,
    ) -> Self {
        Self {
            files: candidates.into_iter().map(ManualImportFile::from).collect(),
            import_mode,
        }
    }
}

/// Lists active and recently finished commands.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = CommandFilter;
    type Output = Vec<CommandResource>;
    const SPEC: Spec = Spec::new(
        "list_commands",
        "List commands",
        "List active and recently finished commands",
        Policy::READ,
        views::COMMANDS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_commands",
        "List queued, running and recently finished commands, optionally only those with a status, a trigger or a name containing some text.",
    );

    async fn call(
        client: &RadarrClient,
        filter: CommandFilter,
    ) -> radarr_core::Result<Vec<CommandResource>> {
        let mut commands = client.commands().list().await?;
        commands.retain(|command| filter.keeps(command));
        Ok(commands)
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<ListCommandsArgs> for CommandFilter {
    fn from(args: ListCommandsArgs) -> Self {
        Self {
            status: args.status,
            trigger: args.trigger,
            name: args.name,
        }
    }
}

cli!(List, ListCommandsArgs, |args| Ok(args.into()));
mcp!(
    List, ListCommandsArgs => Items<Full<CommandResource>>,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one command.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = CommandId;
    type Output = CommandResource;
    const SPEC: Spec = Spec::new(
        "get_command",
        "Get command",
        "Show one command with its status and result",
        Policy::READ,
        views::COMMAND,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_command",
        "Get one command by id with its status, result and message; call it again until the status is completed, failed, aborted or cancelled.",
    );

    async fn call(client: &RadarrClient, id: CommandId) -> radarr_core::Result<CommandResource> {
        client.commands().get(id).await
    }
}

cli!(Get, CommandIdArgs, |args| Ok(args.id));
mcp!(
    Get, CommandIdArgs => Full<CommandResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Cancels a command that has not started.
#[derive(Debug)]
pub struct Cancel;

impl Operation for Cancel {
    type Params = CommandId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "cancel_command",
        "Cancel command",
        "Cancel a queued command that has not started",
        Policy::CLOSED_UPDATE,
        views::RECEIPT,
    )
    .cli(GROUP, "cancel")
    .mcp(
        "radarr_cancel_command",
        "Cancel a queued command by id. Radarr refuses once the command has started; follow that one with radarr_get_command.",
    );

    async fn call(client: &RadarrClient, id: CommandId) -> radarr_core::Result<Receipt> {
        client.commands().cancel(id).await?;
        Ok(Receipt::ids("cancel", "commandIds", [id]))
    }
}

cli!(Cancel, CommandIdArgs, |args| Ok(args.id));
mcp!(
    Cancel, CommandIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Searches indexers for the given movies.
#[derive(Debug)]
pub struct SearchMovies;

impl Operation for SearchMovies {
    type Params = Vec<MovieId>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "search_movie",
        "Search movie",
        "Queue an indexer search for the given movies",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "search-movies")
    .mcp(
        "radarr_search_movie",
        "Queue an indexer search for the given movies, grabbing the best release each one wants. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    fn check(movie_ids: &Vec<MovieId>) -> radarr_core::Result<()> {
        if movie_ids.is_empty() {
            return Err(refused(
                "movie_ids",
                "name at least one movie to search for",
            ));
        }
        Ok(())
    }

    async fn call(client: &RadarrClient, movie_ids: Vec<MovieId>) -> radarr_core::Result<Receipt> {
        Self::check(&movie_ids)?;
        let command = client.commands().movies_search(movie_ids).await?;
        Ok(queued("search", &command))
    }
}

cli!(SearchMovies, SearchMoviesArgs, |args| Ok(args.movie_ids));
mcp!(
    SearchMovies, SearchMoviesArgs => Receipt,
    |args| Ok((args.movie_ids, ())),
    |output, _shape: ()| output,
);

/// Searches for every missing monitored movie.
#[derive(Debug)]
pub struct SearchMissing;

impl Operation for SearchMissing {
    type Params = ();
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "search_missing",
        "Search missing",
        "Queue a search for every missing monitored movie",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "search-missing")
    .mcp(
        "radarr_search_missing",
        "Queue an indexer search for every monitored movie without a file. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Receipt> {
        let command = client.commands().missing_search().await?;
        Ok(queued("search", &command))
    }
}

cli!(SearchMissing, CliNoArgs, |_args| Ok(()));
mcp!(
    SearchMissing, McpNoArgs => Receipt,
    |_args| Ok(((), ())),
    |output, _shape: ()| output,
);

/// Searches for every monitored movie below its quality cutoff.
#[derive(Debug)]
pub struct SearchCutoff;

impl Operation for SearchCutoff {
    type Params = ();
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "search_cutoff_unmet",
        "Search cutoff unmet",
        "Queue a search for every monitored movie below its quality cutoff",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "search-cutoff")
    .mcp(
        "radarr_search_cutoff_unmet",
        "Queue an indexer search for every monitored movie whose file is below its quality cutoff. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Receipt> {
        let command = client.commands().cutoff_search().await?;
        Ok(queued("search", &command))
    }
}

cli!(SearchCutoff, CliNoArgs, |_args| Ok(()));
mcp!(
    SearchCutoff, McpNoArgs => Receipt,
    |_args| Ok(((), ())),
    |output, _shape: ()| output,
);

/// Refreshes the metadata of one movie or every movie.
#[derive(Debug)]
pub struct Refresh;

impl Operation for Refresh {
    type Params = Option<MovieId>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "refresh_movie",
        "Refresh movie",
        "Queue a metadata refresh of one movie, or of every movie",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "refresh")
    .mcp(
        "radarr_refresh_movie",
        "Queue a TMDB metadata refresh of one movie, or of every movie when movie_id is omitted. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    async fn call(
        client: &RadarrClient,
        movie_id: Option<MovieId>,
    ) -> radarr_core::Result<Receipt> {
        let command = client.commands().refresh_movie(movie_id).await?;
        Ok(queued("refresh", &command))
    }
}

cli!(Refresh, OptionalMovieArgs, |args| Ok(args.movie_id));
mcp!(
    Refresh, OptionalMovieArgs => Receipt,
    |args| Ok((args.movie_id, ())),
    |output, _shape: ()| output,
);

/// Rescans the files on disk of one movie or every movie.
#[derive(Debug)]
pub struct Rescan;

impl Operation for Rescan {
    type Params = Option<MovieId>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "rescan_movie",
        "Rescan movie",
        "Queue a rescan of the files on disk of one movie, or of every movie",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "rescan")
    .mcp(
        "radarr_rescan_movie",
        "Queue a rescan of the files on disk of one movie, or of every movie when movie_id is omitted. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    async fn call(
        client: &RadarrClient,
        movie_id: Option<MovieId>,
    ) -> radarr_core::Result<Receipt> {
        let command = client.commands().rescan_movie(movie_id).await?;
        Ok(queued("rescan", &command))
    }
}

cli!(Rescan, OptionalMovieArgs, |args| Ok(args.movie_id));
mcp!(
    Rescan, OptionalMovieArgs => Receipt,
    |args| Ok((args.movie_id, ())),
    |output, _shape: ()| output,
);

/// Renames one movie's files to the naming settings.
#[derive(Debug)]
pub struct Rename;

impl Operation for Rename {
    type Params = MovieId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "rename_files",
        "Rename files",
        "Queue a rename of one movie's files to the naming settings",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "rename")
    .mcp(
        "radarr_rename_files",
        "Queue a rename of one movie's files to the naming settings; preview it first with radarr_preview_movie_rename. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    async fn call(client: &RadarrClient, movie_id: MovieId) -> radarr_core::Result<Receipt> {
        let command = client.commands().rename_movie(movie_id).await?;
        Ok(queued("rename", &command))
    }
}

cli!(Rename, MovieArgs, |args| Ok(args.movie_id));
mcp!(
    Rename, MovieArgs => Receipt,
    |args| Ok((args.movie_id, ())),
    |output, _shape: ()| output,
);

/// Runs an RSS sync across every indexer.
#[derive(Debug)]
pub struct RssSync;

impl Operation for RssSync {
    type Params = ();
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "sync_rss",
        "Sync RSS",
        "Queue an RSS sync across every indexer",
        Policy::EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli(GROUP, "rss-sync")
    .mcp(
        "radarr_sync_rss",
        "Queue an RSS sync across every indexer, grabbing new releases monitored movies want. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Receipt> {
        let command = client.commands().rss_sync().await?;
        Ok(queued("rss-sync", &command))
    }
}

cli!(RssSync, CliNoArgs, |_args| Ok(()));
mcp!(
    RssSync, McpNoArgs => Receipt,
    |_args| Ok(((), ())),
    |output, _shape: ()| output,
);

/// Queues any Radarr command by name.
#[derive(Debug)]
pub struct Run;

impl Operation for Run {
    type Params = (String, Option<serde_json::Value>);
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "run_command",
        "Run command",
        "Queue any Radarr command by name, with its fields as a JSON object",
        Policy::DESTRUCTIVE_EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .long_about(
        "Queue any Radarr command by name, with its fields as a JSON object.\n\n\
         Radarr matches the name ignoring case and reads the command's fields from the top level \
         of the body, next to `name`. Nothing checks the name first: Radarr rejects an unknown one. \
         Examples: `Backup`, `CheckHealth`, `RefreshCollections`, `ImportListSync` (optional \
         `definitionId`), `DownloadedMoviesScan` (`path`; optional `downloadClientId`, \
         `importMode`), `RenameFiles` (`movieId`, `files`), `RenameMovieFolder` (`movieIds`), \
         `ClearBlocklist`, `CleanUpRecycleBin`, `DeleteLogFiles`, `ApplicationCheckUpdate`.",
    )
    .cli(GROUP, "run")
    .mcp(
        "radarr_run_command",
        "Queue any Radarr command by name, with its fields in body, such as Backup, CheckHealth, RefreshCollections, ImportListSync {definitionId}, DownloadedMoviesScan {path}, RenameFiles {movieId, files}, ClearBlocklist or DeleteLogFiles; Radarr rejects unknown names. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    fn target((name, body): &(String, Option<serde_json::Value>)) -> Option<String> {
        let fields = match body {
            Some(serde_json::Value::Object(fields)) if !fields.is_empty() => {
                format!(" with {}", quoted_fields(fields))
            }
            _ => String::new(),
        };
        Some(format!("Run command {}{fields}", quoted(name)))
    }

    fn check((name, body): &(String, Option<serde_json::Value>)) -> radarr_core::Result<()> {
        if name.trim().is_empty() {
            return Err(refused("name", "the command name must not be blank"));
        }
        let Some(body) = body else {
            return Ok(());
        };
        let Some(fields) = body.as_object() else {
            return Err(refused("body", "must be a JSON object"));
        };
        if fields
            .get("name")
            .is_some_and(|own| own.as_str() != Some(name))
        {
            return Err(refused("body", "its name differs from the command name"));
        }
        Ok(())
    }

    async fn call(
        client: &RadarrClient,
        params: (String, Option<serde_json::Value>),
    ) -> radarr_core::Result<Receipt> {
        Self::check(&params)?;
        let (name, body) = params;
        let command = client.commands().run(&name, body).await?;
        Ok(queued("run", &command))
    }
}

cli!(Run, CliRunCommandArgs, |args| {
    let body = args
        .body
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|source| crate::Failure::Serialize {
            field: "body",
            source,
        })?;
    Ok((args.name, body))
});
mcp!(
    Run, McpRunCommandArgs => Receipt,
    |args| Ok(((args.name, args.body), ())),
    |output, _shape: ()| output,
);

/// Imports manual-import candidates.
#[derive(Debug)]
pub struct CommitManualImport;

impl Operation for CommitManualImport {
    type Params = ManualImport;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "commit_manual_import",
        "Commit manual import",
        "Queue the import of manual-import candidates, moving or copying their files",
        Policy::DESTRUCTIVE_EXTERNAL_ACTION,
        views::RECEIPT,
    )
    .cli("manual-import", "commit")
    .mcp(
        "radarr_commit_manual_import",
        "Queue the import of manual-import candidates into their movies, moving or copying each file as import_mode says. Radarr runs it later: call radarr_get_command with the returned command id.",
    );

    fn target(import: &ManualImport) -> Option<String> {
        let mut movies: Vec<MovieId> = Vec::new();
        for movie in import.files.iter().filter_map(|file| file.movie_id) {
            if !movies.contains(&movie) {
                movies.push(movie);
            }
        }
        let (files, them) = match import.files.len() {
            1 => ("1 file".to_owned(), "it"),
            count => (format!("{count} files"), "them"),
        };
        let mode = match import.import_mode {
            ImportMode::Move => format!("moving {them}"),
            ImportMode::Copy => format!("copying {them}"),
            ImportMode::Auto => format!("moving or copying {them} as Radarr decides"),
        };
        Some(format!(
            "Import {files} into {}, {mode}",
            named("movie", &movies)
        ))
    }

    fn check(import: &ManualImport) -> radarr_core::Result<()> {
        if import.files.is_empty() {
            return Err(refused("files", "name at least one file to import"));
        }
        for (index, file) in import.files.iter().enumerate() {
            let missing = if file.path.as_deref().is_none_or(str::is_empty) {
                "path"
            } else if file.movie_id.is_none() {
                "movie id"
            } else {
                continue;
            };
            return Err(refused("files", format!("file {index} has no {missing}")));
        }
        Ok(())
    }

    async fn call(client: &RadarrClient, import: ManualImport) -> radarr_core::Result<Receipt> {
        let command = client
            .commands()
            .manual_import(import.files, import.import_mode)
            .await?;
        Ok(queued("import", &command))
    }
}

cli!(
    CommitManualImport,
    CliCommitManualImportArgs,
    |args, stdin| Ok(ManualImport::from_candidates(
        read_json(&args.file, stdin)?,
        args.import_mode
    ))
);
mcp!(
    CommitManualImport, McpCommitManualImportArgs => Receipt,
    |args| Ok((
        ManualImport::from_candidates(decode_objects("files", args.files)?, args.import_mode),
        (),
    )),
    |output, _shape: ()| output,
);
