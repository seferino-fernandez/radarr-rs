//! Application log entries and the application and update log files.

use radarr_core::client::{LogQuery, Paging};
#[cfg(any(feature = "cli", feature = "mcp"))]
use radarr_core::models::LogLevel;
use radarr_core::models::{LogFileResource, LogResource, Page};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::PageArgs;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, PageNumber, PageSize, ShownPage, paging};
use crate::views::LogFileContent;
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "logs";

/// Which log files to read: Radarr's own or its updater's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "cli", derive(clap::ValueEnum))]
#[cfg_attr(
    feature = "mcp",
    derive(serde::Deserialize, schemars::JsonSchema),
    serde(rename_all = "snake_case")
)]
pub enum LogSource {
    /// The application log.
    #[default]
    App,
    /// The updater's log.
    Update,
}

/// What [`List`] reads: the minimum level and the page.
#[derive(Clone, Debug, Default)]
pub struct ListLogs {
    /// Filters Radarr applies.
    pub query: LogQuery,
    /// The page.
    pub paging: Paging,
}

/// What [`File`] reads.
#[derive(Clone, Debug, Default)]
pub struct ReadLogFile {
    /// Application or update log.
    pub source: LogSource,
    /// The file; the most recently written one when `None`.
    pub filename: Option<String>,
    /// How many last lines to keep; every line when `None`.
    pub tail: Option<usize>,
}

/// CLI arguments of `logs list`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliListLogsArgs {
    /// Only entries at this level or more severe.
    #[arg(long)]
    pub level: Option<LogLevel>,
    /// The page.
    #[command(flatten)]
    pub page: PageArgs,
}

/// MCP arguments of `radarr_list_logs`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpListLogsArgs {
    /// Only entries at this level or more severe.
    pub level: Option<LogLevel>,
    /// Page to return.
    #[serde(default)]
    pub page: PageNumber,
    /// Log entries per page.
    #[serde(default)]
    pub page_size: PageSize,
}

args! {
    /// Arguments choosing the application or update log.
    pub struct LogSourceArgs {
        /// `app` for Radarr's own log, `update` for its updater's.
        #[cfg_attr(feature = "cli", arg(long, value_enum, default_value = "app"))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub source: LogSource,
    }
}

args! {
    /// Arguments naming one log file and how much of it to read.
    pub struct ReadLogFileArgs {
        /// `app` for Radarr's own log, `update` for its updater's.
        #[cfg_attr(feature = "cli", arg(long, value_enum, default_value = "app"))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub source: LogSource,
        /// Filename as the file list shows it; the most recently written file when omitted.
        pub filename: Option<String>,
        /// Keep only this many last lines.
        #[cfg_attr(feature = "cli", arg(long))]
        pub tail: Option<usize>,
    }
}

/// Lists one page of application log entries.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ListLogs;
    type Output = Received<Page<LogResource>>;
    const SPEC: Spec = Spec::new(
        "list_logs",
        "List logs",
        "List one page of application log entries",
        Policy::READ,
        views::LOG_PAGE,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_logs",
        "List application log entries, newest first, one page at a time, optionally only those at a level or more severe.",
    );

    async fn call(
        client: &RadarrClient,
        params: ListLogs,
    ) -> radarr_core::Result<Received<Page<LogResource>>> {
        client.logs().list(params.paging, params.query).await
    }
}

cli!(List, CliListLogsArgs, |args| Ok(ListLogs {
    query: LogQuery { level: args.level },
    paging: args.page.paging(),
}));
mcp!(
    List, McpListLogsArgs => ShownPage<Full<LogResource>, LogResource>,
    |args| Ok((
        ListLogs {
            query: LogQuery { level: args.level },
            paging: paging(args.page, args.page_size),
        },
        (),
    )),
    |output, _shape: ()| ShownPage::full(output),
);

/// Lists the application or update log files.
#[derive(Debug)]
pub struct Files;

impl Operation for Files {
    type Params = LogSource;
    type Output = Vec<Received<LogFileResource>>;
    const SPEC: Spec = Spec::new(
        "list_log_files",
        "List log files",
        "List the application or update log files",
        Policy::READ,
        views::LOG_FILES,
    )
    .cli(GROUP, "files")
    .mcp(
        "radarr_list_log_files",
        "List the application log files, or the updater's with source update, with their last write times; read one with radarr_get_log_file.",
    );

    async fn call(
        client: &RadarrClient,
        source: LogSource,
    ) -> radarr_core::Result<Vec<Received<LogFileResource>>> {
        match source {
            LogSource::App => client.logs().files().await,
            LogSource::Update => client.logs().update_files().await,
        }
    }
}

cli!(Files, LogSourceArgs, |args| Ok(args.source));
mcp!(
    Files, LogSourceArgs => Items<Full<LogFileResource>>,
    |args| Ok((args.source, ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Reads an application or update log file.
#[derive(Debug)]
pub struct File;

impl Operation for File {
    type Params = ReadLogFile;
    type Output = LogFileContent;
    const SPEC: Spec = Spec::new(
        "get_log_file",
        "Get log file",
        "Read an application or update log file, optionally only its last lines",
        Policy::READ,
        views::LOG_FILE,
    )
    .cli(GROUP, "file")
    .mcp(
        "radarr_get_log_file",
        "Read an application log file, or the updater's with source update: the newest one unless filename names another, and only the last tail lines when given.",
    );

    async fn call(client: &RadarrClient, read: ReadLogFile) -> radarr_core::Result<LogFileContent> {
        let logs = client.logs();
        let filename = if let Some(filename) = read.filename {
            filename
        } else {
            let (newest, kind) = match read.source {
                LogSource::App => (logs.newest_file().await?, "application"),
                LogSource::Update => (logs.newest_update_file().await?, "update"),
            };
            newest.ok_or_else(|| radarr_core::Error::Unmatched {
                message: format!("Radarr has no {kind} log files to read"),
            })?
        };
        let text = match read.source {
            LogSource::App => logs.file(&filename).await?,
            LogSource::Update => logs.update_file(&filename).await?,
        };
        Ok(LogFileContent::new(filename, text, read.tail))
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<ReadLogFileArgs> for ReadLogFile {
    fn from(args: ReadLogFileArgs) -> Self {
        Self {
            source: args.source,
            filename: args.filename,
            tail: args.tail,
        }
    }
}

cli!(File, ReadLogFileArgs, |args| Ok(args.into()));
mcp!(
    File, ReadLogFileArgs => LogFileContent,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| output,
);
