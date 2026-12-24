use super::{Matching, requests_matching};
use crate::common;

use radarr_core::providers::Notification;
use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn notifications_list_parses_collection() {
    let server = radarr_core::testing::InMemory::new();
    let reply = common::fixture("notification_list/discord_and_webhook");
    server.respond(
        Method::GET,
        "/api/v3/notification",
        Canned::status(200).with_json(&reply),
    );

    let items = common::client(&server)
        .providers::<Notification>()
        .list()
        .await
        .unwrap();
    assert_eq!(
        items,
        serde_json::from_value::<Vec<models::NotificationResource>>(reply).unwrap()
    );
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].name, Some("Discord".to_string()));
    common::assert_query(&server, "GET", "/api/v3/notification", &[]);
}

#[tokio::test]
async fn notification_get_stays_faithful_to_raw_secret() {
    let server = radarr_core::testing::InMemory::new();
    let reply = serde_json::json!({
        "id": 1,
        "name": "Discord",
        "fields": [{"name": "webHookUrl", "value": "https://x/secret", "privacy": "apiKey"}]
    });
    server.respond(
        Method::GET,
        "/api/v3/notification/1",
        Canned::status(200).with_json(&reply),
    );

    let item = common::client(&server)
        .providers::<Notification>()
        .get(common::id(1))
        .await
        .unwrap();
    assert_eq!(
        item,
        serde_json::from_value::<models::NotificationResource>(reply).unwrap()
    );
    let fields = item.fields.unwrap();
    assert_eq!(fields[0].value, Some(serde_json::json!("https://x/secret")));
    common::assert_query(&server, "GET", "/api/v3/notification/1", &[]);
}

#[tokio::test]
async fn notification_schema_parses_templates() {
    let server = radarr_core::testing::InMemory::new();
    let reply = common::fixture("notification_list/schema_templates");
    server.respond(
        Method::GET,
        "/api/v3/notification/schema",
        Canned::status(200).with_json(&reply),
    );

    let templates = common::client(&server)
        .providers::<Notification>()
        .schema()
        .await
        .unwrap();
    assert_eq!(
        templates,
        serde_json::from_value::<Vec<models::NotificationResource>>(reply).unwrap()
    );
    assert_eq!(templates.len(), 2);
    assert_eq!(templates[0].implementation, Some("Discord".to_string()));
    common::assert_query(&server, "GET", "/api/v3/notification/schema", &[]);
}

#[tokio::test]
async fn notification_delete_issues_delete() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/notification/7",
        Canned::status(200),
    );

    common::client(&server)
        .providers::<Notification>()
        .delete(common::id(7))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/notification/7", &[]);
}

#[tokio::test]
async fn notification_test_valid_returns_ok() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/notification/1",
        Canned::status(200).with_json(&serde_json::json!({"id": 1, "name": "Discord"})),
    );
    server.respond(
        Method::POST,
        "/api/v3/notification/test",
        Canned::status(200),
    );

    let result = common::client(&server)
        .providers::<Notification>()
        .test(common::id(1))
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result.validation_failures,
        [] as [radarr_core::client::ProviderValidationFailure; 0]
    );
    assert_eq!(
        result,
        radarr_core::client::ProviderTestResult {
            is_valid: true,
            validation_failures: vec![]
        }
    );
    common::assert_query(&server, "GET", "/api/v3/notification/1", &[]);
    common::assert_query(&server, "POST", "/api/v3/notification/test", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/notification/test",
            &Matching {
                body: Some(&serde_json::json!({"id": 1, "name": "Discord"})),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn notification_testall_parses_per_provider_results() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/notification/testall",
        Canned::status(200).with_json(&common::fixture("provider_test_all_list/one_invalid")),
    );
    server.respond(
        Method::GET,
        "/api/v3/notification",
        Canned::status(200).with_json(&serde_json::json!([
            {"id": 8, "name": "Z provider"},
            {"id": 1, "name": "Discord"}
        ])),
    );

    let results = common::client(&server)
        .providers::<Notification>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[1].name, "Discord");
    assert!(results[1].is_valid);

    assert_eq!(
        results,
        vec![
            radarr_core::client::ProviderTestAllResult {
                id: common::id(8),
                name: "Z provider".to_string(),
                is_valid: false,
                validation_failures: vec![]
            },
            radarr_core::client::ProviderTestAllResult {
                id: common::id(1),
                name: "Discord".to_string(),
                is_valid: true,
                validation_failures: vec![]
            }
        ]
    );
    common::assert_query(&server, "POST", "/api/v3/notification/testall", &[]);
    common::assert_query(&server, "GET", "/api/v3/notification", &[]);
}

#[tokio::test]
async fn notification_testall_without_blank_names_skips_list() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/notification/testall",
        Canned::json(&common::fixture("provider_test_all_list/empty")),
    );
    server.respond(
        Method::GET,
        "/api/v3/notification",
        Canned::json(&serde_json::json!([])),
    );
    let result = common::client(&server)
        .providers::<Notification>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(result, Vec::new());
    common::assert_query(&server, "POST", "/api/v3/notification/testall", &[]);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/notification/testall",
            &Matching {
                ..Matching::default()
            }
        ),
        1
    );
    assert_eq!(
        requests_matching(
            &server,
            "GET",
            "/api/v3/notification",
            &Matching {
                ..Matching::default()
            }
        ),
        0
    );
}
