//! Offline tests of [`RadarrClient`]'s endpoints: the request each method
//! sends and how it decodes canned responses from an in-memory Radarr.

mod backups;
mod blocklist;
mod calendar;
mod collections;
mod commands;
mod config;
mod custom_formats;
mod delay_profiles;
mod download_clients;
mod exclusions;
mod history;
mod import_list_movies;
mod import_lists;
mod indexers;
mod logs;
mod manual_import;
mod metadata;
mod movie_files;
mod movies;
mod notifications;
mod provider_test;
mod quality_definitions;
mod quality_profiles;
mod queue;
mod radarr_client;
mod release_profiles;
mod releases;
mod remote_path_mappings;
mod root_folders;
mod system;
mod tags;
mod wanted;
