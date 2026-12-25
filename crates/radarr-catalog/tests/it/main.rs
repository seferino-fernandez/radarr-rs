//! Tests for every catalogue operation, built as one test binary.
//!
//! `request_table` holds the exact requests of every operation and
//! `route_coverage` the routes they may reach; the per-group modules run
//! operations against an in-memory Radarr and check what they return, refuse
//! or fail with.

mod common;
#[path = "../../../radarr-core/tests/it/common/fixtures.rs"]
#[expect(
    dead_code,
    reason = "the shared fixture module also holds the checks only radarr-core's tests call"
)]
mod fixtures;

mod auto_tagging;
mod backups;
mod blocklist;
mod check;
mod commands;
mod custom_formats;
mod delay_profiles;
mod exclusions;
mod filesystem;
mod history;
mod import_list_movies;
mod indexer_flags;
mod languages;
mod logs;
mod movie_files;
mod movies;
mod operation;
mod providers;
mod quality_definitions;
mod quality_profiles;
mod question;
mod queue;
mod release_profiles;
mod releases;
mod remote_path_mappings;
mod request_table;
mod root_folders;
mod route_coverage;
mod settings;
mod system;
mod tags;
