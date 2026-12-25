//! System status, health, scheduled tasks, updates, lifecycle and
//! connectivity.

use reqwest::Method;

use super::handle::handle;
#[cfg(doc)]
use crate::{Error, RadarrClient};
use crate::{Received, Result, models};

handle! {
    /// System operations, from [`RadarrClient::system`](super::RadarrClient::system).
    ///
    /// A task id is a [`TaskId`](models::TaskId), not a raw integer:
    ///
    /// ```compile_fail,E0308
    /// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
    /// client.system().task(3).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub struct System;
}

impl System<'_> {
    /// `GET /api/v3/system/status`: returns the server version, OS and runtime
    /// details.
    pub async fn status(&self) -> Result<Received<models::SystemResource>> {
        self.client
            .route(Method::GET, "/api/v3/system/status")
            .receive()
            .await
    }

    /// `GET /api/v3/health`: lists the active health-check warnings.
    pub async fn health(&self) -> Result<Vec<Received<models::HealthResource>>> {
        self.client
            .route(Method::GET, "/api/v3/health")
            .receive_list()
            .await
    }

    /// `GET /api/v3/diskspace`: reports free and total space per mounted root.
    pub async fn disk_space(&self) -> Result<Vec<Received<models::DiskSpaceResource>>> {
        self.client
            .route(Method::GET, "/api/v3/diskspace")
            .receive_list()
            .await
    }

    /// `GET /api/v3/update`: lists the available application updates.
    pub async fn updates(&self) -> Result<Vec<Received<models::UpdateResource>>> {
        self.client
            .route(Method::GET, "/api/v3/update")
            .receive_list()
            .await
    }

    /// `GET /api/v3/system/task`: lists the scheduled tasks.
    pub async fn tasks(&self) -> Result<Vec<Received<models::TaskResource>>> {
        self.client
            .route(Method::GET, "/api/v3/system/task")
            .receive_list()
            .await
    }

    /// `GET /api/v3/system/task/{id}`: returns one scheduled task.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotFound`] for an unknown id.
    pub async fn task(&self, id: models::TaskId) -> Result<Received<models::TaskResource>> {
        self.client
            .route(Method::GET, "/api/v3/system/task/{id}")
            .segment(id)
            .not_found("Task", id)
            .receive()
            .await
    }

    /// `POST /api/v3/system/restart`: restarts Radarr.
    ///
    /// Radarr schedules the restart and answers first; this method does not
    /// wait for Radarr to come back.
    pub async fn restart(&self) -> Result<Received<models::SystemRestartResource>> {
        self.client
            .route(Method::POST, "/api/v3/system/restart")
            .receive()
            .await
    }

    /// `POST /api/v3/system/shutdown`: shuts Radarr down.
    ///
    /// Radarr schedules the shutdown and answers first.
    pub async fn shutdown(&self) -> Result<Received<models::SystemShutdownResource>> {
        self.client
            .route(Method::POST, "/api/v3/system/shutdown")
            .receive()
            .await
    }

    /// `GET /ping`: checks that Radarr is up; the server requires no API key
    /// for it.
    pub async fn ping(&self) -> Result<Received<models::PingResource>> {
        self.client.route(Method::GET, "/ping").receive().await
    }

    /// `GET /ping`: checks that Radarr is up, tolerating a non-JSON body.
    ///
    /// Returns the HTTP status code without parsing the response body. The
    /// [`ping`](Self::ping) method deserializes into
    /// [`PingResource`](models::PingResource) and so
    /// fails when a reverse proxy answers `/ping` with HTML; this variant only
    /// inspects the status line, giving a clean up/down signal regardless of
    /// content type. Any status but a 3xx or 429 is returned, unsuccessful
    /// ones too.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Http`] or [`Error::Timeout`] when the request cannot
    /// be sent,
    /// [`Error::Redirected`] for a 3xx, or [`Error::RateLimited`] for HTTP 429.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe: `GET /ping` changes nothing on the server,
    /// so a dropped call can be retried as is.
    pub async fn ping_status(&self) -> Result<u16> {
        let response = self
            .client
            .route(Method::GET, "/ping")
            .send_unchecked()
            .await?;
        Ok(response.status().as_u16())
    }

    /// `GET /api`: returns the API's current and deprecated versions.
    pub async fn api_info(&self) -> Result<Received<models::ApiInfoResource>> {
        self.client.route(Method::GET, "/api").receive().await
    }
}
