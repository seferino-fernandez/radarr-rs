//! The operations, one module per CLI command group.
//!
//! Each operation is a unit type implementing [`Operation`](crate::Operation)
//! and, with the matching features, its CLI and MCP faces.

pub mod auto_tagging;
pub mod backups;
pub mod blocklist;
pub mod calendar;
pub mod collections;
pub mod commands;
pub mod custom_formats;
pub mod delay_profiles;
pub mod exclusions;
pub mod filesystem;
pub mod history;
pub mod import_list_movies;
pub mod indexer_flags;
pub mod languages;
pub mod logs;
pub mod manual_import;
pub mod movie_files;
pub mod movies;
pub mod parse;
pub mod providers;
pub mod quality_definitions;
pub mod quality_profiles;
pub mod queue;
pub mod release_profiles;
pub mod releases;
pub mod remote_path_mappings;
pub mod root_folders;
pub mod settings;
pub mod system;
pub mod tags;
pub mod wanted;
