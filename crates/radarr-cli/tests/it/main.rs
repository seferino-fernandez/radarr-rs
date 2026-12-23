//! Integration tests for `radarr-cli`, built as one test binary.

mod common;
#[path = "../../../radarr-core/tests/it/common/fixtures.rs"]
#[expect(
    dead_code,
    reason = "the shared fixture module also holds the checks only radarr-core's tests call"
)]
mod fixtures;

mod auto_tagging;
mod cli;
mod command_run;
mod commands;
mod confirm;
mod error_chain;
mod import;
mod in_process;
mod logging;
mod logs;
mod not_found;
mod paging_calendar;
mod parse;
mod query_flags;
mod render_snapshots;
mod stdout_errors;
mod system_lifecycle;
mod tree;
