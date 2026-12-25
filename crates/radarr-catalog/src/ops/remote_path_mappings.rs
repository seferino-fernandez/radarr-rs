//! Remote path mappings: how a download client's paths read on the Radarr
//! host.

use radarr_core::models::{RemotePathMappingId, RemotePathMappingResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::NoArgs as CliNoArgs;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs};
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "remote-path-mappings";

args! {
    /// Arguments naming one remote path mapping.
    pub struct RemotePathMappingIdArgs {
        /// Remote path mapping id.
        pub id: RemotePathMappingId,
    }
}

args! {
    /// Arguments of a new remote path mapping.
    pub struct CreateRemotePathMappingArgs {
        /// Download client host, as its settings name it.
        #[cfg_attr(feature = "cli", arg(long))]
        pub host: String,
        /// Path as the download client reports it.
        #[cfg_attr(feature = "cli", arg(long))]
        pub remote_path: String,
        /// The same path as the Radarr host sees it.
        #[cfg_attr(feature = "cli", arg(long))]
        pub local_path: String,
    }
}

args! {
    /// Arguments replacing a remote path mapping.
    pub struct UpdateRemotePathMappingArgs {
        /// Remote path mapping id.
        pub id: RemotePathMappingId,
        /// Download client host, as its settings name it.
        #[cfg_attr(feature = "cli", arg(long))]
        pub host: String,
        /// Path as the download client reports it.
        #[cfg_attr(feature = "cli", arg(long))]
        pub remote_path: String,
        /// The same path as the Radarr host sees it.
        #[cfg_attr(feature = "cli", arg(long))]
        pub local_path: String,
    }
}

/// The mapping a create or update sends.
#[cfg(any(feature = "cli", feature = "mcp"))]
fn mapping(host: String, remote_path: String, local_path: String) -> RemotePathMappingResource {
    RemotePathMappingResource {
        host: Some(host),
        remote_path: Some(remote_path),
        local_path: Some(local_path),
        ..RemotePathMappingResource::default()
    }
}

/// Lists every remote path mapping.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<RemotePathMappingResource>>;
    const SPEC: Spec = Spec::new(
        "list_remote_path_mappings",
        "List remote path mappings",
        "List every download-client remote path mapping",
        Policy::READ,
        views::REMOTE_PATH_MAPPINGS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_remote_path_mappings",
        "List download-client remote path mappings as {id, host, remotePath, localPath}.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<RemotePathMappingResource>>> {
        client.remote_path_mappings().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<RemotePathMappingResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one remote path mapping.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = RemotePathMappingId;
    type Output = Received<RemotePathMappingResource>;
    const SPEC: Spec = Spec::new(
        "get_remote_path_mapping",
        "Get remote path mapping",
        "Show one remote path mapping",
        Policy::READ,
        views::REMOTE_PATH_MAPPING,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_remote_path_mapping",
        "Get one remote path mapping by id.",
    );

    async fn call(
        client: &RadarrClient,
        id: RemotePathMappingId,
    ) -> radarr_core::Result<Received<RemotePathMappingResource>> {
        client.remote_path_mappings().get(id).await
    }
}

cli!(Get, RemotePathMappingIdArgs, |args| Ok(args.id));
mcp!(
    Get, RemotePathMappingIdArgs => Full<RemotePathMappingResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Creates a remote path mapping.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = RemotePathMappingResource;
    type Output = Received<RemotePathMappingResource>;
    const SPEC: Spec = Spec::new(
        "create_remote_path_mapping",
        "Create remote path mapping",
        "Map a download client's path to the path the Radarr host sees",
        Policy::CLOSED_CREATE,
        views::REMOTE_PATH_MAPPING,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_remote_path_mapping",
        "Map a download client host's remote path to the local path the Radarr host sees, and return the mapping with its id.",
    );

    async fn call(
        client: &RadarrClient,
        mapping: RemotePathMappingResource,
    ) -> radarr_core::Result<Received<RemotePathMappingResource>> {
        client.remote_path_mappings().create(mapping).await
    }
}

cli!(Create, CreateRemotePathMappingArgs, |args| Ok(mapping(
    args.host,
    args.remote_path,
    args.local_path
)));
mcp!(
    Create, CreateRemotePathMappingArgs => Full<RemotePathMappingResource>,
    |args| Ok((mapping(args.host, args.remote_path, args.local_path), ())),
    |output, _shape: ()| Full(output),
);

/// Replaces a remote path mapping.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (RemotePathMappingId, RemotePathMappingResource);
    type Output = Received<RemotePathMappingResource>;
    const SPEC: Spec = Spec::new(
        "update_remote_path_mapping",
        "Update remote path mapping",
        "Replace a remote path mapping's host and paths",
        Policy::CLOSED_UPDATE,
        views::REMOTE_PATH_MAPPING,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_remote_path_mapping",
        "Replace a remote path mapping's host, remote path and local path by id.",
    );

    async fn call(
        client: &RadarrClient,
        (id, mapping): (RemotePathMappingId, RemotePathMappingResource),
    ) -> radarr_core::Result<Received<RemotePathMappingResource>> {
        client.remote_path_mappings().update(id, mapping).await
    }
}

cli!(Update, UpdateRemotePathMappingArgs, |args| Ok((
    args.id,
    mapping(args.host, args.remote_path, args.local_path)
)));
mcp!(
    Update, UpdateRemotePathMappingArgs => Full<RemotePathMappingResource>,
    |args| Ok((
        (args.id, mapping(args.host, args.remote_path, args.local_path)),
        (),
    )),
    |output, _shape: ()| Full(output),
);

/// Deletes a remote path mapping.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = RemotePathMappingId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_remote_path_mapping",
        "Delete remote path mapping",
        "Delete a remote path mapping",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_remote_path_mapping",
        "Delete a download-client remote path mapping by id.",
    );

    fn target(id: &RemotePathMappingId) -> Option<String> {
        Some(format!("Delete remote path mapping {id}"))
    }

    async fn call(client: &RadarrClient, id: RemotePathMappingId) -> radarr_core::Result<Receipt> {
        client.remote_path_mappings().delete(id).await?;
        Ok(Receipt::ids("delete", "remotePathMappingIds", [id]))
    }
}

cli!(Delete, RemotePathMappingIdArgs, |args| Ok(args.id));
mcp!(
    Delete, RemotePathMappingIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);
