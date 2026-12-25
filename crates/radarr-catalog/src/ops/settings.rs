//! Radarr's server configuration sections.
//!
//! Reading and replacing a section is declared once, generic over the core
//! [`ConfigSection`]. The CLI gets `settings <section> get|set` from the
//! generic operations; the MCP server gets one read and one write tool keyed
//! by `section` from the merged operations. Replacing the host section
//! rewrites authentication and the API key, so it is an operation of its
//! own with a destructive policy.

use std::marker::PhantomData;

use radarr_core::client::NamingExamplesQuery;
use radarr_core::client::config::{
    ConfigSection, DownloadClient, Host, ImportList, Indexer, MediaManagement, Metadata, Naming, Ui,
};
use radarr_core::models::{HostConfigResource, NamingExampleResource};
use radarr_core::{RadarrClient, Received};

use crate::macros::{args, cli, mcp, one_of};
use crate::operation::refused;
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "settings";

/// A configuration section as the catalogue names it.
pub trait Section: ConfigSection {
    /// CLI section command, such as `media-management`.
    const SECTION: &'static str;
    /// Name, title and help of reading the section.
    const GET: (&'static str, &'static str, &'static str);
}

/// A section an ordinary, non-destructive replacement writes.
pub trait PlainSection: Section {
    /// Name, title and help of replacing the section.
    const SET: (&'static str, &'static str, &'static str);
}

macro_rules! section {
    ($section:ty, $command:literal, $snake:literal, $title:literal, $what:literal) => {
        impl Section for $section {
            const SECTION: &'static str = $command;
            const GET: (&'static str, &'static str, &'static str) = (
                concat!("get_", $snake, "_config"),
                concat!("Get ", $title, " config"),
                concat!("Show the ", $what),
            );
        }
    };
    ($section:ty, $command:literal, $snake:literal, $title:literal, $what:literal, plain) => {
        section!($section, $command, $snake, $title, $what);

        impl PlainSection for $section {
            const SET: (&'static str, &'static str, &'static str) = (
                concat!("set_", $snake, "_config"),
                concat!("Set ", $title, " config"),
                concat!("Replace the ", $what, " with a JSON body"),
            );
        }
    };
}

section!(
    Naming,
    "naming",
    "naming",
    "naming",
    "file and folder naming settings",
    plain
);
section!(
    MediaManagement,
    "media-management",
    "media_management",
    "media management",
    "media management settings",
    plain
);
section!(
    Indexer,
    "indexer",
    "indexer",
    "indexer",
    "indexer settings",
    plain
);
section!(
    DownloadClient,
    "download-client",
    "download_client",
    "download client",
    "download client settings",
    plain
);
section!(
    ImportList,
    "import-list",
    "import_list",
    "import list",
    "import list settings",
    plain
);
section!(
    Metadata,
    "metadata",
    "metadata",
    "metadata",
    "metadata settings",
    plain
);
section!(
    Host,
    "host",
    "host",
    "host",
    "host settings: bind address, authentication, SSL and proxy"
);
section!(Ui, "ui", "ui", "UI", "UI settings", plain);

/// Reads one configuration section.
#[derive(Debug)]
pub struct Get<C>(PhantomData<fn() -> C>);

impl<C: Section> Operation for Get<C> {
    type Params = ();
    type Output = Received<C::Resource>;
    const SPEC: Spec = Spec::new(C::GET.0, C::GET.1, C::GET.2, Policy::READ, views::SETTINGS)
        .cli_section(GROUP, C::SECTION, "get");

    async fn call(client: &RadarrClient, (): ()) -> radarr_core::Result<Received<C::Resource>> {
        client.config().get::<C>().await
    }
}

/// Replaces one configuration section other than the host's.
#[derive(Debug)]
pub struct Set<C>(PhantomData<fn() -> C>);

impl<C: PlainSection> Operation for Set<C> {
    type Params = C::Resource;
    type Output = Received<C::Resource>;
    const SPEC: Spec = Spec::new(
        C::SET.0,
        C::SET.1,
        C::SET.2,
        Policy::CLOSED_UPDATE,
        views::SETTINGS,
    )
    .cli_section(GROUP, C::SECTION, "set");

    async fn call(
        client: &RadarrClient,
        section: C::Resource,
    ) -> radarr_core::Result<Received<C::Resource>> {
        client.config().set::<C>(section).await
    }
}

/// Replaces the host section.
#[derive(Debug)]
pub struct SetHost;

impl Operation for SetHost {
    type Params = HostConfigResource;
    type Output = Received<HostConfigResource>;
    const SPEC: Spec = Spec::new(
        "set_host_config",
        "Set host config",
        "Replace the host settings with a JSON body",
        Policy::DESTRUCTIVE_UPDATE,
        views::SETTINGS,
    )
    .cli_section(GROUP, "host", "set")
    .mcp(
        "radarr_set_host_config",
        "Replace the host settings (bind address, authentication, API key, SSL, proxy) with the whole object from radarr_get_config, edited.",
    );

    fn target(_host: &HostConfigResource) -> Option<String> {
        Some(
            "Replace the host settings, including the address, the authentication and the API \
             key, with the submitted ones"
                .to_owned(),
        )
    }

    fn check(host: &HostConfigResource) -> radarr_core::Result<()> {
        if host.id.is_none() {
            return Err(refused(
                "id",
                "the settings have no id; edit the ones Radarr returns",
            ));
        }
        Ok(())
    }

    async fn call(
        client: &RadarrClient,
        host: HostConfigResource,
    ) -> radarr_core::Result<Received<HostConfigResource>> {
        client.config().set::<Host>(host).await
    }
}

args! {
    /// Arguments of a candidate naming configuration to render.
    pub struct NamingExamplesArgs {
        /// Rename movie files.
        #[cfg_attr(feature = "cli", arg(long))]
        pub rename_movies: Option<bool>,
        /// Replace characters the filesystem does not allow.
        #[cfg_attr(feature = "cli", arg(long))]
        pub replace_illegal_characters: Option<bool>,
        /// How colons are replaced.
        #[cfg_attr(feature = "cli", arg(long))]
        pub colon_replacement_format: Option<radarr_core::models::ColonReplacementFormat>,
        /// Movie file name template.
        #[cfg_attr(feature = "cli", arg(long))]
        pub standard_movie_format: Option<String>,
        /// Movie folder name template.
        #[cfg_attr(feature = "cli", arg(long))]
        pub movie_folder_format: Option<String>,
        /// A non-zero id renders the templates given here; without it Radarr renders the saved configuration.
        #[cfg_attr(feature = "cli", arg(long))]
        pub id: Option<i32>,
        /// Resource name.
        #[cfg_attr(feature = "cli", arg(long))]
        pub resource_name: Option<String>,
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl From<NamingExamplesArgs> for NamingExamplesQuery {
    fn from(args: NamingExamplesArgs) -> Self {
        Self {
            rename_movies: args.rename_movies,
            replace_illegal_characters: args.replace_illegal_characters,
            colon_replacement_format: args.colon_replacement_format,
            standard_movie_format: args.standard_movie_format,
            movie_folder_format: args.movie_folder_format,
            id: args.id,
            resource_name: args.resource_name,
        }
    }
}

/// Renders sample file and folder names from a naming configuration.
#[derive(Debug)]
pub struct NamingExamples;

impl Operation for NamingExamples {
    type Params = NamingExamplesQuery;
    type Output = Received<NamingExampleResource>;
    const SPEC: Spec = Spec::new(
        "get_naming_config_examples",
        "Get naming config examples",
        "Render sample file and folder names from a naming configuration",
        Policy::READ,
        views::NAMING_EXAMPLES,
    )
    .long_about(
        "Render sample file and folder names from a naming configuration. Radarr ignores the templates unless the id is non-zero, and omitted fields render as empty, so start from `settings naming get` and send the whole candidate.",
    )
    .cli_section(GROUP, "naming", "examples")
    .mcp(
        "radarr_get_naming_config_examples",
        "Render sample movie file and folder names. Radarr ignores the templates unless id is non-zero and renders omitted fields as empty, so pass every field of the naming config from radarr_get_config, edited.",
    );

    async fn call(
        client: &RadarrClient,
        query: NamingExamplesQuery,
    ) -> radarr_core::Result<Received<NamingExampleResource>> {
        client.config().naming_examples(query).await
    }
}

cli!(NamingExamples, NamingExamplesArgs, |args| Ok(args.into()));
mcp!(
    NamingExamples, NamingExamplesArgs => crate::mcp::Full<NamingExampleResource>,
    |args| Ok((args.into(), ())),
    |output, _shape: ()| crate::mcp::Full(output),
);

one_of! {
    /// One value per configuration section: the merged read's output.
    pub enum BySection {
        /// File and folder naming.
        Naming(A),
        /// Media management.
        MediaManagement(B),
        /// Indexer settings.
        Indexer(C),
        /// Download-client settings.
        DownloadClient(D),
        /// Import-list settings.
        ImportList(E),
        /// Metadata settings.
        Metadata(F),
        /// Host settings.
        Host(G),
        /// UI settings.
        Ui(H),
    }
}

one_of! {
    /// One value per section an ordinary replacement writes: the merged
    /// write's input or output.
    pub enum ByPlainSection {
        /// File and folder naming.
        Naming(A),
        /// Media management.
        MediaManagement(B),
        /// Indexer settings.
        Indexer(C),
        /// Download-client settings.
        DownloadClient(D),
        /// Import-list settings.
        ImportList(E),
        /// Metadata settings.
        Metadata(F),
        /// UI settings.
        Ui(H),
    }
}

/// A configuration section as Radarr sent it.
type Sent<C> = Received<<C as ConfigSection>::Resource>;

/// Reads the configuration section the parameter names.
#[derive(Debug)]
pub struct GetConfig;

impl Operation for GetConfig {
    type Params = BySection<(), (), (), (), (), (), (), ()>;
    type Output = BySection<
        Sent<Naming>,
        Sent<MediaManagement>,
        Sent<Indexer>,
        Sent<DownloadClient>,
        Sent<ImportList>,
        Sent<Metadata>,
        Sent<Host>,
        Sent<Ui>,
    >;
    const SPEC: Spec = Spec::new(
        "get_config",
        "Get config",
        "Show one configuration section",
        Policy::READ,
        views::SETTINGS,
    )
    .mcp(
        "radarr_get_config",
        "Get one of Radarr's configuration sections: naming, media_management, indexer, download_client, import_list, metadata, host or ui. The host section includes the API key and passwords.",
    );

    async fn call(
        client: &RadarrClient,
        section: Self::Params,
    ) -> radarr_core::Result<Self::Output> {
        let config = client.config();
        Ok(match section {
            BySection::Naming(()) => BySection::Naming(config.get::<Naming>().await?),
            BySection::MediaManagement(()) => {
                BySection::MediaManagement(config.get::<MediaManagement>().await?)
            }
            BySection::Indexer(()) => BySection::Indexer(config.get::<Indexer>().await?),
            BySection::DownloadClient(()) => {
                BySection::DownloadClient(config.get::<DownloadClient>().await?)
            }
            BySection::ImportList(()) => BySection::ImportList(config.get::<ImportList>().await?),
            BySection::Metadata(()) => BySection::Metadata(config.get::<Metadata>().await?),
            BySection::Host(()) => BySection::Host(config.get::<Host>().await?),
            BySection::Ui(()) => BySection::Ui(config.get::<Ui>().await?),
        })
    }
}

/// The merged write's input: each plain section's resource.
pub type PlainSections = ByPlainSection<
    <Naming as ConfigSection>::Resource,
    <MediaManagement as ConfigSection>::Resource,
    <Indexer as ConfigSection>::Resource,
    <DownloadClient as ConfigSection>::Resource,
    <ImportList as ConfigSection>::Resource,
    <Metadata as ConfigSection>::Resource,
    <Ui as ConfigSection>::Resource,
>;

/// Replaces the configuration section the parameter holds.
#[derive(Debug)]
pub struct SetConfig;

impl Operation for SetConfig {
    type Params = PlainSections;
    type Output = ByPlainSection<
        Sent<Naming>,
        Sent<MediaManagement>,
        Sent<Indexer>,
        Sent<DownloadClient>,
        Sent<ImportList>,
        Sent<Metadata>,
        Sent<Ui>,
    >;
    const SPEC: Spec = Spec::new(
        "set_config",
        "Set config",
        "Replace one configuration section with a JSON body",
        Policy::CLOSED_UPDATE,
        views::SETTINGS,
    )
    .mcp(
        "radarr_set_config",
        "Replace one configuration section other than host with the whole object from radarr_get_config, edited. Use radarr_set_host_config for host.",
    );

    async fn call(
        client: &RadarrClient,
        section: PlainSections,
    ) -> radarr_core::Result<Self::Output> {
        let config = client.config();
        Ok(match section {
            ByPlainSection::Naming(c) => ByPlainSection::Naming(config.set::<Naming>(c).await?),
            ByPlainSection::MediaManagement(c) => {
                ByPlainSection::MediaManagement(config.set::<MediaManagement>(c).await?)
            }
            ByPlainSection::Indexer(c) => ByPlainSection::Indexer(config.set::<Indexer>(c).await?),
            ByPlainSection::DownloadClient(c) => {
                ByPlainSection::DownloadClient(config.set::<DownloadClient>(c).await?)
            }
            ByPlainSection::ImportList(c) => {
                ByPlainSection::ImportList(config.set::<ImportList>(c).await?)
            }
            ByPlainSection::Metadata(c) => {
                ByPlainSection::Metadata(config.set::<Metadata>(c).await?)
            }
            ByPlainSection::Ui(c) => ByPlainSection::Ui(config.set::<Ui>(c).await?),
        })
    }
}

#[cfg(feature = "cli")]
pub use cli_face::CliSettingsBodyArgs;

#[cfg(feature = "cli")]
mod cli_face {
    use std::io::Read;

    use super::{Get, PlainSection, Section, Set, SetHost};
    use crate::Failure;
    use crate::cli::{CliOperation, NoArgs, read_json};

    /// Arguments replacing a configuration section.
    #[derive(Clone, Debug, clap::Args)]
    pub struct CliSettingsBodyArgs {
        /// JSON file with the whole section, or `-` for stdin.
        #[arg(long, value_name = "PATH")]
        pub file: String,
    }

    impl<C: Section> CliOperation for Get<C> {
        type Args = NoArgs;

        fn params(_args: NoArgs, _stdin: &mut dyn Read) -> Result<(), Failure> {
            Ok(())
        }
    }

    impl<C: PlainSection> CliOperation for Set<C> {
        type Args = CliSettingsBodyArgs;

        fn params(args: CliSettingsBodyArgs, stdin: &mut dyn Read) -> Result<C::Resource, Failure> {
            read_json(&args.file, stdin)
        }
    }

    impl CliOperation for SetHost {
        type Args = CliSettingsBodyArgs;

        fn params(
            args: CliSettingsBodyArgs,
            stdin: &mut dyn Read,
        ) -> Result<Self::Params, Failure> {
            read_json(&args.file, stdin)
        }
    }
}

#[cfg(feature = "mcp")]
pub use mcp_face::{
    McpGetConfigArgs, McpSetConfigArgs, McpSetHostConfigArgs, PlainSectionName, SectionName,
};

#[cfg(feature = "mcp")]
mod mcp_face {
    use serde::Deserialize;

    use super::{ByPlainSection, BySection, GetConfig, SetConfig, SetHost};
    use crate::Failure;
    use crate::mcp::{Full, McpOperation, decode_object};

    /// A configuration section.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
    #[serde(rename_all = "snake_case")]
    pub enum SectionName {
        /// File and folder naming.
        Naming,
        /// Media management.
        MediaManagement,
        /// Indexer settings.
        Indexer,
        /// Download-client settings.
        DownloadClient,
        /// Import-list settings.
        ImportList,
        /// Metadata settings.
        Metadata,
        /// Host settings.
        Host,
        /// UI settings.
        Ui,
    }

    /// A configuration section other than host.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
    #[serde(rename_all = "snake_case")]
    pub enum PlainSectionName {
        /// File and folder naming.
        Naming,
        /// Media management.
        MediaManagement,
        /// Indexer settings.
        Indexer,
        /// Download-client settings.
        DownloadClient,
        /// Import-list settings.
        ImportList,
        /// Metadata settings.
        Metadata,
        /// UI settings.
        Ui,
    }

    /// Arguments naming a configuration section.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpGetConfigArgs {
        /// Configuration section.
        pub section: SectionName,
    }

    /// Arguments replacing a configuration section other than host.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpSetConfigArgs {
        /// Configuration section.
        pub section: PlainSectionName,
        /// The whole section, edited.
        pub config: serde_json::Value,
    }

    /// Arguments replacing the host section.
    #[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct McpSetHostConfigArgs {
        /// The whole host section, edited.
        pub config: serde_json::Value,
    }

    /// Applies `$shape` to the value whatever its section.
    macro_rules! shaped {
        ($enum:ident, $output:expr, |$value:ident| $shape:expr, [$($variant:ident),+]) => {
            match $output {
                $($enum::$variant($value) => $enum::$variant($shape),)+
            }
        };
    }

    impl McpOperation for GetConfig {
        type Args = McpGetConfigArgs;
        type Shape = ();
        type Result = BySection<
            Full<radarr_core::models::NamingConfigResource>,
            Full<radarr_core::models::MediaManagementConfigResource>,
            Full<radarr_core::models::IndexerConfigResource>,
            Full<radarr_core::models::DownloadClientConfigResource>,
            Full<radarr_core::models::ImportListConfigResource>,
            Full<radarr_core::models::MetadataConfigResource>,
            Full<radarr_core::models::HostConfigResource>,
            Full<radarr_core::models::UiConfigResource>,
        >;

        fn params(args: McpGetConfigArgs) -> Result<(Self::Params, ()), Failure> {
            let section = match args.section {
                SectionName::Naming => BySection::Naming(()),
                SectionName::MediaManagement => BySection::MediaManagement(()),
                SectionName::Indexer => BySection::Indexer(()),
                SectionName::DownloadClient => BySection::DownloadClient(()),
                SectionName::ImportList => BySection::ImportList(()),
                SectionName::Metadata => BySection::Metadata(()),
                SectionName::Host => BySection::Host(()),
                SectionName::Ui => BySection::Ui(()),
            };
            Ok((section, ()))
        }

        fn result(output: Self::Output, (): ()) -> Self::Result {
            shaped!(
                BySection,
                output,
                |section| Full(section),
                [
                    Naming,
                    MediaManagement,
                    Indexer,
                    DownloadClient,
                    ImportList,
                    Metadata,
                    Host,
                    Ui
                ]
            )
        }
    }

    impl McpOperation for SetConfig {
        type Args = McpSetConfigArgs;
        type Shape = ();
        type Result = ByPlainSection<
            Full<radarr_core::models::NamingConfigResource>,
            Full<radarr_core::models::MediaManagementConfigResource>,
            Full<radarr_core::models::IndexerConfigResource>,
            Full<radarr_core::models::DownloadClientConfigResource>,
            Full<radarr_core::models::ImportListConfigResource>,
            Full<radarr_core::models::MetadataConfigResource>,
            Full<radarr_core::models::UiConfigResource>,
        >;

        fn params(args: McpSetConfigArgs) -> Result<(Self::Params, ()), Failure> {
            let config = args.config;
            let section = match args.section {
                PlainSectionName::Naming => {
                    ByPlainSection::Naming(decode_object("config", config)?)
                }
                PlainSectionName::MediaManagement => {
                    ByPlainSection::MediaManagement(decode_object("config", config)?)
                }
                PlainSectionName::Indexer => {
                    ByPlainSection::Indexer(decode_object("config", config)?)
                }
                PlainSectionName::DownloadClient => {
                    ByPlainSection::DownloadClient(decode_object("config", config)?)
                }
                PlainSectionName::ImportList => {
                    ByPlainSection::ImportList(decode_object("config", config)?)
                }
                PlainSectionName::Metadata => {
                    ByPlainSection::Metadata(decode_object("config", config)?)
                }
                PlainSectionName::Ui => ByPlainSection::Ui(decode_object("config", config)?),
            };
            Ok((section, ()))
        }

        fn result(output: Self::Output, (): ()) -> Self::Result {
            shaped!(
                ByPlainSection,
                output,
                |section| Full(section),
                [
                    Naming,
                    MediaManagement,
                    Indexer,
                    DownloadClient,
                    ImportList,
                    Metadata,
                    Ui
                ]
            )
        }
    }

    impl McpOperation for SetHost {
        type Args = McpSetHostConfigArgs;
        type Shape = ();
        type Result = Full<radarr_core::models::HostConfigResource>;

        fn params(args: McpSetHostConfigArgs) -> Result<(Self::Params, ()), Failure> {
            Ok((decode_object("config", args.config)?, ()))
        }

        fn result(output: Self::Output, (): ()) -> Self::Result {
            Full(output)
        }
    }
}
