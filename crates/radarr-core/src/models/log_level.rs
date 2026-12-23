//! Severity levels used to filter Radarr's structured application log.

use super::wire_enum::wire_enum;

wire_enum! {
    closed
    /// A minimum severity for Radarr log events.
    ///
    /// Radarr returns entries at the selected level and every more severe level.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum LogLevel {
        /// Trace events.
        Trace = "trace",
        /// Debug events.
        Debug = "debug",
        /// Informational events.
        Info = "info",
        /// Warning events.
        Warn = "warn",
        /// Error events.
        Error = "error",
        /// Fatal events.
        Fatal = "fatal",
    }
}

#[cfg(test)]
mod tests {
    use super::LogLevel;
    use crate::Error;

    #[test]
    fn every_level_round_trips_through_its_wire_spelling() {
        for (wire, level) in [
            ("trace", LogLevel::Trace),
            ("debug", LogLevel::Debug),
            ("info", LogLevel::Info),
            ("warn", LogLevel::Warn),
            ("error", LogLevel::Error),
            ("fatal", LogLevel::Fatal),
        ] {
            assert_eq!(level.to_string(), wire);
            assert_eq!(serde_json::to_value(level).unwrap(), wire);
            assert_eq!(
                serde_json::from_value::<LogLevel>(serde_json::json!(wire)).unwrap(),
                level
            );
            assert_eq!(wire.parse::<LogLevel>().unwrap(), level);
        }
    }

    #[test]
    fn an_unknown_level_is_rejected_naming_the_valid_ones() {
        let Err(Error::InvalidInput { field, message }) = "warning".parse::<LogLevel>() else {
            panic!("warning parsed as a level");
        };
        assert_eq!(field, "LogLevel");
        assert_eq!(
            message,
            r#""warning" is not one of: trace, debug, info, warn, error, fatal"#
        );
        serde_json::from_str::<LogLevel>("\"warning\"").unwrap_err();
    }
}
