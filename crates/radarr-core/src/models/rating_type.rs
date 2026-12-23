//! Whether a rating comes from users or critics.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The kind of audience a [`RatingChild`](crate::models::RatingChild)
    /// rating was collected from.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum RatingType {
        /// A user (audience) rating.
        User = "user",
        /// A critic rating.
        Critic = "critic",
    }
}
