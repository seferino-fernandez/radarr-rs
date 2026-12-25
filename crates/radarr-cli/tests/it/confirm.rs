//! The confirmation gate destructive commands pass before any request.

use radarr_core::Method;
use radarr_core::testing::Canned;

use crate::common::Radarr;

/// A Radarr that accepts deleting movie 5.
fn radarr() -> Radarr {
    let radarr = Radarr::new();
    radarr.respond(Method::DELETE, "/api/v3/movie/{id}", Canned::ok());
    radarr
}

fn sent(radarr: &Radarr) -> Vec<(String, String)> {
    radarr
        .requests()
        .iter()
        .map(|request| (request.method().to_string(), request.path()))
        .collect()
}

#[test]
fn a_destructive_command_without_a_terminal_or_yes_refuses_and_sends_nothing() {
    let radarr = radarr();
    let run = radarr.run(["movies", "delete", "5"]);

    let err = run.failure(2);
    assert_eq!(
        err,
        "radarr: `movies delete` is destructive and stdin is not a terminal to confirm it; pass --yes to run it\n"
    );
    assert_eq!(run.out, "");
    assert_eq!(sent(&radarr), []);
}

#[test]
fn yes_runs_a_destructive_command_without_asking() {
    for flag in ["-y", "--yes"] {
        let radarr = radarr();
        let run = radarr.run([flag, "movies", "delete", "5"]);

        run.success();
        assert_eq!(run.err, "", "{flag}");
        assert_eq!(
            sent(&radarr),
            [("DELETE".to_owned(), "/api/v3/movie/5".to_owned())],
            "{flag}"
        );
    }
}

#[test]
fn yes_after_the_subcommand_works_too() {
    let radarr = radarr();
    radarr.run(["movies", "delete", "5", "-y"]).success();
    assert_eq!(sent(&radarr).len(), 1);
}

#[test]
fn accepting_at_the_terminal_sends_the_request() {
    for answer in ["y\n", "Y\n", "yes\n", "YES\n"] {
        let radarr = radarr();
        let run = radarr.run_at_terminal(["movies", "delete", "5", "--delete-files"], answer);

        run.success();
        assert_eq!(
            run.err, "Delete movie 5 and its files? [y/N] ",
            "{answer:?}"
        );
        assert_eq!(
            sent(&radarr),
            [("DELETE".to_owned(), "/api/v3/movie/5".to_owned())],
            "{answer:?}"
        );
    }
}

#[test]
fn declining_at_the_terminal_aborts_with_status_one_and_sends_nothing() {
    for answer in ["n\n", "\n", "nope\n", ""] {
        let radarr = radarr();
        let run = radarr.run_at_terminal(["movies", "delete", "5"], answer);

        assert_eq!(
            run.failure(1),
            "Delete movie 5 and leave its files on disk? [y/N] radarr: aborted; nothing was sent\n",
            "{answer:?}"
        );
        assert_eq!(sent(&radarr), [], "{answer:?}");
    }
}

#[test]
fn a_prompt_names_the_ids_of_a_bulk_delete() {
    let radarr = Radarr::new();
    let run = radarr.run_at_terminal(
        ["movies", "bulk-delete", "--ids", "5,9", "--delete-files"],
        "n\n",
    );
    assert_eq!(
        run.failure(1),
        "Delete movies 5 and 9 and their files? [y/N] radarr: aborted; nothing was sent\n"
    );
    assert_eq!(sent(&radarr), []);
}

#[test]
fn a_prompt_says_what_the_command_is_about_to_do() {
    for (argv, question) in [
        (&["tags", "delete", "3"][..], "Delete tag 3?"),
        (&["indexers", "delete", "7"], "Delete indexer 7?"),
        (&["system", "restart"], "Restart server?"),
        (
            &["custom-formats", "bulk-delete", "--ids", "3,4"],
            "Delete custom formats 3 and 4?",
        ),
        (
            &["queue", "delete", "--ids", "5", "--blocklist"],
            "Remove queue item 5, delete its download from the download client and blocklist its \
             release, letting Radarr search for a replacement?",
        ),
        (
            &[
                "movies",
                "bulk-edit",
                "--ids",
                "5,9",
                "--monitored",
                "false",
            ],
            "Edit movies 5 and 9: set monitored to false?",
        ),
        (&["commands", "run", "Backup"], "Run command \"Backup\"?"),
    ] {
        let radarr = Radarr::new();
        let run = radarr.run_at_terminal(argv.iter().copied(), "n\n");
        assert_eq!(
            run.failure(1),
            format!("{question} [y/N] radarr: aborted; nothing was sent\n"),
            "{argv:?}"
        );
        assert_eq!(sent(&radarr), [], "{argv:?}");
    }
}

#[test]
fn a_command_that_is_not_destructive_never_asks() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::GET,
        "/api/v3/tag/{id}",
        Canned::json(&serde_json::json!({"id": 3, "label": "4k"})),
    );
    let run = radarr.run_at_terminal(["tags", "get", "3"], "");

    run.success();
    assert_eq!(run.err, "");
    assert_eq!(
        sent(&radarr),
        [("GET".to_owned(), "/api/v3/tag/3".to_owned())]
    );
}

#[test]
fn a_missing_backup_archive_is_reported_before_the_prompt() {
    let radarr = Radarr::new();
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("missing.zip");
    let run = radarr.run_at_terminal(
        ["backups", "upload-restore", &archive.to_string_lossy()],
        "",
    );

    let err = run.failure(2);
    assert!(err.contains("cannot read backup archive"), "{err}");
    assert!(!err.contains("[y/N]"), "{err}");
    assert_eq!(sent(&radarr), []);
}

#[test]
fn bad_input_is_reported_before_the_prompt() {
    let radarr = Radarr::new();
    for (argv, body) in [
        (&["settings", "host", "set", "--file", "-"][..], "{"),
        (&["settings", "host", "set", "--file", "-"], "{}"),
        (
            &[
                "manual-import",
                "commit",
                "--import-mode",
                "move",
                "--file",
                "-",
            ],
            "[]",
        ),
        (&["commands", "run", "Backup", "--body", "[1]"], ""),
        (&["commands", "run", " "], ""),
    ] {
        let run = radarr.run_at_terminal(argv.iter().copied(), body);

        let err = run.failure(2);
        assert!(!err.contains("[y/N]"), "{argv:?}: {err}");
    }
    assert_eq!(sent(&radarr), []);
}
