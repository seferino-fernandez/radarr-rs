//! Wanted movies: missing files and unmet quality cutoffs.

use reqwest::Method;

use super::handle::handle;
use super::{Paging, paged};
use crate::{Received, Result, models};

handle! {
    /// Wanted-movie reads, from
    /// [`RadarrClient::wanted`](super::RadarrClient::wanted).
    ///
    /// The filter is a [`WantedQuery`], not a bare flag:
    ///
    /// ```compile_fail,E0308
    /// # use radarr_core::client::Paging;
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.wanted().missing(Paging::default(), Some(true)).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Wanted;
}

/// Filters for [`Wanted::missing`] and [`Wanted::cutoff`].
#[derive(Clone, Copy, Debug, Default)]
pub struct WantedQuery {
    /// Only monitored (`true`) or unmonitored (`false`) movies; with `None`,
    /// Radarr lists only monitored ones.
    pub monitored: Option<bool>,
}

impl Wanted<'_> {
    /// `GET /api/v3/wanted/missing`: returns one page of movies without a
    /// file.
    pub async fn missing(
        &self,
        paging: Paging,
        query: WantedQuery,
    ) -> Result<Received<models::Page<models::MovieResource>>> {
        paged(
            self.client.route(Method::GET, "/api/v3/wanted/missing"),
            paging,
        )
        .query_opt("monitored", query.monitored)
        .receive()
        .await
    }

    /// `GET /api/v3/wanted/cutoff`: returns one page of movies whose quality
    /// cutoff is unmet.
    pub async fn cutoff(
        &self,
        paging: Paging,
        query: WantedQuery,
    ) -> Result<Received<models::Page<models::MovieResource>>> {
        paged(
            self.client.route(Method::GET, "/api/v3/wanted/cutoff"),
            paging,
        )
        .query_opt("monitored", query.monitored)
        .receive()
        .await
    }
}
