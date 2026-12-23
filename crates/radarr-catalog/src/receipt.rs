//! The result of a write whose response has no body worth showing.

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

/// What a write did: the operation, the ids it targeted, how many, and
/// whether Radarr only queued the work.
///
/// It serializes as `{"operation": "delete", "movieIds": [5], "count": 1,
/// "queued": false}`; a receipt without ids drops the id key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    operation: &'static str,
    ids: Option<(&'static str, Targets)>,
    count: usize,
    queued: bool,
}

/// What a receipt's id key holds: numeric ids, or the guids of things Radarr
/// numbers no other way, such as releases.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Targets {
    /// Numeric ids, such as movie ids.
    Ids(Vec<i32>),
    /// Guids, such as release guids.
    Guids(Vec<String>),
}

impl Targets {
    fn len(&self) -> usize {
        match self {
            Self::Ids(ids) => ids.len(),
            Self::Guids(guids) => guids.len(),
        }
    }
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
        Self::targets(
            operation,
            key,
            Targets::Ids(ids.into_iter().map(Into::into).collect()),
        )
    }

    /// Creates a receipt for `guids`, serialized under `key` (such as
    /// `releaseGuids`), in the order given.
    #[must_use]
    pub fn guids(
        operation: &'static str,
        key: &'static str,
        guids: impl IntoIterator<Item = String>,
    ) -> Self {
        Self::targets(operation, key, Targets::Guids(guids.into_iter().collect()))
    }

    fn targets(operation: &'static str, key: &'static str, targets: Targets) -> Self {
        Self {
            operation,
            count: targets.len(),
            ids: Some((key, targets)),
            queued: false,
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
            queued: false,
        }
    }

    /// Marks the receipt as work Radarr queued as a command.
    #[must_use]
    pub fn into_queued(self) -> Self {
        Self {
            queued: true,
            ..self
        }
    }

    /// Returns the operation that ran.
    #[must_use]
    pub const fn operation(&self) -> &'static str {
        self.operation
    }

    /// Returns the id key and the targeted ids or guids, when the receipt has
    /// any.
    #[must_use]
    pub fn target(&self) -> Option<(&'static str, &Targets)> {
        self.ids.as_ref().map(|(key, targets)| (*key, targets))
    }

    /// Returns how many things the operation affected.
    #[must_use]
    pub const fn affected(&self) -> usize {
        self.count
    }

    /// Returns whether Radarr queued the work as a command instead of
    /// finishing it.
    #[must_use]
    pub const fn queued(&self) -> bool {
        self.queued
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
        map.serialize_entry("queued", &self.queued)?;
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
            "description": "What the write did; the ids sit under a `<noun>Ids` key, or the guids under a `<noun>Guids` key.",
            "properties": {
                "operation": { "type": "string" },
                "count": { "type": "integer", "minimum": 0 },
                "queued": { "type": "boolean" }
            },
            "required": ["operation", "count", "queued"],
            "additionalProperties": { "type": "array", "items": { "type": ["integer", "string"] } }
        })
    }
}

#[cfg(test)]
mod tests {
    use radarr_core::models::MovieId;
    use serde_json::json;

    use super::{Receipt, Targets};

    #[test]
    fn an_id_receipt_serializes_its_ids_under_the_noun_key() {
        let ids = [MovieId::try_from(5).unwrap(), MovieId::try_from(9).unwrap()];
        let receipt = Receipt::ids("bulk-delete", "movieIds", ids);
        assert_eq!(
            serde_json::to_value(&receipt).unwrap(),
            json!({ "operation": "bulk-delete", "movieIds": [5, 9], "count": 2, "queued": false })
        );
        assert_eq!(
            receipt.target(),
            Some(("movieIds", &Targets::Ids(vec![5, 9])))
        );
    }

    #[test]
    fn a_guid_receipt_serializes_its_guids_under_the_noun_key() {
        let receipt = Receipt::guids("grab", "releaseGuids", ["abc".to_owned()]);
        assert_eq!(
            serde_json::to_value(&receipt).unwrap(),
            json!({ "operation": "grab", "releaseGuids": ["abc"], "count": 1, "queued": false })
        );
        assert_eq!(
            receipt.target(),
            Some(("releaseGuids", &Targets::Guids(vec!["abc".to_owned()])))
        );
    }

    #[test]
    fn a_count_receipt_has_no_id_key() {
        let receipt = Receipt::count("clear", 3);
        assert_eq!(
            serde_json::to_value(&receipt).unwrap(),
            json!({ "operation": "clear", "count": 3, "queued": false })
        );
        assert_eq!(receipt.affected(), 3);
        assert!(!receipt.queued());
        assert_eq!(receipt.operation(), "clear");
    }

    #[test]
    fn a_queued_receipt_says_so() {
        let receipt = Receipt::count("refresh", 1).into_queued();
        assert!(receipt.queued());
        assert_eq!(serde_json::to_value(&receipt).unwrap()["queued"], true);
    }
}
