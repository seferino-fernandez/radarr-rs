//! Exact wire-query coverage for the public passthrough wrappers.

use std::assert_matches;

use crate::common;
use radarr_core::Method;
use radarr_core::client::{
    AddImportExclusion, BlocklistQuery, CalendarQuery, DeleteFiles, HistoryQuery, MoveFiles,
    MovieFileQuery, MovieHistoryQuery, MovieListQuery, MovieScope, NamingExamplesQuery, Paging,
    QueueQuery, QueueRemoval,
};
use radarr_core::testing::{Canned, InMemory};
use radarr_core::{Error, RadarrClient, models};

#[expect(clippy::unwrap_used, reason = "callers pass literal HTTP method names")]
fn setup(verb: &str, endpoint: &str, body: &serde_json::Value) -> (InMemory, RadarrClient) {
    let server = InMemory::new();
    let method = Method::from_bytes(verb.as_bytes()).unwrap();
    server.respond(method, endpoint, Canned::json(body));
    let client = common::client(&server);
    (server, client)
}

/// An empty JSON object: these tests check the query, so a reply only has to
/// decode.
fn object() -> serde_json::Value {
    serde_json::Value::Object(serde_json::Map::new())
}

/// An empty JSON array, for the same reason as [`object`].
fn list() -> serde_json::Value {
    serde_json::Value::Array(Vec::new())
}

/// Asserts `server` received one request, whose query pairs are `expected`
/// in any order.
fn assert_pairs(server: &InMemory, expected: &[(&str, &str)]) {
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    let mut actual: Vec<(String, String)> = requests
        .iter()
        .flat_map(|request| request.query().iter().cloned())
        .collect();
    let mut expected: Vec<(String, String)> = expected
        .iter()
        .map(|(k, v)| ((*k).into(), (*v).into()))
        .collect();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected, "full query-pair multiset");
}

fn paging() -> Paging {
    Paging {
        page: Some(2),
        page_size: Some(11),
        sort_key: Some("date".into()),
        sort_direction: Some(models::SortDirection::Descending),
    }
}

#[tokio::test]
async fn queue_omits_include_movie_by_default() {
    let (server, client) = setup("GET", "/api/v3/queue", &object());
    client
        .queue()
        .list(Paging::default(), QueueQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn history_omits_include_movie_by_default() {
    let (server, client) = setup("GET", "/api/v3/history", &object());
    client
        .history()
        .list(Paging::default(), HistoryQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn history_movie_omits_include_movie_by_default() {
    let (server, client) = setup("GET", "/api/v3/history/movie", &list());
    client
        .history()
        .for_movie(common::id(1), MovieHistoryQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[("movieId", "1")]);
}
#[tokio::test]
async fn movie_list_all_set() {
    let (server, client) = setup("GET", "/api/v3/movie", &list());
    client
        .movies()
        .list(MovieListQuery {
            tmdb_id: Some(common::id(42)),
            exclude_local_covers: Some(false),
            language_id: Some(3),
        })
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("tmdbId", "42"),
            ("excludeLocalCovers", "false"),
            ("languageId", "3"),
        ],
    );
}

#[tokio::test]
async fn movie_list_all_unset() {
    let (server, client) = setup("GET", "/api/v3/movie", &list());
    client
        .movies()
        .list(MovieListQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn movie_update_sends_move_files_yes() {
    let (server, client) = setup("PUT", "/api/v3/movie/1", &object());
    client
        .movies()
        .update(
            common::id(1),
            models::MovieResource::default(),
            MoveFiles::Yes,
        )
        .await
        .unwrap();
    assert_pairs(&server, &[("moveFiles", "true")]);
}

#[tokio::test]
async fn movie_update_sends_move_files_no() {
    let (server, client) = setup("PUT", "/api/v3/movie/1", &object());
    client
        .movies()
        .update(
            common::id(1),
            models::MovieResource::default(),
            MoveFiles::No,
        )
        .await
        .unwrap();
    assert_pairs(&server, &[("moveFiles", "false")]);
}

#[tokio::test]
async fn movie_delete_sends_delete_files_and_no_exclusion() {
    let (server, client) = setup("DELETE", "/api/v3/movie/1", &object());
    client
        .movies()
        .delete(common::id(1), DeleteFiles::Delete, AddImportExclusion::No)
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[("deleteFiles", "true"), ("addImportExclusion", "false")],
    );
}

#[tokio::test]
async fn movie_delete_sends_keep_files_and_exclusion() {
    let (server, client) = setup("DELETE", "/api/v3/movie/1", &object());
    client
        .movies()
        .delete(common::id(1), DeleteFiles::Keep, AddImportExclusion::Yes)
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[("deleteFiles", "false"), ("addImportExclusion", "true")],
    );
}

#[tokio::test]
async fn movie_file_list_all_set() {
    let (server, client) = setup("GET", "/api/v3/moviefile", &list());
    client
        .movie_files()
        .list(MovieFileQuery {
            movie_ids: vec![common::id(1), common::id(2)],
            movie_file_ids: vec![common::id(9), common::id(10)],
        })
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("movieId", "1"),
            ("movieId", "2"),
            ("movieFileIds", "9"),
            ("movieFileIds", "10"),
        ],
    );
}

#[tokio::test]
async fn movie_file_list_all_unset() {
    let (server, client) = setup("GET", "/api/v3/moviefile", &list());
    client
        .movie_files()
        .list(MovieFileQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn movie_alternative_titles_all_set() {
    let (server, client) = setup("GET", "/api/v3/alttitle", &list());
    client
        .movies()
        .alternative_titles(MovieScope {
            movie_id: Some(common::id(1)),
            movie_metadata_id: Some(2),
        })
        .await
        .unwrap();
    assert_pairs(&server, &[("movieId", "1"), ("movieMetadataId", "2")]);
}

#[tokio::test]
async fn movie_alternative_titles_all_unset() {
    let (server, client) = setup("GET", "/api/v3/alttitle", &list());
    client
        .movies()
        .alternative_titles(MovieScope::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn movie_credits_all_set() {
    let (server, client) = setup("GET", "/api/v3/credit", &list());
    client
        .movies()
        .credits(MovieScope {
            movie_id: Some(common::id(1)),
            movie_metadata_id: Some(2),
        })
        .await
        .unwrap();
    assert_pairs(&server, &[("movieId", "1"), ("movieMetadataId", "2")]);
}

#[tokio::test]
async fn movie_credits_all_unset() {
    let (server, client) = setup("GET", "/api/v3/credit", &list());
    client
        .movies()
        .credits(MovieScope::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn calendar_all_set() {
    let (server, client) = setup("GET", "/api/v3/calendar", &list());
    client
        .calendar()
        .list(CalendarQuery {
            start: Some(
                "2026-01-01T00:00:00+02:00"
                    .parse::<jiff::Timestamp>()
                    .unwrap(),
            ),
            end: Some(
                "2026-01-02T00:00:00+02:00"
                    .parse::<jiff::Timestamp>()
                    .unwrap(),
            ),
            unmonitored: Some(false),
            tags: vec!["1".into(), "hd".into()],
        })
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("start", "2025-12-31T22:00:00+00:00"),
            ("end", "2026-01-01T22:00:00+00:00"),
            ("unmonitored", "false"),
            ("tags", "1,hd"),
        ],
    );
}

#[tokio::test]
async fn calendar_all_unset() {
    let (server, client) = setup("GET", "/api/v3/calendar", &list());
    client
        .calendar()
        .list(CalendarQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn queue_all_set() {
    let (server, client) = setup("GET", "/api/v3/queue", &object());
    client
        .queue()
        .list(
            paging(),
            QueueQuery {
                movie_ids: vec![common::id(1), common::id(2)],
                include_unknown_movie_items: Some(false),
                include_movie: Some(false),
                protocol: Some(models::DownloadProtocol::Torrent),
                languages: vec![3, 4],
                quality: vec![5, 6],
                status: vec![
                    models::QueueStatus::Downloading,
                    models::QueueStatus::Paused,
                ],
            },
        )
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("page", "2"),
            ("pageSize", "11"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
            ("includeMovie", "false"),
            ("movieIds", "1"),
            ("movieIds", "2"),
            ("includeUnknownMovieItems", "false"),
            ("protocol", "torrent"),
            ("languages", "3"),
            ("languages", "4"),
            ("quality", "5"),
            ("quality", "6"),
            ("status", "downloading"),
            ("status", "paused"),
        ],
    );
}

#[tokio::test]
async fn queue_all_unset() {
    let (server, client) = setup("GET", "/api/v3/queue", &object());
    client
        .queue()
        .list(Paging::default(), QueueQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn history_all_set() {
    let (server, client) = setup("GET", "/api/v3/history", &object());
    client
        .history()
        .list(
            paging(),
            HistoryQuery {
                movie_ids: vec![common::id(1), common::id(2)],
                include_movie: Some(false),
                event_types: vec![
                    models::MovieHistoryEventType::Grabbed,
                    models::MovieHistoryEventType::MovieFileDeleted,
                ],
                download_id: Some("a b&c".into()),
                languages: vec![3, 4],
                quality: vec![5, 6],
            },
        )
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("page", "2"),
            ("pageSize", "11"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
            ("includeMovie", "false"),
            ("movieIds", "1"),
            ("movieIds", "2"),
            ("eventType", "1"),
            ("eventType", "6"),
            ("downloadId", "a b&c"),
            ("languages", "3"),
            ("languages", "4"),
            ("quality", "5"),
            ("quality", "6"),
        ],
    );
}

#[tokio::test]
async fn history_all_unset() {
    let (server, client) = setup("GET", "/api/v3/history", &object());
    client
        .history()
        .list(Paging::default(), HistoryQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn history_movie_all_set() {
    let (server, client) = setup("GET", "/api/v3/history/movie", &list());
    client
        .history()
        .for_movie(
            common::id(1),
            MovieHistoryQuery {
                event_type: Some(models::MovieHistoryEventType::MovieFileDeleted),
                include_movie: Some(false),
            },
        )
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("movieId", "1"),
            ("eventType", "movieFileDeleted"),
            ("includeMovie", "false"),
        ],
    );
}

#[tokio::test]
async fn history_movie_all_unset() {
    let (server, client) = setup("GET", "/api/v3/history/movie", &list());
    client
        .history()
        .for_movie(common::id(1), MovieHistoryQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[("movieId", "1")]);
}

#[tokio::test]
async fn blocklist_all_set() {
    let (server, client) = setup("GET", "/api/v3/blocklist", &object());
    client
        .blocklist()
        .list(
            paging(),
            BlocklistQuery {
                movie_ids: vec![common::id(1), common::id(2)],
                protocols: vec![
                    models::DownloadProtocol::Torrent,
                    models::DownloadProtocol::Usenet,
                ],
            },
        )
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("page", "2"),
            ("pageSize", "11"),
            ("sortKey", "date"),
            ("sortDirection", "descending"),
            ("movieIds", "1"),
            ("movieIds", "2"),
            ("protocols", "torrent"),
            ("protocols", "usenet"),
        ],
    );
}

#[tokio::test]
async fn blocklist_all_unset() {
    let (server, client) = setup("GET", "/api/v3/blocklist", &object());
    client
        .blocklist()
        .list(Paging::default(), BlocklistQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn queue_remove_all_set() {
    let (server, client) = setup("DELETE", "/api/v3/queue/1", &object());
    client
        .queue()
        .delete(
            common::id(1),
            QueueRemoval {
                remove_from_client: false,
                blocklist: true,
                skip_redownload: false,
                change_category: Some(true),
            },
        )
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("removeFromClient", "false"),
            ("blocklist", "true"),
            ("skipRedownload", "false"),
            ("changeCategory", "true"),
        ],
    );
}

#[tokio::test]
async fn queue_remove_all_unset() {
    let (server, client) = setup("DELETE", "/api/v3/queue/1", &object());
    client
        .queue()
        .delete(
            common::id(1),
            QueueRemoval {
                remove_from_client: true,
                blocklist: false,
                skip_redownload: true,
                change_category: None,
            },
        )
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("removeFromClient", "true"),
            ("blocklist", "false"),
            ("skipRedownload", "true"),
        ],
    );
}

#[tokio::test]
async fn queue_remove_default_keeps_the_download_and_sends_every_flag_false() {
    let (server, client) = setup("DELETE", "/api/v3/queue/1", &object());
    client
        .queue()
        .delete(common::id(1), QueueRemoval::default())
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("removeFromClient", "false"),
            ("blocklist", "false"),
            ("skipRedownload", "false"),
        ],
    );
}

#[tokio::test]
async fn queue_remove_bulk_all_set() {
    let (server, client) = setup("DELETE", "/api/v3/queue/bulk", &object());
    client
        .queue()
        .bulk_delete(
            vec![common::id(1), common::id(2)],
            QueueRemoval {
                remove_from_client: false,
                blocklist: true,
                skip_redownload: false,
                change_category: Some(true),
            },
        )
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("removeFromClient", "false"),
            ("blocklist", "true"),
            ("skipRedownload", "false"),
            ("changeCategory", "true"),
        ],
    );
}

#[tokio::test]
async fn queue_remove_bulk_all_unset() {
    let (server, client) = setup("DELETE", "/api/v3/queue/bulk", &object());
    client
        .queue()
        .bulk_delete(
            vec![common::id(1), common::id(2)],
            QueueRemoval {
                remove_from_client: true,
                blocklist: false,
                skip_redownload: true,
                change_category: None,
            },
        )
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("removeFromClient", "true"),
            ("blocklist", "false"),
            ("skipRedownload", "true"),
        ],
    );
}

#[tokio::test]
async fn naming_config_examples_all_set() {
    let (server, client) = setup("GET", "/api/v3/config/naming/examples", &object());
    client
        .config()
        .naming_examples(NamingExamplesQuery {
            rename_movies: Some(false),
            replace_illegal_characters: Some(true),
            colon_replacement_format: Some(models::ColonReplacementFormat::SpaceDash),
            standard_movie_format: Some("{Movie Title}".into()),
            movie_folder_format: Some("{Movie Title} ({Release Year})".into()),
            id: Some(1),
            resource_name: Some("candidate".into()),
        })
        .await
        .unwrap();
    assert_pairs(
        &server,
        &[
            ("renameMovies", "false"),
            ("replaceIllegalCharacters", "true"),
            ("colonReplacementFormat", "spaceDash"),
            ("standardMovieFormat", "{Movie Title}"),
            ("movieFolderFormat", "{Movie Title} ({Release Year})"),
            ("id", "1"),
            ("resourceName", "candidate"),
        ],
    );
}

#[tokio::test]
async fn naming_config_examples_all_unset() {
    let (server, client) = setup("GET", "/api/v3/config/naming/examples", &object());
    client
        .config()
        .naming_examples(NamingExamplesQuery::default())
        .await
        .unwrap();
    assert_pairs(&server, &[]);
}

#[tokio::test]
async fn calendar_tags_are_one_comma_joined_pair() {
    let (server, client) = setup("GET", "/api/v3/calendar", &list());
    client
        .calendar()
        .list(CalendarQuery {
            tags: vec!["1".into(), "hd".into()],
            ..Default::default()
        })
        .await
        .unwrap();
    assert_pairs(&server, &[("tags", "1,hd")]);
}

#[tokio::test]
async fn history_unrecognized_event_is_invalid_input_without_request() {
    let server = InMemory::new();
    server.fallback(Canned::ok());
    let client = common::client(&server);
    let error = client
        .history()
        .list(
            Paging::default(),
            HistoryQuery {
                event_types: vec![models::MovieHistoryEventType::Other("future".into())],
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_matches!(error, Error::InvalidInput { .. });
    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn naming_candidate_without_id_does_not_invent_id() {
    let (server, client) = setup("GET", "/api/v3/config/naming/examples", &object());
    client
        .config()
        .naming_examples(NamingExamplesQuery {
            standard_movie_format: Some("X".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_pairs(&server, &[("standardMovieFormat", "X")]);
}
