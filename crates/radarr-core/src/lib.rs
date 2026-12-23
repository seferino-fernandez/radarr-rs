#![doc = include_str!("../README.md")]
#![expect(
    clippy::missing_errors_doc,
    reason = "the transport errors every endpoint method can return are documented once in the crate docs' \"Errors and cancellation\" section; a method documents only its own errors"
)]

pub mod client;
pub mod config;
#[cfg(feature = "config")]
pub mod env;
pub mod error;
pub mod models;
pub mod prelude;
pub mod providers;
mod redact;
#[cfg(any(test, feature = "test-util"))]
pub mod testing;

pub use client::{BaseUrl, RadarrClient, RadarrClientBuilder, Request};
pub use config::Config;
#[cfg(feature = "config")]
pub use config::ConfigOverrides;
pub use error::{ApiError, ConfigError, Error, Result};
pub use redact::{REDACTION_MASK, Redacted, Secrets};
pub use reqwest::Method;
pub use secrecy::{ExposeSecret, SecretString};
