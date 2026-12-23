//! Masks credentials before data is shown, with one set of rules.
//!
//! [`Redacted`] is the only way to build output: it serializes a value once
//! and masks it once. [`Redacted::redact_text`] applies the same rules to one
//! string, and the client applies them to every error body. The rules mask:
//!
//! - values under a sensitive key, in any letter case, camelCase,
//!   snake case or percent-encoded (`apiKey`, `API_KEY`, `api%5Fkey`,
//!   `proxyPassword`, `Authorization`, `Cookie`, any key with an `apikey`,
//!   `apitoken`, `password`, `passkey`, `token`, `secret`, `authorization` or
//!   `cookie` part), keeping objects, arrays and `null`;
//! - the `value` of a provider field whose `privacy` is `password`, `apiKey`
//!   or a level this client does not know, as Radarr masks them itself;
//! - the userinfo of every URL, and in every URL the query values under
//!   sensitive keys and the path segment after a sensitive segment;
//! - `Authorization:` and `Cookie:` header values and `key=value` or
//!   `key: value` pairs in free text;
//! - the configured API key, anywhere ([`Secrets`]).
//!
//! Credentials Radarr declares with `normal` or `userName` privacy pass
//! through as Radarr returns them: the OAuth access and refresh tokens of the
//! Trakt, Plex, Simkl and `TMDb` user import lists and Trakt notifications, and
//! the Discord, Slack and Webhook notification URLs. Masking them would make a
//! resource shown and sent back store the mask in their place.

mod free_text;
mod json;
mod redacted;
mod secrets;
mod url;

pub(crate) use free_text::text;
pub(crate) use json::fmt_redacted;
pub use redacted::Redacted;
pub(crate) use secrets::is_masked;
pub(crate) use secrets::{
    HOST_CONFIG_SECRET_KEYS, case_variant_of, mask_restored_secrets, provider_has_masked_field,
    refuse_case_variant_provider_keys, refuse_exact_extra_provider_keys,
    refuse_masked_provider_secret_with_changed_settings,
};
pub use secrets::{REDACTION_MASK, Secrets};
