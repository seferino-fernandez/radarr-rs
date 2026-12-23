//! Walking the catalogue.

use crate::Operation;
#[cfg(feature = "cli")]
use crate::cli::CliOperation;
#[cfg(feature = "mcp")]
use crate::mcp::McpOperation;

/// Receives every operation of the catalogue, in [`visit`] order.
///
/// [`Visitor::operation`] sees every operation; `Visitor::cli` and
/// `Visitor::mcp`, with the `cli` and `mcp` features, see those the matching
/// adapter exposes.
pub trait Visitor {
    /// Called for every operation.
    fn operation<O: Operation>(&mut self) {}

    /// Called for every operation the CLI exposes.
    #[cfg(feature = "cli")]
    fn cli<O: CliOperation>(&mut self) {}

    /// Called for every operation the MCP server exposes.
    #[cfg(feature = "mcp")]
    fn mcp<O: McpOperation>(&mut self) {}
}

#[cfg(feature = "cli")]
trait CliEntry: CliOperation {}
#[cfg(feature = "cli")]
impl<T: CliOperation> CliEntry for T {}
#[cfg(not(feature = "cli"))]
trait CliEntry {}
#[cfg(not(feature = "cli"))]
impl<T> CliEntry for T {}

#[cfg(feature = "mcp")]
trait McpEntry: McpOperation {}
#[cfg(feature = "mcp")]
impl<T: McpOperation> McpEntry for T {}
#[cfg(not(feature = "mcp"))]
trait McpEntry {}
#[cfg(not(feature = "mcp"))]
impl<T> McpEntry for T {}

/// Registers an operation both adapters expose.
fn both<O: Operation + CliEntry + McpEntry>(visitor: &mut impl Visitor) {
    visitor.operation::<O>();
    #[cfg(feature = "cli")]
    visitor.cli::<O>();
    #[cfg(feature = "mcp")]
    visitor.mcp::<O>();
}

/// Registers an operation only the CLI exposes.
fn cli_only<O: Operation + CliEntry>(visitor: &mut impl Visitor) {
    visitor.operation::<O>();
    #[cfg(feature = "cli")]
    visitor.cli::<O>();
}

/// Registers an operation only the MCP server exposes.
fn mcp_only<O: Operation + McpEntry>(visitor: &mut impl Visitor) {
    visitor.operation::<O>();
    #[cfg(feature = "mcp")]
    visitor.mcp::<O>();
}

/// How many operations [`visit`] walks.
pub const OPERATION_COUNT: usize = 211;

/// Returns every operation's name, in [`visit`] order.
pub fn names() -> impl Iterator<Item = &'static str> {
    struct Names(Vec<&'static str>);
    impl Visitor for Names {
        fn operation<O: Operation>(&mut self) {
            self.0.push(O::SPEC.name);
        }
    }
    let mut names = Names(Vec::new());
    visit(&mut names);
    names.0.into_iter()
}

/// Walks the whole catalogue: the one list of operations.
///
/// Operations arrive group by group in [`GROUPS`](crate::GROUPS) order, and
/// within a group in the order the CLI lists them.
pub fn visit(visitor: &mut impl Visitor) {
    library(visitor);
    activity(visitor);
    organizing(visitor);
    profiles(visitor);
    providers(visitor);
    settings(visitor);
    host_files(visitor);
    system(visitor);
    backup(visitor);
    logs(visitor);
}

/// Movies, their files and collections.
fn library(visitor: &mut impl Visitor) {
    use crate::ops::{collections, movie_files, movies};

    both::<movies::List>(visitor);
    both::<movies::Get>(visitor);
    both::<movies::Lookup>(visitor);
    both::<movies::Create>(visitor);
    both::<movies::Update>(visitor);
    both::<movies::SetMonitored>(visitor);
    both::<movies::Delete>(visitor);
    both::<movies::BulkEdit>(visitor);
    both::<movies::BulkDelete>(visitor);
    both::<movies::RenamePreview>(visitor);
    both::<movies::AlternativeTitles>(visitor);
    both::<movies::ExtraFiles>(visitor);
    both::<movies::Credits>(visitor);
    both::<movies::Import>(visitor);

    both::<movie_files::List>(visitor);
    both::<movie_files::Get>(visitor);
    both::<movie_files::Update>(visitor);
    both::<movie_files::BulkEdit>(visitor);
    both::<movie_files::Delete>(visitor);
    both::<movie_files::BulkDelete>(visitor);

    both::<collections::List>(visitor);
    both::<collections::Get>(visitor);
    both::<collections::Update>(visitor);
    both::<collections::BulkEdit>(visitor);
}

/// The queue, history, searches and imports.
fn activity(visitor: &mut impl Visitor) {
    use crate::ops::{blocklist, calendar, commands, history, manual_import, parse, queue};
    use crate::ops::{releases, wanted};

    both::<queue::List>(visitor);
    both::<queue::Status>(visitor);
    both::<queue::Delete>(visitor);
    both::<queue::Grab>(visitor);

    both::<history::List>(visitor);
    both::<history::Retry>(visitor);

    both::<blocklist::List>(visitor);
    both::<blocklist::Delete>(visitor);
    both::<blocklist::Clear>(visitor);

    both::<wanted::Missing>(visitor);
    both::<wanted::Cutoff>(visitor);

    both::<calendar::List>(visitor);

    both::<releases::Search>(visitor);
    both::<releases::Grab>(visitor);

    both::<parse::Title>(visitor);

    both::<manual_import::List>(visitor);
    both::<manual_import::Reprocess>(visitor);
    both::<commands::CommitManualImport>(visitor);
}

/// Tags and auto-tagging rules.
fn organizing(visitor: &mut impl Visitor) {
    use crate::ops::{auto_tagging, tags};

    both::<tags::List>(visitor);
    both::<tags::Get>(visitor);
    both::<tags::Create>(visitor);
    both::<tags::Update>(visitor);
    both::<tags::Delete>(visitor);
    both::<tags::ListDetails>(visitor);
    both::<tags::GetDetails>(visitor);

    both::<auto_tagging::List>(visitor);
    both::<auto_tagging::Get>(visitor);
    both::<auto_tagging::Create>(visitor);
    both::<auto_tagging::Update>(visitor);
    both::<auto_tagging::Delete>(visitor);
    both::<auto_tagging::Schema>(visitor);
}

/// The profile, scoring and quality-definition operations, in group order.
fn profiles(visitor: &mut impl Visitor) {
    use crate::ops::{custom_formats, delay_profiles, indexer_flags, languages};
    use crate::ops::{quality_definitions, quality_profiles, release_profiles};
    both::<quality_profiles::List>(visitor);
    both::<quality_profiles::Get>(visitor);
    both::<quality_profiles::Create>(visitor);
    both::<quality_profiles::Update>(visitor);
    both::<quality_profiles::Delete>(visitor);
    both::<quality_profiles::Schema>(visitor);

    both::<custom_formats::List>(visitor);
    both::<custom_formats::Get>(visitor);
    both::<custom_formats::Create>(visitor);
    both::<custom_formats::Update>(visitor);
    both::<custom_formats::Delete>(visitor);
    both::<custom_formats::Schema>(visitor);
    both::<custom_formats::BulkEdit>(visitor);
    both::<custom_formats::BulkDelete>(visitor);

    both::<delay_profiles::List>(visitor);
    both::<delay_profiles::Get>(visitor);
    both::<delay_profiles::Create>(visitor);
    both::<delay_profiles::Update>(visitor);
    both::<delay_profiles::Delete>(visitor);
    both::<delay_profiles::Reorder>(visitor);

    both::<release_profiles::List>(visitor);
    both::<release_profiles::Get>(visitor);
    both::<release_profiles::Create>(visitor);
    both::<release_profiles::Update>(visitor);
    both::<release_profiles::Delete>(visitor);

    both::<quality_definitions::List>(visitor);
    both::<quality_definitions::Get>(visitor);
    both::<quality_definitions::Limits>(visitor);
    both::<quality_definitions::Update>(visitor);
    both::<quality_definitions::BulkUpdate>(visitor);

    both::<languages::List>(visitor);

    both::<indexer_flags::List>(visitor);
}

/// The provider kinds, one CLI group each, then the merged MCP tools.
fn providers(visitor: &mut impl Visitor) {
    use radarr_core::providers::{DownloadClient, ImportList, Indexer, Metadata, Notification};

    use crate::ops::providers::{
        BulkDeleteProviders, BulkEditProviders, CreateProvider, DeleteProvider, GetProvider,
        GetProviderSchema, ListProviders, TestAllProviders, TestProvider, UpdateProvider,
    };

    provider_kind::<Indexer>(visitor);
    bulk_provider_kind::<Indexer>(visitor);
    provider_kind::<DownloadClient>(visitor);
    bulk_provider_kind::<DownloadClient>(visitor);
    provider_kind::<ImportList>(visitor);
    bulk_provider_kind::<ImportList>(visitor);
    provider_kind::<Notification>(visitor);
    provider_kind::<Metadata>(visitor);

    mcp_only::<ListProviders>(visitor);
    mcp_only::<GetProvider>(visitor);
    mcp_only::<GetProviderSchema>(visitor);
    mcp_only::<CreateProvider>(visitor);
    mcp_only::<UpdateProvider>(visitor);
    mcp_only::<DeleteProvider>(visitor);
    mcp_only::<TestProvider>(visitor);
    mcp_only::<TestAllProviders>(visitor);
    mcp_only::<BulkEditProviders>(visitor);
    mcp_only::<BulkDeleteProviders>(visitor);
}

/// The CLI commands every provider kind has.
fn provider_kind<K: crate::ops::providers::CatalogueKind>(visitor: &mut impl Visitor) {
    use crate::ops::providers::{Create, Delete, Get, List, Schema, Test, TestAll, Update};

    cli_only::<List<K>>(visitor);
    cli_only::<Get<K>>(visitor);
    cli_only::<Schema<K>>(visitor);
    cli_only::<Create<K>>(visitor);
    cli_only::<Update<K>>(visitor);
    cli_only::<Delete<K>>(visitor);
    cli_only::<Test<K>>(visitor);
    cli_only::<TestAll<K>>(visitor);
}

/// The CLI commands only bulk-capable provider kinds have.
fn bulk_provider_kind<K: crate::ops::providers::BulkCatalogueKind>(visitor: &mut impl Visitor) {
    use crate::ops::providers::{BulkDelete, BulkEdit};

    cli_only::<BulkEdit<K>>(visitor);
    cli_only::<BulkDelete<K>>(visitor);
}

/// The configuration sections, one CLI section each, then the merged MCP
/// tools.
fn settings(visitor: &mut impl Visitor) {
    use radarr_core::client::config::{
        DownloadClient, Host, ImportList, Indexer, MediaManagement, Metadata, Naming, Ui,
    };

    use crate::ops::settings::{Get, GetConfig, NamingExamples, Set, SetConfig, SetHost};

    cli_only::<Get<Naming>>(visitor);
    cli_only::<Set<Naming>>(visitor);
    both::<NamingExamples>(visitor);
    cli_only::<Get<MediaManagement>>(visitor);
    cli_only::<Set<MediaManagement>>(visitor);
    cli_only::<Get<Indexer>>(visitor);
    cli_only::<Set<Indexer>>(visitor);
    cli_only::<Get<DownloadClient>>(visitor);
    cli_only::<Set<DownloadClient>>(visitor);
    cli_only::<Get<ImportList>>(visitor);
    cli_only::<Set<ImportList>>(visitor);
    cli_only::<Get<Metadata>>(visitor);
    cli_only::<Set<Metadata>>(visitor);
    cli_only::<Get<Host>>(visitor);
    both::<SetHost>(visitor);
    cli_only::<Get<Ui>>(visitor);
    cli_only::<Set<Ui>>(visitor);

    mcp_only::<GetConfig>(visitor);
    mcp_only::<SetConfig>(visitor);
}

/// Exclusions, import-list movies, root folders, remote path mappings
/// and the host's filesystem.
fn host_files(visitor: &mut impl Visitor) {
    use crate::ops::{
        exclusions, filesystem, import_list_movies, remote_path_mappings, root_folders,
    };
    both::<exclusions::List>(visitor);
    both::<exclusions::Get>(visitor);
    both::<exclusions::Create>(visitor);
    both::<exclusions::Update>(visitor);
    both::<exclusions::Delete>(visitor);
    both::<exclusions::BulkCreate>(visitor);
    both::<exclusions::BulkDelete>(visitor);

    both::<import_list_movies::List>(visitor);
    both::<import_list_movies::Create>(visitor);

    both::<root_folders::List>(visitor);
    both::<root_folders::Get>(visitor);
    both::<root_folders::Create>(visitor);
    both::<root_folders::Delete>(visitor);

    both::<remote_path_mappings::List>(visitor);
    both::<remote_path_mappings::Get>(visitor);
    both::<remote_path_mappings::Create>(visitor);
    both::<remote_path_mappings::Update>(visitor);
    both::<remote_path_mappings::Delete>(visitor);

    both::<filesystem::Browse>(visitor);
    both::<filesystem::Type>(visitor);
    both::<filesystem::MediaFiles>(visitor);
}

/// Radarr's own status and its background commands.
fn system(visitor: &mut impl Visitor) {
    use crate::ops::{commands, system};

    both::<system::Status>(visitor);
    both::<system::Health>(visitor);
    both::<system::DiskSpace>(visitor);
    both::<system::Ping>(visitor);
    both::<system::ApiInfo>(visitor);
    both::<system::Tasks>(visitor);
    both::<system::Task>(visitor);
    both::<system::Restart>(visitor);
    both::<system::Shutdown>(visitor);
    both::<system::Updates>(visitor);

    both::<commands::List>(visitor);
    both::<commands::Get>(visitor);
    both::<commands::Cancel>(visitor);
    both::<commands::SearchMovies>(visitor);
    both::<commands::SearchMissing>(visitor);
    both::<commands::SearchCutoff>(visitor);
    both::<commands::Refresh>(visitor);
    both::<commands::Rescan>(visitor);
    both::<commands::Rename>(visitor);
    both::<commands::RssSync>(visitor);
    both::<commands::Run>(visitor);
}

/// Backups.
fn backup(visitor: &mut impl Visitor) {
    use crate::ops::backups;
    both::<backups::List>(visitor);
    both::<backups::Delete>(visitor);
    both::<backups::Restore>(visitor);
    cli_only::<backups::RestoreArchive>(visitor);
}

/// Log entries and log files.
fn logs(visitor: &mut impl Visitor) {
    use crate::ops::logs;

    both::<logs::List>(visitor);
    both::<logs::Files>(visitor);
    both::<logs::File>(visitor);
}
