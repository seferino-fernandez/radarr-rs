//! Delay profiles: how long Radarr waits for a better release per protocol,
//! in priority order.

use radarr_core::models::{DelayProfileId, DelayProfileResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, read_json};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs, decode_object};
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "delay-profiles";

args! {
    /// Arguments naming one delay profile.
    pub struct DelayProfileIdArgs {
        /// Delay profile id.
        pub id: DelayProfileId,
    }
}

args! {
    /// Arguments moving a delay profile in the priority order.
    pub struct ReorderDelayProfileArgs {
        /// Delay profile id to move.
        pub id: DelayProfileId,
        /// Place it directly after this delay profile; omit to move it to the top.
        #[cfg_attr(feature = "cli", arg(long))]
        pub after: Option<DelayProfileId>,
    }
}

/// CLI arguments of a new delay profile.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliCreateDelayProfileArgs {
    /// JSON file with the whole delay profile, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of a new delay profile.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpCreateDelayProfileArgs {
    /// The whole delay profile without an id.
    pub resource: serde_json::Value,
}

/// CLI arguments replacing a delay profile.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateDelayProfileArgs {
    /// Delay profile id.
    pub id: DelayProfileId,
    /// JSON file with the whole delay profile, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments replacing a delay profile.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateDelayProfileArgs {
    /// Delay profile id.
    pub id: DelayProfileId,
    /// The whole delay profile from `radarr_get_delay_profile`, edited.
    pub resource: serde_json::Value,
}

/// Lists every delay profile.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<DelayProfileResource>>;
    const SPEC: Spec = Spec::new(
        "list_delay_profiles",
        "List delay profiles",
        "List every delay profile in priority order",
        Policy::READ,
        views::DELAY_PROFILES,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_delay_profiles",
        "List delay profiles (per-protocol grab delays) in priority order.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<DelayProfileResource>>> {
        client.delay_profiles().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<DelayProfileResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one delay profile.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = DelayProfileId;
    type Output = Received<DelayProfileResource>;
    const SPEC: Spec = Spec::new(
        "get_delay_profile",
        "Get delay profile",
        "Show one delay profile",
        Policy::READ,
        views::DELAY_PROFILE,
    )
    .cli(GROUP, "get")
    .mcp("radarr_get_delay_profile", "Get one delay profile by id.");

    async fn call(
        client: &RadarrClient,
        id: DelayProfileId,
    ) -> radarr_core::Result<Received<DelayProfileResource>> {
        client.delay_profiles().get(id).await
    }
}

cli!(Get, DelayProfileIdArgs, |args| Ok(args.id));
mcp!(
    Get, DelayProfileIdArgs => Full<DelayProfileResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Creates a delay profile.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = DelayProfileResource;
    type Output = Received<DelayProfileResource>;
    const SPEC: Spec = Spec::new(
        "create_delay_profile",
        "Create delay profile",
        "Create a delay profile from a JSON body",
        Policy::CLOSED_CREATE,
        views::DELAY_PROFILE,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_delay_profile",
        "Create a delay profile from a whole object without an id; it applies to movies sharing one of its tags.",
    );

    async fn call(
        client: &RadarrClient,
        profile: DelayProfileResource,
    ) -> radarr_core::Result<Received<DelayProfileResource>> {
        client.delay_profiles().create(profile).await
    }
}

cli!(Create, CliCreateDelayProfileArgs, |args, stdin| read_json(
    &args.file, stdin
));
mcp!(
    Create, McpCreateDelayProfileArgs => Full<DelayProfileResource>,
    |args| Ok((decode_object("resource", args.resource)?, ())),
    |output, _shape: ()| Full(output),
);

/// Replaces a delay profile.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (DelayProfileId, DelayProfileResource);
    type Output = Received<DelayProfileResource>;
    const SPEC: Spec = Spec::new(
        "update_delay_profile",
        "Update delay profile",
        "Replace a delay profile with a JSON body",
        Policy::CLOSED_UPDATE,
        views::DELAY_PROFILE,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_delay_profile",
        "Replace a delay profile by id with the whole object from radarr_get_delay_profile, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, profile): (DelayProfileId, DelayProfileResource),
    ) -> radarr_core::Result<Received<DelayProfileResource>> {
        client.delay_profiles().update(id, profile).await
    }
}

cli!(Update, CliUpdateDelayProfileArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateDelayProfileArgs => Full<DelayProfileResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Deletes a delay profile.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = DelayProfileId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_delay_profile",
        "Delete delay profile",
        "Delete a delay profile",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_delay_profile",
        "Delete a delay profile by id; the default profile cannot be deleted.",
    );

    fn target(id: &DelayProfileId) -> Option<String> {
        Some(format!("Delete delay profile {id}"))
    }

    async fn call(client: &RadarrClient, id: DelayProfileId) -> radarr_core::Result<Receipt> {
        client.delay_profiles().delete(id).await?;
        Ok(Receipt::ids("delete", "delayProfileIds", [id]))
    }
}

cli!(Delete, DelayProfileIdArgs, |args| Ok(args.id));
mcp!(
    Delete, DelayProfileIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Moves a delay profile in the priority order.
#[derive(Debug)]
pub struct Reorder;

impl Operation for Reorder {
    type Params = (DelayProfileId, Option<DelayProfileId>);
    type Output = Vec<Received<DelayProfileResource>>;
    const SPEC: Spec = Spec::new(
        "reorder_delay_profile",
        "Reorder delay profile",
        "Move a delay profile directly after another, or to the top",
        Policy::CLOSED_UPDATE,
        views::DELAY_PROFILES,
    )
    .cli(GROUP, "reorder")
    .mcp(
        "radarr_reorder_delay_profile",
        "Move a delay profile in priority order, directly after `after`, or to the top when `after` is omitted; returns every profile in the new order.",
    );

    async fn call(
        client: &RadarrClient,
        (id, after): (DelayProfileId, Option<DelayProfileId>),
    ) -> radarr_core::Result<Vec<Received<DelayProfileResource>>> {
        client.delay_profiles().reorder(id, after).await
    }
}

cli!(Reorder, ReorderDelayProfileArgs, |args| Ok((
    args.id, args.after
)));
mcp!(
    Reorder, ReorderDelayProfileArgs => Items<Full<DelayProfileResource>>,
    |args| Ok(((args.id, args.after), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);
