//! Paging options shared by the paged reads.

use crate::models;

/// Configures pagination and sorting for paged activity endpoints.
///
/// All fields are optional; the corresponding endpoint default applies when a
/// field is `None`.
///
/// # Examples
///
/// ```
/// use radarr_core::client::Paging;
///
/// let paging = Paging {
///     page: Some(2),
///     page_size: Some(50),
///     ..Paging::default()
/// };
/// assert_eq!(paging.page, Some(2));
/// assert_eq!(paging.page_size, Some(50));
/// ```
#[derive(Debug, Clone, Default)]
pub struct Paging {
    /// 1-based page number.
    pub page: Option<u32>,
    /// Records per page.
    pub page_size: Option<u32>,
    /// Sort key (endpoint-specific; endpoint default when `None`).
    pub sort_key: Option<String>,
    /// Sort direction.
    pub sort_direction: Option<models::SortDirection>,
}
