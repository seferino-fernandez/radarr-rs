//! Custom formats, with the specification templates and bulk writes.

use reqwest::Method;

use super::Resources;
use super::handle::bool_flag;
use crate::{Error, Received, Result, models};

/// Custom format operations, from
/// [`RadarrClient::custom_formats`](super::RadarrClient::custom_formats).
///
/// [`Resources`] supplies [`list`](Resources::list), [`get`](Resources::get),
/// [`create`](Resources::create), [`update`](Resources::update) and
/// [`delete`](Resources::delete);
/// this handle adds [`schema`](Resources::schema),
/// [`bulk_edit`](Resources::bulk_edit) and
/// [`bulk_delete`](Resources::bulk_delete).
///
/// A custom format id is a [`CustomFormatId`](models::CustomFormatId), not a
/// raw integer:
///
/// ```compile_fail,E0308
/// # async fn f(client: radarr_core::RadarrClient) -> radarr_core::Result<()> {
/// client.custom_formats().delete(3).await?;
/// # Ok(())
/// # }
/// ```
pub type CustomFormats<'a> = Resources<'a, models::CustomFormatResource>;

/// Whether a custom format's name is added to renamed movie files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncludeWhenRenaming {
    /// Leaves the format out of file names.
    No,
    /// Adds the format to file names that use `{Custom Formats}`.
    Yes,
}

bool_flag!(IncludeWhenRenaming { No, Yes });

fn require_ids(ids: &[models::CustomFormatId]) -> Result<()> {
    if ids.is_empty() {
        return Err(Error::InvalidInput {
            field: "ids",
            message: "ids must be provided".into(),
        });
    }
    Ok(())
}

impl CustomFormats<'_> {
    /// `GET /api/v3/customformat/schema`: lists the custom-format
    /// specification templates.
    pub async fn schema(&self) -> Result<Vec<Received<serde_json::Value>>> {
        self.client
            .route(Method::GET, "/api/v3/customformat/schema")
            .receive_list()
            .await
    }

    /// `PUT /api/v3/customformat/bulk`: sets whether several custom formats
    /// are included when renaming.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] without sending a request when `ids`
    /// is empty.
    pub async fn bulk_edit(
        &self,
        ids: Vec<models::CustomFormatId>,
        include_when_renaming: IncludeWhenRenaming,
    ) -> Result<Vec<Received<models::CustomFormatResource>>> {
        require_ids(&ids)?;
        self.client
            .route(Method::PUT, "/api/v3/customformat/bulk")
            .json(&models::CustomFormatBulkResource {
                ids: Some(ids),
                include_custom_format_when_renaming: Some(include_when_renaming.into()),
                ..Default::default()
            })
            .receive_list()
            .await
    }

    /// `DELETE /api/v3/customformat/bulk`: deletes several custom formats.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] without sending a request when `ids`
    /// is empty.
    pub async fn bulk_delete(&self, ids: Vec<models::CustomFormatId>) -> Result<()> {
        require_ids(&ids)?;
        self.client
            .route(Method::DELETE, "/api/v3/customformat/bulk")
            .json(&models::CustomFormatBulkResource {
                ids: Some(ids),
                ..Default::default()
            })
            .send_empty()
            .await
    }
}
