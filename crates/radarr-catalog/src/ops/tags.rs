//! Tags and what uses them.

use radarr_core::models::{TagDetailsResource, TagId, TagResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::NoArgs as CliNoArgs;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs};
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "tags";

args! {
    /// Arguments naming one tag.
    pub struct TagIdArgs {
        /// Tag id.
        pub id: TagId,
    }
}

args! {
    /// Arguments of a new tag.
    pub struct CreateTagArgs {
        /// Label of the new tag.
        pub label: String,
    }
}

args! {
    /// Arguments relabelling a tag.
    pub struct UpdateTagArgs {
        /// Tag id.
        pub id: TagId,
        /// New label.
        #[cfg_attr(feature = "cli", arg(long))]
        pub label: String,
    }
}

/// Lists every tag.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<TagResource>>;
    const SPEC: Spec = Spec::new(
        "list_tags",
        "List tags",
        "List every tag",
        Policy::READ,
        views::TAGS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_tags",
        "List every tag as {id, label}. To see what uses a tag, call radarr_list_tag_details.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<TagResource>>> {
        client.tags().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<TagResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one tag.
#[derive(Debug)]
pub struct Get;

impl Operation for Get {
    type Params = TagId;
    type Output = Received<TagResource>;
    const SPEC: Spec = Spec::new(
        "get_tag",
        "Get tag",
        "Show one tag",
        Policy::READ,
        views::TAG,
    )
    .cli(GROUP, "get")
    .mcp(
        "radarr_get_tag",
        "Get one tag as {id, label}. To see what uses it, call radarr_get_tag_details.",
    );

    async fn call(client: &RadarrClient, id: TagId) -> radarr_core::Result<Received<TagResource>> {
        client.tags().get(id).await
    }
}

cli!(Get, TagIdArgs, |args| Ok(args.id));
mcp!(
    Get, TagIdArgs => Full<TagResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Creates a tag.
#[derive(Debug)]
pub struct Create;

impl Operation for Create {
    type Params = String;
    type Output = Received<TagResource>;
    const SPEC: Spec = Spec::new(
        "create_tag",
        "Create tag",
        "Create a tag with a label",
        Policy::CLOSED_CREATE,
        views::TAG,
    )
    .cli(GROUP, "create")
    .mcp(
        "radarr_create_tag",
        "Create a tag with the given label and return it with its id.",
    );

    async fn call(
        client: &RadarrClient,
        label: String,
    ) -> radarr_core::Result<Received<TagResource>> {
        client
            .tags()
            .create(TagResource {
                label: Some(label),
                ..TagResource::default()
            })
            .await
    }
}

cli!(Create, CreateTagArgs, |args| Ok(args.label));
mcp!(
    Create, CreateTagArgs => Full<TagResource>,
    |args| Ok((args.label, ())),
    |output, _shape: ()| Full(output),
);

/// Relabels a tag.
#[derive(Debug)]
pub struct Update;

impl Operation for Update {
    type Params = (TagId, String);
    type Output = Received<TagResource>;
    const SPEC: Spec = Spec::new(
        "update_tag",
        "Update tag",
        "Relabel a tag",
        Policy::CLOSED_UPDATE,
        views::TAG,
    )
    .cli(GROUP, "update")
    .mcp("radarr_update_tag", "Relabel an existing tag by id.");

    async fn call(
        client: &RadarrClient,
        (id, label): (TagId, String),
    ) -> radarr_core::Result<Received<TagResource>> {
        client
            .tags()
            .update(
                id,
                TagResource {
                    label: Some(label),
                    ..TagResource::default()
                },
            )
            .await
    }
}

cli!(Update, UpdateTagArgs, |args| Ok((args.id, args.label)));
mcp!(
    Update, UpdateTagArgs => Full<TagResource>,
    |args| Ok(((args.id, args.label), ())),
    |output, _shape: ()| Full(output),
);

/// Deletes a tag nothing uses.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = TagId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_tag",
        "Delete tag",
        "Delete a tag nothing uses",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp(
        "radarr_delete_tag",
        "Delete a tag by id. Radarr refuses while a movie, profile, provider or list still uses the tag; radarr_get_tag_details shows what does.",
    );

    fn target(id: &TagId) -> Option<String> {
        Some(format!("Delete tag {id}"))
    }

    async fn call(client: &RadarrClient, id: TagId) -> radarr_core::Result<Receipt> {
        client.tags().delete(id).await?;
        Ok(Receipt::ids("delete", "tagIds", [id]))
    }
}

cli!(Delete, TagIdArgs, |args| Ok(args.id));
mcp!(
    Delete, TagIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// Lists every tag with what uses it.
#[derive(Debug)]
pub struct ListDetails;

impl Operation for ListDetails {
    type Params = ();
    type Output = Vec<Received<TagDetailsResource>>;
    const SPEC: Spec = Spec::new(
        "list_tag_details",
        "List tag details",
        "List every tag with the ids of the movies, profiles and providers that use it",
        Policy::READ,
        views::TAG_DETAILS,
    )
    .cli(GROUP, "list-details")
    .mcp(
        "radarr_list_tag_details",
        "List every tag with the ids of the movies, lists, profiles, indexers, download clients and notifications that use it.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<TagDetailsResource>>> {
        client.tags().details().await
    }
}

cli!(ListDetails, CliNoArgs, |_args| Ok(()));
mcp!(
    ListDetails, McpNoArgs => Items<Full<TagDetailsResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Shows one tag with what uses it.
#[derive(Debug)]
pub struct GetDetails;

impl Operation for GetDetails {
    type Params = TagId;
    type Output = Received<TagDetailsResource>;
    const SPEC: Spec = Spec::new(
        "get_tag_details",
        "Get tag details",
        "Show one tag with the ids of the movies, profiles and providers that use it",
        Policy::READ,
        views::TAG_DETAILS,
    )
    .cli(GROUP, "get-details")
    .mcp(
        "radarr_get_tag_details",
        "Get one tag by id with the ids of the movies, lists, profiles, indexers, download clients and notifications that use it.",
    );

    async fn call(
        client: &RadarrClient,
        id: TagId,
    ) -> radarr_core::Result<Received<TagDetailsResource>> {
        client.tags().detail(id).await
    }
}

cli!(GetDetails, TagIdArgs, |args| Ok(args.id));
mcp!(
    GetDetails, TagIdArgs => Full<TagDetailsResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);
