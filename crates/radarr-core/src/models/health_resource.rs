//! A system health check result, as returned by the health endpoint.

use crate::models;
use serde::{Deserialize, Serialize};

/// One health check result for the running Radarr instance.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResource {
    /// Radarr's database id for this health check result.
    pub id: Option<i32>,
    /// The name of the health check that produced this result.
    pub source: Option<String>,
    /// The severity of the issue found.
    pub r#type: Option<models::HealthCheckResult>,
    /// A human-readable description of the issue.
    pub message: Option<String>,
    /// A link to the wiki page explaining this health check.
    pub wiki_url: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
