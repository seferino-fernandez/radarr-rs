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

/// What a request must carry to count in [`requests_matching`]: every
/// `query` pair, none of the `missing` keys, exactly the `body` and at least
/// the `partial` JSON.
#[derive(Clone, Copy, Default)]
struct Matching<'a> {
    query: &'a [(&'a str, &'a str)],
    missing: &'a [&'a str],
    body: Option<&'a serde_json::Value>,
    partial: Option<&'a serde_json::Value>,
}

/// How many requests `server` received for `method` + `path` that carry
/// what `matching` lists.
fn requests_matching(
    server: &radarr_core::testing::InMemory,
    method: &str,
    path: &str,
    matching: &Matching<'_>,
) -> usize {
    let Matching {
        query,
        missing,
        body,
        partial,
    } = *matching;
    server
        .requests()
        .iter()
        .filter(|request| request.method().as_str() == method && request.path() == path)
        .filter(|request| {
            query
                .iter()
                .all(|(key, value)| request.query().iter().any(|(k, v)| k == key && v == value))
        })
        .filter(|request| {
            missing
                .iter()
                .all(|key| request.query().iter().all(|(k, _)| k != key))
        })
        .filter(|request| body.is_none_or(|body| request.body() == Some(body)))
        .filter(|request| {
            partial.is_none_or(|partial| request.body().is_some_and(|sent| includes(sent, partial)))
        })
        .count()
}

/// True when `actual` holds every key of `expected`'s objects and, position by
/// position, every element of its arrays.
fn includes(actual: &serde_json::Value, expected: &serde_json::Value) -> bool {
    match (actual, expected) {
        (serde_json::Value::Object(actual), serde_json::Value::Object(expected)) => expected
            .iter()
            .all(|(key, value)| actual.get(key).is_some_and(|kept| includes(kept, value))),
        (serde_json::Value::Array(actual), serde_json::Value::Array(expected)) => {
            actual.len() >= expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(kept, value)| includes(kept, value))
        }
        _ => actual == expected,
    }
}
