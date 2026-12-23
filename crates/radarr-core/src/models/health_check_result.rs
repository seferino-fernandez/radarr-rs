//! The severity of a Radarr system health check.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// How severe a [`HealthResource`](crate::models::HealthResource) issue is.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum HealthCheckResult {
        /// No issue was found.
        Ok = "ok",
        /// An informational notice.
        Notice = "notice",
        /// A warning that does not block normal operation.
        Warning = "warning",
        /// An error that likely prevents normal operation.
        Error = "error",
    }
}
