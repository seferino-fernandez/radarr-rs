//! [`AppTools`]: the rmcp tool handler. Owns the API client and the per-tool
//! entry table every call is checked against, built once per handler.

use std::ops::Deref;
use std::sync::Arc;

use radarr_core::RadarrClient;

use super::catalog::Catalog;
use super::confirm::Confirmations;
use crate::config::{ConfirmDestructive, McpConfig};

/// MCP tool handler for the Radarr API.
///
/// A cheap handle: cloning it bumps one reference count, so every clone shares
/// the client, the tool table and the spent confirmations.
#[derive(Clone)]
pub(crate) struct AppTools(Arc<Inner>);

/// The state every [`AppTools`] handle shares.
pub(crate) struct Inner {
    pub(super) client: RadarrClient,
    /// The entry table and the advertised tool lists.
    pub(super) catalog: Catalog,
    /// Seals confirmation requests and remembers the spent ones.
    pub(super) confirmations: Confirmations,
    pub(super) settings: Settings,
}

/// The MCP settings a handler applies to every call.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Settings {
    /// Maximum serialized size (bytes) of a whole tool result. A larger result
    /// is replaced with a `response_too_large` tool error, and a larger error is
    /// cut to fit.
    pub(crate) max_response_bytes: usize,
    /// When destructive tools ask the client for confirmation.
    pub(crate) confirm_destructive: ConfirmDestructive,
    /// Whether only explicitly read-only tools are exposed and callable.
    pub(crate) read_only: bool,
}

impl From<&McpConfig> for Settings {
    fn from(mcp: &McpConfig) -> Self {
        Self {
            max_response_bytes: mcp.max_response_bytes,
            confirm_destructive: mcp.confirm_destructive,
            read_only: mcp.read_only,
        }
    }
}

impl AppTools {
    /// Builds a handler around an already-constructed client with the MCP
    /// settings `mcp`, closing every tool schema once.
    pub(crate) fn new(client: RadarrClient, mcp: &McpConfig) -> Self {
        Self::with_settings(client, Settings::from(mcp))
    }

    /// Builds a handler applying `settings` to every call.
    pub(super) fn with_settings(client: RadarrClient, settings: Settings) -> Self {
        Self(Arc::new(Inner {
            client,
            catalog: Catalog::new(),
            confirmations: Confirmations::new(),
            settings,
        }))
    }
}

impl Deref for AppTools {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}
