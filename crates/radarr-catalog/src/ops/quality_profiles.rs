//! Quality profiles: which qualities and custom-format scores a movie may
//! be grabbed and upgraded at.

use radarr_core::models::{QualityProfileId, QualityProfileResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, read_json};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs, decode_object};
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "quality-profiles";

args! {
    /// Arguments naming one quality profile.
    pub struct QualityProfileIdArgs {
        /// Quality profile id.
        pub id: QualityProfileId,
    }
}

/// CLI arguments of a new quality profile.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliCreateQualityProfileArgs {
    /// JSON file with the whole profile, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of a new quality profile.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpCreateQualityProfileArgs {
    /// The whole profile without an id; start from `radarr_get_quality_profile_schema`.
    pub resource: serde_json::Value,
}

/// CLI arguments replacing a quality profile.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateQualityProfileArgs {
    /// Quality profile id.
    pub id: QualityProfileId,
    /// JSON file with the whole profile, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments replacing a quality profile.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateQualityProfileArgs {
    /// Quality profile id.
    pub id: QualityProfileId,
    /// The whole profile from `radarr_get_quality_profile`, edited.
    pub resource: serde_json::Value,
}

/// Lists every quality profile.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<QualityProfileResource>>;
    const SPEC: Spec = Spec::new(
        "list_quality_profiles",
        "List quality profiles",
        "List every quality profile",
        Policy::READ,
        views::QUALITY_PROFILES,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_quality_profiles",
        "List every quality profile with its allowed qualities, cutoff and custom-format scores.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<QualityProfileResource>>> {
        client.quality_profiles().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<QualityProfileResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one quality profile.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = QualityProfileId;
    type Output = Received<QualityProfileResource>;
    const SPEC: Spec = Spec::new(
        "get_quality_profile",
        "Get quality profile",
        "Show one quality profile",
        Policy::READ,
        views::QUALITY_PROFILE,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_quality_profile",
        "Get one quality profile by id.",
    );

    async fn call(
        client: &RadarrClient,
        id: QualityProfileId,
    ) -> radarr_core::Result<Received<QualityProfileResource>> {
        client.quality_profiles().get(id).await
    }
}

cli!(Get, QualityProfileIdArgs, |args| Ok(args.id));
mcp!(
    Get, QualityProfileIdArgs => Full<QualityProfileResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Creates a quality profile.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = QualityProfileResource;
    type Output = Received<QualityProfileResource>;
    const SPEC: Spec = Spec::new(
        "create_quality_profile",
        "Create quality profile",
        "Create a quality profile from a JSON body",
        Policy::CLOSED_CREATE,
        views::QUALITY_PROFILE,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_quality_profile",
        "Create a quality profile from a whole object without an id; start from radarr_get_quality_profile_schema.",
    );

    async fn call(
        client: &RadarrClient,
        profile: QualityProfileResource,
    ) -> radarr_core::Result<Received<QualityProfileResource>> {
        client.quality_profiles().create(profile).await
    }
}

cli!(
    Create,
    CliCreateQualityProfileArgs,
    |args, stdin| read_json(&args.file, stdin)
);
mcp!(
    Create, McpCreateQualityProfileArgs => Full<QualityProfileResource>,
    |args| Ok((decode_object("resource", args.resource)?, ())),
    |output, _shape: ()| Full(output),
);

/// Replaces a quality profile.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (QualityProfileId, QualityProfileResource);
    type Output = Received<QualityProfileResource>;
    const SPEC: Spec = Spec::new(
        "update_quality_profile",
        "Update quality profile",
        "Replace a quality profile with a JSON body",
        Policy::CLOSED_UPDATE,
        views::QUALITY_PROFILE,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_quality_profile",
        "Replace a quality profile by id with the whole object from radarr_get_quality_profile, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, profile): (QualityProfileId, QualityProfileResource),
    ) -> radarr_core::Result<Received<QualityProfileResource>> {
        client.quality_profiles().update(id, profile).await
    }
}

cli!(Update, CliUpdateQualityProfileArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateQualityProfileArgs => Full<QualityProfileResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Deletes a quality profile.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = QualityProfileId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_quality_profile",
        "Delete quality profile",
        "Delete a quality profile",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_quality_profile",
        "Delete a quality profile by id; Radarr refuses while movies, lists or collections use it.",
    );

    fn target(id: &QualityProfileId) -> Option<String> {
        Some(format!("Delete quality profile {id}"))
    }

    async fn call(client: &RadarrClient, id: QualityProfileId) -> radarr_core::Result<Receipt> {
        client.quality_profiles().delete(id).await?;
        Ok(Receipt::ids("delete", "qualityProfileIds", [id]))
    }
}

cli!(Delete, QualityProfileIdArgs, |args| Ok(args.id));
mcp!(
    Delete, QualityProfileIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Shows the blank template a new quality profile is authored from.
#[derive(Debug)]
pub struct Schema;

impl Operation for Schema {
    type Params = ();
    type Output = Received<QualityProfileResource>;
    const SPEC: Spec = Spec::new(
        "get_quality_profile_schema",
        "Get quality profile schema",
        "Show the blank template a new quality profile is authored from",
        Policy::READ,
        views::QUALITY_PROFILE_SCHEMA,
    )
    .cli(GROUP, "schema")
    .mcp(
        "radarr_get_quality_profile_schema",
        "Get a blank quality-profile template with every quality and custom format; edit it and pass it to radarr_create_quality_profile.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Received<QualityProfileResource>> {
        client.quality_profiles().schema().await
    }
}

cli!(Schema, CliNoArgs, |_args| Ok(()));
mcp!(
    Schema, McpNoArgs => Full<QualityProfileResource>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Full(output),
);
