//! Checks that `Debug` output never prints the API key or another secret.

use radarr_core::{Config, RadarrClient, SecretString};

const KEY: &str = "debug-redaction-test-key-5f2c";

fn config() -> Config {
    Config {
        api_key: Some(SecretString::from(KEY.to_string())),
        ..Config::default()
    }
}

#[test]
fn config_debug_redacts_api_key() {
    let config = config();
    let debug = format!("{config:?}");
    assert!(!debug.contains(KEY), "{debug}");
    assert!(debug.contains("[REDACTED]"), "{debug}");
}

#[test]
fn client_debug_redacts_api_key() {
    let client = RadarrClient::from_config(&config()).unwrap();
    let debug = format!("{client:?}");
    assert!(!debug.contains(KEY), "{debug}");
    assert!(debug.contains("x-api-key"), "{debug}");
}

#[test]
fn host_config_debug_hides_the_api_key_and_passwords() {
    let host_config: radarr_core::models::HostConfigResource =
        serde_json::from_value(serde_json::json!({
            "id": 1,
            "username": "admin",
            "apiKey": "K",
            "password": "P",
            "passwordConfirmation": "P",
            "sslCertPassword": "P",
            "proxyPassword": "P",
            "oidcClientSecret": "P",
        }))
        .unwrap();
    let debug = format!("{host_config:?}");
    assert!(
        !debug.contains(r#""K""#) && !debug.contains(r#""P""#),
        "{debug}"
    );
    assert!(debug.contains("[REDACTED]"), "{debug}");
    assert!(debug.contains("admin"), "{debug}");
}

#[test]
fn provider_debug_hides_secret_fields_and_unknown_values() {
    let indexer: radarr_core::models::IndexerResource = serde_json::from_value(serde_json::json!({
        "id": 3,
        "name": "Synthetic Newznab",
        "fields": [
            {"name": "baseUrl", "value": "https://indexer.invalid", "privacy": "normal"},
            {"name": "apiKey", "value": "K", "privacy": "apiKey"},
            {"name": "passkey", "value": "S"},
        ],
        "futurePassword": "P",
    }))
    .unwrap();
    let debug = format!("{indexer:?}");
    assert!(
        !debug.contains(r#""K""#) && !debug.contains(r#""P""#) && !debug.contains(r#""S""#),
        "{debug}"
    );
    assert!(debug.contains("https://indexer.invalid"), "{debug}");
    let field = format!("{:?}", indexer.fields.unwrap()[1]);
    assert!(!field.contains(r#""K""#), "{field}");
}
