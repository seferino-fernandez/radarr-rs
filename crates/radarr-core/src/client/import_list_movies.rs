//! Movies discovered from the configured import lists.

use reqwest::Method;

use super::handle::handle;
use crate::{Received, Result, models};

handle! {
    /// Import-list discovery, from
    /// [`RadarrClient::import_list_movies`](super::RadarrClient::import_list_movies).
    ///
    /// Discovery is selected by category, not by a raw id:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.import_list_movies().list(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct ImportListMovies;
}

/// Selects import-list discovery categories for [`ImportListMovies::list`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ImportListMoviesQuery {
    /// Includes recommendation-sourced suggestions.
    pub recommendations: bool,
    /// Includes trending-list suggestions.
    pub trending: bool,
    /// Includes popular-list suggestions.
    pub popular: bool,
}

impl ImportListMovies<'_> {
    /// `GET /api/v3/importlist/movie`: lists movies discovered from the configured
    /// import lists.
    pub async fn list(
        &self,
        query: ImportListMoviesQuery,
    ) -> Result<Vec<Received<models::ImportListMoviesResource>>> {
        self.client
            .route(Method::GET, "/api/v3/importlist/movie")
            .query("includeRecommendations", query.recommendations)
            .query("includeTrending", query.trending)
            .query("includePopular", query.popular)
            .receive_list()
            .await
    }

    /// `POST /api/v3/importlist/movie`: adds movies discovered from import
    /// lists.
    ///
    /// Radarr returns the movies it added.
    pub async fn create(
        &self,
        movies: Vec<models::MovieResource>,
    ) -> Result<Vec<Received<models::MovieResource>>> {
        self.client
            .route(Method::POST, "/api/v3/importlist/movie")
            .json(&movies)
            .receive_list()
            .await
    }
}
