//! Round-trip tests for the models' flattened `extra` catch-all map.

use std::collections::BTreeMap;

use crate::common;
use radarr_core::Method;
use radarr_core::client::MoveFiles;
use radarr_core::client::config;
use radarr_core::models;
use radarr_core::testing::{Canned, InMemory};
use serde_json::{Value, json};

/// A quality profile carrying only keys the models type: a plain item, and a
/// group item with a quality item nested in its `items`.
const QUALITY_PROFILE_TYPED: &str = r#"{"id":4,"name":"HD-1080p","upgradeAllowed":true,"cutoff":1000,"items":[{"quality":{"id":1,"name":"SDTV","source":"tv","resolution":480,"modifier":"none"},"items":[],"allowed":false},{"id":1000,"name":"WEB 1080p","items":[{"quality":{"id":3,"name":"WEBDL-1080p","source":"webdl","resolution":1080,"modifier":"none"},"items":[],"allowed":true}],"allowed":true}],"minFormatScore":0,"cutoffFormatScore":0,"minUpgradeFormatScore":1,"formatItems":[],"language":{"id":1,"name":"English"}}"#;

/// The media-management config singleton carrying only typed keys.
const MEDIA_MANAGEMENT_TYPED: &str = r#"{"id":1,"autoUnmonitorPreviouslyDownloadedMovies":false,"recycleBin":"","recycleBinCleanupDays":7,"downloadPropersAndRepacks":"preferAndUpgrade","createEmptyMovieFolders":false,"deleteEmptyFolders":false,"fileDate":"none","rescanAfterRefresh":"always","autoRenameFolders":false,"pathsDefaultStatic":false,"setPermissionsLinux":false,"chmodFolder":"755","chownGroup":"","skipFreeSpaceCheckWhenImporting":false,"minimumFreeSpaceWhenImporting":100,"copyUsingHardlinks":true,"useScriptImport":false,"scriptImportPath":"","importExtraFiles":false,"extraFileExtensions":"srt,nfo","enableMediaInfo":true}"#;

/// A library movie carrying only typed keys, with nested `images`, `ratings`
/// and `collection` objects.
const MOVIE_TYPED: &str = r#"{"id":12,"title":"The Matrix","originalTitle":"The Matrix","originalLanguage":{"id":1,"name":"English"},"sortTitle":"matrix","status":"released","overview":"A hacker learns the truth about his reality.","images":[{"coverType":"poster","url":"/MediaCover/12/poster.jpg","remoteUrl":"https://image.tmdb.org/t/p/original/poster.jpg"}],"year":1999,"path":"/movies/The Matrix (1999)","qualityProfileId":4,"hasFile":false,"monitored":true,"minimumAvailability":"released","isAvailable":true,"runtime":136,"imdbId":"tt0133093","tmdbId":603,"titleSlug":"603","rootFolderPath":"/movies","genres":["Action","Science Fiction"],"tags":[1],"added":"2024-03-01T12:00:00Z","ratings":{"imdb":{"votes":2100000,"value":8.7,"type":"user"}},"collection":{"title":"The Matrix Collection","tmdbId":2344}}"#;

/// `QUALITY_PROFILE_TYPED` as the typed fields alone serialize it, so an empty `extra`
/// adds no keys.
const QUALITY_PROFILE_GOLDEN: &str = r#"{"id":4,"name":"HD-1080p","upgradeAllowed":true,"cutoff":1000,"items":[{"quality":{"id":1,"name":"SDTV","source":"tv","resolution":480,"modifier":"none"},"items":[],"allowed":false},{"id":1000,"name":"WEB 1080p","items":[{"quality":{"id":3,"name":"WEBDL-1080p","source":"webdl","resolution":1080,"modifier":"none"},"items":[],"allowed":true}],"allowed":true}],"minFormatScore":0,"cutoffFormatScore":0,"minUpgradeFormatScore":1,"formatItems":[],"language":{"id":1,"name":"English"}}"#;

/// `MEDIA_MANAGEMENT_TYPED` as the typed fields alone serialize it, so an empty `extra`
/// adds no keys.
const MEDIA_MANAGEMENT_GOLDEN: &str = r#"{"id":1,"autoUnmonitorPreviouslyDownloadedMovies":false,"recycleBin":"","recycleBinCleanupDays":7,"downloadPropersAndRepacks":"preferAndUpgrade","createEmptyMovieFolders":false,"deleteEmptyFolders":false,"fileDate":"none","rescanAfterRefresh":"always","autoRenameFolders":false,"pathsDefaultStatic":false,"setPermissionsLinux":false,"chmodFolder":"755","chownGroup":"","skipFreeSpaceCheckWhenImporting":false,"minimumFreeSpaceWhenImporting":100,"copyUsingHardlinks":true,"useScriptImport":false,"scriptImportPath":"","importExtraFiles":false,"extraFileExtensions":"srt,nfo","enableMediaInfo":true}"#;

/// `MOVIE_TYPED` as the typed fields alone serialize it, so an empty `extra`
/// adds no keys.
const MOVIE_GOLDEN: &str = r#"{"id":12,"title":"The Matrix","originalTitle":"The Matrix","originalLanguage":{"id":1,"name":"English"},"sortTitle":"matrix","status":"released","overview":"A hacker learns the truth about his reality.","images":[{"coverType":"poster","url":"/MediaCover/12/poster.jpg","remoteUrl":"https://image.tmdb.org/t/p/original/poster.jpg"}],"year":1999,"path":"/movies/The Matrix (1999)","qualityProfileId":4,"hasFile":false,"monitored":true,"minimumAvailability":"released","isAvailable":true,"runtime":136,"imdbId":"tt0133093","tmdbId":603,"titleSlug":"603","rootFolderPath":"/movies","genres":["Action","Science Fiction"],"tags":[1],"added":"2024-03-01T12:00:00Z","ratings":{"imdb":{"votes":2100000,"value":8.7,"type":"user"}},"collection":{"title":"The Matrix Collection","tmdbId":2344}}"#;

/// Deserializes `fixture` as `T` and serializes it straight back.
#[expect(
    clippy::unwrap_used,
    reason = "the fixtures are valid models that serialize back"
)]
fn reserialize<T>(fixture: &str) -> String
where
    T: serde::de::DeserializeOwned + serde::Serialize,
{
    let model: T = serde_json::from_str(fixture).unwrap();
    serde_json::to_string(&model).unwrap()
}

#[test]
fn quality_profile_typed_only_output_is_unchanged() {
    let out = reserialize::<models::QualityProfileResource>(QUALITY_PROFILE_TYPED);
    assert_eq!(out, QUALITY_PROFILE_GOLDEN);
    assert!(!out.contains("\"extra\""));
}

#[test]
fn media_management_typed_only_output_is_unchanged() {
    let out = reserialize::<models::MediaManagementConfigResource>(MEDIA_MANAGEMENT_TYPED);
    assert_eq!(out, MEDIA_MANAGEMENT_GOLDEN);
    assert!(!out.contains("\"extra\""));
}

#[test]
fn movie_typed_only_output_is_unchanged() {
    let out = reserialize::<models::MovieResource>(MOVIE_TYPED);
    assert_eq!(out, MOVIE_GOLDEN);
    assert!(!out.contains("\"extra\""));
}

/// Inserts `key: value` into the object at JSON `pointer` within `body`.
#[expect(
    clippy::unwrap_used,
    reason = "callers point at objects the typed fixtures hold"
)]
fn insert_at(body: &mut Value, pointer: &str, key: &str, value: Value) {
    body.pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .unwrap()
        .insert(key.to_owned(), value);
}

/// The quality profile GET body: [`QUALITY_PROFILE_TYPED`] plus a distinct
/// unknown key on the profile, a plain item, a group item, and the quality
/// item nested in that group's `items`.
#[expect(clippy::unwrap_used, reason = "the typed fixture is valid JSON")]
fn quality_profile_body() -> Value {
    let mut body = serde_json::from_str(QUALITY_PROFILE_TYPED).unwrap();
    insert_at(
        &mut body,
        "",
        "profileFutureSetting",
        json!({ "mode": "strict", "threshold": 3 }),
    );
    insert_at(&mut body, "/items/0", "plainItemFutureFlag", json!(true));
    insert_at(&mut body, "/items/1", "groupFutureFlag", json!("grouped"));
    insert_at(
        &mut body,
        "/items/1/items/0",
        "nestedItemFutureFlag",
        json!([7, 8]),
    );
    body
}

/// Where [`quality_profile_body`] put its unknown keys.
const QUALITY_PROFILE_UNKNOWN: &[&str] = &[
    "/profileFutureSetting",
    "/items/0/plainItemFutureFlag",
    "/items/1/groupFutureFlag",
    "/items/1/items/0/nestedItemFutureFlag",
];

/// The media-management GET body: [`MEDIA_MANAGEMENT_TYPED`] plus an
/// unknown top-level key.
#[expect(clippy::unwrap_used, reason = "the typed fixture is valid JSON")]
fn media_management_body() -> Value {
    let mut body = serde_json::from_str(MEDIA_MANAGEMENT_TYPED).unwrap();
    insert_at(&mut body, "", "futureImportMode", json!("atomic"));
    body
}

/// Where [`media_management_body`] put its unknown keys.
const MEDIA_MANAGEMENT_UNKNOWN: &[&str] = &["/futureImportMode"];

/// The movie GET body: [`MOVIE_TYPED`] plus an unknown top-level key and an
/// unknown key inside an `images` item.
#[expect(clippy::unwrap_used, reason = "the typed fixture is valid JSON")]
fn movie_body() -> Value {
    let mut body = serde_json::from_str(MOVIE_TYPED).unwrap();
    insert_at(
        &mut body,
        "",
        "futureMovieField",
        json!({ "source": "tmdb", "score": 42 }),
    );
    insert_at(&mut body, "/images/0", "futureCoverField", json!("4k"));
    body
}

/// Where [`movie_body`] put its unknown keys.
const MOVIE_UNKNOWN: &[&str] = &["/futureMovieField", "/images/0/futureCoverField"];

/// Mounts a `verb` mock on `route` that answers with `body`.
#[expect(clippy::unwrap_used, reason = "callers pass literal HTTP method names")]
fn mount(server: &InMemory, verb: &str, route: &str, body: &Value) {
    let method = Method::from_bytes(verb.as_bytes()).unwrap();
    server.respond(method, route, Canned::json(body));
}

/// The JSON body of the single PUT request `server` received.
fn put_body(server: &InMemory) -> Value {
    let requests = server.requests();
    let puts: Vec<_> = requests
        .iter()
        .filter(|request| request.method() == Method::PUT)
        .collect();
    assert_eq!(puts.len(), 1, "exactly one PUT");
    puts.first()
        .and_then(|request| request.body().cloned())
        .unwrap_or_default()
}

/// Asserts each unknown key in `pointers` sits in `sent` where it sat in
/// `original`, with the same value.
fn assert_unknown_keys_kept(sent: &Value, original: &Value, pointers: &[&str]) {
    for pointer in pointers {
        let expected = original.pointer(pointer);
        assert!(expected.is_some(), "{pointer} is not in the original body");
        assert_eq!(sent.pointer(pointer), expected, "{pointer}");
    }
}

#[tokio::test]
async fn quality_profile_get_then_update_keeps_unknown_keys() {
    let server = InMemory::new();
    let body = quality_profile_body();
    mount(&server, "GET", "/api/v3/qualityprofile/4", &body);
    mount(&server, "PUT", "/api/v3/qualityprofile/4", &body);
    let client = common::client(&server);

    let mut profile = client
        .quality_profiles()
        .get(common::id(4))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(serde_json::to_value(&profile).unwrap(), body);
    profile.upgrade_allowed = Some(false);
    client
        .quality_profiles()
        .update(common::id(4), profile)
        .await
        .unwrap();

    let sent = put_body(&server);
    assert_unknown_keys_kept(&sent, &body, QUALITY_PROFILE_UNKNOWN);
    assert_eq!(sent["upgradeAllowed"], json!(false));
    let mut expected = body;
    insert_at(&mut expected, "", "upgradeAllowed", json!(false));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn quality_profile_from_body_update_keeps_unknown_keys() {
    let server = InMemory::new();
    let body = quality_profile_body();
    mount(&server, "PUT", "/api/v3/qualityprofile/4", &body);

    let profile: models::QualityProfileResource = serde_json::from_value(body.clone()).unwrap();
    common::client(&server)
        .quality_profiles()
        .update(common::id(4), profile)
        .await
        .unwrap();

    let sent = put_body(&server);
    assert_unknown_keys_kept(&sent, &body, QUALITY_PROFILE_UNKNOWN);
    assert_eq!(sent, body);
}

#[tokio::test]
async fn media_management_get_then_set_keeps_unknown_keys() {
    let server = InMemory::new();
    let body = media_management_body();
    mount(&server, "GET", "/api/v3/config/mediamanagement", &body);
    mount(&server, "PUT", "/api/v3/config/mediamanagement/1", &body);
    let client = common::client(&server);

    let mut cfg = client
        .config()
        .get::<config::MediaManagement>()
        .await
        .unwrap()
        .into_inner();
    assert_eq!(serde_json::to_value(&cfg).unwrap(), body);
    cfg.recycle_bin_cleanup_days = Some(14);
    client
        .config()
        .set::<config::MediaManagement>(cfg)
        .await
        .unwrap();

    let sent = put_body(&server);
    assert_unknown_keys_kept(&sent, &body, MEDIA_MANAGEMENT_UNKNOWN);
    assert_eq!(sent["recycleBinCleanupDays"], json!(14));
    let mut expected = body;
    insert_at(&mut expected, "", "recycleBinCleanupDays", json!(14));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn media_management_from_body_set_keeps_unknown_keys() {
    let server = InMemory::new();
    let body = media_management_body();
    mount(&server, "PUT", "/api/v3/config/mediamanagement/1", &body);

    let cfg: models::MediaManagementConfigResource = serde_json::from_value(body.clone()).unwrap();
    common::client(&server)
        .config()
        .set::<config::MediaManagement>(cfg)
        .await
        .unwrap();

    let sent = put_body(&server);
    assert_unknown_keys_kept(&sent, &body, MEDIA_MANAGEMENT_UNKNOWN);
    assert_eq!(sent, body);
}

#[tokio::test]
async fn movie_get_then_update_keeps_unknown_keys() {
    let server = InMemory::new();
    let body = movie_body();
    mount(&server, "GET", "/api/v3/movie/12", &body);
    mount(&server, "PUT", "/api/v3/movie/12", &body);
    let client = common::client(&server);

    let mut movie = client
        .movies()
        .get(common::id(12))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(serde_json::to_value(&movie).unwrap(), body);
    movie.monitored = Some(false);
    client
        .movies()
        .update(common::id(12), movie, MoveFiles::No)
        .await
        .unwrap();

    let sent = put_body(&server);
    assert_unknown_keys_kept(&sent, &body, MOVIE_UNKNOWN);
    assert_eq!(sent["monitored"], json!(false));
    let mut expected = body;
    insert_at(&mut expected, "", "monitored", json!(false));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn movie_from_body_update_keeps_unknown_keys() {
    let server = InMemory::new();
    let body = movie_body();
    mount(&server, "PUT", "/api/v3/movie/12", &body);

    let movie: models::MovieResource = serde_json::from_value(body.clone()).unwrap();
    common::client(&server)
        .movies()
        .update(common::id(12), movie, MoveFiles::No)
        .await
        .unwrap();

    let sent = put_body(&server);
    assert_unknown_keys_kept(&sent, &body, MOVIE_UNKNOWN);
    assert_eq!(sent, body);
}

#[tokio::test]
async fn import_list_movie_add_resends_list_only_keys() {
    // Shaped like one import-list movie row: typed movie keys plus the
    // list-only keys `MovieResource` does not type.
    let item = json!({
        "title": "Dune: Part Two",
        "originalTitle": "Dune: Part Two",
        "originalLanguage": { "id": 1, "name": "English" },
        "status": "released",
        "overview": "Paul Atreides unites with the Fremen.",
        "images": [{
            "coverType": "poster",
            "remoteUrl": "https://image.tmdb.org/t/p/original/dune2.jpg"
        }],
        "year": 2024,
        "runtime": 166,
        "imdbId": "tt15239678",
        "tmdbId": 693_134,
        "genres": ["Science Fiction", "Adventure"],
        "ratings": { "tmdb": { "votes": 6000, "value": 8.2, "type": "user" } },
        "isExisting": false,
        "isExcluded": false,
        "isTrending": true,
        "lists": [1, 3],
        "collection": {
            "title": "Dune Collection",
            "tmdbId": 726_871,
            "movies": [
                { "tmdbId": 438_631, "imdbId": "tt1160419", "title": "Dune", "year": 2021 },
                { "tmdbId": 693_134, "imdbId": "tt15239678", "title": "Dune: Part Two", "year": 2024 }
            ]
        }
    });
    let movie: models::MovieResource = serde_json::from_value(item.clone()).unwrap();
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/importlist/movie",
        Canned::status(200).with_json(&serde_json::json!([])),
    );

    common::client(&server)
        .import_list_movies()
        .create(vec![movie])
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    let sent: Value = requests[0].body().cloned().unwrap();
    for key in [
        "isExisting",
        "isExcluded",
        "isTrending",
        "lists",
        "collection",
    ] {
        assert_eq!(sent[0][key], item[key], "{key}");
    }
    assert_eq!(
        sent[0]["collection"]["movies"],
        item["collection"]["movies"]
    );
    assert_eq!(sent, json!([item]));
}

/// The name of the `pub struct` in `source` whose `#[derive(..)]` includes
/// `Serialize, Deserialize`.
fn serde_struct(source: &str) -> Option<&str> {
    // Tracks whether the attribute block directly above the current line
    // carries a serde derive.
    let mut serde_derive = false;
    for line in source.lines() {
        if let Some(declared) = line.strip_prefix("pub struct ")
            && serde_derive
        {
            return declared.split(|c: char| !c.is_alphanumeric()).next();
        }
        if line.starts_with("#[derive(") {
            serde_derive = line.contains("Serialize, Deserialize");
        } else if !line.starts_with("#[") && !line.starts_with("///") {
            serde_derive = false;
        }
    }
    None
}

/// The source of each file that declares a serde model, by the model's name.
#[expect(clippy::unwrap_used, reason = "the crate's sources are readable")]
pub(crate) fn serde_models() -> BTreeMap<String, String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/models");
    let mut models = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let file = entry.unwrap().path();
        if file.extension().is_none_or(|ext| ext != "rs")
            || file
                .file_name()
                .is_some_and(|name| name == "unknown_fields.rs")
        {
            continue;
        }
        let source = std::fs::read_to_string(&file).unwrap();
        if let Some(model) = serde_struct(&source) {
            models.insert(model.to_owned(), source);
        }
    }
    models
}

#[test]
fn every_serde_model_declares_extra() {
    // Compared with all whitespace removed, so rustfmt's line breaks inside
    // the attribute don't matter.
    const DECLARATION: &str = r#"#[serde(flatten,default,skip_serializing_if="models::UnknownFields::is_empty")]pubextra:models::UnknownFields,"#;

    let models = serde_models();
    for (model, source) in &models {
        let compact: String = source.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            compact.contains(DECLARATION),
            "{model}: missing the extra field under its serde attribute"
        );
    }
    assert_eq!(
        serde_struct(include_str!("../../src/models/log_level.rs")),
        None,
        "LogLevel is an enum, not a serde model"
    );
    assert!(!models.contains_key("LogLevel"));
    assert_eq!(models.len(), 105, "serde models: {:?}", models.keys());
}

#[test]
fn a_zero_id_reference_on_a_movie_decodes_as_absent() {
    let movie: models::MovieResource = serde_json::from_value(json!({
        "id": 5,
        "qualityProfileId": 0,
        "movieFileId": 0,
        "tmdbId": 603
    }))
    .unwrap();
    assert_eq!(movie.id.map(i32::from), Some(5));
    assert_eq!(movie.quality_profile_id, None);
    assert_eq!(movie.movie_file_id, None);
    assert_eq!(
        serde_json::to_value(&movie).unwrap(),
        json!({ "id": 5, "tmdbId": 603 })
    );
}

#[test]
fn null_and_missing_fields_decode_alike_and_are_never_sent() {
    let from_null: models::TagResource =
        serde_json::from_value(json!({ "id": 1, "label": null })).unwrap();
    let from_missing: models::TagResource = serde_json::from_value(json!({ "id": 1 })).unwrap();
    assert_eq!(from_null, from_missing);
    assert_eq!(
        serde_json::to_value(&from_null).unwrap(),
        json!({ "id": 1 })
    );
}
