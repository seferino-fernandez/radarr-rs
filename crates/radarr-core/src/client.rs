//! Provides [`RadarrClient`], an ergonomic wrapper over the Radarr API.
//!
//! Holds a private transport built by [`RadarrClient::builder`]. Each domain
//! is a borrowed handle returned by an accessor such as
//! [`RadarrClient::movies`], [`RadarrClient::system`] or
//! [`RadarrClient::config`]; plain CRUD sets share one generic handle,
//! [`RadarrClient::resources`], and the provider kinds share
//! [`RadarrClient::providers`]. Fallible operations return the crate-level
//! [`Error`](enum@crate::Error).
//!
//! Endpoints without typed methods remain reachable through a raw [`Request`]
//! built with [`RadarrClient::request`].

mod accessors;
mod assertions;
mod auto_tagging;
mod backups;
mod base_url;
mod blocklist;
mod builder;
mod calendar;
mod collections;
mod commands;
pub mod config;
mod custom_formats;
mod delay_profiles;
pub(crate) mod error_body;
mod exclusions;
mod filesystem;
mod handle;
mod history;
mod host_config;
mod import_list_movies;
mod indexer_flags;
mod languages;
mod logs;
mod manual_import;
mod movie_files;
mod movies;
mod parse;
pub(crate) mod provider_test;
mod quality_definitions;
mod quality_profiles;
mod queries;
mod queue;
mod radarr_client;
mod release_profiles;
mod releases;
mod remote_path_mappings;
mod reply;
#[cfg_attr(
    not(any(test, feature = "test-util")),
    expect(
        unreachable_pub,
        reason = "RequestSpec is public only through radarr_core::testing, which test-util enables"
    )
)]
pub(crate) mod request_spec;
mod resources;
mod root_folders;
mod support;
mod system;
mod tags;
mod transport;
mod wanted;

pub use auto_tagging::AutoTagging;
pub use backups::Backups;
pub use base_url::BaseUrl;
pub use blocklist::{Blocklist, BlocklistQuery};
pub use builder::RadarrClientBuilder;
pub use calendar::{Calendar, CalendarQuery};
pub use collections::Collections;
pub use commands::Commands;
pub use config::{ConfigSection, NamingExamplesQuery, ServerConfig};
pub use custom_formats::{CustomFormats, IncludeWhenRenaming};
pub use delay_profiles::DelayProfiles;
pub use exclusions::Exclusions;
pub use filesystem::{BrowseQuery, Filesystem};
pub use history::{History, HistoryQuery, MovieHistoryQuery};
pub use import_list_movies::{ImportListMovies, ImportListMoviesQuery};
pub use indexer_flags::IndexerFlags;
pub use languages::Languages;
pub use logs::{LogQuery, Logs};
pub use manual_import::{ManualImport, ManualImportQuery};
pub use movie_files::{MovieFileQuery, MovieFiles};
pub use movies::{
    AddImportExclusion, DeleteFiles, MoveFiles, MovieListQuery, MovieRange, MovieScope, Movies,
};
pub use parse::Parse;
pub(crate) use provider_test::fill_names;
pub use provider_test::{ProviderTestAllResult, ProviderTestResult, ProviderValidationFailure};
pub use quality_definitions::QualityDefinitions;
pub use quality_profiles::QualityProfiles;
pub use queries::Paging;
pub use queue::{Queue, QueueQuery, QueueRemoval};
pub use radarr_client::RadarrClient;
pub use release_profiles::ReleaseProfiles;
pub use releases::Releases;
pub use remote_path_mappings::RemotePathMappings;
pub use resources::{Resource, Resources, UpdatableResource};
pub use root_folders::RootFolders;
use support::{group_ids_by_movie, paged};
pub(crate) use support::{reject_masked_fields, require_id};
pub use system::System;
pub use tags::Tags;
pub use transport::Request;
pub(crate) use transport::deserialization;
pub use wanted::{Wanted, WantedQuery};
