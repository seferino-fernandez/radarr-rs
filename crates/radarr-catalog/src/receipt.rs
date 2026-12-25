//! The result of a write whose response has no body worth showing.

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

/// What a write did: the operation, the ids it targeted and how many.
///
/// It serializes as `{"operation": "delete", "movieIds": [5], "count": 1}`; a
/// receipt without ids drops the id key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    operation: &'static str,
    ids: Option<(&'static str, Vec<i32>)>,
    count: usize,
}

impl Receipt {
    /// Creates a receipt for `ids`, serialized under `key` (such as
    /// `movieIds`), in the order given.
    #[must_use]
    pub fn ids<I: Into<i32>>(
        operation: &'static str,
        key: &'static str,
        ids: impl IntoIterator<Item = I>,
    ) -> Self {
        let ids: Vec<i32> = ids.into_iter().map(Into::into).collect();
        Self {
            operation,
            count: ids.len(),
            ids: Some((key, ids)),
        }
    }

    /// Creates a receipt with only a count, such as the number of entries
    /// cleared.
    #[must_use]
    pub const fn count(operation: &'static str, count: usize) -> Self {
        Self {
            operation,
            ids: None,
            count,
        }
    }

    /// Returns the operation that ran.
    #[must_use]
    pub const fn operation(&self) -> &'static str {
        self.operation
    }

    /// Returns the id key and the targeted ids, when the receipt has any.
    #[must_use]
    pub fn target(&self) -> Option<(&'static str, &[i32])> {
        self.ids.as_ref().map(|(key, ids)| (*key, ids.as_slice()))
    }

    /// Returns how many things the operation affected.
    #[must_use]
    pub const fn affected(&self) -> usize {
        self.count
    }
}

impl Serialize for Receipt {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("operation", self.operation)?;
        if let Some((key, ids)) = &self.ids {
            map.serialize_entry(key, ids)?;
        }
        map.serialize_entry("count", &self.count)?;
        map.end()
    }
}

#[cfg(feature = "mcp")]
impl schemars::JsonSchema for Receipt {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Receipt".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "object",
            "description": "What the write did; the ids sit under a `<noun>Ids` key.",
            "properties": {
                "operation": { "type": "string" },
                "count": { "type": "integer", "minimum": 0 }
            },
            "required": ["operation", "count"],
            "additionalProperties": { "type": "array", "items": { "type": "integer" } }
        })
    }
}

#[cfg(test)]
mod tests {
    use radarr_core::models::MovieId;
    use serde_json::json;

    use super::Receipt;

    #[test]
    fn an_id_receipt_serializes_its_ids_under_the_noun_key() {
        let ids = [MovieId::try_from(5).unwrap(), MovieId::try_from(9).unwrap()];
        let receipt = Receipt::ids("bulk-delete", "movieIds", ids);
        assert_eq!(
            serde_json::to_value(&receipt).unwrap(),
            json!({ "operation": "bulk-delete", "movieIds": [5, 9], "count": 2 })
        );
        assert_eq!(receipt.target(), Some(("movieIds", &[5, 9][..])));
    }

    #[test]
    fn a_count_receipt_has_no_id_key() {
        let receipt = Receipt::count("clear", 3);
        assert_eq!(
            serde_json::to_value(&receipt).unwrap(),
            json!({ "operation": "clear", "count": 3 })
        );
        assert_eq!(receipt.affected(), 3);
        assert_eq!(receipt.operation(), "clear");
    }
}
