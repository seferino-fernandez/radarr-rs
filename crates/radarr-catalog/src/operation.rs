//! The operation trait every catalogue entry implements, and the refusals and
//! the JSON conversion operations share.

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

    /// Refuses parameters [`Operation::call`] refuses without sending a
    /// request, so an adapter finds out before it asks for confirmation.
    ///
    /// A destructive operation refuses here all that its `call` would; one
    /// nobody confirms may leave a refusal to its `call`.
    ///
    /// # Errors
    ///
    /// Returns [`radarr_core::Error::InvalidInput`] naming the field.
    fn check(_params: &Self::Params) -> radarr_core::Result<()> {
        Ok(())
    }

    /// Says what a destructive operation is about to do with `params`,
    /// naming its target and every effect they ask for, such as `Delete movie
    /// 7 and its files`. [`question`](fn@crate::question) asks a person to
    /// confirm it. `None` for an operation whose title says it all.
    fn target(_params: &Self::Params) -> Option<String> {
        None
    }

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

/// Refuses an empty list of `ids`, given in the argument `field`, with "name at
/// least one `target`".
pub(crate) fn needs_ids<I>(
    field: &'static str,
    ids: &[I],
    target: &str,
) -> radarr_core::Result<()> {
    if ids.is_empty() {
        return Err(refused(field, format!("name at least one {target}")));
    }
    Ok(())
}

/// Refuses a bulk edit unless it is `given` a setting to change.
pub(crate) fn needs_change(given: bool) -> radarr_core::Result<()> {
    if given {
        Ok(())
    } else {
        Err(refused("settings", "name at least one setting to change"))
    }
}

/// Refuses `tags` given without `apply_tags`, and the reverse.
pub(crate) fn needs_tag_pair(tags: bool, apply_tags: bool) -> radarr_core::Result<()> {
    if tags == apply_tags {
        Ok(())
    } else {
        Err(refused("tags", "give tags and apply_tags together"))
    }
}

/// The error for an input `field` that is refused because of `message`.
pub(crate) fn refused(field: &'static str, message: impl Into<String>) -> radarr_core::Error {
    radarr_core::Error::InvalidInput {
        field,
        message: message.into(),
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
