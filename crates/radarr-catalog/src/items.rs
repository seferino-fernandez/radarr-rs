//! One page of a collection, with the paging it came from.

use std::ops::Range;

use radarr_core::client::Paging;
use radarr_core::models::{Page, SortDirection, UnknownFields};
use serde::Serialize;

/// Returns `paging` sorted newest first by `date` unless it names its own
/// sort.
pub(crate) fn newest_first(mut paging: Paging) -> Paging {
    if paging.sort_key.is_none() {
        paging.sort_key = Some("date".to_owned());
        paging.sort_direction = Some(SortDirection::Descending);
    }
    paging
}

/// The 0-based positions `paging` names in an unpaged collection.
///
/// A missing page number names the first page, and a missing page size every
/// remaining item.
pub(crate) fn positions(paging: &Paging) -> Range<usize> {
    let size = paging.page_size.map_or(usize::MAX, |size| {
        usize::try_from(size).unwrap_or(usize::MAX)
    });
    let start = usize::try_from(page_number(paging).saturating_sub(1))
        .unwrap_or(usize::MAX)
        .saturating_mul(size);
    start..start.saturating_add(size)
}

/// The 1-based page `paging` names, the first when it names none.
fn page_number(paging: &Paging) -> u32 {
    paging.page.unwrap_or(1).max(1)
}

/// A collection result: the items, how many there are, and, for a paged
/// read, which page they are and how many records exist in total.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
pub struct Items<T> {
    /// The returned items.
    pub items: Vec<T>,
    /// Number of returned items.
    pub count: usize,
    /// 1-based page number, for a paged read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// Requested page size, for a paged read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    /// Records across every page, for a paged read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_records: Option<u64>,
    /// Field Radarr sorted the page by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_key: Option<String>,
    /// Direction Radarr sorted the page in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_direction: Option<SortDirection>,
    /// Page fields Radarr sent that this client does not model, kept apart so
    /// that none can replace one of the keys above.
    #[serde(skip_serializing_if = "UnknownFields::is_empty")]
    pub extra: UnknownFields,
}

impl<T> Items<T> {
    /// Wraps a page Radarr returned, keeping everything Radarr says about it.
    #[must_use]
    pub fn from_page(page: Page<T>) -> Self {
        Self {
            count: page.records.len(),
            items: page.records,
            page: page.page.and_then(|n| u32::try_from(n).ok()),
            page_size: page.page_size.and_then(|n| u32::try_from(n).ok()),
            total_records: page.total_records.and_then(|n| u64::try_from(n).ok()),
            sort_key: page.sort_key,
            sort_direction: page.sort_direction,
            extra: page.extra,
        }
    }

    /// Returns the complete collection unless a page or page size was requested.
    #[must_use]
    pub fn cut(all: Vec<T>, paging: &Paging) -> Self {
        if paging.page.is_none() && paging.page_size.is_none() {
            Self::from(all)
        } else {
            Self::slice(all, paging)
        }
    }

    /// Cuts the requested page out of a complete, unpaged collection.
    ///
    /// A missing page number reads the first page, and a missing page size
    /// takes every remaining item.
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_catalog::Items;
    /// use radarr_core::client::Paging;
    ///
    /// let paging = Paging {
    ///     page: Some(2),
    ///     page_size: Some(3),
    ///     ..Paging::default()
    /// };
    /// let items = Items::slice((1..=7).collect(), &paging);
    /// assert_eq!(items.items, [4, 5, 6]);
    /// assert_eq!(items.total_records, Some(7));
    /// ```
    #[must_use]
    pub fn slice(all: Vec<T>, paging: &Paging) -> Self {
        let total = all.len();
        let positions = positions(paging);
        let items = all
            .into_iter()
            .skip(positions.start)
            .take(positions.len())
            .collect();
        Self::part(items, total, paging)
    }

    /// Wraps the `items` at `paging`'s [`positions`] in an unpaged collection
    /// of `total` items.
    pub(crate) fn part(items: Vec<T>, total: usize, paging: &Paging) -> Self {
        Self {
            page: Some(page_number(paging)),
            page_size: paging.page_size,
            total_records: u64::try_from(total).ok(),
            ..Self::from(items)
        }
    }

    /// Converts every item, keeping the paging.
    #[must_use]
    pub fn map<U>(self, convert: impl FnMut(T) -> U) -> Items<U> {
        Items {
            items: self.items.into_iter().map(convert).collect(),
            count: self.count,
            page: self.page,
            page_size: self.page_size,
            total_records: self.total_records,
            sort_key: self.sort_key,
            sort_direction: self.sort_direction,
            extra: self.extra,
        }
    }
}

impl<T> From<Vec<T>> for Items<T> {
    fn from(items: Vec<T>) -> Self {
        Self {
            count: items.len(),
            items,
            page: None,
            page_size: None,
            total_records: None,
            sort_key: None,
            sort_direction: None,
            extra: UnknownFields::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use radarr_core::client::Paging;

    use super::Items;

    fn paging(page: u32, page_size: u32) -> Paging {
        Paging {
            page: Some(page),
            page_size: Some(page_size),
            ..Paging::default()
        }
    }

    #[test]
    fn a_slice_returns_the_requested_page_and_the_total() {
        let items = Items::slice((1..=7).collect(), &paging(2, 3));
        assert_eq!(items.items, vec![4, 5, 6]);
        assert_eq!(items.count, 3);
        assert_eq!(items.page, Some(2));
        assert_eq!(items.page_size, Some(3));
        assert_eq!(items.total_records, Some(7));
    }

    #[test]
    fn a_slice_past_the_end_is_empty() {
        let items = Items::slice((1..=7).collect(), &paging(4, 3));
        assert!(items.items.is_empty(), "{items:?}");
        assert_eq!(items.count, 0);
        assert_eq!(items.total_records, Some(7));
    }

    #[test]
    fn a_slice_without_paging_is_everything() {
        let items = Items::slice((1..=7).collect::<Vec<i32>>(), &Paging::default());
        assert_eq!(items.count, 7);
        assert_eq!(items.page, Some(1));
        assert_eq!(items.page_size, None);
    }

    #[test]
    fn an_unpaged_list_serializes_without_paging_keys() {
        let value = serde_json::to_value(Items::from(vec![1, 2])).unwrap();
        assert_eq!(value, serde_json::json!({ "items": [1, 2], "count": 2 }));
    }

    #[test]
    fn cut_pages_when_either_flag_is_present() {
        use serde_json::json;

        for (page, page_size, expected) in [
            (None, None, json!({"items": [1, 2, 3], "count": 3})),
            (
                Some(2),
                None,
                json!({"items": [], "count": 0, "page": 2, "total_records": 3}),
            ),
            (
                None,
                Some(2),
                json!({"items": [1, 2], "count": 2, "page": 1, "page_size": 2, "total_records": 3}),
            ),
        ] {
            let paging = Paging {
                page,
                page_size,
                ..Paging::default()
            };
            let items = Items::cut(vec![1, 2, 3], &paging);
            assert_eq!(serde_json::to_value(items).unwrap(), expected);
        }
    }

    #[test]
    fn map_keeps_the_paging() {
        let items = Items::slice((1..=5).collect(), &paging(1, 2)).map(|n: i32| n.to_string());
        assert_eq!(items.items, vec!["1", "2"]);
        assert_eq!(items.total_records, Some(5));
    }
}
