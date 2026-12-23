//! A TMDB release-region country code.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// A country code used to select TMDB regional release dates and
    /// certifications.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum TmdbCountryCode {
        /// Australia.
        Au = "au",
        /// Brazil.
        Br = "br",
        /// Canada.
        Ca = "ca",
        /// France.
        Fr = "fr",
        /// Germany.
        De = "de",
        /// United Kingdom.
        Gb = "gb",
        /// India.
        In = "in",
        /// Ireland.
        Ie = "ie",
        /// Italy.
        It = "it",
        /// New Zealand.
        Nz = "nz",
        /// Romania.
        Ro = "ro",
        /// Spain.
        Es = "es",
        /// United States.
        Us = "us",
    }
}
