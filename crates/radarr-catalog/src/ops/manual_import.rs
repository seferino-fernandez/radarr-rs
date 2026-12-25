//! Files waiting for a manual import.

use radarr_core::client::ManualImportQuery;
#[cfg(any(feature = "cli", feature = "mcp"))]
use radarr_core::models::MovieId;
use radarr_core::models::{ManualImportReprocessResource, ManualImportResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::read_json_array;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, decode_objects};
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "manual-import";

args! {
    /// Arguments naming where the candidate files are: a folder, a finished download or a movie's own folder.
    pub struct ListManualImportArgs {
        /// Folder on the Radarr host to scan; ignored with a download id or a movie id.
        #[cfg_attr(feature = "cli", arg(long))]
        pub folder: Option<String>,
        /// The download's id in the download client; scans the folder that download was saved to.
        #[cfg_attr(feature = "cli", arg(long))]
        pub download_id: Option<String>,
        /// Without a download id, scans this movie's own folder; with one, matches the download's files against this movie.
        #[cfg_attr(feature = "cli", arg(long))]
        pub movie_id: Option<MovieId>,
        /// Leave out files Radarr already imported; ignored when a movie's own folder is scanned.
        #[cfg_attr(feature = "cli", arg(long))]
        pub filter_existing_files: Option<bool>,
    }
}

/// CLI arguments of `manual-import reprocess`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliReprocessArgs {
    /// JSON file with an array of candidates, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of `radarr_reprocess_manual_import`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpReprocessArgs {
    /// A non-empty array of candidates from `radarr_list_manual_import`, edited.
    pub files: serde_json::Value,
}

/// Lists the files a folder, a download or a movie's own folder would import.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ManualImportQuery;
    type Output = Vec<Received<ManualImportResource>>;
    const SPEC: Spec = Spec::new(
        "list_manual_import",
        "List manual import",
        "List the files a folder, download or movie's own folder would import, with Radarr's match for each",
        Policy::READ,
        views::MANUAL_IMPORT,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_manual_import",
        "List the candidate files of a folder, a finished download or a movie's own folder, each with the movie, quality and rejections Radarr matched.",
    );

    async fn call(
        client: &RadarrClient,
        query: ManualImportQuery,
    ) -> radarr_core::Result<Vec<Received<ManualImportResource>>> {
        client.manual_import().list(query).await
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<ListManualImportArgs> for ManualImportQuery {
    fn from(args: ListManualImportArgs) -> Self {
        Self {
            folder: args.folder,
            download_id: args.download_id,
            movie_id: args.movie_id,
            filter_existing_files: args.filter_existing_files,
        }
    }
}

cli!(List, ListManualImportArgs, |args| Ok(args.into()));
mcp!(
    List, ListManualImportArgs => Items<Full<ManualImportResource>>,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Re-evaluates candidates after their movie, quality or languages change.
#[derive(Debug)]
pub struct Reprocess;

impl Operation for Reprocess {
    type Params = Vec<ManualImportReprocessResource>;
    type Output = Vec<Received<ManualImportReprocessResource>>;
    const SPEC: Spec = Spec::new(
        "reprocess_manual_import",
        "Reprocess manual import",
        "Re-evaluate candidates after editing their movie, quality or languages",
        Policy::READ,
        views::MANUAL_IMPORT_REPROCESS,
    )
    .cli(GROUP, "reprocess")
    .mcp(
        "radarr_reprocess_manual_import",
        "Re-evaluate manual-import candidates after editing their movie, quality, languages or release group; imports nothing.",
    );

    async fn call(
        client: &RadarrClient,
        items: Vec<ManualImportReprocessResource>,
    ) -> radarr_core::Result<Vec<Received<ManualImportReprocessResource>>> {
        client.manual_import().reprocess(items).await
    }
}

cli!(Reprocess, CliReprocessArgs, |args, stdin| read_json_array(
    &args.file, stdin
));
mcp!(
    Reprocess, McpReprocessArgs => Items<Full<ManualImportReprocessResource>>,
    |args| Ok((decode_objects("files", args.files)?, ())),
    |output, _shape: ()| Items::from(output).map(Full),
);
