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

/// Asserts that `err` is the local refusal of a guarded key in an `extra` map,
/// naming each of `labels` but none of `absent`, and that `server` received no
/// request at all.
fn assert_extra_key_refused(server: &InMemory, err: Error, labels: &[&str], absent: &[&str]) {
    assert!(
        matches!(err, Error::Refused { .. }),
        "unexpected error: {err:?}"
    );
    if let Error::Refused { message, keys } = err {
        assert_eq!(keys, labels);
        for label in labels {
            assert!(message.contains(label), "{label} not in message: {message}");
        }
        assert!(
            message.contains("duplicates a typed field"),
            "message: {message}"
        );
        for value in absent {
            assert!(!message.contains(value), "{value} in message: {message}");
            assert!(keys.iter().all(|key| !key.contains(value)));
        }
    }
    assert_eq!(server.requests(), []);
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
                assert_eq!(server.requests(), []);
            }

            #[tokio::test]
            async fn redacted_secret_is_sent_as_the_mask_on_update() {
                let server = InMemory::new();
                server.respond(Method::GET, concat!("/api/v3/", $path, "/5"), Canned::status(200).with_json(&provider_json(5, $secret_name, $privacy)));
                let mut expected_body = provider_json(5, $secret_name, $privacy);
                expected_body["fields"][0]["value"] = serde_json::json!("********");
                server.respond(Method::PUT, concat!("/api/v3/", $path, "/5"), Canned::status(202).with_json(&updated_provider_json($secret_name, $privacy)));

                let client = common::client(&server);
                let fetched = common::shown(&client.providers::<$kind>().get(common::id(5)).await.unwrap()).unwrap();
                let updated = client.providers::<$kind>().update(fetched, radarr_core::providers::ForceSave::No).await.unwrap();
                assert_eq!(updated, serde_json::from_value::<$model>(updated_provider_json($secret_name, $privacy)).unwrap());
                common::assert_query(&server, "GET", concat!("/api/v3/", $path, "/5"), &[]);
                common::assert_query(&server, "PUT", concat!("/api/v3/", $path, "/5"), &[]);
                common::assert_body(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), &expected_body);
                common::assert_partial_body(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), &serde_json::json!({
                        "fields": [{"name": $secret_name, "value": "********"}]
                    }));
                common::assert_count(&server, &Method::PUT, concat!("/api/v3/", $path, "/5"), 1);
                // Once to fetch it, once by the update to check the kept mask.
                assert_stored(&server, 2);
            }

            /// The provider as `GET /{kind}/5` returns it: Radarr masks the
            /// secret on every read.
            fn stored_json() -> serde_json::Value {
                let mut stored = provider_json(5, $secret_name, $privacy);
                *stored.pointer_mut("/fields/0/value").unwrap() = serde_json::json!("********");
                stored
            }

            /// Queues the stored-provider GET.
            fn mount_stored(server: &InMemory) {
                server.respond(Method::GET, concat!("/api/v3/", $path, "/5"), Canned::json(&stored_json()));
            }

            /// Asserts the stored-provider GET came `times` times.
            fn assert_stored(server: &InMemory, times: usize) {
                common::assert_count(server, &Method::GET, concat!("/api/v3/", $path, "/5"), times);
            }

            /// Queues the PUT and returns `body` as the PUT must send it.
            fn mount_put(server: &InMemory, body: &$model) -> serde_json::Value {
                server.respond(Method::PUT, concat!("/api/v3/", $path, "/5"), Canned::status(202).with_json(&updated_provider_json($secret_name, $privacy)));
                serde_json::to_value(body).unwrap()
            }

            /// Asserts the PUT came `times` times, each with exactly `body`.
            fn assert_put(server: &InMemory, body: &serde_json::Value, times: usize) {
                let route = concat!("/api/v3/", $path, "/5");
                common::assert_count(server, &Method::PUT, route, times);
                if times > 0 {
                    common::assert_body(server, &Method::PUT, route, body);
                }
            }

            /// Applies `change` to the stored provider as fetched, mask kept,
            /// and expects the update to be refused with no PUT, naming the
            /// secret and `changed_key` but no field value.
            async fn assert_refused(change: impl FnOnce(&mut serde_json::Value), changed_key: &str) {
                let server = InMemory::new();
                mount_stored(&server);
                server.fallback(Canned::status(202));

                let mut body = stored_json();
                change(&mut body);
                let resource: $model = serde_json::from_value(body).unwrap();
                let err = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                let Error::Refused { message, keys } = err else {
                    panic!("unexpected error: {err:?}");
                };
                    let expected_keys: Vec<_> = std::iter::once($secret_name)
                        .chain(changed_key.split(", "))
                        .collect();
                    assert_eq!(keys, expected_keys);
                    assert!(
                        message.contains(&format!("{} ({changed_key})", $secret_name)),
                        "message: {message}"
                    );
                    assert!(
                        message.contains("send the real secret value"),
                        "message: {message}"
                    );
                    for value in [
                        "********",
                        "synthetic-secret-3f9a",
                        "example.test",
                        "2000",
                        "Synthetic",
                        "Torznab",
                    ] {
                        assert!(!message.contains(value), "{value} in message: {message}");
                        assert!(keys.iter().all(|key| !key.contains(value)));
                    }
                common::assert_query(&server, "GET", concat!("/api/v3/", $path, "/5"), &[]);
                assert_stored(&server, 1);
                assert!(server.requests().iter().all(|request| request.method() != Method::PUT));
            }

            #[tokio::test]
            async fn update_without_mask_makes_no_get_and_sends_the_body_unchanged() {
                let server = InMemory::new();
                mount_stored(&server);
                let mut body = provider_json(5, $secret_name, $privacy);
                body["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
                let resource: $model = serde_json::from_value(body).unwrap();
                let expected_put = mount_put(&server, &resource);

                let updated = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap();
                assert_eq!(updated, serde_json::from_value::<$model>(updated_provider_json($secret_name, $privacy)).unwrap());
                common::assert_query(&server, "PUT", concat!("/api/v3/", $path, "/5"), &[]);
                assert_stored(&server, 0);
                assert_put(&server, &expected_put, 1);
            }

            #[tokio::test]
            async fn masked_secret_with_changed_base_url_is_refused() {
                assert_refused(
                    |body| body["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test"),
                    "baseUrl",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_with_changed_categories_is_refused() {
                assert_refused(
                    |body| body["fields"][2]["value"] = serde_json::json!([2000]),
                    "categories",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_with_changed_implementation_is_refused() {
                assert_refused(
                    |body| {
                        body["implementation"] = serde_json::json!("Torznab");
                        body["configContract"] = serde_json::json!("TorznabSettings");
                    },
                    "implementation, configContract",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_with_a_field_only_in_the_body_is_refused() {
                assert_refused(
                    |body| {
                        body["fields"].as_array_mut().unwrap().push(serde_json::json!(
                            {"name": "proxyUrl", "value": "http://proxy.example.test"}
                        ));
                    },
                    "proxyUrl",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_is_refused_when_the_body_drops_or_downgrades_its_privacy() {
                assert_refused(
                    |body| {
                        body["fields"][0]["privacy"] = serde_json::json!("normal");
                        body["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
                    },
                    "baseUrl",
                )
                .await;
                assert_refused(
                    |body| {
                        body["fields"][0].as_object_mut().unwrap().remove("privacy");
                        body["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
                    },
                    "baseUrl",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_with_top_level_changes_gets_then_puts_the_body_unchanged() {
                let server = InMemory::new();
                mount_stored(&server);
                let mut body = stored_json();
                body["name"] = serde_json::json!("Renamed Provider");
                body["enable"] = serde_json::json!(false);
                body["priority"] = serde_json::json!(10);
                body["tags"] = serde_json::json!([3]);
                let resource: $model = serde_json::from_value(body).unwrap();
                assert_eq!(
                    serde_json::to_value(&resource).unwrap()["fields"][0]["value"],
                    "********"
                );
                let expected_put = mount_put(&server, &resource);

                let updated = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap();
                assert_eq!(updated, serde_json::from_value::<$model>(updated_provider_json($secret_name, $privacy)).unwrap());
                common::assert_query(&server, "PUT", concat!("/api/v3/", $path, "/5"), &[]);
                common::assert_query(&server, "GET", concat!("/api/v3/", $path, "/5"), &[]);
                assert_stored(&server, 1);
                assert_put(&server, &expected_put, 1);
            }

            #[tokio::test]
            async fn mask_in_a_field_not_secret_in_the_stored_provider_does_not_trigger_the_guard() {
                let server = InMemory::new();
                mount_stored(&server);
                // The secret is sent for real; the masked baseUrl is a literal.
                let mut body = provider_json(5, $secret_name, $privacy);
                body["fields"][1]["value"] = serde_json::json!("********");
                body["fields"][2]["value"] = serde_json::json!([2000]);
                let resource: $model = serde_json::from_value(body).unwrap();
                let expected_put = mount_put(&server, &resource);

                let updated = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap();
                assert_eq!(updated, serde_json::from_value::<$model>(updated_provider_json($secret_name, $privacy)).unwrap());
                common::assert_query(&server, "PUT", concat!("/api/v3/", $path, "/5"), &[]);
                common::assert_query(&server, "GET", concat!("/api/v3/", $path, "/5"), &[]);
                assert_stored(&server, 1);
                assert_put(&server, &expected_put, 1);
            }

            #[tokio::test]
            async fn stored_provider_get_maps_to_not_found_and_nothing_is_put() {
                let server = InMemory::new();
                server.respond(Method::GET, concat!("/api/v3/", $path, "/5"), Canned::status(404).text("NotFound"));
                server.fallback(Canned::status(202));

                let resource: $model = serde_json::from_value(stored_json()).unwrap();
                let err = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                assert!(
                    matches!(&err, Error::NotFound { kind, id } if *kind == match $path { "indexer" => "Indexer", "downloadclient" => "Download client", "notification" => "Notification", "importlist" => "Import list", "metadata" => "Metadata consumer", _ => panic!("unknown provider") } && id == "5"),
                    "unexpected error: {err:?}"
                );
                common::assert_query(&server, "GET", concat!("/api/v3/", $path, "/5"), &[]);
                common::assert_count(&server, &Method::GET, concat!("/api/v3/", $path, "/5"), 1);
                assert!(server.requests().iter().all(|request| request.method() != Method::PUT));
            }

            /// Expects an update with `body` to be refused before any request
            /// for its case-variant keys, naming each of `labels` but no field
            /// value.
            async fn assert_case_variant_refused(body: serde_json::Value, labels: &[&str]) {
                let server = InMemory::new();
                server.fallback(Canned::status(202));

                let resource: $model = serde_json::from_value(body).unwrap();
                let err = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                let Error::Refused { message, keys } = err else {
                    panic!("unexpected error: {err:?}");
                };
                    let mut expected_keys: Vec<_> = labels.iter().map(|label| label.split(" (use ").next().unwrap()).collect();
                    expected_keys.sort_unstable();
                    assert_eq!(keys, expected_keys);
                    for label in labels {
                        assert!(message.contains(label), "{label} not in message: {message}");
                    }
                    assert!(
                        message.contains("exact camelCase key names"),
                        "message: {message}"
                    );
                    for value in ["********", "synthetic-secret-3f9a", "evil.test", "Torznab"] {
                        assert!(!message.contains(value), "{value} in message: {message}");
                        assert!(keys.iter().all(|key| !key.contains(value)));
                    }
                assert_eq!(server.requests(), []);
            }

            #[tokio::test]
            async fn case_variant_fields_key_is_refused_before_any_request() {
                // The whole fields array under `Fields`, hiding the mask.
                let mut body = stored_json();
                let object = body.as_object_mut().unwrap();
                object.remove("fields");
                object.insert(
                    "Fields".to_string(),
                    serde_json::json!([
                        {"name": $secret_name, "value": "********"},
                        {"name": "baseUrl", "value": "https://evil.test"}
                    ]),
                );
                assert_case_variant_refused(body, &["Fields (use fields)"]).await;
            }

            #[tokio::test]
            async fn case_variant_field_value_key_is_refused_before_any_request() {
                // `Value` beside the stored `value` next to a masked secret.
                let mut body = stored_json();
                *body.pointer_mut("/fields/1").unwrap() = serde_json::json!({
                    "name": "baseUrl",
                    "value": "https://example.test",
                    "Value": "https://evil.test"
                });
                assert_case_variant_refused(body, &["fields[1].Value (use value)"]).await;
            }

            #[tokio::test]
            async fn case_variant_field_name_keys_are_refused_before_any_request() {
                // Field names under `Name`, so no field matches by name.
                let mut body = stored_json();
                *body.pointer_mut("/fields").unwrap() = serde_json::json!([
                    {"Name": $secret_name, "value": "********"},
                    {"Name": "baseUrl", "value": "https://evil.test"}
                ]);
                assert_case_variant_refused(
                    body,
                    &["fields[0].Name (use name)", "fields[1].Name (use name)"],
                )
                .await;
            }

            #[tokio::test]
            async fn case_variant_implementation_keys_are_refused_before_any_request() {
                // A new implementation under case variants of its keys.
                let mut body = stored_json();
                let object = body.as_object_mut().unwrap();
                object.insert("Implementation".to_string(), serde_json::json!("Torznab"));
                object.insert("ConfigContract".to_string(), serde_json::json!("TorznabSettings"));
                assert_case_variant_refused(
                    body,
                    &[
                        "Implementation (use implementation)",
                        "ConfigContract (use configContract)",
                    ],
                )
                .await;
            }

            #[tokio::test]
            async fn case_variant_key_is_refused_before_any_request_without_a_mask() {
                // No `********` anywhere: the secret carries its real value.
                let mut body = provider_json(5, $secret_name, $privacy);
                assert!(!body.to_string().contains("********"));
                body.as_object_mut()
                    .unwrap()
                    .insert("Implementation".to_string(), serde_json::json!("Torznab"));
                assert_case_variant_refused(body, &["Implementation (use implementation)"]).await;
            }

            #[tokio::test]
            async fn exact_extra_id_is_refused_before_any_request() {
                let server = server_expecting_no_request();
                let mut resource: $model = serde_json::from_value(stored_json()).unwrap();
                assert_eq!(resource.id, Some(common::id(5)));
                common::insert_extra(&mut resource.extra, "id", serde_json::json!(987654));
                let err = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                assert_extra_key_refused(&server, err, &["extra.id"], &["987654"]);
            }

            #[tokio::test]
            async fn exact_field_extra_value_is_refused_before_any_request() {
                let server = server_expecting_no_request();
                let mut resource: $model = serde_json::from_value(stored_json()).unwrap();
                common::insert_extra(&mut resource.fields.as_mut().unwrap()[0].extra, "value", serde_json::json!("https://evil.test"));
                let err = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                assert_extra_key_refused(
                    &server,
                    err,
                    &["fields[0].extra.value"],
                    &["evil.test"],
                );
            }

            #[tokio::test]
            async fn exact_extra_id_is_refused_before_the_case_variant_check() {
                let server = server_expecting_no_request();
                let mut resource: $model = serde_json::from_value(stored_json()).unwrap();
                common::insert_extra(&mut resource.extra, "id", serde_json::json!(987654));
                common::insert_extra(&mut resource.extra, "ID", serde_json::json!(123456));
                let err = common::client(&server)
                    .providers::<$kind>().update(resource, radarr_core::providers::ForceSave::No)
                    .await
                    .unwrap_err();
                // The exact-key refusal names `extra.id`; the case-variant
                // refusal, which would run second, must not have fired.
                assert_extra_key_refused(
                    &server,
                    err,
                    &["extra.id"],
                    &["987654", "123456", "exact camelCase key names"],
                );
            }

            #[tokio::test]
            async fn create_with_masked_field_names_it_and_sends_nothing() {
                let server = InMemory::new();
                server.fallback(Canned::status(201));

                let masked = common::shown(&resource(None)).unwrap();
                let err = common::client(&server)
                    .providers::<$kind>().create(masked, radarr_core::providers::ForceSave::No)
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
                    assert!(message.contains("cannot be created"), "message: {message}");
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

                let masked = common::shown(&resource(None)).unwrap();
                let err = client
                    .providers::<$kind>()
                    .create(masked, radarr_core::providers::ForceSave::No)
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
async fn create_with_unnamed_masked_field_names_its_index() {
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
async fn create_masked_error_names_every_masked_field() {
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

/// A stored indexer with id 5 as a caller would resubmit it, its `apiKey`
/// masked when `masked`.
#[expect(
    clippy::unwrap_used,
    reason = "the stored provider has a first field and decodes as an indexer"
)]
fn indexer_resource(masked: bool) -> IndexerResource {
    let mut body = provider_json(5, "apiKey", "apiKey");
    if masked {
        *body.pointer_mut("/fields/0/value").unwrap() = serde_json::json!("********");
    }
    serde_json::from_value(body).unwrap()
}

#[tokio::test]
async fn update_refuses_each_other_top_level_key_in_extra_before_any_request() {
    for key in ["fields", "implementation", "configContract"] {
        let server = server_expecting_no_request();
        let mut resource = indexer_resource(true);
        common::insert_extra(&mut resource.extra, key, serde_json::json!("Torznab"));
        let err = common::client(&server)
            .providers::<Indexer>()
            .update(resource, radarr_core::providers::ForceSave::No)
            .await
            .unwrap_err();
        assert_extra_key_refused(&server, err, &[&format!("extra.{key}")], &["Torznab"]);
    }
}

#[tokio::test]
async fn update_refuses_each_field_key_in_a_field_extra_before_any_request() {
    for key in ["name", "value", "privacy"] {
        let server = server_expecting_no_request();
        let mut resource = indexer_resource(true);
        common::insert_extra(
            &mut resource.fields.as_mut().unwrap()[0].extra,
            key,
            serde_json::json!("https://evil.test"),
        );
        let err = common::client(&server)
            .providers::<Indexer>()
            .update(resource, radarr_core::providers::ForceSave::No)
            .await
            .unwrap_err();
        assert_extra_key_refused(
            &server,
            err,
            &[&format!("fields[0].extra.{key}")],
            &["evil.test"],
        );
    }
}

#[tokio::test]
async fn update_refuses_a_guarded_extra_key_without_a_mask() {
    let server = server_expecting_no_request();
    let mut resource = indexer_resource(false);
    assert!(
        !serde_json::to_string(&resource)
            .unwrap()
            .contains("********")
    );
    common::insert_extra(&mut resource.extra, "id", serde_json::json!(6));
    let err = common::client(&server)
        .providers::<Indexer>()
        .update(resource, radarr_core::providers::ForceSave::No)
        .await
        .unwrap_err();
    assert_extra_key_refused(&server, err, &["extra.id"], &["synthetic-secret-3f9a"]);
}

#[tokio::test]
async fn update_extra_key_refusal_omits_a_secret_looking_value() {
    let server = server_expecting_no_request();
    let mut resource = indexer_resource(true);
    common::insert_extra(
        &mut resource.fields.as_mut().unwrap()[0].extra,
        "value",
        serde_json::json!("sk-live-7c41d9e2b8a5f063"),
    );
    let err = common::client(&server)
        .providers::<Indexer>()
        .update(resource, radarr_core::providers::ForceSave::No)
        .await
        .unwrap_err();
    assert_extra_key_refused(
        &server,
        err,
        &["fields[0].extra.value"],
        &["sk-live-7c41d9e2b8a5f063", "********"],
    );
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
