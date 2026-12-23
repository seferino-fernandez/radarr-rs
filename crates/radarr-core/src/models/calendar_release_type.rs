//! Which movie release date a calendar entry represents.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The kind of release date a calendar entry is keyed on.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CalendarReleaseType {
        /// The movie's theatrical (cinema) release date.
        CinemaRelease = "cinemaRelease",
        /// The movie's digital release date.
        DigitalRelease = "digitalRelease",
        /// The movie's physical media release date.
        PhysicalRelease = "physicalRelease",
    }
}
