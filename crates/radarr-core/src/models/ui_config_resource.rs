//! Web UI display preferences.

use crate::models;
use serde::{Deserialize, Serialize};

/// User-configurable display preferences for the web UI: calendar, dates,
/// language, and theme.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiConfigResource {
    /// Radarr's database id for this configuration.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::ConfigId>,
    /// The day the calendar week starts on (0 = Sunday).
    pub first_day_of_week: Option<i32>,
    /// The label used for the calendar's week-number column.
    pub calendar_week_column_header: Option<String>,
    /// How movie runtimes are displayed.
    pub movie_runtime_format: Option<models::MovieRuntimeFormatType>,
    /// The short date display format.
    pub short_date_format: Option<String>,
    /// The long date display format.
    pub long_date_format: Option<String>,
    /// The time display format.
    pub time_format: Option<String>,
    /// Whether to show dates relative to now (e.g. "yesterday") instead of
    /// absolute dates.
    pub show_relative_dates: Option<bool>,
    /// Whether to use a color scheme adjusted for color-impaired users.
    pub enable_color_impaired_mode: Option<bool>,
    /// The language id used for movie information and metadata display.
    pub movie_info_language: Option<i32>,
    /// The language id used for the UI itself.
    pub ui_language: Option<i32>,
    /// The UI theme name.
    pub theme: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
