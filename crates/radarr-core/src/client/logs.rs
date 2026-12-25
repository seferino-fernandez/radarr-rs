//! Application log entries and the application and update log files.

use std::ops::Deref;

use reqwest::Method;

use super::handle::handle;
use super::{Paging, paged};
use crate::{Error, Received, Result, models};

handle! {
    /// Log reads, from [`RadarrClient::logs`](super::RadarrClient::logs).
    ///
    /// A log file is named by its filename, not a number:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.logs().file(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Logs;
}

/// Filters for [`Logs::list`].
#[derive(Clone, Copy, Debug, Default)]
pub struct LogQuery {
    /// `level`: the minimum severity; Radarr returns entries at this level
    /// and every more severe one.
    pub level: Option<models::LogLevel>,
}

impl Logs<'_> {
    /// `GET /api/v3/log`: returns one page of application log entries.
    pub async fn list(
        &self,
        paging: Paging,
        query: LogQuery,
    ) -> Result<Received<models::Page<models::LogResource>>> {
        paged(self.client.route(Method::GET, "/api/v3/log"), paging)
            .query_opt("level", query.level)
            .receive()
            .await
    }

    /// `GET /api/v3/log/file`: lists the application log files.
    pub async fn files(&self) -> Result<Vec<Received<models::LogFileResource>>> {
        self.client
            .route(Method::GET, "/api/v3/log/file")
            .receive_list()
            .await
    }

    /// Returns the filename of the most recently written application log
    /// file, from [`files`](Self::files).
    ///
    /// Files without a nonempty filename are ignored. A file without a
    /// timestamp ranks below every timestamped file; ties keep the first file
    /// in list order. `None` when no file has a usable filename.
    pub async fn newest_file(&self) -> Result<Option<String>> {
        let files = self.files().await?;
        Ok(newest(files.iter().map(Deref::deref)).map(str::to_owned))
    }

    /// `GET /api/v3/log/file/{filename}`: returns one application log file as
    /// text.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] without sending a request when
    /// `filename` is empty.
    pub async fn file(&self, filename: &str) -> Result<String> {
        self.text("/api/v3/log/file/{filename}", filename).await
    }

    /// `GET /api/v3/log/file/update`: lists the update log files.
    pub async fn update_files(&self) -> Result<Vec<Received<models::LogFileResource>>> {
        self.client
            .route(Method::GET, "/api/v3/log/file/update")
            .receive_list()
            .await
    }

    /// Returns the filename of the most recently written update log file.
    ///
    /// The file is chosen from [`update_files`](Self::update_files) as
    /// [`newest_file`](Self::newest_file) chooses.
    pub async fn newest_update_file(&self) -> Result<Option<String>> {
        let files = self.update_files().await?;
        Ok(newest(files.iter().map(Deref::deref)).map(str::to_owned))
    }

    /// `GET /api/v3/log/file/update/{filename}`: returns one update log file as
    /// text.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] without sending a request when
    /// `filename` is empty.
    pub async fn update_file(&self, filename: &str) -> Result<String> {
        self.text("/api/v3/log/file/update/{filename}", filename)
            .await
    }

    async fn text(&self, route: &'static str, filename: &str) -> Result<String> {
        if filename.is_empty() {
            return Err(Error::InvalidInput {
                field: "filename",
                message: "log filename must not be empty".into(),
            });
        }
        self.client
            .route(Method::GET, route)
            .segment(filename)
            .send_text()
            .await
    }
}

fn newest<'a>(files: impl IntoIterator<Item = &'a models::LogFileResource>) -> Option<&'a str> {
    files
        .into_iter()
        .filter(|file| matches!(file.filename, Some(ref name) if !name.is_empty()))
        .fold(
            None,
            |best: Option<&models::LogFileResource>, file| match best {
                Some(current) if current.last_write_time >= file.last_write_time => Some(current),
                _ => Some(file),
            },
        )
        .and_then(|file| file.filename.as_deref())
}

#[cfg(test)]
mod tests {
    use super::newest;
    use crate::models::LogFileResource;

    fn file(name: Option<&str>, time: Option<&str>) -> LogFileResource {
        LogFileResource {
            filename: name.map(str::to_owned),
            last_write_time: time.map(|time| time.parse().unwrap()),
            ..LogFileResource::default()
        }
    }

    #[test]
    fn newest_eligible_timestamp_wins() {
        let files = [
            file(Some("older"), Some("2024-01-01T00:00:00Z")),
            file(Some("newer"), Some("2024-01-02T00:00:00Z")),
            file(Some("untimed"), None),
        ];
        assert_eq!(newest(&files).unwrap(), "newer");
    }

    #[test]
    fn newest_skips_missing_and_empty_filenames() {
        let files = [
            file(None, Some("2024-01-03T00:00:00Z")),
            file(Some(""), Some("2024-01-03T00:00:00Z")),
            file(Some("valid"), None),
        ];
        assert_eq!(newest(&files).unwrap(), "valid");
    }

    #[test]
    fn newest_untimed_tie_keeps_first() {
        let files = [file(Some("first"), None), file(Some("second"), None)];
        assert_eq!(newest(&files).unwrap(), "first");
    }

    #[test]
    fn newest_timestamp_tie_keeps_first() {
        let files = [
            file(Some("first"), Some("2024-01-01T00:00:00Z")),
            file(Some("second"), Some("2024-01-01T00:00:00Z")),
        ];
        assert_eq!(newest(&files).unwrap(), "first");
    }

    #[test]
    fn newest_reports_no_eligible_files() {
        assert_eq!(newest(&[]), None);
        assert_eq!(newest(&[file(Some(""), None)]), None);
    }
}
