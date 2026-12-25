//! The languages Radarr recognizes.

use radarr_core::models::LanguageResource;
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::NoArgs as CliNoArgs;
use crate::macros::{cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs};
use crate::{Operation, Policy, Spec, views};

/// Lists every language.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<LanguageResource>>;
    const SPEC: Spec = Spec::new(
        "list_languages",
        "List languages",
        "List the languages Radarr recognizes",
        Policy::READ,
        views::LANGUAGES,
    )
    .cli("languages", "list")
    .mcp(
        "radarr_list_languages",
        "List the languages Radarr recognizes; their ids appear in quality-profile, custom-format and movie-file JSON.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<LanguageResource>>> {
        client.languages().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<LanguageResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);
