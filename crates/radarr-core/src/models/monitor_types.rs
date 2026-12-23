//! What to monitor when a movie is added.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// What Radarr monitors after adding a movie.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum MonitorTypes {
        /// Monitor only the movie itself.
        MovieOnly = "movieOnly",
        /// Monitor the movie and its TMDB collection.
        MovieAndCollection = "movieAndCollection",
        /// Do not monitor anything.
        None = "none",
    }
}
