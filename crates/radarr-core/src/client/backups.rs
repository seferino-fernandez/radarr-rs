//! Backups: listing, deleting and restoring them.

use reqwest::Method;
use tokio::io::AsyncRead;
use tokio_util::io::ReaderStream;

use super::handle::handle;
use crate::{Error, Received, Result, models};

handle! {
    /// Backup operations, from [`RadarrClient::backups`](super::RadarrClient::backups).
    ///
    /// A backup id is a [`BackupId`](models::BackupId), not a raw integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.backups().restore(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct Backups;
}

impl Backups<'_> {
    /// `GET /api/v3/system/backup`: lists the available backups.
    pub async fn list(&self) -> Result<Vec<Received<models::BackupResource>>> {
        self.client
            .route(Method::GET, "/api/v3/system/backup")
            .receive_list()
            .await
    }

    /// `DELETE /api/v3/system/backup/{id}`: deletes one backup.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] when Radarr answers HTTP 404 for `id`.
    pub async fn delete(&self, id: models::BackupId) -> Result<()> {
        self.client
            .route(Method::DELETE, "/api/v3/system/backup/{id}")
            .segment(id)
            .not_found("Backup", id)
            .send_empty()
            .await
    }

    /// `POST /api/v3/system/backup/restore/{id}`: restores an existing backup.
    ///
    /// Radarr does not restart itself: the restored backup takes effect after
    /// [`System::restart`](super::System::restart), which this method never
    /// calls.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn restore(
        &self,
        id: models::BackupId,
    ) -> Result<Received<models::BackupRestoreResource>> {
        self.client
            .route(Method::POST, "/api/v3/system/backup/restore/{id}")
            .segment(id)
            .not_found("Backup", id)
            .receive()
            .await
    }

    /// `POST /api/v3/system/backup/restore/upload`: restores from an archive.
    ///
    /// `archive` is streamed as a `multipart/form-data` file named
    /// `file_name`, under the transfer timeout, without being read into
    /// memory first.
    ///
    /// Radarr checks `file_name`'s extension (`.zip`, `.db` or `.xml`); this
    /// method checks neither the extension nor the size. Like
    /// [`restore`](Self::restore), it never restarts Radarr.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Api`] with Radarr's status and message: 400
    /// `file must be provided`, or 415
    /// `Invalid extension, must be one of: .zip, .db, .xml`.
    pub async fn restore_upload(
        &self,
        file_name: impl Into<String>,
        archive: impl AsyncRead + Send + Unpin + 'static,
    ) -> Result<Received<models::BackupRestoreResource>> {
        let body = reqwest::Body::wrap_stream(ReaderStream::new(archive));
        let part = reqwest::multipart::Part::stream(body)
            .file_name(file_name.into())
            .mime_str("application/octet-stream")
            .map_err(Error::from)?;
        let form = reqwest::multipart::Form::new().part("restore", part);
        self.client
            .route(Method::POST, "/api/v3/system/backup/restore/upload")
            .multipart(form)
            .receive()
            .await
    }
}
