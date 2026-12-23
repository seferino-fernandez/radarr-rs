//! Offline tests for custom-format bulk operations.

use crate::common;

use radarr_core::Method;
use radarr_core::testing::{Canned, InMemory};
use radarr_core::{Error, models::CustomFormatResource};
use serde_json::json;

#[expect(
    clippy::unwrap_used,
    reason = "the canned bulk reply is valid custom formats, so the edit and its decode succeed"
)]
async fn check_edit(flag: bool) {
    let server = InMemory::new();
    let response = json!([
        {"id": 1, "name": "x265", "includeCustomFormatWhenRenaming": flag, "specifications": []},
        {"id": 2, "name": "HDR", "includeCustomFormatWhenRenaming": flag, "specifications": []}
    ]);
    server.respond(
        Method::PUT,
        "/api/v3/customformat/bulk",
        Canned::status(200).with_json(&response),
    );
    let actual = common::client(&server)
        .custom_formats()
        .bulk_edit(
            vec![common::id(1), common::id(2)],
            radarr_core::client::IncludeWhenRenaming::from(flag),
        )
        .await
        .unwrap();
    let expected: Vec<CustomFormatResource> = serde_json::from_value(response).unwrap();
    assert_eq!(actual, expected);
    common::assert_query(&server, "PUT", "/api/v3/customformat/bulk", &[]);
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/customformat/bulk",
        &json!({"ids": [1, 2], "includeCustomFormatWhenRenaming": flag}),
    );
    common::assert_count(&server, &Method::PUT, "/api/v3/customformat/bulk", 1);
}

#[tokio::test]
async fn bulk_edit_sends_true_and_decodes_the_full_array() {
    check_edit(true).await;
}

#[tokio::test]
async fn bulk_edit_sends_false_and_decodes_the_full_array() {
    check_edit(false).await;
}

#[tokio::test]
async fn bulk_delete_sends_only_ids() {
    let server = InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/customformat/bulk",
        Canned::status(200),
    );
    common::client(&server)
        .custom_formats()
        .bulk_delete(vec![common::id(1), common::id(2)])
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/customformat/bulk", &[]);
    common::assert_body(
        &server,
        &Method::DELETE,
        "/api/v3/customformat/bulk",
        &json!({"ids": [1, 2]}),
    );
    common::assert_count(&server, &Method::DELETE, "/api/v3/customformat/bulk", 1);
}

#[tokio::test]
async fn upstream_rejections_remain_api_errors() {
    for verb in ["PUT", "DELETE"] {
        let server = InMemory::new();
        let method = Method::from_bytes(verb.as_bytes()).unwrap();
        server.respond(
            method.clone(),
            "/api/v3/customformat/bulk",
            Canned::status(400).with_json(&json!({"message": "ids must be provided"})),
        );
        let client = common::client(&server);
        let error = if verb == "PUT" {
            client
                .custom_formats()
                .bulk_edit(
                    vec![common::id(1)],
                    radarr_core::client::IncludeWhenRenaming::Yes,
                )
                .await
                .map(drop)
        } else {
            client
                .custom_formats()
                .bulk_delete(vec![common::id(1)])
                .await
        }
        .unwrap_err();
        let Error::Api(api) = error else {
            panic!("unexpected error: {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert!(message.contains("ids must be provided"), "{message}");
        common::assert_count(&server, &method, "/api/v3/customformat/bulk", 1);
    }
}

#[tokio::test]
async fn empty_ids_are_rejected_before_any_request() {
    let server = InMemory::new();
    let client = common::client(&server);
    assert!(matches!(
        client
            .custom_formats()
            .bulk_edit(vec![], radarr_core::client::IncludeWhenRenaming::Yes)
            .await,
        Err(Error::InvalidInput { .. })
    ));
    assert!(matches!(
        client.custom_formats().bulk_delete(vec![]).await,
        Err(Error::InvalidInput { .. })
    ));
    assert_eq!(server.requests(), []);
}
