//! Integration tests for `radarr-core`, built as one test binary.

mod common;

mod auto_tagging;
mod bulk_update;
mod command_run;
mod custom_format_bulk;
mod debug_redaction;
mod endpoints;
mod enum_canonical;
mod enum_fallback;
mod filesystem;
mod fixture_schemas;
mod host_config_guard;
mod model_extra;
mod movie_file_edit;
mod movie_range;
mod not_found;
mod parse;
mod provider_writes;
mod query_passthrough;
mod reference_lists;
mod system_lifecycle;
mod test_only_code;
mod transport;
