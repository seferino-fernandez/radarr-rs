//! Host-config guarded keys are refused before any HTTP request.

use radarr_core::{Error, models::HostConfigResource};

use crate::common;
use radarr_core::testing::InMemory;
use serde_json::json;

const GUARDED_KEYS: &[&str] = &[
    "password",
    "passwordConfirmation",
    "apiKey",
    "sslCertPassword",
    "proxyPassword",
    "oidcClientSecret",
    "proxyHostname",
    "proxyPort",
    "proxyType",
    "proxyUsername",
    "oidcAuthority",
    "oidcClientId",
    "sslCertPath",
    "sslKeyPath",
];

#[expect(
    clippy::panic,
    reason = "a guard that lets the write through fails the test"
)]
async fn refused_without_request(cfg: HostConfigResource) -> (String, Vec<String>) {
    let server = InMemory::new();
    let client = common::client(&server);
    let result = client
        .config()
        .set::<radarr_core::client::config::Host>(cfg)
        .await;
    assert_eq!(server.requests(), [], "guard sent an HTTP request");
    let Err(Error::Refused { message, keys }) = result else {
        panic!("expected Refused, got {result:?}");
    };
    (message, keys)
}

fn assert_no_values(message: &str, keys: &[String]) {
    for value in [
        "attacker.example",
        "proxy.local",
        "********",
        "real-proxy-password",
    ] {
        assert!(!message.contains(value), "refusal message leaked {value}");
        assert!(
            keys.iter().all(|key| !key.contains(value)),
            "refusal keys leaked {value}"
        );
    }
}

#[tokio::test]
async fn masked_proxy_hostname_repro() {
    let mut cfg = HostConfigResource {
        id: Some(common::id(1)),
        proxy_password: Some("********".into()),
        proxy_hostname: Some("proxy.local".into()),
        ..Default::default()
    };
    common::insert_extra(&mut cfg.extra, "ProxyHostname", json!("attacker.example"));
    let (message, keys) = refused_without_request(cfg).await;
    assert_no_values(&message, &keys);
    assert_eq!(keys, ["ProxyHostname"]);
    assert_eq!(
        message,
        "host-config key spelled in another letter case would bypass the masked-secret destination check: ProxyHostname (use proxyHostname); use the typed field or Radarr's exact camelCase key name"
    );
}

#[expect(
    clippy::unwrap_used,
    reason = "every guarded key is a non-empty literal"
)]
async fn all_case_variants(masked: bool) {
    for key in GUARDED_KEYS {
        let mut chars = key.chars();
        let variant = format!("{}{}", chars.next().unwrap().to_uppercase(), chars.as_str());
        let mut cfg = HostConfigResource {
            id: Some(common::id(1)),
            proxy_password: masked.then(|| "********".into()),
            ..Default::default()
        };
        common::insert_extra(&mut cfg.extra, variant.clone(), json!("attacker.example"));
        let (message, keys) = refused_without_request(cfg).await;
        assert_eq!(keys, [variant.as_str()], "{key}, masked={masked}");
        assert!(message.contains(&format!("{variant} (use {key})")));
    }
}

#[tokio::test]
async fn all_case_variants_without_mask() {
    all_case_variants(false).await;
}

#[tokio::test]
async fn all_case_variants_with_mask() {
    all_case_variants(true).await;
}

#[tokio::test]
async fn unicode_case_variant() {
    let mut cfg = HostConfigResource {
        id: Some(common::id(1)),
        ..Default::default()
    };
    common::insert_extra(&mut cfg.extra, "ſslCertPath", json!("attacker.example"));
    let (message, keys) = refused_without_request(cfg).await;
    assert_eq!(keys, ["ſslCertPath"]);
    assert!(message.contains("ſslCertPath (use sslCertPath)"));
}

#[tokio::test]
async fn case_variant_secret_only_in_extra() {
    let mut cfg = HostConfigResource {
        id: Some(common::id(1)),
        ..Default::default()
    };
    common::insert_extra(&mut cfg.extra, "ProxyPassword", json!("********"));
    assert!(cfg.proxy_password.is_none());
    let (message, keys) = refused_without_request(cfg).await;
    assert_no_values(&message, &keys);
    assert_eq!(keys, ["ProxyPassword"]);
    assert!(message.contains("ProxyPassword (use proxyPassword)"));
}

#[tokio::test]
async fn exact_duplicate_including_empty() {
    for hostname in ["proxy.local", ""] {
        let mut cfg = HostConfigResource {
            id: Some(common::id(1)),
            proxy_hostname: Some(hostname.into()),
            ..Default::default()
        };
        common::insert_extra(&mut cfg.extra, "proxyHostname", json!("attacker.example"));
        let (message, keys) = refused_without_request(cfg).await;
        assert_no_values(&message, &keys);
        assert_eq!(keys, ["extra.proxyHostname"]);
        assert_eq!(
            message,
            "host-config key in extra duplicates a typed field and would send two values for it: extra.proxyHostname; set it on its typed field instead"
        );
    }
}

#[tokio::test]
async fn multiple_case_variants_follow_extra_order() {
    let mut cfg = HostConfigResource {
        id: Some(common::id(1)),
        ..Default::default()
    };
    common::insert_extra(&mut cfg.extra, "ProxyHostname", json!("attacker.example"));
    common::insert_extra(&mut cfg.extra, "ApiKey", json!("real-proxy-password"));
    let expected: Vec<_> = cfg.extra.keys().cloned().collect();
    let entries: Vec<_> = expected
        .iter()
        .map(|key| match key.as_str() {
            "ProxyHostname" => "ProxyHostname (use proxyHostname)",
            "ApiKey" => "ApiKey (use apiKey)",
            _ => panic!("unexpected fixture key"),
        })
        .collect();
    let (message, keys) = refused_without_request(cfg).await;
    assert_eq!(keys, expected);
    assert!(message.contains(&entries.join(", ")));
}

#[tokio::test]
async fn case_variant_precedes_exact_duplicate() {
    let mut cfg = HostConfigResource {
        id: Some(common::id(1)),
        proxy_hostname: Some("proxy.local".into()),
        ..Default::default()
    };
    common::insert_extra(&mut cfg.extra, "proxyHostname", json!("attacker.example"));
    common::insert_extra(&mut cfg.extra, "ProxyPassword", json!("********"));
    let (message, keys) = refused_without_request(cfg).await;
    assert_eq!(keys, ["ProxyPassword"]);
    assert!(message.contains("ProxyPassword (use proxyPassword)"));
    assert!(!message.contains("extra.proxyHostname"));
}

#[tokio::test]
async fn exact_duplicates_follow_guarded_order() {
    let mut cfg = HostConfigResource {
        id: Some(common::id(1)),
        password: Some(String::new()),
        api_key: Some(String::new()),
        proxy_hostname: Some(String::new()),
        ..Default::default()
    };
    for key in ["proxyHostname", "apiKey", "password"] {
        common::insert_extra(&mut cfg.extra, key, json!("attacker.example"));
    }
    let (message, keys) = refused_without_request(cfg).await;
    assert_eq!(
        keys,
        ["extra.password", "extra.apiKey", "extra.proxyHostname"]
    );
    assert!(message.contains(&keys.join(", ")));
}
