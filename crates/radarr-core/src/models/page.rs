//! One page of a paged list endpoint, with its paging metadata.

use crate::models;
use serde::{Deserialize, Deserializer, Serialize};

/// One page of `T` records, as every paged Radarr endpoint returns them.
///
/// [`records`](Self::records) is empty when the server omits it or sends `null`.
#[serde_with::skip_serializing_none]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))]
pub struct Page<T> {
    /// The 1-based page number.
    pub page: Option<i32>,
    /// The number of records per page.
    pub page_size: Option<i32>,
    /// The field records are sorted by.
    pub sort_key: Option<String>,
    /// The direction records are sorted in.
    pub sort_direction: Option<models::SortDirection>,
    /// The total number of records across all pages.
    pub total_records: Option<i32>,
    /// The records on this page.
    #[serde(default = "Vec::new", deserialize_with = "null_as_empty")]
    pub records: Vec<T>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}

// Derived `Default` would require `T: Default`, which an empty page does not need.
impl<T> Default for Page<T> {
    fn default() -> Self {
        Self {
            page: None,
            page_size: None,
            sort_key: None,
            sort_direction: None,
            total_records: None,
            records: Vec::new(),
            extra: models::UnknownFields::default(),
        }
    }
}

fn null_as_empty<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::Page;
    use serde_json::json;

    #[test]
    fn missing_and_null_records_decode_as_an_empty_page() {
        let missing: Page<i32> = serde_json::from_value(json!({ "page": 1 })).unwrap();
        let null: Page<i32> =
            serde_json::from_value(json!({ "page": 1, "records": null })).unwrap();
        assert_eq!(missing.records, Vec::<i32>::new());
        assert_eq!(null, missing);
    }

    #[test]
    fn a_page_round_trips_its_records_and_unknown_keys() {
        let body = json!({
            "page": 2,
            "pageSize": 10,
            "sortKey": "date",
            "sortDirection": "descending",
            "totalRecords": 11,
            "records": [7],
            "futureField": "kept"
        });
        let page: Page<i32> = serde_json::from_value(body.clone()).unwrap();
        assert_eq!(page.records, vec![7]);
        assert_eq!(page.total_records, Some(11));
        assert_eq!(serde_json::to_value(&page).unwrap(), body);
    }
}
