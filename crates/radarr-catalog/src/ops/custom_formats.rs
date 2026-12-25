//! Custom formats: the release conditions that quality profiles score.

use radarr_core::client::IncludeWhenRenaming;
use radarr_core::models::{CustomFormatId, CustomFormatResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{NoArgs as CliNoArgs, read_json};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs, decode_object};
use crate::operation::needs_ids;
use crate::question::named;
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "custom-formats";

args! {
    /// Arguments naming one custom format.
    pub struct CustomFormatIdArgs {
        /// Custom format id.
        pub id: CustomFormatId,
    }
}

args! {
    /// Arguments setting whether several custom formats appear in renamed files.
    pub struct BulkEditCustomFormatsArgs {
        /// Custom format ids.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<CustomFormatId>,
        /// Add the formats to file names that use `{Custom Formats}`.
        #[cfg_attr(feature = "cli", arg(long, action = clap::ArgAction::Set))]
        pub include_custom_format_when_renaming: bool,
    }
}

args! {
    /// Arguments naming custom formats.
    pub struct CustomFormatIdsArgs {
        /// Custom format ids.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<CustomFormatId>,
    }
}

/// CLI arguments of a new custom format.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliCreateCustomFormatArgs {
    /// JSON file with the whole custom format, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of a new custom format.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpCreateCustomFormatArgs {
    /// The whole custom format without an id; build specifications from `radarr_get_custom_format_schema`.
    pub resource: serde_json::Value,
}

/// CLI arguments replacing a custom format.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateCustomFormatArgs {
    /// Custom format id.
    pub id: CustomFormatId,
    /// JSON file with the whole custom format, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments replacing a custom format.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateCustomFormatArgs {
    /// Custom format id.
    pub id: CustomFormatId,
    /// The whole custom format from `radarr_get_custom_format`, edited.
    pub resource: serde_json::Value,
}

/// Lists every custom format.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<CustomFormatResource>>;
    const SPEC: Spec = Spec::new(
        "list_custom_formats",
        "List custom formats",
        "List every custom format",
        Policy::READ,
        views::CUSTOM_FORMATS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_custom_formats",
        "List every custom format: the release conditions quality profiles score.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<CustomFormatResource>>> {
        client.custom_formats().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<CustomFormatResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one custom format.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = CustomFormatId;
    type Output = Received<CustomFormatResource>;
    const SPEC: Spec = Spec::new(
        "get_custom_format",
        "Get custom format",
        "Show one custom format",
        Policy::READ,
        views::CUSTOM_FORMAT,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_custom_format",
        "Get one custom format by id with its specifications.",
    );

    async fn call(
        client: &RadarrClient,
        id: CustomFormatId,
    ) -> radarr_core::Result<Received<CustomFormatResource>> {
        client.custom_formats().get(id).await
    }
}

cli!(Get, CustomFormatIdArgs, |args| Ok(args.id));
mcp!(
    Get, CustomFormatIdArgs => Full<CustomFormatResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Creates a custom format.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = CustomFormatResource;
    type Output = Received<CustomFormatResource>;
    const SPEC: Spec = Spec::new(
        "create_custom_format",
        "Create custom format",
        "Create a custom format from a JSON body",
        Policy::CLOSED_CREATE,
        views::CUSTOM_FORMAT,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_custom_format",
        "Create a custom format from a whole object without an id; build its specifications from radarr_get_custom_format_schema.",
    );

    async fn call(
        client: &RadarrClient,
        format: CustomFormatResource,
    ) -> radarr_core::Result<Received<CustomFormatResource>> {
        client.custom_formats().create(format).await
    }
}

cli!(Create, CliCreateCustomFormatArgs, |args, stdin| read_json(
    &args.file, stdin
));
mcp!(
    Create, McpCreateCustomFormatArgs => Full<CustomFormatResource>,
    |args| Ok((decode_object("resource", args.resource)?, ())),
    |output, _shape: ()| Full(output),
);

/// Replaces a custom format.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (CustomFormatId, CustomFormatResource);
    type Output = Received<CustomFormatResource>;
    const SPEC: Spec = Spec::new(
        "update_custom_format",
        "Update custom format",
        "Replace a custom format with a JSON body",
        Policy::CLOSED_UPDATE,
        views::CUSTOM_FORMAT,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_custom_format",
        "Replace a custom format by id with the whole object from radarr_get_custom_format, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, format): (CustomFormatId, CustomFormatResource),
    ) -> radarr_core::Result<Received<CustomFormatResource>> {
        client.custom_formats().update(id, format).await
    }
}

cli!(Update, CliUpdateCustomFormatArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateCustomFormatArgs => Full<CustomFormatResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Deletes a custom format.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = CustomFormatId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_custom_format",
        "Delete custom format",
        "Delete a custom format",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_custom_format",
        "Delete a custom format by id; quality profiles lose its score.",
    );

    fn target(id: &CustomFormatId) -> Option<String> {
        Some(format!("Delete custom format {id}"))
    }

    async fn call(client: &RadarrClient, id: CustomFormatId) -> radarr_core::Result<Receipt> {
        client.custom_formats().delete(id).await?;
        Ok(Receipt::ids("delete", "customFormatIds", [id]))
    }
}

cli!(Delete, CustomFormatIdArgs, |args| Ok(args.id));
mcp!(
    Delete, CustomFormatIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Lists the specification templates a custom format is built from.
#[derive(Debug)]
pub struct Schema;

impl Operation for Schema {
    type Params = ();
    type Output = Vec<Received<serde_json::Value>>;
    const SPEC: Spec = Spec::new(
        "get_custom_format_schema",
        "Get custom format schema",
        "List the specification templates a custom format is built from",
        Policy::READ,
        views::CUSTOM_FORMAT_SCHEMA,
    )
    .cli(GROUP, "schema")
    .mcp(
        "radarr_get_custom_format_schema",
        "List the specification templates a custom format is built from.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<serde_json::Value>>> {
        client.custom_formats().schema().await
    }
}

cli!(Schema, CliNoArgs, |_args| Ok(()));
mcp!(
    Schema, McpNoArgs => Items<Full<serde_json::Value>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Sets whether several custom formats appear in renamed files.
#[derive(Debug)]
pub struct BulkEdit;

impl Operation for BulkEdit {
    type Params = (Vec<CustomFormatId>, IncludeWhenRenaming);
    type Output = Vec<Received<CustomFormatResource>>;
    const SPEC: Spec = Spec::new(
        "bulk_edit_custom_formats",
        "Bulk edit custom formats",
        "Set whether several custom formats are added to renamed file names",
        Policy::CLOSED_UPDATE,
        views::CUSTOM_FORMATS,
    )
    .cli(GROUP, "bulk-edit")
    .mcp(
        "radarr_bulk_edit_custom_formats",
        "Set include_custom_format_when_renaming on several custom formats by id; returns the updated custom formats.",
    );

    fn check(
        (ids, _include): &(Vec<CustomFormatId>, IncludeWhenRenaming),
    ) -> radarr_core::Result<()> {
        needs_ids("ids", ids, "custom format to edit")
    }

    async fn call(
        client: &RadarrClient,
        (ids, include): (Vec<CustomFormatId>, IncludeWhenRenaming),
    ) -> radarr_core::Result<Vec<Received<CustomFormatResource>>> {
        client.custom_formats().bulk_edit(ids, include).await
    }
}

cli!(BulkEdit, BulkEditCustomFormatsArgs, |args| Ok((
    args.ids,
    args.include_custom_format_when_renaming.into()
)));
mcp!(
    BulkEdit, BulkEditCustomFormatsArgs => Items<Full<CustomFormatResource>>,
    |args| Ok(((args.ids, args.include_custom_format_when_renaming.into()), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Deletes several custom formats.
#[derive(Debug)]
pub struct BulkDelete;

impl Operation for BulkDelete {
    type Params = Vec<CustomFormatId>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "bulk_delete_custom_formats",
        "Bulk delete custom formats",
        "Delete several custom formats",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "bulk-delete")
    .mcp(
        "radarr_bulk_delete_custom_formats",
        "Delete several custom formats by id; quality profiles lose their scores.",
    );

    fn target(ids: &Vec<CustomFormatId>) -> Option<String> {
        Some(format!("Delete {}", named("custom format", ids)))
    }

    fn check(ids: &Vec<CustomFormatId>) -> radarr_core::Result<()> {
        needs_ids("ids", ids, "custom format to delete")
    }

    async fn call(client: &RadarrClient, ids: Vec<CustomFormatId>) -> radarr_core::Result<Receipt> {
        client.custom_formats().bulk_delete(ids.clone()).await?;
        Ok(Receipt::ids("bulk-delete", "customFormatIds", ids))
    }
}

cli!(BulkDelete, CustomFormatIdsArgs, |args| Ok(args.ids));
mcp!(
    BulkDelete, CustomFormatIdsArgs => Receipt,
    |args| Ok((args.ids, ())),
    |output, _shape: ()| output,
);
