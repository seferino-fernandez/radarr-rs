//! The operation trait every catalogue entry implements.

use std::future::Future;

use radarr_core::RadarrClient;
use serde::Serialize;
use serde_json::Value;

use crate::Spec;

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
    /// Returns the error of [`Operation::call`], or
    /// [`radarr_core::Error::Deserialization`] naming the operation when its
    /// result cannot be represented as JSON.
    fn handle(
        client: &RadarrClient,
        params: Self::Params,
    ) -> impl Future<Output = radarr_core::Result<Value>> + Send {
        async move {
            let output = Self::call(client, params).await?;
            to_json(Self::SPEC.name, &output)
        }
    }
}

/// Serializes the `output` of the operation called `name`.
///
/// # Errors
///
/// Returns [`radarr_core::Error::Deserialization`] when it cannot be
/// represented as JSON, such as a map with non-string keys.
pub(crate) fn to_json<T: Serialize>(name: &'static str, output: &T) -> radarr_core::Result<Value> {
    serde_json::to_value(output).map_err(|error| radarr_core::Error::Deserialization {
        endpoint: name,
        source: error.into(),
    })
}
