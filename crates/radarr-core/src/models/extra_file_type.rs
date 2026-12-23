//! The kind of extra file kept alongside a movie's video file.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The category of an
    /// [`ExtraFileResource`](crate::models::ExtraFileResource).
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ExtraFileType {
        /// A subtitle file.
        Subtitle = "subtitle",
        /// A metadata file (e.g. an NFO or metadata image).
        Metadata = "metadata",
        /// Any other extra file.
        OtherFile = "other",
    }
}
