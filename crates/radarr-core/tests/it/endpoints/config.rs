use super::{Matching, requests_matching};
use crate::common;

use radarr_core::client::NamingExamplesQuery;
use radarr_core::client::config;
use radarr_core::testing::Canned;
use radarr_core::{Error, Method, models};

#[tokio::test]
async fn naming_config_get_parses_singleton() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/config/naming",
        Canned::json(&common::fixture("naming_config/rename_on")),
    );

    let cfg = client.config().get::<config::Naming>().await.unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    assert_eq!(cfg.rename_movies, Some(true));
    common::assert_query(&server, "GET", "/api/v3/config/naming", &[]);
}

#[tokio::test]
async fn media_management_config_get_parses_singleton() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/config/mediamanagement",
        Canned::json(&serde_json::json!({
            "id": 1,
            "copyUsingHardlinks": true
        })),
    );

    let cfg = client
        .config()
        .get::<config::MediaManagement>()
        .await
        .unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    assert_eq!(cfg.copy_using_hardlinks, Some(true));
    common::assert_query(&server, "GET", "/api/v3/config/mediamanagement", &[]);
}

#[tokio::test]
async fn naming_config_set_round_trips() {
    let (server, client) = common::server();
    let expected_body_1 = serde_json::json!({"id": 1, "renameMovies": true});
    server.respond(
        Method::PUT,
        "/api/v3/config/naming/1",
        Canned::json(&serde_json::json!({
            "id": 1,
            "renameMovies": false,
            "standardMovieFormat": "{Movie Title}"
        })),
    );

    let cfg: models::NamingConfigResource =
        serde_json::from_value(serde_json::json!({ "id": 1, "renameMovies": true })).unwrap();
    let updated = client.config().set::<config::Naming>(cfg).await.unwrap();
    assert_eq!(updated.id, Some(common::id(1)));
    assert_eq!(updated.rename_movies, Some(false));
    common::assert_query(&server, "PUT", "/api/v3/config/naming/1", &[]);
    assert_ne!(
        common::sent_to(&server, &Method::PUT, "/api/v3/config/naming/1")
            .into_iter()
            .filter(|request| request.body() == Some(&expected_body_1))
            .count(),
        0,
        "PUT /api/v3/config/naming/1"
    );
}

#[tokio::test]
async fn naming_config_set_without_id_makes_no_request() {
    let (server, client) = common::server();
    // The id guard rejects the body before any request.
    server.fallback(Canned::ok());

    let cfg: models::NamingConfigResource =
        serde_json::from_value(serde_json::json!({ "renameMovies": true })).unwrap();
    let err = client
        .config()
        .set::<config::Naming>(cfg)
        .await
        .unwrap_err();
    assert!(matches!(err, Error::InvalidInput { .. }), "{err:?}");
    assert_eq!(
        server
            .requests()
            .into_iter()
            .filter(|request| request.method() == Method::PUT)
            .count(),
        0,
        "no PUT is sent"
    );
}

#[tokio::test]
async fn config_set_validation_error_is_surfaced() {
    let (server, client) = common::server();
    server.respond(
        Method::PUT,
        "/api/v3/config/naming/1",
        Canned::status(400).with_json(&serde_json::json!([
            {"propertyName": "standardMovieFormat", "errorMessage": "invalid token"}
        ])),
    );

    let cfg: models::NamingConfigResource =
        serde_json::from_value(serde_json::json!({ "id": 1 })).unwrap();
    let err = client
        .config()
        .set::<config::Naming>(cfg)
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message());
    assert_eq!(status, 400);
    assert!(message.contains("invalid token"), "got: {message}");
    common::assert_query(&server, "PUT", "/api/v3/config/naming/1", &[]);
}

#[tokio::test]
async fn naming_config_examples_parses_body() {
    let (server, client) = common::server();
    server.respond(
        Method::GET,
        "/api/v3/config/naming/examples",
        Canned::json(&common::fixture("naming_example/heat")),
    );

    let examples = client
        .config()
        .naming_examples(NamingExamplesQuery::default())
        .await
        .unwrap();
    assert_eq!(
        examples.movie_example,
        Some("Heat (1995) Bluray-1080p".to_string())
    );
    assert_eq!(
        examples.movie_folder_example,
        Some("Heat (1995)".to_string())
    );
    assert!(!examples.extra.contains_key("movieExample"));
    assert!(!examples.extra.contains_key("movieFolderExample"));
    common::assert_query(&server, "GET", "/api/v3/config/naming/examples", &[]);
}

#[tokio::test]
async fn metadata_config_get_parses_singleton() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/metadata",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "certificationCountry": "us"
        })),
    );

    let cfg = common::client(&server)
        .config()
        .get::<config::Metadata>()
        .await
        .unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    assert_eq!(cfg.certification_country, Some(models::TmdbCountryCode::Us));
    common::assert_query(&server, "GET", "/api/v3/config/metadata", &[]);
}

#[tokio::test]
async fn metadata_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/metadata/1",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "certificationCountry": "us"
        })),
    );

    let cfg = models::MetadataConfigResource {
        id: Some(common::id(1)),
        certification_country: Some(models::TmdbCountryCode::Gb),
        extra: models::UnknownFields::default(),
    };
    let updated = common::client(&server)
        .config()
        .set::<config::Metadata>(cfg)
        .await
        .unwrap();
    assert_eq!(
        updated.certification_country,
        Some(models::TmdbCountryCode::Us)
    );
    common::assert_query(&server, "PUT", "/api/v3/config/metadata/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/metadata/1",
            &Matching {
                body: Some(&serde_json::json!({
                    "id": 1,
                    "certificationCountry": "gb"
                })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn host_config_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1, "bindAddress": "*", "port": 7878, "apiKey": "secret"
        })),
    );
    let cfg = common::client(&server)
        .config()
        .get::<config::Host>()
        .await
        .unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    assert_eq!(cfg.api_key, Some("secret".to_string()));
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
}

#[tokio::test]
async fn host_config_parses_oidc_and_localhost_bypass() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "bindAddress": "*",
            "port": 7878,
            "authenticationMethod": "oidc",
            "authenticationRequired": "disabledForLocalhost"
        })),
    );
    let cfg = common::client(&server)
        .config()
        .get::<config::Host>()
        .await
        .unwrap();
    assert_eq!(
        cfg.authentication_method,
        Some(models::AuthenticationType::Oidc)
    );
    assert_eq!(
        cfg.authentication_required,
        Some(models::AuthenticationRequiredType::DisabledForLocalhost)
    );
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
}

#[tokio::test]
async fn unknown_enum_value_round_trips_through_host_config_set() {
    let server = radarr_core::testing::InMemory::new();
    // The proxy type is one Radarr's OpenAPI document does not list, on purpose.
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "bindAddress": "*",
            "port": 7878,
            "proxyEnabled": true,
            "proxyType": "someFutureProxy",
            "proxyHostname": "proxy.local",
            "proxyPort": 8080
        })),
    );
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(200).with_json(&serde_json::json!({
            "id": 1,
            "proxyType": "someFutureProxy"
        })),
    );
    let client = common::client(&server);
    let cfg = client.config().get::<config::Host>().await.unwrap();
    assert_eq!(
        cfg.proxy_type,
        Some(models::ProxyType::Other("someFutureProxy".to_string()))
    );
    let updated = client.config().set::<config::Host>(cfg).await.unwrap();
    assert_eq!(
        updated.proxy_type,
        Some(models::ProxyType::Other("someFutureProxy".to_string()))
    );
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({ "proxyType": "someFutureProxy" }),),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn host_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(200).with_json(&serde_json::json!({ "id": 1, "port": 7880 })),
    );
    let cfg = models::HostConfigResource {
        id: Some(common::id(1)),
        port: Some(7879),
        ..models::HostConfigResource::default()
    };
    let updated = common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap();
    assert_eq!(updated.port, Some(7880));
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                body: Some(&serde_json::json!({ "id": 1, "port": 7879 })),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

/// A `GET /api/v3/config/host` body in Radarr's camelCase wire shape, with
/// every secret set.
fn host_config_body() -> serde_json::Value {
    common::fixture("host_config/populated")
}

#[tokio::test]
async fn host_config_parses_allowed_hosts_trusted_networks_ssl_key_and_oidc_fields() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::status(200).with_json(&host_config_body()),
    );
    let cfg = common::client(&server)
        .config()
        .get::<config::Host>()
        .await
        .unwrap();
    let some = |value: &str| Some(value.to_string());
    assert_eq!(cfg.allowed_hosts, some("radarr.local,radarr.example.com"));
    assert_eq!(cfg.trusted_networks, some("192.168.1.0/24"));
    assert_eq!(cfg.ssl_key_path, some("/config/key.pem"));
    assert_eq!(
        cfg.oidc_authority,
        some("https://auth.example.com/application/o/radarr/")
    );
    assert_eq!(cfg.oidc_client_id, some("radarr"));
    assert_eq!(cfg.oidc_client_secret, some("oidc-client-secret"));
    assert_eq!(cfg.oidc_scopes, some("openid profile email"));
    assert_eq!(cfg.oidc_user_identifier, some("preferred_username"));
    common::assert_query(&server, "GET", "/api/v3/config/host", &[]);
}

#[tokio::test]
async fn host_config_set_sends_allowed_hosts_trusted_networks_ssl_key_and_oidc_fields() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(202).with_json(&host_config_body()),
    );
    let some = |value: &str| Some(value.to_string());
    let cfg = models::HostConfigResource {
        id: Some(common::id(1)),
        allowed_hosts: some(""),
        trusted_networks: some("10.0.0.0/8"),
        ssl_key_path: some("/config/key.pem"),
        oidc_authority: some("https://auth.example.com/application/o/radarr/"),
        oidc_client_id: some("radarr"),
        oidc_client_secret: some("oidc-client-secret"),
        oidc_scopes: some("openid profile email"),
        oidc_user_identifier: some("preferred_username"),
        ..models::HostConfigResource::default()
    };
    common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap();
    common::assert_query(&server, "PUT", "/api/v3/config/host/1", &[]);
    assert_eq!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/host/1",
            &Matching {
                partial: Some(&serde_json::json!({
                    "allowedHosts": "",
                    "trustedNetworks": "10.0.0.0/8",
                    "sslKeyPath": "/config/key.pem",
                    "oidcAuthority": "https://auth.example.com/application/o/radarr/",
                    "oidcClientId": "radarr",
                    "oidcClientSecret": "oidc-client-secret",
                    "oidcScopes": "openid profile email",
                    "oidcUserIdentifier": "preferred_username"
                })),
                ..Matching::default()
            }
        ),
        1
    );
}

#[tokio::test]
async fn host_config_read_then_set_sends_every_secret_back() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/host",
        Canned::json(&host_config_body()),
    );
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(202).with_json(&host_config_body()),
    );
    let client = common::client(&server);
    let cfg = client.config().get::<config::Host>().await.unwrap();
    client.config().set::<config::Host>(cfg).await.unwrap();
    common::assert_body(
        &server,
        &Method::PUT,
        "/api/v3/config/host/1",
        &host_config_body(),
    );
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn host_config_set_sends_the_stored_secret_placeholder() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(202).with_json(&host_config_body()),
    );
    let mut outgoing = host_config_body();
    outgoing["oidcClientSecret"] = serde_json::json!("********");
    outgoing["oidcClientId"] = serde_json::json!("another-client");
    let cfg: models::HostConfigResource = serde_json::from_value(outgoing.clone()).unwrap();
    common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap();
    common::assert_body(&server, &Method::PUT, "/api/v3/config/host/1", &outgoing);
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn host_config_set_validation_error_keeps_radarrs_body() {
    let server = radarr_core::testing::InMemory::new();
    let body = r#"[{"isWarning":false,"propertyName":"SslCertPassword","errorMessage":"Cannot open certificate with password","attemptedValue":"cert-password","severity":"error","errorCode":"PredicateValidator"}]"#;
    server.respond(
        Method::PUT,
        "/api/v3/config/host/1",
        Canned::status(400)
            .body(body.as_bytes().to_vec())
            .header("content-type", "application/json"),
    );
    let cfg: models::HostConfigResource = serde_json::from_value(host_config_body()).unwrap();
    let err = common::client(&server)
        .config()
        .set::<config::Host>(cfg)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Api(api) if api.status() == 400 && api.message() == body),
        "got {err:?}"
    );
}

#[tokio::test]
async fn ui_config_get_parses() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::GET,
        "/api/v3/config/ui",
        Canned::json(&common::fixture("ui_config/minimal")),
    );
    let cfg = common::client(&server)
        .config()
        .get::<config::Ui>()
        .await
        .unwrap();
    assert_eq!(cfg.id, Some(common::id(1)));
    common::assert_query(&server, "GET", "/api/v3/config/ui", &[]);
}

#[tokio::test]
async fn ui_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    server.respond(
        Method::PUT,
        "/api/v3/config/ui/1",
        Canned::json(&common::fixture("ui_config/minimal")),
    );
    let cfg = models::UiConfigResource {
        id: Some(common::id(1)),
        first_day_of_week: Some(1),
        ..models::UiConfigResource::default()
    };
    let updated = common::client(&server)
        .config()
        .set::<config::Ui>(cfg)
        .await
        .unwrap();
    assert_eq!(updated.first_day_of_week, Some(0));
    common::assert_query(&server, "PUT", "/api/v3/config/ui/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/ui/1",
            &Matching {
                body: Some(&serde_json::json!({ "id": 1, "firstDayOfWeek": 1 }),),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn media_management_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = serde_json::json!({"id": 1, "copyUsingHardlinks": true});
    let response = serde_json::json!({"id": 1, "copyUsingHardlinks": false});
    let expected: models::MediaManagementConfigResource =
        serde_json::from_value(response.clone()).unwrap();
    server.respond(
        Method::PUT,
        "/api/v3/config/mediamanagement/1",
        Canned::status(200).with_json(&response),
    );
    let sent_body_1 = fixture.clone();
    let result = common::client(&server)
        .config()
        .set::<config::MediaManagement>(serde_json::from_value(fixture).unwrap())
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "PUT", "/api/v3/config/mediamanagement/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/mediamanagement/1",
            &Matching {
                body: Some(&sent_body_1),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn indexer_config_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("indexer_config/minimal");
    let expected: models::IndexerConfigResource = serde_json::from_value(fixture.clone()).unwrap();
    server.respond(
        Method::GET,
        "/api/v3/config/indexer",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .config()
        .get::<config::Indexer>()
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "GET", "/api/v3/config/indexer", &[]);
}

#[tokio::test]
async fn indexer_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("indexer_config/minimal");
    let mut response = fixture.clone();
    response["maximumSize"] = 200.into();
    let expected: models::IndexerConfigResource = serde_json::from_value(response.clone()).unwrap();
    server.respond(
        Method::PUT,
        "/api/v3/config/indexer/1",
        Canned::status(200).with_json(&response),
    );
    let sent_body_2 = fixture.clone();
    let result = common::client(&server)
        .config()
        .set::<config::Indexer>(serde_json::from_value(fixture).unwrap())
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "PUT", "/api/v3/config/indexer/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/indexer/1",
            &Matching {
                body: Some(&sent_body_2),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn download_client_config_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("download_client_config/minimal");
    let expected: models::DownloadClientConfigResource =
        serde_json::from_value(fixture.clone()).unwrap();
    server.respond(
        Method::GET,
        "/api/v3/config/downloadclient",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .config()
        .get::<config::DownloadClient>()
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "GET", "/api/v3/config/downloadclient", &[]);
}

#[tokio::test]
async fn download_client_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("download_client_config/minimal");
    let mut response = fixture.clone();
    response["checkForFinishedDownloadInterval"] = 60.into();
    let expected: models::DownloadClientConfigResource =
        serde_json::from_value(response.clone()).unwrap();
    server.respond(
        Method::PUT,
        "/api/v3/config/downloadclient/1",
        Canned::status(200).with_json(&response),
    );
    let sent_body_3 = fixture.clone();
    let result = common::client(&server)
        .config()
        .set::<config::DownloadClient>(serde_json::from_value(fixture).unwrap())
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "PUT", "/api/v3/config/downloadclient/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/downloadclient/1",
            &Matching {
                body: Some(&sent_body_3),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}

#[tokio::test]
async fn import_list_config_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("import_list_config/minimal");
    let expected: models::ImportListConfigResource =
        serde_json::from_value(fixture.clone()).unwrap();
    server.respond(
        Method::GET,
        "/api/v3/config/importlist",
        Canned::status(200).with_json(&fixture),
    );
    let result = common::client(&server)
        .config()
        .get::<config::ImportList>()
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "GET", "/api/v3/config/importlist", &[]);
}

#[tokio::test]
async fn import_list_config_set_round_trips() {
    let server = radarr_core::testing::InMemory::new();
    let fixture = common::fixture("import_list_config/minimal");
    let mut response = fixture.clone();
    response["listSyncLevel"] = "logOnly".into();
    let expected: models::ImportListConfigResource =
        serde_json::from_value(response.clone()).unwrap();
    server.respond(
        Method::PUT,
        "/api/v3/config/importlist/1",
        Canned::status(200).with_json(&response),
    );
    let sent_body_4 = fixture.clone();
    let result = common::client(&server)
        .config()
        .set::<config::ImportList>(serde_json::from_value(fixture).unwrap())
        .await
        .unwrap();
    assert_eq!(result, expected);
    common::assert_query(&server, "PUT", "/api/v3/config/importlist/1", &[]);
    assert!(
        requests_matching(
            &server,
            "PUT",
            "/api/v3/config/importlist/1",
            &Matching {
                body: Some(&sent_body_4),
                ..Matching::default()
            }
        ) > 0,
        "no matching PUT request"
    );
}
