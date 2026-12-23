//! Which date Radarr uses to date-stamp downloaded movie files.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The date Radarr applies to a movie file on import.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum FileDateType {
        /// Do not change the file's date.
        None = "none",
        /// Use the movie's cinema (theatrical) release date.
        Cinemas = "cinemas",
        /// Use the movie's physical/digital release date.
        Release = "release",
    }
}
