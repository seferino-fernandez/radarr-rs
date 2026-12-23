//! Exclusions, import list movies, root folders, remote path mappings and the
//! Radarr host's filesystem.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use super::harness::{Case, get, list, render};
use crate::fixtures::fixture;

fn exclusions() -> Vec<Case> {
    let exclusion = fixture("exclusion/dark_knight");
    let mut cases = list(
        "exclusions list",
        &[],
        "/api/v3/exclusions/paged",
        &json!([exclusion]),
        true,
    );
    cases.extend([
        get(
            "exclusions get",
            &["9"],
            "/api/v3/exclusions/{id}",
            &exclusion,
        ),
        Case::new("exclusions create", "ok")
            .args(&["--file", "-"])
            .stdin(&exclusion)
            .json(Method::POST, "/api/v3/exclusions", &exclusion),
        Case::new("exclusions update", "ok")
            .args(&["9", "--file", "-"])
            .stdin(&exclusion)
            .json(Method::PUT, "/api/v3/exclusions/{id}", &exclusion),
        Case::new("exclusions delete", "ok")
            .args(&["9"])
            .ok(Method::DELETE, "/api/v3/exclusions/{id}"),
        Case::new("exclusions bulk-create", "ok")
            .args(&["--file", "-"])
            .stdin(&json!([exclusion.clone()]))
            .json(Method::POST, "/api/v3/exclusions/bulk", &json!([exclusion])),
        Case::new("exclusions bulk-delete", "ok")
            .args(&["--ids", "9,4"])
            .ok(Method::DELETE, "/api/v3/exclusions/bulk"),
    ]);
    cases
}

fn import_list_movies() -> Vec<Case> {
    let mut cases = list(
        "import-list-movies list",
        &[],
        "/api/v3/importlist/movie",
        &fixture("import_list_movie_list/dark_knight"),
        false,
    );
    cases.push(
        Case::new("import-list-movies create", "ok")
            .args(&["--file", "-"])
            .stdin(&json!([fixture("movie/the_matrix_lookup")]))
            .json(
                Method::POST,
                "/api/v3/importlist/movie",
                &json!([fixture("movie/the_matrix_added")]),
            ),
    );
    cases
}

fn folders_and_mappings() -> Vec<Case> {
    let folder = fixture("root_folder/movies");
    let mapping = fixture("remote_path_mapping/sab");
    let mapping_args = [
        "--host",
        "sab.example",
        "--remote-path",
        "/downloads/complete/",
        "--local-path",
        "/mnt/downloads/",
    ];
    let mut cases = list(
        "root-folders list",
        &[],
        "/api/v3/rootfolder",
        &json!([folder]),
        false,
    );
    cases.extend([
        get(
            "root-folders get",
            &["3"],
            "/api/v3/rootfolder/{id}",
            &folder,
        ),
        Case::new("root-folders create", "ok")
            .args(&["/movies"])
            .json(Method::POST, "/api/v3/rootfolder", &folder),
        Case::new("root-folders delete", "ok")
            .args(&["3"])
            .ok(Method::DELETE, "/api/v3/rootfolder/{id}"),
    ]);
    cases.extend(list(
        "remote-path-mappings list",
        &[],
        "/api/v3/remotepathmapping",
        &json!([mapping]),
        false,
    ));
    cases.extend([
        get(
            "remote-path-mappings get",
            &["1"],
            "/api/v3/remotepathmapping/{id}",
            &mapping,
        ),
        Case::new("remote-path-mappings create", "ok")
            .args(&mapping_args)
            .json(Method::POST, "/api/v3/remotepathmapping", &mapping),
        Case::new("remote-path-mappings update", "ok")
            .args(&["1"])
            .args(&mapping_args)
            .json(Method::PUT, "/api/v3/remotepathmapping/{id}", &mapping),
        Case::new("remote-path-mappings delete", "ok")
            .args(&["1"])
            .ok(Method::DELETE, "/api/v3/remotepathmapping/{id}"),
    ]);
    cases
}

/// A browse result of `entries` with `parent` set, absent or null.
fn browse(state: &str, entries: &Value, parent_state: &str, parent: Option<Value>) -> Case {
    let mut body = entries.clone();
    if let (Some(parent), Some(object)) = (parent, body.as_object_mut()) {
        object.insert("parent".to_owned(), parent);
    }
    Case::new("filesystem browse", &format!("{state}_{parent_state}"))
        .args(&["--path", "/incoming/", "--include-files"])
        .json(Method::GET, "/api/v3/filesystem", &body)
}

fn filesystem() -> Vec<Case> {
    let mut cases = Vec::new();
    for (state, entries) in [
        (
            "populated",
            json!({"directories": [
                {"type":"folder","name":"Zulu","path":"/Zulu/","size":4096,"lastModified":"2026-01-02T03:04:05Z"},
                {"type":"drive","name":"Alpha","path":"/Alpha/"}
            ], "files": [
                {"type":"file","name":"z.mkv","path":"/z.mkv","size":12_345_678_901_i64,"lastModified":"2025-05-06T07:08:09+02:00"},
                {"type":"file","name":"a.mp4","path":"/a.mp4","size":0,"lastModified":null}
            ]}),
        ),
        ("empty", json!({"directories":[],"files":[]})),
        ("null", json!({"directories":null,"files":null})),
    ] {
        for (parent_state, parent) in [
            ("parent", Some(json!("/"))),
            ("no_parent", None),
            ("null_parent", Some(json!(null))),
        ] {
            cases.push(browse(state, &entries, parent_state, parent));
        }
    }
    // The type is open: a key Radarr adds later must not break the read, so
    // the reply skips the strict check `get` makes.
    cases.push(
        Case::new("filesystem type", "populated")
            .args(&["/movies/"])
            .reply(
                Method::GET,
                "/api/v3/filesystem/type",
                Canned::json(&fixture("filesystem_type/folder_unknown_field")),
            ),
    );
    cases.extend(list(
        "filesystem media-files",
        &["/incoming/"],
        "/api/v3/filesystem/mediafiles",
        &json!([
            {"name":"z.mkv","relativePath":"sub/z.mkv","path":"/incoming/sub/z.mkv"},
            {"name":"a.mp4","relativePath":"a.mp4","path":"/incoming/a.mp4"}
        ]),
        false,
    ));
    cases
}

/// Every case of this area.
pub(super) fn cases() -> Vec<Case> {
    [
        exclusions(),
        import_list_movies(),
        folders_and_mappings(),
        filesystem(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[test]
fn exclusions_render() {
    render(exclusions());
}

#[test]
fn import_list_movies_render() {
    render(import_list_movies());
}

#[test]
fn root_folders_and_remote_path_mappings_render() {
    render(folders_and_mappings());
}

#[test]
fn filesystem_renders() {
    render(filesystem());
}
