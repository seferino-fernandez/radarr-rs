use super::{Matching, requests_matching};
use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn remote_path_mappings_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/remotepathmapping",
        Canned::json(&common::fixture("remote_path_mapping_list/two_hosts")),
    );
    let mappings = common::client(&server)
        .remote_path_mappings()
        .list()
        .await
        .unwrap();
    assert_eq!(
        mappings,
        serde_json::from_value::<Vec<models::RemotePathMappingResource>>(common::fixture(
            "remote_path_mapping_list/two_hosts"
        ))
        .unwrap()
    );
    assert_eq!(mappings.len(), 2);
    assert_eq!(mappings[1].id, Some(common::id(1)));
    common::assert_query(&server, "GET", "/api/v3/remotepathmapping", &[]);
}

#[tokio::test]
async fn remote_path_mapping_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/remotepathmapping/5",
        Canned::json(&common::fixture("remote_path_mapping/nas")),
    );
    let mapping = common::client(&server)
        .remote_path_mappings()
        .get(common::id(5))
        .await
        .unwrap();
    assert_eq!(
        mapping,
        serde_json::from_value::<models::RemotePathMappingResource>(common::fixture(
            "remote_path_mapping/nas"
        ))
        .unwrap()
    );
    assert_eq!(mapping.id, Some(common::id(5)));
    common::assert_query(&server, "GET", "/api/v3/remotepathmapping/5", &[]);
}

#[tokio::test]
async fn remote_path_mapping_add_sends_body() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::POST,
        "/api/v3/remotepathmapping",
        Canned::status(201).with_json(&common::fixture("remote_path_mapping/nas")),
    );
    let res = models::RemotePathMappingResource {
        host: Some("nas".to_string()),
        remote_path: Some("/downloads".to_string()),
        local_path: Some("/mnt/dl".to_string()),
        ..models::RemotePathMappingResource::default()
    };
    let created = common::client(&server)
        .remote_path_mappings()
        .create(res)
        .await
        .unwrap();
    assert_eq!(
        created,
        serde_json::from_value::<models::RemotePathMappingResource>(common::fixture(
            "remote_path_mapping/nas"
        ))
        .unwrap()
    );
    assert_eq!(created.id, Some(common::id(5)));
    common::assert_query(&server, "POST", "/api/v3/remotepathmapping", &[]);
    assert!(
        requests_matching(
            &server,
            "POST",
            "/api/v3/remotepathmapping",
            &Matching {
                body: Some(&serde_json::json!({
                    "host": "nas", "remotePath": "/downloads", "localPath": "/mnt/dl"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching POST request"
    );
}

#[tokio::test]
async fn remote_path_mapping_update_sends_body() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/remotepathmapping/5",
        Canned::json(&common::fixture("remote_path_mapping/renamed_host")),
    );
    let res = models::RemotePathMappingResource {
        id: Some(common::id(5)),
        host: Some("nas".to_string()),
        remote_path: Some("/downloads".to_string()),
        local_path: Some("/mnt/dl2".to_string()),
        extra: models::UnknownFields::default(),
    };
    let updated = common::client(&server)
        .remote_path_mappings()
        .update(common::id(5), res)
        .await
        .unwrap();
    assert_eq!(
        updated,
        serde_json::from_value::<models::RemotePathMappingResource>(common::fixture(
            "remote_path_mapping/renamed_host"
        ))
        .unwrap()
    );
    assert_eq!(updated.local_path, Some("/mnt/dl2".to_string()));
    common::assert_query(&server, "PUT", "/api/v3/remotepathmapping/5", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/remotepathmapping/5",
            &Matching {
                body: Some(&serde_json::json!({
                    "id": 5, "host": "nas", "remotePath": "/downloads", "localPath": "/mnt/dl2"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn remote_path_mapping_update_replaces_a_different_body_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/remotepathmapping/5",
        Canned::json(&serde_json::json!({
            "id": 9, "host": "nas.example.test", "remotePath": "/downloads", "localPath": "/mnt/dl2"
        })),
    );
    let res = models::RemotePathMappingResource {
        id: Some(common::id(9)),
        host: Some("nas".to_string()),
        remote_path: Some("/downloads".to_string()),
        local_path: Some("/mnt/dl2".to_string()),
        extra: models::UnknownFields::default(),
    };
    let updated = common::client(&server)
        .remote_path_mappings()
        .update(common::id(5), res)
        .await
        .unwrap();
    assert_eq!(
        updated,
        serde_json::from_value::<models::RemotePathMappingResource>(serde_json::json!({
            "id": 9, "host": "nas.example.test", "remotePath": "/downloads", "localPath": "/mnt/dl2"
        }))
        .unwrap()
    );
    assert_eq!(updated.local_path, Some("/mnt/dl2".to_string()));
    common::assert_query(&server, "PUT", "/api/v3/remotepathmapping/5", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/remotepathmapping/5",
            &Matching {
                body: Some(&serde_json::json!({
                    "id": 5, "host": "nas", "remotePath": "/downloads", "localPath": "/mnt/dl2"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn remote_path_mapping_update_fills_an_absent_body_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/remotepathmapping/5",
        Canned::json(&common::fixture("remote_path_mapping/renamed_host")),
    );
    let res = models::RemotePathMappingResource {
        id: None,
        host: Some("nas".to_string()),
        remote_path: Some("/downloads".to_string()),
        local_path: Some("/mnt/dl2".to_string()),
        extra: models::UnknownFields::default(),
    };
    let updated = common::client(&server)
        .remote_path_mappings()
        .update(common::id(5), res)
        .await
        .unwrap();
    assert_eq!(
        updated,
        serde_json::from_value::<models::RemotePathMappingResource>(common::fixture(
            "remote_path_mapping/renamed_host"
        ))
        .unwrap()
    );
    assert_eq!(updated.local_path, Some("/mnt/dl2".to_string()));
    common::assert_query(&server, "PUT", "/api/v3/remotepathmapping/5", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/remotepathmapping/5",
            &Matching {
                body: Some(&serde_json::json!({
                    "id": 5, "host": "nas", "remotePath": "/downloads", "localPath": "/mnt/dl2"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn remote_path_mapping_delete_targets_id() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::DELETE,
        "/api/v3/remotepathmapping/5",
        Canned::status(200),
    );
    common::client(&server)
        .remote_path_mappings()
        .delete(common::id(5))
        .await
        .unwrap();
    common::assert_query(&server, "DELETE", "/api/v3/remotepathmapping/5", &[]);
}
