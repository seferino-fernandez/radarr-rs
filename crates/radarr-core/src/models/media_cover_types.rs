//! The kinds of cover art Radarr can serve for a movie or collection.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The type of image a [`MediaCover`](crate::models::MediaCover) entry
    /// holds.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum MediaCoverTypes {
        /// The image type is not recognized.
        Unknown = "unknown",
        /// The movie or collection poster.
        Poster = "poster",
        /// A wide banner image.
        Banner = "banner",
        /// Background/fanart artwork.
        Fanart = "fanart",
        /// A screenshot taken from the movie.
        Screenshot = "screenshot",
        /// A headshot image (e.g. of a cast member).
        Headshot = "headshot",
        /// A clear logo image.
        Clearlogo = "clearlogo",
    }
}
