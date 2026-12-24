//! Offline integration tests for provider create, update, bulk edit and bulk
//! delete on [`RadarrClient`](radarr_core::RadarrClient) against an in-memory Radarr.

use crate::common;

use radarr_core::Error;
use radarr_core::Method;
use radarr_core::models::{
    ApplyTags, DownloadClientBulkResource, ImportListBulkResource, IndexerBulkResource,
    IndexerResource, MovieStatusType,
};
use radarr_core::providers::{DownloadClient, ImportList, Indexer};
use radarr_core::testing::{Canned, InMemory};

/// True for a JSON body that is an object without an `id` key.
fn body_has_no_id(body: &serde_json::Value) -> bool {
    body.is_object() && body.get("id").is_none()
}

/// A configured provider as `GET /{kind}/{id}` returns it: one secret field
/// (`secret_name`, with privacy `privacy`) holding a synthetic credential,
/// two normal fields, and a `futureSetting` key the typed model omits.
fn provider_json(id: i32, secret_name: &str, privacy: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "name": "Synthetic Provider",
        "implementation": "Synthetic",
        "configContract": "SyntheticSettings",
        "futureSetting": 7,
        "fields": [
            {"name": secret_name, "value": "synthetic-secret-3f9a", "privacy": privacy},
            {"name": "baseUrl", "value": "https://example.test", "privacy": "normal"},
            {"name": "categories", "value": [2000, 2010], "privacy": "normal"}
        ],
        "tags": []
    })
}

fn updated_provider_json(secret_name: &str, privacy: &str) -> serde_json::Value {
    let mut body = provider_json(5, secret_name, privacy);
    if let Some(name) = body.get_mut("name") {
        *name = serde_json::json!("Server normalized provider");
    }
    body
}

/// The same provider as a caller would submit it for create: no id.
fn new_provider_json(secret_name: &str, privacy: &str) -> serde_json::Value {
    let mut body = provider_json(0, secret_name, privacy);
    if let Some(body) = body.as_object_mut() {
        body.remove("id");
    }
    body
}

/// Starts a server that answers any request, which the test then asserts
/// never came.
fn server_expecting_no_request() -> InMemory {
    let server = InMemory::new();
    server.fallback(Canned::ok());
    server
}

/// Generates the create/update tests shared by all five provider kinds.
macro_rules! provider_write_tests {
    (
        $module:ident,
        path: $path:literal,
        model: $model:ty,
        kind: $kind:ty,
        noun: $noun:literal,
        secret: ($secret_name:literal, $privacy:literal) $(,)?
    ) => {
        mod $module {
            use super::*;

            fn resource(id: Option<i32>) -> $model {
                let mut resource: $model =
                    serde_json::from_value(new_provider_json($secret_name, $privacy)).unwrap();
                resource.id = id.map(common::id);
                resource
            }

            #[tokio::test]
            async fn create_clears_id_and_omits_force_save() {
                let server = InMemory::new();
                server.respond(Method::POST, concat!("/api/v3/", $path), Canned::status(201).with_json(&provider_json(12, $secret_name, $privacy)));

                // A stray id on the input is cleared before sending.
                let created = common::client(&server)
                    .providers::<$kind>().create(resource(Some(99)), radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap();
                assert_eq!(created.id, Some(common::id(12)));
                assert_eq!(created, serde_json::from_value::<$model>(provider_json(12, $secret_name, $privacy)).unwrap());
                common::assert_query(&server, "POST", concat!("/api/v3/", $path), &[]);
                common::assert_query_param(&server, &Method::POST, concat!("/api/v3/", $path), "forceSave", None);
                assert!(common::sent_to(&server, &Method::POST, concat!("/api/v3/", $path)).iter().all(|request| request.body().is_some_and(body_has_no_id)));
                common::assert_body(&server, &Method::POST, concat!("/api/v3/", $path), &new_provider_json($secret_name, $privacy));
                common::assert_partial_body(&server, &Method::POST, concat!("/api/v3/", $path), &serde_json::json!({
                        "name": "Synthetic Provider",
                        "fields": [{"name": $secret_name, "value": "synthetic-secret-3f9a"}]
                    }));
                common::assert_count(&server, &Method::POST, concat!("/api/v3/", $path), 1);
            }

            #[tokio::test]
            async fn create_sends_force_save_when_set() {
                let server = InMemory::new();
                server.respond(Method::POST, concat!("/api/v3/", $path), Canned::status(201).with_json(&provider_json(12, $secret_name, $privacy)));

                let created = common::client(&server)
                    .providers::<$kind>().create(resource(None), radarr_core::providers::ForceSave::Yes)
                    .await
                    .unwrap();
                assert_eq!(created.id, Some(common::id(12)));
                assert_eq!(created, serde_json::from_value::<$model>(provider_json(12, $secret_name, $privacy)).unwrap());
                common::assert_query(&server, "POST", concat!("/api/v3/", $path), &[("forceSave", "true")]);
                common::assert_query_param(&server, &Method::POST, concat!("/api/v3/", $path), "forceSave", Some("true"));
                assert!(common::sent_to(&server, &Method::POST, concat!("/api/v3/", $path)).iter().all(|request| request.body().is_some_and(body_has_no_id)));
                common::assert_body(&server, &Method::POST, concat!("/api/v3/", $path), &new_provider_json($secret_name, $privacy));
                common::assert_count(&server, &Method::POST, concat!("/api/v3/", $path), 1);
            }

            #[tokio::test]
            async fn update_puts_to_the_body_id() {
                let server = InMemory::new();
                server.respond(Method::PUT, concat!("/api/v3/", $path, "/5"), Canned::status(202).with_json(&updated_provider_json($secret_name, $privacy)));

                let updated = common::client(&server)
                    .providers::<$kind>().update(resource(Some(5)), radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap();
                assert_eq!(updated.id, Some(common::id(5)));
                assert_eq!(updated, serde_json::from_value::<$model>(updated_provider_json($secret_name, $privacy)).unwrap());
                common::assert_query(&server, "PUT", concat!("/api/v3/", $path, "/5"), &[]);
                common::assert_query_param(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), "forceSave", None);
                common::assert_body(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), &provider_json(5, $secret_name, $privacy));
                common::assert_count(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), 1);
            }

            #[tokio::test]
            async fn update_sends_force_save_when_set() {
                let server = InMemory::new();
                server.respond(Method::PUT, concat!("/api/v3/", $path, "/5"), Canned::status(202).with_json(&updated_provider_json($secret_name, $privacy)));

                let updated = common::client(&server)
                    .providers::<$kind>().update(resource(Some(5)), radarr_core::providers::ForceSave::Yes)
                    .await
                    .unwrap();
                assert_eq!(updated.id, Some(common::id(5)));
                assert_eq!(updated, serde_json::from_value::<$model>(updated_provider_json($secret_name, $privacy)).unwrap());
                common::assert_query(&server, "PUT", concat!("/api/v3/", $path, "/5"), &[("forceSave", "true")]);
                common::assert_query_param(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), "forceSave", Some("true"));
                common::assert_body(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), &provider_json(5, $secret_name, $privacy));
                common::assert_count(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), 1);
            }

            #[tokio::test]
            async fn update_without_id_sends_nothing() {
                let server = InMemory::new();
                server.fallback(Canned::status(202));

                let err = common::client(&server)
                    .providers::<$kind>().update(resource(None), radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                assert!(
                    matches!(err, Error::InvalidInput { .. }),
                    "unexpected error: {err:?}"
                );
                assert_eq!(server.requests(), []);
            }

            #[tokio::test]
            async fn update_sends_the_stored_secret_placeholder_beside_changed_settings() {
                let server = InMemory::new();
                server.respond(Method::PUT, concat!("/api/v3/", $path, "/5"), Canned::status(202).with_json(&updated_provider_json($secret_name, $privacy)));
                let mut body = provider_json(5, $secret_name, $privacy);
                body["fields"][0]["value"] = serde_json::json!("********");
                body["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
                let resource: $model = serde_json::from_value(body.clone()).unwrap();

                common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap();
                common::assert_body(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), &body);
                assert_eq!(server.requests().len(), 1);
            }

            /// A provider to create whose secret is Radarr's placeholder.
            fn placeholder_resource() -> $model {
                let mut body = new_provider_json($secret_name, $privacy);
                *body.pointer_mut("/fields/0/value").unwrap() = serde_json::json!("********");
                serde_json::from_value(body).unwrap()
            }

            #[tokio::test]
            async fn create_with_a_placeholder_secret_names_it_and_sends_nothing() {
                let server = InMemory::new();
                server.fallback(Canned::status(201));

                let err = common::client(&server)
                    .providers::<$kind>().create(placeholder_resource(), radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                let Error::Refused { message, keys } = err else {
                    panic!("unexpected error: {err:?}");
                };
                    assert_eq!(keys, [$secret_name]);
                    for value in ["synthetic-secret-3f9a", "example.test"] {
                        assert!(!message.contains(value));
                        assert!(keys.iter().all(|key| !key.contains(value)));
                    }
                    assert!(message.contains($secret_name), "message: {message}");
                    assert!(message.contains("fill in the real value"), "message: {message}");
                assert_eq!(server.requests(), []);
            }

            #[tokio::test]
            async fn round_trip_keeps_unknown_keys() {
                let server = InMemory::new();
                let mut stored = provider_json(5, $secret_name, $privacy);
                stored["fields"][1]["futureFieldHint"] = serde_json::json!("kept-hint");
                server.respond(Method::GET, concat!("/api/v3/", $path, "/5"), Canned::status(200).with_json(&stored));
                server.respond(Method::PUT, concat!("/api/v3/", $path, "/5"), Canned::status(202).with_json(&updated_provider_json($secret_name, $privacy)));

                let client = common::client(&server);
                let fetched = client.providers::<$kind>().get(common::id(5)).await.unwrap();
                let updated = client.providers::<$kind>().update(fetched, radarr_core::providers::ForceSave::No).await.unwrap();
                assert_eq!(updated, serde_json::from_value::<$model>(updated_provider_json($secret_name, $privacy)).unwrap());
                common::assert_query(&server, "GET", concat!("/api/v3/", $path, "/5"), &[]);
                common::assert_query(&server, "PUT", concat!("/api/v3/", $path, "/5"), &[]);
                common::assert_count(&server, &Method::GET, concat!("/api/v3/", $path, "/5"), 1);
                common::assert_body(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), &stored.clone());
                common::assert_count(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), 1);
            }

            #[tokio::test]
            async fn messages_name_the_noun() {
                let server = server_expecting_no_request();
                let client = common::client(&server);

                let err = client
                    .providers::<$kind>()
                    .update(resource(None), radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                match err {
                    Error::InvalidInput { message, .. } => assert_eq!(
                        message,
                        concat!($noun, " has no id; cannot target the update")
                    ),
                    other => panic!("unexpected error: {other:?}"),
                }

                let err = client
                    .providers::<$kind>()
                    .create(placeholder_resource(), radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                match err {
                    Error::Refused { message, .. } => assert!(
                        message.starts_with(concat!("cannot create ", $noun, ": ")),
                        "message: {message}"
                    ),
                    other => panic!("unexpected error: {other:?}"),
                }
                assert_eq!(server.requests(), []);
            }
        }
    };
}

provider_write_tests!(
    indexer,
    path: "indexer",
    model: IndexerResource,
    kind: Indexer,
    noun: "indexer",
    secret: ("apiKey", "apiKey"),
);

provider_write_tests!(
    download_client,
    path: "downloadclient",
    model: radarr_core::models::DownloadClientResource,
    kind: DownloadClient,
    noun: "download client",
    secret: ("password", "password"),
);

provider_write_tests!(
    import_list,
    path: "importlist",
    model: radarr_core::models::ImportListResource,
    kind: ImportList,
    noun: "import list",
    secret: ("apiKey", "apiKey"),
);

provider_write_tests!(
    notification,
    path: "notification",
    model: radarr_core::models::NotificationResource,
    kind: radarr_core::providers::Notification,
    noun: "notification",
    secret: ("apiKey", "apiKey"),
);

provider_write_tests!(
    metadata,
    path: "metadata",
    model: radarr_core::models::MetadataResource,
    kind: radarr_core::providers::Metadata,
    noun: "metadata consumer",
    secret: ("password", "password"),
);

#[tokio::test]
async fn create_with_an_unnamed_placeholder_field_names_its_index() {
    let server = InMemory::new();
    server.fallback(Canned::status(201));

    let indexer: IndexerResource = serde_json::from_value(serde_json::json!({
        "name": "Synthetic Provider",
        "fields": [
            {"name": "baseUrl", "value": "https://example.test"},
            {"value": "********"}
        ]
    }))
    .unwrap();
    let err = common::client(&server)
        .providers::<Indexer>()
        .create(indexer, radarr_core::providers::ForceSave::No)
        .await
        .unwrap_err();
    let Error::Refused { message, keys } = err else {
        panic!("unexpected error: {err:?}");
    };
    assert_eq!(keys, ["fields[1]"]);
    assert!(message.contains("fields[1]"), "message: {message}");
    assert!(!message.contains("baseUrl"), "message: {message}");
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn create_refusal_names_every_placeholder_field() {
    let server = InMemory::new();
    server.fallback(Canned::status(201));

    let client: radarr_core::models::DownloadClientResource =
        serde_json::from_value(serde_json::json!({
            "name": "Synthetic Provider",
            "fields": [
                {"name": "apiKey", "value": "********", "privacy": "apiKey"},
                {"name": "host", "value": "example.test", "privacy": "normal"},
                {"name": "password", "value": "********", "privacy": "password"},
                {"value": "********"}
            ]
        }))
        .unwrap();
    let err = common::client(&server)
        .providers::<DownloadClient>()
        .create(client, radarr_core::providers::ForceSave::No)
        .await
        .unwrap_err();
    let Error::Refused { message, keys } = err else {
        panic!("unexpected error: {err:?}");
    };
    assert_eq!(keys, ["apiKey", "password", "fields[3]"]);
    assert!(message.contains("apiKey"), "message: {message}");
    assert!(message.contains("password"), "message: {message}");
    assert!(message.contains("fields[3]"), "message: {message}");
    assert!(!message.contains("host"), "message: {message}");
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn create_validation_failure_is_api_error_with_raw_body() {
    let body = r#"[{"propertyName":"BaseUrl","errorMessage":"Unable to connect to indexer","attemptedValue":"https://example.test","severity":"error"}]"#;
    let server = InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/indexer",
        Canned::status(400)
            .header("content-type", "application/json")
            .text(body),
    );

    let indexer = serde_json::from_value(new_provider_json("apiKey", "apiKey")).unwrap();
    let err = common::client(&server)
        .providers::<Indexer>()
        .create(indexer, radarr_core::providers::ForceSave::No)
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("unexpected error: {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert_eq!(message, body);
    common::assert_query(&server, "POST", "/api/v3/indexer", &[]);
    common::assert_body(
        &server,
        &Method::POST,
        "/api/v3/indexer",
        &new_provider_json("apiKey", "apiKey"),
    );
    common::assert_count(&server, &Method::POST, "/api/v3/indexer", 1);
}

#[tokio::test]
async fn update_keeps_unknown_top_level_fields() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/downloadclient/5",
        Canned::status(200).with_json(&provider_json(5, "password", "password")),
    );
    server.respond(
        Method::PUT,
        "/api/v3/downloadclient/5",
        Canned::status(202).with_json(&updated_provider_json("password", "password")),
    );

    let client = common::client(&server);
    let fetched = client
        .providers::<DownloadClient>()
        .get(common::id(5))
        .await
        .unwrap();
    let updated = client
        .providers::<DownloadClient>()
        .update(fetched, radarr_core::providers::ForceSave::No)
        .await
        .unwrap();
    assert_eq!(
        updated,
        serde_json::from_value::<radarr_core::models::DownloadClientResource>(
            updated_provider_json("password", "password")
        )
        .unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/downloadclient/5", &[]);
    common::assert_query(&server, "PUT", "/api/v3/downloadclient/5", &[]);
    common::assert_partial_body(
        &server,
        &Method::PUT,
        "/api/v3/downloadclient/5",
        &serde_json::json!({"futureSetting": 7}),
    );
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/downloadclient/5",
        &provider_json(5, "password", "password"),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/downloadclient/5", 1);
}

#[tokio::test]
async fn indexer_bulk_edit_sends_camel_case_body_and_parses_the_array() {
    let server = InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/indexer/bulk",
        Canned::status(202).with_json(&serde_json::json!([
            provider_json(1, "apiKey", "apiKey"),
            provider_json(2, "apiKey", "apiKey")
        ])),
    );

    let edit = IndexerBulkResource {
        ids: Some(vec![common::id(1), common::id(2)]),
        tags: Some(vec![common::id(5)]),
        apply_tags: Some(ApplyTags::Replace),
        enable_rss: Some(false),
        enable_interactive_search: Some(true),
        ..IndexerBulkResource::default()
    };
    let updated = common::client(&server)
        .providers::<Indexer>()
        .bulk_edit(edit)
        .await
        .unwrap();
    let ids: Vec<_> = updated.iter().map(|i| i.id.map(i32::from)).collect();
    assert_eq!(ids, vec![Some(1), Some(2)]);
    assert_eq!(
        updated,
        serde_json::from_value::<Vec<IndexerResource>>(serde_json::json!([
            provider_json(1, "apiKey", "apiKey"),
            provider_json(2, "apiKey", "apiKey")
        ]))
        .unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/indexer/bulk", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/indexer/bulk",
        &serde_json::json!({
            "ids": [1, 2],
            "tags": [5],
            "applyTags": "replace",
            "enableRss": false,
            "enableInteractiveSearch": true
        }),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/indexer/bulk", 1);
}

#[tokio::test]
async fn download_client_bulk_edit_sends_camel_case_body_and_parses_the_array() {
    let server = InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/downloadclient/bulk",
        Canned::status(202).with_json(&serde_json::json!([provider_json(
            3, "password", "password"
        )])),
    );

    let edit = DownloadClientBulkResource {
        ids: Some(vec![common::id(3)]),
        tags: Some(vec![common::id(5)]),
        apply_tags: Some(ApplyTags::Add),
        remove_completed_downloads: Some(true),
        ..DownloadClientBulkResource::default()
    };
    let updated = common::client(&server)
        .providers::<DownloadClient>()
        .bulk_edit(edit)
        .await
        .unwrap();
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].id, Some(common::id(3)));
    assert_eq!(
        updated,
        serde_json::from_value::<Vec<radarr_core::models::DownloadClientResource>>(
            serde_json::json!([provider_json(3, "password", "password")])
        )
        .unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/downloadclient/bulk", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/downloadclient/bulk",
        &serde_json::json!({
            "ids": [3],
            "tags": [5],
            "applyTags": "add",
            "removeCompletedDownloads": true
        }),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/downloadclient/bulk", 1);
}

#[tokio::test]
async fn import_list_bulk_edit_sends_camel_case_body_and_parses_the_array() {
    let server = InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/importlist/bulk",
        Canned::status(202).with_json(&serde_json::json!([
            provider_json(4, "apiKey", "apiKey"),
            provider_json(6, "apiKey", "apiKey")
        ])),
    );

    let edit = ImportListBulkResource {
        ids: Some(vec![common::id(4), common::id(6)]),
        tags: Some(vec![]),
        apply_tags: Some(ApplyTags::Remove),
        enable_auto: Some(false),
        root_folder_path: Some("/movies".to_string()),
        quality_profile_id: Some(common::id(2)),
        minimum_availability: Some(MovieStatusType::Released),
        ..ImportListBulkResource::default()
    };
    let updated = common::client(&server)
        .providers::<ImportList>()
        .bulk_edit(edit)
        .await
        .unwrap();
    let ids: Vec<_> = updated.iter().map(|l| l.id.map(i32::from)).collect();
    assert_eq!(ids, vec![Some(4), Some(6)]);
    assert_eq!(
        updated,
        serde_json::from_value::<Vec<radarr_core::models::ImportListResource>>(serde_json::json!(
            [
                provider_json(4, "apiKey", "apiKey"),
                provider_json(6, "apiKey", "apiKey")
            ]
        ))
        .unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/importlist/bulk", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/importlist/bulk",
        &serde_json::json!({
            "ids": [4, 6],
            "tags": [],
            "applyTags": "remove",
            "enableAuto": false,
            "rootFolderPath": "/movies",
            "qualityProfileId": 2,
            "minimumAvailability": "released"
        }),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/importlist/bulk", 1);
}

#[tokio::test]
async fn indexer_bulk_delete_sends_only_ids() {
    let server = InMemory::new();
    server.respond(Method::DELETE, "/api/v3/indexer/bulk", Canned::status(200));

    common::client(&server)
        .providers::<Indexer>()
        .bulk_delete(vec![common::id(1), common::id(2)])
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/indexer/bulk", &[]);
    common::assert_body(
        &server,
        &Method::DELETE,
        "/api/v3/indexer/bulk",
        &serde_json::json!({"ids": [1, 2]}),
    );
    common::assert_count(&server, &Method::DELETE, "/api/v3/indexer/bulk", 1);
}

#[tokio::test]
async fn download_client_bulk_delete_sends_only_ids() {
    let server = InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/downloadclient/bulk",
        Canned::status(200),
    );

    common::client(&server)
        .providers::<DownloadClient>()
        .bulk_delete(vec![common::id(3)])
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/downloadclient/bulk", &[]);
    common::assert_body(
        &server,
        &Method::DELETE,
        "/api/v3/downloadclient/bulk",
        &serde_json::json!({"ids": [3]}),
    );
    common::assert_count(&server, &Method::DELETE, "/api/v3/downloadclient/bulk", 1);
}

#[tokio::test]
async fn import_list_bulk_delete_sends_only_ids() {
    let server = InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/importlist/bulk",
        Canned::status(200),
    );

    common::client(&server)
        .providers::<ImportList>()
        .bulk_delete(vec![common::id(4), common::id(6)])
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/importlist/bulk", &[]);
    common::assert_body(
        &server,
        &Method::DELETE,
        "/api/v3/importlist/bulk",
        &serde_json::json!({"ids": [4, 6]}),
    );
    common::assert_count(&server, &Method::DELETE, "/api/v3/importlist/bulk", 1);
}
