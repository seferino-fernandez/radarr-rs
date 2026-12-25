//! Release profiles: terms a release must or must not contain.

use radarr_core::models::{ReleaseProfileId, ReleaseProfileResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, read_json};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs, decode_object};
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "release-profiles";

args! {
    /// Arguments naming one release profile.
    pub struct ReleaseProfileIdArgs {
        /// Release profile id.
        pub id: ReleaseProfileId,
    }
}

/// CLI arguments of a new release profile.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliCreateReleaseProfileArgs {
    /// JSON file with the whole release profile, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of a new release profile.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpCreateReleaseProfileArgs {
    /// The whole release profile without an id.
    pub resource: serde_json::Value,
}

/// CLI arguments replacing a release profile.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateReleaseProfileArgs {
    /// Release profile id.
    pub id: ReleaseProfileId,
    /// JSON file with the whole release profile, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments replacing a release profile.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateReleaseProfileArgs {
    /// Release profile id.
    pub id: ReleaseProfileId,
    /// The whole release profile from `radarr_get_release_profile`, edited.
    pub resource: serde_json::Value,
}

/// Lists every release profile.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<ReleaseProfileResource>>;
    const SPEC: Spec = Spec::new(
        "list_release_profiles",
        "List release profiles",
        "List every release profile",
        Policy::READ,
        views::RELEASE_PROFILES,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_release_profiles",
        "List release profiles: the terms a release must contain or must not contain.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<ReleaseProfileResource>>> {
        client.release_profiles().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<ReleaseProfileResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one release profile.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = ReleaseProfileId;
    type Output = Received<ReleaseProfileResource>;
    const SPEC: Spec = Spec::new(
        "get_release_profile",
        "Get release profile",
        "Show one release profile",
        Policy::READ,
        views::RELEASE_PROFILE,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_release_profile",
        "Get one release profile by id.",
    );

    async fn call(
        client: &RadarrClient,
        id: ReleaseProfileId,
    ) -> radarr_core::Result<Received<ReleaseProfileResource>> {
        client.release_profiles().get(id).await
    }
}

cli!(Get, ReleaseProfileIdArgs, |args| Ok(args.id));
mcp!(
    Get, ReleaseProfileIdArgs => Full<ReleaseProfileResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Creates a release profile.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = ReleaseProfileResource;
    type Output = Received<ReleaseProfileResource>;
    const SPEC: Spec = Spec::new(
        "create_release_profile",
        "Create release profile",
        "Create a release profile from a JSON body",
        Policy::CLOSED_CREATE,
        views::RELEASE_PROFILE,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_release_profile",
        "Create a release profile from a whole object without an id.",
    );

    async fn call(
        client: &RadarrClient,
        profile: ReleaseProfileResource,
    ) -> radarr_core::Result<Received<ReleaseProfileResource>> {
        client.release_profiles().create(profile).await
    }
}

cli!(
    Create,
    CliCreateReleaseProfileArgs,
    |args, stdin| read_json(&args.file, stdin)
);
mcp!(
    Create, McpCreateReleaseProfileArgs => Full<ReleaseProfileResource>,
    |args| Ok((decode_object("resource", args.resource)?, ())),
    |output, _shape: ()| Full(output),
);

/// Replaces a release profile.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (ReleaseProfileId, ReleaseProfileResource);
    type Output = Received<ReleaseProfileResource>;
    const SPEC: Spec = Spec::new(
        "update_release_profile",
        "Update release profile",
        "Replace a release profile with a JSON body",
        Policy::CLOSED_UPDATE,
        views::RELEASE_PROFILE,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_release_profile",
        "Replace a release profile by id with the whole object from radarr_get_release_profile, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, profile): (ReleaseProfileId, ReleaseProfileResource),
    ) -> radarr_core::Result<Received<ReleaseProfileResource>> {
        client.release_profiles().update(id, profile).await
    }
}

cli!(Update, CliUpdateReleaseProfileArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateReleaseProfileArgs => Full<ReleaseProfileResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Deletes a release profile.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = ReleaseProfileId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_release_profile",
        "Delete release profile",
        "Delete a release profile",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_release_profile",
        "Delete a release profile by id.",
    );

    fn target(id: &ReleaseProfileId) -> Option<String> {
        Some(format!("Delete release profile {id}"))
    }

    async fn call(client: &RadarrClient, id: ReleaseProfileId) -> radarr_core::Result<Receipt> {
        client.release_profiles().delete(id).await?;
        Ok(Receipt::ids("delete", "releaseProfileIds", [id]))
    }
}

cli!(Delete, ReleaseProfileIdArgs, |args| Ok(args.id));
mcp!(
    Delete, ReleaseProfileIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);
