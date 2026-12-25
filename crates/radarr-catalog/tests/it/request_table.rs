//! The exact requests every catalogue operation sends.
//!
//! One row per operation: the operation runs against an in-memory Radarr
//! with the replies it needs, and the row lists every request it must send,
//! in order: method, encoded path, query pairs in order and JSON body. The
//! same rows then show that every operation returns exactly what Radarr sent.

use std::collections::BTreeSet;

use radarr_catalog::{Operation, View, names};
use radarr_core::testing::{Canned, InMemory};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::common::{self, id, page};
use crate::fixtures::fixture;
use crate::route_coverage;

/// The `(method, route template, operation)` of each request sent.
pub(crate) type SentRoutes = BTreeSet<(String, String, &'static str)>;

/// One request: method, encoded path, query pairs in order and JSON body.
#[derive(Debug, PartialEq)]
struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    body: Option<Value>,
}

fn request(method: &str, path: &str, query: &[(&str, &str)], body: Option<Value>) -> Request {
    Request {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
        body,
    }
}

fn get(path: &str, query: &[(&str, &str)]) -> Request {
    request("GET", path, query, None)
}

fn post(path: &str, query: &[(&str, &str)], body: Value) -> Request {
    request("POST", path, query, Some(body))
}

fn put(path: &str, query: &[(&str, &str)], body: Value) -> Request {
    request("PUT", path, query, Some(body))
}

fn delete(path: &str, query: &[(&str, &str)]) -> Request {
    request("DELETE", path, query, None)
}

fn delete_body(path: &str, body: Value) -> Request {
    request("DELETE", path, &[], Some(body))
}

/// One reply, and its body when that is JSON.
#[derive(Clone)]
struct Reply {
    canned: Canned,
    json: Option<Value>,
}

impl From<Canned> for Reply {
    fn from(canned: Canned) -> Self {
        Self { canned, json: None }
    }
}

/// A 200 with the JSON `value`.
fn reply(value: &Value) -> Reply {
    Reply {
        canned: Canned::json(value),
        json: Some(value.clone()),
    }
}

/// A 200 with the shared fixture `name`.
fn shared(name: &str) -> Reply {
    reply(&fixture(name))
}

/// A 200 with an empty JSON array.
fn list() -> Reply {
    reply(&json!([]))
}

/// A 200 with an empty JSON object.
fn object() -> Reply {
    reply(&json!({}))
}

/// A 200 with no body.
fn done() -> Canned {
    Canned::ok()
}

/// The resource `body` decodes into.
#[expect(clippy::unwrap_used, reason = "a body its model cannot read is broken")]
fn resource<T: DeserializeOwned>(body: Value) -> T {
    serde_json::from_value(body).unwrap()
}

/// Runs `O` with `params` against replies queued per method and route, and
/// returns the server and the operation's output or failure.
async fn run<O: Operation>(
    params: O::Params,
    replies: Vec<(&str, &str, Reply)>,
) -> (InMemory, Result<Value, String>) {
    let (server, client) = common::start();
    for (verb, route, reply) in replies {
        server.respond(common::method(verb), route, reply.canned);
    }
    let output = O::handle(&client, params).await;
    (server, output.map_err(|failure| failure.to_string()))
}

/// Whether the operation builds its output itself: a receipt, the text of a
/// file, the outcome of a ping or a provider test, or, in its row, a page cut
/// out of the library.
fn composes_its_output(name: &str, view: View) -> bool {
    matches!(view, View::Receipt | View::Text { .. })
        || matches!(name, "ping_server" | "list_movies")
        || name.starts_with("test_")
}

/// `body` with fields a typed resource cannot hold, or would write another
/// way, in every object at its top: a null, a zero id, a time with an offset,
/// an unknown field, and an order that is not alphabetical. A list gets one
/// more item, so that an operation that drops one shows.
fn unusual(body: &Value) -> Value {
    let fields = |object: &serde_json::Map<String, Value>| {
        let mut unusual = json!({
            "zeta": null, "id": 0, "name": null, "added": "2026-01-02T03:04:05.60+02:00",
            "futureField": { "z": [null, 0], "a": {} }
        });
        if let Some(all) = unusual.as_object_mut() {
            all.extend(object.clone());
        }
        unusual
    };
    match body {
        Value::Array(items) => {
            let mut another = json!({ "zeta": "another" });
            if let (Some(another), Some(Value::Object(first))) =
                (another.as_object_mut(), items.first())
            {
                another.extend(first.clone());
            }
            let empty = items.is_empty().then(|| fields(&serde_json::Map::new()));
            empty
                .into_iter()
                .chain(items.iter().map(unusual))
                .chain([another])
                .collect()
        }
        Value::Object(object) => match object.get("records") {
            Some(records) => {
                let mut page = object.clone();
                page.insert("records".to_owned(), unusual(records));
                page.insert("sortKey".to_owned(), Value::Null);
                page.into()
            }
            None => fields(object),
        },
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => body.clone(),
    }
}

/// Runs `O` with an [`unusual`] last reply, and says how the output differs
/// from it, or, for an operation that can pick one template of a schema, from
/// every item of it.
async fn changed_output<O: Operation>(
    params: O::Params,
    mut replies: Vec<(&str, &str, Reply)>,
) -> Option<String> {
    let name = O::SPEC.name;
    if composes_its_output(name, O::SPEC.view) {
        return None;
    }
    let (_, _, last) = replies.last_mut()?;
    let Some(sent) = last.json.as_ref().map(unusual) else {
        return Some(format!("{name}: the last reply is not JSON"));
    };
    *last = reply(&sent);
    let output = match run::<O>(params, replies).await.1 {
        Ok(output) => output.to_string(),
        Err(failure) => failure,
    };
    let items = sent.as_array().filter(|_| name.ends_with("_schema"));
    let templates: Vec<String> = items.into_iter().flatten().map(Value::to_string).collect();
    let sent = sent.to_string();
    (output != sent && !templates.contains(&output))
        .then(|| format!("{name}: {sent} became {output}"))
}

/// Runs `O` and asserts it succeeds after sending exactly `expected`.
async fn check<O: Operation>(
    name: &str,
    params: O::Params,
    replies: Vec<(&str, &str, Reply)>,
    expected: Vec<Request>,
) {
    assert_eq!(O::SPEC.name, name, "the row names another operation");
    assert_eq!(
        O::target(&params).is_some(),
        O::SPEC.policy.needs_confirmation() && size_of::<O::Params>() > 0,
        "{name}: an operation has a target exactly when it is confirmed and takes parameters"
    );
    let (server, output) = run::<O>(params, replies).await;
    for spec in server.requests() {
        route_coverage::assert_reaches(name, spec.method().as_str(), spec.route());
    }
    let sent: Vec<Request> = server
        .requests()
        .iter()
        .map(|spec| Request {
            method: spec.method().to_string(),
            path: spec.path(),
            query: spec.query().to_vec(),
            body: spec.body().cloned(),
        })
        .collect();
    assert_eq!(sent, expected, "{name} sent other requests");
    assert_eq!(output.err(), None, "{name} failed");
}

/// What running every case showed.
#[derive(Default)]
struct Walk {
    /// Every route a case sent.
    routes: SentRoutes,
    /// How each output that is not what Radarr sent differs from it.
    changed: Vec<String>,
}

/// Runs `O`, asserts it succeeds and adds the route of each request to
/// `walk`.
async fn collect<O: Operation>(
    walk: &mut Walk,
    params: O::Params,
    replies: Vec<(&str, &str, Reply)>,
) {
    let (server, output) = run::<O>(params, replies).await;
    assert_eq!(output.err(), None, "{} failed", O::SPEC.name);
    walk.routes.extend(server.requests().iter().map(|spec| {
        let (method, route) = (spec.method().to_string(), spec.route().to_owned());
        (method, route, O::SPEC.name)
    }));
}

/// Declares `send_all`, which runs every case and adds what it shows to
/// `walk`.
macro_rules! send_all {
    ($(
        $op:ty = $params:expr;
        replies [$($verb:ident $route:expr => $reply:expr),* $(,)?];
    )*) => {
        pub(super) async fn send_all(walk: &mut Walk) {
            $(
                let replies = vec![$((stringify!($verb), $route, Reply::from($reply))),*];
                Box::pin(collect::<$op>(walk, $params, replies.clone())).await;
                walk.changed.extend(Box::pin(changed_output::<$op>($params, replies)).await);
            )*
        }
    };
}

/// Declares one test per row, named after its operation, [`ROWS`], the names
/// of every row, and `send_all`.
macro_rules! table {
    ($(
        $name:ident: $op:ty = $params:expr;
        replies [$($verb:ident $route:literal => $reply:expr),* $(,)?];
        sends [$($request:expr),* $(,)?];
    )*) => {
        /// The operation each row checks.
        pub(super) const ROWS: &[&str] = &[$(stringify!($name)),*];

        $(
            #[tokio::test]
            async fn $name() {
                check::<$op>(
                    stringify!($name),
                    $params,
                    vec![$((stringify!($verb), $route, Reply::from($reply))),*],
                    vec![$($request),*],
                )
                .await;
            }
        )*

        send_all! { $($op = $params; replies [$($verb $route => $reply),*];)* }
    };
}

/// Every route the operations send, over every row and every other choice an
/// operation has.
pub(crate) async fn sent_routes() -> SentRoutes {
    walk().await.routes
}

/// Runs every row and every other choice an operation has.
async fn walk() -> Walk {
    let mut walk = Walk::default();
    library::send_all(&mut walk).await;
    activity::send_all(&mut walk).await;
    organizing::send_all(&mut walk).await;
    profiles::send_all(&mut walk).await;
    providers::send_all(&mut walk).await;
    settings::send_all(&mut walk).await;
    host_files::send_all(&mut walk).await;
    system::send_all(&mut walk).await;
    backup::send_all(&mut walk).await;
    logs::send_all(&mut walk).await;
    any_provider::send_all(&mut walk).await;
    any_section::send_all(&mut walk).await;
    any_source::send_all(&mut walk).await;
    walk
}

/// The rows of every area.
const AREAS: &[&[&str]] = &[
    library::ROWS,
    activity::ROWS,
    organizing::ROWS,
    profiles::ROWS,
    providers::ROWS,
    settings::ROWS,
    host_files::ROWS,
    system::ROWS,
    backup::ROWS,
    logs::ROWS,
];

#[tokio::test]
async fn every_operation_returns_exactly_what_radarr_sent() {
    let changed = walk().await.changed;
    assert!(changed.is_empty(), "{}", changed.join("\n"));
}

#[test]
fn every_operation_has_a_row() {
    let rows: BTreeSet<&str> = AREAS.iter().flat_map(|rows| rows.iter().copied()).collect();
    let missing: Vec<&str> = names().filter(|name| !rows.contains(name)).collect();
    assert!(missing.is_empty(), "operations with no row: {missing:?}");
}

#[test]
fn every_row_is_an_operation() {
    let declared: BTreeSet<&str> = names().collect();
    let unknown: Vec<&str> = AREAS
        .iter()
        .flat_map(|rows| rows.iter().copied())
        .filter(|row| !declared.contains(row))
        .collect();
    assert!(unknown.is_empty(), "rows naming no operation: {unknown:?}");
}

mod library {
    use radarr_catalog::ops::movies::{AddMovie, DeleteMovies, ListMovies, UpdateMovie};
    use radarr_catalog::ops::{collections, movie_files, movies};
    use radarr_core::client::{
        AddImportExclusion, DeleteFiles, MoveFiles, MovieFileQuery, MovieListQuery, MovieScope,
    };
    use radarr_core::models::{
        CollectionResource, CollectionUpdateResource, MovieEditorResource, MovieFileResource,
        MovieResource, MovieStatusType,
    };

    use super::*;

    table! {
        list_movies: movies::List = ListMovies {
            query: MovieListQuery { tmdb_id: Some(id(949)), ..MovieListQuery::default() },
            paging: page(2, 2),
        };
        replies [GET "/api/v3/movie" => list()];
        sends [get("/api/v3/movie", &[("tmdbId", "949")])];

        get_movie: movies::Get = id(7);
        replies [GET "/api/v3/movie/{id}" => object()];
        sends [get("/api/v3/movie/7", &[])];

        lookup_movie: movies::Lookup = "heat".to_owned();
        replies [GET "/api/v3/movie/lookup" => list()];
        sends [get("/api/v3/movie/lookup", &[("term", "heat")])];

        add_movie: movies::Create = AddMovie {
            tmdb_id: id(603),
            quality_profile_id: id(4),
            root_folder_path: "/movies".to_owned(),
            monitored: true,
            minimum_availability: MovieStatusType::Released,
            search_for_movie: false,
        };
        replies [
            GET "/api/v3/movie/lookup/tmdb" => shared("movie/the_matrix_lookup"),
            POST "/api/v3/movie" => shared("movie/the_matrix_added"),
        ];
        sends [
            get("/api/v3/movie/lookup/tmdb", &[("tmdbId", "603")]),
            post("/api/v3/movie", &[], json!({
                "tmdbId": 603, "title": "The Matrix", "year": 1999, "qualityProfileId": 4,
                "rootFolderPath": "/movies", "monitored": true,
                "minimumAvailability": "released", "addOptions": { "searchForMovie": false }
            })),
        ];

        update_movie: movies::Update = UpdateMovie {
            id: id(7),
            movie: MovieResource::default(),
            move_files: MoveFiles::Yes,
        };
        replies [PUT "/api/v3/movie/{id}" => object()];
        sends [put("/api/v3/movie/7", &[("moveFiles", "true")], json!({ "id": 7 }))];

        set_movie_monitored: movies::SetMonitored = (id(7), true);
        replies [
            GET "/api/v3/movie/{id}" => reply(&json!({ "id": 7, "monitored": false })),
            PUT "/api/v3/movie/{id}" => reply(&json!({ "id": 7, "monitored": true })),
        ];
        sends [
            get("/api/v3/movie/7", &[]),
            put("/api/v3/movie/7", &[("moveFiles", "false")], json!({ "id": 7, "monitored": true })),
        ];

        delete_movie: movies::Delete = DeleteMovies {
            ids: id(7),
            delete_files: DeleteFiles::Delete,
            add_import_exclusion: AddImportExclusion::No,
        };
        replies [DELETE "/api/v3/movie/{id}" => done()];
        sends [delete(
            "/api/v3/movie/7",
            &[("deleteFiles", "true"), ("addImportExclusion", "false")],
        )];

        bulk_edit_movies: movies::BulkEdit = MovieEditorResource {
            movie_ids: Some(vec![id(1), id(2)]),
            monitored: Some(false),
            ..MovieEditorResource::default()
        };
        replies [PUT "/api/v3/movie/editor" => list()];
        sends [put("/api/v3/movie/editor", &[], json!({ "movieIds": [1, 2], "monitored": false }))];

        bulk_delete_movies: movies::BulkDelete = DeleteMovies {
            ids: vec![id(1), id(2)],
            delete_files: DeleteFiles::Keep,
            add_import_exclusion: AddImportExclusion::Yes,
        };
        replies [DELETE "/api/v3/movie/editor" => done()];
        sends [delete_body(
            "/api/v3/movie/editor",
            json!({ "movieIds": [1, 2], "deleteFiles": false, "addImportExclusion": true }),
        )];

        preview_movie_rename: movies::RenamePreview = vec![id(1), id(2)];
        replies [GET "/api/v3/rename" => list()];
        sends [get("/api/v3/rename", &[("movieId", "1"), ("movieId", "2")])];

        list_movie_alternative_titles: movies::AlternativeTitles = MovieScope {
            movie_id: Some(id(7)),
            movie_metadata_id: Some(3),
        };
        replies [GET "/api/v3/alttitle" => list()];
        sends [get("/api/v3/alttitle", &[("movieId", "7"), ("movieMetadataId", "3")])];

        list_movie_extra_files: movies::ExtraFiles = id(7);
        replies [GET "/api/v3/extrafile" => list()];
        sends [get("/api/v3/extrafile", &[("movieId", "7")])];

        list_movie_credits: movies::Credits = MovieScope::from(id::<radarr_core::models::MovieId>(7));
        replies [GET "/api/v3/credit" => list()];
        sends [get("/api/v3/credit", &[("movieId", "7")])];

        import_movies: movies::Import = vec![MovieResource::default()];
        replies [POST "/api/v3/movie/import" => list()];
        sends [post("/api/v3/movie/import", &[], json!([{}]))];

        list_movie_files: movie_files::List = MovieFileQuery {
            movie_ids: vec![id(1), id(2)],
            ..MovieFileQuery::default()
        };
        replies [GET "/api/v3/moviefile" => list()];
        sends [get("/api/v3/moviefile", &[("movieId", "1"), ("movieId", "2")])];

        get_movie_file: movie_files::Get = id(5);
        replies [GET "/api/v3/moviefile/{id}" => object()];
        sends [get("/api/v3/moviefile/5", &[])];

        update_movie_file: movie_files::Update = (id(5), MovieFileResource::default());
        replies [PUT "/api/v3/moviefile/{id}" => object()];
        sends [put("/api/v3/moviefile/5", &[], json!({ "id": 5 }))];

        bulk_edit_movie_files: movie_files::BulkEdit = vec![MovieFileResource {
            id: Some(id(5)),
            ..MovieFileResource::default()
        }];
        replies [PUT "/api/v3/moviefile/bulk" => list()];
        sends [put("/api/v3/moviefile/bulk", &[], json!([{ "id": 5 }]))];

        delete_movie_file: movie_files::Delete = id(5);
        replies [DELETE "/api/v3/moviefile/{id}" => done()];
        sends [delete("/api/v3/moviefile/5", &[])];

        bulk_delete_movie_files: movie_files::BulkDelete = vec![id(5), id(6)];
        replies [
            GET "/api/v3/moviefile" => reply(&json!([{ "id": 5, "movieId": 1 }, { "id": 6, "movieId": 1 }])),
            DELETE "/api/v3/moviefile/bulk" => done(),
        ];
        sends [
            get("/api/v3/moviefile", &[("movieFileIds", "5"), ("movieFileIds", "6")]),
            delete_body("/api/v3/moviefile/bulk", json!({ "movieFileIds": [5, 6] })),
        ];

        list_collections: collections::List = Some(id(10));
        replies [GET "/api/v3/collection" => list()];
        sends [get("/api/v3/collection", &[("tmdbId", "10")])];

        get_collection: collections::Get = id(2);
        replies [GET "/api/v3/collection/{id}" => object()];
        sends [get("/api/v3/collection/2", &[])];

        update_collection: collections::Update = (id(2), CollectionResource::default());
        replies [PUT "/api/v3/collection/{id}" => object()];
        sends [put("/api/v3/collection/2", &[], json!({ "id": 2 }))];

        bulk_edit_collections: collections::BulkEdit = CollectionUpdateResource {
            collection_ids: Some(vec![id(2)]),
            monitored: Some(true),
            ..CollectionUpdateResource::default()
        };
        replies [PUT "/api/v3/collection" => list()];
        sends [put("/api/v3/collection", &[], json!({ "collectionIds": [2], "monitored": true }))];
    }
}

mod activity {
    use radarr_catalog::ops::blocklist::{self, ListBlocklist};
    use radarr_catalog::ops::calendar::{self, bound};
    use radarr_catalog::ops::commands::{self, ManualImport};
    use radarr_catalog::ops::history::{self, ListHistory};
    use radarr_catalog::ops::queue::{self, ListQueue, RemoveQueueItems};
    use radarr_catalog::ops::releases::{self, GrabRelease};
    use radarr_catalog::ops::wanted::{self, ListWanted};
    use radarr_catalog::ops::{manual_import, parse};
    use radarr_core::client::{CalendarQuery, ManualImportQuery, QueueQuery, QueueRemoval};
    use radarr_core::models::{
        ImportMode, ManualImportFile, ManualImportReprocessResource, MovieHistoryEventType,
    };

    use super::*;

    /// The start of `date`, as the `name` bound of a calendar read.
    #[expect(clippy::unwrap_used, reason = "the rows give valid dates")]
    fn day(name: &'static str, date: &str) -> jiff::Timestamp {
        bound(name, date).unwrap()
    }

    table! {
        list_queue: queue::List = ListQueue {
            query: QueueQuery { movie_ids: vec![id(7)], ..QueueQuery::default() },
            paging: page(1, 25),
        };
        replies [GET "/api/v3/queue" => reply(&json!({ "records": [] }))];
        sends [get("/api/v3/queue", &[("page", "1"), ("pageSize", "25"), ("movieIds", "7")])];

        get_queue_status: queue::Status = ();
        replies [GET "/api/v3/queue/status" => object()];
        sends [get("/api/v3/queue/status", &[])];

        remove_queue_items: queue::Delete = RemoveQueueItems {
            ids: vec![id(4), id(5)],
            removal: QueueRemoval {
                remove_from_client: true,
                blocklist: true,
                skip_redownload: false,
                change_category: None,
            },
        };
        replies [DELETE "/api/v3/queue/bulk" => done()];
        sends [request(
            "DELETE",
            "/api/v3/queue/bulk",
            &[("removeFromClient", "true"), ("blocklist", "true"), ("skipRedownload", "false")],
            Some(json!({ "ids": [4, 5] })),
        )];

        grab_queue_items: queue::Grab = vec![id(4), id(5)];
        replies [POST "/api/v3/queue/grab/bulk" => done()];
        sends [post("/api/v3/queue/grab/bulk", &[], json!({ "ids": [4, 5] }))];

        list_history: history::List = ListHistory {
            event_type: Some(MovieHistoryEventType::Grabbed),
            download_id: Some("abc".to_owned()),
            paging: page(1, 25),
            ..ListHistory::default()
        };
        replies [GET "/api/v3/history" => reply(&json!({ "records": [] }))];
        sends [get(
            "/api/v3/history",
            &[
                ("page", "1"),
                ("pageSize", "25"),
                ("sortKey", "date"),
                ("sortDirection", "descending"),
                ("eventType", "1"),
                ("downloadId", "abc"),
            ],
        )];

        retry_history_item: history::Retry = id(3);
        replies [POST "/api/v3/history/failed/{id}" => done()];
        sends [request("POST", "/api/v3/history/failed/3", &[], None)];

        list_blocklist: blocklist::List = ListBlocklist { movie_id: None, paging: page(2, 10) };
        replies [GET "/api/v3/blocklist" => reply(&json!({ "records": [] }))];
        sends [get(
            "/api/v3/blocklist",
            &[("page", "2"), ("pageSize", "10"), ("sortKey", "date"), ("sortDirection", "descending")],
        )];

        remove_blocklist_item: blocklist::Delete = id(3);
        replies [DELETE "/api/v3/blocklist/{id}" => done()];
        sends [delete("/api/v3/blocklist/3", &[])];

        clear_blocklist: blocklist::Clear = ();
        replies [
            GET "/api/v3/blocklist" => reply(&json!({ "totalRecords": 2, "records": [{ "id": 1 }, { "id": 2 }] })),
            DELETE "/api/v3/blocklist/bulk" => done(),
        ];
        sends [
            get("/api/v3/blocklist", &[("page", "1"), ("pageSize", "250")]),
            delete_body("/api/v3/blocklist/bulk", json!({ "ids": [1, 2] })),
        ];

        list_wanted_missing: wanted::Missing = ListWanted { monitored: Some(true), paging: page(1, 25) };
        replies [GET "/api/v3/wanted/missing" => reply(&json!({ "records": [] }))];
        sends [get("/api/v3/wanted/missing", &[("page", "1"), ("pageSize", "25"), ("monitored", "true")])];

        list_wanted_cutoff: wanted::Cutoff = ListWanted { monitored: Some(true), paging: page(1, 25) };
        replies [GET "/api/v3/wanted/cutoff" => reply(&json!({ "records": [] }))];
        sends [get("/api/v3/wanted/cutoff", &[("page", "1"), ("pageSize", "25"), ("monitored", "true")])];

        list_calendar: calendar::List = CalendarQuery {
            start: Some(day("start", "2026-11-01")),
            end: Some(day("end", "2026-11-08")),
            unmonitored: Some(true),
            tags: vec!["4k".to_owned(), "kids".to_owned()],
        };
        replies [GET "/api/v3/calendar" => list()];
        sends [get(
            "/api/v3/calendar",
            &[
                ("start", "2026-11-01T00:00:00+00:00"),
                ("end", "2026-11-08T00:00:00+00:00"),
                ("unmonitored", "true"),
                ("tags", "4k,kids"),
            ],
        )];

        search_releases: releases::Search = id(7);
        replies [GET "/api/v3/release" => list()];
        sends [get("/api/v3/release", &[("movieId", "7")])];

        grab_release: releases::Grab = GrabRelease { guid: "g".to_owned(), indexer_id: id(2) };
        replies [POST "/api/v3/release" => object()];
        sends [post("/api/v3/release", &[], json!({ "guid": "g", "indexerId": 2 }))];

        parse_title: parse::Title = "Heat.1995.1080p".to_owned();
        replies [GET "/api/v3/parse" => object()];
        sends [get("/api/v3/parse", &[("title", "Heat.1995.1080p")])];

        list_manual_import: manual_import::List = ManualImportQuery {
            folder: Some("/downloads/heat".to_owned()),
            movie_id: Some(id(7)),
            filter_existing_files: Some(true),
            ..ManualImportQuery::default()
        };
        replies [GET "/api/v3/manualimport" => list()];
        sends [get(
            "/api/v3/manualimport",
            &[("folder", "/downloads/heat"), ("movieId", "7"), ("filterExistingFiles", "true")],
        )];

        reprocess_manual_import: manual_import::Reprocess = vec![ManualImportReprocessResource {
            id: Some(1),
            ..ManualImportReprocessResource::default()
        }];
        replies [POST "/api/v3/manualimport" => list()];
        sends [post("/api/v3/manualimport", &[], json!([{ "id": 1 }]))];

        commit_manual_import: commands::CommitManualImport = ManualImport {
            files: vec![ManualImportFile {
                path: Some("/downloads/heat.mkv".to_owned()),
                movie_id: Some(id(5)),
                ..ManualImportFile::default()
            }],
            import_mode: ImportMode::Copy,
        };
        replies [POST "/api/v3/command" => reply(&json!({ "id": 9, "name": "ManualImport", "status": "queued" }))];
        sends [post(
            "/api/v3/command",
            &[],
            json!({
                "name": "ManualImport",
                "files": [{ "path": "/downloads/heat.mkv", "movieId": 5 }],
                "importMode": "copy"
            }),
        )];
    }
}

mod organizing {
    use radarr_catalog::ops::{auto_tagging, tags};
    use radarr_core::models::AutoTaggingResource;

    use super::*;

    table! {
        list_tags: tags::List = ();
        replies [GET "/api/v3/tag" => list()];
        sends [get("/api/v3/tag", &[])];

        get_tag: tags::Get = id(3);
        replies [GET "/api/v3/tag/{id}" => object()];
        sends [get("/api/v3/tag/3", &[])];

        create_tag: tags::Create = "new".to_owned();
        replies [POST "/api/v3/tag" => object()];
        sends [post("/api/v3/tag", &[], json!({ "label": "new" }))];

        update_tag: tags::Update = (id(4), "renamed".to_owned());
        replies [PUT "/api/v3/tag/{id}" => object()];
        sends [put("/api/v3/tag/4", &[], json!({ "id": 4, "label": "renamed" }))];

        delete_tag: tags::Delete = id(4);
        replies [DELETE "/api/v3/tag/{id}" => done()];
        sends [delete("/api/v3/tag/4", &[])];

        list_tag_details: tags::ListDetails = ();
        replies [GET "/api/v3/tag/detail" => list()];
        sends [get("/api/v3/tag/detail", &[])];

        get_tag_details: tags::GetDetails = id(1);
        replies [GET "/api/v3/tag/detail/{id}" => object()];
        sends [get("/api/v3/tag/detail/1", &[])];

        list_auto_tagging: auto_tagging::List = ();
        replies [GET "/api/v3/autotagging" => list()];
        sends [get("/api/v3/autotagging", &[])];

        get_auto_tagging: auto_tagging::Get = id(2);
        replies [GET "/api/v3/autotagging/{id}" => object()];
        sends [get("/api/v3/autotagging/2", &[])];

        create_auto_tagging: auto_tagging::Create = AutoTaggingResource {
            name: Some("kids".to_owned()),
            ..AutoTaggingResource::default()
        };
        replies [POST "/api/v3/autotagging" => object()];
        sends [post("/api/v3/autotagging", &[], json!({ "name": "kids" }))];

        update_auto_tagging: auto_tagging::Update = (id(3), AutoTaggingResource::default());
        replies [PUT "/api/v3/autotagging/{id}" => object()];
        sends [put("/api/v3/autotagging/3", &[], json!({ "id": 3 }))];

        delete_auto_tagging: auto_tagging::Delete = id(3);
        replies [DELETE "/api/v3/autotagging/{id}" => done()];
        sends [delete("/api/v3/autotagging/3", &[])];

        get_auto_tagging_schema: auto_tagging::Schema = ();
        replies [GET "/api/v3/autotagging/schema" => list()];
        sends [get("/api/v3/autotagging/schema", &[])];
    }
}

mod profiles {
    use radarr_catalog::ops::{
        custom_formats, delay_profiles, indexer_flags, languages, quality_definitions,
        quality_profiles, release_profiles,
    };
    use radarr_core::client::IncludeWhenRenaming;

    use super::*;

    table! {
        list_quality_profiles: quality_profiles::List = ();
        replies [GET "/api/v3/qualityprofile" => list()];
        sends [get("/api/v3/qualityprofile", &[])];

        get_quality_profile: quality_profiles::Get = id(2);
        replies [GET "/api/v3/qualityprofile/{id}" => object()];
        sends [get("/api/v3/qualityprofile/2", &[])];

        create_quality_profile: quality_profiles::Create =
            resource(json!({ "name": "New" }));
        replies [POST "/api/v3/qualityprofile" => object()];
        sends [post("/api/v3/qualityprofile", &[], json!({ "name": "New" }))];

        update_quality_profile: quality_profiles::Update =
            (id(3), resource(json!({ "id": 9, "name": "Renamed" })));
        replies [PUT "/api/v3/qualityprofile/{id}" => object()];
        sends [put("/api/v3/qualityprofile/3", &[], json!({ "id": 3, "name": "Renamed" }))];

        delete_quality_profile: quality_profiles::Delete = id(3);
        replies [DELETE "/api/v3/qualityprofile/{id}" => done()];
        sends [delete("/api/v3/qualityprofile/3", &[])];

        get_quality_profile_schema: quality_profiles::Schema = ();
        replies [GET "/api/v3/qualityprofile/schema" => object()];
        sends [get("/api/v3/qualityprofile/schema", &[])];

        list_custom_formats: custom_formats::List = ();
        replies [GET "/api/v3/customformat" => list()];
        sends [get("/api/v3/customformat", &[])];

        get_custom_format: custom_formats::Get = id(4);
        replies [GET "/api/v3/customformat/{id}" => object()];
        sends [get("/api/v3/customformat/4", &[])];

        create_custom_format: custom_formats::Create =
            resource(json!({ "name": "DV" }));
        replies [POST "/api/v3/customformat" => object()];
        sends [post("/api/v3/customformat", &[], json!({ "name": "DV" }))];

        update_custom_format: custom_formats::Update =
            (id(5), resource(json!({ "name": "DV" })));
        replies [PUT "/api/v3/customformat/{id}" => object()];
        sends [put("/api/v3/customformat/5", &[], json!({ "id": 5, "name": "DV" }))];

        delete_custom_format: custom_formats::Delete = id(5);
        replies [DELETE "/api/v3/customformat/{id}" => done()];
        sends [delete("/api/v3/customformat/5", &[])];

        get_custom_format_schema: custom_formats::Schema = ();
        replies [GET "/api/v3/customformat/schema" => list()];
        sends [get("/api/v3/customformat/schema", &[])];

        bulk_edit_custom_formats: custom_formats::BulkEdit =
            (vec![id(1), id(2)], IncludeWhenRenaming::Yes);
        replies [PUT "/api/v3/customformat/bulk" => list()];
        sends [put(
            "/api/v3/customformat/bulk",
            &[],
            json!({ "ids": [1, 2], "includeCustomFormatWhenRenaming": true }),
        )];

        bulk_delete_custom_formats: custom_formats::BulkDelete = vec![id(1), id(2)];
        replies [DELETE "/api/v3/customformat/bulk" => done()];
        sends [delete_body("/api/v3/customformat/bulk", json!({ "ids": [1, 2] }))];

        list_delay_profiles: delay_profiles::List = ();
        replies [GET "/api/v3/delayprofile" => list()];
        sends [get("/api/v3/delayprofile", &[])];

        get_delay_profile: delay_profiles::Get = id(2);
        replies [GET "/api/v3/delayprofile/{id}" => object()];
        sends [get("/api/v3/delayprofile/2", &[])];

        create_delay_profile: delay_profiles::Create =
            resource(json!({ "usenetDelay": 60 }));
        replies [POST "/api/v3/delayprofile" => object()];
        sends [post("/api/v3/delayprofile", &[], json!({ "usenetDelay": 60 }))];

        update_delay_profile: delay_profiles::Update =
            (id(3), resource(json!({ "usenetDelay": 30 })));
        replies [PUT "/api/v3/delayprofile/{id}" => object()];
        sends [put("/api/v3/delayprofile/3", &[], json!({ "id": 3, "usenetDelay": 30 }))];

        delete_delay_profile: delay_profiles::Delete = id(3);
        replies [DELETE "/api/v3/delayprofile/{id}" => done()];
        sends [delete("/api/v3/delayprofile/3", &[])];

        reorder_delay_profile: delay_profiles::Reorder = (id(3), Some(id(2)));
        replies [PUT "/api/v3/delayprofile/reorder/{id}" => list()];
        sends [request("PUT", "/api/v3/delayprofile/reorder/3", &[("after", "2")], None)];

        list_release_profiles: release_profiles::List = ();
        replies [GET "/api/v3/releaseprofile" => list()];
        sends [get("/api/v3/releaseprofile", &[])];

        get_release_profile: release_profiles::Get = id(2);
        replies [GET "/api/v3/releaseprofile/{id}" => object()];
        sends [get("/api/v3/releaseprofile/2", &[])];

        create_release_profile: release_profiles::Create =
            resource(json!({ "name": "x" }));
        replies [POST "/api/v3/releaseprofile" => object()];
        sends [post("/api/v3/releaseprofile", &[], json!({ "name": "x" }))];

        update_release_profile: release_profiles::Update =
            (id(3), resource(json!({ "name": "y" })));
        replies [PUT "/api/v3/releaseprofile/{id}" => object()];
        sends [put("/api/v3/releaseprofile/3", &[], json!({ "id": 3, "name": "y" }))];

        delete_release_profile: release_profiles::Delete = id(3);
        replies [DELETE "/api/v3/releaseprofile/{id}" => done()];
        sends [delete("/api/v3/releaseprofile/3", &[])];

        list_quality_definitions: quality_definitions::List = ();
        replies [GET "/api/v3/qualitydefinition" => list()];
        sends [get("/api/v3/qualitydefinition", &[])];

        get_quality_definition: quality_definitions::Get = id(7);
        replies [GET "/api/v3/qualitydefinition/{id}" => object()];
        sends [get("/api/v3/qualitydefinition/7", &[])];

        get_quality_definition_limits: quality_definitions::Limits = ();
        replies [GET "/api/v3/qualitydefinition/limits" => object()];
        sends [get("/api/v3/qualitydefinition/limits", &[])];

        update_quality_definition: quality_definitions::Update =
            (id(7), resource(json!({ "maxSize": 100.0 })));
        replies [PUT "/api/v3/qualitydefinition/{id}" => object()];
        sends [put("/api/v3/qualitydefinition/7", &[], json!({ "id": 7, "maxSize": 100.0 }))];

        bulk_update_quality_definitions: quality_definitions::BulkUpdate =
            resource(json!([{ "id": 1, "minSize": 1.0 }, { "id": 2 }]));
        replies [PUT "/api/v3/qualitydefinition/update" => list()];
        sends [put(
            "/api/v3/qualitydefinition/update",
            &[],
            json!([{ "id": 1, "minSize": 1.0 }, { "id": 2 }]),
        )];

        list_languages: languages::List = ();
        replies [GET "/api/v3/language" => list()];
        sends [get("/api/v3/language", &[])];

        list_indexer_flags: indexer_flags::List = ();
        replies [GET "/api/v3/indexerflag" => list()];
        sends [get("/api/v3/indexerflag", &[])];
    }
}

mod providers {
    use radarr_catalog::ops::providers::{
        BulkDelete, BulkDeleteProviders, BulkEdit, BulkEditProviders, ByBulkKind, ByKind, Create,
        CreateProvider, Delete, DeleteProvider, Get, GetProvider, GetProviderSchema, List,
        ListProviders, ProviderEdit, Schema, Test, TestAll, TestAllProviders, TestProvider, Update,
        UpdateProvider,
    };
    use radarr_core::providers::{
        DownloadClient, ForceSave, ImportList, Indexer, Metadata, Notification,
    };

    use super::*;

    table! {
        list_indexers: List<Indexer> = ();
        replies [GET "/api/v3/indexer" => list()];
        sends [get("/api/v3/indexer", &[])];

        get_indexer: Get<Indexer> = id(3);
        replies [GET "/api/v3/indexer/{id}" => object()];
        sends [get("/api/v3/indexer/3", &[])];

        get_indexer_schema: Schema<Indexer> = Some("beta".to_owned());
        replies [GET "/api/v3/indexer/schema" => shared("provider_schema/alpha_and_beta")];
        sends [get("/api/v3/indexer/schema", &[])];

        create_indexer: Create<Indexer> =
            (resource(json!({ "name": "new" })), ForceSave::Yes);
        replies [POST "/api/v3/indexer" => object()];
        sends [post("/api/v3/indexer", &[("forceSave", "true")], json!({ "name": "new" }))];

        update_indexer: Update<Indexer> =
            (id(4), resource(json!({ "id": 9, "name": "renamed" })), ForceSave::No);
        replies [PUT "/api/v3/indexer/{id}" => object()];
        sends [put("/api/v3/indexer/4", &[], json!({ "id": 4, "name": "renamed" }))];

        delete_indexer: Delete<Indexer> = id(4);
        replies [DELETE "/api/v3/indexer/{id}" => done()];
        sends [delete("/api/v3/indexer/4", &[])];

        test_indexer: Test<Indexer> = id(4);
        replies [
            GET "/api/v3/indexer/{id}" => reply(&json!({ "id": 4, "name": "a" })),
            POST "/api/v3/indexer/test" => done(),
        ];
        sends [get("/api/v3/indexer/4", &[]), post("/api/v3/indexer/test", &[], json!({ "id": 4, "name": "a" }))];

        test_all_indexers: TestAll<Indexer> = ();
        replies [
            POST "/api/v3/indexer/testall" => shared("provider_test_all_list/one_valid"),
            GET "/api/v3/indexer" => reply(&json!([{ "id": 1, "name": "a" }])),
        ];
        sends [request("POST", "/api/v3/indexer/testall", &[], None), get("/api/v3/indexer", &[])];

        bulk_edit_indexers: BulkEdit<Indexer> = ProviderEdit {
            ids: vec![1, 2],
            enable_rss: Some(false),
            priority: Some(10),
            ..ProviderEdit::default()
        };
        replies [PUT "/api/v3/indexer/bulk" => list()];
        sends [put("/api/v3/indexer/bulk", &[], json!({ "ids": [1, 2], "enableRss": false, "priority": 10 }))];

        bulk_delete_indexers: BulkDelete<Indexer> = vec![id(1), id(2)];
        replies [DELETE "/api/v3/indexer/bulk" => done()];
        sends [delete_body("/api/v3/indexer/bulk", json!({ "ids": [1, 2] }))];

        list_download_clients: List<DownloadClient> = ();
        replies [GET "/api/v3/downloadclient" => list()];
        sends [get("/api/v3/downloadclient", &[])];

        get_download_client: Get<DownloadClient> = id(3);
        replies [GET "/api/v3/downloadclient/{id}" => object()];
        sends [get("/api/v3/downloadclient/3", &[])];

        get_download_client_schema: Schema<DownloadClient> = Some("beta".to_owned());
        replies [GET "/api/v3/downloadclient/schema" => shared("provider_schema/alpha_and_beta")];
        sends [get("/api/v3/downloadclient/schema", &[])];

        create_download_client: Create<DownloadClient> =
            (resource(json!({ "name": "new" })), ForceSave::Yes);
        replies [POST "/api/v3/downloadclient" => object()];
        sends [post("/api/v3/downloadclient", &[("forceSave", "true")], json!({ "name": "new" }))];

        update_download_client: Update<DownloadClient> =
            (id(4), resource(json!({ "id": 9, "name": "renamed" })), ForceSave::No);
        replies [PUT "/api/v3/downloadclient/{id}" => object()];
        sends [put("/api/v3/downloadclient/4", &[], json!({ "id": 4, "name": "renamed" }))];

        delete_download_client: Delete<DownloadClient> = id(4);
        replies [DELETE "/api/v3/downloadclient/{id}" => done()];
        sends [delete("/api/v3/downloadclient/4", &[])];

        test_download_client: Test<DownloadClient> = id(4);
        replies [
            GET "/api/v3/downloadclient/{id}" => reply(&json!({ "id": 4, "name": "a" })),
            POST "/api/v3/downloadclient/test" => done(),
        ];
        sends [get("/api/v3/downloadclient/4", &[]), post("/api/v3/downloadclient/test", &[], json!({ "id": 4, "name": "a" }))];

        test_all_download_clients: TestAll<DownloadClient> = ();
        replies [
            POST "/api/v3/downloadclient/testall" => shared("provider_test_all_list/one_valid"),
            GET "/api/v3/downloadclient" => reply(&json!([{ "id": 1, "name": "a" }])),
        ];
        sends [request("POST", "/api/v3/downloadclient/testall", &[], None), get("/api/v3/downloadclient", &[])];

        bulk_edit_download_clients: BulkEdit<DownloadClient> = ProviderEdit {
            ids: vec![3],
            enable: Some(true),
            remove_failed_downloads: Some(true),
            ..ProviderEdit::default()
        };
        replies [PUT "/api/v3/downloadclient/bulk" => list()];
        sends [put("/api/v3/downloadclient/bulk", &[], json!({ "ids": [3], "enable": true, "removeFailedDownloads": true }))];

        bulk_delete_download_clients: BulkDelete<DownloadClient> = vec![id(1), id(2)];
        replies [DELETE "/api/v3/downloadclient/bulk" => done()];
        sends [delete_body("/api/v3/downloadclient/bulk", json!({ "ids": [1, 2] }))];

        list_import_lists: List<ImportList> = ();
        replies [GET "/api/v3/importlist" => list()];
        sends [get("/api/v3/importlist", &[])];

        get_import_list: Get<ImportList> = id(3);
        replies [GET "/api/v3/importlist/{id}" => object()];
        sends [get("/api/v3/importlist/3", &[])];

        get_import_list_schema: Schema<ImportList> = Some("beta".to_owned());
        replies [GET "/api/v3/importlist/schema" => shared("provider_schema/alpha_and_beta")];
        sends [get("/api/v3/importlist/schema", &[])];

        create_import_list: Create<ImportList> =
            (resource(json!({ "name": "new" })), ForceSave::Yes);
        replies [POST "/api/v3/importlist" => object()];
        sends [post("/api/v3/importlist", &[("forceSave", "true")], json!({ "name": "new" }))];

        update_import_list: Update<ImportList> =
            (id(4), resource(json!({ "id": 9, "name": "renamed" })), ForceSave::No);
        replies [PUT "/api/v3/importlist/{id}" => object()];
        sends [put("/api/v3/importlist/4", &[], json!({ "id": 4, "name": "renamed" }))];

        delete_import_list: Delete<ImportList> = id(4);
        replies [DELETE "/api/v3/importlist/{id}" => done()];
        sends [delete("/api/v3/importlist/4", &[])];

        test_import_list: Test<ImportList> = id(4);
        replies [
            GET "/api/v3/importlist/{id}" => reply(&json!({ "id": 4, "name": "a" })),
            POST "/api/v3/importlist/test" => done(),
        ];
        sends [get("/api/v3/importlist/4", &[]), post("/api/v3/importlist/test", &[], json!({ "id": 4, "name": "a" }))];

        test_all_import_lists: TestAll<ImportList> = ();
        replies [
            POST "/api/v3/importlist/testall" => shared("provider_test_all_list/one_valid"),
            GET "/api/v3/importlist" => reply(&json!([{ "id": 1, "name": "a" }])),
        ];
        sends [request("POST", "/api/v3/importlist/testall", &[], None), get("/api/v3/importlist", &[])];

        bulk_edit_import_lists: BulkEdit<ImportList> = ProviderEdit {
            ids: vec![5],
            enable: Some(false),
            root_folder_path: Some("/movies".to_owned()),
            ..ProviderEdit::default()
        };
        replies [PUT "/api/v3/importlist/bulk" => list()];
        sends [put("/api/v3/importlist/bulk", &[], json!({ "ids": [5], "enabled": false, "rootFolderPath": "/movies" }))];

        bulk_delete_import_lists: BulkDelete<ImportList> = vec![id(1), id(2)];
        replies [DELETE "/api/v3/importlist/bulk" => done()];
        sends [delete_body("/api/v3/importlist/bulk", json!({ "ids": [1, 2] }))];

        list_notifications: List<Notification> = ();
        replies [GET "/api/v3/notification" => list()];
        sends [get("/api/v3/notification", &[])];

        get_notification: Get<Notification> = id(3);
        replies [GET "/api/v3/notification/{id}" => object()];
        sends [get("/api/v3/notification/3", &[])];

        get_notification_schema: Schema<Notification> = Some("beta".to_owned());
        replies [GET "/api/v3/notification/schema" => shared("provider_schema/alpha_and_beta")];
        sends [get("/api/v3/notification/schema", &[])];

        create_notification: Create<Notification> =
            (resource(json!({ "name": "new" })), ForceSave::Yes);
        replies [POST "/api/v3/notification" => object()];
        sends [post("/api/v3/notification", &[("forceSave", "true")], json!({ "name": "new" }))];

        update_notification: Update<Notification> =
            (id(4), resource(json!({ "id": 9, "name": "renamed" })), ForceSave::No);
        replies [PUT "/api/v3/notification/{id}" => object()];
        sends [put("/api/v3/notification/4", &[], json!({ "id": 4, "name": "renamed" }))];

        delete_notification: Delete<Notification> = id(4);
        replies [DELETE "/api/v3/notification/{id}" => done()];
        sends [delete("/api/v3/notification/4", &[])];

        test_notification: Test<Notification> = id(4);
        replies [
            GET "/api/v3/notification/{id}" => reply(&json!({ "id": 4, "name": "a" })),
            POST "/api/v3/notification/test" => done(),
        ];
        sends [get("/api/v3/notification/4", &[]), post("/api/v3/notification/test", &[], json!({ "id": 4, "name": "a" }))];

        test_all_notifications: TestAll<Notification> = ();
        replies [
            POST "/api/v3/notification/testall" => shared("provider_test_all_list/one_valid"),
            GET "/api/v3/notification" => reply(&json!([{ "id": 1, "name": "a" }])),
        ];
        sends [request("POST", "/api/v3/notification/testall", &[], None), get("/api/v3/notification", &[])];

        list_metadata_consumers: List<Metadata> = ();
        replies [GET "/api/v3/metadata" => list()];
        sends [get("/api/v3/metadata", &[])];

        get_metadata_consumer: Get<Metadata> = id(3);
        replies [GET "/api/v3/metadata/{id}" => object()];
        sends [get("/api/v3/metadata/3", &[])];

        get_metadata_consumer_schema: Schema<Metadata> = Some("beta".to_owned());
        replies [GET "/api/v3/metadata/schema" => shared("provider_schema/alpha_and_beta")];
        sends [get("/api/v3/metadata/schema", &[])];

        create_metadata_consumer: Create<Metadata> =
            (resource(json!({ "name": "new" })), ForceSave::Yes);
        replies [POST "/api/v3/metadata" => object()];
        sends [post("/api/v3/metadata", &[("forceSave", "true")], json!({ "name": "new" }))];

        update_metadata_consumer: Update<Metadata> =
            (id(4), resource(json!({ "id": 9, "name": "renamed" })), ForceSave::No);
        replies [PUT "/api/v3/metadata/{id}" => object()];
        sends [put("/api/v3/metadata/4", &[], json!({ "id": 4, "name": "renamed" }))];

        delete_metadata_consumer: Delete<Metadata> = id(4);
        replies [DELETE "/api/v3/metadata/{id}" => done()];
        sends [delete("/api/v3/metadata/4", &[])];

        test_metadata_consumer: Test<Metadata> = id(4);
        replies [
            GET "/api/v3/metadata/{id}" => reply(&json!({ "id": 4, "name": "a" })),
            POST "/api/v3/metadata/test" => done(),
        ];
        sends [get("/api/v3/metadata/4", &[]), post("/api/v3/metadata/test", &[], json!({ "id": 4, "name": "a" }))];

        test_all_metadata_consumers: TestAll<Metadata> = ();
        replies [
            POST "/api/v3/metadata/testall" => shared("provider_test_all_list/one_valid"),
            GET "/api/v3/metadata" => reply(&json!([{ "id": 1, "name": "a" }])),
        ];
        sends [request("POST", "/api/v3/metadata/testall", &[], None), get("/api/v3/metadata", &[])];

        list_providers: ListProviders = ByKind::Notification(());
        replies [GET "/api/v3/notification" => list()];
        sends [get("/api/v3/notification", &[])];

        get_provider: GetProvider = ByKind::Metadata(id(2));
        replies [GET "/api/v3/metadata/{id}" => object()];
        sends [get("/api/v3/metadata/2", &[])];

        get_provider_schema: GetProviderSchema = ByKind::ImportList(None);
        replies [GET "/api/v3/importlist/schema" => list()];
        sends [get("/api/v3/importlist/schema", &[])];

        create_provider: CreateProvider = ByKind::DownloadClient((
            resource(json!({ "name": "sab" })),
            ForceSave::No,
        ));
        replies [POST "/api/v3/downloadclient" => object()];
        sends [post("/api/v3/downloadclient", &[], json!({ "name": "sab" }))];

        update_provider: UpdateProvider = ByKind::Indexer((
            id(7),
            resource(json!({ "name": "nzb" })),
            ForceSave::Yes,
        ));
        replies [PUT "/api/v3/indexer/{id}" => object()];
        sends [put("/api/v3/indexer/7", &[("forceSave", "true")], json!({ "id": 7, "name": "nzb" }))];

        delete_provider: DeleteProvider = ByKind::Notification(id(3));
        replies [DELETE "/api/v3/notification/{id}" => done()];
        sends [delete("/api/v3/notification/3", &[])];

        test_provider: TestProvider = ByKind::Indexer(id(2));
        replies [
            GET "/api/v3/indexer/{id}" => reply(&json!({ "id": 2 })),
            POST "/api/v3/indexer/test" => Canned::status(400).with_json(&json!([
                { "propertyName": "BaseUrl", "errorMessage": "unreachable" }
            ])),
        ];
        sends [get("/api/v3/indexer/2", &[]), post("/api/v3/indexer/test", &[], json!({ "id": 2 }))];

        test_all_providers: TestAllProviders = ByKind::Metadata(());
        replies [POST "/api/v3/metadata/testall" => list()];
        sends [request("POST", "/api/v3/metadata/testall", &[], None)];

        bulk_edit_providers: BulkEditProviders = ByBulkKind::DownloadClient(ProviderEdit {
            ids: vec![1],
            priority: Some(2),
            ..ProviderEdit::default()
        });
        replies [PUT "/api/v3/downloadclient/bulk" => list()];
        sends [put("/api/v3/downloadclient/bulk", &[], json!({ "ids": [1], "priority": 2 }))];

        bulk_delete_providers: BulkDeleteProviders = ByBulkKind::ImportList(vec![id(4)]);
        replies [DELETE "/api/v3/importlist/bulk" => done()];
        sends [delete_body("/api/v3/importlist/bulk", json!({ "ids": [4] }))];
    }
}

mod settings {
    use radarr_catalog::ops::settings::{
        ByPlainSection, BySection, Get, GetConfig, NamingExamples, Set, SetConfig, SetHost,
    };
    use radarr_core::client::NamingExamplesQuery;
    use radarr_core::client::config::{
        DownloadClient, Host, ImportList, Indexer, MediaManagement, Metadata, Naming, Ui,
    };

    use super::*;

    table! {
        get_naming_config: Get<Naming> = ();
        replies [GET "/api/v3/config/naming" => object()];
        sends [get("/api/v3/config/naming", &[])];

        set_naming_config: Set<Naming> = resource(json!({ "id": 1 }));
        replies [PUT "/api/v3/config/naming/{id}" => object()];
        sends [put("/api/v3/config/naming/1", &[], json!({ "id": 1 }))];

        get_naming_config_examples: NamingExamples = NamingExamplesQuery {
            rename_movies: Some(true),
            standard_movie_format: Some("{Movie Title}".to_owned()),
            id: Some(1),
            ..NamingExamplesQuery::default()
        };
        replies [GET "/api/v3/config/naming/examples" => object()];
        sends [get(
            "/api/v3/config/naming/examples",
            &[("renameMovies", "true"), ("standardMovieFormat", "{Movie Title}"), ("id", "1")],
        )];

        get_media_management_config: Get<MediaManagement> = ();
        replies [GET "/api/v3/config/mediamanagement" => object()];
        sends [get("/api/v3/config/mediamanagement", &[])];

        set_media_management_config: Set<MediaManagement> = resource(json!({ "id": 1 }));
        replies [PUT "/api/v3/config/mediamanagement/{id}" => object()];
        sends [put("/api/v3/config/mediamanagement/1", &[], json!({ "id": 1 }))];

        get_indexer_config: Get<Indexer> = ();
        replies [GET "/api/v3/config/indexer" => object()];
        sends [get("/api/v3/config/indexer", &[])];

        set_indexer_config: Set<Indexer> = resource(json!({ "id": 1 }));
        replies [PUT "/api/v3/config/indexer/{id}" => object()];
        sends [put("/api/v3/config/indexer/1", &[], json!({ "id": 1 }))];

        get_download_client_config: Get<DownloadClient> = ();
        replies [GET "/api/v3/config/downloadclient" => object()];
        sends [get("/api/v3/config/downloadclient", &[])];

        set_download_client_config: Set<DownloadClient> = resource(json!({ "id": 1 }));
        replies [PUT "/api/v3/config/downloadclient/{id}" => object()];
        sends [put("/api/v3/config/downloadclient/1", &[], json!({ "id": 1 }))];

        get_import_list_config: Get<ImportList> = ();
        replies [GET "/api/v3/config/importlist" => object()];
        sends [get("/api/v3/config/importlist", &[])];

        set_import_list_config: Set<ImportList> = resource(json!({ "id": 1 }));
        replies [PUT "/api/v3/config/importlist/{id}" => object()];
        sends [put("/api/v3/config/importlist/1", &[], json!({ "id": 1 }))];

        get_metadata_config: Get<Metadata> = ();
        replies [GET "/api/v3/config/metadata" => object()];
        sends [get("/api/v3/config/metadata", &[])];

        set_metadata_config: Set<Metadata> = resource(json!({ "id": 1 }));
        replies [PUT "/api/v3/config/metadata/{id}" => object()];
        sends [put("/api/v3/config/metadata/1", &[], json!({ "id": 1 }))];

        get_host_config: Get<Host> = ();
        replies [GET "/api/v3/config/host" => object()];
        sends [get("/api/v3/config/host", &[])];

        set_host_config: SetHost = resource(json!({ "id": 1, "port": 7878 }));
        replies [PUT "/api/v3/config/host/{id}" => object()];
        sends [put("/api/v3/config/host/1", &[], json!({ "id": 1, "port": 7878 }))];

        get_ui_config: Get<Ui> = ();
        replies [GET "/api/v3/config/ui" => object()];
        sends [get("/api/v3/config/ui", &[])];

        set_ui_config: Set<Ui> = resource(json!({ "id": 1 }));
        replies [PUT "/api/v3/config/ui/{id}" => object()];
        sends [put("/api/v3/config/ui/1", &[], json!({ "id": 1 }))];

        get_config: GetConfig = BySection::Ui(());
        replies [GET "/api/v3/config/ui" => object()];
        sends [get("/api/v3/config/ui", &[])];

        set_config: SetConfig =
            ByPlainSection::MediaManagement(resource(json!({ "id": 1 })));
        replies [PUT "/api/v3/config/mediamanagement/{id}" => object()];
        sends [put("/api/v3/config/mediamanagement/1", &[], json!({ "id": 1 }))];
    }
}

mod host_files {
    use radarr_catalog::ops::exclusions::{self, ListExclusions};
    use radarr_catalog::ops::{filesystem, import_list_movies, remote_path_mappings, root_folders};
    use radarr_core::client::{BrowseQuery, ImportListMoviesQuery};
    use radarr_core::models::{
        ImportListExclusionResource, MovieResource, RemotePathMappingResource,
    };

    use super::*;

    fn exclusion() -> ImportListExclusionResource {
        ImportListExclusionResource {
            tmdb_id: Some(id(949)),
            movie_title: Some("Heat".to_owned()),
            movie_year: Some(1995),
            ..ImportListExclusionResource::default()
        }
    }

    fn mapping() -> RemotePathMappingResource {
        RemotePathMappingResource {
            host: Some("nzb".to_owned()),
            remote_path: Some("/downloads/".to_owned()),
            local_path: Some("/data/downloads/".to_owned()),
            ..RemotePathMappingResource::default()
        }
    }

    table! {
        list_exclusions: exclusions::List = ListExclusions { all: false, paging: page(2, 10) };
        replies [GET "/api/v3/exclusions/paged" => reply(&json!({ "records": [] }))];
        sends [get("/api/v3/exclusions/paged", &[("page", "2"), ("pageSize", "10")])];

        get_exclusion: exclusions::Get = id(4);
        replies [GET "/api/v3/exclusions/{id}" => object()];
        sends [get("/api/v3/exclusions/4", &[])];

        create_exclusion: exclusions::Create = exclusion();
        replies [POST "/api/v3/exclusions" => object()];
        sends [post(
            "/api/v3/exclusions",
            &[],
            json!({ "tmdbId": 949, "movieTitle": "Heat", "movieYear": 1995 }),
        )];

        update_exclusion: exclusions::Update = (id(4), exclusion());
        replies [PUT "/api/v3/exclusions/{id}" => object()];
        sends [put(
            "/api/v3/exclusions/4",
            &[],
            json!({ "id": 4, "tmdbId": 949, "movieTitle": "Heat", "movieYear": 1995 }),
        )];

        delete_exclusion: exclusions::Delete = id(4);
        replies [DELETE "/api/v3/exclusions/{id}" => done()];
        sends [delete("/api/v3/exclusions/4", &[])];

        bulk_create_exclusions: exclusions::BulkCreate = vec![exclusion()];
        replies [POST "/api/v3/exclusions/bulk" => list()];
        sends [post(
            "/api/v3/exclusions/bulk",
            &[],
            json!([{ "tmdbId": 949, "movieTitle": "Heat", "movieYear": 1995 }]),
        )];

        bulk_delete_exclusions: exclusions::BulkDelete = vec![id(4), id(5)];
        replies [DELETE "/api/v3/exclusions/bulk" => done()];
        sends [delete_body("/api/v3/exclusions/bulk", json!({ "ids": [4, 5] }))];

        list_import_list_movies: import_list_movies::List = ImportListMoviesQuery {
            trending: true,
            ..ImportListMoviesQuery::default()
        };
        replies [GET "/api/v3/importlist/movie" => list()];
        sends [get(
            "/api/v3/importlist/movie",
            &[
                ("includeRecommendations", "false"),
                ("includeTrending", "true"),
                ("includePopular", "false"),
            ],
        )];

        create_import_list_movies: import_list_movies::Create = vec![MovieResource {
            tmdb_id: Some(id(949)),
            ..MovieResource::default()
        }];
        replies [POST "/api/v3/importlist/movie" => list()];
        sends [post("/api/v3/importlist/movie", &[], json!([{ "tmdbId": 949 }]))];

        list_root_folders: root_folders::List = ();
        replies [GET "/api/v3/rootfolder" => list()];
        sends [get("/api/v3/rootfolder", &[])];

        get_root_folder: root_folders::Get = id(1);
        replies [GET "/api/v3/rootfolder/{id}" => object()];
        sends [get("/api/v3/rootfolder/1", &[])];

        create_root_folder: root_folders::Create = "/films".to_owned();
        replies [POST "/api/v3/rootfolder" => object()];
        sends [post("/api/v3/rootfolder", &[], json!({ "path": "/films" }))];

        delete_root_folder: root_folders::Delete = id(2);
        replies [DELETE "/api/v3/rootfolder/{id}" => done()];
        sends [delete("/api/v3/rootfolder/2", &[])];

        list_remote_path_mappings: remote_path_mappings::List = ();
        replies [GET "/api/v3/remotepathmapping" => list()];
        sends [get("/api/v3/remotepathmapping", &[])];

        get_remote_path_mapping: remote_path_mappings::Get = id(1);
        replies [GET "/api/v3/remotepathmapping/{id}" => object()];
        sends [get("/api/v3/remotepathmapping/1", &[])];

        create_remote_path_mapping: remote_path_mappings::Create = mapping();
        replies [POST "/api/v3/remotepathmapping" => object()];
        sends [post(
            "/api/v3/remotepathmapping",
            &[],
            json!({ "host": "nzb", "remotePath": "/downloads/", "localPath": "/data/downloads/" }),
        )];

        update_remote_path_mapping: remote_path_mappings::Update = (id(2), mapping());
        replies [PUT "/api/v3/remotepathmapping/{id}" => object()];
        sends [put(
            "/api/v3/remotepathmapping/2",
            &[],
            json!({ "id": 2, "host": "nzb", "remotePath": "/downloads/", "localPath": "/data/downloads/" }),
        )];

        delete_remote_path_mapping: remote_path_mappings::Delete = id(2);
        replies [DELETE "/api/v3/remotepathmapping/{id}" => done()];
        sends [delete("/api/v3/remotepathmapping/2", &[])];

        browse_filesystem: filesystem::Browse = BrowseQuery {
            path: Some("/data".to_owned()),
            include_files: Some(true),
            allow_folders_without_trailing_slashes: None,
        };
        replies [GET "/api/v3/filesystem" => object()];
        sends [get("/api/v3/filesystem", &[("path", "/data"), ("includeFiles", "true")])];

        get_filesystem_type: filesystem::Type = "/data".to_owned();
        replies [GET "/api/v3/filesystem/type" => object()];
        sends [get("/api/v3/filesystem/type", &[("path", "/data")])];

        list_filesystem_media_files: filesystem::MediaFiles = "/data".to_owned();
        replies [GET "/api/v3/filesystem/mediafiles" => list()];
        sends [get("/api/v3/filesystem/mediafiles", &[("path", "/data")])];
    }
}

mod system {
    use radarr_catalog::ops::commands::{self, CommandFilter};
    use radarr_catalog::ops::system;

    use super::*;

    /// The reply of a queued command.
    fn queued() -> Reply {
        shared("command/queued")
    }

    table! {
        get_system_status: system::Status = ();
        replies [GET "/api/v3/system/status" => object()];
        sends [get("/api/v3/system/status", &[])];

        list_health_checks: system::Health = ();
        replies [GET "/api/v3/health" => list()];
        sends [get("/api/v3/health", &[])];

        list_disk_space: system::DiskSpace = ();
        replies [GET "/api/v3/diskspace" => list()];
        sends [get("/api/v3/diskspace", &[])];

        ping_server: system::Ping = ();
        replies [GET "/ping" => done()];
        sends [get("/ping", &[])];

        get_api_info: system::ApiInfo = ();
        replies [GET "/api" => object()];
        sends [get("/api", &[])];

        list_tasks: system::Tasks = ();
        replies [GET "/api/v3/system/task" => list()];
        sends [get("/api/v3/system/task", &[])];

        get_task: system::Task = id(4);
        replies [GET "/api/v3/system/task/{id}" => object()];
        sends [get("/api/v3/system/task/4", &[])];

        restart_server: system::Restart = ();
        replies [POST "/api/v3/system/restart" => object()];
        sends [request("POST", "/api/v3/system/restart", &[], None)];

        shutdown_server: system::Shutdown = ();
        replies [POST "/api/v3/system/shutdown" => object()];
        sends [request("POST", "/api/v3/system/shutdown", &[], None)];

        list_updates: system::Updates = ();
        replies [GET "/api/v3/update" => list()];
        sends [get("/api/v3/update", &[])];

        list_commands: commands::List = CommandFilter::default();
        replies [GET "/api/v3/command" => list()];
        sends [get("/api/v3/command", &[])];

        get_command: commands::Get = id(9);
        replies [GET "/api/v3/command/{id}" => object()];
        sends [get("/api/v3/command/9", &[])];

        cancel_command: commands::Cancel = id(9);
        replies [DELETE "/api/v3/command/{id}" => done()];
        sends [delete("/api/v3/command/9", &[])];

        search_movie: commands::SearchMovies = vec![id(5), id(6)];
        replies [POST "/api/v3/command" => queued()];
        sends [post("/api/v3/command", &[], json!({ "name": "MoviesSearch", "movieIds": [5, 6] }))];

        search_missing: commands::SearchMissing = ();
        replies [POST "/api/v3/command" => queued()];
        sends [post("/api/v3/command", &[], json!({ "name": "MissingMoviesSearch" }))];

        search_cutoff_unmet: commands::SearchCutoff = ();
        replies [POST "/api/v3/command" => queued()];
        sends [post("/api/v3/command", &[], json!({ "name": "CutoffUnmetMoviesSearch" }))];

        refresh_movie: commands::Refresh = Some(id(5));
        replies [POST "/api/v3/command" => queued()];
        sends [post("/api/v3/command", &[], json!({ "name": "RefreshMovie", "movieIds": [5] }))];

        rescan_movie: commands::Rescan = Some(id(5));
        replies [POST "/api/v3/command" => queued()];
        sends [post("/api/v3/command", &[], json!({ "name": "RescanMovie", "movieId": 5 }))];

        rename_files: commands::Rename = id(5);
        replies [POST "/api/v3/command" => queued()];
        sends [post("/api/v3/command", &[], json!({ "name": "RenameMovie", "movieIds": [5] }))];

        sync_rss: commands::RssSync = ();
        replies [POST "/api/v3/command" => queued()];
        sends [post("/api/v3/command", &[], json!({ "name": "RssSync" }))];

        run_command: commands::Run =
            ("DownloadedMoviesScan".to_owned(), Some(json!({ "path": "/downloads" })));
        replies [POST "/api/v3/command" => queued()];
        sends [post(
            "/api/v3/command",
            &[],
            json!({ "name": "DownloadedMoviesScan", "path": "/downloads" }),
        )];
    }
}

mod backup {
    use std::path::PathBuf;

    use radarr_catalog::ops::backups;

    use super::*;

    /// A temporary directory.
    #[expect(clippy::unwrap_used, reason = "the test machine has a temp directory")]
    fn directory() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    /// A backup archive written into `dir`.
    #[expect(clippy::unwrap_used, reason = "a fresh temp directory is writable")]
    fn archive(dir: &tempfile::TempDir) -> PathBuf {
        let path = dir.path().join("radarr_backup.zip");
        std::fs::write(&path, b"archive").unwrap();
        path
    }

    table! {
        list_backups: backups::List = ();
        replies [GET "/api/v3/system/backup" => list()];
        sends [get("/api/v3/system/backup", &[])];

        delete_backup: backups::Delete = id(1);
        replies [DELETE "/api/v3/system/backup/{id}" => done()];
        sends [delete("/api/v3/system/backup/1", &[])];

        restore_backup: backups::Restore = id(1);
        replies [POST "/api/v3/system/backup/restore/{id}" => object()];
        sends [request("POST", "/api/v3/system/backup/restore/1", &[], None)];

        restore_backup_archive: backups::RestoreArchive = archive(&directory());
        replies [POST "/api/v3/system/backup/restore/upload" => object()];
        sends [request("POST", "/api/v3/system/backup/restore/upload", &[], None)];
    }
}

mod logs {
    use radarr_catalog::ops::logs::{self, ListLogs, LogSource, ReadLogFile};
    use radarr_core::client::LogQuery;
    use radarr_core::models::LogLevel;

    use super::*;

    table! {
        list_logs: logs::List = ListLogs {
            query: LogQuery { level: Some(LogLevel::Warn) },
            paging: page(2, 10),
        };
        replies [GET "/api/v3/log" => reply(&json!({ "records": [] }))];
        sends [get("/api/v3/log", &[("page", "2"), ("pageSize", "10"), ("level", "warn")])];

        list_log_files: logs::Files = LogSource::Update;
        replies [GET "/api/v3/log/file/update" => list()];
        sends [get("/api/v3/log/file/update", &[])];

        get_log_file: logs::File = ReadLogFile {
            source: LogSource::App,
            filename: Some("radarr.txt".to_owned()),
            tail: Some(1),
        };
        replies [GET "/api/v3/log/file/{filename}" => Canned::ok().text("one\ntwo\n")];
        sends [get("/api/v3/log/file/radarr.txt", &[])];
    }
}

/// The `_provider` operations on every kind.
mod any_provider {
    use radarr_catalog::ops::providers::{
        BulkDeleteProviders, BulkEditProviders, ByBulkKind, ByKind, CreateProvider, DeleteProvider,
        GetProvider, GetProviderSchema, ListProviders, ProviderEdit, TestAllProviders,
        TestProvider, UpdateProvider,
    };
    use radarr_core::models::ApplyTags;
    use radarr_core::providers::ForceSave;

    use super::*;

    /// The cases of one kind, whose routes start with `$path`.
    macro_rules! kind {
        ($module:ident, $kind:ident, $path:literal) => {
            mod $module {
                use super::*;

                send_all! {
                    ListProviders = ByKind::$kind(());
                    replies [GET $path => list()];
                    GetProvider = ByKind::$kind(id(1));
                    replies [GET concat!($path, "/{id}") => object()];
                    GetProviderSchema = ByKind::$kind(None);
                    replies [GET concat!($path, "/schema") => list()];
                    CreateProvider = ByKind::$kind((resource(json!({})), ForceSave::No));
                    replies [POST $path => object()];
                    UpdateProvider = ByKind::$kind((id(1), resource(json!({})), ForceSave::No));
                    replies [PUT concat!($path, "/{id}") => object()];
                    DeleteProvider = ByKind::$kind(id(1));
                    replies [DELETE concat!($path, "/{id}") => done()];
                    TestProvider = ByKind::$kind(id(1));
                    replies [
                        GET concat!($path, "/{id}") => reply(&json!({ "id": 1 })),
                        POST concat!($path, "/test") => done(),
                    ];
                    TestAllProviders = ByKind::$kind(());
                    replies [
                        POST concat!($path, "/testall") => shared("provider_test_all_list/one_valid"),
                        GET $path => list(),
                    ];
                }
            }
        };
    }

    /// The bulk cases of one kind, whose route is `$path`.
    macro_rules! bulk_kind {
        ($module:ident, $kind:ident, $path:literal) => {
            mod $module {
                use super::*;

                send_all! {
                    BulkEditProviders = ByBulkKind::$kind(ProviderEdit {
                        ids: vec![1],
                        tags: Some(vec![id(2)]),
                        apply_tags: Some(ApplyTags::Add),
                        ..ProviderEdit::default()
                    });
                    replies [PUT $path => list()];
                    BulkDeleteProviders = ByBulkKind::$kind(vec![id(1)]);
                    replies [DELETE $path => done()];
                }
            }
        };
    }

    kind!(indexer, Indexer, "/api/v3/indexer");
    kind!(download_client, DownloadClient, "/api/v3/downloadclient");
    kind!(import_list, ImportList, "/api/v3/importlist");
    kind!(notification, Notification, "/api/v3/notification");
    kind!(metadata, Metadata, "/api/v3/metadata");
    bulk_kind!(indexer_bulk, Indexer, "/api/v3/indexer/bulk");
    bulk_kind!(
        download_client_bulk,
        DownloadClient,
        "/api/v3/downloadclient/bulk"
    );
    bulk_kind!(import_list_bulk, ImportList, "/api/v3/importlist/bulk");

    pub(super) async fn send_all(walk: &mut Walk) {
        indexer::send_all(walk).await;
        download_client::send_all(walk).await;
        import_list::send_all(walk).await;
        notification::send_all(walk).await;
        metadata::send_all(walk).await;
        indexer_bulk::send_all(walk).await;
        download_client_bulk::send_all(walk).await;
        import_list_bulk::send_all(walk).await;
    }
}

/// `get_config` and `set_config` on every section.
mod any_section {
    use radarr_catalog::ops::settings::{ByPlainSection, BySection, GetConfig, SetConfig};

    use super::*;

    send_all! {
        GetConfig = BySection::Naming(());
        replies [GET "/api/v3/config/naming" => object()];
        GetConfig = BySection::MediaManagement(());
        replies [GET "/api/v3/config/mediamanagement" => object()];
        GetConfig = BySection::Indexer(());
        replies [GET "/api/v3/config/indexer" => object()];
        GetConfig = BySection::DownloadClient(());
        replies [GET "/api/v3/config/downloadclient" => object()];
        GetConfig = BySection::ImportList(());
        replies [GET "/api/v3/config/importlist" => object()];
        GetConfig = BySection::Metadata(());
        replies [GET "/api/v3/config/metadata" => object()];
        GetConfig = BySection::Host(());
        replies [GET "/api/v3/config/host" => object()];
        GetConfig = BySection::Ui(());
        replies [GET "/api/v3/config/ui" => object()];
        SetConfig = ByPlainSection::Naming(resource(json!({ "id": 1 })));
        replies [PUT "/api/v3/config/naming/{id}" => object()];
        SetConfig = ByPlainSection::MediaManagement(resource(json!({ "id": 1 })));
        replies [PUT "/api/v3/config/mediamanagement/{id}" => object()];
        SetConfig = ByPlainSection::Indexer(resource(json!({ "id": 1 })));
        replies [PUT "/api/v3/config/indexer/{id}" => object()];
        SetConfig = ByPlainSection::DownloadClient(resource(json!({ "id": 1 })));
        replies [PUT "/api/v3/config/downloadclient/{id}" => object()];
        SetConfig = ByPlainSection::ImportList(resource(json!({ "id": 1 })));
        replies [PUT "/api/v3/config/importlist/{id}" => object()];
        SetConfig = ByPlainSection::Metadata(resource(json!({ "id": 1 })));
        replies [PUT "/api/v3/config/metadata/{id}" => object()];
        SetConfig = ByPlainSection::Ui(resource(json!({ "id": 1 })));
        replies [PUT "/api/v3/config/ui/{id}" => object()];
    }
}

/// The reads that take one of several routes, and the queue calls on one item.
mod any_source {
    use radarr_catalog::ops::blocklist::{self, ListBlocklist};
    use radarr_catalog::ops::exclusions::{self, ListExclusions};
    use radarr_catalog::ops::history::{self, ListHistory};
    use radarr_catalog::ops::logs::{self, LogSource, ReadLogFile};
    use radarr_catalog::ops::queue::{self, RemoveQueueItems};
    use radarr_core::client::QueueRemoval;

    use super::*;

    /// A listing of one log file.
    fn one_file() -> Reply {
        reply(&json!([{ "filename": "radarr.txt" }]))
    }

    send_all! {
        history::List = ListHistory { movie_id: Some(id(7)), ..ListHistory::default() };
        replies [GET "/api/v3/history/movie" => list()];
        blocklist::List = ListBlocklist { movie_id: Some(id(7)), ..ListBlocklist::default() };
        replies [GET "/api/v3/blocklist/movie" => list()];
        exclusions::List = ListExclusions { all: true, ..ListExclusions::default() };
        replies [GET "/api/v3/exclusions" => list()];
        queue::Delete = RemoveQueueItems { ids: vec![id(4)], removal: QueueRemoval::default() };
        replies [DELETE "/api/v3/queue/{id}" => done()];
        queue::Grab = vec![id(4)];
        replies [POST "/api/v3/queue/grab/{id}" => done()];
        logs::Files = LogSource::App;
        replies [GET "/api/v3/log/file" => list()];
        logs::File = ReadLogFile { source: LogSource::App, ..ReadLogFile::default() };
        replies [
            GET "/api/v3/log/file" => one_file(),
            GET "/api/v3/log/file/{filename}" => Canned::ok().text("one\n"),
        ];
        logs::File = ReadLogFile { source: LogSource::Update, ..ReadLogFile::default() };
        replies [
            GET "/api/v3/log/file/update" => one_file(),
            GET "/api/v3/log/file/update/{filename}" => Canned::ok().text("one\n"),
        ];
    }
}
