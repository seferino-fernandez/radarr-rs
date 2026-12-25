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
/// It serializes as the array or the page object Radarr sent. Radarr returns
/// some lists only whole; a page of one of those is cut out here, and has the
/// key names of Radarr's page object.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Listing<T> {
    /// The whole list.
    Whole(Vec<Received<T>>),
    /// One page, as Radarr sent it.
    Page(Received<Page<T>>),
    /// One page cut out of a list Radarr returns only whole.
    Cut(Page<Received<T>>),
}

impl<T> Listing<T> {
    /// Returns the whole list unless a page or page size was requested.
    pub(crate) fn cut(all: Vec<Received<T>>, paging: &Paging) -> Self {
        if paging.page.is_none() && paging.page_size.is_none() {
            Self::Whole(all)
        } else {
            Self::Cut(slice(all, paging))
        }
    }
}

impl<T> From<Received<Page<T>>> for Listing<T> {
    fn from(page: Received<Page<T>>) -> Self {
        Self::Page(page)
    }
}

/// Cuts the page `paging` asks for out of a complete list.
fn slice<R>(all: Vec<R>, paging: &Paging) -> Page<R> {
    let total = all.len();
    let positions = positions(paging);
    let records = all
        .into_iter()
        .skip(positions.start)
        .take(positions.len())
        .collect();
    part(records, total, paging)
}

/// The page holding the `records` at `paging`'s [`positions`] in a list of
/// `total` items.
pub(crate) fn part<R>(records: Vec<R>, total: usize, paging: &Paging) -> Page<R> {
    Page {
        page: i32::try_from(page_number(paging)).ok(),
        page_size: paging.page_size.and_then(|size| i32::try_from(size).ok()),
        ..whole(records, total)
    }
}

/// A page object holding `records`, out of `total`, and no page number.
pub(crate) fn whole<R>(records: Vec<R>, total: usize) -> Page<R> {
    Page {
        total_records: i32::try_from(total).ok(),
        records,
        ..Page::default()
    }
}

/// Converts every record of `page`, keeping everything else about it.
#[cfg(feature = "mcp")]
pub(crate) fn map<T, U>(page: Page<T>, convert: impl FnMut(T) -> U) -> Page<U> {
    Page {
        records: page.records.into_iter().map(convert).collect(),
        page: page.page,
        page_size: page.page_size,
        sort_key: page.sort_key,
        sort_direction: page.sort_direction,
        total_records: page.total_records,
        extra: page.extra,
    }
}

#[cfg(test)]
mod tests {
    use radarr_core::Received;
    use radarr_core::client::Paging;
    use radarr_core::models::TagResource;
    use serde_json::json;

    use super::{Listing, slice};

    fn paging(page: Option<u32>, page_size: Option<u32>) -> Paging {
        Paging {
            page,
            page_size,
            ..Paging::default()
        }
    }

    #[test]
    fn a_slice_returns_the_requested_page_and_the_total() {
        let page = slice((1..=7).collect(), &paging(Some(2), Some(3)));
        assert_eq!(page.records, [4, 5, 6]);
        assert_eq!((page.page, page.page_size), (Some(2), Some(3)));
        assert_eq!(page.total_records, Some(7));
    }

    #[test]
    fn a_slice_past_the_end_is_empty() {
        let page = slice((1..=7).collect(), &paging(Some(4), Some(3)));
        assert!(page.records.is_empty(), "{page:?}");
        assert_eq!(page.total_records, Some(7));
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
                Some(2),
                None,
                json!({"page": 2, "totalRecords": 3, "records": []}),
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
