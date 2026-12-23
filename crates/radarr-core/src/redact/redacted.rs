//! [`Redacted`], the only way to build output that can be shown.

use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;

use serde::Serialize;

use super::free_text::text;
use super::json::redact_value;
use super::secrets::Secrets;
use crate::{Error, Result};

/// Data of type `T`, serialized once and masked once.
///
/// [`Redacted::new`] is the only constructor, so a `Redacted<T>` never holds
/// a credential that the redaction rules find. It serializes as the masked
/// JSON and, with the `schema` feature, has exactly `T`'s JSON schema.
///
/// The fields are private and there is no conversion from a plain value:
///
/// ```compile_fail
/// use radarr_core::Redacted;
///
/// let unmasked = Redacted(serde_json::json!({"password": "hunter2"}));
/// ```
///
/// # Examples
///
/// ```
/// use radarr_core::{Redacted, Secrets};
///
/// # fn main() -> radarr_core::Result<()> {
/// let data = serde_json::json!({
///     "fields": [{"name": "apiKey", "privacy": "apiKey", "value": "test-key"}],
///     "port": 7878,
///     "password": 1234,
/// });
/// let redacted = Redacted::new(&data, &Secrets::default())?;
/// let value = redacted.into_value();
/// assert_eq!(value["fields"][0]["value"], "********");
/// assert_eq!(value["password"], "********");
/// assert_eq!(value["port"], 7878);
/// # Ok(())
/// # }
/// ```
pub struct Redacted<T> {
    value: serde_json::Value,
    _type: PhantomData<fn() -> T>,
}

impl<T: Serialize> Redacted<T> {
    /// Serializes `value` once and masks the result once against the key and
    /// text rules and the configured `secrets`.
    ///
    /// A string, number or boolean under a sensitive key becomes the string
    /// [`REDACTION_MASK`](super::REDACTION_MASK), so the result is never
    /// decoded back into `T`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when `value` cannot be serialized as
    /// JSON, such as a map with non-string keys.
    pub fn new(value: &T, secrets: &Secrets) -> Result<Self> {
        let mut value = serde_json::to_value(value).map_err(|source| Error::InvalidInput {
            field: "value",
            message: source.to_string(),
        })?;
        redact_value(&mut value, secrets);
        Ok(Self {
            value,
            _type: PhantomData,
        })
    }
}

impl<T> Redacted<T> {
    /// Forgets `T` without serializing or masking again, so differently
    /// typed outputs share one type.
    #[must_use]
    pub fn erase(self) -> Redacted<serde_json::Value> {
        Redacted {
            value: self.value,
            _type: PhantomData,
        }
    }

    /// Returns a reference to the masked JSON.
    #[must_use]
    pub const fn as_value(&self) -> &serde_json::Value {
        &self.value
    }

    /// Moves the masked JSON out without copying it.
    #[must_use]
    pub fn into_value(self) -> serde_json::Value {
        self.value
    }
}

impl Redacted<serde_json::Value> {
    /// Masks one piece of free text with the same rules, for messages built
    /// outside a value.
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_core::{Redacted, Secrets};
    ///
    /// let message = Redacted::redact_text("failed http://u:p@h/x", &Secrets::default());
    /// assert_eq!(message, "failed http://********@h/x");
    /// ```
    #[must_use]
    pub fn redact_text<'a>(input: &'a str, secrets: &Secrets) -> Cow<'a, str> {
        text(input, secrets)
    }
}

impl<T> fmt::Debug for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Redacted").field(&self.value).finish()
    }
}

impl<T> Serialize for Redacted<T> {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        self.value.serialize(serializer)
    }
}

#[cfg(feature = "schema")]
impl<T: schemars::JsonSchema> schemars::JsonSchema for Redacted<T> {
    fn schema_name() -> Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        T::json_schema(generator)
    }

    fn inline_schema() -> bool {
        T::inline_schema()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::Instant;

    use serde_json::{Value, json};

    use super::Redacted;
    use crate::models::{
        Field, ImportListResource, IndexerResource, MetadataResource, NotificationResource,
        PrivacyLevel,
    };
    use crate::redact::json::redact_value;
    use crate::redact::{REDACTION_MASK, Secrets, is_masked};
    use secrecy::SecretString;

    fn field(privacy: PrivacyLevel, value: &str) -> Field {
        Field {
            privacy: Some(privacy),
            value: Some(Value::String(value.to_string())),
            ..Field::default()
        }
    }

    fn redacted<T: serde::Serialize>(value: &T) -> Value {
        Redacted::new(value, &Secrets::default())
            .expect("serializes")
            .into_value()
    }

    /// The `fields[]` of a redacted provider resource.
    fn redacted_fields<T: serde::Serialize>(value: &T) -> Vec<Value> {
        redacted(value)["fields"]
            .as_array()
            .expect("the resource has fields")
            .clone()
    }

    fn values(fields: &[Field]) -> Vec<Value> {
        redacted(&json!({ "fields": fields }))["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .map(|field| field.get("value").cloned().unwrap_or(Value::Null))
            .collect()
    }

    #[test]
    fn host_config_secrets_are_masked() {
        let value = redacted(&json!({
            "bindAddress": "*",
            "port": 7878,
            "username": "admin",
            "password": "hunter2",
            "passwordConfirmation": "hunter2",
            "apiKey": "abcd1234",
            "sslCertPassword": "certpw",
            "proxyPassword": "proxypw",
            "oidcClientSecret": "oidcpw",
        }));
        assert_eq!(value["password"], json!(REDACTION_MASK));
        assert_eq!(value["passwordConfirmation"], json!(REDACTION_MASK));
        assert_eq!(value["apiKey"], json!(REDACTION_MASK));
        assert_eq!(value["sslCertPassword"], json!(REDACTION_MASK));
        assert_eq!(value["proxyPassword"], json!(REDACTION_MASK));
        assert_eq!(value["oidcClientSecret"], json!(REDACTION_MASK));
        assert_eq!(value["bindAddress"], json!("*"));
        assert_eq!(value["port"], json!(7878));
        assert_eq!(value["username"], json!("admin"));
    }

    #[test]
    fn host_config_null_secret_left_null() {
        let value = redacted(&json!({ "password": Value::Null }));
        assert_eq!(value["password"], Value::Null);
    }

    #[test]
    fn redaction_writes_exactly_the_mask() {
        let value = redacted(&json!({ "apiKey": "abcd1234", "proxyPassword": "proxypw" }));
        assert!(is_masked(&value["apiKey"]));
        assert!(is_masked(&value["proxyPassword"]));

        let fields = values(&[field(PrivacyLevel::Password, "hunter2")]);
        assert!(is_masked(&fields[0]));
    }

    #[test]
    fn masks_password_and_api_key_only() {
        let fields = values(&[
            field(PrivacyLevel::Password, "hunter2"),
            field(PrivacyLevel::ApiKey, "deadbeef"),
            field(PrivacyLevel::UserName, "alice"),
            field(PrivacyLevel::Normal, "8080"),
        ]);
        assert_eq!(fields[0], json!(REDACTION_MASK));
        assert_eq!(fields[1], json!(REDACTION_MASK));
        assert_eq!(fields[2], json!("alice"));
        assert_eq!(fields[3], json!("8080"));
    }

    #[test]
    fn absent_secret_value_stays_absent() {
        let fields = [
            Field {
                privacy: Some(PrivacyLevel::Password),
                value: None,
                ..Field::default()
            },
            Field {
                privacy: Some(PrivacyLevel::ApiKey),
                value: Some(Value::Null),
                ..Field::default()
            },
        ];
        let redacted = redacted(&json!({ "fields": fields }));
        assert_eq!(redacted["fields"][0].get("value"), None);
        assert_eq!(redacted["fields"][1]["value"], Value::Null);
    }

    #[test]
    fn resource_helper_redacts_nested_fields() {
        let indexer = IndexerResource {
            fields: Some(vec![field(PrivacyLevel::ApiKey, "secret")]),
            ..IndexerResource::default()
        };
        assert_eq!(redacted_fields(&indexer)[0]["value"], json!(REDACTION_MASK));
    }

    #[test]
    fn import_list_helper_redacts_nested_fields() {
        let list = ImportListResource {
            fields: Some(vec![field(PrivacyLevel::ApiKey, "secret")]),
            ..ImportListResource::default()
        };
        assert_eq!(redacted_fields(&list)[0]["value"], json!(REDACTION_MASK));
    }

    #[test]
    fn notification_helper_redacts_nested_fields() {
        let notification = NotificationResource {
            fields: Some(vec![field(PrivacyLevel::Password, "secret")]),
            ..NotificationResource::default()
        };
        assert_eq!(
            redacted_fields(&notification)[0]["value"],
            json!(REDACTION_MASK)
        );
    }

    #[test]
    fn metadata_helper_redacts_nested_fields() {
        let metadata = MetadataResource {
            fields: Some(vec![field(PrivacyLevel::ApiKey, "secret")]),
            ..MetadataResource::default()
        };
        assert_eq!(
            redacted_fields(&metadata)[0]["value"],
            json!(REDACTION_MASK)
        );
    }

    #[test]
    fn redacts_apikey_query_param_in_download_url() {
        let value = redacted(&json!({
            "data": { "downloadUrl": "http://application:9696/2/download?apikey=hunter2&link=abc" }
        }));
        assert_eq!(
            value["data"]["downloadUrl"],
            json!("http://application:9696/2/download?apikey=********&link=abc")
        );
    }

    #[test]
    fn redacts_trailing_token_query_param() {
        let value = redacted(&json!({ "url": "https://x/y?foo=1&token=abc123" }));
        assert_eq!(value["url"], json!("https://x/y?foo=1&token=********"));
    }

    #[test]
    fn does_not_mask_substring_of_larger_param() {
        // `notapikey` must not match the `apikey` param.
        let value = redacted(&json!({ "url": "https://x/y?notapikey=keepme" }));
        assert_eq!(value["url"], json!("https://x/y?notapikey=keepme"));
    }

    #[test]
    fn masks_secret_named_object_keys() {
        let value = redacted(&json!({ "apiKey": "topsecret", "name": "application" }));
        assert_eq!(value["apiKey"], json!("********"));
        assert_eq!(value["name"], json!("application"));
    }

    #[test]
    fn redacts_password_and_secret_query_params() {
        let value = redacted(&json!({ "url": "https://x/y?password=hunter2&secret=abc&keep=1" }));
        assert_eq!(
            value["url"],
            json!("https://x/y?password=********&secret=********&keep=1")
        );
    }

    #[test]
    fn masks_secret_object_key() {
        let value = redacted(&json!({ "secret": "hunter2", "name": "ok" }));
        assert_eq!(value["secret"], json!("********"));
        assert_eq!(value["name"], json!("ok"));
    }

    #[test]
    fn masks_path_embedded_passkey() {
        let value = redacted(&json!({
            "url": "https://tracker.example/passkey/a1b2c3d4e5/announce"
        }));
        assert_eq!(
            value["url"],
            json!("https://tracker.example/passkey/********/announce")
        );
    }

    #[test]
    fn path_without_sensitive_segment_is_untouched() {
        let value = redacted(&json!({ "url": "https://x/announce/abc" }));
        assert_eq!(value["url"], json!("https://x/announce/abc"));
    }

    #[test]
    fn keys_in_every_spelling_are_masked() {
        let value = redacted(&json!({
            "apiKey": "a",
            "api%5Fkey": "b",
            "API_KEY": "c",
            "Authorization": "Bearer d",
            "cookie": "e",
            "passkey": "f",
            "keep": "g",
        }));
        assert_eq!(
            value,
            json!({
                "apiKey": REDACTION_MASK,
                "api%5Fkey": REDACTION_MASK,
                "API_KEY": REDACTION_MASK,
                "Authorization": REDACTION_MASK,
                "cookie": REDACTION_MASK,
                "passkey": REDACTION_MASK,
                "keep": "g",
            })
        );
    }

    #[test]
    fn scalars_under_a_sensitive_key_become_the_mask_and_structure_is_kept() {
        let value = redacted(&json!({
            "password": 1234,
            "token": true,
            "secret": {"inner": 5, "list": ["x", null]},
        }));
        assert_eq!(
            value,
            json!({
                "password": REDACTION_MASK,
                "token": REDACTION_MASK,
                "secret": {"inner": REDACTION_MASK, "list": [REDACTION_MASK, null]},
            })
        );
    }

    #[test]
    fn two_urls_in_one_string_are_both_masked() {
        let value = redacted(&json!({
            "message": "grab http://a/x?apikey=k1 failed, retry http://b/y?apikey=k2"
        }));
        assert_eq!(
            value["message"],
            json!("grab http://a/x?apikey=******** failed, retry http://b/y?apikey=********")
        );
    }

    #[test]
    fn url_userinfo_is_masked() {
        let value = redacted(&json!({ "host": "http://u:p@h" }));
        assert_eq!(value["host"], json!("http://********@h"));
    }

    #[test]
    fn the_configured_key_is_masked_anywhere() {
        let secrets = Secrets::new(SecretString::from("cfg-key-7d1e"));
        let value = Redacted::new(
            &json!({
                "overview": "Radarr says cfg-key-7d1e is the key",
                "tags": ["cfg-key-7d1e"],
            }),
            &secrets,
        )
        .expect("serializes")
        .into_value();
        assert_eq!(
            value,
            json!({
                "overview": "Radarr says ******** is the key",
                "tags": ["********"],
            })
        );
    }

    #[test]
    fn a_map_with_non_string_keys_is_an_error() {
        let map = BTreeMap::from([((1, 2), "x")]);
        let error = Redacted::new(&map, &Secrets::default()).expect_err("keys must be strings");
        assert!(
            matches!(error, crate::Error::InvalidInput { field: "value", .. }),
            "{error:?}"
        );
    }

    #[test]
    fn debug_shows_only_the_masked_value() {
        let redacted = Redacted::new(&json!({"password": "hunter2"}), &Secrets::default())
            .expect("serializes");
        let debug = format!("{redacted:?}");
        assert!(!debug.contains("hunter2"), "{debug}");
        assert!(debug.starts_with("Redacted("), "{debug}");
    }

    #[test]
    fn erase_and_serialize_keep_the_masked_value() {
        let redacted = Redacted::new(&json!({"token": "t"}), &Secrets::default())
            .expect("serializes")
            .erase();
        assert_eq!(
            serde_json::to_string(&redacted).expect("serializes"),
            r#"{"token":"********"}"#
        );
        assert_eq!(redacted.as_value()["token"], json!(REDACTION_MASK));
    }

    /// A JSON array of `records` movie-like records of about 700 bytes, each
    /// with a URL holding a key, a password and a provider field.
    fn document(records: usize) -> Value {
        let record = |index: usize| {
            json!({
                "id": index,
                "title": "A movie title that is long enough to be realistic",
                "overview": "x".repeat(600),
                "url": format!("http://h/{index}?apikey=k{index}&page=1"),
                "password": index,
                "fields": [{"name": "apiKey", "privacy": "apiKey", "value": "v"}],
            })
        };
        Value::Array((0..records).map(record).collect())
    }

    /// The number of JSON values in `value`, counted independently of the walk.
    fn nodes(value: &Value) -> usize {
        let children: usize = match value {
            Value::Array(items) => items.iter().map(nodes).sum(),
            Value::Object(object) => object.values().map(nodes).sum(),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 0,
        };
        children.saturating_add(1)
    }

    #[test]
    fn a_one_mebibyte_document_is_walked_once_per_value() {
        let mut value = document(1_700);
        assert!(serde_json::to_string(&value).expect("serializes").len() >= 1 << 20);
        let expected = nodes(&value);
        let started = Instant::now();
        let visited = redact_value(&mut value, &Secrets::new(SecretString::from("k7")));
        let elapsed = started.elapsed();
        assert_eq!(visited, expected);
        assert_eq!(value[3]["url"], json!("http://h/3?apikey=********&page=1"));
        assert_eq!(value[3]["password"], json!(REDACTION_MASK));
        assert!(elapsed.as_secs() < 5, "took {elapsed:?}");
    }

    #[test]
    fn free_text_time_scales_linearly() {
        let secrets = Secrets::new(SecretString::from("k7"));
        let time = |repeat: usize| {
            let text = "a=1&apikey=xyz http://u:p@h/passkey/abc password: p ".repeat(repeat);
            let started = Instant::now();
            let masked = crate::redact::text(&text, &secrets);
            assert!(!masked.contains("xyz"));
            started.elapsed()
        };
        let small = time(10_000);
        let large = time(40_000);
        // Four times the text: a quadratic pass would take about sixteen times
        // as long.
        assert!(large < small * 10, "small {small:?}, large {large:?}");
    }
}
