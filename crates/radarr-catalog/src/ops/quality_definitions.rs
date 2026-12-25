//! Quality definitions: the size limits of each quality.

use radarr_core::models::{
    QualityDefinitionId, QualityDefinitionLimitsResource, QualityDefinitionResource,
};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, read_json, read_json_array};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs, decode_object, decode_objects};
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "quality-definitions";

args! {
    /// Arguments naming one quality definition.
    pub struct QualityDefinitionIdArgs {
        /// Quality definition id.
        pub id: QualityDefinitionId,
    }
}

/// CLI arguments replacing a quality definition.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateQualityDefinitionArgs {
    /// Quality definition id.
    pub id: QualityDefinitionId,
    /// JSON file with the whole quality definition, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments replacing a quality definition.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateQualityDefinitionArgs {
    /// Quality definition id.
    pub id: QualityDefinitionId,
    /// The whole quality definition from `radarr_get_quality_definition`, edited.
    pub resource: serde_json::Value,
}

/// CLI arguments replacing many quality definitions.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliBulkUpdateQualityDefinitionsArgs {
    /// JSON file with an array of whole quality definitions, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments replacing many quality definitions.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpBulkUpdateQualityDefinitionsArgs {
    /// A non-empty array of whole quality definitions, each with its id.
    pub resource: serde_json::Value,
}

/// Lists every quality definition.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<QualityDefinitionResource>>;
    const SPEC: Spec = Spec::new(
        "list_quality_definitions",
        "List quality definitions",
        "List every quality definition with its size limits",
        Policy::READ,
        views::QUALITY_DEFINITIONS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_quality_definitions",
        "List quality definitions: the minimum, preferred and maximum size per quality, in MB per minute.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<QualityDefinitionResource>>> {
        client.quality_definitions().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<QualityDefinitionResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one quality definition.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = QualityDefinitionId;
    type Output = Received<QualityDefinitionResource>;
    const SPEC: Spec = Spec::new(
        "get_quality_definition",
        "Get quality definition",
        "Show one quality definition",
        Policy::READ,
        views::QUALITY_DEFINITION,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_quality_definition",
        "Get one quality definition by id.",
    );

    async fn call(
        client: &RadarrClient,
        id: QualityDefinitionId,
    ) -> radarr_core::Result<Received<QualityDefinitionResource>> {
        client.quality_definitions().get(id).await
    }
}

cli!(Get, QualityDefinitionIdArgs, |args| Ok(args.id));
mcp!(
    Get, QualityDefinitionIdArgs => Full<QualityDefinitionResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Shows the bounds a quality definition's sizes must stay within.
#[derive(Debug)]
pub struct Limits;

impl Operation for Limits {
    type Params = ();
    type Output = Received<QualityDefinitionLimitsResource>;
    const SPEC: Spec = Spec::new(
        "get_quality_definition_limits",
        "Get quality definition limits",
        "Show the bounds a quality definition's sizes must stay within",
        Policy::READ,
        views::QUALITY_DEFINITION_LIMITS,
    )
    .cli(GROUP, "limits")
    .mcp(
        "radarr_get_quality_definition_limits",
        "Get the minimum and maximum sizes a quality definition accepts.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Received<QualityDefinitionLimitsResource>> {
        client.quality_definitions().limits().await
    }
}

cli!(Limits, CliNoArgs, |_args| Ok(()));
mcp!(
    Limits, McpNoArgs => Full<QualityDefinitionLimitsResource>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Full(output),
);

/// Replaces one quality definition.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (QualityDefinitionId, QualityDefinitionResource);
    type Output = Received<QualityDefinitionResource>;
    const SPEC: Spec = Spec::new(
        "update_quality_definition",
        "Update quality definition",
        "Replace one quality definition with a JSON body",
        Policy::CLOSED_UPDATE,
        views::QUALITY_DEFINITION,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_quality_definition",
        "Replace one quality definition by id with the whole object from radarr_get_quality_definition, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, definition): (QualityDefinitionId, QualityDefinitionResource),
    ) -> radarr_core::Result<Received<QualityDefinitionResource>> {
        client.quality_definitions().update(id, definition).await
    }
}

cli!(Update, CliUpdateQualityDefinitionArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateQualityDefinitionArgs => Full<QualityDefinitionResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Replaces many quality definitions at once.
#[derive(Debug)]
pub struct BulkUpdate;

impl Operation for BulkUpdate {
    type Params = Vec<QualityDefinitionResource>;
    type Output = Vec<Received<QualityDefinitionResource>>;
    const SPEC: Spec = Spec::new(
        "bulk_update_quality_definitions",
        "Bulk update quality definitions",
        "Replace many quality definitions from a JSON array",
        Policy::CLOSED_UPDATE,
        views::QUALITY_DEFINITIONS,
    )
    .cli(GROUP, "bulk-edit")
    .mcp(
        "radarr_bulk_update_quality_definitions",
        "Replace many quality definitions from an array of whole objects, each with its id; returns every quality definition.",
    );

    async fn call(
        client: &RadarrClient,
        definitions: Vec<QualityDefinitionResource>,
    ) -> radarr_core::Result<Vec<Received<QualityDefinitionResource>>> {
        client.quality_definitions().bulk_update(definitions).await
    }
}

cli!(
    BulkUpdate,
    CliBulkUpdateQualityDefinitionsArgs,
    |args, stdin| read_json_array(&args.file, stdin)
);
mcp!(
    BulkUpdate, McpBulkUpdateQualityDefinitionsArgs => Items<Full<QualityDefinitionResource>>,
    |args| Ok((decode_objects("resource", args.resource)?, ())),
    |output, _shape: ()| Items::from(output).map(Full),
);
