//! Why an operation produced no output.

use std::fmt;

/// Why an operation produced no output.
#[derive(Debug)]
pub enum Failure {
    /// The client refused the input or the call failed.
    Core(radarr_core::Error),
    /// A JSON body did not decode into the typed value the operation sends.
    ///
    /// The message never quotes the body: the serde error, which may, is only
    /// reachable through [`source`](std::error::Error::source).
    Serialize(serde_json::Error),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Core(error) => error.fmt(f),
            Self::Serialize(_) => f.write_str("the JSON body does not have the expected shape"),
        }
    }
}

impl std::error::Error for Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Core(error) => error.source(),
            Self::Serialize(error) => Some(error),
        }
    }
}

impl From<radarr_core::Error> for Failure {
    fn from(error: radarr_core::Error) -> Self {
        Self::Core(error)
    }
}

impl From<serde_json::Error> for Failure {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialize(error)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::Failure;

    #[test]
    fn a_core_failure_reads_as_the_core_error() {
        let failure = Failure::from(radarr_core::Error::InvalidInput {
            field: "ids",
            message: "needs at least one id".to_owned(),
        });
        assert_eq!(
            failure.to_string(),
            radarr_core::Error::InvalidInput {
                field: "ids",
                message: "needs at least one id".to_owned(),
            }
            .to_string()
        );
    }

    #[test]
    fn a_body_failure_never_quotes_the_body_but_keeps_the_cause() {
        let Err(cause) = serde_json::from_str::<u32>("\"sentinel-secret\"") else {
            panic!("a string is not a u32");
        };
        let failure = Failure::from(cause);
        assert!(!failure.to_string().contains("sentinel-secret"));
        assert!(failure.source().is_some());
    }
}
