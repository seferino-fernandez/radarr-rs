//! Lists read whole or one page at a time.

use std::ops::Range;

use radarr_core::Received;
use radarr_core::client::Paging;
use radarr_core::models::{Page, SortDirection};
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

/// A list read whole or one page at a time.
///
/// It serializes as the array or the page object Radarr sent, or as a
/// [`CutPage`].
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Listing<T> {
    /// The whole list.
    Whole(Vec<Received<T>>),
    /// One page, as Radarr sent it.
    Page(Received<Page<T>>),
    /// One page cut out of a list Radarr returns only whole.
    Cut(CutPage<Received<T>>),
}

impl<T> Listing<T> {
    /// Returns the whole list unless a page or page size was requested.
    pub(crate) fn cut(all: Vec<Received<T>>, paging: &Paging) -> Self {
        if paging.page.is_none() && paging.page_size.is_none() {
            Self::Whole(all)
        } else {
            Self::Cut(CutPage::slice(all, paging))
        }
    }
}

impl<T> From<Received<Page<T>>> for Listing<T> {
    fn from(page: Received<Page<T>>) -> Self {
        Self::Page(page)
    }
}

/// A page put together here instead of by Radarr, with the key names of
/// Radarr's page object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutPage<R> {
    /// 1-based page number; absent on a page that holds a whole list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// Records per page, when a size was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    /// Records across every page.
    pub total_records: usize,
    /// The records on this page.
    pub records: Vec<R>,
}

impl<R> CutPage<R> {
    /// The page holding the `records` at `paging`'s [`positions`] in a list
    /// of `total_records` items.
    pub(crate) fn new(records: Vec<R>, total_records: usize, paging: &Paging) -> Self {
        Self {
            page: Some(page_number(paging)),
            page_size: paging.page_size,
            total_records,
            records,
        }
    }

    /// Cuts the page `paging` asks for out of a complete list.
    fn slice(all: Vec<R>, paging: &Paging) -> Self {
        let total = all.len();
        let positions = positions(paging);
        let records = all
            .into_iter()
            .skip(positions.start)
            .take(positions.len())
            .collect();
        Self::new(records, total, paging)
    }

    /// A page holding a whole list.
    #[cfg(feature = "mcp")]
    pub(crate) const fn whole(records: Vec<R>) -> Self {
        Self {
            page: None,
            page_size: None,
            total_records: records.len(),
            records,
        }
    }

    /// Converts every record.
    #[cfg(feature = "mcp")]
    pub(crate) fn map<U>(self, convert: impl FnMut(R) -> U) -> CutPage<U> {
        CutPage {
            page: self.page,
            page_size: self.page_size,
            total_records: self.total_records,
            records: self.records.into_iter().map(convert).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use radarr_core::Received;
    use radarr_core::client::Paging;
    use radarr_core::models::TagResource;
    use serde_json::json;

    use super::{CutPage, Listing};

    fn paging(page: Option<u32>, page_size: Option<u32>) -> Paging {
        Paging {
            page,
            page_size,
            ..Paging::default()
        }
    }

    #[test]
    fn a_slice_returns_the_requested_page_and_the_total() {
        let page = CutPage::slice((1..=7).collect(), &paging(Some(2), Some(3)));
        assert_eq!(page.records, [4, 5, 6]);
        assert_eq!((page.page, page.page_size), (Some(2), Some(3)));
        assert_eq!(page.total_records, 7);
    }

    #[test]
    fn a_slice_past_the_end_is_empty() {
        let page = CutPage::slice((1..=7).collect(), &paging(Some(4), Some(3)));
        assert!(page.records.is_empty(), "{page:?}");
        assert_eq!(page.total_records, 7);
    }

    #[test]
    fn a_list_is_whole_unless_a_page_or_a_page_size_is_asked_for() {
        let tags: Vec<Received<TagResource>> =
            serde_json::from_str(r#"[{"id":1,"label":null},{"id":0},{"id":3}]"#).unwrap();
        for (page, page_size, expected) in [
            (
                None,
                None,
                json!([{"id": 1, "label": null}, {"id": 0}, {"id": 3}]),
            ),
            (
                Some(u32::MAX),
                None,
                json!({"page": u32::MAX, "totalRecords": 3, "records": []}),
            ),
            (
                None,
                Some(2),
                json!({
                    "page": 1, "pageSize": 2, "totalRecords": 3,
                    "records": [{"id": 1, "label": null}, {"id": 0}]
                }),
            ),
        ] {
            let listing = Listing::cut(tags.clone(), &paging(page, page_size));
            assert_eq!(serde_json::to_value(listing).unwrap(), expected);
        }
    }
}
