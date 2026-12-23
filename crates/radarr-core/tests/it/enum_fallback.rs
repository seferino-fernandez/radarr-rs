//! Every upstream string enum in `radarr_core::models` keeps the wire values it
//! knows as named variants and preserves any value it does not know in
//! `Other`, so a newer Radarr never fails a whole response.

use std::fmt::{Debug, Display};

use radarr_core::models::{
    AddMovieMethod, ApplyTags, AuthenticationRequiredType, AuthenticationType, BackupType,
    CalendarReleaseType, CertificateValidationType, ColonReplacementFormat, CommandPriority,
    CommandResult, CommandStatus, CommandTrigger, CreditType, DatabaseType, DownloadProtocol,
    ExtraFileType, FileDateType, FileSystemEntityType, HealthCheckResult, ImportListType,
    MediaCoverTypes, Modifier, MonitorTypes, MovieHistoryEventType, MovieRuntimeFormatType,
    MovieStatusType, PrivacyLevel, ProperDownloadTypes, ProviderMessageType, ProxyType,
    QualitySource, QueueStatus, RatingType, RejectionType, RescanAfterRefreshType, RuntimeMode,
    SortDirection, SourceType, TmdbCountryCode, TrackedDownloadState, TrackedDownloadStatus,
    UpdateMechanism,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A wire value no known Radarr release sends.
const UNKNOWN: &str = "someFutureValue";

/// Asserts each `(wire, expected)` pair deserializes to `expected` (never the
/// fallback), serializes back to the same JSON string and `Display`s as
/// `wire`; then asserts [`UNKNOWN`] lands in `unrecognized` and round-trips
/// verbatim.
#[expect(
    clippy::unwrap_used,
    reason = "a JSON string always decodes into and serializes from an open enum"
)]
fn assert_round_trips<T>(known: &[(&str, T)], unrecognized: &T)
where
    T: Serialize + DeserializeOwned + Display + Debug + PartialEq,
{
    for (wire, expected) in known {
        let json = serde_json::Value::String((*wire).to_string());
        let parsed: T = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(&parsed, expected, "wire value {wire:?}");
        assert!(
            !format!("{parsed:?}").starts_with("Other("),
            "known wire value {wire:?} fell back to {parsed:?}"
        );
        assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
        assert_eq!(parsed.to_string(), *wire);
    }

    let json = serde_json::Value::String(UNKNOWN.to_string());
    let parsed: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(&parsed, unrecognized);
    assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
    assert_eq!(parsed.to_string(), UNKNOWN);
}

#[test]
fn oidc_parses_as_a_known_authentication_type() {
    let parsed: AuthenticationType = serde_json::from_str("\"oidc\"").unwrap();
    assert_eq!(parsed, AuthenticationType::Oidc);
    assert_eq!(serde_json::to_string(&parsed).unwrap(), "\"oidc\"");
    assert_eq!(parsed.to_string(), "oidc");
}

#[test]
fn disabled_for_localhost_parses_as_a_known_authentication_required_type() {
    let parsed: AuthenticationRequiredType =
        serde_json::from_str("\"disabledForLocalhost\"").unwrap();
    assert_eq!(parsed, AuthenticationRequiredType::DisabledForLocalhost);
    assert_eq!(
        serde_json::to_string(&parsed).unwrap(),
        "\"disabledForLocalhost\""
    );
    assert_eq!(parsed.to_string(), "disabledForLocalhost");
}

#[test]
fn add_movie_method_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("manual", AddMovieMethod::Manual),
            ("list", AddMovieMethod::List),
            ("collection", AddMovieMethod::Collection),
        ],
        &AddMovieMethod::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn apply_tags_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("add", ApplyTags::Add),
            ("remove", ApplyTags::Remove),
            ("replace", ApplyTags::Replace),
        ],
        &ApplyTags::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn authentication_required_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("enabled", AuthenticationRequiredType::Enabled),
            (
                "disabledForLocalAddresses",
                AuthenticationRequiredType::DisabledForLocalAddresses,
            ),
            (
                "disabledForLocalhost",
                AuthenticationRequiredType::DisabledForLocalhost,
            ),
        ],
        &AuthenticationRequiredType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn authentication_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("none", AuthenticationType::None),
            ("basic", AuthenticationType::Basic),
            ("forms", AuthenticationType::Forms),
            ("external", AuthenticationType::External),
            ("oidc", AuthenticationType::Oidc),
        ],
        &AuthenticationType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn backup_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("scheduled", BackupType::Scheduled),
            ("manual", BackupType::Manual),
            ("update", BackupType::Update),
        ],
        &BackupType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn calendar_release_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("cinemaRelease", CalendarReleaseType::CinemaRelease),
            ("digitalRelease", CalendarReleaseType::DigitalRelease),
            ("physicalRelease", CalendarReleaseType::PhysicalRelease),
        ],
        &CalendarReleaseType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn certificate_validation_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("enabled", CertificateValidationType::Enabled),
            (
                "disabledForLocalAddresses",
                CertificateValidationType::DisabledForLocalAddresses,
            ),
            ("disabled", CertificateValidationType::Disabled),
        ],
        &CertificateValidationType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn colon_replacement_format_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("delete", ColonReplacementFormat::Delete),
            ("dash", ColonReplacementFormat::Dash),
            ("spaceDash", ColonReplacementFormat::SpaceDash),
            ("spaceDashSpace", ColonReplacementFormat::SpaceDashSpace),
            ("smart", ColonReplacementFormat::Smart),
        ],
        &ColonReplacementFormat::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn command_priority_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("normal", CommandPriority::Normal),
            ("high", CommandPriority::High),
            ("low", CommandPriority::Low),
        ],
        &CommandPriority::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn command_result_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", CommandResult::Unknown),
            ("successful", CommandResult::Successful),
            ("unsuccessful", CommandResult::Unsuccessful),
        ],
        &CommandResult::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn command_status_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("queued", CommandStatus::Queued),
            ("started", CommandStatus::Started),
            ("completed", CommandStatus::Completed),
            ("failed", CommandStatus::Failed),
            ("aborted", CommandStatus::Aborted),
            ("cancelled", CommandStatus::Cancelled),
            ("orphaned", CommandStatus::Orphaned),
        ],
        &CommandStatus::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn command_trigger_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unspecified", CommandTrigger::Unspecified),
            ("manual", CommandTrigger::Manual),
            ("scheduled", CommandTrigger::Scheduled),
        ],
        &CommandTrigger::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn credit_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[("cast", CreditType::Cast), ("crew", CreditType::Crew)],
        &CreditType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn database_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("sqLite", DatabaseType::SqLite),
            ("postgreSQL", DatabaseType::PostgreSql),
        ],
        &DatabaseType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn download_protocol_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", DownloadProtocol::Unknown),
            ("usenet", DownloadProtocol::Usenet),
            ("torrent", DownloadProtocol::Torrent),
        ],
        &DownloadProtocol::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn extra_file_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("subtitle", ExtraFileType::Subtitle),
            ("metadata", ExtraFileType::Metadata),
            ("other", ExtraFileType::OtherFile),
        ],
        &ExtraFileType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn file_date_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("none", FileDateType::None),
            ("cinemas", FileDateType::Cinemas),
            ("release", FileDateType::Release),
        ],
        &FileDateType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn health_check_result_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("ok", HealthCheckResult::Ok),
            ("notice", HealthCheckResult::Notice),
            ("warning", HealthCheckResult::Warning),
            ("error", HealthCheckResult::Error),
        ],
        &HealthCheckResult::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn import_list_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("program", ImportListType::Program),
            ("tmdb", ImportListType::Tmdb),
            ("trakt", ImportListType::Trakt),
            ("plex", ImportListType::Plex),
            ("simkl", ImportListType::Simkl),
            ("other", ImportListType::OtherList),
            ("advanced", ImportListType::Advanced),
        ],
        &ImportListType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn media_cover_types_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", MediaCoverTypes::Unknown),
            ("poster", MediaCoverTypes::Poster),
            ("banner", MediaCoverTypes::Banner),
            ("fanart", MediaCoverTypes::Fanart),
            ("screenshot", MediaCoverTypes::Screenshot),
            ("headshot", MediaCoverTypes::Headshot),
            ("clearlogo", MediaCoverTypes::Clearlogo),
        ],
        &MediaCoverTypes::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn modifier_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("none", Modifier::None),
            ("regional", Modifier::Regional),
            ("screener", Modifier::Screener),
            ("rawhd", Modifier::Rawhd),
            ("brdisk", Modifier::Brdisk),
            ("remux", Modifier::Remux),
        ],
        &Modifier::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn monitor_types_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("movieOnly", MonitorTypes::MovieOnly),
            ("movieAndCollection", MonitorTypes::MovieAndCollection),
            ("none", MonitorTypes::None),
        ],
        &MonitorTypes::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn movie_history_event_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", MovieHistoryEventType::Unknown),
            ("grabbed", MovieHistoryEventType::Grabbed),
            (
                "downloadFolderImported",
                MovieHistoryEventType::DownloadFolderImported,
            ),
            ("downloadFailed", MovieHistoryEventType::DownloadFailed),
            ("movieFileDeleted", MovieHistoryEventType::MovieFileDeleted),
            (
                "movieFolderImported",
                MovieHistoryEventType::MovieFolderImported,
            ),
            ("movieFileRenamed", MovieHistoryEventType::MovieFileRenamed),
            ("downloadIgnored", MovieHistoryEventType::DownloadIgnored),
        ],
        &MovieHistoryEventType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn movie_runtime_format_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("hoursMinutes", MovieRuntimeFormatType::HoursMinutes),
            ("minutes", MovieRuntimeFormatType::Minutes),
        ],
        &MovieRuntimeFormatType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn movie_status_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("tba", MovieStatusType::Tba),
            ("announced", MovieStatusType::Announced),
            ("inCinemas", MovieStatusType::InCinemas),
            ("released", MovieStatusType::Released),
            ("deleted", MovieStatusType::Deleted),
        ],
        &MovieStatusType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn privacy_level_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("normal", PrivacyLevel::Normal),
            ("password", PrivacyLevel::Password),
            ("apiKey", PrivacyLevel::ApiKey),
            ("userName", PrivacyLevel::UserName),
        ],
        &PrivacyLevel::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn proper_download_types_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("preferAndUpgrade", ProperDownloadTypes::PreferAndUpgrade),
            ("doNotUpgrade", ProperDownloadTypes::DoNotUpgrade),
            ("doNotPrefer", ProperDownloadTypes::DoNotPrefer),
        ],
        &ProperDownloadTypes::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn provider_message_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("info", ProviderMessageType::Info),
            ("warning", ProviderMessageType::Warning),
            ("error", ProviderMessageType::Error),
        ],
        &ProviderMessageType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn proxy_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("http", ProxyType::Http),
            ("socks4", ProxyType::Socks4),
            ("socks5", ProxyType::Socks5),
        ],
        &ProxyType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn quality_source_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", QualitySource::Unknown),
            ("cam", QualitySource::Cam),
            ("telesync", QualitySource::Telesync),
            ("telecine", QualitySource::Telecine),
            ("workprint", QualitySource::Workprint),
            ("dvd", QualitySource::Dvd),
            ("tv", QualitySource::Tv),
            ("webdl", QualitySource::Webdl),
            ("webrip", QualitySource::Webrip),
            ("bluray", QualitySource::Bluray),
        ],
        &QualitySource::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn queue_status_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", QueueStatus::Unknown),
            ("queued", QueueStatus::Queued),
            ("paused", QueueStatus::Paused),
            ("downloading", QueueStatus::Downloading),
            ("completed", QueueStatus::Completed),
            ("failed", QueueStatus::Failed),
            ("warning", QueueStatus::Warning),
            ("delay", QueueStatus::Delay),
            (
                "downloadClientUnavailable",
                QueueStatus::DownloadClientUnavailable,
            ),
            ("fallback", QueueStatus::Fallback),
        ],
        &QueueStatus::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn rating_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[("user", RatingType::User), ("critic", RatingType::Critic)],
        &RatingType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn rejection_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("permanent", RejectionType::Permanent),
            ("temporary", RejectionType::Temporary),
        ],
        &RejectionType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn rescan_after_refresh_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("always", RescanAfterRefreshType::Always),
            ("afterManual", RescanAfterRefreshType::AfterManual),
            ("never", RescanAfterRefreshType::Never),
        ],
        &RescanAfterRefreshType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn runtime_mode_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("console", RuntimeMode::Console),
            ("service", RuntimeMode::Service),
            ("tray", RuntimeMode::Tray),
        ],
        &RuntimeMode::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn sort_direction_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("default", SortDirection::Default),
            ("ascending", SortDirection::Ascending),
            ("descending", SortDirection::Descending),
        ],
        &SortDirection::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn source_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("tmdb", SourceType::Tmdb),
            ("mappings", SourceType::Mappings),
            ("user", SourceType::User),
            ("indexer", SourceType::Indexer),
        ],
        &SourceType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn tmdb_country_code_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("au", TmdbCountryCode::Au),
            ("br", TmdbCountryCode::Br),
            ("ca", TmdbCountryCode::Ca),
            ("fr", TmdbCountryCode::Fr),
            ("de", TmdbCountryCode::De),
            ("gb", TmdbCountryCode::Gb),
            ("in", TmdbCountryCode::In),
            ("ie", TmdbCountryCode::Ie),
            ("it", TmdbCountryCode::It),
            ("nz", TmdbCountryCode::Nz),
            ("ro", TmdbCountryCode::Ro),
            ("es", TmdbCountryCode::Es),
            ("us", TmdbCountryCode::Us),
        ],
        &TmdbCountryCode::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn tracked_download_state_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("downloading", TrackedDownloadState::Downloading),
            ("importBlocked", TrackedDownloadState::ImportBlocked),
            ("importPending", TrackedDownloadState::ImportPending),
            ("importing", TrackedDownloadState::Importing),
            ("imported", TrackedDownloadState::Imported),
            ("failedPending", TrackedDownloadState::FailedPending),
            ("failed", TrackedDownloadState::Failed),
            ("ignored", TrackedDownloadState::Ignored),
        ],
        &TrackedDownloadState::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn tracked_download_status_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("ok", TrackedDownloadStatus::Ok),
            ("warning", TrackedDownloadStatus::Warning),
            ("error", TrackedDownloadStatus::Error),
        ],
        &TrackedDownloadStatus::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn update_mechanism_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("builtIn", UpdateMechanism::BuiltIn),
            ("script", UpdateMechanism::Script),
            ("external", UpdateMechanism::External),
            ("apt", UpdateMechanism::Apt),
            ("docker", UpdateMechanism::Docker),
        ],
        &UpdateMechanism::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn filesystem_entity_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("parent", FileSystemEntityType::Parent),
            ("drive", FileSystemEntityType::Drive),
            ("folder", FileSystemEntityType::Folder),
            ("file", FileSystemEntityType::File),
        ],
        &FileSystemEntityType::Other(UNKNOWN.to_string()),
    );
}
