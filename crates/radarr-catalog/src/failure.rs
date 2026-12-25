//! Why arguments could not become an operation's parameters.

/// Why arguments could not become an operation's parameters.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// The client refused the input.
    #[error(transparent)]
    Core(#[from] radarr_core::Error),
    /// A JSON body did not decode into the typed value the operation sends.
    ///
    /// The message never quotes the body: the serde error, which may, is only
    /// reachable through [`source`](std::error::Error::source).
    #[error("the JSON body does not have the expected shape")]
    Serialize {
        /// The argument or body that holds the JSON.
        field: &'static str,
        /// What serde could not decode; it may quote the body.
        source: serde_json::Error,
    },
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
        let failure = Failure::Serialize {
            field: "body",
            source: cause,
        };
        assert!(!failure.to_string().contains("sentinel-secret"));
        assert!(failure.source().is_some());
    }
}
