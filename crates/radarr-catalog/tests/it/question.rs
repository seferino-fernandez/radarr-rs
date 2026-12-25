//! The question each destructive operation asks before it runs.

use radarr_catalog::ops::commands::{self, ManualImport};
use radarr_catalog::ops::movies::{self, DeleteMovies};
use radarr_catalog::ops::providers::{
    BulkDeleteProviders, ByBulkKind, ByKind, Delete, DeleteProvider,
};
use radarr_catalog::ops::queue::{self, RemoveQueueItems};
use radarr_catalog::ops::{
    auto_tagging, backups, blocklist, custom_formats, delay_profiles, exclusions, movie_files,
    quality_profiles, release_profiles, remote_path_mappings, root_folders, settings, system, tags,
};
use radarr_catalog::question;
use radarr_core::client::{AddImportExclusion, DeleteFiles, QueueRemoval};
use radarr_core::models::{
    ApplyTags, HostConfigResource, ImportMode, ManualImportFile, MovieEditorResource, MovieId,
    MovieStatusType,
};
use radarr_core::providers::Metadata;
use serde_json::json;

use crate::common::id;

#[test]
fn deleting_one_thing_names_its_id() {
    for (asked, expected) in [
        (question::<tags::Delete>(&id(3)), "Delete tag 3?"),
        (
            question::<exclusions::Delete>(&id(4)),
            "Delete exclusion 4?",
        ),
        (
            question::<delay_profiles::Delete>(&id(5)),
            "Delete delay profile 5?",
        ),
        (
            question::<custom_formats::Delete>(&id(6)),
            "Delete custom format 6?",
        ),
        (
            question::<release_profiles::Delete>(&id(7)),
            "Delete release profile 7?",
        ),
        (
            question::<remote_path_mappings::Delete>(&id(8)),
            "Delete remote path mapping 8?",
        ),
        (
            question::<quality_profiles::Delete>(&id(9)),
            "Delete quality profile 9?",
        ),
        (
            question::<auto_tagging::Delete>(&id(10)),
            "Delete auto-tagging rule 10?",
        ),
        (
            question::<blocklist::Delete>(&id(11)),
            "Remove blocklist item 11?",
        ),
        (
            question::<root_folders::Delete>(&id(12)),
            "Remove root folder 12 and leave its files on disk?",
        ),
        (
            question::<movie_files::Delete>(&id(13)),
            "Delete movie file 13 from disk?",
        ),
        (question::<backups::Delete>(&id(14)), "Delete backup 14?"),
    ] {
        assert_eq!(asked, expected);
    }
}

#[test]
fn an_operation_without_parameters_asks_with_its_title() {
    assert_eq!(question::<system::Restart>(&()), "Restart server?");
    assert_eq!(question::<system::Shutdown>(&()), "Shut down server?");
    assert_eq!(question::<blocklist::Clear>(&()), "Clear blocklist?");
}

#[test]
fn deleting_many_things_names_every_id() {
    for (asked, expected) in [
        (
            question::<exclusions::BulkDelete>(&vec![id(4), id(5)]),
            "Delete exclusions 4 and 5?",
        ),
        (
            question::<custom_formats::BulkDelete>(&vec![id(1), id(2), id(3)]),
            "Delete custom formats 1, 2 and 3?",
        ),
        (
            question::<movie_files::BulkDelete>(&vec![id(6)]),
            "Delete movie file 6 from disk?",
        ),
        (
            question::<movie_files::BulkDelete>(&vec![id(6), id(7)]),
            "Delete movie files 6 and 7 from disk?",
        ),
    ] {
        assert_eq!(asked, expected);
    }
}

#[test]
fn deleting_a_provider_names_its_kind() {
    assert_eq!(
        question::<Delete<Metadata>>(&id(2)),
        "Delete metadata consumer 2?"
    );
    assert_eq!(
        question::<DeleteProvider>(&ByKind::DownloadClient(id(3))),
        "Delete download client 3?"
    );
    assert_eq!(
        question::<BulkDeleteProviders>(&ByBulkKind::ImportList(vec![id(3), id(4)])),
        "Delete import lists 3 and 4?"
    );
}

#[test]
fn deleting_movies_says_what_goes_with_them() {
    let one = |delete_files, add_import_exclusion| {
        question::<movies::Delete>(&DeleteMovies {
            ids: id::<MovieId>(7),
            delete_files,
            add_import_exclusion,
        })
    };
    assert_eq!(
        one(DeleteFiles::Keep, AddImportExclusion::No),
        "Delete movie 7?"
    );
    assert_eq!(
        one(DeleteFiles::Delete, AddImportExclusion::No),
        "Delete movie 7 and its files?"
    );
    assert_eq!(
        one(DeleteFiles::Keep, AddImportExclusion::Yes),
        "Delete movie 7, and exclude it from import lists?"
    );
    assert_eq!(
        question::<movies::BulkDelete>(&DeleteMovies {
            ids: vec![id(5), id(9)],
            delete_files: DeleteFiles::Delete,
            add_import_exclusion: AddImportExclusion::Yes,
        }),
        "Delete movies 5 and 9 and their files, and exclude them from import lists?"
    );
}

fn edit(editor: &MovieEditorResource) -> String {
    question::<movies::BulkEdit>(editor)
}

#[test]
fn a_bulk_edit_lists_each_change_with_its_new_value() {
    assert_eq!(
        edit(&MovieEditorResource {
            movie_ids: Some(vec![id(5), id(9)]),
            monitored: Some(false),
            quality_profile_id: Some(id(4)),
            minimum_availability: Some(MovieStatusType::InCinemas),
            root_folder_path: Some("/movies\n4k".to_owned()),
            move_files: Some(true),
            tags: Some(vec![id(1), id(2)]),
            apply_tags: Some(ApplyTags::Replace),
            ..MovieEditorResource::default()
        }),
        "Edit movies 5 and 9: set monitored to false; set quality profile to 4; \
         set minimum availability to \"inCinemas\"; \
         set root folder to \"/movies\\n4k\" and move their files there; \
         replace their tags with tags 1 and 2?"
    );
    assert_eq!(
        edit(&MovieEditorResource {
            movie_ids: Some(vec![id(5)]),
            root_folder_path: Some("/movies".to_owned()),
            move_files: Some(false),
            ..MovieEditorResource::default()
        }),
        "Edit movie 5: set root folder to \"/movies\" and leave its files where they are?"
    );
    assert_eq!(
        edit(&MovieEditorResource {
            movie_ids: Some(vec![id(5)]),
            ..MovieEditorResource::default()
        }),
        "Edit movie 5 without changing anything?"
    );
}

#[test]
fn a_bulk_edit_says_how_its_tags_apply() {
    for (apply_tags, expected) in [
        (None, "Edit movie 5: add tag 1?"),
        (Some(ApplyTags::Add), "Edit movie 5: add tag 1?"),
        (Some(ApplyTags::Remove), "Edit movie 5: remove tag 1?"),
        (
            Some(ApplyTags::Replace),
            "Edit movie 5: replace its tags with tag 1?",
        ),
        (
            Some(ApplyTags::Other("a\nb".to_owned())),
            "Edit movie 5: apply tag 1 as \"a\\nb\"?",
        ),
    ] {
        assert_eq!(
            edit(&MovieEditorResource {
                movie_ids: Some(vec![id(5)]),
                tags: Some(vec![id(1)]),
                apply_tags,
                ..MovieEditorResource::default()
            }),
            expected
        );
    }
}

fn remove(ids: &[i32], removal: QueueRemoval) -> String {
    question::<queue::Delete>(&RemoveQueueItems {
        ids: ids.iter().copied().map(id).collect(),
        removal,
    })
}

#[test]
fn removing_from_the_queue_says_what_happens_to_the_downloads() {
    let removal = QueueRemoval {
        remove_from_client: true,
        ..QueueRemoval::default()
    };
    assert_eq!(
        remove(&[5], removal),
        "Remove queue item 5 and delete its download from the download client?"
    );
    assert_eq!(
        remove(
            &[5],
            QueueRemoval {
                change_category: Some(true),
                ..QueueRemoval::default()
            }
        ),
        "Remove queue item 5 and move its download to the post-import category?"
    );
    assert_eq!(
        remove(&[5, 6], QueueRemoval::default()),
        "Remove queue items 5 and 6 and leave their downloads in the download client?"
    );
}

#[test]
fn removing_from_the_queue_names_the_blocklist_and_a_skipped_search() {
    let blocklisting = QueueRemoval {
        remove_from_client: true,
        blocklist: true,
        ..QueueRemoval::default()
    };
    assert_eq!(
        remove(&[5], blocklisting),
        "Remove queue item 5, delete its download from the download client and \
         blocklist its release?"
    );
    assert_eq!(
        remove(
            &[5, 6],
            QueueRemoval {
                skip_redownload: true,
                ..blocklisting
            }
        ),
        "Remove queue items 5 and 6, delete their downloads from the download client and \
         blocklist their releases without searching for a replacement?"
    );
}

fn import(movies: &[i32], import_mode: ImportMode) -> String {
    question::<commands::CommitManualImport>(&ManualImport {
        files: movies
            .iter()
            .map(|movie| ManualImportFile {
                path: Some("/downloads/a.mkv".to_owned()),
                movie_id: Some(id(*movie)),
                ..ManualImportFile::default()
            })
            .collect(),
        import_mode,
    })
}

#[test]
fn a_manual_import_counts_its_files_and_names_the_mode() {
    assert_eq!(
        import(&[7], ImportMode::Move),
        "Import 1 file into movie 7, moving it?"
    );
    assert_eq!(
        import(&[7, 7, 9], ImportMode::Copy),
        "Import 3 files into movies 7 and 9, copying them?"
    );
    assert_eq!(
        import(&[7, 9], ImportMode::Auto),
        "Import 2 files into movies 7 and 9, moving or copying them as Radarr decides?"
    );
}

#[test]
fn running_a_command_names_it_and_its_fields() {
    let run = |name: &str, body| question::<commands::Run>(&(name.to_owned(), body));
    assert_eq!(run("Backup", None), "Run command \"Backup\"?");
    assert_eq!(run("Backup", Some(json!({}))), "Run command \"Backup\"?");
    assert_eq!(
        run("Rename\nFiles", Some(json!({"movieId": 7, "path": "a\nb"}))),
        "Run command \"Rename\\nFiles\" with {\"movieId\":7,\"path\":\"a\\nb\"}?"
    );
}

#[test]
fn replacing_the_host_settings_never_shows_their_values() {
    let host = HostConfigResource {
        id: Some(id(1)),
        api_key: Some("sentinel-key".to_owned()),
        username: Some("sentinel-user".to_owned()),
        ..HostConfigResource::default()
    };
    assert_eq!(
        question::<settings::SetHost>(&host),
        "Replace the host settings, including the address, the authentication and the API key, \
         with the submitted ones?"
    );
}

#[test]
fn a_restore_says_what_it_replaces() {
    assert_eq!(
        question::<backups::Restore>(&id(1)),
        "Restore backup 1, replacing the database and settings?"
    );
    assert_eq!(
        question::<backups::RestoreArchive>(&"/tmp/a\nb.zip".into()),
        "Restore the backup archive \"/tmp/a\\nb.zip\", replacing the database and settings?"
    );
}
