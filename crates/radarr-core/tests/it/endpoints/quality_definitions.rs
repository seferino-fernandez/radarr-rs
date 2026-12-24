use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn quality_definitions_get_parses_collection() {
    let (server, client) = common::server();
    let fixture = common::fixture("quality_definition_list/workprint_and_bluray");
    server.respond(
        Method::GET,
        "/api/v3/qualitydefinition",
        Canned::json(&fixture),
    );

    let defs = client.quality_definitions().list().await.unwrap();
    assert_eq!(
        defs,
        serde_json::from_value::<Vec<models::QualityDefinitionResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "GET", "/api/v3/qualitydefinition", &[]);
}

#[tokio::test]
async fn quality_definitions_update_returns_all_definitions() {
    let (server, client) = common::server();
    let input = serde_json::json!([{"id": 1, "minSize": 1.0}]);
    let fixture = serde_json::json!([
        {"id": 7, "title": "Bluray-1080p", "minSize": 5.0},
        {"id": 1, "title": "SDTV", "minSize": 1.0}
    ]);
    let expected_body_1 = input.clone();
    server.respond(
        Method::PUT,
        "/api/v3/qualitydefinition/update",
        Canned::json(&fixture),
    );
    let result = client
        .quality_definitions()
        .bulk_update(serde_json::from_value(input).unwrap())
        .await
        .unwrap();
    assert_eq!(
        result,
        serde_json::from_value::<Vec<models::QualityDefinitionResource>>(fixture).unwrap()
    );
    common::assert_query(&server, "PUT", "/api/v3/qualitydefinition/update", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/qualitydefinition/update")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "PUT /api/v3/qualitydefinition/update"
    );
}
