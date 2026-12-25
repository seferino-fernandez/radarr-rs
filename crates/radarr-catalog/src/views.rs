//! Compact views of list items and the default table views.
//!
//! A compact view keeps the fields an agent or a terminal needs to pick an
//! item, each under the resource's own wire key, so the whole resource also
//! matches its schema. A field that is not a copy (`qualityName`,
//! `movieCount`) has a name the resource does not use.

#[cfg(feature = "mcp")]
use std::borrow::Cow;

use jiff::Timestamp;
use radarr_core::Received;
use radarr_core::client::{ProviderTestAllResult, ProviderTestResult, ProviderValidationFailure};
use radarr_core::models::{
    self, BlocklistId, DownloadProtocol, HistoryId, IndexerId, MovieFileId, MovieHistoryEventType,
    MovieId, MovieStatusType, QualityProfileId, QueueItemId, QueueStatus, TmdbId,
};
use radarr_core::providers::ProviderResource;
use serde::Serialize;
use serde_json::Value;

use crate::operation::to_json;
use crate::view::{Column, View};

/// A provider or provider template in a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProviderSummary {
    /// Provider id; absent for a template.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i32>,
    /// Display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Implementation, the template a provider is created from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub implementation: Option<String>,
    /// Settings contract of the implementation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_contract: Option<String>,
}

impl<R: ProviderResource> From<R> for ProviderSummary {
    fn from(provider: R) -> Self {
        Self {
            id: provider.id().map(Into::into),
            name: provider.name().map(str::to_owned),
            implementation: provider.implementation().map(str::to_owned),
            config_contract: provider.config_contract().map(str::to_owned),
        }
    }
}

/// One provider setting that failed validation, as Radarr sent it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ValidationFailure(pub Received<ProviderValidationFailure>);

#[cfg(feature = "mcp")]
impl schemars::JsonSchema for ValidationFailure {
    fn schema_name() -> Cow<'static, str> {
        "ValidationFailure".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "object",
            "description": "One provider setting that failed validation, as Radarr sent it.",
            "properties": {
                "propertyName": {
                    "type": ["string", "null"],
                    "description": "The setting that failed."
                },
                "errorMessage": {
                    "type": ["string", "null"],
                    "description": "Why it failed."
                },
                "severity": {
                    "type": ["string", "null"],
                    "description": "`error`, `warning` or `info`."
                },
                "isWarning": {
                    "type": ["boolean", "null"],
                    "description": "Whether the failure is only a warning."
                }
            }
        })
    }
}

/// The result of testing one provider.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProviderTest {
    /// Whether the provider passed.
    pub is_valid: bool,
    /// What failed; empty when the provider passed.
    pub validation_failures: Vec<ValidationFailure>,
}

impl From<ProviderTestResult> for ProviderTest {
    fn from(result: ProviderTestResult) -> Self {
        Self {
            is_valid: result.is_valid,
            validation_failures: result
                .validation_failures
                .into_iter()
                .map(ValidationFailure)
                .collect(),
        }
    }
}

/// The result of testing one provider among all of its kind: what Radarr
/// sent, with the provider's name when Radarr left it out and it is known.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ProviderTestOutcome(Value);

impl ProviderTestOutcome {
    /// Completes the JSON of `result` with its name.
    pub(crate) fn new<I>(result: &Received<ProviderTestAllResult<I>>) -> radarr_core::Result<Self> {
        let mut json = to_json("test_all_providers", result)?;
        if !result.name.is_empty()
            && let Some(fields) = json.as_object_mut()
        {
            fields.insert("name".to_owned(), result.name.as_str().into());
        }
        Ok(Self(json))
    }
}

#[cfg(feature = "mcp")]
impl schemars::JsonSchema for ProviderTestOutcome {
    fn schema_name() -> Cow<'static, str> {
        "ProviderTestOutcome".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "object",
            "description": "The result of testing one provider, as Radarr sent it.",
            "properties": {
                "id": { "type": "integer", "description": "Provider id." },
                "name": {
                    "type": ["string", "null"],
                    "description": "Provider name, when it is known."
                },
                "isValid": {
                    "type": "boolean",
                    "description": "Whether the provider passed."
                },
                "validationFailures": {
                    "type": ["array", "null"],
                    "items": generator.subschema_for::<ValidationFailure>(),
                    "description": "What failed."
                }
            },
            "required": ["id", "isValid"]
        })
    }
}

/// A movie in a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct MovieSummary {
    /// Library id; absent for a lookup result not yet in the library.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<MovieId>,
    /// Title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Release year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    /// TMDB id, the id a movie is added by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb_id: Option<TmdbId>,
    /// Internet Movie Database id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imdb_id: Option<String>,
    /// Whether Radarr searches for and upgrades the movie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitored: Option<bool>,
    /// Whether the movie has a file on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_file: Option<bool>,
    /// Release status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<MovieStatusType>,
    /// Quality profile id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_profile_id: Option<QualityProfileId>,
    /// Bytes on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_on_disk: Option<i64>,
    /// Folder on the Radarr host.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Cinema release date.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "mcp", schemars(with = "Option<String>"))]
    pub in_cinemas: Option<Timestamp>,
    /// Digital release date.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "mcp", schemars(with = "Option<String>"))]
    pub digital_release: Option<Timestamp>,
    /// Physical release date.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "mcp", schemars(with = "Option<String>"))]
    pub physical_release: Option<Timestamp>,
}

impl From<models::MovieResource> for MovieSummary {
    fn from(movie: models::MovieResource) -> Self {
        Self {
            id: movie.id,
            title: movie.title,
            year: movie.year,
            tmdb_id: movie.tmdb_id,
            imdb_id: movie.imdb_id,
            monitored: movie.monitored,
            has_file: movie.has_file,
            status: movie.status,
            quality_profile_id: movie.quality_profile_id,
            size_on_disk: movie.size_on_disk,
            path: movie.path,
            in_cinemas: movie.in_cinemas,
            digital_release: movie.digital_release,
            physical_release: movie.physical_release,
        }
    }
}

/// A movie file in a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct MovieFileSummary {
    /// Movie file id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<MovieFileId>,
    /// The movie the file belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movie_id: Option<MovieId>,
    /// Path below the movie's folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relative_path: Option<String>,
    /// Bytes on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<i64>,
    /// Quality name, such as `Bluray-1080p`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_name: Option<String>,
    /// Whether a better quality is still wanted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_cutoff_not_met: Option<bool>,
}

impl From<models::MovieFileResource> for MovieFileSummary {
    fn from(file: models::MovieFileResource) -> Self {
        Self {
            id: file.id,
            movie_id: file.movie_id,
            relative_path: file.relative_path,
            size: file.size,
            quality_name: quality_name(file.quality),
            quality_cutoff_not_met: file.quality_cutoff_not_met,
        }
    }
}

/// A TMDB collection in a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct CollectionSummary {
    /// Collection id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<models::CollectionId>,
    /// Title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// TMDB id of the collection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb_id: Option<TmdbId>,
    /// Whether Radarr adds the collection's movies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitored: Option<bool>,
    /// Quality profile added movies get.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_profile_id: Option<QualityProfileId>,
    /// Root folder added movies go to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_folder_path: Option<String>,
    /// Movies of the collection not in the library.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_movies: Option<i32>,
    /// Movies in the collection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movie_count: Option<usize>,
}

impl From<models::CollectionResource> for CollectionSummary {
    fn from(collection: models::CollectionResource) -> Self {
        Self {
            id: collection.id,
            title: collection.title,
            tmdb_id: collection.tmdb_id,
            monitored: collection.monitored,
            quality_profile_id: collection.quality_profile_id,
            root_folder_path: collection.root_folder_path,
            missing_movies: collection.missing_movies,
            movie_count: collection.movies.as_ref().map(Vec::len),
        }
    }
}

/// A download-queue item in a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct QueueItemSummary {
    /// Queue item id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<QueueItemId>,
    /// The movie being downloaded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movie_id: Option<MovieId>,
    /// Release title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Download status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<QueueStatus>,
    /// Usenet or torrent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<DownloadProtocol>,
    /// Download client name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_client: Option<String>,
    /// Release size in bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// Bytes left to download.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sizeleft: Option<f64>,
    /// Time left, as `hh:mm:ss`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeleft: Option<String>,
    /// Why the download failed, when it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    /// Quality name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_name: Option<String>,
}

impl From<models::QueueResource> for QueueItemSummary {
    fn from(item: models::QueueResource) -> Self {
        Self {
            id: item.id,
            movie_id: item.movie_id,
            title: item.title,
            status: item.status,
            protocol: item.protocol,
            download_client: item.download_client,
            size: item.size,
            sizeleft: item.sizeleft,
            timeleft: item.timeleft,
            error_message: item.error_message,
            quality_name: quality_name(item.quality),
        }
    }
}

/// A history record in a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct HistorySummary {
    /// History record id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<HistoryId>,
    /// The movie the event belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movie_id: Option<MovieId>,
    /// What happened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_type: Option<MovieHistoryEventType>,
    /// Release title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_title: Option<String>,
    /// When it happened.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "mcp", schemars(with = "Option<String>"))]
    pub date: Option<Timestamp>,
    /// Download client id of the release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_id: Option<String>,
    /// Quality name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_name: Option<String>,
}

impl From<models::HistoryResource> for HistorySummary {
    fn from(record: models::HistoryResource) -> Self {
        Self {
            id: record.id,
            movie_id: record.movie_id,
            event_type: record.event_type,
            source_title: record.source_title,
            date: record.date,
            download_id: record.download_id,
            quality_name: quality_name(record.quality),
        }
    }
}

/// A blocklisted release in a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct BlocklistSummary {
    /// Blocklist entry id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<BlocklistId>,
    /// The movie the release was for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movie_id: Option<MovieId>,
    /// Release title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_title: Option<String>,
    /// When it was blocklisted.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "mcp", schemars(with = "Option<String>"))]
    pub date: Option<Timestamp>,
    /// Usenet or torrent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<DownloadProtocol>,
    /// Indexer name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indexer: Option<String>,
    /// Why the release was blocklisted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl From<models::BlocklistResource> for BlocklistSummary {
    fn from(entry: models::BlocklistResource) -> Self {
        Self {
            id: entry.id,
            movie_id: entry.movie_id,
            source_title: entry.source_title,
            date: entry.date,
            protocol: entry.protocol,
            indexer: entry.indexer,
            message: entry.message,
        }
    }
}

/// A release from an indexer search.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ReleaseSummary {
    /// Release guid; grab the release with it and `indexerId`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guid: Option<String>,
    /// Indexer that returned the release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indexer_id: Option<IndexerId>,
    /// Indexer name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indexer: Option<String>,
    /// Release title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Size in bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<i64>,
    /// Age in days.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age: Option<i32>,
    /// Usenet or torrent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<DownloadProtocol>,
    /// Torrent seeders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seeders: Option<i32>,
    /// Custom-format score.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_format_score: Option<i32>,
    /// Whether Radarr would grab the release automatically.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approved: Option<bool>,
    /// Why Radarr would not grab it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rejections: Option<Vec<String>>,
    /// Quality name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_name: Option<String>,
}

impl From<models::ReleaseResource> for ReleaseSummary {
    fn from(release: models::ReleaseResource) -> Self {
        Self {
            guid: release.guid,
            indexer_id: release.indexer_id,
            indexer: release.indexer,
            title: release.title,
            size: release.size,
            age: release.age,
            protocol: release.protocol,
            seeders: release.seeders,
            custom_format_score: release.custom_format_score,
            approved: release.approved,
            rejections: release.rejections,
            quality_name: quality_name(release.quality),
        }
    }
}

fn quality_name(quality: Option<models::QualityModel>) -> Option<String> {
    quality?.quality?.name
}

const fn col(key: &'static str, label: &'static str) -> Column {
    Column::new(key, label)
}

const QUALITY: Column = Column::path("quality", "Quality", &["quality", "name"]);

const MOVIE_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("title", "Title"),
    col("year", "Year"),
    col("tmdbId", "TMDB ID"),
    col("monitored", "Monitored"),
    col("hasFile", "Has File"),
    col("status", "Status"),
];

/// Movies.
pub const MOVIES: View = View::Columns {
    columns: MOVIE_COLUMNS,
};

/// One page of movies.
pub const MOVIE_PAGE: View = View::Page {
    columns: MOVIE_COLUMNS,
};

/// One movie.
pub const MOVIE: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("title", "Title"),
        ("year", "Year"),
        ("tmdbId", "TMDB ID"),
        ("imdbId", "IMDB ID"),
        ("status", "Status"),
        ("monitored", "Monitored"),
        ("hasFile", "Has File"),
        ("qualityProfileId", "Quality Profile ID"),
        ("minimumAvailability", "Minimum Availability"),
        ("path", "Path"),
        ("sizeOnDisk", "Size On Disk"),
        ("added", "Added"),
    ],
};

/// Movie files.
pub const MOVIE_FILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("movieId", "Movie ID"),
        col("relativePath", "Path"),
        col("size", "Size"),
        QUALITY,
    ],
};

/// One movie file.
pub const MOVIE_FILE: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("movieId", "Movie ID"),
        ("path", "Path"),
        ("size", "Size"),
        ("releaseGroup", "Release Group"),
        ("edition", "Edition"),
        ("dateAdded", "Added"),
    ],
};

/// A movie's alternative titles.
pub const ALTERNATIVE_TITLES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("title", "Title"),
        col("sourceType", "Source"),
    ],
};

/// A movie's extra files.
pub const EXTRA_FILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("movieFileId", "Movie File ID"),
        col("relativePath", "Path"),
        col("extension", "Extension"),
    ],
};

/// A movie's cast and crew.
pub const CREDITS: View = View::Columns {
    columns: &[
        col("personName", "Name"),
        col("character", "Character"),
        col("department", "Department"),
        col("job", "Job"),
    ],
};

/// Previewed renames.
pub const RENAMES: View = View::Columns {
    columns: &[
        col("movieId", "Movie ID"),
        col("movieFileId", "Movie File ID"),
        col("existingPath", "Existing Path"),
        col("newPath", "New Path"),
    ],
};

/// TMDB collections.
pub const COLLECTIONS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("title", "Title"),
        col("tmdbId", "TMDB ID"),
        col("monitored", "Monitored"),
        col("missingMovies", "Missing"),
    ],
};

/// One TMDB collection.
pub const COLLECTION: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("title", "Title"),
        ("tmdbId", "TMDB ID"),
        ("monitored", "Monitored"),
        ("qualityProfileId", "Quality Profile ID"),
        ("rootFolderPath", "Root Folder"),
        ("minimumAvailability", "Minimum Availability"),
        ("searchOnAdd", "Search On Add"),
        ("missingMovies", "Missing Movies"),
    ],
};

/// One page of the download queue.
pub const QUEUE_PAGE: View = View::Page {
    columns: &[
        col("id", "ID"),
        col("movieId", "Movie ID"),
        col("title", "Title"),
        col("status", "Status"),
        col("timeleft", "Time Left"),
        col("downloadClient", "Client"),
    ],
};

/// Queue counts.
pub const QUEUE_STATUS: View = View::Fields {
    fields: &[
        ("totalCount", "Total"),
        ("count", "Count"),
        ("unknownCount", "Unknown"),
        ("errors", "Errors"),
        ("warnings", "Warnings"),
    ],
};

/// One page of history.
pub const HISTORY_PAGE: View = View::Page {
    columns: &[
        col("id", "ID"),
        col("movieId", "Movie ID"),
        col("eventType", "Event"),
        col("date", "Date"),
        col("sourceTitle", "Source Title"),
        QUALITY,
    ],
};

/// One page of the blocklist.
pub const BLOCKLIST_PAGE: View = View::Page {
    columns: &[
        col("id", "ID"),
        col("movieId", "Movie ID"),
        col("date", "Date"),
        col("sourceTitle", "Source Title"),
        col("message", "Message"),
    ],
};

/// Indexer search results.
pub const RELEASES: View = View::Columns {
    columns: &[
        col("guid", "GUID"),
        col("indexerId", "Indexer ID"),
        col("title", "Title"),
        col("size", "Size"),
        QUALITY,
        col("approved", "Approved"),
    ],
};

/// A parsed release title.
pub const PARSE: View = View::JsonOnly;

/// Manual-import candidates after a reprocess, which Radarr returns with
/// their full path and no size.
pub const MANUAL_IMPORT_REPROCESS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("path", "Path"),
        Column::path("movie", "Movie", &["title"]),
        QUALITY,
        col("releaseGroup", "Release Group"),
    ],
};

/// Manual-import candidates.
pub const MANUAL_IMPORT: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("relativePath", "Path"),
        Column::path("movie", "Movie", &["title"]),
        QUALITY,
        col("size", "Size"),
    ],
};

/// Tags.
pub const TAGS: View = View::Columns {
    columns: &[col("id", "ID"), col("label", "Label")],
};

/// One tag.
pub const TAG: View = View::Fields {
    fields: &[("id", "ID"), ("label", "Label")],
};

/// Tags with the ids of what uses them.
pub const TAG_DETAILS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("label", "Label"),
        Column::list("movieIds", "Movie IDs", ", "),
        Column::list("delayProfileIds", "Delay Profile IDs", ", "),
        Column::list("importListIds", "Import List IDs", ", "),
        Column::list("indexerIds", "Indexer IDs", ", "),
        Column::list("downloadClientIds", "Download Client IDs", ", "),
        Column::list("notificationIds", "Notification IDs", ", "),
        Column::list("releaseProfileIds", "Release Profile IDs", ", "),
        Column::list("autoTagIds", "Auto Tagging IDs", ", "),
    ],
};

/// Auto-tagging rules.
pub const AUTO_TAGGINGS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("removeTagsAutomatically", "Remove Tags Automatically"),
        Column::list("tags", "Tags", ", "),
    ],
};

/// One auto-tagging rule.
pub const AUTO_TAGGING: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("name", "Name"),
        ("removeTagsAutomatically", "Remove Tags Automatically"),
        ("tags", "Tags"),
    ],
};

/// Auto-tagging specification templates: nested objects with no table form.
pub const AUTO_TAGGING_SCHEMA: View = View::JsonOnly;

/// Configured providers of one kind.
pub const PROVIDERS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("implementation", "Implementation"),
        Column::list("tags", "Tags", ", "),
    ],
};

/// One provider.
pub const PROVIDER: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("name", "Name"),
        ("implementation", "Implementation"),
        ("configContract", "Config Contract"),
        ("tags", "Tags"),
    ],
};

/// The implementation templates of one provider kind.
pub const PROVIDER_SCHEMA: View = View::Columns {
    columns: &[
        col("implementation", "Implementation"),
        col("implementationName", "Name"),
        col("configContract", "Config Contract"),
    ],
};

/// What one provider test found wrong.
pub const PROVIDER_TEST: View = View::Nested {
    key: "validationFailures",
    columns: &[
        col("propertyName", "Property"),
        col("errorMessage", "Error"),
        col("severity", "Severity"),
        col("isWarning", "Warning"),
    ],
};

/// Whether each provider of one kind passed its test.
pub const PROVIDER_TESTS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("isValid", "Valid"),
    ],
};

/// One server configuration section.
pub const SETTINGS: View = View::AllFields;

/// File and folder names rendered from a naming configuration.
pub const NAMING_EXAMPLES: View = View::Fields {
    fields: &[
        ("movieExample", "Movie File"),
        ("movieFolderExample", "Movie Folder"),
    ],
};

/// A [`Receipt`](crate::Receipt).
pub const RECEIPT: View = View::Receipt;

/// Quality profiles.
pub const QUALITY_PROFILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("upgradeAllowed", "Upgrade Allowed"),
        col("cutoff", "Cutoff"),
        col("minFormatScore", "Min Format Score"),
        col("cutoffFormatScore", "Cutoff Format Score"),
    ],
};

/// One quality profile.
pub const QUALITY_PROFILE: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("name", "Name"),
        ("upgradeAllowed", "Upgrade Allowed"),
        ("cutoff", "Cutoff"),
        ("minFormatScore", "Min Format Score"),
        ("cutoffFormatScore", "Cutoff Format Score"),
        ("minUpgradeFormatScore", "Min Upgrade Format Score"),
    ],
};

/// A blank quality-profile template: nested qualities with no table form.
pub const QUALITY_PROFILE_SCHEMA: View = View::JsonOnly;

/// Custom formats.
pub const CUSTOM_FORMATS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("includeCustomFormatWhenRenaming", "Include When Renaming"),
    ],
};

/// One custom format.
pub const CUSTOM_FORMAT: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("name", "Name"),
        ("includeCustomFormatWhenRenaming", "Include When Renaming"),
    ],
};

/// Custom-format specification templates: nested objects with no table form.
pub const CUSTOM_FORMAT_SCHEMA: View = View::JsonOnly;

/// Delay profiles, in priority order.
pub const DELAY_PROFILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("order", "Order"),
        col("preferredProtocol", "Preferred Protocol"),
        col("usenetDelay", "Usenet Delay"),
        col("torrentDelay", "Torrent Delay"),
        Column::list("tags", "Tags", ", "),
    ],
};

/// One delay profile.
pub const DELAY_PROFILE: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("order", "Order"),
        ("enableUsenet", "Usenet"),
        ("enableTorrent", "Torrent"),
        ("preferredProtocol", "Preferred Protocol"),
        ("usenetDelay", "Usenet Delay"),
        ("torrentDelay", "Torrent Delay"),
        ("bypassIfHighestQuality", "Bypass If Highest Quality"),
        ("tags", "Tags"),
    ],
};

/// Release profiles.
pub const RELEASE_PROFILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("enabled", "Enabled"),
        col("indexerId", "Indexer ID"),
        Column::list("tags", "Tags", ", "),
    ],
};

/// One release profile.
pub const RELEASE_PROFILE: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("name", "Name"),
        ("enabled", "Enabled"),
        ("required", "Required"),
        ("ignored", "Ignored"),
        ("indexerId", "Indexer ID"),
        ("tags", "Tags"),
    ],
};

/// Quality definitions.
pub const QUALITY_DEFINITIONS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("title", "Title"),
        col("minSize", "Min Size"),
        col("preferredSize", "Preferred Size"),
        col("maxSize", "Max Size"),
    ],
};

/// One quality definition.
pub const QUALITY_DEFINITION: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("title", "Title"),
        ("weight", "Weight"),
        ("minSize", "Min Size"),
        ("preferredSize", "Preferred Size"),
        ("maxSize", "Max Size"),
    ],
};

/// The bounds of quality-definition sizes.
pub const QUALITY_DEFINITION_LIMITS: View = View::Fields {
    fields: &[("min", "Min"), ("max", "Max")],
};

/// Languages.
pub const LANGUAGES: View = View::Columns {
    columns: &[col("id", "ID"), col("name", "Name")],
};

/// Indexer flags.
pub const INDEXER_FLAGS: View = View::Columns {
    columns: &[col("id", "ID"), col("name", "Name")],
};

/// An import-list exclusion in a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ExclusionSummary {
    /// Exclusion id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<models::ImportListExclusionId>,
    /// TMDB id of the excluded movie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb_id: Option<TmdbId>,
    /// Title of the excluded movie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movie_title: Option<String>,
    /// Release year of the excluded movie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movie_year: Option<i32>,
}

impl From<models::ImportListExclusionResource> for ExclusionSummary {
    fn from(exclusion: models::ImportListExclusionResource) -> Self {
        Self {
            id: exclusion.id,
            tmdb_id: exclusion.tmdb_id,
            movie_title: exclusion.movie_title,
            movie_year: exclusion.movie_year,
        }
    }
}

/// A movie an import list discovered.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ImportListMovieSummary {
    /// Title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Release year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    /// TMDB id, the id a movie is added by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb_id: Option<TmdbId>,
    /// Internet Movie Database id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imdb_id: Option<String>,
    /// Release status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<MovieStatusType>,
    /// Whether the movie is already in the library.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_existing: Option<bool>,
    /// Whether an exclusion keeps the movie out of the library.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_excluded: Option<bool>,
    /// Ids of the import lists that found the movie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lists: Option<Vec<models::ImportListId>>,
}

impl From<models::ImportListMoviesResource> for ImportListMovieSummary {
    fn from(movie: models::ImportListMoviesResource) -> Self {
        Self {
            title: movie.title,
            year: movie.year,
            tmdb_id: movie.tmdb_id,
            imdb_id: movie.imdb_id,
            status: movie.status,
            is_existing: movie.is_existing,
            is_excluded: movie.is_excluded,
            lists: movie.lists,
        }
    }
}

const EXCLUSION_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("tmdbId", "TMDB ID"),
    col("movieTitle", "Title"),
    col("movieYear", "Year"),
];

/// Import-list exclusions.
pub const EXCLUSIONS: View = View::Columns {
    columns: EXCLUSION_COLUMNS,
};

/// One page of import-list exclusions.
pub const EXCLUSION_PAGE: View = View::Page {
    columns: EXCLUSION_COLUMNS,
};

/// One import-list exclusion.
pub const EXCLUSION: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("tmdbId", "TMDB ID"),
        ("movieTitle", "Title"),
        ("movieYear", "Year"),
    ],
};

/// Movies the import lists discovered.
pub const IMPORT_LIST_MOVIES: View = View::Columns {
    columns: &[
        col("title", "Title"),
        col("year", "Year"),
        col("tmdbId", "TMDB ID"),
        col("isExisting", "In Library"),
        col("isExcluded", "Excluded"),
        Column::list("lists", "Import List IDs", ", "),
    ],
};

/// Root folders.
pub const ROOT_FOLDERS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("path", "Path"),
        col("accessible", "Accessible"),
        col("freeSpace", "Free Space"),
    ],
};

/// One root folder.
pub const ROOT_FOLDER: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("path", "Path"),
        ("accessible", "Accessible"),
        ("freeSpace", "Free Space"),
    ],
};

/// Remote path mappings.
pub const REMOTE_PATH_MAPPINGS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("host", "Host"),
        col("remotePath", "Remote Path"),
        col("localPath", "Local Path"),
    ],
};

/// One remote path mapping.
pub const REMOTE_PATH_MAPPING: View = View::Fields {
    fields: &[
        ("id", "ID"),
        ("host", "Host"),
        ("remotePath", "Remote Path"),
        ("localPath", "Local Path"),
    ],
};

/// A directory listing: directories and files in separate arrays, so it has
/// no single table.
pub const FILESYSTEM: View = View::JsonOnly;

/// The kind of one path.
pub const FILESYSTEM_TYPE: View = View::Fields {
    fields: &[("type", "Type")],
};

/// Media files at a path.
pub const FILESYSTEM_MEDIA_FILES: View = View::Columns {
    columns: &[
        col("name", "Name"),
        col("relativePath", "Relative Path"),
        col("path", "Path"),
    ],
};

/// Backups.
pub const BACKUPS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("type", "Type"),
        col("size", "Size"),
        col("time", "Time"),
    ],
};

/// The outcome of a restore.
pub const BACKUP_RESTORE: View = View::Fields {
    fields: &[("restartRequired", "Restart Required")],
};

/// Server version and runtime.
pub const SYSTEM_STATUS: View = View::Fields {
    fields: &[
        ("appName", "App"),
        ("instanceName", "Instance"),
        ("version", "Version"),
        ("buildTime", "Built"),
        ("osName", "OS"),
        ("osVersion", "OS Version"),
        ("runtimeVersion", "Runtime"),
        ("startupPath", "Startup Path"),
        ("appData", "App Data"),
        ("databaseType", "Database"),
        ("authentication", "Authentication"),
        ("urlBase", "URL Base"),
        ("startTime", "Started"),
    ],
};

/// Health-check warnings.
pub const HEALTH: View = View::Columns {
    columns: &[
        col("source", "Source"),
        col("type", "Type"),
        col("message", "Message"),
        col("wikiUrl", "Wiki"),
    ],
};

/// Free and total space per mount.
pub const DISK_SPACE: View = View::Columns {
    columns: &[
        col("path", "Path"),
        col("label", "Label"),
        col("freeSpace", "Free"),
        col("totalSpace", "Total"),
    ],
};

/// Whether Radarr answers.
pub const PING: View = View::Fields {
    fields: &[("status", "Status"), ("httpStatus", "HTTP Status")],
};

/// API versions.
pub const API_INFO: View = View::Fields {
    fields: &[("current", "Current"), ("deprecated", "Deprecated")],
};

const TASK_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("name", "Name"),
    col("interval", "Interval"),
    col("lastExecution", "Last Run"),
    col("nextExecution", "Next Run"),
    col("lastDuration", "Duration"),
];

/// Scheduled tasks.
pub const TASKS: View = View::Columns {
    columns: TASK_COLUMNS,
};

/// One scheduled task.
pub const TASK: View = View::Columns {
    columns: TASK_COLUMNS,
};

/// What a restart or shutdown request answered.
pub const LIFECYCLE: View = View::Fields {
    fields: &[
        ("restarting", "Restarting"),
        ("shuttingDown", "Shutting Down"),
    ],
};

/// Available application updates.
pub const UPDATES: View = View::Columns {
    columns: &[
        col("version", "Version"),
        col("branch", "Branch"),
        col("releaseDate", "Released"),
        col("installed", "Installed"),
        col("installable", "Installable"),
        col("latest", "Latest"),
    ],
};

const COMMAND_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("name", "Name"),
    col("status", "Status"),
    col("result", "Result"),
    col("trigger", "Trigger"),
    col("queued", "Queued"),
    col("ended", "Ended"),
    col("message", "Message"),
];

/// Background commands.
pub const COMMANDS: View = View::Columns {
    columns: COMMAND_COLUMNS,
};

/// One background command.
pub const COMMAND: View = View::Columns {
    columns: COMMAND_COLUMNS,
};

/// One page of application log entries.
pub const LOG_PAGE: View = View::Page {
    columns: &[
        col("time", "Time"),
        col("level", "Level"),
        col("logger", "Logger"),
        col("message", "Message"),
    ],
};

/// Log files.
pub const LOG_FILES: View = View::Columns {
    columns: &[
        col("filename", "Filename"),
        col("lastWriteTime", "Last Write"),
    ],
};

/// The text of a log file, printed as is.
pub const LOG_FILE: View = View::Text { key: "content" };

/// Log text read from an application or update log file, optionally cut to
/// its last lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct LogFileContent {
    /// Name of the log file.
    pub filename: String,
    /// Number of lines in the whole file, as counted by [`str::lines`].
    pub total_lines: usize,
    /// Number of lines kept in `content`.
    pub returned_lines: usize,
    /// Whether the tail left out any lines.
    pub truncated: bool,
    /// The file text, or its last lines, line endings included. Bytes that
    /// are not UTF-8 become `U+FFFD`.
    pub content: String,
}

impl LogFileContent {
    /// Creates log content from a file's text, keeping only the last `tail`
    /// lines when given.
    ///
    /// A zero-line tail keeps no text. A tail at least as long as the file
    /// keeps the whole text unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_catalog::views::LogFileContent;
    ///
    /// let log = LogFileContent::new("radarr.txt", "a\nb\nc\n".to_owned(), Some(2));
    /// assert_eq!(log.content, "b\nc\n");
    /// assert_eq!((log.total_lines, log.returned_lines), (3, 2));
    /// assert!(log.truncated);
    /// ```
    #[must_use]
    pub fn new(filename: impl Into<String>, content: String, tail: Option<usize>) -> Self {
        let total_lines = content.lines().count();
        let Some(returned_lines) = tail.filter(|&tail| tail < total_lines) else {
            return Self {
                filename: filename.into(),
                total_lines,
                returned_lines: total_lines,
                truncated: false,
                content,
            };
        };

        let content = if returned_lines == 0 {
            String::new()
        } else {
            let skipped = total_lines.saturating_sub(returned_lines);
            content.split_inclusive('\n').skip(skipped).collect()
        };
        Self {
            filename: filename.into(),
            total_lines,
            returned_lines,
            truncated: true,
            content,
        }
    }
}

#[cfg(test)]
mod tests {
    use radarr_core::models::{MovieResource, ReleaseResource};
    use serde_json::json;

    use super::{LogFileContent, MovieSummary, ReleaseSummary};

    #[test]
    fn a_movie_summary_keeps_the_picking_fields_under_their_wire_keys() {
        let movie: MovieResource = serde_json::from_value(json!({
            "id": 1, "title": "Heat", "year": 1995, "tmdbId": 949, "monitored": true,
            "overview": "long text", "inCinemas": "1995-12-15T00:00:00Z"
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(MovieSummary::from(movie)).unwrap(),
            json!({
                "id": 1, "title": "Heat", "year": 1995, "tmdbId": 949, "monitored": true,
                "inCinemas": "1995-12-15T00:00:00Z"
            })
        );
    }

    #[test]
    fn a_release_summary_names_its_quality() {
        let release: ReleaseResource = serde_json::from_value(json!({
            "guid": "g", "indexerId": 2,
            "quality": { "quality": { "id": 7, "name": "Bluray-1080p" } }
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(ReleaseSummary::from(release)).unwrap(),
            json!({ "guid": "g", "indexerId": 2, "qualityName": "Bluray-1080p" })
        );
    }

    #[test]
    fn a_log_tail_keeps_line_endings_and_counts() {
        for (source, tail, expected, total, returned, truncated) in [
            ("one\ntwo\nthree\n", None, "one\ntwo\nthree\n", 3, 3, false),
            ("one\ntwo\nthree\n", Some(0), "", 3, 0, true),
            ("one\ntwo\nthree\n", Some(2), "two\nthree\n", 3, 2, true),
            (
                "one\ntwo\nthree\n",
                Some(3),
                "one\ntwo\nthree\n",
                3,
                3,
                false,
            ),
            (
                "one\ntwo\nthree\n",
                Some(4),
                "one\ntwo\nthree\n",
                3,
                3,
                false,
            ),
            ("one\ntwo\nthree", Some(1), "three", 3, 1, true),
            ("one\r\ntwo\r\n", Some(1), "two\r\n", 2, 1, true),
            ("", None, "", 0, 0, false),
            ("", Some(0), "", 0, 0, false),
        ] {
            let result = LogFileContent::new("radarr.txt", source.to_owned(), tail);
            assert_eq!(result.content, expected);
            assert_eq!(result.total_lines, total);
            assert_eq!(result.returned_lines, returned);
            assert_eq!(result.truncated, truncated);
        }
    }

    #[test]
    fn log_content_serializes_with_camel_case_keys() {
        let result = LogFileContent::new("radarr.txt", "first\nsecond".to_owned(), Some(1));
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            json!({
                "filename": "radarr.txt", "totalLines": 2, "returnedLines": 1,
                "truncated": true, "content": "second"
            })
        );
    }
}
