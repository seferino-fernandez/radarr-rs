//! The provider commands of all five provider kinds: every leaf in all three
//! formats, plus the empty result of an unmatched implementation and the
//! exact stderr of malformed JSON.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use super::harness::{Case, get, list, render};
use crate::common::Radarr;
use crate::fixtures::fixture;

/// One provider kind's command group, its endpoint and its fixtures.
struct Kind {
    /// The `radarr` subcommand.
    command: &'static str,
    /// The API path, e.g. `/api/v3/indexer`.
    endpoint: &'static str,
    /// A configured provider with a secret field; `id` is set.
    fixture: Value,
    /// A second schema template whose implementation does not match.
    other_implementation: &'static str,
}

/// A fixture's string field, or `""`.
fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Sets (or adds) a fixture's top-level field.
fn set(value: &mut Value, key: &str, new: Value) {
    if let Some(object) = value.as_object_mut() {
        object.insert(key.to_owned(), new);
    }
}

/// Asserts `server` received at least one `verb path` request and that each
/// one's JSON body holds every top-level key of `expected` with its value.
fn assert_partial_bodies(server: &Radarr, verb: &Method, path: &str, expected: &Value) {
    let requests: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|request| request.method() == verb && request.path() == path)
        .collect();
    assert!(!requests.is_empty(), "no {verb} {path} request");
    for request in requests {
        let body = request.body().cloned().unwrap_or_default();
        for (key, value) in expected.as_object().into_iter().flatten() {
            assert_eq!(body.get(key), Some(value), "{verb} {path} body {body}");
        }
    }
}

impl Kind {
    fn id(&self) -> String {
        self.fixture
            .get("id")
            .and_then(Value::as_i64)
            .unwrap_or_default()
            .to_string()
    }

    fn leaf(&self, verb: &str) -> String {
        format!("{} {verb}", self.command)
    }

    fn one(&self) -> String {
        format!("{}/{{id}}", self.endpoint)
    }

    /// The fixture as the server answers a write: same provider, new name.
    fn saved(&self) -> Value {
        let mut saved = self.fixture.clone();
        let name = text(&saved, "name").to_owned();
        set(&mut saved, "name", json!(format!("{name} (saved)")));
        saved
    }

    /// The fixture as a schema template: no id and no name.
    fn template(&self) -> Value {
        let mut template = self.fixture.clone();
        if let Some(object) = template.as_object_mut() {
            object.remove("id");
            object.remove("name");
        }
        template
    }

    /// `list`, `get` and the schema list.
    fn reads(&self) -> Vec<Case> {
        let mut cases = list(
            &self.leaf("list"),
            &[],
            self.endpoint,
            &json!([self.fixture.clone()]),
            false,
        );
        cases.push(get(
            &self.leaf("get"),
            &[&self.id()],
            &self.one(),
            &self.fixture,
        ));
        cases.extend(list(
            &self.leaf("schema"),
            &[],
            &format!("{}/schema", self.endpoint),
            &json!([self.template()]),
            false,
        ));
        cases
    }

    /// `schema --implementation <X>` for a lowercase match among two templates.
    fn schema_match(&self) -> Case {
        let mut other = self.template();
        set(
            &mut other,
            "implementation",
            json!(self.other_implementation),
        );
        set(
            &mut other,
            "configContract",
            json!(format!("{}Settings", self.other_implementation)),
        );
        let wanted = text(&self.fixture, "implementation").to_lowercase();
        Case::new(&self.leaf("schema"), "match")
            .args(&["--implementation", &wanted])
            .json(
                Method::GET,
                &format!("{}/schema", self.endpoint),
                &json!([other, self.template()]),
            )
    }

    /// `test` against Radarr's 400 body of two validation failures, one a
    /// warning.
    fn test_invalid(&self) -> Case {
        Case::new(&self.leaf("test"), "invalid")
            .args(&[&self.id()])
            .json(Method::GET, &self.one(), &self.fixture)
            .reply(
                Method::POST,
                &format!("{}/test", self.endpoint),
                Canned::status(400).with_json(&json!([
                    {"propertyName": "ApiKey", "errorMessage": "Invalid API key", "severity": "error"},
                    {"propertyName": "", "errorMessage": "Connection is slow", "severity": "warning", "isWarning": true}
                ])),
            )
    }

    /// `test-all` with two results in non-sorted id order, names back-filled.
    fn test_all(&self) -> Case {
        Case::new(&self.leaf("test-all"), "mixed")
            .reply(
                Method::POST,
                &format!("{}/testall", self.endpoint),
                Canned::status(400).with_json(&json!([
                    {"id": 5, "isValid": false, "validationFailures": [
                        {"propertyName": "Host", "errorMessage": "Unable to connect", "severity": "error"}
                    ]},
                    {"id": 2, "isValid": true, "validationFailures": []}
                ])),
            )
            .json(
                Method::GET,
                self.endpoint,
                &json!([
                    {"id": 2, "name": "Second provider"},
                    {"id": 5, "name": "Fifth provider"}
                ]),
            )
    }

    /// `delete`, `create --file -` and `update <id> --file -` from stdin; the
    /// server answers a write with a new name.
    fn writes(&self) -> Vec<Case> {
        vec![
            Case::new(&self.leaf("delete"), "ok")
                .args(&[&self.id()])
                .ok(Method::DELETE, &self.one()),
            Case::new(&self.leaf("create"), "ok")
                .args(&["--file", "-"])
                .stdin(&self.fixture)
                .reply(
                    Method::POST,
                    self.endpoint,
                    Canned::status(201).with_json(&self.saved()),
                ),
            Case::new(&self.leaf("update"), "ok")
                .args(&[&self.id(), "--file", "-"])
                .stdin(&self.fixture)
                .reply(
                    Method::PUT,
                    &self.one(),
                    Canned::status(202).with_json(&self.saved()),
                ),
        ]
    }

    /// Every leaf the five kinds share.
    fn common(&self) -> Vec<Case> {
        let mut cases = self.reads();
        cases.extend([self.schema_match(), self.test_invalid(), self.test_all()]);
        cases.extend(self.writes());
        cases
    }

    /// `bulk-edit` with one flag, and `bulk-delete --ids 2,1`, each checking
    /// the body it sent.
    fn bulk(&self, flag: &str, value: &str, request: Value, response: &Value) -> Vec<Case> {
        let bulk_path = format!("{}/bulk", self.endpoint);
        let edit_path = bulk_path.clone();
        let delete_path = bulk_path.clone();
        vec![
            Case::new(&self.leaf("bulk-edit"), "ok")
                .args(&["--ids", &self.id(), flag, value])
                .reply(
                    Method::PUT,
                    &bulk_path,
                    Canned::status(202).with_json(&json!([response])),
                )
                .check(move |server| {
                    assert_partial_bodies(server, &Method::PUT, &edit_path, &request);
                }),
            Case::new(&self.leaf("bulk-delete"), "ok")
                .args(&["--ids", "2,1"])
                .ok(Method::DELETE, &bulk_path)
                .check(move |server| {
                    assert_partial_bodies(
                        server,
                        &Method::DELETE,
                        &delete_path,
                        &json!({"ids": [2, 1]}),
                    );
                }),
        ]
    }

    /// `create --file -` accepts what `schema --implementation <X>` printed.
    fn schema_feeds_create(&self) {
        let server = Radarr::new();
        server.respond(
            Method::GET,
            &format!("{}/schema", self.endpoint),
            Canned::json(&json!([self.template()])),
        );
        server.respond(
            Method::POST,
            self.endpoint,
            Canned::status(201).with_json(&self.saved()),
        );
        let implementation = text(&self.fixture, "implementation");
        let schema = [
            "-o",
            "json",
            self.command,
            "schema",
            "--implementation",
            implementation,
        ];
        let schema = server.run(schema);
        let created =
            server.run_with_stdin([self.command, "create", "--file", "-"], schema.success());
        created.success();
        let requests = server.requests();
        let sent = requests.last().and_then(|request| request.body());
        assert_eq!(sent, Some(&self.template()), "{}", self.command);
    }

    /// An unmatched `schema --implementation` names the implementations Radarr
    /// has.
    fn schema_no_match(&self) {
        let server = Radarr::new();
        server.respond(
            Method::GET,
            &format!("{}/schema", self.endpoint),
            Canned::json(&json!([self.fixture.clone()])),
        );
        let run = server.run([
            "--output",
            "table",
            self.command,
            "schema",
            "--implementation",
            "nope",
        ]);
        let err = run.failure(1);
        let known = text(&self.fixture, "implementation");
        assert!(
            err.ends_with(&format!(
                " implementation is named \"nope\"; the known ones are {known}\n"
            )),
            "{err}"
        );
        assert_eq!(run.out, "");
    }

    /// The exact stderr and usage status of malformed `create` JSON, before
    /// any request.
    fn create_malformed(&self) {
        let server = Radarr::new();
        let run = server.run_with_stdin(
            ["--output", "table", self.command, "create", "--file", "-"],
            "{\"name\": ",
        );
        assert_eq!(run.failure(2), MALFORMED);
        assert_eq!(run.out, "", "no stdout on error");
        assert_eq!(
            server.requests(),
            [],
            "malformed JSON must fail before any request"
        );
    }
}

/// The usage error every malformed-create case shares: the body is named by
/// position, never quoted.
const MALFORMED: &str =
    "radarr: the JSON body does not have the expected shape (line 1, column 9)\n";

fn indexer() -> Kind {
    Kind {
        command: "indexers",
        endpoint: "/api/v3/indexer",
        fixture: fixture("indexer/nzbgeek_secret"),
        other_implementation: "Torznab",
    }
}

fn download_client() -> Kind {
    Kind {
        command: "download-clients",
        endpoint: "/api/v3/downloadclient",
        fixture: fixture("download_client/sabnzbd_secret"),
        other_implementation: "QBittorrent",
    }
}

fn import_list() -> Kind {
    Kind {
        command: "import-lists",
        endpoint: "/api/v3/importlist",
        fixture: fixture("import_list/trakt_popular_secret"),
        other_implementation: "RadarrImport",
    }
}

fn notification() -> Kind {
    Kind {
        command: "notifications",
        endpoint: "/api/v3/notification",
        fixture: fixture("notification/pushover_secret"),
        other_implementation: "Webhook",
    }
}

fn metadata() -> Kind {
    Kind {
        command: "metadata",
        endpoint: "/api/v3/metadata",
        fixture: fixture("metadata/emby_legacy_secret"),
        other_implementation: "XbmcMetadata",
    }
}

fn indexer_cases() -> Vec<Case> {
    let kind = indexer();
    let mut response = kind.fixture.clone();
    set(&mut response, "priority", json!(10));
    let mut cases = kind.common();
    cases.extend(kind.bulk(
        "--priority",
        "10",
        json!({"ids": [7], "priority": 10}),
        &response,
    ));
    cases
}

fn download_client_cases() -> Vec<Case> {
    let kind = download_client();
    let mut response = kind.fixture.clone();
    set(&mut response, "enable", json!(false));
    let mut cases = kind.common();
    cases.extend(kind.bulk(
        "--enable",
        "false",
        json!({"ids": [2], "enable": false}),
        &response,
    ));
    cases
}

fn import_list_cases() -> Vec<Case> {
    let kind = import_list();
    let mut response = kind.fixture.clone();
    set(&mut response, "enabled", json!(true));
    let mut cases = kind.common();
    cases.extend(kind.bulk(
        "--enable",
        "true",
        json!({"ids": [3], "enabled": true}),
        &response,
    ));
    cases
}

/// Every case of this area.
pub(super) fn cases() -> Vec<Case> {
    [
        indexer_cases(),
        download_client_cases(),
        import_list_cases(),
        notification().common(),
        metadata().common(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

// A separate nextest case per kind keeps failures easy to locate.

#[test]
fn indexers() {
    render(indexer_cases());
}

#[test]
fn download_clients() {
    render(download_client_cases());
}

#[test]
fn import_lists() {
    render(import_list_cases());
}

#[test]
fn notifications() {
    render(notification().common());
}

#[test]
fn metadata_consumers() {
    render(metadata().common());
}

#[test]
fn a_schema_template_feeds_create() {
    for kind in [
        indexer(),
        download_client(),
        import_list(),
        notification(),
        metadata(),
    ] {
        kind.schema_feeds_create();
    }
}

#[test]
fn indexers_schema_without_a_match_is_an_error() {
    indexer().schema_no_match();
}

#[test]
fn download_clients_schema_without_a_match_is_an_error() {
    download_client().schema_no_match();
}

#[test]
fn import_lists_schema_without_a_match_is_an_error() {
    import_list().schema_no_match();
}

#[test]
fn notifications_schema_without_a_match_is_an_error() {
    notification().schema_no_match();
}

#[test]
fn metadata_schema_without_a_match_is_an_error() {
    metadata().schema_no_match();
}

#[test]
fn indexers_create_malformed_json_error() {
    indexer().create_malformed();
}

#[test]
fn download_clients_create_malformed_json_error() {
    download_client().create_malformed();
}

#[test]
fn import_lists_create_malformed_json_error() {
    import_list().create_malformed();
}

#[test]
fn notifications_create_malformed_json_error() {
    notification().create_malformed();
}

#[test]
fn metadata_create_malformed_json_error() {
    metadata().create_malformed();
}
