//! `check` refuses what `call` would refuse without sending a request, so
//! nobody is asked to confirm a call that cannot run.

use std::path::Path;

use radarr_catalog::ops::commands::{self, ManualImport};
use radarr_catalog::ops::history::{self, ListHistory};
use radarr_catalog::ops::movies::{self, DeleteMovies};
use radarr_catalog::ops::providers::{BulkDelete, BulkEdit, ProviderEdit};
use radarr_catalog::ops::queue::{self, RemoveQueueItems};
use radarr_catalog::ops::{
    backups, collections, custom_formats, exclusions, movie_files, settings,
};
use radarr_catalog::{Operation, Visitor, visit};
use radarr_core::client::{
    AddImportExclusion, DeleteFiles, IncludeWhenRenaming, MovieFileQuery, QueueRemoval,
};
use radarr_core::models::{
    CollectionUpdateResource, HostConfigResource, ImportMode, ManualImportFile,
    MovieEditorResource, MovieHistoryEventType,
};
use radarr_core::providers::{DownloadClient, ImportList, Indexer};
use serde_json::json;

use crate::common::{self, id};

/// The operations a person confirms whose `call` can refuse parameters. The
/// tests below run each of them; the merged `bulk_delete_providers` runs those
/// of its kinds.
const CAN_REFUSE: [&str; 14] = [
    "bulk_delete_custom_formats",
    "bulk_delete_download_clients",
    "bulk_delete_exclusions",
    "bulk_delete_import_lists",
    "bulk_delete_indexers",
    "bulk_delete_movie_files",
    "bulk_delete_movies",
    "bulk_delete_providers",
    "bulk_edit_movies",
    "commit_manual_import",
    "remove_queue_items",
    "restore_backup_archive",
    "run_command",
    "set_host_config",
];

/// The operations a person confirms that take nothing, or one typed id with
/// options, so there is nothing for `call` to refuse.
const NOTHING_TO_REFUSE: [&str; 23] = [
    "clear_blocklist",
    "delete_auto_tagging",
    "delete_backup",
    "delete_custom_format",
    "delete_delay_profile",
    "delete_download_client",
    "delete_exclusion",
    "delete_import_list",
    "delete_indexer",
    "delete_metadata_consumer",
    "delete_movie",
    "delete_movie_file",
    "delete_notification",
    "delete_provider",
    "delete_quality_profile",
    "delete_release_profile",
    "delete_remote_path_mapping",
    "delete_root_folder",
    "delete_tag",
    "remove_blocklist_item",
    "restart_server",
    "restore_backup",
    "shutdown_server",
];

#[test]
fn every_operation_a_person_confirms_is_accounted_for() {
    struct Confirmed(Vec<&'static str>);
    impl Visitor for Confirmed {
        fn operation<O: Operation>(&mut self) {
            if O::SPEC.policy.needs_confirmation() {
                self.0.push(O::SPEC.name);
            }
        }
    }
    let mut confirmed = Confirmed(Vec::new());
    visit(&mut confirmed);
    confirmed.0.sort_unstable();

    let mut listed = [&CAN_REFUSE[..], &NOTHING_TO_REFUSE[..]].concat();
    listed.sort_unstable();
    assert_eq!(confirmed.0, listed);
}

/// Asserts that `O::check` refuses each of `calls` if and only if `O::call`
/// fails without sending a request. Returns the indexes of those it refuses.
async fn refused_alike<O: Operation>(calls: impl IntoIterator<Item = O::Params>) -> Vec<usize> {
    let name = O::SPEC.name;
    let mut refused = Vec::new();
    for (index, params) in calls.into_iter().enumerate() {
        let (server, client) = common::start();
        let checked = O::check(&params);
        // Nothing is registered, so a request that is sent fails too.
        let error = O::call(&client, params).await.err();
        if common::received(&server).is_empty() {
            let error = error.map(|error| error.to_string());
            assert!(
                checked.is_err(),
                "{name} call {index}: check let through what call refuses: {error:?}"
            );
            refused.push(index);
        } else {
            assert!(checked.is_ok(), "{name} call {index}: {checked:?}");
        }
    }
    refused
}

#[tokio::test]
async fn an_operation_over_many_ids_refuses_none() {
    let deletion = |ids| DeleteMovies {
        ids,
        delete_files: DeleteFiles::Keep,
        add_import_exclusion: AddImportExclusion::No,
    };
    let removal = |ids| RemoveQueueItems {
        ids,
        removal: QueueRemoval::default(),
    };
    for refused in [
        refused_alike::<movies::BulkDelete>([deletion(vec![]), deletion(vec![id(1)])]).await,
        refused_alike::<movies::RenamePreview>([vec![], vec![id(1)]]).await,
        refused_alike::<movie_files::BulkDelete>([vec![], vec![id(1)]]).await,
        refused_alike::<queue::Delete>([removal(vec![]), removal(vec![id(1)])]).await,
        refused_alike::<queue::Grab>([vec![], vec![id(1)]]).await,
        refused_alike::<exclusions::BulkDelete>([vec![], vec![id(1)]]).await,
        refused_alike::<custom_formats::BulkDelete>([vec![], vec![id(1)]]).await,
        refused_alike::<custom_formats::BulkEdit>([
            (vec![], IncludeWhenRenaming::Yes),
            (vec![id(1)], IncludeWhenRenaming::Yes),
        ])
        .await,
        refused_alike::<commands::SearchMovies>([vec![], vec![id(1)]]).await,
        refused_alike::<BulkDelete<Indexer>>([vec![], vec![id(1)]]).await,
        refused_alike::<BulkDelete<DownloadClient>>([vec![], vec![id(1)]]).await,
        refused_alike::<BulkDelete<ImportList>>([vec![], vec![id(1)]]).await,
    ] {
        assert_eq!(refused, [0]);
    }
}

#[tokio::test]
async fn a_bulk_edit_refuses_no_ids_no_change_and_half_a_tag_change() {
    let movies = |ids: Vec<i32>, monitored, tags: Option<Vec<i32>>| MovieEditorResource {
        movie_ids: Some(ids.into_iter().map(id).collect()),
        monitored,
        tags: tags.map(|tags| tags.into_iter().map(id).collect()),
        ..MovieEditorResource::default()
    };
    let refused = refused_alike::<movies::BulkEdit>([
        MovieEditorResource::default(),
        movies(vec![], Some(true), None),
        movies(vec![1], None, None),
        movies(vec![1], Some(true), Some(vec![2])),
        movies(vec![1], Some(true), None),
    ])
    .await;
    assert_eq!(refused, [0, 1, 2, 3]);

    let collections = |ids: Vec<i32>, monitored| CollectionUpdateResource {
        collection_ids: Some(ids.into_iter().map(id).collect()),
        monitored,
        ..CollectionUpdateResource::default()
    };
    let refused_collections = refused_alike::<collections::BulkEdit>([
        collections(vec![], Some(true)),
        collections(vec![1], None),
        collections(vec![1], Some(true)),
    ])
    .await;
    assert_eq!(refused_collections, [0, 1]);
}

/// An edit of provider 1, as `set` completes it.
fn edited(set: impl FnOnce(&mut ProviderEdit)) -> ProviderEdit {
    let mut edit = ProviderEdit {
        ids: vec![1],
        ..ProviderEdit::default()
    };
    set(&mut edit);
    edit
}

#[tokio::test]
async fn a_provider_edit_refuses_a_setting_of_another_kind_and_a_bad_id() {
    let edits = || {
        [
            edited(|_edit| {}),
            edited(|edit| edit.tags = Some(vec![id(2)])),
            edited(|edit| {
                edit.enable_auto = Some(true);
                edit.ids = vec![];
            }),
            edited(|edit| {
                edit.priority = Some(1);
                edit.ids = vec![0];
            }),
            edited(|edit| edit.enable = Some(true)),
            edited(|edit| edit.enable_rss = Some(true)),
            edited(|edit| edit.enable_auto = Some(true)),
            edited(|edit| edit.priority = Some(1)),
        ]
    };
    assert_eq!(
        refused_alike::<BulkEdit<Indexer>>(edits()).await,
        [0, 1, 2, 3, 4, 6]
    );
    assert_eq!(
        refused_alike::<BulkEdit<DownloadClient>>(edits()).await,
        [0, 1, 2, 3, 5, 6]
    );
    assert_eq!(
        refused_alike::<BulkEdit<ImportList>>(edits()).await,
        [0, 1, 2, 3, 5, 7]
    );
}

#[tokio::test]
async fn a_command_refuses_a_blank_name_and_a_body_that_is_not_its_own() {
    let run = |name: &str, body| (name.to_owned(), body);
    let refused = refused_alike::<commands::Run>([
        run(" ", None),
        run("Backup", Some(json!([1]))),
        run("Backup", Some(json!({"name": "RssSync"}))),
        run("Backup", Some(json!({"name": "Backup"}))),
        run("Backup", None),
    ])
    .await;
    assert_eq!(refused, [0, 1, 2]);
}

#[tokio::test]
async fn a_manual_import_refuses_no_files_and_a_file_without_path_or_movie() {
    let import = |files| ManualImport {
        files,
        import_mode: ImportMode::Copy,
    };
    let file = |path: Option<&str>, movie: Option<i32>| ManualImportFile {
        path: path.map(str::to_owned),
        movie_id: movie.map(id),
        ..ManualImportFile::default()
    };
    let refused = refused_alike::<commands::CommitManualImport>([
        import(vec![]),
        import(vec![file(None, Some(1))]),
        import(vec![file(Some(""), Some(1))]),
        import(vec![
            file(Some("/a.mkv"), Some(1)),
            file(Some("/b.mkv"), None),
        ]),
        import(vec![file(Some("/a.mkv"), Some(1))]),
    ])
    .await;
    assert_eq!(refused, [0, 1, 2, 3]);
}

#[tokio::test]
async fn a_restore_refuses_a_path_that_is_not_a_readable_file() {
    let directory = tempfile::tempdir().unwrap();
    let archive = directory.path().join("backup.zip");
    std::fs::write(&archive, "zip").unwrap();
    let refused = refused_alike::<backups::RestoreArchive>([
        directory.path().join("missing.zip"),
        directory.path().to_owned(),
        Path::new("/").to_owned(),
        directory.path().join(".."),
        archive,
    ])
    .await;
    assert_eq!(refused, [0, 1, 2, 3]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_restore_refuses_an_archive_it_may_not_open() {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = tempfile::tempdir().unwrap();
    let archive = directory.path().join("backup.zip");
    std::fs::write(&archive, "zip").unwrap();
    std::fs::set_permissions(&archive, std::fs::Permissions::from_mode(0o000)).unwrap();
    // Root may open any file.
    if std::fs::File::open(&archive).is_ok() {
        return;
    }

    let refused = refused_alike::<backups::RestoreArchive>([archive]).await;

    assert_eq!(refused, [0]);
}

#[tokio::test]
async fn a_host_section_without_an_id_is_refused() {
    let host = |id| HostConfigResource {
        id,
        ..HostConfigResource::default()
    };
    let refused = refused_alike::<settings::SetHost>([host(None), host(Some(id(1)))]).await;
    assert_eq!(refused, [0]);
}

#[tokio::test]
async fn a_list_refuses_filters_radarr_cannot_combine_or_read() {
    let unknown = || MovieHistoryEventType::Other("sentinel".to_owned());
    let refused = refused_alike::<history::List>([
        ListHistory {
            movie_id: Some(id(7)),
            download_id: Some("abc".to_owned()),
            ..ListHistory::default()
        },
        ListHistory {
            event_type: Some(unknown()),
            ..ListHistory::default()
        },
        ListHistory {
            movie_id: Some(id(7)),
            event_type: Some(unknown()),
            ..ListHistory::default()
        },
        ListHistory::default(),
    ])
    .await;
    assert_eq!(refused, [0, 1]);

    let files = |movies: Vec<i32>, files: Vec<i32>| MovieFileQuery {
        movie_ids: movies.into_iter().map(id).collect(),
        movie_file_ids: files.into_iter().map(id).collect(),
    };
    let refused_files = refused_alike::<movie_files::List>([
        files(vec![], vec![]),
        files(vec![1], vec![2]),
        files(vec![1], vec![]),
    ])
    .await;
    assert_eq!(refused_files, [0, 1]);
}
