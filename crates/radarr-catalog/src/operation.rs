//! The operation trait every catalogue entry implements.

use std::future::Future;

use radarr_core::RadarrClient;
use serde::Serialize;
use serde_json::Value;

use crate::{Failure, Spec};

/// One Radarr operation, described once for both adapters.
pub trait Operation: Sized + 'static {
    /// The typed input [`Operation::call`] takes.
    type Params: Send;
    /// The result.
    type Output: Serialize + Send;
    /// Names, help, policy and default view.
    const SPEC: Spec;

    /// Runs the operation against Radarr.
    ///
    /// # Errors
    ///
    /// Returns the [`radarr_core::Error`] the client call fails with.
    fn call(
        client: &RadarrClient,
        params: Self::Params,
    ) -> impl Future<Output = radarr_core::Result<Self::Output>> + Send;

    /// Runs the operation and returns its result as JSON.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Core`] when the call fails or its result cannot be
    /// serialized.
    fn handle(
        client: &RadarrClient,
        params: Self::Params,
    ) -> impl Future<Output = Result<Value, Failure>> + Send {
        async move {
            let output = Self::call(client, params).await?;
            to_json(&output)
        }
    }
}

/// Serializes an operation's `output`.
///
/// # Errors
///
/// Returns [`Failure::Core`] when it cannot be represented as JSON, such as
/// a map with non-string keys.
pub(crate) fn to_json<T: Serialize>(output: &T) -> Result<Value, Failure> {
    serde_json::to_value(output).map_err(|error| {
        Failure::Core(radarr_core::Error::InvalidInput {
            field: "output",
            message: error.to_string(),
        })
    })
}
