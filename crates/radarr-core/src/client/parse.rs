//! Release-title parsing.

use reqwest::Method;

use super::handle::handle;
use crate::{Error, Received, Result, models};

handle! {
    /// Release-title parsing, from
    /// [`RadarrClient::parse`](super::RadarrClient::parse).
    ///
    /// A title is text, not an id:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.parse().title(7).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Parse;
}

impl Parse<'_> {
    /// `GET /api/v3/parse?title=`: parses a release title into the movie,
    /// quality, languages and custom-format score Radarr would assign it.
    ///
    /// Read-only: nothing is grabbed or changed on the server.
    ///
    /// A title Radarr cannot parse, or one that matches no library movie, is
    /// not an error: the result then carries only `title` (and
    /// `parsed_movie_info` when parsing succeeded, with no `movie`).
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`], without sending a request, when
    /// `title` is empty or whitespace-only (Radarr answers such a request with
    /// an empty body).
    pub async fn title(&self, title: &str) -> Result<Received<models::ParseResource>> {
        if title.trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "title",
                message: "release title is blank; cannot parse it".to_owned(),
            });
        }
        self.client
            .route(Method::GET, "/api/v3/parse")
            .query("title", title)
            .receive()
            .await
    }
}
