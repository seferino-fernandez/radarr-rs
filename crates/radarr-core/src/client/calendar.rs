//! Movies with cinema, digital or physical release dates in a window.

use jiff::Timestamp;
use jiff::tz::Offset;
use reqwest::Method;

use super::handle::handle;
use crate::{Received, Result, models};

handle! {
    /// Calendar reads, from
    /// [`RadarrClient::calendar`](super::RadarrClient::calendar).
    ///
    /// Bounds are UTC instants, not strings:
    ///
    /// ```compile_fail,E0308
    /// use radarr_core::client::CalendarQuery;
    ///
    /// let query = CalendarQuery {
    ///     start: Some("2026-01-01T00:00:00Z"),
    ///     ..CalendarQuery::default()
    /// };
    /// ```
    pub struct Calendar;
}

/// Filters for [`Calendar::list`].
#[derive(Clone, Debug, Default)]
pub struct CalendarQuery {
    /// `start`, sent as an RFC 3339 instant.
    pub start: Option<Timestamp>,
    /// `end`, sent as an RFC 3339 instant.
    pub end: Option<Timestamp>,
    /// `unmonitored` option.
    pub unmonitored: Option<bool>,
    /// `tags` as one comma-joined value of tag ids or labels.
    pub tags: Vec<String>,
}

impl Calendar<'_> {
    /// `GET /api/v3/calendar`: lists movies with a cinema, digital or physical
    /// release date in the window.
    ///
    /// No default bounds are added: a `None` bound is left out of the request.
    pub async fn list(&self, query: CalendarQuery) -> Result<Vec<Received<models::MovieResource>>> {
        self.client
            .route(Method::GET, "/api/v3/calendar")
            .query_opt("start", query.start.map(rfc3339))
            .query_opt("end", query.end.map(rfc3339))
            .query_opt("unmonitored", query.unmonitored)
            .query_opt(
                "tags",
                (!query.tags.is_empty()).then(|| query.tags.join(",")),
            )
            .receive_list()
            .await
    }
}

/// An instant as RFC 3339 text with a `+00:00` offset.
fn rfc3339(instant: Timestamp) -> String {
    instant.display_with_offset(Offset::UTC).to_string()
}
