//! Provider test results, the wire shapes they are decoded from, and the
//! test requests behind [`crate::providers::Providers`].

use std::collections::HashMap;
use std::hash::Hash;

use reqwest::Method;

use super::RadarrClient;
use super::error_body::{body_error, reply_error};
use crate::Result;
use crate::models::UnknownFields;

/// Describes one provider field that failed server-side validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderValidationFailure {
    /// The provider field that failed validation.
    pub property_name: String,
    /// Human-readable reason the field failed.
    pub error_message: String,
    /// The failure's severity as Radarr sent it (`error`, `warning` or
    /// `info`); empty when the server omits it or sends null.
    pub severity: String,
    /// Whether Radarr flagged the failure as a warning.
    ///
    /// Read from the top-level `isWarning`, else from `customState.isWarning`.
    /// Warnings raised with `AsWarning()` usually arrive only in `customState`,
    /// with `severity` left at `error`.
    pub is_warning: bool,
    /// Every other field Radarr sent, such as `infoLink`,
    /// `detailedDescription`, `attemptedValue` or `customState`.
    pub extra: UnknownFields,
}

/// Reports whether one provider configuration passed server-side validation.
///
/// `validation_failures` is empty when the provider validates cleanly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderTestResult {
    /// Whether the provider configuration is valid.
    pub is_valid: bool,
    /// Validation failures (empty when `is_valid` is `true`).
    pub validation_failures: Vec<ProviderValidationFailure>,
}

/// Reports one provider's result within a test-all operation.
///
/// Radarr sends no provider name in `testall` responses; the client fills
/// `name` from the matching provider list, leaving it empty for unknown ids and
/// when that list cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderTestAllResult<I> {
    /// The provider's id.
    pub id: I,
    /// The provider's name.
    pub name: String,
    /// Whether the provider configuration is valid.
    pub is_valid: bool,
    /// Validation failures (empty when `is_valid` is `true`).
    pub validation_failures: Vec<ProviderValidationFailure>,
    /// Every other field Radarr sent.
    pub extra: UnknownFields,
}

/// Wire shape of a single validation failure entry.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireValidationFailure {
    #[serde(default)]
    property_name: String,
    #[serde(default)]
    error_message: String,
    #[serde(default)]
    severity: Option<String>,
    #[serde(default)]
    is_warning: Option<bool>,
    #[serde(flatten)]
    extra: UnknownFields,
}

/// Wire shape of one entry in a `testall` response array.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireTestAllResult {
    // `id` and `isValid` are required so a 400 carrying some other array (such
    // as bare validation failures) is not mistaken for a results array.
    id: i32,
    #[serde(default)]
    name: Option<String>,
    is_valid: bool,
    /// Radarr may send `null` here; it parses as no failures.
    #[serde(default)]
    validation_failures: Option<Vec<WireValidationFailure>>,
    #[serde(flatten)]
    extra: UnknownFields,
}

impl From<WireValidationFailure> for ProviderValidationFailure {
    fn from(wire: WireValidationFailure) -> Self {
        Self {
            property_name: wire.property_name,
            error_message: wire.error_message,
            severity: wire.severity.unwrap_or_default(),
            is_warning: wire.is_warning.unwrap_or_else(|| {
                wire.extra
                    .get("customState")
                    .and_then(|state| state.get("isWarning"))
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or_default()
            }),
            extra: wire.extra,
        }
    }
}

/// `POST /api/v3/{kind}/test`: tests one provider's configuration.
///
/// `route` is the provider kind's test route, such as `/api/v3/indexer/test`.
/// A 200 (empty body) means valid; a 400 whose body is a JSON array of
/// validation failures is reported as `is_valid: false` (a successful test
/// whose subject failed validation), not as an error. Any other 400 body is
/// [`Error::Api`](crate::Error::Api).
pub(crate) async fn test(
    client: &RadarrClient,
    route: &'static str,
    resource: &impl serde::Serialize,
) -> Result<ProviderTestResult> {
    let request = client.route(Method::POST, route).json(resource);
    let response = request.send_unchecked().await?;
    let status = response.status();
    if status.is_success() {
        return Ok(ProviderTestResult {
            is_valid: true,
            validation_failures: Vec::new(),
        });
    }
    if status != reqwest::StatusCode::BAD_REQUEST {
        return Err(reply_error(response).await);
    }
    let body = response.bytes().await?;
    let Ok(wire) = serde_json::from_slice::<Vec<WireValidationFailure>>(&body) else {
        return Err(body_error(status, &body));
    };
    Ok(ProviderTestResult {
        is_valid: false,
        validation_failures: wire.into_iter().map(Into::into).collect(),
    })
}

/// `POST /api/v3/{kind}/testall`: tests every configured provider of a kind.
///
/// Parses the per-provider results array. Radarr answers 400 with the same
/// array when any provider fails, so a 400 whose body is a results array is
/// `Ok`; any other 400 body is [`Error::Api`](crate::Error::Api). A name Radarr
/// does not send is left blank for the caller to back-fill.
pub(crate) async fn test_all<I>(
    client: &RadarrClient,
    route: &'static str,
) -> Result<Vec<ProviderTestAllResult<I>>>
where
    I: TryFrom<i32, Error = crate::Error>,
{
    let request = client.route(Method::POST, route);
    let response = request.send_unchecked().await?;
    let status = response.status();
    if !status.is_success() && status != reqwest::StatusCode::BAD_REQUEST {
        return Err(reply_error(response).await);
    }
    let body = response.bytes().await?;
    let wire: Vec<WireTestAllResult> = if status.is_success() {
        super::transport::decode(&body, route)?
    } else if let Ok(wire) = serde_json::from_slice(&body) {
        wire
    } else {
        return Err(body_error(status, &body));
    };
    wire.into_iter()
        .map(|w| {
            Ok(ProviderTestAllResult {
                id: I::try_from(w.id)?,
                name: w.name.unwrap_or_default(),
                is_valid: w.is_valid,
                validation_failures: w
                    .validation_failures
                    .unwrap_or_default()
                    .into_iter()
                    .map(Into::into)
                    .collect(),
                extra: w.extra,
            })
        })
        .collect()
}

/// Fills blank `name`s in `results` from a `id -> name` map; non-blank names and
/// unknown ids are left untouched.
pub(crate) fn fill_names<I: Eq + Hash>(
    results: &mut [ProviderTestAllResult<I>],
    names: &HashMap<I, String>,
) {
    for r in results.iter_mut().filter(|r| r.name.is_empty()) {
        if let Some(name) = names.get(&r.id) {
            r.name.clone_from(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ProviderTestAllResult, fill_names};
    use crate::models::UnknownFields;
    use std::collections::HashMap;

    fn result(id: u8, name: &str) -> ProviderTestAllResult<u8> {
        ProviderTestAllResult {
            id,
            name: name.to_string(),
            is_valid: true,
            validation_failures: Vec::new(),
            extra: UnknownFields::default(),
        }
    }

    #[test]
    fn fills_blank_names_by_id() {
        let mut results = vec![result(1, ""), result(2, "Already Named"), result(9, "")];
        let names = HashMap::from([(1, "DrunkenSlug".to_string()), (2, "Other".to_string())]);
        fill_names(&mut results, &names);
        assert_eq!(results[0].name, "DrunkenSlug"); // blank filled
        assert_eq!(results[1].name, "Already Named"); // non-blank untouched
        assert_eq!(results[2].name, ""); // unknown id stays blank
    }
}
