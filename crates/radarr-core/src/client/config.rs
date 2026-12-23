//! Radarr's server-side configuration singletons.
//!
//! Each section is one resource read from `/api/v3/config/{section}` and
//! replaced at `/api/v3/config/{section}/{id}`, where `{id}` is the body's
//! own id. [`ServerConfig`] writes both once for any [`ConfigSection`]; the
//! sections are the marker types in this module: [`Naming`],
//! [`MediaManagement`], [`Indexer`], [`DownloadClient`], [`ImportList`],
//! [`Metadata`], [`Host`] and [`Ui`].
//!
//! # Examples
//!
//! ```no_run
//! use radarr_core::client::config::Naming;
//! use radarr_core::{RadarrClient, Result};
//!
//! async fn rename_on(client: &RadarrClient) -> Result<()> {
//!     let mut naming = client.config().get::<Naming>().await?;
//!     naming.rename_movies = Some(true);
//!     client.config().set::<Naming>(naming).await?;
//!     Ok(())
//! }
//! ```

use std::future::Future;

use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::handle::handle;
use super::{RadarrClient, host_config, require_id};
#[cfg(doc)]
use crate::Error;
use crate::{Result, models};

mod sealed {
    /// Seals [`ConfigSection`](super::ConfigSection) to this crate.
    pub trait Sealed {}

    /// Proves a section write comes from this crate.
    #[derive(Debug)]
    pub struct Token;
}

/// One of Radarr's configuration singletons, read and replaced through
/// [`ServerConfig`].
///
/// The trait is sealed: only the marker types in
/// [`client::config`](self) implement it.
pub trait ConfigSection: sealed::Sealed + Send + Sync + 'static {
    /// The section's wire resource.
    type Resource: Serialize + DeserializeOwned + Send + Sync + 'static;

    /// The section route, such as `/api/v3/config/naming`.
    const ROUTE: &'static str;

    /// Sends the `PUT` for [`ServerConfig::set`].
    #[doc(hidden)]
    fn put(
        client: &RadarrClient,
        resource: Self::Resource,
        token: sealed::Token,
    ) -> impl Future<Output = Result<Self::Resource>> + Send + '_;
}

macro_rules! config_section {
    ($($(#[$meta:meta])* $section:ident => $resource:ty, $route:literal;)+) => {$(
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $section {}

        impl sealed::Sealed for $section {}

        impl ConfigSection for $section {
            type Resource = $resource;
            const ROUTE: &'static str = $route;

            async fn put(
                client: &RadarrClient,
                resource: $resource,
                _: sealed::Token,
            ) -> Result<$resource> {
                let id = require_id(resource.id, "config resource")?;
                client
                    .route(Method::PUT, concat!($route, "/{id}"))
                    .segment(id)
                    .json(&resource)
                    .send()
                    .await
            }
        }
    )+};
}

config_section! {
    /// File and folder naming, at `/api/v3/config/naming`.
    Naming => models::NamingConfigResource, "/api/v3/config/naming";
    /// Media management, at `/api/v3/config/mediamanagement`.
    MediaManagement => models::MediaManagementConfigResource, "/api/v3/config/mediamanagement";
    /// Indexer settings, at `/api/v3/config/indexer`.
    Indexer => models::IndexerConfigResource, "/api/v3/config/indexer";
    /// Download-client settings, at `/api/v3/config/downloadclient`.
    DownloadClient => models::DownloadClientConfigResource, "/api/v3/config/downloadclient";
    /// Import-list settings, at `/api/v3/config/importlist`.
    ImportList => models::ImportListConfigResource, "/api/v3/config/importlist";
    /// Metadata settings (certification country), at `/api/v3/config/metadata`.
    Metadata => models::MetadataConfigResource, "/api/v3/config/metadata";
    /// UI settings (date and time formats, language, theme), at `/api/v3/config/ui`.
    Ui => models::UiConfigResource, "/api/v3/config/ui";
}

/// Host settings (bind address, authentication, SSL, proxy), at
/// `/api/v3/config/host`.
///
/// Reads return secrets raw; callers redact them for display. A write
/// restores masked secrets and sanitizes errors as
/// [`ServerConfig::set`] describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Host {}

impl sealed::Sealed for Host {}

impl ConfigSection for Host {
    type Resource = models::HostConfigResource;
    const ROUTE: &'static str = "/api/v3/config/host";

    async fn put(
        client: &RadarrClient,
        resource: models::HostConfigResource,
        _: sealed::Token,
    ) -> Result<models::HostConfigResource> {
        host_config::prepare(
            resource,
            || async move { client.config().get::<Self>().await },
        )
        .await?
        .send(client)
        .await
    }
}

/// Candidate naming config for [`ServerConfig::naming_examples`].
///
/// Radarr ignores format fields unless `id` is non-zero; absent or zero `id`
/// renders the saved config. Omitted fields bind to empty defaults. Start from
/// [`get::<Naming>()`](ServerConfig::get) and send the whole candidate. The
/// client never fills in `id`.
#[derive(Clone, Debug, Default)]
pub struct NamingExamplesQuery {
    /// `renameMovies` option.
    pub rename_movies: Option<bool>,
    /// `replaceIllegalCharacters` option.
    pub replace_illegal_characters: Option<bool>,
    /// `colonReplacementFormat` wire name.
    pub colon_replacement_format: Option<models::ColonReplacementFormat>,
    /// `standardMovieFormat` template.
    pub standard_movie_format: Option<String>,
    /// `movieFolderFormat` template.
    pub movie_folder_format: Option<String>,
    /// `id`: must be non-zero to preview the candidate.
    pub id: Option<i32>,
    /// `resourceName` value.
    pub resource_name: Option<String>,
}

handle! {
    /// Configuration singleton reads and writes, from
    /// [`RadarrClient::config`](super::RadarrClient::config).
    ///
    /// The section is a type, not a string or number:
    ///
    /// ```compile_fail,E0277
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.config().get::<i32>().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct ServerConfig;
}

impl ServerConfig<'_> {
    /// `GET /api/v3/config/{section}`: returns the section's current resource.
    pub async fn get<C: ConfigSection>(&self) -> Result<C::Resource> {
        self.client.route(Method::GET, C::ROUTE).send().await
    }

    /// `PUT /api/v3/config/{section}/{id}`: replaces the section with
    /// `resource`, at the body's own id, and returns Radarr's saved copy.
    ///
    /// # Host secrets
    ///
    /// For [`Host`], a secret holding [`REDACTION_MASK`](crate::REDACTION_MASK)
    /// (as [`Redacted`](crate::Redacted) output shows it) means "unchanged": when any
    /// secret is masked, the current host config is fetched once and each
    /// masked secret is replaced with the server's value before the PUT.
    /// Every other value is sent as given. Nothing is fetched when no secret
    /// is masked.
    ///
    /// A masked secret is not kept when its destination changed: proxy
    /// host/port/type/username for `proxyPassword`, OIDC authority/client id
    /// for `oidcClientSecret`, SSL cert/key path for `sslCertPassword`.
    /// Send the real secret value to use it with the new destination.
    ///
    /// Before any request, rejects `extra` keys that spell a secret or bound
    /// destination key in another letter case, or duplicate a present typed
    /// field (including explicit `null`). This applies even without a masked
    /// secret. Exact guarded keys in `extra` remain allowed when their typed
    /// fields are absent; non-guarded keys pass through unchanged.
    ///
    /// When secrets were restored and the PUT fails, each restored value in
    /// the error's text is replaced with
    /// [`REDACTION_MASK`](crate::REDACTION_MASK), so a validation body echoing
    /// it (`attemptedValue`) does not carry it unmasked. In a JSON body each
    /// string (key or value) is decoded on its own, and one holding a restored
    /// value is masked and re-encoded; every other byte is kept. Text that is
    /// not JSON is masked wherever a restored value appears raw, JSON-escaped,
    /// or escaped the way Radarr's .NET `System.Text.Json` encoder writes it.
    /// Text that was not JSON but is JSON once masked is then masked per
    /// string as a JSON body is. If a JSON string does not decode, the whole
    /// error body is withheld and replaced with a fixed message saying a
    /// string could not be decoded; if a string still holds a restored value
    /// once masked, it is replaced with one saying the response echoed a
    /// restored secret, which wins when a body hits both. An [`Error::Api`]
    /// keeps its status.
    ///
    /// The raw [`RadarrClient::request`] bypasses this restore-and-sanitize
    /// path by design.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any request when the body has
    /// no id. For [`Host`], returns [`Error::Refused`] before any request for
    /// a guarded case variant or duplicate in `extra`, or when a masked
    /// secret's destination changed (after the current-config GET, with no
    /// PUT sent), or [`Error::Deserialization`] if the body cannot be
    /// converted to JSON (or converted back after restoring secrets).
    pub async fn set<C: ConfigSection>(&self, resource: C::Resource) -> Result<C::Resource> {
        C::put(self.client, resource, sealed::Token).await
    }

    /// `GET /api/v3/config/naming/examples`: renders sample file and folder
    /// names from a candidate naming config.
    ///
    /// Radarr ignores the format fields unless `id` is non-zero; an absent or
    /// zero `id` renders the saved config. Omitted fields bind to empty
    /// defaults, so start from [`get::<Naming>()`](Self::get) and send the whole
    /// candidate. The client never fills in `id`.
    pub async fn naming_examples(
        &self,
        query: NamingExamplesQuery,
    ) -> Result<models::NamingExampleResource> {
        self.client
            .route(Method::GET, "/api/v3/config/naming/examples")
            .query_opt("renameMovies", query.rename_movies)
            .query_opt("replaceIllegalCharacters", query.replace_illegal_characters)
            .query_opt("colonReplacementFormat", query.colon_replacement_format)
            .query_opt("standardMovieFormat", query.standard_movie_format)
            .query_opt("movieFolderFormat", query.movie_folder_format)
            .query_opt("id", query.id)
            .query_opt("resourceName", query.resource_name)
            .send()
            .await
    }
}
