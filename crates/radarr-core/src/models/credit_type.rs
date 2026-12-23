//! Whether a credit is a cast or crew role.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Distinguishes an on-screen cast credit from a behind-the-scenes crew
    /// credit.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CreditType {
        /// An on-screen acting credit.
        Cast = "cast",
        /// A behind-the-scenes crew credit.
        Crew = "crew",
    }
}
