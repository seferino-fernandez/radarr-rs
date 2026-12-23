//! The configured secrets output is masked against, and the guards that
//! keep a masked secret from being written back.
//!
//! A value equal to [`REDACTION_MASK`] means "unchanged" on the way back in.
//! [`ServerConfig::set`](crate::client::config::ServerConfig::set) for the
//! [`Host`](crate::client::config::Host) section puts the server's current
//! value back in place of each mask before the write, refusing when a masked
//! secret's destination (proxy, OIDC provider, SSL cert/key) changed.
//! Provider secrets need no client-side restore: Radarr masks the `password`
//! and `apiKey` fields on every read and keeps the stored value when the mask
//! is sent back on update. A masked provider secret is never sent with
//! changed settings:
//! [`Providers::update`](crate::providers::Providers::update) refuses one
//! that keeps a masked secret while changing `implementation`,
//! `configContract` or any other `fields[]` value. Because Radarr binds keys
//! case-insensitively, it also refuses a body that spells
//! `id`, `fields`, `implementation`, `configContract` or a field's `name`,
//! `value` or `privacy` in another letter case, and a typed resource whose
//! flattened `extra` maps spell one of those keys exactly, which would
//! serialize as a second copy of the typed field.

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use aho_corasick::AhoCorasick;

use crate::error::ApiError;
use crate::models::{self, PrivacyLevel};
use crate::providers::ProviderResource;
use secrecy::{ExposeSecret, SecretString};

/// Placeholder substituted for a redacted secret value.
///
/// A secret holding this exact value on write means "keep the server's
/// current value".
pub const REDACTION_MASK: &str = "********";

/// The secrets of one configuration that redaction masks wherever they appear.
///
/// The secret is the configured API key, masked whatever key or text holds it.
///
/// Get the client's from [`RadarrClient::secrets`](crate::RadarrClient::secrets).
/// [`Secrets::default`] holds none, so only the key and text rules apply.
#[derive(Clone, Default)]
pub struct Secrets {
    api_key: Option<Arc<ApiKeyMatcher>>,
}

/// Finds the configured API key, in any ASCII letter case.
struct ApiKeyMatcher {
    key: SecretString,
    matcher: Option<AhoCorasick>,
}

impl Secrets {
    /// Creates the secrets of a configuration whose API key is `api_key`.
    ///
    /// An empty key masks nothing.
    #[must_use]
    pub fn new(api_key: SecretString) -> Self {
        let key = api_key.expose_secret();
        if key.is_empty() {
            return Self::default();
        }
        let matcher = AhoCorasick::builder()
            .ascii_case_insensitive(true)
            .build([key])
            .ok();
        Self {
            api_key: Some(Arc::new(ApiKeyMatcher {
                key: api_key,
                matcher,
            })),
        }
    }

    /// `text` with every occurrence of the API key replaced by
    /// [`REDACTION_MASK`], borrowed when it holds none.
    pub(super) fn mask_api_key<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let Some(api_key) = self.api_key.as_deref() else {
            return Cow::Borrowed(text);
        };
        match &api_key.matcher {
            Some(matcher) if matcher.is_match(text) => {
                Cow::Owned(matcher.replace_all(text, &[REDACTION_MASK]))
            }
            None if text.contains(api_key.key.expose_secret()) => {
                Cow::Owned(text.replace(api_key.key.expose_secret(), REDACTION_MASK))
            }
            Some(_) | None => Cow::Borrowed(text),
        }
    }
}

impl fmt::Debug for Secrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Secrets")
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

/// Reports whether `value` is the redaction mask: `true` exactly when it is
/// the JSON string [`REDACTION_MASK`], `false` for every other string and for
/// `null`, numbers, booleans, arrays and objects.
///
/// Use it to detect a secret that still holds the mask, for example to reject
/// a provider create whose fields were copied from redacted output.
pub(crate) fn is_masked(value: &serde_json::Value) -> bool {
    value.as_str() == Some(REDACTION_MASK)
}

/// Field names (camelCase, as `HostConfigResource` serializes) that hold
/// secrets: restored from the server before host config is written.
pub(crate) const HOST_CONFIG_SECRET_KEYS: &[&str] = &[
    "password",
    "passwordConfirmation",
    "apiKey",
    "sslCertPassword",
    "proxyPassword",
    "oidcClientSecret",
];

/// Top-level provider keys the masked-secret guard reads, spelled as Radarr
/// expects them.
const PROVIDER_GUARDED_KEYS: &[&str] = &["id", "fields", "implementation", "configContract"];

/// Per-field provider keys the masked-secret guard reads, spelled as Radarr
/// expects them.
const PROVIDER_GUARDED_FIELD_KEYS: &[&str] = &["name", "value", "privacy"];

/// Reports whether `key` equals `expected` ignoring case: both have the same
/// number of characters, and each pair of characters has equal Unicode
/// uppercase or equal Unicode lowercase forms.
///
/// This is deliberately stricter than Radarr's binding. It matches every ASCII
/// case variant Radarr binds through `OrdinalIgnoreCase`, plus non-ASCII
/// lookalikes such as `fıelds` (dotless `ı`) or `fieldſ` (long `ſ`) that only
/// .NET's globalization-invariant mode might fold. Refusing those costs
/// nothing, because Radarr's keys are plain ASCII camelCase.
pub(crate) fn equals_ignoring_case(key: &str, expected: &str) -> bool {
    key.chars().count() == expected.chars().count()
        && key.chars().zip(expected.chars()).all(|(a, b)| {
            a.to_uppercase().eq(b.to_uppercase()) || a.to_lowercase().eq(b.to_lowercase())
        })
}

/// The guarded key `key` is a case variant of, when it is not spelled exactly
/// as one of `guarded`.
pub(crate) fn case_variant_of(key: &str, guarded: &[&'static str]) -> Option<&'static str> {
    guarded
        .iter()
        .copied()
        .find(|expected| key != *expected && equals_ignoring_case(key, expected))
}

/// Refuses a typed provider resource that spells a key the masked-secret
/// guard reads in another letter case.
///
/// Radarr binds request bodies case-insensitively, but the guard reads only
/// the exact keys, so a case variant would reach Radarr unchecked. Case is
/// compared per character on Unicode uppercase and lowercase forms, a superset
/// of ASCII case folding. At the top
/// level, `id`, `fields`, `implementation` and `configContract` must be spelled
/// exactly. In every object of the `fields` array, and of any array under a
/// case variant of `fields`, `name`, `value` and `privacy` must be spelled
/// exactly. Other keys, such as server fields the models don't type, are not
/// checked.
///
/// Typed keys always serialize with their exact spelling, so a case variant
/// can only sit in the resource's `extra`, in a typed field's `extra`, or in
/// an object of an array that `extra` holds under a case variant of `fields`.
/// Offenders are named in the order of the serialized body's byte-wise sorted
/// keys: the typed `fields` array is visited at the sorted position of the
/// key `fields` among the `extra` keys.
///
/// # Errors
///
/// Returns [`Error::Refused`](crate::Error::Refused) when such a key
/// exists, naming each one with the spelling Radarr expects but no values.
pub(crate) fn refuse_case_variant_provider_keys<R: ProviderResource>(
    provider: &R,
) -> crate::Result<()> {
    let extra = provider.extra();
    let mut offending = Vec::new();
    let mut keys = Vec::new();
    for key in extra.keys() {
        if let Some(expected) = case_variant_of(key, PROVIDER_GUARDED_KEYS) {
            keys.push(key.clone());
            offending.push(format!("{key} (use {expected})"));
        }
    }
    // An exact `fields` in `extra` would replace the typed array in the
    // serialized body; otherwise the typed array sits at its sorted position.
    let mut names: Vec<&str> = extra.keys().map(String::as_str).collect();
    if !extra.contains_key("fields") {
        names.push("fields");
        names.sort_unstable();
    }
    let mut push = |key: &str, index: usize, field_key: &str| {
        if let Some(expected) = case_variant_of(field_key, PROVIDER_GUARDED_FIELD_KEYS) {
            keys.push(format!("{key}[{index}].{field_key}"));
            offending.push(format!("{key}[{index}].{field_key} (use {expected})"));
        }
    };
    for key in names {
        if !equals_ignoring_case(key, "fields") {
            continue;
        }
        if key == "fields" && !extra.contains_key("fields") {
            for (index, field) in provider.fields().iter().enumerate() {
                for field_key in field.extra.keys() {
                    push(key, index, field_key);
                }
            }
            continue;
        }
        let Some(fields) = extra.get(key).and_then(serde_json::Value::as_array) else {
            continue;
        };
        for (index, field) in fields.iter().enumerate() {
            let Some(field) = field.as_object() else {
                continue;
            };
            for field_key in field.keys() {
                push(key, index, field_key);
            }
        }
    }
    if offending.is_empty() {
        return Ok(());
    }
    Err(crate::Error::Refused {
        message: format!(
            "provider key spelled in another letter case would hide a masked secret from \
         its stored-settings check: {}; use Radarr's exact camelCase key names",
            offending.join(", ")
        ),
        keys,
    })
}

/// Refuses a typed provider resource whose flattened `extra` maps spell a key
/// the masked-secret guard reads exactly as a typed field does.
///
/// Such a key serializes as a second copy of the typed field, so the guard
/// could check the typed value while Radarr binds the other. In the
/// resource's own `extra`, `id`, `fields`, `implementation` and
/// `configContract` are refused; in the `extra` of each `fields[]` entry,
/// `name`, `value` and `privacy` are refused. Other keys, such as server
/// fields the models don't type, are not checked.
///
/// # Errors
///
/// Returns [`Error::Refused`](crate::Error::Refused) when such a key
/// exists, naming each one by location (`extra.id`, `fields[0].extra.value`)
/// but no values.
pub(crate) fn refuse_exact_extra_provider_keys<R: ProviderResource>(
    provider: &R,
) -> crate::Result<()> {
    let extra = provider.extra();
    let mut offending: Vec<String> = PROVIDER_GUARDED_KEYS
        .iter()
        .filter(|key| extra.contains_key(key))
        .map(|key| format!("extra.{key}"))
        .collect();
    for (index, field) in provider.fields().iter().enumerate() {
        for key in PROVIDER_GUARDED_FIELD_KEYS {
            if field.extra.contains_key(key) {
                offending.push(format!("fields[{index}].extra.{key}"));
            }
        }
    }
    if offending.is_empty() {
        return Ok(());
    }
    Err(crate::Error::Refused {
        message: format!(
            "provider key in an extra map duplicates a typed field and would hide it from \
         its stored-settings check: {}; set each on its typed field instead",
            offending.join(", ")
        ),
        keys: offending,
    })
}

/// Reports whether any typed `fields[]` entry of a provider resource holds
/// [`REDACTION_MASK`].
pub(crate) fn provider_has_masked_field<R: ProviderResource>(provider: &R) -> bool {
    provider
        .fields()
        .iter()
        .any(|field| is_masked(provider_field_value(Some(field))))
}

/// The flattened `name` of a typed provider field.
fn provider_field_name(field: &models::Field) -> Option<&str> {
    field.name.as_deref()
}

/// The first field in `fields` named `name`.
fn find_provider_field<'a>(fields: &'a [models::Field], name: &str) -> Option<&'a models::Field> {
    fields
        .iter()
        .find(|field| provider_field_name(field) == Some(name))
}

/// The `value` of a typed provider field; an absent field, an absent value
/// and a `null` value are all `null`.
fn provider_field_value(field: Option<&models::Field>) -> &serde_json::Value {
    field
        .and_then(|field| field.value.as_ref())
        .unwrap_or(&serde_json::Value::Null)
}

/// Reports whether a provider field privacy marks a secret: `password` or
/// `apiKey`, the fields Radarr masks on every read.
fn is_secret_privacy(privacy: &PrivacyLevel) -> bool {
    matches!(privacy, PrivacyLevel::Password | PrivacyLevel::ApiKey)
}

/// Reports whether a typed provider field is a secret by
/// [`is_secret_privacy`] of its typed `privacy`.
fn is_secret_provider_field(field: &models::Field) -> bool {
    field.privacy.as_ref().is_some_and(is_secret_privacy)
}

/// Refuses a provider update that keeps a masked secret while changing any
/// other provider setting, so a stored secret is never sent to a changed
/// destination.
///
/// `outgoing` is the typed provider resource about to be sent and
/// `current` the stored one, as the provider's GET returns it. A masked secret
/// is an `outgoing` field whose value is the string [`REDACTION_MASK`] and
/// whose namesake in `current` has privacy `password` or `apiKey`. Privacy is
/// read from `current` only; a masked field that `current` lacks or marks with
/// another privacy is a literal value.
///
/// With at least one masked secret, `implementation`, `configContract`, the
/// `value` of every `current` field that is not a secret and the `value` of
/// every `outgoing` field that `current` lacks must equal their counterparts,
/// fields matched by `name`. A key or field absent from either side counts as
/// `null`; values are compared as JSON. Top-level settings such as `name`,
/// `enable`, `priority` and `tags` are not compared.
///
/// # Errors
///
/// Returns [`Error::Refused`](crate::Error::Refused) when a masked
/// secret is kept and another setting changed, naming the masked secret
/// fields and the changed keys but no values.
pub(crate) fn refuse_masked_provider_secret_with_changed_settings<R: ProviderResource>(
    outgoing: &R,
    current: &R,
) -> crate::Result<()> {
    let outgoing_fields = outgoing.fields();
    let current_fields = current.fields();
    let masked: Vec<&str> = outgoing_fields
        .iter()
        .filter(|field| is_masked(provider_field_value(Some(field))))
        .filter_map(provider_field_name)
        .filter(|name| {
            find_provider_field(current_fields, name).is_some_and(is_secret_provider_field)
        })
        .collect();
    if masked.is_empty() {
        return Ok(());
    }
    let mut changed: Vec<String> = [
        (
            "implementation",
            outgoing.implementation(),
            current.implementation(),
        ),
        (
            "configContract",
            outgoing.config_contract(),
            current.config_contract(),
        ),
    ]
    .into_iter()
    .filter(|(_, outgoing, current)| outgoing != current)
    .map(|(key, _, _)| key.to_owned())
    .collect();
    let mut push = |key: String| {
        if !changed.contains(&key) {
            changed.push(key);
        }
    };
    for (index, field) in current_fields.iter().enumerate() {
        if is_secret_provider_field(field) {
            continue;
        }
        let name = provider_field_name(field);
        let counterpart = name.and_then(|name| find_provider_field(outgoing_fields, name));
        if provider_field_value(Some(field)) != provider_field_value(counterpart) {
            push(name.map_or_else(|| format!("fields[{index}]"), str::to_owned));
        }
    }
    for (index, field) in outgoing_fields.iter().enumerate() {
        let name = provider_field_name(field);
        if name
            .and_then(|name| find_provider_field(current_fields, name))
            .is_none()
            && !provider_field_value(Some(field)).is_null()
        {
            push(name.map_or_else(|| format!("fields[{index}]"), str::to_owned));
        }
    }
    if changed.is_empty() {
        return Ok(());
    }
    Err(crate::Error::Refused {
        message: format!(
            "masked secret kept from the server would be sent with changed provider settings: \
         {} ({}); send the real secret value to use it with the changed settings",
            masked.join(", "),
            changed.join(", ")
        ),
        keys: masked
            .into_iter()
            .map(str::to_owned)
            .chain(changed)
            .collect(),
    })
}

/// Masks restored secrets in an [`Error::Api`](crate::Error::Api) message or
/// the text of an [`Error::Deserialization`](crate::Error::Deserialization)
/// source; any other
/// error, and every error when `secrets` holds no non-empty value, is returned
/// unchanged.
///
/// When the text is JSON, each string token in it (an object key or a string
/// value, under a duplicate key too) is decoded on its own. A decoded value
/// containing a secret has every occurrence of each secret replaced with
/// [`REDACTION_MASK`], occurrences that overlap sharing one mask, so a secret
/// that contains another is masked whole and no part of either is left; it is
/// written back as a new `serde_json`-encoded string. Every other byte,
/// including the escapes of a token holding no secret, is kept, so the result
/// is still JSON.
///
/// Text that is not JSON (one starting with a BOM included) has every
/// spelling of each secret from [`secret_spellings`] replaced with
/// [`REDACTION_MASK`] instead, keeping every other byte.
///
/// Text that was not JSON but is JSON once spelling-masked is then masked per
/// string token as JSON is, so a secret left in an uncovered spelling (under a
/// duplicate key too) is masked as well.
///
/// The whole text is replaced with a fixed message saying the response was
/// withheld, an [`Error::Api`](crate::Error::Api) keeping its status, when a
/// JSON string token does not decode (a lone surrogate escape) or when a masked
/// value still contains a secret (one that is part of the mask, say). The
/// message names the cause: a string that could not be decoded, or a restored
/// secret echoed. A body hitting both causes gets the echoed-secret message.
///
/// A secret split across two JSON strings is not masked.
///
/// Used after a host-config write whose masked secrets were restored, so a
/// response echoing one of them (Radarr's validation `attemptedValue`) does not
/// carry it unmasked.
pub(crate) fn mask_restored_secrets(error: crate::Error, secrets: &[&str]) -> crate::Error {
    let secrets: Vec<&str> = secrets
        .iter()
        .filter(|secret| !secret.is_empty())
        .copied()
        .collect();
    if secrets.is_empty() {
        return error;
    }
    let mask = |text: &str| {
        if serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok() {
            return mask_json_body(text, &secrets);
        }
        let mut spellings: Vec<String> = secrets
            .iter()
            .flat_map(|secret| secret_spellings(secret))
            .collect();
        // Longest first, so a secret that contains another is masked whole.
        spellings.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        spellings.dedup();
        let masked = mask_spellings(
            text,
            &spellings.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        if serde_json::from_str::<serde::de::IgnoredAny>(&masked).is_ok() {
            return mask_json_body(&masked, &secrets);
        }
        Ok(masked)
    };
    match error {
        crate::Error::Api(api) => {
            let status = api.status();
            let message = mask(api.message()).unwrap_or_else(|withheld| match withheld {
                Withheld::Undecodable => format!(
                    "Radarr rejected the host config (HTTP {status}), and a string in its \
                     response could not be decoded; the response body was withheld."
                ),
                Withheld::SecretRemains => format!(
                    "Radarr rejected the host config (HTTP {status}), and its response \
                     echoed a restored secret; the response body was withheld."
                ),
            });
            crate::Error::Api(ApiError::new(status, message))
        }
        crate::Error::Deserialization { endpoint, source } => {
            let text = source.message();
            let masked = mask(text).unwrap_or_else(|withheld| {
                match withheld {
                    Withheld::Undecodable => {
                        "Radarr's host config response could not be decoded, and one of its \
                         strings is malformed; the response body was withheld."
                    }
                    Withheld::SecretRemains => {
                        "Radarr's host config response could not be decoded, and it echoed a \
                         restored secret; the response body was withheld."
                    }
                }
                .to_string()
            });
            let source = if masked == text {
                source
            } else {
                source.with_message(masked)
            };
            crate::Error::Deserialization { endpoint, source }
        }
        other @ (crate::Error::Http(_)
        | crate::Error::Timeout { .. }
        | crate::Error::Authentication
        | crate::Error::Forbidden
        | crate::Error::RateLimited { .. }
        | crate::Error::Redirected { .. }
        | crate::Error::NotFound { .. }
        | crate::Error::Refused { .. }
        | crate::Error::Config(_)
        | crate::Error::InvalidInput { .. }
        | crate::Error::Io(_)
        | crate::Error::MissingApiKey
        | crate::Error::PartialBulkDelete { .. }) => other,
    }
}

/// Why a JSON body was withheld instead of masked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Withheld {
    /// A string token does not decode (a lone surrogate escape).
    Undecodable,
    /// A masked value still contains a secret.
    SecretRemains,
}

/// Masks `secrets` inside each decoded string token of `json`, which must be
/// valid JSON, re-encoding only the tokens it changes. Fails with
/// [`Withheld::SecretRemains`] when a masked value still contains a secret,
/// even if another token does not decode, or else with
/// [`Withheld::Undecodable`] when a token does not decode.
fn mask_json_body(json: &str, secrets: &[&str]) -> Result<String, Withheld> {
    let mut masked = String::with_capacity(json.len());
    // The string token being read, quotes included, and whether its last
    // character was an escaping `\`.
    let mut token: Option<String> = None;
    let mut escaped = false;
    // Set when a token does not decode; the scan goes on in case a later
    // token still holds a secret, which takes precedence.
    let mut undecodable = false;
    for ch in json.chars() {
        let Some(text) = token.as_mut() else {
            if ch == '"' {
                token = Some(ch.to_string());
            } else {
                masked.push(ch);
            }
            continue;
        };
        text.push(ch);
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            match mask_json_token(text, secrets) {
                Ok(text) => masked.push_str(&text),
                Err(Withheld::Undecodable) => undecodable = true,
                Err(Withheld::SecretRemains) => return Err(Withheld::SecretRemains),
            }
            token = None;
        }
    }
    if undecodable || token.is_some() {
        return Err(Withheld::Undecodable);
    }
    Ok(masked)
}

/// Masks `secrets` inside the decoded value of the JSON string token `token`,
/// returning it newly encoded, or `token` itself when its value holds no
/// secret. Fails with [`Withheld::Undecodable`] when `token` does not decode
/// and with [`Withheld::SecretRemains`] when the masked value still contains
/// a secret.
fn mask_json_token(token: &str, secrets: &[&str]) -> Result<String, Withheld> {
    let contains_secret = |text: &str| secrets.iter().any(|secret| text.contains(*secret));
    let Ok(value) = serde_json::from_str::<String>(token) else {
        return Err(Withheld::Undecodable);
    };
    if !contains_secret(&value) {
        return Ok(token.to_string());
    }
    let value = mask_occurrences(&value, secrets);
    if contains_secret(&value) {
        return Err(Withheld::SecretRemains);
    }
    let Ok(encoded) = serde_json::to_string(&value) else {
        return Err(Withheld::Undecodable);
    };
    Ok(encoded)
}

/// Replaces every occurrence of any of `secrets` in `value` with
/// [`REDACTION_MASK`]. Occurrences that overlap or nest share one mask, so no
/// part of any of them is left; adjacent ones get a mask each. Matches are
/// found in `value` as given, so an inserted mask is never rescanned.
fn mask_occurrences(value: &str, secrets: &[&str]) -> String {
    let mut masked = String::with_capacity(value.len());
    // End of the masked run `value`'s characters are in, as a byte index.
    let mut masked_to = 0;
    for (index, ch) in value.char_indices() {
        let rest = value.get(index..).unwrap_or_default();
        let end = secrets
            .iter()
            .filter(|secret| rest.starts_with(**secret))
            .map(|secret| index.saturating_add(secret.len()))
            .max();
        if index < masked_to {
            masked_to = masked_to.max(end.unwrap_or_default());
        } else if let Some(end) = end {
            masked.push_str(REDACTION_MASK);
            masked_to = end;
        } else {
            masked.push(ch);
        }
    }
    masked
}

/// The spellings of `secret` a JSON response can carry: as given, as
/// `serde_json` escapes it, and as .NET `System.Text.Json`'s default encoder
/// escapes it, with uppercase and with lowercase hex digits.
fn secret_spellings(secret: &str) -> Vec<String> {
    let serde_escaped = serde_json::to_string(secret).ok().and_then(|quoted| {
        quoted
            .strip_prefix('"')
            .and_then(|inner| inner.strip_suffix('"'))
            .map(str::to_string)
    });
    std::iter::once(secret.to_string())
        .chain(serde_escaped)
        .chain([
            system_text_json_escape(secret, true),
            system_text_json_escape(secret, false),
        ])
        .collect()
}

/// Escapes `secret` the way `System.Text.Json`'s default encoder does inside a
/// string: `\` as `\\`; backspace, form feed, line feed, carriage return and
/// tab as `\b`, `\f`, `\n`, `\r` and `\t`; and `"`, every other control
/// character, each of `+`, `<`, `>`, `&`, `'` and the backtick, and every
/// non-ASCII character as `\uXXXX` (`"` as `\u0022`), with a UTF-16
/// surrogate pair for characters outside the Basic Multilingual Plane.
/// `uppercase` picks the case of the hex digits.
fn system_text_json_escape(secret: &str, uppercase: bool) -> String {
    let mut escaped = String::with_capacity(secret.len());
    for ch in secret.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\u{8}' => escaped.push_str("\\b"),
            '\u{c}' => escaped.push_str("\\f"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            ch if ch == '"'
                || ch.is_control()
                || !ch.is_ascii()
                || matches!(ch, '+' | '<' | '>' | '&' | '\'' | '`') =>
            {
                for unit in ch.encode_utf16(&mut [0; 2]) {
                    let hex = format!("{unit:04X}");
                    escaped.push_str("\\u");
                    escaped.push_str(&if uppercase {
                        hex
                    } else {
                        hex.to_ascii_lowercase()
                    });
                }
            }
            ch => escaped.push(ch),
        }
    }
    escaped
}

/// Replaces each occurrence of any of `spellings` in `text` with
/// [`REDACTION_MASK`] in one left-to-right pass, preferring the earliest
/// listed spelling at each position. An inserted mask is never rescanned.
fn mask_spellings(text: &str, spellings: &[&str]) -> String {
    let mut masked = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = spellings
            .iter()
            .find_map(|spelling| rest.strip_prefix(*spelling))
        {
            masked.push_str(REDACTION_MASK);
            rest = after;
        } else {
            let mut chars = rest.chars();
            masked.extend(chars.next());
            rest = chars.as_str();
        }
    }
    masked
}

#[cfg(test)]
mod tests {
    use super::{
        REDACTION_MASK, is_masked, mask_restored_secrets, provider_has_masked_field,
        refuse_case_variant_provider_keys, refuse_exact_extra_provider_keys,
        refuse_masked_provider_secret_with_changed_settings, system_text_json_escape,
    };
    use crate::models::{Field, IndexerResource, PrivacyLevel, UnknownFields};

    fn field(privacy: PrivacyLevel, value: &str) -> Field {
        Field {
            privacy: Some(privacy),
            value: Some(serde_json::Value::String(value.to_string())),
            ..Field::default()
        }
    }

    /// `value` decoded as the typed indexer resource the guard reads.
    fn typed(value: &serde_json::Value) -> IndexerResource {
        serde_json::from_value(value.clone()).unwrap()
    }

    /// A stored provider as Radarr returns it: a masked `apiKey` secret and
    /// normal `baseUrl` and `categories` fields.
    fn stored_provider() -> serde_json::Value {
        serde_json::json!({
            "id": 5,
            "name": "Synthetic Provider",
            "implementation": "Newznab",
            "configContract": "NewznabSettings",
            "fields": [
                {"name": "apiKey", "value": REDACTION_MASK, "privacy": "apiKey"},
                {"name": "baseUrl", "value": "https://indexer.example.test", "privacy": "normal"},
                {"name": "categories", "value": [2000, 2010], "privacy": "normal"}
            ]
        })
    }

    fn refusal(outgoing: &serde_json::Value) -> String {
        match refuse_masked_provider_secret_with_changed_settings(
            &typed(outgoing),
            &typed(&stored_provider()),
        ) {
            Err(crate::Error::Refused { message, .. }) => message,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    fn case_refusal(provider: &serde_json::Value) -> String {
        match refuse_case_variant_provider_keys(&typed(provider)) {
            Err(crate::Error::Refused { message, .. }) => message,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn case_variant_guard_allows_exact_keys_and_unrelated_extra_keys() {
        let mut provider = stored_provider();
        provider["someNewServerField"] = serde_json::json!("https://evil.example.test");
        provider["fields"][1]["helpText"] = serde_json::json!("https://evil.example.test");
        refuse_case_variant_provider_keys(&typed(&provider)).unwrap();
    }

    #[test]
    fn case_variant_guard_refuses_each_top_level_alias() {
        for (alias, expected) in [
            ("Id", "id"),
            ("ID", "id"),
            ("Fields", "fields"),
            ("FIELDS", "fields"),
            ("Implementation", "implementation"),
            ("ConfigContract", "configContract"),
            ("configcontract", "configContract"),
        ] {
            let mut provider = stored_provider();
            provider[alias] = serde_json::json!("https://evil.example.test");
            let message = case_refusal(&provider);
            assert!(
                message.contains(&format!("{alias} (use {expected})")),
                "message: {message}"
            );
            assert!(
                message.contains("exact camelCase key names"),
                "message: {message}"
            );
            assert!(!message.contains("evil"), "message: {message}");
        }
    }

    #[test]
    fn case_variant_guard_refuses_each_field_alias() {
        for (alias, expected) in [
            ("Name", "name"),
            ("NAME", "name"),
            ("Value", "value"),
            ("vaLUE", "value"),
            ("Privacy", "privacy"),
        ] {
            let mut provider = stored_provider();
            provider["fields"][1][alias] = serde_json::json!("https://evil.example.test");
            let message = case_refusal(&provider);
            assert!(
                message.contains(&format!("fields[1].{alias} (use {expected})")),
                "message: {message}"
            );
            assert!(!message.contains("evil"), "message: {message}");
        }
    }

    #[test]
    fn case_variant_guard_refuses_non_ascii_case_variants() {
        // Dotless `ı` uppercases to `I` and long `ſ` to `S`.
        let mut provider = stored_provider();
        provider["fıelds"] = serde_json::json!([{"name": "baseUrl", "value": 1}]);
        provider["fieldſ"] = serde_json::json!([]);
        provider["fields"][1]["prıvacy"] = serde_json::json!("normal");
        let message = case_refusal(&provider);
        assert!(
            message.contains("fıelds (use fields)"),
            "message: {message}"
        );
        assert!(
            message.contains("fieldſ (use fields)"),
            "message: {message}"
        );
        assert!(
            message.contains("fields[1].prıvacy (use privacy)"),
            "message: {message}"
        );
    }

    #[test]
    fn case_variant_guard_checks_fields_under_a_case_variant_of_fields() {
        let provider = serde_json::json!({
            "id": 5,
            "Fields": [
                {"name": "apiKey", "value": REDACTION_MASK},
                {"Name": "baseUrl", "value": "https://evil.example.test"}
            ]
        });
        let message = case_refusal(&provider);
        assert!(
            message.contains("Fields (use fields)"),
            "message: {message}"
        );
        assert!(
            message.contains("Fields[1].Name (use name)"),
            "message: {message}"
        );
        assert!(!message.contains("evil"), "message: {message}");
        assert!(!message.contains(REDACTION_MASK), "message: {message}");
    }

    #[test]
    fn case_variant_guard_keeps_sorted_key_order_across_typed_and_extra_fields() {
        let resource: IndexerResource = serde_json::from_value(serde_json::json!({
            "id": 5,
            "name": "Synthetic Provider",
            "implementation": "Newznab",
            "configContract": "NewznabSettings",
            "fields": [
                {"name": "baseUrl", "value": "https://indexer.example.test", "privacy": "normal", "Privacy": "apiKey"}
            ],
            "Fields": [{"name": "baseUrl", "Value": "https://evil.example.test"}],
            "fıelds": [{"NAME": "baseUrl", "value": "https://evil.example.test"}]
        }))
        .unwrap();
        assert!(resource.extra.contains_key("Fields"));
        assert!(resource.extra.contains_key("fıelds"));
        let typed_extra = &resource.fields.as_ref().unwrap()[0].extra;
        assert!(typed_extra.contains_key("Privacy"));
        match refuse_case_variant_provider_keys(&resource) {
            Err(crate::Error::Refused { keys, .. }) => {
                assert_eq!(
                    keys,
                    [
                        "Fields",
                        "fıelds",
                        "Fields[0].Value",
                        "fields[0].Privacy",
                        "fıelds[0].NAME",
                    ]
                );
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    fn extra_refusal(extra: &UnknownFields, fields: Option<&[Field]>) -> String {
        match refuse_exact_extra_provider_keys(&with_extra(extra, fields)) {
            Err(crate::Error::Refused { message, .. }) => message,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    /// An indexer resource carrying `extra` and, when given, `fields`.
    fn with_extra(extra: &UnknownFields, fields: Option<&[Field]>) -> IndexerResource {
        IndexerResource {
            fields: fields.map(<[Field]>::to_vec),
            extra: extra.clone(),
            ..IndexerResource::default()
        }
    }

    /// Unknown fields holding `pairs`, built the only way a resource gets
    /// them: by deserialization.
    fn extra_of(pairs: &[(&str, serde_json::Value)]) -> UnknownFields {
        let map: serde_json::Map<String, serde_json::Value> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect();
        serde_json::from_value(serde_json::Value::Object(map)).unwrap()
    }

    fn extra_map(key: &str, value: serde_json::Value) -> UnknownFields {
        extra_of(&[(key, value)])
    }

    #[test]
    fn exact_extra_guard_allows_unrelated_and_case_variant_extra_keys() {
        let extra = extra_of(&[
            ("someNewServerField", serde_json::json!("kept")),
            ("ID", serde_json::json!(6)),
        ]);
        let mut entry = field(PrivacyLevel::Normal, "https://indexer.example.test");
        entry.extra = extra_map("helpText", serde_json::json!("kept"));
        refuse_exact_extra_provider_keys(&with_extra(&extra, Some(&[entry]))).unwrap();
        refuse_exact_extra_provider_keys(&with_extra(&UnknownFields::default(), None)).unwrap();
    }

    #[test]
    fn exact_extra_guard_refuses_each_top_level_key_without_its_value() {
        for key in ["id", "fields", "implementation", "configContract"] {
            let message = extra_refusal(
                &extra_map(key, serde_json::json!("synthetic-extra-secret")),
                None,
            );
            assert!(
                message.contains(&format!("extra.{key}")),
                "{key}: {message}"
            );
            assert!(message.contains("duplicates a typed field"), "{message}");
            assert!(!message.contains("synthetic-extra-secret"), "{message}");
        }
    }

    #[test]
    fn exact_extra_guard_refuses_each_field_key_without_its_value() {
        for key in ["name", "value", "privacy"] {
            let mut entry = field(PrivacyLevel::ApiKey, REDACTION_MASK);
            entry.extra = extra_map(key, serde_json::json!("synthetic-field-secret"));
            let fields = [field(PrivacyLevel::Normal, "plain"), entry];
            let message = extra_refusal(&UnknownFields::default(), Some(&fields));
            assert!(
                message.contains(&format!("fields[1].extra.{key}")),
                "{key}: {message}"
            );
            assert!(!message.contains("synthetic-field-secret"), "{message}");
        }
    }

    #[test]
    fn exact_extra_guard_names_every_offender_in_one_refusal() {
        let extra = extra_of(&[
            ("id", serde_json::json!(6)),
            ("implementation", serde_json::json!("Torznab")),
        ]);
        let entry = Field {
            extra: extra_of(&[
                ("value", serde_json::json!("x")),
                ("privacy", serde_json::json!("normal")),
            ]),
            ..Field::default()
        };
        let message = extra_refusal(&extra, Some(&[entry]));
        for location in [
            "extra.id",
            "extra.implementation",
            "fields[0].extra.value",
            "fields[0].extra.privacy",
        ] {
            assert!(message.contains(location), "{location}: {message}");
        }
    }

    #[test]
    fn provider_has_masked_field_detects_only_the_mask() {
        assert!(provider_has_masked_field(&typed(&stored_provider())));
        let mut real = stored_provider();
        real["fields"][0]["value"] = serde_json::json!("real-key-71c2");
        assert!(!provider_has_masked_field(&typed(&real)));
        assert!(!provider_has_masked_field(&typed(
            &serde_json::json!({"id": 5})
        )));
    }

    #[test]
    fn provider_guard_allows_unchanged_settings_and_top_level_changes() {
        let mut outgoing = stored_provider();
        outgoing["name"] = serde_json::json!("Renamed");
        outgoing["priority"] = serde_json::json!(10);
        outgoing["enable"] = serde_json::json!(false);
        outgoing["tags"] = serde_json::json!([3]);
        refuse_masked_provider_secret_with_changed_settings(
            &typed(&outgoing),
            &typed(&stored_provider()),
        )
        .unwrap();
    }

    #[test]
    fn provider_guard_refuses_a_changed_normal_field_without_naming_values() {
        let mut outgoing = stored_provider();
        outgoing["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
        let message = refusal(&outgoing);
        assert!(message.contains("apiKey (baseUrl)"), "message: {message}");
        assert!(
            message.contains("send the real secret value"),
            "message: {message}"
        );
        assert!(!message.contains("example.test"), "message: {message}");
        assert!(!message.contains(REDACTION_MASK), "message: {message}");
    }

    #[test]
    fn provider_guard_refuses_changed_implementation_and_config_contract() {
        let mut outgoing = stored_provider();
        outgoing["implementation"] = serde_json::json!("Torznab");
        outgoing["configContract"] = serde_json::json!("TorznabSettings");
        let message = refusal(&outgoing);
        assert!(
            message.contains("apiKey (implementation, configContract)"),
            "message: {message}"
        );
        assert!(!message.contains("Torznab"), "message: {message}");
    }

    #[test]
    fn provider_guard_refuses_a_changed_config_contract_alone() {
        let mut outgoing = stored_provider();
        outgoing["configContract"] = serde_json::json!("TorznabSettings");
        assert!(refusal(&outgoing).contains("apiKey (configContract)"));
    }

    #[test]
    fn provider_guard_treats_missing_fields_and_keys_as_null() {
        // A stored normal field dropped from the body changed to null.
        let mut dropped = stored_provider();
        dropped["fields"].as_array_mut().unwrap().remove(2);
        assert!(refusal(&dropped).contains("(categories)"));

        // A body-only field with a value is a change; one holding null is not.
        let mut added = stored_provider();
        added["fields"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"name": "proxyUrl", "value": "http://proxy.example.test"}));
        assert!(refusal(&added).contains("(proxyUrl)"));
        let mut added_null = stored_provider();
        added_null["fields"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"name": "proxyUrl", "value": null}));
        refuse_masked_provider_secret_with_changed_settings(
            &typed(&added_null),
            &typed(&stored_provider()),
        )
        .unwrap();

        // An absent configContract equals a stored null one.
        let mut stored = stored_provider();
        stored["configContract"] = serde_json::Value::Null;
        let mut outgoing = stored_provider();
        outgoing.as_object_mut().unwrap().remove("configContract");
        refuse_masked_provider_secret_with_changed_settings(&typed(&outgoing), &typed(&stored))
            .unwrap();
    }

    #[test]
    fn provider_guard_compares_values_as_json() {
        let mut outgoing = stored_provider();
        outgoing["fields"][2]["value"] = serde_json::json!([2000]);
        assert!(refusal(&outgoing).contains("(categories)"));
        let mut stringly = stored_provider();
        stringly["fields"][2]["value"] = serde_json::json!("2000,2010");
        assert!(refusal(&stringly).contains("(categories)"));
    }

    #[test]
    fn provider_guard_reads_privacy_from_the_stored_provider() {
        let mut outgoing = stored_provider();
        outgoing["fields"][0]["privacy"] = serde_json::json!("normal");
        outgoing["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
        assert!(refusal(&outgoing).contains("apiKey (baseUrl)"));
        outgoing["fields"][0]
            .as_object_mut()
            .unwrap()
            .remove("privacy");
        assert!(refusal(&outgoing).contains("apiKey (baseUrl)"));
    }

    #[test]
    fn provider_guard_ignores_a_mask_in_a_field_not_secret_in_the_stored_provider() {
        let mut stored = stored_provider();
        stored["fields"][0]["value"] = serde_json::json!("real-key-71c2");
        let mut outgoing = stored.clone();
        outgoing["fields"][1]["value"] = serde_json::json!(REDACTION_MASK);
        outgoing["fields"][2]["value"] = serde_json::json!([2000]);
        // The secret is sent for real, so the masked baseUrl is a literal value.
        refuse_masked_provider_secret_with_changed_settings(&typed(&outgoing), &typed(&stored))
            .unwrap();

        // A masked field the stored provider lacks is a literal value too.
        let mut unknown = stored.clone();
        unknown["fields"].as_array_mut().unwrap().push(
            serde_json::json!({"name": "token", "value": REDACTION_MASK, "privacy": "password"}),
        );
        refuse_masked_provider_secret_with_changed_settings(&typed(&unknown), &typed(&stored))
            .unwrap();
    }

    #[test]
    fn provider_guard_does_not_compare_secret_fields() {
        let mut stored = stored_provider();
        stored["fields"].as_array_mut().unwrap().push(
            serde_json::json!({"name": "password", "value": REDACTION_MASK, "privacy": "password"}),
        );
        // apiKey stays masked; the password is replaced with a real one.
        let mut outgoing = stored.clone();
        outgoing["fields"][3]["value"] = serde_json::json!("new-password-9d1e");
        refuse_masked_provider_secret_with_changed_settings(&typed(&outgoing), &typed(&stored))
            .unwrap();
    }

    #[test]
    fn provider_guard_names_every_masked_secret() {
        let mut stored = stored_provider();
        stored["fields"].as_array_mut().unwrap().push(
            serde_json::json!({"name": "password", "value": REDACTION_MASK, "privacy": "password"}),
        );
        let mut outgoing = stored.clone();
        outgoing["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
        match refuse_masked_provider_secret_with_changed_settings(
            &typed(&outgoing),
            &typed(&stored),
        ) {
            Err(crate::Error::Refused { message, .. }) => {
                assert!(
                    message.contains("apiKey, password (baseUrl)"),
                    "message: {message}"
                );
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn mask_restored_secrets_masks_raw_and_json_escaped_values_in_api_errors() {
        let secrets = vec!["pass", "password\"x"];
        let error = crate::Error::Api(crate::error::ApiError::new(
            400,
            r#"[{"attemptedValue":"password\"x"},{"attemptedValue":"pass"},"password\"x"]"#
                .to_string(),
        ));
        let crate::Error::Api(api) = mask_restored_secrets(error, &secrets) else {
            panic!("expected Api");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert_eq!(
            message,
            r#"[{"attemptedValue":"********"},{"attemptedValue":"********"},"********"]"#
        );
    }

    #[test]
    fn mask_restored_secrets_masks_decode_text() {
        let error = mask_restored_secrets(
            decode_error("bad value certpw at line 1".to_string()),
            &["certpw"],
        );
        assert_eq!(decode_text(&error), "bad value ******** at line 1");
    }

    #[test]
    fn mask_restored_secrets_leaves_other_errors_unchanged() {
        let error = mask_restored_secrets(
            crate::Error::InvalidInput {
                field: "cfg",
                message: "certpw".to_owned(),
            },
            &["certpw"],
        );
        assert!(
            matches!(&error, crate::Error::InvalidInput { message, .. } if message == "certpw")
        );
    }

    #[test]
    fn mask_restored_secrets_does_not_rescan_an_inserted_mask() {
        let error = crate::Error::Api(crate::error::ApiError::new(
            400,
            "rejected certpw and **".to_string(),
        ));
        let secrets = vec!["certpw", "**"];
        let crate::Error::Api(api) = mask_restored_secrets(error, &secrets) else {
            panic!("expected Api");
        };
        let message = api.message();
        assert_eq!(message, "rejected ******** and ********");
    }

    #[test]
    fn mask_restored_secrets_withholds_json_body_when_secret_is_part_of_the_mask() {
        // `**` still appears inside every inserted `********`, so a JSON body
        // fails closed even though each echo was masked.
        let error = crate::Error::Api(crate::error::ApiError::new(
            400,
            r#"["certpw","**"]"#.to_string(),
        ));
        let secrets = vec!["certpw", "**"];
        let crate::Error::Api(api) = mask_restored_secrets(error, &secrets) else {
            panic!("expected Api");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert!(
            message.ends_with("the response body was withheld."),
            "{message}"
        );
    }

    /// `p+ss<w>&'d` and `mañana😀` in every spelling a response can carry them
    /// in: as given, `serde_json`-escaped (the same as given for these), and
    /// `System.Text.Json`-escaped with uppercase and with lowercase hex digits.
    const SECRET_SPELLINGS: &[(&str, &[&str])] = &[
        (
            "p+ss<w>&'d",
            &[
                "p+ss<w>&'d",
                "p\\u002Bss\\u003Cw\\u003E\\u0026\\u0027d",
                "p\\u002bss\\u003cw\\u003e\\u0026\\u0027d",
            ],
        ),
        (
            "mañana😀",
            &[
                "mañana😀",
                "ma\\u00F1ana\\uD83D\\uDE00",
                "ma\\u00f1ana\\ud83d\\ude00",
            ],
        ),
    ];

    #[test]
    fn mask_restored_secrets_masks_every_spelling_in_a_json_body() {
        for (secret, spellings) in SECRET_SPELLINGS {
            for spelling in *spellings {
                let error = crate::Error::Api(crate::error::ApiError::new(
                    400,
                    format!(
                        "[{{\"propertyName\":\"SslCertPassword\",\"attemptedValue\":\"{spelling}\"}}]"
                    ),
                ));
                let crate::Error::Api(api) = mask_restored_secrets(error, &[secret]) else {
                    panic!("expected Api");
                };
                let (status, message) = (api.status(), api.message());
                assert_eq!(status, 400);
                assert_eq!(
                    message,
                    "[{\"propertyName\":\"SslCertPassword\",\"attemptedValue\":\"********\"}]",
                    "{secret} spelled {spelling}"
                );
            }
        }
    }

    #[test]
    fn system_text_json_escape_matches_the_default_encoder_form() {
        let secret = "a\"b\\c\td\n\r\u{8}\u{c}\u{1}\u{7f}`+é😀";
        assert_eq!(
            system_text_json_escape(secret, true),
            "a\\u0022b\\\\c\\td\\n\\r\\b\\f\\u0001\\u007F\\u0060\\u002B\\u00E9\\uD83D\\uDE00"
        );
        assert_eq!(
            system_text_json_escape(secret, false),
            "a\\u0022b\\\\c\\td\\n\\r\\b\\f\\u0001\\u007f\\u0060\\u002b\\u00e9\\ud83d\\ude00"
        );
    }

    #[test]
    fn mask_restored_secrets_masks_dotnet_quote_and_newline_escapes_in_place() {
        for (secret, spelling) in [("pa\"ss", "pa\\u0022ss"), ("line1\nline2", "line1\\nline2")] {
            let error = crate::Error::Api(crate::error::ApiError::new(
                400,
                format!(
                    "[{{\"propertyName\":\"ProxyPassword\",\"attemptedValue\":\"{spelling}\"}}]"
                ),
            ));
            let crate::Error::Api(api) = mask_restored_secrets(error, &[secret]) else {
                panic!("expected Api");
            };
            let (status, message) = (api.status(), api.message());
            assert_eq!(status, 400);
            assert_eq!(
                message, "[{\"propertyName\":\"ProxyPassword\",\"attemptedValue\":\"********\"}]",
                "{secret:?} spelled {spelling}"
            );
        }
    }

    #[test]
    fn mask_restored_secrets_masks_api_body_echoing_an_uncovered_spelling() {
        let error = crate::Error::Api(crate::error::ApiError::new(
            400,
            "[{\"propertyName\":\"ProxyPassword\",\"attemptedValue\":\"p\\u002Bss\\u003cw>&'d\"}]"
                .to_string(),
        ));
        let error = mask_restored_secrets(error, &["p+ss<w>&'d"]);
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert_eq!(
            message,
            "[{\"propertyName\":\"ProxyPassword\",\"attemptedValue\":\"********\"}]"
        );
    }

    #[test]
    fn mask_restored_secrets_masks_decode_text_echoing_an_uncovered_spelling() {
        let error = mask_restored_secrets(
            decode_error("{\"value\":\"p\\u002Bss\\u003cw>&'d\"}".to_string()),
            &["p+ss<w>&'d"],
        );
        let text = &decode_text(&error);
        assert_eq!(text, "{\"value\":\"********\"}");
    }

    #[test]
    fn mask_restored_secrets_leaves_uncovered_spelling_in_non_json_text() {
        let text = "rejected p\\u002Bss\\u003cw>&'d".to_string();
        let error = mask_restored_secrets(decode_error(text.clone()), &["p+ss<w>&'d"]);
        assert_eq!(decode_text(&error), text);
    }

    #[tokio::test]
    async fn host_config_set_masks_a_restored_secret_in_an_undecodable_response() {
        use crate::testing::{Canned, InMemory};

        const SECRET: &str = "restored-key-71c4";
        let server = InMemory::new();
        server.respond(
            crate::Method::GET,
            "/api/v3/config/host",
            Canned::json(&serde_json::json!({"id": 1, "port": 7878, "apiKey": SECRET})),
        );
        // A 200 whose `port` echoes the secret, which serde's own error text quotes.
        server.respond(
            crate::Method::PUT,
            "/api/v3/config/host/{id}",
            Canned::json(&serde_json::json!({"id": 1, "port": SECRET})),
        );
        let client = crate::RadarrClient::builder()
            .api_key(crate::SecretString::from("test-key"))
            .transport(server.clone())
            .build()
            .unwrap();
        let cfg = crate::models::HostConfigResource {
            id: Some(1_i32.try_into().unwrap()),
            api_key: Some(REDACTION_MASK.to_string()),
            ..crate::models::HostConfigResource::default()
        };

        let error = client
            .config()
            .set::<crate::client::config::Host>(cfg)
            .await
            .unwrap_err();
        let text = decode_text(&error);
        assert_eq!(
            text,
            "invalid type: string, expected i32 at line 1 column 34"
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 2, "{requests:?}");
        assert_eq!(requests[1].path(), "/api/v3/config/host/1");
        assert_eq!(
            requests[1].body().and_then(|body| body.get("apiKey")),
            Some(&serde_json::json!(SECRET))
        );
    }

    /// An [`Error::Deserialization`](crate::Error::Deserialization) whose
    /// source reads `text`.
    fn decode_error(text: String) -> crate::Error {
        let source = crate::error::DeserializationError::from(
            <serde_json::Error as serde::de::Error>::custom(""),
        );
        crate::Error::Deserialization {
            endpoint: "/api/v3/config/host/{id}",
            source: source.with_message(text),
        }
    }

    /// The source text of an
    /// [`Error::Deserialization`](crate::Error::Deserialization), checked to be
    /// the only text the full `{err:#}` cause chain adds to the error's fixed
    /// message, so an assertion on it covers the whole chain.
    fn decode_text(error: &crate::Error) -> String {
        let crate::Error::Deserialization { endpoint, source } = error else {
            panic!("expected Deserialization, got {error:?}");
        };
        assert_eq!(*endpoint, "/api/v3/config/host/{id}");
        let text = source.to_string();
        let mut chain = error.to_string();
        let mut cause = std::error::Error::source(error);
        while let Some(next) = cause {
            chain.push_str(": ");
            chain.push_str(&next.to_string());
            cause = next.source();
        }
        assert_eq!(
            chain,
            format!("could not decode the response from {endpoint}: {text}")
        );
        text
    }

    /// A validation body echoing `attempted_value` for `ProxyPassword`. With
    /// the secret `d"`, spelling masking would match the `d"` that closes
    /// `"ProxyPassword"` and stop the text being JSON.
    fn proxy_password_body(attempted_value: &str) -> String {
        format!("[{{\"propertyName\":\"ProxyPassword\",\"attemptedValue\":\"{attempted_value}\"}}]")
    }

    const WITHHELD_API_MESSAGE: &str = "Radarr rejected the host config (HTTP 400), and its \
         response echoed a restored secret; the response body was withheld.";

    const WITHHELD_DECODE_TEXT: &str = "Radarr's host config response could not be \
         decoded, and it echoed a restored secret; the response body was withheld.";

    const UNDECODABLE_API_MESSAGE: &str = "Radarr rejected the host config (HTTP 400), and a \
         string in its response could not be decoded; the response body was withheld.";

    const UNDECODABLE_DECODE_TEXT: &str = "Radarr's host config response could not be \
         decoded, and one of its strings is malformed; the response body was withheld.";

    #[test]
    fn mask_restored_secrets_masks_json_body_whose_secret_spans_json_syntax() {
        let body = proxy_password_body("p+ss<w>&'d");
        for secrets in [["d\"", "p+ss<w>&'d"], ["p+ss<w>&'d", "d\""]] {
            let error = crate::Error::Api(crate::error::ApiError::new(400, body.clone()));
            let error = mask_restored_secrets(error, &secrets);
            let crate::Error::Api(api) = &error else {
                panic!("expected Api, got {error:?}");
            };
            let (status, message) = (api.status(), api.message());
            assert_eq!(status, 400);
            assert_eq!(message, &proxy_password_body(REDACTION_MASK), "{secrets:?}");

            let decoded = mask_restored_secrets(decode_error(body.clone()), &secrets);
            let text = &decode_text(&decoded);
            assert_eq!(text, &proxy_password_body(REDACTION_MASK), "{secrets:?}");
        }
    }

    #[test]
    fn mask_restored_secrets_masks_uncovered_spelling_when_a_secret_spans_json_syntax() {
        let body = proxy_password_body("p\\u002Bss<w>&'d");
        let secrets = ["d\"", "p+ss<w>&'d"];
        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(400, body.clone())),
            &secrets,
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert_eq!(message, &proxy_password_body(REDACTION_MASK));

        let decoded = mask_restored_secrets(decode_error(body), &secrets);
        let text = &decode_text(&decoded);
        assert_eq!(text, &proxy_password_body(REDACTION_MASK));
    }

    #[test]
    fn mask_restored_secrets_masks_json_key_echoing_an_uncovered_spelling() {
        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(
                400,
                "{\"p\\u002Bss<w>&'d\":1}".to_string(),
            )),
            &["p+ss<w>&'d"],
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert_eq!(message, "{\"********\":1}");
    }

    #[test]
    fn mask_restored_secrets_masks_json_key_echoing_a_covered_spelling() {
        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(
                400,
                "{\"p\\u002Bss\\u003Cw\\u003E\\u0026\\u0027d\":1}".to_string(),
            )),
            &["p+ss<w>&'d"],
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert_eq!(message, "{\"********\":1}");
    }

    #[test]
    fn mask_restored_secrets_masks_json_body_that_masking_keeps_parsing() {
        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(
                400,
                proxy_password_body("p+ss<w>&'d"),
            )),
            &["p+ss<w>&'d"],
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert_eq!(message, &proxy_password_body(REDACTION_MASK));
    }

    /// Every decoded string in `value`: object keys and string values at any
    /// depth.
    fn decoded_strings(value: &serde_json::Value) -> Vec<String> {
        match value {
            serde_json::Value::String(text) => vec![text.clone()],
            serde_json::Value::Array(items) => items.iter().flat_map(decoded_strings).collect(),
            serde_json::Value::Object(map) => map
                .iter()
                .flat_map(|(key, item)| std::iter::once(key.clone()).chain(decoded_strings(item)))
                .collect(),
            serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {
                Vec::new()
            }
        }
    }

    #[test]
    fn mask_restored_secrets_masks_a_secret_whose_spelling_matches_inside_another() {
        // `\u002B` is the literal 6-character text, which is also a spelling
        // of `+`: spelling masking cut it out of the uncovered echo
        // `p\u002Bss<w>&'d` and left `p********ss<w>&'d`.
        for (secret, echo) in [
            ("\\u002B", "p\\u002Bss<w>&'d"),
            ("+", "p\\u002Bss<w>&'d"),
            ("+", "p+ss<w>&'d"),
            ("ss<w", "p\\u002Bss<w>&'d"),
        ] {
            for secrets in [[secret, "p+ss<w>&'d"], ["p+ss<w>&'d", secret]] {
                let error =
                    crate::Error::Api(crate::error::ApiError::new(400, proxy_password_body(echo)));
                let error = mask_restored_secrets(error, &secrets);
                let crate::Error::Api(api) = &error else {
                    panic!("expected Api, got {error:?}");
                };
                let (status, message) = (api.status(), api.message());
                assert_eq!(status, 400);
                assert_eq!(
                    message,
                    &proxy_password_body(REDACTION_MASK),
                    "{secrets:?} on {echo}"
                );
                let decoded = serde_json::from_str::<serde_json::Value>(message).unwrap();
                let texts = decoded_strings(&decoded);
                let leaks = ["ss<w>&'", "p+ss", secret, "p+ss<w>&'d"];
                for (text, leak) in texts.iter().flat_map(|text| leaks.map(|leak| (text, leak))) {
                    assert!(!text.contains(leak), "{message} leaks {leak}");
                }
            }
        }
    }

    #[test]
    fn mask_restored_secrets_masks_overlapping_secrets_without_leaving_a_tail() {
        for secrets in [["p+ss", "ss<w>&'d"], ["ss<w>&'d", "p+ss"]] {
            let error = mask_restored_secrets(
                crate::Error::Api(crate::error::ApiError::new(
                    400,
                    proxy_password_body("p+ss<w>&'d and p+ssp+ss"),
                )),
                &secrets,
            );
            let crate::Error::Api(api) = &error else {
                panic!("expected Api, got {error:?}");
            };
            let (status, message) = (api.status(), api.message());
            assert_eq!(status, 400);
            assert_eq!(
                message,
                &proxy_password_body("******** and ****************"),
                "{secrets:?}"
            );
        }
    }

    #[test]
    fn mask_restored_secrets_masks_text_that_masking_turns_into_json_still_echoing_a_secret() {
        let error = mask_restored_secrets(
            decode_error("[\"a\"b\",\"p\\u002Bss<w>&'d\"]".to_string()),
            &["a\"b", "p+ss<w>&'d"],
        );
        let text = &decode_text(&error);
        assert_eq!(text, "[\"********\",\"********\"]");
    }

    #[test]
    fn mask_restored_secrets_masks_text_that_masking_turns_into_json_under_a_duplicate_key() {
        let secrets = ["x\"y", "p+ss<w>&'d"];
        let body =
            String::from_utf8(br#"{"k":"x"y","a":"p\u002Bss<w>&'d","a":1}"#.to_vec()).unwrap();
        // `\u002B` is the literal 6-character escape, not `+`.
        assert!(body.contains(r"p\u002Bss"), "{body}");
        assert!(!body.contains("p+ss"), "{body}");
        serde_json::from_str::<serde::de::IgnoredAny>(&body).unwrap_err();
        let checks = |message: &str, withheld: &str| {
            if message == withheld {
                return;
            }
            assert!(
                serde_json::from_str::<serde::de::IgnoredAny>(message).is_ok(),
                "{message}"
            );
            // A `serde_json::Value` keeps only the last duplicate key, so
            // decode a string from every `"` instead: each token starts at one.
            for (index, _) in message.match_indices('"') {
                let Ok(text) =
                    serde_json::Deserializer::from_str(message.get(index..).unwrap_or_default())
                        .into_iter::<String>()
                        .next()
                        .unwrap()
                else {
                    continue;
                };
                for secret in &secrets {
                    assert!(!text.contains(*secret), "{message} leaks {secret}");
                }
            }
        };

        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(400, body.clone())),
            &secrets,
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        checks(message, WITHHELD_API_MESSAGE);
        assert_eq!(message, r#"{"k":"********","a":"********","a":1}"#);

        let decoded = mask_restored_secrets(decode_error(body), &secrets);
        let text = &decode_text(&decoded);
        checks(text, WITHHELD_DECODE_TEXT);
        assert_eq!(text, r#"{"k":"********","a":"********","a":1}"#);
    }

    #[test]
    fn mask_restored_secrets_withholds_text_that_masking_turns_into_json_still_echoing_a_secret() {
        // `**` is part of every inserted mask, so the JSON that spelling
        // masking produces still holds it once masked per token.
        let error = mask_restored_secrets(
            decode_error("[\"a\"b\",\"**\"]".to_string()),
            &["a\"b", "**"],
        );
        let text = &decode_text(&error);
        assert_eq!(text, WITHHELD_DECODE_TEXT);
    }

    #[test]
    fn mask_restored_secrets_withholds_text_that_masking_turns_into_json_that_does_not_decode() {
        let error = mask_restored_secrets(
            decode_error("[\"a\"b\",\"\\ud800\"]".to_string()),
            &["a\"b"],
        );
        let text = &decode_text(&error);
        assert_eq!(text, UNDECODABLE_DECODE_TEXT);
    }

    #[test]
    fn mask_restored_secrets_masks_values_and_keys_under_duplicate_keys() {
        for echo in ["p+ss<w>&'d", "p\\u002Bss<w>&'d"] {
            for (body, expected) in [
                (
                    format!("{{\"a\":\"{echo}\",\"a\":1}}"),
                    "{\"a\":\"********\",\"a\":1}",
                ),
                (
                    format!(
                        "[{{\"propertyName\":\"ProxyPassword\",\"attemptedValue\":\"{echo}\",\
                         \"attemptedValue\":null}}]"
                    ),
                    "[{\"propertyName\":\"ProxyPassword\",\"attemptedValue\":\"********\",\
                     \"attemptedValue\":null}]",
                ),
                (
                    format!("{{\"a\":{{\"{echo}\":1}},\"a\":1}}"),
                    "{\"a\":{\"********\":1},\"a\":1}",
                ),
            ] {
                let error = mask_restored_secrets(
                    crate::Error::Api(crate::error::ApiError::new(400, body.clone())),
                    &["p+ss<w>&'d"],
                );
                let crate::Error::Api(api) = &error else {
                    panic!("expected Api, got {error:?}");
                };
                let (status, message) = (api.status(), api.message());
                assert_eq!(status, 400);
                assert_eq!(message, expected, "{body}");
                assert!(
                    serde_json::from_str::<serde::de::IgnoredAny>(message).is_ok(),
                    "{message}"
                );
            }
        }
    }

    #[test]
    fn mask_restored_secrets_keeps_tokens_without_a_secret_byte_identical() {
        let body = "[{\"isWarning\":false,\"propertyName\":\"ProxyPassword\",\
            \"errorMessage\":\"Proxy rejected credentials for \\u0027proxy\\u002Buser\\u0027\",\
            \"attemptedValue\":\"p\\u002Bss\\u003Cw\\u003E\\u0026\\u0027d\",\"severity\":\"error\",\
            \"errorCode\":\"PredicateValidator\",\"formattedMessagePlaceholderValues\":\
            {\"propertyName\":\"Proxy Password\",\"propertyValue\":\"p\\u002Bss\\u003cw>&'d\"}}]";
        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(400, body.to_string())),
            &["p+ss<w>&'d"],
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert_eq!(
            message,
            "[{\"isWarning\":false,\"propertyName\":\"ProxyPassword\",\
            \"errorMessage\":\"Proxy rejected credentials for \\u0027proxy\\u002Buser\\u0027\",\
            \"attemptedValue\":\"********\",\"severity\":\"error\",\
            \"errorCode\":\"PredicateValidator\",\"formattedMessagePlaceholderValues\":\
            {\"propertyName\":\"Proxy Password\",\"propertyValue\":\"********\"}}]"
        );
    }

    #[test]
    fn mask_restored_secrets_masks_secret_cut_out_of_a_longer_value_and_re_encodes_it() {
        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(
                400,
                "[\"before p\\u002Bss<w>&'d after \\u00E9\\n\"]".to_string(),
            )),
            &["p+ss<w>&'d"],
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let message = api.message();
        assert_eq!(message, "[\"before ******** after é\\n\"]");
    }

    #[test]
    fn mask_restored_secrets_withholds_json_body_whose_string_does_not_decode() {
        let body = r#"[{"attemptedValue":"\ud800","propertyValue":"p+ss<w>&'d"}]"#;
        serde_json::from_str::<serde::de::IgnoredAny>(body).unwrap();
        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(400, body.to_string())),
            &["p+ss<w>&'d"],
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 400);
        assert_eq!(message, UNDECODABLE_API_MESSAGE);

        let decoded = mask_restored_secrets(decode_error(body.to_string()), &["p+ss<w>&'d"]);
        let text = &decode_text(&decoded);
        assert_eq!(text, UNDECODABLE_DECODE_TEXT);
    }

    #[test]
    fn mask_restored_secrets_names_the_decode_failure_when_withholding_a_body_without_a_secret() {
        let body = r#"[{"x":"\ud800"}]"#;
        serde_json::from_str::<serde::de::IgnoredAny>(body).unwrap();
        let secrets = ["hunter2"];
        let error = mask_restored_secrets(
            crate::Error::Api(crate::error::ApiError::new(422, body.to_string())),
            &secrets,
        );
        let crate::Error::Api(api) = &error else {
            panic!("expected Api, got {error:?}");
        };
        let (status, message) = (api.status(), api.message());
        assert_eq!(status, 422);
        assert_eq!(
            message,
            "Radarr rejected the host config (HTTP 422), and a string in its response could \
             not be decoded; the response body was withheld."
        );
        assert!(!message.contains("echoed"), "{message}");

        let decoded = mask_restored_secrets(decode_error(body.to_string()), &secrets);
        let text = &decode_text(&decoded);
        assert_eq!(text, UNDECODABLE_DECODE_TEXT);
        assert!(!text.contains("echoed"), "{text}");
    }

    #[test]
    fn mask_restored_secrets_names_the_echoed_secret_when_a_body_also_does_not_decode() {
        // `**` is part of the mask, so its token still holds a secret once
        // masked; that cause wins over the undecodable token, in either order.
        for body in [r#"["\ud800","**"]"#, r#"["**","\ud800"]"#] {
            let error = mask_restored_secrets(
                crate::Error::Api(crate::error::ApiError::new(400, body.to_string())),
                &["**"],
            );
            let crate::Error::Api(api) = &error else {
                panic!("expected Api, got {error:?}");
            };
            let (status, message) = (api.status(), api.message());
            assert_eq!(status, 400);
            assert_eq!(message, WITHHELD_API_MESSAGE, "{body}");

            let decoded = mask_restored_secrets(decode_error(body.to_string()), &["**"]);
            let text = &decode_text(&decoded);
            assert_eq!(text, WITHHELD_DECODE_TEXT, "{body}");
        }
    }

    #[test]
    fn is_masked_is_true_for_the_mask() {
        assert!(is_masked(&serde_json::json!("********")));
        assert!(is_masked(&serde_json::json!(REDACTION_MASK)));
    }

    #[test]
    fn is_masked_is_false_for_other_values() {
        for value in [
            serde_json::json!("*******"),
            serde_json::json!("********x"),
            serde_json::json!(""),
            serde_json::Value::Null,
            serde_json::json!(8),
            serde_json::json!(true),
            serde_json::json!([REDACTION_MASK]),
            serde_json::json!({ "value": REDACTION_MASK }),
        ] {
            assert!(!is_masked(&value), "{value} should not be masked");
        }
    }
}
