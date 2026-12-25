//! Movies by release date.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use radarr_core::client::CalendarQuery;
use radarr_core::models::MovieResource;
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::Shown;
use crate::operation::refused;
#[cfg(feature = "mcp")]
use crate::views::MovieSummary;
use crate::{Operation, Policy, Spec, views};

const GROUP: &str = "calendar";

args! {
    /// Arguments of a calendar read.
    pub struct CalendarArgs {
        /// First day, as `YYYY-MM-DD` or an RFC 3339 time; Radarr picks a default when omitted.
        #[cfg_attr(feature = "cli", arg(long))]
        pub start: Option<String>,
        /// Last day, as `YYYY-MM-DD` or an RFC 3339 time; Radarr picks a default when omitted.
        #[cfg_attr(feature = "cli", arg(long))]
        pub end: Option<String>,
        /// Include unmonitored movies.
        #[cfg_attr(feature = "cli", arg(long))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub unmonitored: bool,
        /// Only movies with these tag labels.
        #[cfg_attr(feature = "cli", arg(long, value_delimiter = ','))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub tags: Vec<String>,
        /// Return whole movies instead of the compact view.
        #[cfg_attr(feature = "cli", arg(skip))]
        #[cfg_attr(feature = "mcp", serde(default))]
        pub verbose: bool,
    }
}

#[cfg(any(feature = "cli", feature = "mcp"))]
impl TryFrom<CalendarArgs> for CalendarQuery {
    type Error = radarr_core::Error;

    fn try_from(args: CalendarArgs) -> radarr_core::Result<Self> {
        Ok(Self {
            start: args
                .start
                .as_deref()
                .map(|day| bound("start", day))
                .transpose()?,
            end: args
                .end
                .as_deref()
                .map(|day| bound("end", day))
                .transpose()?,
            unmonitored: args.unmonitored.then_some(true),
            tags: args.tags,
        })
    }
}

/// Parses a calendar bound: a `YYYY-MM-DD` day starts at midnight UTC, and
/// an RFC 3339 time is converted to UTC.
///
/// # Examples
///
/// ```
/// use radarr_catalog::ops::calendar::bound;
///
/// let day = bound("start", "2026-01-02")?;
/// assert_eq!(day.to_string(), "2026-01-02T00:00:00Z");
/// let time = bound("end", "2026-01-02T12:00:00+02:00")?;
/// assert_eq!(time.to_string(), "2026-01-02T10:00:00Z");
/// # Ok::<(), radarr_core::Error>(())
/// ```
///
/// # Errors
///
/// Returns [`radarr_core::Error::InvalidInput`] naming `field` when `text`
/// is neither a `YYYY-MM-DD` day nor an RFC 3339 time.
pub fn bound(field: &'static str, text: &str) -> radarr_core::Result<Timestamp> {
    if let Ok(time) = text.parse::<Timestamp>() {
        return Ok(time);
    }
    Date::strptime("%Y-%m-%d", text)
        .ok()
        .and_then(|day| day.to_zoned_datetime(TimeZone::UTC).ok())
        .map(|midnight| midnight.timestamp())
        .ok_or_else(|| refused(field, "must be YYYY-MM-DD or an RFC 3339 time"))
}

/// Lists movies released between two days.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = CalendarQuery;
    type Output = Vec<Received<MovieResource>>;
    const SPEC: Spec = Spec::new(
        "list_calendar",
        "List calendar",
        "List movies with a cinema, digital or physical release between two days",
        Policy::READ,
        views::MOVIES,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_calendar",
        "List movies with a cinema, digital or physical release between start and end, as compact summaries unless verbose.",
    );

    async fn call(
        client: &RadarrClient,
        query: CalendarQuery,
    ) -> radarr_core::Result<Vec<Received<MovieResource>>> {
        client.calendar().list(query).await
    }
}

cli!(List, CalendarArgs, |args| Ok(CalendarQuery::try_from(
    args
)?));
mcp!(
    List, CalendarArgs => Items<Shown<MovieSummary, MovieResource>>,
    |args| {
        let verbose = args.verbose;
        Ok((CalendarQuery::try_from(args)?, verbose))
    },
    |output, verbose: bool| Items::from(output).map(|movie| Shown::of(movie, verbose)),
);

#[cfg(test)]
mod tests {
    use jiff::tz::Offset;

    use super::bound;

    #[test]
    fn a_day_bound_starts_at_midnight_utc() {
        assert_eq!(
            bound("start", "2026-11-08")
                .unwrap()
                .display_with_offset(Offset::UTC)
                .to_string(),
            "2026-11-08T00:00:00+00:00"
        );
    }

    #[test]
    fn a_time_bound_is_converted_to_utc() {
        assert_eq!(
            bound("end", "2026-11-08T02:00:00+02:00")
                .unwrap()
                .display_with_offset(Offset::UTC)
                .to_string(),
            "2026-11-08T00:00:00+00:00"
        );
    }

    #[test]
    fn anything_else_names_the_field() {
        let error = bound("end", "next week").unwrap_err();
        assert!(
            error.to_string().contains("end: must be YYYY-MM-DD"),
            "{error}"
        );
    }
}
