//! How a movie's runtime is displayed.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The format used to display a movie's runtime.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum MovieRuntimeFormatType {
        /// Show the runtime as hours and minutes.
        HoursMinutes = "hoursMinutes",
        /// Show the runtime as a plain number of minutes.
        Minutes = "minutes",
    }
}
