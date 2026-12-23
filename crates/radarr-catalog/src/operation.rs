//! The operation trait every catalogue entry implements.

use std::future::Future;

use radarr_core::{RadarrClient, Redacted};
use serde::Serialize;

use crate::{Failure, Spec};

/// One Radarr operation, described once for both adapters.
pub trait Operation: Sized + 'static {
    /// The typed input [`Operation::call`] takes.
    type Params: Send;
    /// The result, before redaction.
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

    /// Runs the operation and redacts its result once, against the client's
    /// API key and the key and text rules.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Core`] when the call fails or its result cannot be
    /// serialized for redaction.
    fn handle(
        client: &RadarrClient,
        params: Self::Params,
    ) -> impl Future<Output = Result<Redacted<Self::Output>, Failure>> + Send {
        async move {
            let output = Self::call(client, params).await?;
            Ok(Redacted::new(&output, client.secrets())?)
        }
    }
}
