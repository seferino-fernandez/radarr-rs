//! Import-list exclusions: movies import lists never add.

use radarr_core::client::Paging;
use radarr_core::models::{ImportListExclusionId, ImportListExclusionResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::{PageArgs, read_json, read_json_array};
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, PageNumber, PageSize, ShownPage, decode_object, decode_objects, paging};
use crate::operation::needs_ids;
use crate::question::named;
#[cfg(feature = "mcp")]
use crate::views::ExclusionSummary;
use crate::{Listing, Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "exclusions";

/// What [`List`] reads: one page, or every exclusion at once.
#[derive(Clone, Debug, Default)]
pub struct ListExclusions {
    /// Read every exclusion in one unpaged request instead of one page.
    pub all: bool,
    /// The page, when not reading every exclusion.
    pub paging: Paging,
}

/// CLI arguments of `exclusions list`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliListExclusionsArgs {
    /// List every exclusion at once instead of one page.
    #[arg(long, conflicts_with_all = ["page", "page_size"])]
    pub all: bool,
    /// The page.
    #[command(flatten)]
    pub page: PageArgs,
}

/// MCP arguments of `radarr_list_exclusions`.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpListExclusionsArgs {
    /// Return every exclusion at once, ignoring `page` and `page_size`.
    #[serde(default)]
    pub all: bool,
    /// Page to return.
    #[serde(default)]
    pub page: PageNumber,
    /// Exclusions per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Return whole exclusions instead of the compact view.
    #[serde(default)]
    pub verbose: bool,
}

args! {
    /// Arguments naming one exclusion.
    pub struct ExclusionIdArgs {
        /// Exclusion id.
        pub id: ImportListExclusionId,
    }
}

args! {
    /// Arguments naming exclusions.
    pub struct ExclusionIdsArgs {
        /// Exclusion ids.
        #[cfg_attr(feature = "cli", arg(long, required = true, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
        pub ids: Vec<ImportListExclusionId>,
    }
}

/// CLI arguments of a new exclusion.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliCreateExclusionArgs {
    /// JSON file with the whole exclusion, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of a new exclusion.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpCreateExclusionArgs {
    /// The whole exclusion without an id, such as `{tmdbId, movieTitle, movieYear}`.
    pub resource: serde_json::Value,
}

/// CLI arguments replacing an exclusion.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliUpdateExclusionArgs {
    /// Exclusion id.
    pub id: ImportListExclusionId,
    /// JSON file with the whole exclusion, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments replacing an exclusion.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpUpdateExclusionArgs {
    /// Exclusion id.
    pub id: ImportListExclusionId,
    /// The whole exclusion from `radarr_get_exclusion`, edited.
    pub resource: serde_json::Value,
}

/// CLI arguments of many new exclusions.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliBulkCreateExclusionsArgs {
    /// JSON file with an array of exclusions, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
}

/// MCP arguments of many new exclusions.
#[cfg(feature = "mcp")]
#[derive(Clone, Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct McpBulkCreateExclusionsArgs {
    /// A non-empty array of whole exclusions without ids.
    pub resource: serde_json::Value,
}

/// Lists import-list exclusions.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ListExclusions;
    type Output = Listing<ImportListExclusionResource>;
    const SPEC: Spec = Spec::new(
        "list_exclusions",
        "List exclusions",
        "List the movies import lists never add, one page at a time or all at once",
        Policy::READ,
        views::EXCLUSION_PAGE,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_exclusions",
        "List import-list exclusions one page at a time, or every one with all; compact unless verbose.",
    );

    async fn call(
        client: &RadarrClient,
        params: ListExclusions,
    ) -> radarr_core::Result<Listing<ImportListExclusionResource>> {
        if params.all {
            Ok(Listing::Whole(client.exclusions().list().await?))
        } else {
            Ok(client.exclusions().page(params.paging).await?.into())
        }
    }
}

cli!(List, CliListExclusionsArgs, |args| Ok(ListExclusions {
    all: args.all,
    paging: args.page.paging(),
}));
mcp!(
    List, McpListExclusionsArgs => ShownPage<ExclusionSummary, ImportListExclusionResource>,
    |args| Ok((
        ListExclusions {
            all: args.all,
            paging: paging(args.page, args.page_size),
        },
        args.verbose,
    )),
    |output, verbose: bool| ShownPage::of(output, verbose),
);

/// Shows one exclusion.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = ImportListExclusionId;
    type Output = Received<ImportListExclusionResource>;
    const SPEC: Spec = Spec::new(
        "get_exclusion",
        "Get exclusion",
        "Show one import-list exclusion",
        Policy::READ,
        views::EXCLUSION,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_exclusion",
        "Get one import-list exclusion by id.",
    );

    async fn call(
        client: &RadarrClient,
        id: ImportListExclusionId,
    ) -> radarr_core::Result<Received<ImportListExclusionResource>> {
        client.exclusions().get(id).await
    }
}

cli!(Get, ExclusionIdArgs, |args| Ok(args.id));
mcp!(
    Get, ExclusionIdArgs => Full<ImportListExclusionResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Creates an exclusion.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = ImportListExclusionResource;
    type Output = Received<ImportListExclusionResource>;
    const SPEC: Spec = Spec::new(
        "create_exclusion",
        "Create exclusion",
        "Exclude a movie from import lists, from a JSON body",
        Policy::CLOSED_CREATE,
        views::EXCLUSION,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_exclusion",
        "Exclude a movie from import lists from a whole object without an id, such as {tmdbId, movieTitle, movieYear}.",
    );

    async fn call(
        client: &RadarrClient,
        exclusion: ImportListExclusionResource,
    ) -> radarr_core::Result<Received<ImportListExclusionResource>> {
        client.exclusions().create(exclusion).await
    }
}

cli!(Create, CliCreateExclusionArgs, |args, stdin| read_json(
    &args.file, stdin
));
mcp!(
    Create, McpCreateExclusionArgs => Full<ImportListExclusionResource>,
    |args| Ok((decode_object("resource", args.resource)?, ())),
    |output, _shape: ()| Full(output),
);

/// Replaces an exclusion.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (ImportListExclusionId, ImportListExclusionResource);
    type Output = Received<ImportListExclusionResource>;
    const SPEC: Spec = Spec::new(
        "update_exclusion",
        "Update exclusion",
        "Replace an import-list exclusion with a JSON body",
        Policy::CLOSED_UPDATE,
        views::EXCLUSION,
    )
    .cli(GROUP, "update")
    .mcp(
        "radarr_update_exclusion",
        "Replace an import-list exclusion by id with the whole object from radarr_get_exclusion, edited.",
    );

    async fn call(
        client: &RadarrClient,
        (id, exclusion): (ImportListExclusionId, ImportListExclusionResource),
    ) -> radarr_core::Result<Received<ImportListExclusionResource>> {
        client.exclusions().update(id, exclusion).await
    }
}

cli!(Update, CliUpdateExclusionArgs, |args, stdin| Ok((
    args.id,
    read_json(&args.file, stdin)?
)));
mcp!(
    Update, McpUpdateExclusionArgs => Full<ImportListExclusionResource>,
    |args| Ok(((args.id, decode_object("resource", args.resource)?), ())),
    |output, _shape: ()| Full(output),
);

/// Deletes an exclusion.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = ImportListExclusionId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_exclusion",
        "Delete exclusion",
        "Delete an import-list exclusion, so import lists may add the movie again",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_exclusion",
        "Delete an import-list exclusion by id; import lists may add the movie again.",
    );

    fn target(id: &ImportListExclusionId) -> Option<String> {
        Some(format!("Delete exclusion {id}"))
    }

    async fn call(
        client: &RadarrClient,
        id: ImportListExclusionId,
    ) -> radarr_core::Result<Receipt> {
        client.exclusions().delete(id).await?;
        Ok(Receipt::ids("delete", "exclusionIds", [id]))
    }
}

cli!(Delete, ExclusionIdArgs, |args| Ok(args.id));
mcp!(
    Delete, ExclusionIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Creates many exclusions at once.
#[derive(Debug)]
pub struct BulkCreate;

impl Operation for BulkCreate {
    type Params = Vec<ImportListExclusionResource>;
    type Output = Vec<Received<ImportListExclusionResource>>;
    const SPEC: Spec = Spec::new(
        "bulk_create_exclusions",
        "Bulk create exclusions",
        "Exclude many movies from import lists, from a JSON array",
        Policy::CLOSED_CREATE,
        views::EXCLUSIONS,
    )
    .cli(GROUP, "bulk-create")
    .mcp(
        "radarr_bulk_create_exclusions",
        "Exclude many movies from import lists from a non-empty array of whole objects without ids; returns the stored exclusions.",
    );

    async fn call(
        client: &RadarrClient,
        exclusions: Vec<ImportListExclusionResource>,
    ) -> radarr_core::Result<Vec<Received<ImportListExclusionResource>>> {
        client.exclusions().bulk_create(exclusions).await
    }
}

cli!(BulkCreate, CliBulkCreateExclusionsArgs, |args, stdin| {
    read_json_array(&args.file, stdin)
});
mcp!(
    BulkCreate, McpBulkCreateExclusionsArgs => Items<Full<ImportListExclusionResource>>,
    |args| Ok((decode_objects("resource", args.resource)?, ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Deletes many exclusions at once.
#[derive(Debug)]
pub struct BulkDelete;

impl Operation for BulkDelete {
    type Params = Vec<ImportListExclusionId>;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "bulk_delete_exclusions",
        "Bulk delete exclusions",
        "Delete many import-list exclusions",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "bulk-delete")
    .mcp(
        "radarr_bulk_delete_exclusions",
        "Delete many import-list exclusions by id.",
    );

    fn target(ids: &Vec<ImportListExclusionId>) -> Option<String> {
        Some(format!("Delete {}", named("exclusion", ids)))
    }

    fn check(ids: &Vec<ImportListExclusionId>) -> radarr_core::Result<()> {
        needs_ids("ids", ids, "exclusion to delete")
    }

    async fn call(
        client: &RadarrClient,
        ids: Vec<ImportListExclusionId>,
    ) -> radarr_core::Result<Receipt> {
        Self::check(&ids)?;
        client.exclusions().bulk_delete(ids.clone()).await?;
        Ok(Receipt::ids("bulk-delete", "exclusionIds", ids))
    }
}

cli!(BulkDelete, ExclusionIdsArgs, |args| Ok(args.ids));
mcp!(
    BulkDelete, ExclusionIdsArgs => Receipt,
    |args| Ok((args.ids, ())),
    |output, _shape: ()| output,
);
