//! Movies in the library: listing, lookup, writes, bulk editing and the
//! per-movie reads (renames, alternative titles, extra files, credits).

use std::fmt;
use std::ops::Range;

use reqwest::Method;
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, SeqAccess, Visitor};

use super::handle::{bool_flag, handle};
use super::transport::Request;
#[cfg(doc)]
use crate::Error;
use crate::{Result, models};

handle! {
    /// Movie operations, from [`RadarrClient::movies`](super::RadarrClient::movies).
    ///
    /// A movie id is a [`MovieId`](models::MovieId), not a raw integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.movies().get(7).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Movies;
}

/// Filters for [`Movies::list`] and [`Movies::list_range`].
#[derive(Clone, Debug, Default)]
pub struct MovieListQuery {
    /// `tmdbId` filter.
    pub tmdb_id: Option<models::TmdbId>,
    /// `excludeLocalCovers` option.
    pub exclude_local_covers: Option<bool>,
    /// `languageId` filter.
    pub language_id: Option<i32>,
}

/// Part of the library, from [`Movies::list_range`].
#[derive(Clone, Debug, PartialEq)]
pub struct MovieRange {
    /// The movies at the requested positions.
    pub records: Vec<models::MovieResource>,
    /// How many movies match the query in all.
    pub total_records: usize,
}

/// Decodes the movies at these positions of a JSON array and only counts the
/// others.
struct RangeSeed(Range<usize>);

impl<'de> DeserializeSeed<'de> for RangeSeed {
    type Value = MovieRange;

    fn deserialize<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<MovieRange, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for RangeSeed {
    type Value = MovieRange;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list of movies")
    }

    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut movies: A,
    ) -> std::result::Result<MovieRange, A::Error> {
        let mut records = Vec::new();
        let mut total_records = 0_usize;
        loop {
            if self.0.contains(&total_records) {
                let Some(movie) = movies.next_element()? else {
                    break;
                };
                records.push(movie);
            } else if movies.next_element::<IgnoredAny>()?.is_none() {
                break;
            }
            total_records = total_records.saturating_add(1);
        }
        Ok(MovieRange {
            records,
            total_records,
        })
    }
}

/// Selects the movie whose alternative titles or credits are read.
///
/// A scope with neither id is sent as given, and Radarr answers with the
/// alternative titles or credits of every movie. A
/// [`MovieId`](models::MovieId) converts into a scope naming only that movie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MovieScope {
    /// `movieId`: the library movie.
    pub movie_id: Option<models::MovieId>,
    /// `movieMetadataId`: the movie's metadata row.
    pub movie_metadata_id: Option<i32>,
}

impl From<models::MovieId> for MovieScope {
    fn from(movie_id: models::MovieId) -> Self {
        Self {
            movie_id: Some(movie_id),
            movie_metadata_id: None,
        }
    }
}

/// Whether deleting a movie also deletes its files from disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteFiles {
    /// Keeps the movie's files on disk.
    Keep,
    /// Deletes the movie's folder and files.
    Delete,
}

/// Whether deleting a movie adds it to the import-list exclusions, so a
/// list does not add it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddImportExclusion {
    /// Leaves the exclusions unchanged.
    No,
    /// Excludes the movie from import lists.
    Yes,
}

/// Whether updating a movie moves its files when its path changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveFiles {
    /// Points the movie at the new path without moving anything.
    No,
    /// Moves the movie's files to the new path.
    Yes,
}

bool_flag!(
    DeleteFiles { Keep, Delete },
    AddImportExclusion { No, Yes },
    MoveFiles { No, Yes },
);

impl Movies<'_> {
    /// `GET /api/v3/movie`: lists the movies in the library that match `query`.
    pub async fn list(&self, query: MovieListQuery) -> Result<Vec<models::MovieResource>> {
        self.list_request(&query).send().await
    }

    /// `GET /api/v3/movie`: lists the movies at the 0-based positions in
    /// `range` among those that match `query`, and counts all of them.
    ///
    /// Radarr has no paging for movies, so the response still holds every
    /// match. A movie outside `range` is skipped without being decoded, which
    /// makes reading one page of a large library much cheaper than
    /// [`list`](Self::list).
    pub async fn list_range(
        &self,
        query: MovieListQuery,
        range: Range<usize>,
    ) -> Result<MovieRange> {
        self.list_request(&query).send_seed(RangeSeed(range)).await
    }

    /// The request [`list`](Self::list) and [`list_range`](Self::list_range)
    /// send.
    fn list_request(&self, query: &MovieListQuery) -> Request<'_> {
        self.client
            .route(Method::GET, "/api/v3/movie")
            .query_opt("tmdbId", query.tmdb_id)
            .query_opt("excludeLocalCovers", query.exclude_local_covers)
            .query_opt("languageId", query.language_id)
    }

    /// `GET /api/v3/movie/{id}`: returns one movie.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn get(&self, id: models::MovieId) -> Result<models::MovieResource> {
        self.client
            .route(Method::GET, "/api/v3/movie/{id}")
            .segment(id)
            .not_found("Movie", id)
            .send()
            .await
    }

    /// `GET /api/v3/movie/lookup?term=`: searches TMDB for movies to add.
    pub async fn lookup(&self, term: &str) -> Result<Vec<models::MovieResource>> {
        self.client
            .route(Method::GET, "/api/v3/movie/lookup")
            .query("term", term)
            .send()
            .await
    }

    /// `GET /api/v3/movie/lookup/tmdb?tmdbId=`: returns the movie TMDB knows by
    /// `tmdb_id`, shaped for adding to the library.
    pub async fn lookup_tmdb(&self, tmdb_id: models::TmdbId) -> Result<models::MovieResource> {
        self.client
            .route(Method::GET, "/api/v3/movie/lookup/tmdb")
            .query("tmdbId", tmdb_id)
            .send()
            .await
    }

    /// `POST /api/v3/movie`: adds a movie to the library.
    pub async fn create(&self, movie: models::MovieResource) -> Result<models::MovieResource> {
        self.client
            .route(Method::POST, "/api/v3/movie")
            .json(&movie)
            .send()
            .await
    }

    /// `PUT /api/v3/movie/{id}?moveFiles=`: updates a movie, such as to toggle
    /// monitoring.
    ///
    /// The body's own id is set to `id` before sending.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn update(
        &self,
        id: models::MovieId,
        mut movie: models::MovieResource,
        move_files: MoveFiles,
    ) -> Result<models::MovieResource> {
        movie.id = Some(id);
        self.client
            .route(Method::PUT, "/api/v3/movie/{id}")
            .segment(id)
            .not_found("Movie", id)
            .query("moveFiles", bool::from(move_files))
            .json(&movie)
            .send()
            .await
    }

    /// `DELETE /api/v3/movie/{id}?deleteFiles=&addImportExclusion=`: removes
    /// a movie from the library.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn delete(
        &self,
        id: models::MovieId,
        delete_files: DeleteFiles,
        add_import_exclusion: AddImportExclusion,
    ) -> Result<()> {
        self.client
            .route(Method::DELETE, "/api/v3/movie/{id}")
            .segment(id)
            .not_found("Movie", id)
            .query("deleteFiles", bool::from(delete_files))
            .query("addImportExclusion", bool::from(add_import_exclusion))
            .send_empty()
            .await
    }

    /// `PUT /api/v3/movie/editor`: edits many movies at once (monitor,
    /// quality profile, root folder, tags, move files).
    ///
    /// The caller supplies a fully-built
    /// [`MovieEditorResource`](models::MovieEditorResource). Radarr
    /// returns the updated movies.
    pub async fn bulk_edit(
        &self,
        editor: models::MovieEditorResource,
    ) -> Result<Vec<models::MovieResource>> {
        self.client
            .route(Method::PUT, "/api/v3/movie/editor")
            .json(&editor)
            .send()
            .await
    }

    /// `DELETE /api/v3/movie/editor`: deletes many movies at once.
    pub async fn bulk_delete(
        &self,
        movie_ids: Vec<models::MovieId>,
        delete_files: DeleteFiles,
        add_import_exclusion: AddImportExclusion,
    ) -> Result<()> {
        let editor = models::MovieEditorResource {
            movie_ids: Some(movie_ids),
            delete_files: Some(delete_files.into()),
            add_import_exclusion: Some(add_import_exclusion.into()),
            ..models::MovieEditorResource::default()
        };
        self.client
            .route(Method::DELETE, "/api/v3/movie/editor")
            .json(&editor)
            .send_empty()
            .await
    }

    /// `GET /api/v3/rename?movieId=...`: previews the file renames Radarr
    /// would apply to the given movies.
    ///
    /// [`Commands::rename_movie`](super::Commands::rename_movie) applies them
    /// to one movie.
    pub async fn rename_preview(
        &self,
        movie_ids: &[models::MovieId],
    ) -> Result<Vec<models::RenameMovieResource>> {
        self.client
            .route(Method::GET, "/api/v3/rename")
            .query_each("movieId", movie_ids)
            .send()
            .await
    }

    /// `GET /api/v3/alttitle`: lists the alternative titles of one movie,
    /// or of every movie when the scope names none.
    pub async fn alternative_titles(
        &self,
        movie: impl Into<MovieScope>,
    ) -> Result<Vec<models::AlternativeTitleResource>> {
        let scope = movie.into();
        self.client
            .route(Method::GET, "/api/v3/alttitle")
            .query_opt("movieId", scope.movie_id)
            .query_opt("movieMetadataId", scope.movie_metadata_id)
            .send()
            .await
    }

    /// `GET /api/v3/extrafile?movieId=...`: lists the extra files, such as
    /// subtitles, of one movie.
    pub async fn extra_files(
        &self,
        movie_id: models::MovieId,
    ) -> Result<Vec<models::ExtraFileResource>> {
        self.client
            .route(Method::GET, "/api/v3/extrafile")
            .query("movieId", movie_id)
            .send()
            .await
    }

    /// `GET /api/v3/credit`: lists the cast and crew of one movie, or of
    /// every movie when the scope names none.
    pub async fn credits(
        &self,
        movie: impl Into<MovieScope>,
    ) -> Result<Vec<models::CreditResource>> {
        let scope = movie.into();
        self.client
            .route(Method::GET, "/api/v3/credit")
            .query_opt("movieId", scope.movie_id)
            .query_opt("movieMetadataId", scope.movie_metadata_id)
            .send()
            .await
    }

    /// `POST /api/v3/movie/import`: imports existing movie files in bulk and
    /// returns the movies the server imported.
    pub async fn import(
        &self,
        movies: Vec<models::MovieResource>,
    ) -> Result<Vec<models::MovieResource>> {
        self.client
            .route(Method::POST, "/api/v3/movie/import")
            .json(&movies)
            .send()
            .await
    }
}
