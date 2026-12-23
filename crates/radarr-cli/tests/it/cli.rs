//! The command line's help, usage, completions and configuration, run
//! in-process, and the one test of the real binary.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use radarr_core::Method;
use radarr_core::env::MapEnv;
use radarr_core::testing::{Canned, RequestSpec};

use crate::common::{Radarr, radarr};

#[test]
fn version_prints() {
    radarr()
        .arg("--version")
        .assert()
        .success()
        .stdout(contains("radarr"));
}

#[test]
fn no_args_prints_short_help_to_stderr_and_exits_two() {
    radarr()
        .assert()
        .code(2)
        .stdout("")
        .stderr(contains("Radarr from the terminal").and(contains("Usage: radarr")));
}

#[test]
fn help_lists_subcommands() {
    radarr()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("status").and(contains("movies")));
}

#[test]
fn help_lists_system_read_subcommands() {
    radarr()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("system").and(contains("quality-profiles")));
}

#[test]
fn movies_help_lists_actions() {
    radarr()
        .args(["movies", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("lookup"))
                .and(contains("create")),
        );
}

#[test]
fn missing_api_key_errors_clearly() {
    // The test environment holds no API key from any source.
    radarr()
        .args(["status"])
        .assert()
        .failure()
        .stderr(contains("no API key configured"));
}

/// The flag key wins over an unreadable key file, which is never opened: the
/// run gets past configuration and fails only reaching the discard port.
#[test]
fn api_key_flag_ignores_an_unreadable_api_key_file() {
    let env = MapEnv::new()
        .with("RADARR_CONFIG", "/nonexistent/radarr-cli-test-config.toml")
        .with("RADARR_BASE_URL", "http://127.0.0.1:9")
        .with("RADARR_API_KEY_FILE", "/nonexistent/radarr-api-key");
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = radarr_cli::run_with_env(
        ["radarr", "--api-key", "flag-key", "status"],
        &env,
        &mut out,
        &mut err,
        radarr_cli::Input::new(&mut "".as_bytes()),
    );
    let err = String::from_utf8_lossy(&err);
    assert_eq!(code, std::process::ExitCode::from(1), "{err}");
    assert!(err.contains("HTTP transport error"), "{err}");
    assert!(!err.contains("radarr-api-key"), "{err}");
    assert!(!err.contains("API key"), "{err}");
}

#[test]
fn calendar_help_renders() {
    radarr()
        .args(["calendar", "list", "--help"])
        .assert()
        .success()
        .stdout(contains("start").and(contains("unmonitored")));
}

#[test]
fn queue_help_lists_actions() {
    radarr()
        .args(["queue", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("status"))
                .and(contains("delete"))
                .and(contains("grab")),
        );
}

#[test]
fn history_help_lists_actions() {
    radarr()
        .args(["history", "--help"])
        .assert()
        .success()
        .stdout(contains("list").and(contains("retry")));
}

#[test]
fn logs_help_lists_actions() {
    radarr().args(["logs", "--help"]).assert().success().stdout(
        contains("list")
            .and(contains("files"))
            .and(contains("file")),
    );
}

#[test]
fn logs_list_rejects_invalid_level_and_page() {
    // Exit 2 is clap's usage error; a config or client error would exit 1.
    radarr()
        .args(["logs", "list", "--level", "bogus"])
        .assert()
        .code(2)
        .stderr(contains("invalid value 'bogus' for '--level <LEVEL>'").and(contains("warn")));
    radarr()
        .args(["logs", "list", "--page", "0"])
        .assert()
        .code(2)
        .stderr(contains("invalid value '0' for '--page <PAGE>'"));
}

#[test]
fn logs_list_help_shows_paging_defaults() {
    radarr()
        .args(["logs", "list", "--help"])
        .assert()
        .success()
        .stdout(
            contains("[default: 1]")
                .and(contains("[default: 50]"))
                .and(contains("at most 1000")),
        );
}

#[test]
fn removed_system_log_commands_do_not_parse() {
    for old in ["log", "log-file", "update-log-file"] {
        radarr()
            .args(["system", old])
            .assert()
            .code(2)
            .stderr(contains(format!("unrecognized subcommand '{old}'")));
    }
    radarr()
        .args(["system", "--help"])
        .assert()
        .success()
        .stdout(
            predicates::str::is_match(r"(?m)^[ \t]+(?:log|log-file|update-log-file)(?:[ \t]+|$)")
                .unwrap()
                .not(),
        );
}

#[test]
fn blocklist_help_lists_actions() {
    radarr()
        .args(["blocklist", "--help"])
        .assert()
        .success()
        .stdout(contains("list").and(contains("clear")));
}

#[test]
fn wanted_help_lists_actions() {
    radarr()
        .args(["wanted", "--help"])
        .assert()
        .success()
        .stdout(contains("missing").and(contains("cutoff")));
}

#[test]
fn commands_help_lists_actions() {
    radarr()
        .args(["commands", "--help"])
        .assert()
        .success()
        .stdout(contains("list").and(contains("rss-sync")));
}

#[test]
fn releases_help_lists_actions() {
    radarr()
        .args(["releases", "--help"])
        .assert()
        .success()
        .stdout(contains("search").and(contains("grab")));
}

#[test]
fn indexers_help_lists_actions() {
    radarr()
        .args(["indexers", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("schema"))
                .and(contains("test-all"))
                .and(contains("delete")),
        );
}

#[test]
fn download_clients_help_lists_actions() {
    radarr()
        .args(["download-clients", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("schema"))
                .and(contains("test-all"))
                .and(contains("delete")),
        );
}

#[test]
fn settings_help_lists_sections() {
    radarr()
        .args(["settings", "--help"])
        .assert()
        .success()
        .stdout(
            contains("naming")
                .and(contains("media-management"))
                .and(contains("indexer"))
                .and(contains("import-list")),
        );
}

#[test]
fn settings_naming_help_lists_actions() {
    radarr()
        .args(["settings", "naming", "--help"])
        .assert()
        .success()
        .stdout(
            contains("get")
                .and(contains("set"))
                .and(contains("examples")),
        );
}

#[test]
fn quality_definitions_help_lists_actions() {
    radarr()
        .args(["quality-definitions", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("limits"))
                .and(contains("update"))
                .and(contains("bulk-edit")),
        );
}

#[test]
fn custom_formats_help_lists_actions() {
    radarr()
        .args(["custom-formats", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("create"))
                .and(contains("schema"))
                .and(contains("delete"))
                .and(contains("bulk-edit"))
                .and(contains("bulk-delete")),
        );
}

#[test]
fn quality_profiles_help_lists_write_actions() {
    radarr()
        .args(["quality-profiles", "--help"])
        .assert()
        .success()
        .stdout(
            contains("create")
                .and(contains("update"))
                .and(contains("delete"))
                .and(contains("schema")),
        );
}

#[test]
fn delay_profiles_help_lists_actions() {
    radarr()
        .args(["delay-profiles", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("create"))
                .and(contains("delete"))
                .and(contains("reorder")),
        );
}

#[test]
fn release_profiles_help_lists_actions() {
    radarr()
        .args(["release-profiles", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("create"))
                .and(contains("update"))
                .and(contains("delete")),
        );
}

#[test]
fn collections_help_lists_actions() {
    let mut cmd = radarr();
    cmd.args(["collections", "--help"]);
    cmd.assert().success().stdout(contains("bulk-edit"));
}

#[test]
fn import_lists_help_lists_actions() {
    let mut cmd = radarr();
    cmd.args(["import-lists", "--help"]);
    cmd.assert().success().stdout(contains("test-all"));
}

#[test]
fn exclusions_help_lists_actions() {
    let mut cmd = radarr();
    cmd.args(["exclusions", "--help"]);
    cmd.assert().success().stdout(contains("bulk-delete"));
}

#[test]
fn tags_help_lists_actions() {
    let mut cmd = radarr();
    cmd.args(["tags", "--help"]);
    cmd.assert()
        .success()
        .stdout(contains("list-details").and(contains("get-details")));
}

#[test]
fn root_folders_help_lists_actions() {
    let mut cmd = radarr();
    cmd.args(["root-folders", "--help"]);
    cmd.assert()
        .success()
        .stdout(predicates::str::is_match(r"(?m)^\s+create\b").unwrap());
}

#[test]
fn notifications_help_renders() {
    let mut cmd = radarr();
    cmd.args(["notifications", "--help"]);
    cmd.assert().success();
}

#[test]
fn metadata_help_renders() {
    let mut cmd = radarr();
    cmd.args(["metadata", "--help"]);
    cmd.assert().success();
}

#[test]
fn movies_bulk_edit_help_renders() {
    radarr()
        .args(["movies", "bulk-edit", "--help"])
        .assert()
        .success()
        .stdout(
            contains("--move-files")
                .and(contains("[possible values: add, remove, replace]"))
                .and(contains("Root folder path the movies move to")),
        );
}

#[test]
fn settings_host_help_renders() {
    radarr()
        .args(["settings", "host", "--help"])
        .assert()
        .success()
        .stdout(contains("get").and(contains("set")));
}

#[test]
fn settings_host_set_help_says_masked_secrets_are_kept() {
    radarr()
        .args(["settings", "host", "set", "--help"])
        .assert()
        .success()
        .stdout(contains("secrets left as ******** keep their stored value"));
}

#[test]
fn settings_ui_help_renders() {
    radarr()
        .args(["settings", "ui", "--help"])
        .assert()
        .success()
        .stdout(contains("get").and(contains("set")));
}

#[test]
fn system_help_lists_new_actions() {
    radarr()
        .args(["system", "--help"])
        .assert()
        .success()
        .stdout(contains("ping").and(contains("task")));
}

#[test]
fn help_lists_top_level_backups_and_system_updates() {
    radarr()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicates::str::is_match(r"(?m)^[ \t]+backups[ \t]+").unwrap());
    radarr()
        .args(["system", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::is_match(r"(?m)^[ \t]+updates[ \t]+").unwrap());
}

#[test]
fn reference_lists_are_top_level_commands() {
    radarr().arg("--help").assert().success().stdout(
        predicates::str::is_match(r"(?m)^[ 	]+languages[ 	]+")
            .unwrap()
            .and(predicates::str::is_match(r"(?m)^[ 	]+indexer-flags[ 	]+").unwrap()),
    );
    for command in ["languages", "indexer-flags"] {
        radarr()
            .arg(command)
            .assert()
            .code(2)
            .stderr(contains(format!("Usage: radarr {command}")));
        assert_parses(&[command, "list"]);
    }
}

#[test]
fn removed_system_backup_and_update_do_not_parse() {
    for (old, args) in [
        ("update", &["system", "update"][..]),
        ("backup", &["system", "backup", "list"][..]),
    ] {
        radarr()
            .args(args)
            .assert()
            .code(2)
            .stderr(contains(format!("unrecognized subcommand '{old}'")));
    }
    radarr()
        .args(["system", "--help"])
        .assert()
        .success()
        .stdout(
            predicates::str::is_match(r"(?m)^[ \t]+(?:backup|update)(?:[ \t]+|$)")
                .unwrap()
                .not(),
        );
}

/// Parses `args` and reaches client construction, which fails on the missing
/// API key: proof the arguments parse, with no server needed.
fn assert_parses(args: &[&str]) {
    radarr()
        .args(args)
        .assert()
        .code(1)
        .stderr(contains("no API key configured"));
}

#[test]
fn flag_shaped_arguments_parse() {
    assert_parses(&["releases", "grab", "--guid", "abc", "--indexer-id", "1"]);
    assert_parses(&["commands", "rename", "--movie-id", "5"]);
    assert_parses(&["commands", "search-movies", "--movie-ids", "1,2"]);
    assert_parses(&["commands", "search-movies", "--movie-ids", "1"]);
    assert_parses(&["tags", "update", "1", "--label", "foo"]);
    assert_parses(&["movie-files", "list", "--movie-ids", "1"]);
    assert_parses(&["backups", "list"]);
    assert_parses(&["backups", "delete", "3"]);
    assert_parses(&["system", "updates"]);
    assert_parses(&["indexer-flags", "list"]);
    assert_parses(&["languages", "list"]);
}

#[test]
fn old_positional_argument_shapes_do_not_parse() {
    for (args, expected) in [
        (
            &["releases", "grab", "abc", "--indexer-id", "1"][..],
            "unexpected argument 'abc' found",
        ),
        (
            &["commands", "rename", "5"][..],
            "unexpected argument '5' found",
        ),
        (
            &["commands", "search-movies", "1", "2"][..],
            "unexpected argument '1' found",
        ),
        (
            &["tags", "update", "1", "foo"][..],
            "unexpected argument 'foo' found",
        ),
        (
            &["movie-files", "list", "--movie", "1"][..],
            "unexpected argument '--movie' found",
        ),
    ] {
        assert_usage_error_before_configuration_access(args, expected);
    }
}

#[test]
fn id_guid_and_label_flags_are_required() {
    for (args, flag) in [
        (
            &["releases", "grab", "--indexer-id", "1"][..],
            "--guid <GUID>",
        ),
        (&["commands", "rename"][..], "--movie-id <MOVIE_ID>"),
        (
            &["commands", "search-movies"][..],
            "--movie-ids <MOVIE_IDS>",
        ),
        (&["tags", "update", "1"][..], "--label <LABEL>"),
    ] {
        radarr().args(args).assert().code(2).stderr(
            contains("the following required arguments were not provided").and(contains(flag)),
        );
    }
    assert_usage_error_before_configuration_access(
        &["commands", "search-movies", "--movie-ids"],
        "a value is required for '--movie-ids <MOVIE_IDS>'",
    );
}

#[test]
fn movie_ids_and_backup_id_reject_zero_and_negatives() {
    for (args, expected) in [
        (
            &["commands", "rename", "--movie-id", "0"][..],
            "invalid value '0' for '--movie-id <MOVIE_ID>'",
        ),
        (
            &["commands", "rename", "--movie-id=-1"][..],
            "invalid value '-1' for '--movie-id <MOVIE_ID>'",
        ),
        (
            &["movie-files", "list", "--movie-ids", "0"][..],
            "invalid value '0' for '--movie-ids <MOVIE_IDS>'",
        ),
        (
            &["movie-files", "list", "--movie-ids=-1"][..],
            "invalid value '-1' for '--movie-ids <MOVIE_IDS>'",
        ),
        (
            &["commands", "search-movies", "--movie-ids", "1,0"][..],
            "invalid value '0' for '--movie-ids <MOVIE_IDS>'",
        ),
        (
            &["commands", "search-movies", "--movie-ids", "1,-2"][..],
            "invalid value '-2' for '--movie-ids <MOVIE_IDS>'",
        ),
        (
            &["backups", "delete", "0"][..],
            "invalid value '0' for '<ID>'",
        ),
        (
            &["backups", "delete", "--", "-1"][..],
            "invalid value '-1' for '<ID>'",
        ),
    ] {
        assert_usage_error_before_configuration_access(args, expected);
    }
}

#[test]
fn remote_path_mappings_help_renders() {
    radarr()
        .args(["remote-path-mappings", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("create"))
                .and(contains("delete")),
        );
}

#[test]
fn import_list_movies_help_renders() {
    radarr()
        .args(["import-list-movies", "--help"])
        .assert()
        .success()
        .stdout(contains("list").and(contains("create")));
}

#[test]
fn manual_import_help_lists_actions() {
    radarr()
        .args(["manual-import", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("reprocess"))
                .and(contains("commit")),
        );
}

#[test]
fn movies_import_help_renders() {
    radarr()
        .args(["movies", "import", "--help"])
        .assert()
        .success()
        .stdout(contains("--file <PATH>"));
}

#[test]
fn completions_generates_static_script() {
    radarr()
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(contains("radarr"));
}

/// The real binary with an empty environment, except the coverage profile
/// path so a coverage run still counts the child process.
fn binary() -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_radarr"));
    command.env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

/// The one test of the binary itself: a completion request is answered
/// before any config is read, and a normal run reaches the library.
#[test]
fn the_binary_answers_completion_requests_without_config_and_runs_commands() {
    // With COMPLETE set and no completion args, the binary prints its registration script.
    let completion = binary()
        .env("COMPLETE", "bash")
        .env("RADARR_BASE_URL", "ftp://bad")
        .output()
        .expect("radarr runs");
    assert!(completion.status.success(), "{completion:?}");
    let script = String::from_utf8_lossy(&completion.stdout);
    assert!(script.contains("COMPLETE"), "registration script: {script}");
    assert!(script.contains("complete"), "registration script: {script}");
    assert!(completion.stderr.is_empty(), "{completion:?}");

    let version = binary().arg("--version").output().expect("radarr runs");
    assert!(version.status.success(), "{version:?}");
    assert!(
        String::from_utf8_lossy(&version.stdout).starts_with("radarr "),
        "{version:?}"
    );
}

#[test]
fn completions_generates_nushell_script() {
    radarr()
        .args(["completions", "nushell"])
        .assert()
        .success()
        .stdout(contains("export extern radarr"));
}

#[test]
fn man_generates_pages() {
    let dir = std::env::temp_dir().join(format!("radarr-man-test-{}", std::process::id()));
    radarr()
        .args(["man", dir.to_str().unwrap()])
        .assert()
        .success();
    assert!(dir.join("radarr.1").exists());
}

#[test]
fn help_lists_verbosity_flags() {
    radarr()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("--verbose").and(contains("--quiet")));
}

#[test]
fn verbosity_flag_parses() {
    // `-v` parses on the top-level command; completions short-circuit before any client.
    radarr()
        .args(["-v", "completions", "bash"])
        .assert()
        .success();
}

#[test]
fn provider_help_lists_create_and_update() {
    for noun in [
        "indexers",
        "download-clients",
        "import-lists",
        "notifications",
        "metadata",
    ] {
        radarr()
            .args([noun, "--help"])
            .assert()
            .success()
            .stdout(predicates::str::is_match(r"(?m)^\s+create\b").unwrap())
            .stdout(predicates::str::is_match(r"(?m)^\s+update\b").unwrap());
    }
}

#[test]
fn provider_help_lists_bulk_edit_and_bulk_delete() {
    for noun in ["indexers", "download-clients", "import-lists"] {
        radarr()
            .args([noun, "--help"])
            .assert()
            .success()
            .stdout(predicates::str::is_match(r"(?m)^\s+bulk-edit\b").unwrap())
            .stdout(predicates::str::is_match(r"(?m)^\s+bulk-delete\b").unwrap());
    }
}

#[test]
fn notifications_and_metadata_help_omit_bulk_commands() {
    for noun in ["notifications", "metadata"] {
        radarr().args([noun, "--help"]).assert().success().stdout(
            predicates::str::is_match(r"(?m)^\s+bulk-(?:edit|delete)\b")
                .unwrap()
                .not(),
        );
    }
}

#[test]
fn provider_create_update_and_get_help_state_the_body_and_mask_rules() {
    for noun in [
        "indexers",
        "download-clients",
        "import-lists",
        "notifications",
        "metadata",
    ] {
        for verb in ["create", "update"] {
            radarr()
                .args([noun, verb, "--help"])
                .assert()
                .success()
                .stdout(
                    contains("a JSON body")
                        .and(contains("Radarr tests it first"))
                        .and(contains("--file <PATH>"))
                        .and(contains("--force-save"))
                        .and(contains("`********`")),
                );
        }
        radarr()
            .args([noun, "get", "--help"])
            .assert()
            .success()
            .stdout(contains("secrets masked"));
    }
}

/// Runs `radarr` with `args` and no API key, asserting a clap usage error
/// (exit 2) mentioning `expected` that never reached configuration.
fn assert_usage_error_before_configuration_access(args: &[&str], expected: &str) {
    radarr()
        .args(args)
        .assert()
        .code(2)
        .stderr(contains(expected).and(contains("no API key configured").not()));
}

#[test]
fn provider_bulk_edit_tag_flags_require_each_other_before_configuration_access() {
    for noun in ["indexers", "download-clients", "import-lists"] {
        assert_usage_error_before_configuration_access(
            &[noun, "bulk-edit", "--ids", "1", "--tags", "2"],
            "--apply-tags",
        );
        assert_usage_error_before_configuration_access(
            &[noun, "bulk-edit", "--ids", "1", "--apply-tags", "add"],
            "--tags",
        );
    }
}

#[test]
fn provider_bulk_edit_without_an_edit_flag_is_rejected_before_any_request() {
    for noun in ["indexers", "download-clients", "import-lists"] {
        let radarr = Radarr::new();
        let run = radarr.run([noun, "bulk-edit", "--ids", "1"]);
        assert!(
            run.failure(2)
                .contains("name at least one setting to change"),
            "{noun}: {run:?}"
        );
        assert_eq!(radarr.requests(), [], "{noun}");
    }
}

#[test]
fn movies_bulk_edit_rejects_an_unknown_apply_tags_mode_before_configuration_access() {
    assert_usage_error_before_configuration_access(
        &[
            "movies",
            "bulk-edit",
            "--ids",
            "1",
            "--tags",
            "2",
            "--apply-tags",
            "bogus",
        ],
        "[possible values: add, remove, replace]",
    );
}

#[test]
fn movies_bulk_delete_old_exclusion_flag_is_rejected_before_configuration_access() {
    assert_usage_error_before_configuration_access(
        &[
            "movies",
            "bulk-delete",
            "--ids",
            "1",
            "--add-import-list-exclusion",
        ],
        "unexpected argument '--add-import-list-exclusion'",
    );
}

#[test]
fn provider_bulk_edit_bool_flags_take_an_explicit_value() {
    assert_usage_error_before_configuration_access(
        &["indexers", "bulk-edit", "--ids", "1", "--enable-rss"],
        "--enable-rss",
    );
    assert_usage_error_before_configuration_access(
        &[
            "download-clients",
            "bulk-edit",
            "--ids",
            "1",
            "--enable",
            "yes",
        ],
        "--enable",
    );
}

#[test]
fn import_lists_bulk_edit_minimum_availability_uses_radarr_spelling() {
    assert_usage_error_before_configuration_access(
        &[
            "import-lists",
            "bulk-edit",
            "--ids",
            "1",
            "--minimum-availability",
            "in-cinemas",
        ],
        "inCinemas",
    );
}

#[test]
fn provider_bulk_zero_ids_are_rejected_before_configuration_access() {
    for (noun, edit_flag) in [
        ("indexers", "--enable-rss"),
        ("download-clients", "--enable"),
        ("import-lists", "--enabled"),
    ] {
        assert_usage_error_before_configuration_access(
            &[noun, "bulk-edit", "--ids", "3,0", edit_flag, "true"],
            "--ids",
        );
        assert_usage_error_before_configuration_access(
            &[noun, "bulk-delete", "--ids", "0"],
            "--ids",
        );
        assert_usage_error_before_configuration_access(
            &[
                noun,
                "bulk-edit",
                "--ids",
                "3",
                "--tags",
                "0",
                "--apply-tags",
                "add",
            ],
            "--tags",
        );
    }
    assert_usage_error_before_configuration_access(
        &[
            "import-lists",
            "bulk-edit",
            "--ids",
            "3",
            "--quality-profile-id",
            "0",
        ],
        "--quality-profile-id",
    );
}

/// Runs `movies bulk-delete` with `flags` and asserts the one request it
/// sends is a DELETE /api/v3/movie/editor whose body is exactly `body`.
fn assert_movies_bulk_delete_sends(flags: &[&str], body: &serde_json::Value) {
    let radarr = Radarr::new();
    radarr.respond(Method::DELETE, "/api/v3/movie/editor", Canned::ok());

    radarr
        .run([&["-y", "movies", "bulk-delete"][..], flags].concat())
        .success();

    let sent: Vec<_> = radarr
        .requests()
        .iter()
        .map(|request| {
            (
                request.method().clone(),
                request.path(),
                request.body().cloned(),
            )
        })
        .collect();
    assert_eq!(
        sent,
        [(
            Method::DELETE,
            "/api/v3/movie/editor".to_owned(),
            Some(body.clone())
        )]
    );
}

#[test]
fn movies_bulk_delete_without_flags_keeps_files_and_adds_no_exclusion() {
    assert_movies_bulk_delete_sends(
        &["--ids", "1"],
        &serde_json::json!({"movieIds": [1], "deleteFiles": false, "addImportExclusion": false}),
    );
}

#[test]
fn movies_bulk_delete_delete_files_sends_delete_files() {
    assert_movies_bulk_delete_sends(
        &["--ids", "1", "--delete-files"],
        &serde_json::json!({"movieIds": [1], "deleteFiles": true, "addImportExclusion": false}),
    );
}

#[test]
fn movies_bulk_delete_add_import_list_exclusion_sends_add_import_exclusion() {
    assert_movies_bulk_delete_sends(
        &["--ids", "1", "--add-import-exclusion"],
        &serde_json::json!({"movieIds": [1], "deleteFiles": false, "addImportExclusion": true}),
    );
}

/// The requests `radarr` received for `method` and the encoded `path`.
fn sent_to(radarr: &Radarr, method: &Method, path: &str) -> Vec<RequestSpec> {
    radarr
        .requests()
        .into_iter()
        .filter(|request| request.method() == method && request.path() == path)
        .collect()
}

#[test]
fn download_clients_test_all_reports_results_when_radarr_answers_400() {
    let radarr = Radarr::new();
    radarr
        .respond(
            Method::POST,
            "/api/v3/downloadclient/testall",
            Canned::status(400).with_json(&serde_json::json!([
                {"id": 1, "isValid": true, "validationFailures": []},
                {"id": 2, "isValid": false, "validationFailures": [
                    {"propertyName": "Host", "errorMessage": "Unable to connect to qBittorrent", "severity": "error"}
                ]}
            ])),
        )
        .respond(
            Method::GET,
            "/api/v3/downloadclient",
            Canned::json(&serde_json::json!([
                {"id": 1, "name": "SABnzbd"},
                {"id": 2, "name": "qBittorrent"}
            ])),
        );

    let run = radarr.run(["download-clients", "test-all"]);
    assert_eq!(
        run.failure(3),
        "radarr: 1 of 2 download client tests failed\n"
    );
    let stdout = &run.out;
    assert!(
        stdout.contains("SABnzbd") && stdout.contains("qBittorrent"),
        "{stdout}"
    );
    assert_eq!(
        sent_to(&radarr, &Method::POST, "/api/v3/downloadclient/testall").len(),
        1
    );
    assert_eq!(
        sent_to(&radarr, &Method::GET, "/api/v3/downloadclient").len(),
        1
    );
}

/// A Radarr 6.4.4 `GET /api/v3/config/host` body: `allowedHosts` and
/// `trustedNetworks` are present as `""`, and `password` carries the stored
/// hash while `passwordConfirmation` is `""`.
fn stored_host_config() -> serde_json::Value {
    serde_json::json!({
        "id": 1,
        "bindAddress": "*",
        "port": 7878,
        "sslPort": 9898,
        "enableSsl": false,
        "launchBrowser": true,
        "authenticationMethod": "forms",
        "authenticationRequired": "enabled",
        "analyticsEnabled": true,
        "username": "admin",
        "password": "admin-password",
        "passwordConfirmation": "",
        "logLevel": "info",
        "logSizeLimit": 1,
        "consoleLogLevel": "",
        "branch": "master",
        "apiKey": "0123456789abcdef0123456789abcdef",
        "sslCertPath": "",
        "sslCertPassword": "cert-password",
        "urlBase": "",
        "instanceName": "Radarr",
        "applicationUrl": "",
        "updateAutomatically": false,
        "updateMechanism": "docker",
        "updateScriptPath": "",
        "proxyEnabled": true,
        "proxyType": "http",
        "proxyHostname": "proxy.local",
        "proxyPort": 8080,
        "proxyUsername": "proxy-user",
        "proxyPassword": "proxy-password",
        "proxyBypassFilter": "",
        "proxyBypassLocalAddresses": true,
        "certificateValidation": "enabled",
        "backupFolder": "Backups",
        "backupInterval": 7,
        "backupRetention": 28,
        "trustCgnatIpAddresses": false,
        "allowedHosts": "",
        "trustedNetworks": ""
    })
}

#[test]
fn settings_host_set_round_trips_masked_get_output_with_real_secrets() {
    let current = stored_host_config();
    let radarr = Radarr::new();
    radarr
        .respond(Method::GET, "/api/v3/config/host", Canned::json(&current))
        .respond(
            Method::PUT,
            "/api/v3/config/host/{id}",
            Canned::status(202).with_json(&current),
        );

    let get = radarr.run(["settings", "host", "get", "--output", "json"]);
    let masked = get.success();
    assert!(
        masked.contains("\"allowedHosts\"") && !masked.contains("proxy-password"),
        "{masked}"
    );
    let masked_json: serde_json::Value = serde_json::from_str(masked).unwrap();
    assert_eq!(
        masked_json["password"],
        serde_json::json!(radarr_core::REDACTION_MASK)
    );
    assert_eq!(
        masked_json["proxyPassword"],
        serde_json::json!(radarr_core::REDACTION_MASK)
    );

    let set = radarr.run_with_stdin(
        [
            "-y", "settings", "host", "set", "--file", "-", "--output", "json",
        ],
        masked,
    );
    assert!(!set.success().contains("proxy-password"), "{set:?}");

    // One GET for `settings host get`, one for `settings host set` to restore the
    // masked secrets.
    assert_eq!(
        sent_to(&radarr, &Method::GET, "/api/v3/config/host").len(),
        2
    );
    let puts = sent_to(&radarr, &Method::PUT, "/api/v3/config/host/1");
    assert_eq!(puts.len(), 1, "{puts:?}");
    let body = puts[0].body().expect("the PUT has a body");
    for (key, value) in [
        ("allowedHosts", ""),
        ("trustedNetworks", ""),
        ("password", "admin-password"),
        ("passwordConfirmation", ""),
        ("apiKey", "0123456789abcdef0123456789abcdef"),
        ("sslCertPassword", "cert-password"),
        ("proxyPassword", "proxy-password"),
    ] {
        assert_eq!(body[key], serde_json::json!(value), "{key} in {body}");
    }
}

/// A `MovieFileResource` as Radarr returns it from `GET /moviefile`.
fn movie_file(id: i32, movie_id: i32, relative_path: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "movieId": movie_id,
        "relativePath": relative_path,
        "path": format!("/movies/Movie {movie_id}/{relative_path}"),
        "size": 8_563_801_324_i64,
        "dateAdded": "2026-10-01T12:00:00Z",
        "sceneName": "Movie.2024.1080p.WEB-DL.DDP5.1.H.264-NTb",
        "releaseGroup": "NTb",
        "edition": "",
        "languages": [{"id": 1, "name": "English"}],
        "quality": {
            "quality": {
                "id": 3,
                "name": "WEBDL-1080p",
                "source": "webdl",
                "resolution": 1080,
                "modifier": "none"
            },
            "revision": {"version": 1, "real": 0, "isRepack": false}
        },
        "customFormats": [],
        "customFormatScore": 0,
        "indexerFlags": 0,
        "originalFilePath": format!("Movie.2024.1080p.WEB-DL.DDP5.1.H.264-NTb/{relative_path}"),
        "qualityCutoffNotMet": false
    })
}

#[test]
fn movie_files_help_lists_edit_operations() {
    radarr()
        .args(["movie-files", "--help"])
        .assert()
        .success()
        .stdout(
            predicates::str::is_match(r"(?m)^\s+update\b")
                .unwrap()
                .and(predicates::str::is_match(r"(?m)^\s+bulk-edit\b").unwrap())
                .and(predicates::str::is_match(r"(?m)^\s+bulk-delete\b").unwrap()),
        );
}

#[test]
fn movie_files_bulk_delete_without_ids_or_with_a_non_positive_id_is_a_usage_error() {
    radarr()
        .args(["movie-files", "bulk-delete"])
        .assert()
        .code(2)
        .stderr(
            contains("the following required arguments were not provided")
                .and(contains("--ids <IDS>"))
                .and(contains("no API key configured").not()),
        );
    assert_usage_error_before_configuration_access(
        &["movie-files", "bulk-delete", "--ids", "4,0"],
        "invalid value '0' for '--ids <IDS>'",
    );
    assert_usage_error_before_configuration_access(
        &["movie-files", "bulk-delete", "--ids=-1"],
        "invalid value '-1' for '--ids <IDS>'",
    );
}

/// Asserts every `GET /api/v3/moviefile` lookup carried `ids` as repeated
/// `movieFileIds` pairs, every bulk DELETE sent `body`, and each was sent
/// `times` times.
fn assert_bulk_delete_requests(
    radarr: &Radarr,
    ids: &[&str],
    body: &serde_json::Value,
    times: usize,
) {
    let lookups = sent_to(radarr, &Method::GET, "/api/v3/moviefile");
    assert_eq!(lookups.len(), times, "{lookups:?}");
    let expected: Vec<(String, String)> = ids
        .iter()
        .map(|id| ("movieFileIds".to_owned(), (*id).to_owned()))
        .collect();
    for lookup in &lookups {
        assert_eq!(lookup.query(), expected.as_slice(), "{lookup:?}");
    }
    let deletes = sent_to(radarr, &Method::DELETE, "/api/v3/moviefile/bulk");
    assert_eq!(deletes.len(), times, "{deletes:?}");
    for delete in &deletes {
        assert_eq!(delete.body(), Some(body), "{delete:?}");
    }
}

#[test]
fn movie_files_bulk_delete_prints_the_receipt_as_json_csv_and_table() {
    use predicates::Predicate as _;

    let radarr = Radarr::new();
    radarr
        .respond(
            Method::GET,
            "/api/v3/moviefile",
            Canned::json(&serde_json::json!([
                movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv"),
                movie_file(102, 1, "Movie (2024) Bluray-2160p.mkv")
            ])),
        )
        .respond(Method::DELETE, "/api/v3/moviefile/bulk", Canned::ok());

    let run = |output: &str| {
        radarr
            .run([
                "-y",
                "--output",
                output,
                "movie-files",
                "bulk-delete",
                "--ids",
                "101,102",
            ])
            .success()
            .to_owned()
    };
    let json: serde_json::Value = serde_json::from_str(&run("json")).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"operation": "bulk-delete", "movieFileIds": [101, 102], "count": 2, "queued": false})
    );
    assert_eq!(
        run("csv"),
        "Operation,Movie File ID,Count,Queued\nbulk-delete,101,2,false\nbulk-delete,102,2,false\n"
    );
    let table = run("table");
    assert!(
        predicates::str::is_match(
            r"(?m)^\|\s*Operation\s*\|\s*Movie File ID\s*\|\s*Count\s*\|\s*Queued\s*\|$"
        )
        .unwrap()
        .eval(&table),
        "{table}"
    );
    for id in ["101", "102"] {
        let row = format!(r"(?m)^\|\s*bulk-delete\s*\|\s*{id}\s*\|\s*2\s*\|\s*No\s*\|$");
        assert!(
            predicates::str::is_match(row).unwrap().eval(&table),
            "{table}"
        );
    }
    assert_bulk_delete_requests(
        &radarr,
        &["101", "102"],
        &serde_json::json!({"movieFileIds": [101, 102]}),
        3,
    );
}

#[test]
fn movie_files_bulk_delete_removes_duplicate_ids_from_the_request_and_receipt() {
    let radarr = Radarr::new();
    radarr
        .respond(
            Method::GET,
            "/api/v3/moviefile",
            Canned::json(&serde_json::json!([movie_file(
                1,
                1,
                "Movie (2024) WEBDL-1080p.mkv"
            )])),
        )
        .respond(Method::DELETE, "/api/v3/moviefile/bulk", Canned::ok());

    let run = radarr.run([
        "-y",
        "--output",
        "json",
        "movie-files",
        "bulk-delete",
        "--ids",
        "1,1",
    ]);

    let json: serde_json::Value = serde_json::from_str(run.success()).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"operation": "bulk-delete", "movieFileIds": [1], "count": 1, "queued": false})
    );
    assert_bulk_delete_requests(
        &radarr,
        &["1"],
        &serde_json::json!({"movieFileIds": [1]}),
        1,
    );
}

#[test]
fn movie_files_update_puts_the_document_and_prints_it_like_get() {
    let radarr = Radarr::new();
    let mut edited = movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv");
    edited["releaseGroup"] = serde_json::json!("FLUX");
    edited["edition"] = serde_json::json!("Director's Cut");
    radarr.respond(
        Method::PUT,
        "/api/v3/moviefile/{id}",
        Canned::status(202).with_json(&edited),
    );

    let run = radarr.run_with_stdin(
        [
            "--output",
            "csv",
            "movie-files",
            "update",
            "101",
            "--file",
            "-",
        ],
        &edited.to_string(),
    );
    assert_eq!(
        run.success(),
        "id,movieId,path,size,releaseGroup,edition,dateAdded\n\
         101,1,/movies/Movie 1/Movie (2024) WEBDL-1080p.mkv,8563801324,FLUX,Director's Cut,2026-10-01T12:00:00Z\n"
    );
    let puts = sent_to(&radarr, &Method::PUT, "/api/v3/moviefile/101");
    assert_eq!(puts.len(), 1, "{:?}", radarr.requests());
    assert_eq!(puts[0].body(), Some(&edited));
}

#[test]
fn movie_files_update_and_bulk_edit_malformed_stdin_fail_before_any_request() {
    let radarr = Radarr::new();
    radarr.server().fallback(Canned::status(202));

    for (args, input) in [
        (
            &["movie-files", "update", "101", "--file", "-"][..],
            r#"{"id": 101, "quality": "#,
        ),
        (
            &["movie-files", "bulk-edit", "--file", "-"],
            r#"[{"id": 101, "releaseGroup": "#,
        ),
        (
            &["movie-files", "bulk-edit", "--file", "-"],
            r#"{"id": 101}"#,
        ),
    ] {
        let run = radarr.run_with_stdin(args.iter().copied(), input);
        assert!(
            run.failure(2)
                .contains("the JSON body does not have the expected shape"),
            "{run:?}"
        );
    }
    assert_eq!(radarr.requests(), []);
}

#[test]
fn movie_files_bulk_edit_sends_the_array_and_prints_it_like_list() {
    let radarr = Radarr::new();
    let sparse = serde_json::json!([
        {"id": 101, "releaseGroup": "FLUX"},
        {"id": 205, "releaseGroup": "FLUX"}
    ]);
    let mut first = movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv");
    first["releaseGroup"] = serde_json::json!("FLUX");
    let mut second = movie_file(205, 2, "Other (2023) WEBDL-1080p.mkv");
    second["releaseGroup"] = serde_json::json!("FLUX");
    radarr.respond(
        Method::PUT,
        "/api/v3/moviefile/bulk",
        Canned::json(&serde_json::json!([first, second])),
    );

    let run = radarr.run_with_stdin(
        ["--output", "csv", "movie-files", "bulk-edit", "--file", "-"],
        &sparse.to_string(),
    );
    assert_eq!(
        run.success(),
        "id,movieId,relativePath,size,quality\n\
         101,1,Movie (2024) WEBDL-1080p.mkv,8563801324,WEBDL-1080p\n\
         205,2,Other (2023) WEBDL-1080p.mkv,8563801324,WEBDL-1080p\n"
    );
    let puts = sent_to(&radarr, &Method::PUT, "/api/v3/moviefile/bulk");
    assert_eq!(puts.len(), 1, "{:?}", radarr.requests());
    assert_eq!(puts[0].body(), Some(&sparse));
}

#[test]
fn movie_files_get_output_round_trips_through_update() {
    let radarr = Radarr::new();
    radarr.respond(
        Method::GET,
        "/api/v3/moviefile/{id}",
        Canned::json(&movie_file(101, 1, "Movie (2024) WEBDL-1080p.mkv")),
    );

    let got = radarr.run(["--output", "json", "movie-files", "get", "101"]);
    let file: serde_json::Value = serde_json::from_str(got.success()).unwrap();
    assert_eq!(
        sent_to(&radarr, &Method::GET, "/api/v3/moviefile/101").len(),
        1
    );

    radarr.respond(
        Method::PUT,
        "/api/v3/moviefile/{id}",
        Canned::status(202).with_json(&file),
    );
    radarr
        .run_with_stdin(
            [
                "--output",
                "json",
                "movie-files",
                "update",
                "101",
                "--file",
                "-",
            ],
            &file.to_string(),
        )
        .success();
    let puts = sent_to(&radarr, &Method::PUT, "/api/v3/moviefile/101");
    assert_eq!(puts.len(), 1, "{:?}", radarr.requests());
    assert_eq!(puts[0].body(), Some(&file));
}

#[test]
fn custom_formats_bulk_usage_errors_are_rejected_before_configuration_access() {
    assert_usage_error_before_configuration_access(
        &[
            "custom-formats",
            "bulk-edit",
            "--ids",
            "1,2",
            "--include-custom-format-when-renaming",
            "maybe",
        ],
        "--include-custom-format-when-renaming",
    );
    for verb in ["bulk-edit", "bulk-delete"] {
        assert_usage_error_before_configuration_access(&["custom-formats", verb], "--ids");
    }
    assert_usage_error_before_configuration_access(
        &[
            "custom-formats",
            "bulk-edit",
            "--ids",
            "0",
            "--include-custom-format-when-renaming",
            "true",
        ],
        "--ids",
    );
    assert_usage_error_before_configuration_access(
        &["custom-formats", "bulk-delete", "--ids", "3,0"],
        "--ids",
    );
    assert_usage_error_before_configuration_access(
        &["custom-formats", "bulk-edit", "--ids", "3"],
        "--include-custom-format-when-renaming",
    );
}

#[test]
fn filesystem_commands_parse_and_require_paths() {
    assert_parses(&["filesystem", "browse"]);
    assert_parses(&[
        "filesystem",
        "browse",
        "--path",
        "/media/",
        "--include-files",
        "--allow-folders-without-trailing-slashes",
    ]);
    assert_parses(&["filesystem", "type", "/media/"]);
    assert_parses(&["filesystem", "media-files", "/media/"]);
    for command in ["type", "media-files"] {
        radarr()
            .args(["filesystem", command])
            .assert()
            .code(2)
            .stderr(contains("<PATH>"));
    }
}

#[test]
fn filesystem_browse_flags_parent_and_empty_output_as_json() {
    let both = [true, false];
    let cases = both.into_iter().flat_map(|parent| {
        both.into_iter()
            .flat_map(move |populated| both.map(move |flags| (parent, populated, flags)))
    });
    for (parent, populated, flags) in cases {
        let radarr = Radarr::new();
        let mut body = serde_json::json!({"directories":[],"files":[]});
        if parent {
            body["parent"] = serde_json::json!("/");
        }
        if populated {
            body["directories"] =
                serde_json::json!([{"type":"folder","name":"Movies","path":"/media/Movies/"}]);
        }
        radarr.respond(Method::GET, "/api/v3/filesystem", Canned::json(&body));
        let mut args = vec!["filesystem", "browse"];
        if flags {
            args.extend([
                "--path",
                "/media/",
                "--include-files",
                "--allow-folders-without-trailing-slashes",
            ]);
        }
        let run = radarr.run(args);
        let stdout: serde_json::Value = serde_json::from_str(run.success()).unwrap();
        assert_eq!(stdout.get("parent").is_some(), parent, "{stdout}");
        assert_eq!(
            stdout["directories"].as_array().map(Vec::len),
            Some(usize::from(populated)),
            "{stdout}"
        );
        let requests = radarr.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].path(), "/api/v3/filesystem");
        let expected: Vec<(String, String)> = if flags {
            vec![
                ("path".into(), "/media/".into()),
                ("includeFiles".into(), "true".into()),
                ("allowFoldersWithoutTrailingSlashes".into(), "true".into()),
            ]
        } else {
            vec![]
        };
        assert_eq!(requests[0].query(), expected.as_slice());
    }
}

#[test]
fn filesystem_media_files_populated_and_empty() {
    for populated in [true, false] {
        let radarr = Radarr::new();
        let body = if populated {
            serde_json::json!([{"name":"film.mkv","relativePath":"sub/film.mkv","path":"/incoming/sub/film.mkv"}])
        } else {
            serde_json::json!([])
        };
        radarr.respond(
            Method::GET,
            "/api/v3/filesystem/mediafiles",
            Canned::json(&body),
        );
        let run = radarr.run(["filesystem", "media-files", "/incoming/"]);
        let stdout = run.success();
        assert_eq!(stdout.contains("sub/film.mkv"), populated);
        assert_eq!(stdout.contains("No results."), !populated);
        let requests = sent_to(&radarr, &Method::GET, "/api/v3/filesystem/mediafiles");
        assert_eq!(requests.len(), 1, "{:?}", radarr.requests());
        assert!(
            requests[0]
                .query()
                .contains(&("path".to_owned(), "/incoming/".to_owned())),
            "{:?}",
            requests[0]
        );
    }
}

/// Serves `provider` from `GET {endpoint}` and `GET {endpoint}/{id}`, then
/// checks `get` and `list` in every format. JSON shows the mask and never
/// `raw`; csv and table carry no provider fields, so they only must not show
/// `raw`.
#[expect(clippy::expect_used, reason = "the fixture has an id")]
fn assert_provider_secret_masked(
    command: &str,
    endpoint: &str,
    get_args: &[&str],
    provider: &serde_json::Value,
    raw: &str,
) {
    let radarr = Radarr::new();
    let id = provider
        .get("id")
        .and_then(serde_json::Value::as_i64)
        .expect("fixture id");
    radarr
        .respond(
            Method::GET,
            &format!("{endpoint}/{id}"),
            Canned::json(provider),
        )
        .respond(
            Method::GET,
            endpoint,
            Canned::json(&serde_json::json!([provider])),
        );

    let run = |args: &[&str], format: &str| -> String {
        radarr
            .run([&["--output", format, command][..], args].concat())
            .success()
            .to_owned()
    };

    for args in [get_args, &["list"]] {
        let stdout = run(args, "json");
        assert!(
            stdout.contains("********"),
            "{command} {args:?} json shows the mask: {stdout}"
        );
        for format in ["json", "csv", "table"] {
            let shown = run(args, format);
            assert!(
                !shown.contains(raw),
                "{command} {args:?} {format} hides the secret: {shown}"
            );
        }
    }
}

#[test]
fn indexers_get_and_list_mask_secret_fields() {
    assert_provider_secret_masked(
        "indexers",
        "/api/v3/indexer",
        &["get", "7"],
        &serde_json::json!({
            "id": 7, "name": "Nzbgeek", "implementation": "Newznab",
            "configContract": "NewznabSettings", "protocol": "usenet", "priority": 25, "enableRss": true,
            "fields": [
                {"order": 0, "name": "baseUrl", "label": "URL", "privacy": "normal", "value": "https://api.nzbgeek.example"},
                {"order": 1, "name": "apiKey", "label": "API Key", "privacy": "apiKey", "value": "raw-secret-indexer"}
            ]
        }),
        "raw-secret-indexer",
    );
}

#[test]
fn download_clients_get_and_list_mask_secret_fields() {
    assert_provider_secret_masked(
        "download-clients",
        "/api/v3/downloadclient",
        &["get", "2"],
        &serde_json::json!({
            "id": 2, "name": "SABnzbd", "implementation": "Sabnzbd",
            "configContract": "SabnzbdSettings", "protocol": "usenet", "priority": 1, "enable": true,
            "fields": [
                {"order": 0, "name": "host", "label": "Host", "privacy": "normal", "value": "sab.example"},
                {"order": 1, "name": "password", "label": "Password", "privacy": "password", "value": "raw-secret-downloadclient"}
            ]
        }),
        "raw-secret-downloadclient",
    );
}

#[test]
fn import_lists_get_and_list_mask_secret_fields() {
    assert_provider_secret_masked(
        "import-lists",
        "/api/v3/importlist",
        &["get", "3"],
        &serde_json::json!({
            "id": 3, "name": "Popular", "implementation": "TraktPopularImport",
            "configContract": "TraktPopularSettings", "enabled": false, "enableAuto": true, "qualityProfileId": 4,
            "fields": [
                {"order": 0, "name": "authUser", "label": "Auth User", "privacy": "normal", "value": "visible-auth-user"},
                {"order": 1, "name": "accessToken", "label": "Access Token", "privacy": "apiKey", "value": "raw-secret-importlist"}
            ]
        }),
        "raw-secret-importlist",
    );
}

#[test]
fn notifications_get_and_list_mask_secret_fields() {
    assert_provider_secret_masked(
        "notifications",
        "/api/v3/notification",
        &["get", "4"],
        &serde_json::json!({
            "id": 4, "name": "Pushover", "implementation": "Pushover",
            "configContract": "PushoverSettings", "onGrab": true, "onDownload": true, "onUpgrade": false,
            "fields": [
                {"order": 0, "name": "apiKey", "label": "API Key", "privacy": "apiKey", "value": "raw-secret-notification"},
                {"order": 1, "name": "userKey", "label": "User Key", "privacy": "userName", "value": "visible-user-key"}
            ]
        }),
        "raw-secret-notification",
    );
}

#[test]
fn metadata_get_and_list_mask_secret_fields() {
    assert_provider_secret_masked(
        "metadata",
        "/api/v3/metadata",
        &["get", "5"],
        &serde_json::json!({
            "id": 5, "name": "Emby (Legacy)", "implementation": "MediaBrowserMetadata",
            "configContract": "MediaBrowserMetadataSettings", "enable": true,
            "fields": [
                {"order": 0, "name": "movieMetadata", "label": "Movie Metadata", "privacy": "normal", "value": true},
                {"order": 1, "name": "password", "label": "Password", "privacy": "password", "value": "raw-secret-metadata"}
            ]
        }),
        "raw-secret-metadata",
    );
}
