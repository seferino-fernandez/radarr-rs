//! The source a release's quality was captured from.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The physical or digital source a release's quality tier was captured
    /// from.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum QualitySource {
        /// The source could not be determined.
        Unknown = "unknown",
        /// A cinema camera recording (cam).
        Cam = "cam",
        /// A telesync capture.
        Telesync = "telesync",
        /// A telecine capture.
        Telecine = "telecine",
        /// A pre-release workprint copy.
        Workprint = "workprint",
        /// A DVD source.
        Dvd = "dvd",
        /// A television broadcast source.
        Tv = "tv",
        /// A web download (WEB-DL).
        Webdl = "webdl",
        /// A web rip (`WEBRip`).
        Webrip = "webrip",
        /// A Blu-ray source.
        Bluray = "bluray",
    }
}
