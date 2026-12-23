//! Top-level properties kept from a response without a typed field.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Holds the JSON properties a resource received but does not model.
///
/// The properties serialize back verbatim next to the typed fields, so a
/// resource read from Radarr and saved again keeps settings this client does
/// not type yet. They are not typed API: names and values change with the
/// server version.
///
/// Use it on a model as
/// `#[serde(flatten, default, skip_serializing_if = "UnknownFields::is_empty")]`.
///
/// A resource fills this only by deserialization, which never puts a property
/// the resource models into it. There is deliberately no conversion from a
/// map: a hand-built map could hold a modeled key, which would then serialize
/// twice and could override the typed field.
///
/// `Debug` prints the property names only, because an unmodeled value can be
/// a credential. Values under credential-like keys are masked when the
/// resource is shown through [`crate::Redacted`].
///
/// # Examples
///
/// ```
/// use radarr_core::models::TagResource;
///
/// # fn main() -> Result<(), serde_json::Error> {
/// let tag: TagResource = serde_json::from_value(serde_json::json!({
///     "id": 1,
///     "label": "movies",
///     "color": "blue"
/// }))?;
/// assert_eq!(tag.extra.get("color"), Some(&serde_json::json!("blue")));
/// assert_eq!(serde_json::to_value(&tag)?["color"], "blue");
/// # Ok(())
/// # }
/// ```
///
/// There is no conversion from a map, so this does not compile:
///
/// ```compile_fail
/// let _ = radarr_core::models::UnknownFields::from(serde_json::Map::new());
/// ```
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnknownFields(Map<String, Value>);

impl UnknownFields {
    /// Returns the value kept for `key`, if any.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// Reports whether a value is kept for `key`.
    #[must_use]
    pub fn contains_key(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    /// Iterates over the names of the kept properties.
    pub fn keys(&self) -> serde_json::map::Keys<'_> {
        self.0.keys()
    }

    /// Iterates over the kept properties.
    pub fn iter(&self) -> serde_json::map::Iter<'_> {
        self.0.iter()
    }

    /// Returns the number of kept properties.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Reports whether no properties were kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<'a> IntoIterator for &'a UnknownFields {
    type Item = (&'a String, &'a Value);
    type IntoIter = serde_json::map::Iter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl std::fmt::Debug for UnknownFields {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("UnknownFields")
            .field(&self.0.keys().collect::<Vec<_>>())
            .finish()
    }
}

#[cfg(feature = "schema")]
impl schemars::JsonSchema for UnknownFields {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("UnknownFields")
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "object" })
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    use super::UnknownFields;
    use crate::{Redacted, Secrets};

    #[serde_with::skip_serializing_none]
    #[derive(Debug, Default, Serialize, Deserialize)]
    struct Resource {
        name: Option<String>,
        #[serde(flatten, default, skip_serializing_if = "UnknownFields::is_empty")]
        extra: UnknownFields,
    }

    #[test]
    fn debug_names_the_keys_but_never_prints_a_value() {
        let resource: Resource = serde_json::from_value(json!({"apiKey": "K"})).unwrap();
        let debug = format!("{:?}", resource.extra);
        assert_eq!(debug, r#"UnknownFields(["apiKey"])"#);
        assert!(!format!("{resource:#?}").contains("\"K\""));
    }

    #[test]
    fn unmodeled_properties_serialize_back_verbatim() {
        let body = json!({"name": "n", "futureField": {"nested": [1, null, "x"]}});
        let resource: Resource = serde_json::from_value(body.clone()).unwrap();
        assert_eq!(resource.extra.len(), 1);
        assert_eq!(resource.extra.get("name"), None);
        assert_eq!(serde_json::to_value(&resource).unwrap(), body);
    }

    #[test]
    fn an_empty_set_adds_no_keys() {
        let resource = Resource::default();
        assert!(resource.extra.is_empty());
        assert_eq!(serde_json::to_value(&resource).unwrap(), json!({}));
    }

    #[test]
    fn redacted_output_masks_a_secret_kept_as_an_unknown_field() {
        let resource: Resource =
            serde_json::from_value(json!({"name": "n", "apiKey": "K", "color": "blue"})).unwrap();
        let shown = Redacted::new(&resource, &Secrets::default()).unwrap();
        let value = shown.as_value();
        assert_ne!(value["apiKey"], "K");
        assert_eq!(value["color"], "blue");
    }
}
