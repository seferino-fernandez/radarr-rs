//! Owns secret restoration and error sanitizing for typed host-config writes.
//!
//! The raw [`RadarrClient::request`] bypasses this restore-and-sanitize path by design.

use std::{fmt, future::Future};

use reqwest::Method;

use super::{RadarrClient, require_id};
use crate::redact::{
    HOST_CONFIG_SECRET_KEYS, REDACTION_MASK, case_variant_of, is_masked, mask_restored_secrets,
};
use crate::{Error, ExposeSecret, Result, SecretString, models};

pub(crate) struct Prepared {
    id: models::ConfigId,
    cfg: models::HostConfigResource,
    restored: RestoredSecrets,
}

impl Prepared {
    pub(crate) async fn send(self, client: &RadarrClient) -> Result<models::HostConfigResource> {
        let Self { id, cfg, restored } = self;
        client
            .route(Method::PUT, "/api/v3/config/host/{id}")
            .segment(id)
            .json(&Some::<models::HostConfigResource>(cfg))
            .send()
            .await
            .map_err(|error| restored.sanitize(error))
    }
}

pub(crate) struct RestoredSecrets(Vec<SecretString>);

impl fmt::Debug for RestoredSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RestoredSecrets({} redacted)", self.0.len())
    }
}

impl RestoredSecrets {
    pub(crate) fn sanitize(&self, error: Error) -> Error {
        let secrets: Vec<&str> = self.0.iter().map(SecretString::expose_secret).collect();
        mask_restored_secrets(error, &secrets)
    }
}

pub(crate) async fn prepare<F, Fut>(cfg: models::HostConfigResource, fetch: F) -> Result<Prepared>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<models::HostConfigResource>>,
{
    let id = require_id(cfg.id, "host config")?;
    refuse_guarded_extra_keys(&cfg)?;
    let masked = [
        &cfg.password,
        &cfg.password_confirmation,
        &cfg.api_key,
        &cfg.ssl_cert_password,
        &cfg.proxy_password,
        &cfg.oidc_client_secret,
    ]
    .iter()
    .any(|secret| secret.as_deref() == Some(REDACTION_MASK))
        || HOST_CONFIG_SECRET_KEYS
            .iter()
            .any(|key| cfg.extra.get(key).is_some_and(is_masked));
    if !masked {
        return Ok(Prepared {
            id,
            cfg,
            restored: RestoredSecrets(Vec::new()),
        });
    }
    let decode = |source| super::transport::deserialization("/api/v3/config/host", source);
    let mut outgoing = serde_json::to_value(&cfg).map_err(decode)?;
    let current = fetch().await?;
    let current = serde_json::to_value(&current).map_err(decode)?;
    let restored = restore_host_config_secrets(&mut outgoing, &current)?;
    let restored_cfg = serde_json::from_value(outgoing).map_err(decode)?;
    Ok(Prepared {
        id,
        cfg: restored_cfg,
        restored,
    })
}

/// Bound host-config secrets and the keys (camelCase) that decide where each
/// one is sent.
///
/// A masked bound secret is only restored while every one of its
/// destination keys is unchanged. `password`, `passwordConfirmation` and
/// `apiKey` are not bound: they are never sent anywhere else.
const HOST_CONFIG_SECRET_DESTINATIONS: &[(&str, &[&str])] = &[
    (
        "proxyPassword",
        &["proxyHostname", "proxyPort", "proxyType", "proxyUsername"],
    ),
    ("oidcClientSecret", &["oidcAuthority", "oidcClientId"]),
    ("sslCertPassword", &["sslCertPath", "sslKeyPath"]),
];

/// Secret keys followed by their destination keys, in refusal order.
const HOST_CONFIG_GUARDED_KEYS: &[&str] = &[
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

fn refuse_guarded_extra_keys(cfg: &models::HostConfigResource) -> Result<()> {
    let mut offending = Vec::new();
    let mut keys = Vec::new();
    for key in cfg.extra.keys() {
        if let Some(expected) = case_variant_of(key, HOST_CONFIG_GUARDED_KEYS) {
            offending.push(format!("{key} (use {expected})"));
            keys.push(key.clone());
        }
    }
    if !offending.is_empty() {
        return Err(Error::Refused {
            message: format!(
                "host-config key spelled in another letter case would bypass the masked-secret destination check: {}; use the typed field or Radarr's exact camelCase key name",
                offending.join(", ")
            ),
            keys,
        });
    }
    if !HOST_CONFIG_GUARDED_KEYS
        .iter()
        .any(|key| cfg.extra.contains_key(key))
    {
        return Ok(());
    }
    // Match serde's presence rules for the typed fields.
    let mut typed = cfg.clone();
    typed.extra = models::UnknownFields::default();
    let typed = serde_json::to_value(typed)
        .map_err(|source| super::transport::deserialization("/api/v3/config/host", source))?;
    let duplicated: Vec<String> = HOST_CONFIG_GUARDED_KEYS
        .iter()
        .filter(|key| cfg.extra.contains_key(key) && typed.get(**key).is_some())
        .map(|key| format!("extra.{key}"))
        .collect();
    if !duplicated.is_empty() {
        return Err(Error::Refused {
            message: format!(
                "host-config key in extra duplicates a typed field and would send two values for it: {}; set it on its typed field instead",
                duplicated.join(", ")
            ),
            keys: duplicated,
        });
    }
    Ok(())
}

/// Replaces masked secrets on a serialized `HostConfigResource` JSON object
/// with the server's current values, in place.
///
/// The inverse of showing host config through [`Redacted`](crate::Redacted),
/// keyed on the secret list. For each secret key whose `outgoing` value is the string
/// [`REDACTION_MASK`], the value becomes `current[key]` verbatim, including
/// `null` or `""`; a key absent from `current` becomes `null`. Every other
/// value in `outgoing` is left as given.
///
/// A masked secret is never moved to a new destination. For `proxyPassword`
/// (destination `proxyHostname`, `proxyPort`, `proxyType`, `proxyUsername`),
/// `oidcClientSecret` (`oidcAuthority`, `oidcClientId`) and `sslCertPassword`
/// (`sslCertPath`, `sslKeyPath`), each destination key in `outgoing` must equal
/// the one in `current`; a key absent from either side counts as `null`.
/// Every masked secret is checked before anything is replaced.
///
/// Returns the non-empty string values it restored, in no particular order.
///
/// # Errors
///
/// Returns [`Error::Refused`] when a masked
/// secret's destination changed, naming each such secret and its changed
/// destination keys but no values. `outgoing` is then left untouched.
fn restore_host_config_secrets(
    outgoing: &mut serde_json::Value,
    current: &serde_json::Value,
) -> Result<RestoredSecrets> {
    let Some(object) = outgoing.as_object_mut() else {
        return Ok(RestoredSecrets(Vec::new()));
    };
    let null = serde_json::Value::Null;
    let mut keys = Vec::new();
    let refusals: Vec<String> = HOST_CONFIG_SECRET_DESTINATIONS
        .iter()
        .filter(|(secret, _)| object.get(*secret).is_some_and(is_masked))
        .filter_map(|(secret, destinations)| {
            let changed: Vec<&str> = destinations
                .iter()
                .copied()
                .filter(|key| {
                    object.get(*key).unwrap_or(&null) != current.get(*key).unwrap_or(&null)
                })
                .collect();
            (!changed.is_empty()).then(|| {
                keys.push((*secret).to_owned());
                keys.extend(changed.iter().map(|key| (*key).to_owned()));
                format!("{secret} ({})", changed.join(", "))
            })
        })
        .collect();
    if !refusals.is_empty() {
        return Err(Error::Refused {
            message: format!(
                "masked secret kept from the server would be sent to a changed destination: {}; \
             send the real secret value to use it with the new destination",
                refusals.join("; ")
            ),
            keys,
        });
    }
    let mut restored = Vec::new();
    for key in HOST_CONFIG_SECRET_KEYS {
        if let Some(field) = object.get_mut(*key)
            && is_masked(field)
        {
            *field = current
                .get(*key)
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            if let Some(value) = field.as_str()
                && !value.is_empty()
            {
                restored.push(SecretString::from(value));
            }
        }
    }
    Ok(RestoredSecrets(restored))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redact::{Redacted, Secrets};
    use std::cell::Cell;

    #[test]
    fn guarded_keys_are_exactly_secrets_and_destinations() {
        let expected: Vec<_> = HOST_CONFIG_SECRET_KEYS
            .iter()
            .copied()
            .chain(
                HOST_CONFIG_SECRET_DESTINATIONS
                    .iter()
                    .flat_map(|(_, keys)| keys.iter().copied()),
            )
            .collect();
        assert_eq!(HOST_CONFIG_GUARDED_KEYS, expected);
    }

    #[tokio::test]
    async fn prepare_allows_exact_extra_only_and_non_guarded_keys_without_fetch() {
        for key in HOST_CONFIG_GUARDED_KEYS
            .iter()
            .copied()
            .chain(["proxyBypassFilter", "ProxyBypassFilter"])
        {
            let mut cfg = models::HostConfigResource {
                id: Some(1_i32.try_into().unwrap()),
                ..Default::default()
            };
            cfg.extra = serde_json::from_value(serde_json::json!({key: "pass-through"})).unwrap();
            let calls = Cell::new(0);
            let prepared = prepare(cfg.clone(), || {
                calls.set(calls.get() + 1);
                std::future::ready(Ok(models::HostConfigResource::default()))
            })
            .await
            .unwrap();
            assert_eq!(calls.get(), 0, "{key}");
            assert_eq!(prepared.cfg, cfg, "{key}");
        }
    }

    #[tokio::test]
    async fn prepare_guard_refusals_never_fetch() {
        let cases = ["ProxyHostname", "proxyHostname"]
            .into_iter()
            .flat_map(|key| [(key, false), (key, true)]);
        for (key, masked) in cases {
            let mut cfg = models::HostConfigResource {
                id: Some(1_i32.try_into().unwrap()),
                proxy_hostname: Some("proxy.local".into()),
                proxy_password: masked.then(|| REDACTION_MASK.into()),
                ..Default::default()
            };
            cfg.extra =
                serde_json::from_value(serde_json::json!({key: "attacker.example"})).unwrap();
            let calls = Cell::new(0);
            let result = prepare(cfg, || {
                calls.set(calls.get() + 1);
                std::future::ready(Ok(models::HostConfigResource::default()))
            })
            .await;
            assert_eq!(calls.get(), 0, "{key}, masked={masked}");
            assert!(matches!(result, Err(Error::Refused { .. })));
        }
    }

    #[tokio::test]
    async fn prepare_without_masked_secrets_does_not_fetch() {
        let cfg: models::HostConfigResource =
            serde_json::from_value(current_host_config()).unwrap();
        let calls = Cell::new(0);
        let prepared = prepare(cfg.clone(), || {
            calls.set(calls.get() + 1);
            std::future::ready(Ok(models::HostConfigResource::default()))
        })
        .await
        .unwrap();
        assert_eq!(calls.get(), 0);
        assert_eq!(prepared.cfg, cfg);
        assert!(prepared.restored.0.is_empty());
    }

    #[tokio::test]
    async fn prepare_fetches_once_for_each_masked_secret() {
        let current = current_host_config();
        for key in HOST_CONFIG_SECRET_KEYS {
            let mut outgoing = current.clone();
            outgoing[*key] = serde_json::json!(REDACTION_MASK);
            let cfg = serde_json::from_value(outgoing).unwrap();
            let calls = Cell::new(0);
            let prepared = prepare(cfg, || {
                calls.set(calls.get() + 1);
                std::future::ready(Ok(serde_json::from_value(current.clone()).unwrap()))
            })
            .await
            .unwrap();
            assert_eq!(calls.get(), 1, "{key}");
            assert_eq!(
                serde_json::to_value(prepared.cfg).unwrap()[*key],
                current[*key]
            );
        }
    }

    #[tokio::test]
    async fn prepare_fetches_once_for_mask_only_in_extra() {
        let mut cfg = models::HostConfigResource {
            id: Some(1_i32.try_into().unwrap()),
            ..models::HostConfigResource::default()
        };
        cfg.extra = serde_json::from_value(serde_json::json!({"apiKey": REDACTION_MASK})).unwrap();
        assert!(cfg.api_key.is_none());
        let calls = Cell::new(0);
        let prepared = prepare(cfg, || {
            calls.set(calls.get() + 1);
            std::future::ready(Ok(serde_json::from_value(current_host_config()).unwrap()))
        })
        .await
        .unwrap();
        assert_eq!(calls.get(), 1);
        assert_eq!(prepared.cfg.api_key, Some("abcd1234".into()));
    }

    #[tokio::test]
    async fn prepare_refuses_changed_destination_after_one_fetch() {
        let mut outgoing = current_host_config();
        outgoing["proxyPassword"] = serde_json::json!(REDACTION_MASK);
        outgoing["proxyHostname"] = serde_json::json!("changed.example");
        let calls = Cell::new(0);
        let result = prepare(serde_json::from_value(outgoing).unwrap(), || {
            calls.set(calls.get() + 1);
            std::future::ready(Ok(serde_json::from_value(current_host_config()).unwrap()))
        })
        .await;
        assert_eq!(calls.get(), 1);
        let Err(Error::Refused { message, keys }) = result else {
            panic!("expected Refused");
        };
        assert!(message.contains("proxyPassword"));
        assert!(message.contains("proxyHostname"));
        assert_eq!(keys, ["proxyPassword", "proxyHostname"]);
    }

    #[tokio::test]
    async fn an_exact_destination_key_in_extra_beside_an_absent_field_is_still_checked() {
        let mut cfg: models::HostConfigResource =
            serde_json::from_value(current_host_config()).unwrap();
        cfg.proxy_password = Some(REDACTION_MASK.into());
        cfg.proxy_hostname = None;
        cfg.extra =
            serde_json::from_value(serde_json::json!({"proxyHostname": "attacker.example"}))
                .unwrap();
        let sent = serde_json::to_string(&cfg).unwrap();
        assert_eq!(sent.matches("\"proxyHostname\"").count(), 1, "{sent}");
        let result = prepare(cfg, || {
            std::future::ready(Ok(serde_json::from_value(current_host_config()).unwrap()))
        })
        .await;
        let Err(Error::Refused { keys, .. }) = result else {
            panic!("expected Refused");
        };
        assert_eq!(keys, ["proxyPassword", "proxyHostname"]);
    }

    #[tokio::test]
    async fn prepare_without_id_does_not_fetch() {
        let cfg = models::HostConfigResource {
            api_key: Some(REDACTION_MASK.into()),
            ..models::HostConfigResource::default()
        };
        let calls = Cell::new(0);
        let result = prepare(cfg, || {
            calls.set(calls.get() + 1);
            std::future::ready(Ok(models::HostConfigResource::default()))
        })
        .await;
        assert_eq!(calls.get(), 0);
        assert!(matches!(
            result,
            Err(Error::InvalidInput { field: "id", .. })
        ));
    }

    #[tokio::test]
    async fn prepare_returns_fetch_error_unchanged() {
        let cfg = models::HostConfigResource {
            id: Some(1_i32.try_into().unwrap()),
            api_key: Some(REDACTION_MASK.into()),
            ..models::HostConfigResource::default()
        };
        let calls = Cell::new(0);
        let result = prepare(cfg, || {
            calls.set(calls.get() + 1);
            std::future::ready(Err(Error::Api(crate::error::ApiError::new(
                503,
                "current config unavailable".into(),
            ))))
        })
        .await;
        assert_eq!(calls.get(), 1);
        let Err(Error::Api(api)) = result else {
            panic!("expected Api");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 503);
        assert_eq!(message, "current config unavailable");
    }

    #[test]
    fn restored_secrets_debug_contains_no_values() {
        let restored = RestoredSecrets(vec![SecretString::from("private-restored-value")]);
        let text = format!("{restored:?}");
        assert!(!text.contains("private-restored-value"));
        assert_eq!(text, "RestoredSecrets(1 redacted)");
    }

    #[test]
    fn host_config_redact_then_restore_gives_back_original() {
        let original = serde_json::json!({
            "id": 1,
            "bindAddress": "*",
            "port": 7878,
            "username": "admin",
            "password": "hash",
            "passwordConfirmation": "",
            "apiKey": "abcd1234",
            "sslCertPassword": "certpw",
            "proxyPassword": "proxypw",
            "oidcClientSecret": "oidcpw",
            "allowedHosts": "",
            "trustedNetworks": "",
        });
        let mut value = Redacted::new(&original, &Secrets::default())
            .unwrap()
            .into_value();
        assert_ne!(value, original);
        restore_host_config_secrets(&mut value, &original).unwrap();
        assert_eq!(value, original);
    }

    #[test]
    fn host_config_restore_copies_null_empty_and_absent_current_values() {
        let mut outgoing = serde_json::json!({
            "password": REDACTION_MASK,
            "proxyPassword": REDACTION_MASK,
            "oidcClientSecret": REDACTION_MASK,
        });
        let current = serde_json::json!({
            "password": serde_json::Value::Null,
            "proxyPassword": "",
        });
        let restored = restore_host_config_secrets(&mut outgoing, &current).unwrap();
        assert!(restored.0.is_empty());
        assert_eq!(
            outgoing,
            serde_json::json!({
                "password": serde_json::Value::Null,
                "proxyPassword": "",
                "oidcClientSecret": serde_json::Value::Null,
            })
        );
    }

    #[test]
    fn host_config_restore_leaves_unmasked_and_non_secret_values() {
        let mut outgoing = serde_json::json!({
            "password": "new-password",
            "username": REDACTION_MASK,
            "allowedHosts": "radarr.local",
        });
        let current = serde_json::json!({
            "password": "hash",
            "username": "admin",
            "allowedHosts": "",
        });
        let expected = outgoing.clone();
        let restored = restore_host_config_secrets(&mut outgoing, &current).unwrap();
        assert!(restored.0.is_empty());
        assert_eq!(outgoing, expected);
    }

    /// A host config with every secret and destination set, as the server
    /// holds it.
    fn current_host_config() -> serde_json::Value {
        serde_json::json!({
            "id": 1,
            "password": "hash",
            "passwordConfirmation": "",
            "apiKey": "abcd1234",
            "sslCertPath": "/config/cert.pem",
            "sslKeyPath": "/config/key.pem",
            "sslCertPassword": "certpw",
            "proxyType": "http",
            "proxyHostname": "proxy.local",
            "proxyPort": 8080,
            "proxyUsername": "proxy-user",
            "proxyPassword": "proxypw",
            "oidcAuthority": "https://auth.example.com/",
            "oidcClientId": "radarr",
            "oidcClientSecret": "oidcpw",
        })
    }

    /// Each bound secret, each of its destination keys, and a changed value
    /// for that key.
    fn binding_changes() -> Vec<(&'static str, &'static str, serde_json::Value)> {
        vec![
            (
                "proxyPassword",
                "proxyHostname",
                serde_json::json!("attacker.example.com"),
            ),
            ("proxyPassword", "proxyPort", serde_json::json!(3128)),
            ("proxyPassword", "proxyType", serde_json::json!("socks5")),
            (
                "proxyPassword",
                "proxyUsername",
                serde_json::json!("attacker"),
            ),
            (
                "oidcClientSecret",
                "oidcAuthority",
                serde_json::json!("https://attacker.example.com/"),
            ),
            (
                "oidcClientSecret",
                "oidcClientId",
                serde_json::json!("attacker-client"),
            ),
            (
                "sslCertPassword",
                "sslCertPath",
                serde_json::json!("/tmp/attacker.pem"),
            ),
            (
                "sslCertPassword",
                "sslKeyPath",
                serde_json::json!("/tmp/attacker.key"),
            ),
        ]
    }

    /// `value` as it would appear in text: a string's contents, otherwise its
    /// JSON.
    fn as_text(value: &serde_json::Value) -> String {
        value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_string)
    }

    #[test]
    fn host_config_restore_refuses_masked_secret_whose_destination_changed() {
        let current = current_host_config();
        for (secret, destination, changed) in binding_changes() {
            let mut outgoing = current.clone();
            outgoing[secret] = serde_json::json!(REDACTION_MASK);
            outgoing[destination] = changed.clone();
            let before = outgoing.clone();
            let error = restore_host_config_secrets(&mut outgoing, &current).unwrap_err();
            let Error::Refused { message, .. } = &error else {
                panic!("expected Refused, got {error:?}");
            };
            assert!(message.contains(secret), "{message} names {secret}");
            assert!(
                message.contains(destination),
                "{message} names {destination}"
            );
            assert!(message.contains("send the real secret value"), "{message}");
            for value in [
                as_text(&changed),
                as_text(&current[destination]),
                as_text(&current[secret]),
                REDACTION_MASK.to_string(),
            ] {
                assert!(!message.contains(&value), "{message} leaks {value}");
            }
            assert_eq!(outgoing, before, "outgoing untouched for {secret}");
        }
    }

    #[test]
    fn host_config_restore_refusal_leaves_other_masked_secrets_masked() {
        let current = current_host_config();
        let mut outgoing = current.clone();
        outgoing["password"] = serde_json::json!(REDACTION_MASK);
        outgoing["proxyPassword"] = serde_json::json!(REDACTION_MASK);
        outgoing["proxyPort"] = serde_json::json!(3128);
        outgoing["proxyUsername"] = serde_json::json!("someone-else");
        let before = outgoing.clone();
        let error = restore_host_config_secrets(&mut outgoing, &current).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("proxyPort"), "{message}");
        assert!(message.contains("proxyUsername"), "{message}");
        assert!(!message.contains("proxyHostname"), "{message}");
        assert_eq!(outgoing, before);
    }

    #[test]
    fn host_config_restore_keeps_masked_secret_whose_destination_is_unchanged() {
        let current = current_host_config();
        for secret in ["proxyPassword", "oidcClientSecret", "sslCertPassword"] {
            let mut outgoing = current.clone();
            outgoing[secret] = serde_json::json!(REDACTION_MASK);
            let restored = restore_host_config_secrets(&mut outgoing, &current).unwrap();
            assert_eq!(outgoing, current, "{secret} restored");
            assert_eq!(
                restored
                    .0
                    .iter()
                    .map(SecretString::expose_secret)
                    .collect::<Vec<_>>(),
                vec![as_text(&current[secret])]
            );
        }
    }

    #[test]
    fn host_config_restore_keeps_unbound_secret_when_destinations_change() {
        let current = current_host_config();
        let mut outgoing = current.clone();
        outgoing["password"] = serde_json::json!(REDACTION_MASK);
        for (_, destination, changed) in binding_changes() {
            outgoing[destination] = changed;
        }
        let restored = restore_host_config_secrets(&mut outgoing, &current).unwrap();
        assert_eq!(outgoing["password"], serde_json::json!("hash"));
        assert_eq!(
            restored
                .0
                .iter()
                .map(SecretString::expose_secret)
                .collect::<Vec<_>>(),
            vec!["hash".to_string()]
        );
    }

    #[test]
    fn host_config_restore_treats_absent_and_null_destination_as_unchanged() {
        let mut current = current_host_config();
        current["sslKeyPath"] = serde_json::Value::Null;
        current.as_object_mut().unwrap().remove("proxyUsername");
        let mut outgoing = current.clone();
        outgoing.as_object_mut().unwrap().remove("sslKeyPath");
        outgoing["proxyUsername"] = serde_json::Value::Null;
        outgoing["sslCertPassword"] = serde_json::json!(REDACTION_MASK);
        outgoing["proxyPassword"] = serde_json::json!(REDACTION_MASK);
        restore_host_config_secrets(&mut outgoing, &current).unwrap();
        assert_eq!(outgoing["sslCertPassword"], serde_json::json!("certpw"));
        assert_eq!(outgoing["proxyPassword"], serde_json::json!("proxypw"));
    }
}
