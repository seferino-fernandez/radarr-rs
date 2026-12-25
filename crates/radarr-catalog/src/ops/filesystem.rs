//! The Radarr host's filesystem.

use radarr_core::client::BrowseQuery;
use radarr_core::models::{FileSystemMediaFileResource, FileSystemResult, FileSystemTypeResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::Full;
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "filesystem";

args! {
    /// Arguments of a directory listing.
    pub struct BrowseFilesystemArgs {
        /// Directory on the Radarr host; the filesystem roots when omitted.
        #[cfg_attr(feature = "cli", arg(long))]
        pub path: Option<String>,
        /// List files as well as directories.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub include_files: bool,
        /// Treat a path without a trailing slash as a folder.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub allow_folders_without_trailing_slashes: bool,
    }
}

args! {
    /// Arguments naming a path on the Radarr host.
    pub struct FilesystemPathArgs {
        /// Path on the Radarr host.
        pub path: String,
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<BrowseFilesystemArgs> for BrowseQuery {
    fn from(args: BrowseFilesystemArgs) -> Self {
        Self {
            path: args.path,
            include_files: args.include_files.then_some(true),
            allow_folders_without_trailing_slashes: args
                .allow_folders_without_trailing_slashes
                .then_some(true),
        }
    }
}

/// Lists a directory on the Radarr host.
#[derive(Debug)]
pub struct Browse;

impl Operation for Browse {
    type Params = BrowseQuery;
    type Output = Received<FileSystemResult>;
    const SPEC: Spec = Spec::new(
        "browse_filesystem",
        "Browse filesystem",
        "List the directories, and optionally files, at a path on the Radarr host",
        Policy::READ,
        views::FILESYSTEM,
    )
    .cli(GROUP, "browse")
    .mcp(
        "radarr_browse_filesystem",
        "List the directories, and with include_files the files, at a path on the Radarr host; omit path for the filesystem roots.",
    );

    async fn call(
        client: &RadarrClient,
        query: BrowseQuery,
    ) -> radarr_core::Result<Received<FileSystemResult>> {
        client.filesystem().browse(query).await
    }
}

cli!(Browse, BrowseFilesystemArgs, |args| Ok(args.into()));
mcp!(
    Browse, BrowseFilesystemArgs => Full<FileSystemResult>,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| Full(output),
);

/// Tells what kind of entry a path is.
#[derive(Debug)]
pub struct Type;

impl Operation for Type {
    type Params = String;
    type Output = Received<FileSystemTypeResource>;
    const SPEC: Spec = Spec::new(
        "get_filesystem_type",
        "Get filesystem type",
        "Tell whether a path on the Radarr host is a file or a folder",
        Policy::READ,
        views::FILESYSTEM_TYPE,
    )
    .cli(GROUP, "type")
    .mcp(
        "radarr_get_filesystem_type",
        "Tell whether a path on the Radarr host is a file or a folder.",
    );

    async fn call(
        client: &RadarrClient,
        path: String,
    ) -> radarr_core::Result<Received<FileSystemTypeResource>> {
        client.filesystem().kind(&path).await
    }
}

cli!(Type, FilesystemPathArgs, |args| Ok(args.path));
mcp!(
    Type, FilesystemPathArgs => Full<FileSystemTypeResource>,
    |args| Ok((args.path, ())),
    |output, _shape: ()| Full(output),
);

/// Lists the media files at a path.
#[derive(Debug)]
pub struct MediaFiles;

impl Operation for MediaFiles {
    type Params = String;
    type Output = Vec<Received<FileSystemMediaFileResource>>;
    const SPEC: Spec = Spec::new(
        "list_filesystem_media_files",
        "List filesystem media files",
        "List the media files at a path on the Radarr host",
        Policy::READ,
        views::FILESYSTEM_MEDIA_FILES,
    )
    .cli(GROUP, "media-files")
    .mcp(
        "radarr_list_filesystem_media_files",
        "List the media files at a path on the Radarr host, such as a download folder to import from.",
    );

    async fn call(
        client: &RadarrClient,
        path: String,
    ) -> radarr_core::Result<Vec<Received<FileSystemMediaFileResource>>> {
        client.filesystem().media_files(&path).await
    }
}

cli!(MediaFiles, FilesystemPathArgs, |args| Ok(args.path));
mcp!(
    MediaFiles, FilesystemPathArgs => Items<Full<FileSystemMediaFileResource>>,
    |args| Ok((args.path, ())),
    |output, _shape: ()| Items::from(output).map(Full),
);
