use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

#[tokio::test]
async fn quality_profiles_parses_collection() {
    let (server, client) = common::server();
    let fixture = serde_json::json!([
        {"id": 1, "name": "Any", "upgradeAllowed": false, "cutoff": 1}
    ]);
    server.respond(
        Method::GET,
        "/api/v3/qualityprofile",
        Canned::json(&fixture),
    );

    let profiles = client.quality_profiles().list().await.unwrap();
    assert_eq!(
        profiles,
        serde_json::from_value::<Vec<models::QualityProfileResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/qualityprofile", &[]);
}

#[tokio::test]
async fn quality_profile_schema_parses_template() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/qualityprofile/schema",
        Canned::json(&serde_json::json!({
            "name": null, "upgradeAllowed": false, "cutoff": 0, "items": []
        })),
    );

    let schema = client.quality_profiles().schema().await.unwrap();
    assert_eq!(schema.upgrade_allowed, Some(false));
    common::assert_query(&server, "GET", "/api/v3/qualityprofile/schema", &[]);
}

#[tokio::test]
async fn quality_profile_update_puts_the_route_id_in_the_body() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 42, "name": "no id"});
    server.respond(
        Method::PUT,
        "/api/v3/qualityprofile/42",
        Canned::json(&serde_json::json!({"id": 42})),
    );

    let profile: models::QualityProfileResource =
        serde_json::from_value(serde_json::json!({ "name": "no id" })).unwrap();
    client
        .quality_profiles()
        .update(common::id(42), profile)
        .await
        .unwrap();
    assert_eq!(
        common::sent_to(&server, &Method::PUT, "/api/v3/qualityprofile/42")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        1,
        "PUT /api/v3/qualityprofile/42"
    );
}

#[tokio::test]
async fn quality_profile_delete_succeeds() {
    let (server, client) = common::server();
    server.respond(Method::DELETE, "/api/v3/qualityprofile/3", Canned::ok());

    client
        .quality_profiles()
        .delete(common::id(3))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/qualityprofile/3", &[]);
}

#[tokio::test]
async fn quality_profile_delete_404_maps_to_not_found() {
    let (server, client) = common::server();
    server.respond(
        Method::DELETE,
        "/api/v3/qualityprofile/999",
        Canned::status(404),
    );

    let err = client
        .quality_profiles()
        .delete(common::id(999))
        .await
        .unwrap_err();
    assert!(matches!(&err, Error::NotFound { kind: "Quality profile", id } if id == "999"));
    common::assert_query(&server, "DELETE", "/api/v3/qualityprofile/999", &[]);
}
