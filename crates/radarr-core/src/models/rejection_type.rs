//! Whether a release rejection can be overridden.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Whether a release rejection is permanent or can be retried later.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum RejectionType {
        /// The rejection will not be reconsidered.
        Permanent = "permanent",
        /// The rejection may no longer apply on a later attempt.
        Temporary = "temporary",
    }
}
