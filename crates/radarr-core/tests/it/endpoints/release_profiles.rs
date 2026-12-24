use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

#[tokio::test]
async fn release_profiles_get_parses_collection() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 3, "name": "Golden Rule", "enabled": true, "required": ["proper"], "ignored": ["cam"]}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/releaseprofile",
        Canned::json(&fixture),
    );

    let profiles = client.release_profiles().list().await.unwrap();
    assert_eq!(
        profiles,
        serde_json::from_value::<Vec<models::ReleaseProfileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/releaseprofile", &[]);
}

#[tokio::test]
async fn release_profile_update_puts_the_route_id_in_the_body() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 42, "name": "no id"});
    server.respond(
        Method::PUT,
        "/api/v3/releaseprofile/42",
        Canned::json(&serde_json::json!({"id": 42})),
    );

    let profile: models::ReleaseProfileResource =
        serde_json::from_value(serde_json::json!({ "name": "no id" })).unwrap();
    client
        .release_profiles()
        .update(common::id(42), profile)
        .await
        .unwrap();
    assert_eq!(
        common::sent_to(&server, &Method::PUT, "/api/v3/releaseprofile/42")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "PUT /api/v3/releaseprofile/42"
    );
}

#[tokio::test]
async fn release_profile_delete_404_maps_to_not_found() {
    let (server, client) = common::server();
    server.respond(
        Method::DELETE,
        "/api/v3/releaseprofile/999",
        Canned::status(404),
    );

    let err = client
        .release_profiles()
        .delete(common::id(999))
        .await
        .unwrap_err();
    assert!(matches!(&err, Error::NotFound { kind: "Release profile", id } if id == "999"));
    common::assert_query(&server, "DELETE", "/api/v3/releaseprofile/999", &[]);
}

#[tokio::test]
async fn release_profile_create_validation_error_is_surfaced() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/releaseprofile",
        Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "name", "errorMessage": "must not be empty"}
        ])),
    );

    let profile: models::ReleaseProfileResource =
        serde_json::from_value(serde_json::json!({ "name": "" })).unwrap();
    let err = common::client(&server)
        .release_profiles()
        .create(profile)
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("must not be empty"), "got: {message}");
    common::assert_query(&server, "POST", "/api/v3/releaseprofile", &[]);
}
