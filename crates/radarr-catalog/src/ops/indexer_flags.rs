//! The flags an indexer can set on a release.

use radarr_core::models::IndexerFlagResource;
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::NoArgs as CliNoArgs;
use crate::macros::{cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs};
use crate::{Operation, Policy, Spec, views};

/// Lists every indexer flag.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<IndexerFlagResource>>;
    const SPEC: Spec = Spec::new(
        "list_indexer_flags",
        "List indexer flags",
        "List the flags an indexer can set on a release",
        Policy::READ,
        views::INDEXER_FLAGS,
    )
    .cli("indexer-flags", "list")
    .mcp(
        "radarr_list_indexer_flags",
        "List indexer flags; each id is a bit value summed into a release's or movie file's indexerFlags.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<IndexerFlagResource>>> {
        client.indexer_flags().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<IndexerFlagResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);
