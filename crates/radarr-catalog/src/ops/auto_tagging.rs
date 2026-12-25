//! Rules that tag movies automatically.

use radarr_core::models::{AutoTaggingId, AutoTaggingResource, AutoTaggingSpecificationSchema};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, read_json};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs, decode_object};
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "auto-tagging";

args! {
    /// Arguments naming one auto-tagging rule.
    pub struct AutoTaggingIdArgs {
        /// Auto-tagging rule id.
        pub id: AutoTaggingId,
    }
}

/// CLI arguments of a new auto-tagging rule.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliCreateAutoTaggingArgs {
    /// JSON file with the whole rule, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of a new auto-tagging rule.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpCreateAutoTaggingArgs {
    /// The whole rule without an id; build specifications from `radarr_get_auto_tagging_schema`.
    pub resource: serde_json::Value,
}

/// CLI arguments replacing an auto-tagging rule.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateAutoTaggingArgs {
    /// Auto-tagging rule id.
    pub id: AutoTaggingId,
    /// JSON file with the whole rule, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments replacing an auto-tagging rule.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateAutoTaggingArgs {
    /// Auto-tagging rule id.
    pub id: AutoTaggingId,
    /// The whole rule from `radarr_get_auto_tagging`, edited.
    pub resource: serde_json::Value,
}

/// Lists every auto-tagging rule.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<AutoTaggingResource>>;
    const SPEC: Spec = Spec::new(
        "list_auto_tagging",
        "List auto-tagging rules",
        "List every auto-tagging rule",
        Policy::READ,
        views::AUTO_TAGGINGS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_auto_tagging",
        "List auto-tagging rules: each applies its tags to the movies matching its specifications.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<AutoTaggingResource>>> {
        client.auto_tagging().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<AutoTaggingResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one auto-tagging rule.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = AutoTaggingId;
    type Output = Received<AutoTaggingResource>;
    const SPEC: Spec = Spec::new(
        "get_auto_tagging",
        "Get auto-tagging rule",
        "Show one auto-tagging rule",
        Policy::READ,
        views::AUTO_TAGGING,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_auto_tagging",
        "Get one auto-tagging rule by id.",
    );

    async fn call(
        client: &RadarrClient,
        id: AutoTaggingId,
    ) -> radarr_core::Result<Received<AutoTaggingResource>> {
        client.auto_tagging().get(id).await
    }
}

cli!(Get, AutoTaggingIdArgs, |args| Ok(args.id));
mcp!(
    Get, AutoTaggingIdArgs => Full<AutoTaggingResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Creates an auto-tagging rule.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = AutoTaggingResource;
    type Output = Received<AutoTaggingResource>;
    const SPEC: Spec = Spec::new(
        "create_auto_tagging",
        "Create auto-tagging rule",
        "Create an auto-tagging rule from a JSON body",
        Policy::CLOSED_CREATE,
        views::AUTO_TAGGING,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_auto_tagging",
        "Create an auto-tagging rule from a whole object without an id; build its specifications from radarr_get_auto_tagging_schema.",
    );

    async fn call(
        client: &RadarrClient,
        rule: AutoTaggingResource,
    ) -> radarr_core::Result<Received<AutoTaggingResource>> {
        client.auto_tagging().create(rule).await
    }
}

cli!(Create, CliCreateAutoTaggingArgs, |args, stdin| read_json(
    &args.file, stdin
));
mcp!(
    Create, McpCreateAutoTaggingArgs => Full<AutoTaggingResource>,
    |args| Ok((decode_object("resource", args.resource)?, ())),
    |output, _shape: ()| Full(output),
);

/// Replaces an auto-tagging rule.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (AutoTaggingId, AutoTaggingResource);
    type Output = Received<AutoTaggingResource>;
    const SPEC: Spec = Spec::new(
        "update_auto_tagging",
        "Update auto-tagging rule",
        "Replace an auto-tagging rule with a JSON body",
        Policy::CLOSED_UPDATE,
        views::AUTO_TAGGING,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_auto_tagging",
        "Replace an auto-tagging rule by id with the whole object from radarr_get_auto_tagging, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, rule): (AutoTaggingId, AutoTaggingResource),
    ) -> radarr_core::Result<Received<AutoTaggingResource>> {
        client.auto_tagging().update(id, rule).await
    }
}

cli!(Update, CliUpdateAutoTaggingArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateAutoTaggingArgs => Full<AutoTaggingResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Deletes an auto-tagging rule.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = AutoTaggingId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_auto_tagging",
        "Delete auto-tagging rule",
        "Delete an auto-tagging rule",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_auto_tagging",
        "Delete an auto-tagging rule by id. Tags it already applied stay on their movies.",
    );

    fn target(id: &AutoTaggingId) -> Option<String> {
        Some(format!("Delete auto-tagging rule {id}"))
    }

    async fn call(client: &RadarrClient, id: AutoTaggingId) -> radarr_core::Result<Receipt> {
        client.auto_tagging().delete(id).await?;
        Ok(Receipt::ids("delete", "autoTaggingIds", [id]))
    }
}

cli!(Delete, AutoTaggingIdArgs, |args| Ok(args.id));
mcp!(
    Delete, AutoTaggingIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Lists the specification templates a rule is built from.
#[derive(Debug)]
pub struct Schema;

impl Operation for Schema {
    type Params = ();
    type Output = Vec<Received<AutoTaggingSpecificationSchema>>;
    const SPEC: Spec = Spec::new(
        "get_auto_tagging_schema",
        "Get auto-tagging schema",
        "List the specification templates an auto-tagging rule is built from",
        Policy::READ,
        views::AUTO_TAGGING_SCHEMA,
    )
    .cli(GROUP, "schema")
    .mcp(
        "radarr_get_auto_tagging_schema",
        "List the specification templates an auto-tagging rule is built from.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<AutoTaggingSpecificationSchema>>> {
        client.auto_tagging().schema().await
    }
}

cli!(Schema, CliNoArgs, |_args| Ok(()));
mcp!(
    Schema, McpNoArgs => Items<Full<AutoTaggingSpecificationSchema>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);
