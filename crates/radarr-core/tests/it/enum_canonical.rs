//! Every `open` and `request` string enum in `radarr_core::models` reads and
//! writes the wire values it knows as named variants, whichever way a value
//! comes in: JSON, `FromStr` or `From<String>`.
//!
//! It keeps a value it does not know verbatim in `Other`, so a newer Radarr
//! never fails a whole response. Only `FromStr` on a `request` enum, whose
//! values the caller sends, rejects an unknown value.
//!
//! The wire values are written out here instead of read from the definitions,
//! so a changed spelling in a definition fails its test.

use radarr_core::models::*;
use serde_json::json;

/// A wire value no known Radarr release sends.
const UNKNOWN: &str = "someFutureValue";

/// One test per enum: every known wire value reads as its variant and writes
/// back the same, and [`UNKNOWN`] lands in `Other` verbatim, except that
/// `FromStr` rejects it for a `request` enum.
macro_rules! canonical {
    ($($test:ident: $form:ident $enum:ident { $($wire:literal => $variant:ident,)+ })+) => {
        $(
            #[test]
            fn $test() {
                for (wire, expected) in [$(($wire, $enum::$variant)),+] {
                    let decoded: $enum = serde_json::from_value(json!(wire)).unwrap();
                    assert_eq!(decoded, expected, "JSON of {wire:?}");
                    assert_eq!(wire.parse::<$enum>().unwrap(), expected, "FromStr of {wire:?}");
                    assert_eq!($enum::from(wire.to_string()), expected, "From of {wire:?}");
                    assert_eq!(json!(expected), json!(wire));
                    assert_eq!(expected.to_string(), wire);
                    assert_eq!(expected.as_str(), wire);
                }

                let unknown = $enum::Other(UNKNOWN.to_string());
                let decoded: $enum = serde_json::from_value(json!(UNKNOWN)).unwrap();
                assert_eq!(decoded, unknown);
                let parsed = UNKNOWN.parse::<$enum>().ok();
                if stringify!($form) == "open" {
                    assert_eq!(parsed, Some(unknown.clone()));
                } else {
                    assert_eq!(parsed, None);
                }
                assert_eq!($enum::from(UNKNOWN.to_string()), unknown);
                assert_eq!(json!(unknown), json!(UNKNOWN));
                assert_eq!(unknown.to_string(), UNKNOWN);
                assert_eq!(unknown.as_str(), UNKNOWN);
            }
        )+
    };
}

#[test]
fn matching_is_case_sensitive() {
    assert_eq!(
        MovieStatusType::from("Released".to_string()),
        MovieStatusType::Other("Released".to_string())
    );
    let Ok(parsed) = "inCINEMAS".parse::<MovieStatusType>();
    assert_eq!(parsed, MovieStatusType::Other("inCINEMAS".to_string()));
}

canonical! {
    add_movie_method: request AddMovieMethod {
        "manual" => Manual,
        "list" => List,
        "collection" => Collection,
    }
    apply_tags: request ApplyTags {
        "add" => Add,
        "remove" => Remove,
        "replace" => Replace,
    }
    authentication_required_type: open AuthenticationRequiredType {
        "enabled" => Enabled,
        "disabledForLocalAddresses" => DisabledForLocalAddresses,
        "disabledForLocalhost" => DisabledForLocalhost,
    }
    authentication_type: open AuthenticationType {
        "none" => None,
        "basic" => Basic,
        "forms" => Forms,
        "external" => External,
        "oidc" => Oidc,
    }
    backup_type: open BackupType {
        "scheduled" => Scheduled,
        "manual" => Manual,
        "update" => Update,
    }
    calendar_release_type: open CalendarReleaseType {
        "cinemaRelease" => CinemaRelease,
        "digitalRelease" => DigitalRelease,
        "physicalRelease" => PhysicalRelease,
    }
    certificate_validation_type: open CertificateValidationType {
        "enabled" => Enabled,
        "disabledForLocalAddresses" => DisabledForLocalAddresses,
        "disabled" => Disabled,
    }
    colon_replacement_format: request ColonReplacementFormat {
        "delete" => Delete,
        "dash" => Dash,
        "spaceDash" => SpaceDash,
        "spaceDashSpace" => SpaceDashSpace,
        "smart" => Smart,
    }
    command_priority: open CommandPriority {
        "normal" => Normal,
        "high" => High,
        "low" => Low,
    }
    command_result: open CommandResult {
        "unknown" => Unknown,
        "successful" => Successful,
        "unsuccessful" => Unsuccessful,
    }
    command_status: open CommandStatus {
        "queued" => Queued,
        "started" => Started,
        "completed" => Completed,
        "failed" => Failed,
        "aborted" => Aborted,
        "cancelled" => Cancelled,
        "orphaned" => Orphaned,
    }
    command_trigger: open CommandTrigger {
        "unspecified" => Unspecified,
        "manual" => Manual,
        "scheduled" => Scheduled,
    }
    credit_type: open CreditType {
        "cast" => Cast,
        "crew" => Crew,
    }
    database_type: open DatabaseType {
        "sqLite" => SqLite,
        "postgreSQL" => PostgreSql,
    }
    download_protocol: request DownloadProtocol {
        "unknown" => Unknown,
        "usenet" => Usenet,
        "torrent" => Torrent,
    }
    extra_file_type: open ExtraFileType {
        "subtitle" => Subtitle,
        "metadata" => Metadata,
        "other" => OtherFile,
    }
    file_date_type: open FileDateType {
        "none" => None,
        "cinemas" => Cinemas,
        "release" => Release,
    }
    file_system_entity_type: open FileSystemEntityType {
        "parent" => Parent,
        "drive" => Drive,
        "folder" => Folder,
        "file" => File,
    }
    health_check_result: open HealthCheckResult {
        "ok" => Ok,
        "notice" => Notice,
        "warning" => Warning,
        "error" => Error,
    }
    import_list_type: open ImportListType {
        "program" => Program,
        "tmdb" => Tmdb,
        "trakt" => Trakt,
        "plex" => Plex,
        "simkl" => Simkl,
        "other" => OtherList,
        "advanced" => Advanced,
    }
    media_cover_types: open MediaCoverTypes {
        "unknown" => Unknown,
        "poster" => Poster,
        "banner" => Banner,
        "fanart" => Fanart,
        "screenshot" => Screenshot,
        "headshot" => Headshot,
        "clearlogo" => Clearlogo,
    }
    modifier: open Modifier {
        "none" => None,
        "regional" => Regional,
        "screener" => Screener,
        "rawhd" => Rawhd,
        "brdisk" => Brdisk,
        "remux" => Remux,
    }
    monitor_types: request MonitorTypes {
        "movieOnly" => MovieOnly,
        "movieAndCollection" => MovieAndCollection,
        "none" => None,
    }
    movie_history_event_type: request MovieHistoryEventType {
        "unknown" => Unknown,
        "grabbed" => Grabbed,
        "downloadFolderImported" => DownloadFolderImported,
        "downloadFailed" => DownloadFailed,
        "movieFileDeleted" => MovieFileDeleted,
        "movieFolderImported" => MovieFolderImported,
        "movieFileRenamed" => MovieFileRenamed,
        "downloadIgnored" => DownloadIgnored,
    }
    movie_runtime_format_type: open MovieRuntimeFormatType {
        "hoursMinutes" => HoursMinutes,
        "minutes" => Minutes,
    }
    movie_status_type: open MovieStatusType {
        "tba" => Tba,
        "announced" => Announced,
        "inCinemas" => InCinemas,
        "released" => Released,
        "deleted" => Deleted,
    }
    privacy_level: open PrivacyLevel {
        "normal" => Normal,
        "password" => Password,
        "apiKey" => ApiKey,
        "userName" => UserName,
    }
    proper_download_types: open ProperDownloadTypes {
        "preferAndUpgrade" => PreferAndUpgrade,
        "doNotUpgrade" => DoNotUpgrade,
        "doNotPrefer" => DoNotPrefer,
    }
    provider_message_type: open ProviderMessageType {
        "info" => Info,
        "warning" => Warning,
        "error" => Error,
    }
    proxy_type: open ProxyType {
        "http" => Http,
        "socks4" => Socks4,
        "socks5" => Socks5,
    }
    quality_source: open QualitySource {
        "unknown" => Unknown,
        "cam" => Cam,
        "telesync" => Telesync,
        "telecine" => Telecine,
        "workprint" => Workprint,
        "dvd" => Dvd,
        "tv" => Tv,
        "webdl" => Webdl,
        "webrip" => Webrip,
        "bluray" => Bluray,
    }
    queue_status: request QueueStatus {
        "unknown" => Unknown,
        "queued" => Queued,
        "paused" => Paused,
        "downloading" => Downloading,
        "completed" => Completed,
        "failed" => Failed,
        "warning" => Warning,
        "delay" => Delay,
        "downloadClientUnavailable" => DownloadClientUnavailable,
        "fallback" => Fallback,
    }
    rating_type: open RatingType {
        "user" => User,
        "critic" => Critic,
    }
    rejection_type: open RejectionType {
        "permanent" => Permanent,
        "temporary" => Temporary,
    }
    rescan_after_refresh_type: open RescanAfterRefreshType {
        "always" => Always,
        "afterManual" => AfterManual,
        "never" => Never,
    }
    runtime_mode: open RuntimeMode {
        "console" => Console,
        "service" => Service,
        "tray" => Tray,
    }
    sort_direction: request SortDirection {
        "default" => Default,
        "ascending" => Ascending,
        "descending" => Descending,
    }
    source_type: open SourceType {
        "tmdb" => Tmdb,
        "mappings" => Mappings,
        "user" => User,
        "indexer" => Indexer,
    }
    tmdb_country_code: open TmdbCountryCode {
        "au" => Au,
        "br" => Br,
        "ca" => Ca,
        "fr" => Fr,
        "de" => De,
        "gb" => Gb,
        "in" => In,
        "ie" => Ie,
        "it" => It,
        "nz" => Nz,
        "ro" => Ro,
        "es" => Es,
        "us" => Us,
    }
    tracked_download_state: open TrackedDownloadState {
        "downloading" => Downloading,
        "importBlocked" => ImportBlocked,
        "importPending" => ImportPending,
        "importing" => Importing,
        "imported" => Imported,
        "failedPending" => FailedPending,
        "failed" => Failed,
        "ignored" => Ignored,
    }
    tracked_download_status: open TrackedDownloadStatus {
        "ok" => Ok,
        "warning" => Warning,
        "error" => Error,
    }
    update_mechanism: open UpdateMechanism {
        "builtIn" => BuiltIn,
        "script" => Script,
        "external" => External,
        "apt" => Apt,
        "docker" => Docker,
    }
}
