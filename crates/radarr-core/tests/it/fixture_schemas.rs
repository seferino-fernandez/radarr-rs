//! Every shared fixture decodes into its model with each key in a typed field,
//! and together the fixtures fill every field of every model.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::fs;

use radarr_core::models::*;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::common::{self, DecodedFields, decoded_fields, fixture};
use crate::model_extra::serde_models;

/// The fields a fixture fills once decoded as the model of its directory.
type Decode = fn(Value) -> DecodedFields;

/// Decodes `body` as a `T`.
#[expect(
    clippy::expect_used,
    reason = "a fixture its model cannot read is broken"
)]
fn decode<T: DeserializeOwned + Debug>(body: Value) -> DecodedFields {
    decoded_fields(&serde_json::from_value::<T>(body).expect("the fixture is its model"))
}

/// The fields of a `body` no model describes: none.
fn unmodeled(_body: Value) -> DecodedFields {
    DecodedFields::default()
}

/// The model each fixture directory holds.
const RESOURCES: &[(&str, Decode)] = &[
    ("alternative_title", decode::<AlternativeTitleResource>),
    ("api_info", decode::<ApiInfoResource>),
    ("auto_tagging", decode::<AutoTaggingResource>),
    ("backup", decode::<BackupResource>),
    ("backup_restore", decode::<BackupRestoreResource>),
    ("blocklist", decode::<BlocklistResource>),
    ("blocklist_list", decode::<Vec<BlocklistResource>>),
    ("blocklist_page", decode::<Page<BlocklistResource>>),
    ("collection", decode::<CollectionResource>),
    ("collection_list", decode::<Vec<CollectionResource>>),
    ("command", decode::<CommandResource>),
    ("command_list", decode::<Vec<CommandResource>>),
    ("credit", decode::<CreditResource>),
    ("custom_filter", decode::<CustomFilterResource>),
    ("custom_format", decode::<CustomFormatResource>),
    ("delay_profile", decode::<DelayProfileResource>),
    ("disk_space", decode::<DiskSpaceResource>),
    ("download_client", decode::<DownloadClientResource>),
    (
        "download_client_config",
        decode::<DownloadClientConfigResource>,
    ),
    (
        "download_client_list",
        decode::<Vec<DownloadClientResource>>,
    ),
    ("exclusion", decode::<ImportListExclusionResource>),
    (
        "exclusion_page",
        decode::<Page<ImportListExclusionResource>>,
    ),
    ("extra_file", decode::<ExtraFileResource>),
    ("filesystem", decode::<FileSystemResult>),
    (
        "filesystem_media_file",
        decode::<FileSystemMediaFileResource>,
    ),
    ("filesystem_type", decode::<FileSystemTypeResource>),
    ("health", decode::<HealthResource>),
    ("history", decode::<HistoryResource>),
    ("history_list", decode::<Vec<HistoryResource>>),
    ("history_page", decode::<Page<HistoryResource>>),
    ("host_config", decode::<HostConfigResource>),
    ("import_list", decode::<ImportListResource>),
    ("import_list_config", decode::<ImportListConfigResource>),
    ("import_list_list", decode::<Vec<ImportListResource>>),
    ("import_list_movie", decode::<ImportListMoviesResource>),
    (
        "import_list_movie_list",
        decode::<Vec<ImportListMoviesResource>>,
    ),
    ("indexer", decode::<IndexerResource>),
    ("indexer_config", decode::<IndexerConfigResource>),
    ("indexer_flag", decode::<IndexerFlagResource>),
    ("indexer_list", decode::<Vec<IndexerResource>>),
    ("language", decode::<LanguageResource>),
    (
        "localization_language",
        decode::<LocalizationLanguageResource>,
    ),
    ("log", decode::<LogResource>),
    ("log_file", decode::<LogFileResource>),
    ("manual_import", decode::<ManualImportResource>),
    (
        "manual_import_reprocess",
        decode::<ManualImportReprocessResource>,
    ),
    (
        "media_management_config",
        decode::<MediaManagementConfigResource>,
    ),
    ("metadata", decode::<MetadataResource>),
    ("metadata_config", decode::<MetadataConfigResource>),
    ("metadata_list", decode::<Vec<MetadataResource>>),
    ("movie", decode::<MovieResource>),
    ("movie_file", decode::<MovieFileResource>),
    ("movie_list", decode::<Vec<MovieResource>>),
    ("movie_page", decode::<Page<MovieResource>>),
    ("naming_config", decode::<NamingConfigResource>),
    ("naming_example", decode::<NamingExampleResource>),
    ("notification", decode::<NotificationResource>),
    ("notification_list", decode::<Vec<NotificationResource>>),
    ("parse", decode::<ParseResource>),
    ("ping", decode::<PingResource>),
    ("quality_definition", decode::<QualityDefinitionResource>),
    (
        "quality_definition_limits",
        decode::<QualityDefinitionLimitsResource>,
    ),
    (
        "quality_definition_list",
        decode::<Vec<QualityDefinitionResource>>,
    ),
    ("quality_profile", decode::<QualityProfileResource>),
    ("queue", decode::<QueueResource>),
    ("queue_page", decode::<Page<QueueResource>>),
    ("queue_status", decode::<QueueStatusResource>),
    ("release", decode::<ReleaseResource>),
    ("release_list", decode::<Vec<ReleaseResource>>),
    ("release_profile", decode::<ReleaseProfileResource>),
    ("remote_path_mapping", decode::<RemotePathMappingResource>),
    (
        "remote_path_mapping_list",
        decode::<Vec<RemotePathMappingResource>>,
    ),
    ("rename_movie", decode::<RenameMovieResource>),
    ("root_folder", decode::<RootFolderResource>),
    ("system_restart", decode::<SystemRestartResource>),
    ("system_shutdown", decode::<SystemShutdownResource>),
    ("system_status", decode::<SystemResource>),
    ("tag", decode::<TagResource>),
    ("tag_details", decode::<TagDetailsResource>),
    ("tag_list", decode::<Vec<TagResource>>),
    ("task", decode::<TaskResource>),
    ("ui_config", decode::<UiConfigResource>),
    ("update", decode::<UpdateResource>),
    // The templates of any provider kind, and the results of a provider test,
    // which no model describes.
    ("provider_schema", unmodeled),
    ("provider_test", unmodeled),
    ("provider_test_all", unmodeled),
    ("provider_test_all_list", unmodeled),
];

/// Models that are only sent to Radarr, so no response fixture holds them.
const REQUEST_ONLY: &[&str] = &[
    "BlocklistBulkResource",
    "CollectionUpdateResource",
    "CustomFormatBulkResource",
    "DownloadClientBulkResource",
    "ImportListBulkResource",
    "ImportListExclusionBulkResource",
    "IndexerBulkResource",
    "ManualImportFile",
    "MovieEditorResource",
    "MovieFileListResource",
    "QueueBulkResource",
];

/// Each fixture and the fields it fills.
#[expect(clippy::panic, reason = "a fixture without a model is a broken test")]
fn decoded_fixtures() -> Vec<(String, DecodedFields)> {
    let models: BTreeMap<&str, Decode> = RESOURCES.iter().copied().collect();
    fixture_names()
        .into_iter()
        .map(|name| {
            let directory = name.split('/').next().unwrap_or_default();
            let decode = models
                .get(directory)
                .unwrap_or_else(|| panic!("no model is listed for the fixture {name}"));
            let decoded = decode(fixture(&name));
            (name, decoded)
        })
        .collect()
}

/// Every `<resource>/<case>` fixture under the fixture root.
#[expect(
    clippy::expect_used,
    reason = "the fixture tree is checked in and readable, with UTF-8 names"
)]
fn fixture_names() -> Vec<String> {
    let mut names = Vec::new();
    for resource in fs::read_dir(common::fixture_root()).expect("read the fixture root") {
        let resource = resource.expect("read a fixture directory");
        if !resource.path().is_dir() {
            continue;
        }
        let directory = resource.file_name().to_string_lossy().into_owned();
        for case in fs::read_dir(resource.path()).expect("read a fixture directory") {
            let case = case.expect("read a fixture file").path();
            assert_eq!(
                case.extension().and_then(|extension| extension.to_str()),
                Some("json"),
                "{} is not a .json fixture",
                case.display()
            );
            let stem = case
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a UTF-8 fixture name");
            names.push(format!("{directory}/{stem}"));
        }
    }
    names.sort();
    names
}

#[test]
fn an_unknown_key_is_reported_with_its_model() {
    let page = decode::<Page<QueueResource>>(json!({
        "futureTop": 1,
        "records": [{ "movie": { "title": "Heat", "futureInner": [] } }]
    }));
    assert_eq!(
        page.leftover,
        ["MovieResource.futureInner", "Page.futureTop"]
    );
    let host = decode::<HostConfigResource>(json!({ "port": 7878, "futurePort": 1 }));
    assert_eq!(host.leftover, ["HostConfigResource.futurePort"]);
}

#[test]
fn every_fixture_key_has_a_model_field() {
    let leftover: Vec<String> = decoded_fixtures()
        .into_iter()
        .flat_map(|(name, decoded)| {
            decoded
                .leftover
                .into_iter()
                .map(move |key| format!("{name}: {key}"))
        })
        .collect();
    assert_eq!(
        leftover,
        ["filesystem_type/folder_unknown_field: FileSystemTypeResource.futureField"]
    );
}

#[test]
fn the_fixtures_fill_every_field_of_every_response_model() {
    let mut fields: BTreeMap<String, bool> = BTreeMap::new();
    for (_, decoded) in decoded_fixtures() {
        for (field, filled) in decoded.fields {
            *fields.entry(field).or_default() |= filled;
        }
    }

    let empty: Vec<&String> = fields
        .iter()
        .filter(|(_, filled)| !**filled)
        .map(|(field, _)| field)
        .collect();
    assert_eq!(empty, [] as [&String; 0], "no fixture fills these fields");

    let mut filled: BTreeMap<&str, usize> = BTreeMap::new();
    for model in fields.keys().filter_map(|field| field.split('.').next()) {
        *filled.entry(model).or_default() += 1;
    }
    let models = serde_models();
    let declared: BTreeMap<&str, usize> = models
        .iter()
        .map(|(model, source)| (model.as_str(), source.matches("\n    pub ").count() - 1))
        .filter(|(model, _)| !REQUEST_ONLY.contains(model))
        .collect();
    assert_eq!(filled, declared, "the fields of each model but `extra`");
}
