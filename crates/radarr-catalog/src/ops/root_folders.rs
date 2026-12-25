//! Root folders: where movie folders live on the Radarr host.

use radarr_core::models::{RootFolderId, RootFolderResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::NoArgs as CliNoArgs;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs};
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "root-folders";

args! {
    /// Arguments naming one root folder.
    pub struct RootFolderIdArgs {
        /// Root folder id.
        pub id: RootFolderId,
    }
}

args! {
    /// Arguments of a new root folder.
    pub struct CreateRootFolderArgs {
        /// Folder path on the Radarr host.
        pub path: String,
    }
}

/// Lists every root folder.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<RootFolderResource>>;
    const SPEC: Spec = Spec::new(
        "list_root_folders",
        "List root folders",
        "List every root folder with its free space",
        Policy::READ,
        views::ROOT_FOLDERS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_root_folders",
        "List root folders with their free space and unmapped folders; a movie is added under one of these paths.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<RootFolderResource>>> {
        client.root_folders().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<RootFolderResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one root folder.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = RootFolderId;
    type Output = Received<RootFolderResource>;
    const SPEC: Spec = Spec::new(
        "get_root_folder",
        "Get root folder",
        "Show one root folder",
        Policy::READ,
        views::ROOT_FOLDER,
    )
    .cli(GROUP, "get")
    .mcp("radarr_get_root_folder", "Get one root folder by id.");

    async fn call(
        client: &RadarrClient,
        id: RootFolderId,
    ) -> radarr_core::Result<Received<RootFolderResource>> {
        client.root_folders().get(id).await
    }
}

cli!(Get, RootFolderIdArgs, |args| Ok(args.id));
mcp!(
    Get, RootFolderIdArgs => Full<RootFolderResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Registers a root folder.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = String;
    type Output = Received<RootFolderResource>;
    const SPEC: Spec = Spec::new(
        "create_root_folder",
        "Create root folder",
        "Register a folder on the Radarr host as a root folder",
        Policy::CLOSED_CREATE,
        views::ROOT_FOLDER,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_root_folder",
        "Register a folder path on the Radarr host as a root folder and return it with its id.",
    );

    async fn call(
        client: &RadarrClient,
        path: String,
    ) -> radarr_core::Result<Received<RootFolderResource>> {
        client
            .root_folders()
            .create(RootFolderResource {
                path: Some(path),
                ..RootFolderResource::default()
            })
            .await
    }
}

cli!(Create, CreateRootFolderArgs, |args| Ok(args.path));
mcp!(
    Create, CreateRootFolderArgs => Full<RootFolderResource>,
    |args| Ok((args.path, ())),
    |output, _shape: ()| Full(output),
);

/// Removes a root folder.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = RootFolderId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_root_folder",
        "Delete root folder",
        "Remove a root folder; the folder and its movies stay on disk",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_root_folder",
        "Remove a root folder by id; the folder and the movies in it stay on disk.",
    );

    fn target(id: &RootFolderId) -> Option<String> {
        Some(format!(
            "Remove root folder {id} and leave its files on disk"
        ))
    }

    async fn call(client: &RadarrClient, id: RootFolderId) -> radarr_core::Result<Receipt> {
        client.root_folders().delete(id).await?;
        Ok(Receipt::ids("delete", "rootFolderIds", [id]))
    }
}

cli!(Delete, RootFolderIdArgs, |args| Ok(args.id));
mcp!(
    Delete, RootFolderIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);
