//! A modifier applied to a [`Quality`](crate::models::Quality) (e.g. remux,
//! screener).

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// A qualifier that refines a base quality/resolution.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum Modifier {
        /// No modifier applies.
        None = "none",
        /// A regional release.
        Regional = "regional",
        /// A screener release.
        Screener = "screener",
        /// A raw HD release.
        Rawhd = "rawhd",
        /// A Blu-ray disk image.
        Brdisk = "brdisk",
        /// A remux.
        Remux = "remux",
    }
}
