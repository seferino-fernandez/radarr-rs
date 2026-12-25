//! Radarr's background commands: queuing, reading back and cancelling them.

use reqwest::Method;

use super::handle::handle;
use crate::{Error, Received, Result, models};

handle! {
    /// Background command operations, from
    /// [`RadarrClient::commands`](super::RadarrClient::commands).
    ///
    /// Every trigger returns the queued command at once; the work runs on
    /// the server, so poll [`get`](Commands::get) for its outcome.
    ///
    /// A command id is a [`CommandId`](models::CommandId), not a raw integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.commands().get(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Commands;
}

impl Commands<'_> {
    /// Queues a command from a hand-built JSON body (`POST /api/v3/command`).
    ///
    /// The `CommandResource` model cannot carry per-command fields (`movieIds`, `movieId`), so the
    /// triggers send JSON.
    async fn post(&self, body: serde_json::Value) -> Result<Received<models::CommandResource>> {
        self.client
            .route(Method::POST, "/api/v3/command")
            .json(&body)
            .receive()
            .await
    }
}

impl Commands<'_> {
    /// `GET /api/v3/command`: lists active and recently completed commands.
    pub async fn list(&self) -> Result<Vec<Received<models::CommandResource>>> {
        self.client
            .route(Method::GET, "/api/v3/command")
            .receive_list()
            .await
    }

    /// `GET /api/v3/command/{id}`: returns one command; poll its `status` and
    /// `result`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn get(&self, id: models::CommandId) -> Result<Received<models::CommandResource>> {
        self.client
            .route(Method::GET, "/api/v3/command/{id}")
            .segment(id)
            .not_found("Command", id)
            .receive()
            .await
    }

    /// `DELETE /api/v3/command/{id}`: cancels a queued command.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`, and
    /// [`Error::Api`] with status 409 once the command has started.
    pub async fn cancel(&self, id: models::CommandId) -> Result<()> {
        self.client
            .route(Method::DELETE, "/api/v3/command/{id}")
            .segment(id)
            .not_found("Command", id)
            .send_empty()
            .await
    }

    /// `POST /api/v3/command`: searches for the given movies (`MoviesSearch`).
    pub async fn movies_search(
        &self,
        movie_ids: Vec<models::MovieId>,
    ) -> Result<Received<models::CommandResource>> {
        self.post(serde_json::json!({ "name": "MoviesSearch", "movieIds": movie_ids }))
            .await
    }

    /// `POST /api/v3/command`: searches for every missing monitored movie.
    pub async fn missing_search(&self) -> Result<Received<models::CommandResource>> {
        self.post(serde_json::json!({ "name": "MissingMoviesSearch" }))
            .await
    }

    /// `POST /api/v3/command`: searches for every cutoff-unmet monitored movie.
    pub async fn cutoff_search(&self) -> Result<Received<models::CommandResource>> {
        self.post(serde_json::json!({ "name": "CutoffUnmetMoviesSearch" }))
            .await
    }

    /// `POST /api/v3/command`: refreshes metadata for one movie, or every
    /// movie when `movie_id` is `None`.
    pub async fn refresh_movie(
        &self,
        movie_id: Option<models::MovieId>,
    ) -> Result<Received<models::CommandResource>> {
        let body = match movie_id {
            Some(id) => serde_json::json!({ "name": "RefreshMovie", "movieIds": [id] }),
            None => serde_json::json!({ "name": "RefreshMovie" }),
        };
        self.post(body).await
    }

    /// `POST /api/v3/command`: rescans files on disk for one movie, or every
    /// movie when `movie_id` is `None`.
    ///
    /// Radarr reads a singular `movieId` here, unlike the `movieIds` array
    /// of search, refresh and rename.
    pub async fn rescan_movie(
        &self,
        movie_id: Option<models::MovieId>,
    ) -> Result<Received<models::CommandResource>> {
        let body = match movie_id {
            Some(id) => serde_json::json!({ "name": "RescanMovie", "movieId": id }),
            None => serde_json::json!({ "name": "RescanMovie" }),
        };
        self.post(body).await
    }

    /// `POST /api/v3/command`: renames the files of one movie (`RenameMovie`).
    pub async fn rename_movie(
        &self,
        movie_id: models::MovieId,
    ) -> Result<Received<models::CommandResource>> {
        self.post(serde_json::json!({ "name": "RenameMovie", "movieIds": [movie_id] }))
            .await
    }

    /// `POST /api/v3/command`: runs an RSS sync across every indexer.
    pub async fn rss_sync(&self) -> Result<Received<models::CommandResource>> {
        self.post(serde_json::json!({ "name": "RssSync" })).await
    }

    /// `POST /api/v3/command`: queues any Radarr command by `name`, with
    /// optional per-command fields.
    ///
    /// Radarr resolves `name` case-insensitively against its command classes
    /// and reads the whole request body into the matched command, so `body`'s
    /// keys are sent at the top level next to `"name"`. With `None` the request
    /// is exactly `{"name": "<name>"}`. There is no client-side allowlist: an
    /// unknown name or bad field is rejected by Radarr.
    ///
    /// Common commands and their body fields (examples, not a closed set):
    ///
    /// - `Backup`
    /// - `CheckHealth`
    /// - `RefreshCollections`: optional `collectionIds`
    /// - `ImportListSync`: optional `definitionId`
    /// - `DownloadedMoviesScan`: `path`; optional `downloadClientId`,
    ///   `importMode` (`auto`, `move` or `copy`)
    /// - `RenameFiles`: `movieId`, `files` (movie-file ids)
    /// - `RenameMovieFolder`: `movieIds`
    /// - `ClearBlocklist`
    /// - `CleanUpRecycleBin`
    /// - `DeleteLogFiles`
    /// - `ApplicationCheckUpdate`
    /// - `ManualImport`: `files`, `importMode`; prefer the typed
    ///   [`manual_import`](Self::manual_import)
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`], before any request, when `body`
    /// is not a JSON object or carries a `name` that differs from `name`.
    /// An unknown command name arrives as [`Error::Api`].
    pub async fn run(
        &self,
        name: &str,
        body: Option<serde_json::Value>,
    ) -> Result<Received<models::CommandResource>> {
        let mut fields = match body {
            None => serde_json::Map::new(),
            Some(serde_json::Value::Object(fields)) => fields,
            Some(other) => {
                return Err(Error::InvalidInput {
                    field: "body",
                    message: format!("command body must be a JSON object, got {other}"),
                });
            }
        };
        if let Some(existing) = fields.get("name")
            && existing.as_str() != Some(name)
        {
            return Err(Error::InvalidInput {
                field: "body",
                message: format!(
                    "command body name {existing} conflicts with command name \"{name}\""
                ),
            });
        }
        fields.insert(
            "name".to_owned(),
            serde_json::Value::String(name.to_owned()),
        );
        self.post(serde_json::Value::Object(fields)).await
    }

    /// `POST /api/v3/command`: queues Radarr's `ManualImport` command for
    /// `files`, transferring each file per `import_mode`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any request when `files` is
    /// empty or a file has no path or no movie id.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future cancels local response handling. Radarr may
    /// already have queued the command, so check [`list`](Self::list) before
    /// retrying.
    pub async fn manual_import(
        &self,
        files: Vec<models::ManualImportFile>,
        import_mode: models::ImportMode,
    ) -> Result<Received<models::CommandResource>> {
        if files.is_empty() {
            return Err(Error::InvalidInput {
                field: "files",
                message: "manual import needs at least one file".into(),
            });
        }
        for (index, file) in files.iter().enumerate() {
            let Some(path) = file.path.as_deref().filter(|path| !path.is_empty()) else {
                return Err(Error::InvalidInput {
                    field: "files",
                    message: format!("manual import file {index} has no path"),
                });
            };
            if file.movie_id.is_none() {
                return Err(Error::InvalidInput {
                    field: "files",
                    message: format!("manual import file {index} ({path}) has no movie id"),
                });
            }
        }
        self.post(serde_json::json!({
            "name": "ManualImport",
            "files": files,
            "importMode": import_mode,
        }))
        .await
    }
}
