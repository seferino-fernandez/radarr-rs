//! Tests for mapping HTTP 404 on by-id commands to `<Noun> <id> not found.`.

use radarr_core::Method;
use radarr_core::testing::Canned;

use crate::common::Radarr;

/// Runs `args` against a Radarr answering `method route` with `status`, and
/// returns the failed run's stderr after checking the one request went to
/// `path`.
fn stderr_for(method: &Method, route: &str, path: &str, status: u16, args: &[&str]) -> String {
    let server = Radarr::new();
    server.respond(method.clone(), route, Canned::status(status));
    let run = server.run(args);
    let err = run.failure(1).to_owned();
    let sent: Vec<(Method, String)> = server
        .requests()
        .iter()
        .map(|request| (request.method().clone(), request.path()))
        .collect();
    assert_eq!(sent, [(method.clone(), path.to_owned())]);
    err
}

#[test]
fn movies_get_maps_404_to_not_found() {
    let err = stderr_for(
        &Method::GET,
        "/api/v3/movie/{id}",
        "/api/v3/movie/999",
        404,
        &["movies", "get", "999"],
    );
    assert!(
        err.contains("Movie 999 not found.") && !err.contains("API error"),
        "{err}"
    );
}

#[test]
fn movies_get_passes_500_through() {
    let err = stderr_for(
        &Method::GET,
        "/api/v3/movie/{id}",
        "/api/v3/movie/999",
        500,
        &["movies", "get", "999"],
    );
    assert!(
        err.contains("API error (500)") && !err.contains("not found"),
        "{err}"
    );
}

#[test]
fn metadata_get_maps_404_with_its_noun() {
    let err = stderr_for(
        &Method::GET,
        "/api/v3/metadata/{id}",
        "/api/v3/metadata/12",
        404,
        &["metadata", "get", "12"],
    );
    assert!(err.contains("Metadata consumer 12 not found."), "{err}");
}

#[test]
fn tags_delete_maps_404_to_not_found() {
    let err = stderr_for(
        &Method::DELETE,
        "/api/v3/tag/{id}",
        "/api/v3/tag/5",
        404,
        &["-y", "tags", "delete", "5"],
    );
    assert!(
        err.contains("Tag 5 not found.") && !err.contains("API error"),
        "{err}"
    );
}
