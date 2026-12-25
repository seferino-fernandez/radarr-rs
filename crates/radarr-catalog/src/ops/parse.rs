//! Release titles parsed the way Radarr does.

use radarr_core::models::ParseResource;
use radarr_core::{RadarrClient, Received};

use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::Full;
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "parse";

args! {
    /// Arguments naming the release title to parse.
    pub struct ParseTitleArgs {
        /// Release title.
        pub title: String,
    }
}

/// Parses a release title.
#[derive(Debug)]
pub struct Title;

impl Operation for Title {
    type Params = String;
    type Output = Received<ParseResource>;
    const SPEC: Spec = Spec::new(
        "parse_title",
        "Parse release title",
        "Parse a release title into its movie, quality and languages",
        Policy::READ,
        views::PARSE,
    )
    .cli(GROUP, "title")
    .mcp(
        "radarr_parse_title",
        "Parse a release title into its movie, quality, languages and custom formats, without grabbing anything.",
    );

    async fn call(
        client: &RadarrClient,
        title: String,
    ) -> radarr_core::Result<Received<ParseResource>> {
        client.parse().title(&title).await
    }
}

cli!(Title, ParseTitleArgs, |args| Ok(args.title));
mcp!(
    Title, ParseTitleArgs => Full<ParseResource>,
    |args| Ok((args.title, ())),
    |output, _shape: ()| Full(output),
);
