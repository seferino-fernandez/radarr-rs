//! The library entry point run in-process with injected streams.

use std::process::ExitCode;

use radarr_core::env::MapEnv;

/// A configuration that fails to load: the base URL scheme is not http(s).
fn bad_config() -> MapEnv {
    MapEnv::new()
        .with("RADARR_CONFIG", "/nonexistent/radarr-in-process.toml")
        .with("RADARR_BASE_URL", "ftp://bad")
        .with("RADARR_API_KEY", "test-key")
}

struct Run {
    code: ExitCode,
    out: String,
    err: String,
}

fn run(args: &[&str], stdin: &str) -> Run {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = radarr_cli::run_with_env(
        args.iter().copied(),
        &bad_config(),
        &mut out,
        &mut err,
        radarr_cli::Input::new(&mut stdin.as_bytes()),
    );
    Run {
        code,
        out: String::from_utf8_lossy(&out).into_owned(),
        err: String::from_utf8_lossy(&err).into_owned(),
    }
}

#[test]
fn help_is_written_to_out_with_status_zero() {
    let run = run(&["radarr", "--help"], "");
    assert_eq!(run.code, ExitCode::SUCCESS);
    assert!(run.out.contains("Usage: radarr"), "help: {}", run.out);
    assert!(run.out.contains("movies"), "help lists groups: {}", run.out);
    assert_eq!(run.err, "");
}

/// `CLICOLOR_FORCE` colours the process's own streams without a terminal, so
/// the help test runs again in a process that has it set.
#[test]
fn help_is_plain_when_the_process_streams_take_colour() {
    let test = "in_process::help_is_written_to_out_with_status_zero";
    let rerun = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test])
        .env_remove("NO_COLOR")
        .env("CLICOLOR_FORCE", "1")
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&rerun.stdout);
    assert!(report.contains("1 passed"), "{report}");
}

#[test]
fn an_unknown_subcommand_is_a_usage_error_on_err() {
    let run = run(&["radarr", "nope"], "");
    assert_eq!(run.code, ExitCode::from(2));
    assert_eq!(run.out, "");
    assert!(run.err.contains("unrecognized subcommand"), "{}", run.err);
}

#[test]
fn version_is_written_to_out() {
    let run = run(&["radarr", "--version"], "");
    assert_eq!(run.code, ExitCode::SUCCESS);
    assert!(run.out.starts_with("radarr "), "version: {}", run.out);
}

#[test]
fn completions_need_no_config() {
    let run = run(&["radarr", "completions", "zsh"], "");
    assert_eq!(run.code, ExitCode::SUCCESS, "stderr: {}", run.err);
    assert!(
        run.out.starts_with("#compdef radarr"),
        "script: {}",
        run.out
    );
    assert_eq!(run.err, "");
}

#[test]
fn a_malformed_json_body_is_reported_before_a_bad_config() {
    let config_only = run(&["radarr", "tags", "list"], "");
    assert_eq!(
        config_only.code,
        ExitCode::FAILURE,
        "the config really is bad"
    );
    assert!(
        config_only.err.contains("invalid RADARR_BASE_URL"),
        "{}",
        config_only.err
    );

    let run = run(
        &["radarr", "custom-formats", "create", "--file", "-"],
        "{not json",
    );
    assert_eq!(run.code, ExitCode::from(2), "stderr: {}", run.err);
    assert_eq!(run.out, "");
    assert!(
        run.err.starts_with(
            "radarr: the JSON body does not have the expected shape (line 1, column 2)\n"
        ),
        "{}",
        run.err
    );
    assert!(!run.err.contains("config"), "{}", run.err);
}

#[test]
fn a_missing_json_file_is_a_usage_error() {
    let run = run(
        &[
            "radarr",
            "custom-formats",
            "create",
            "--file",
            "/nonexistent/radarr-in-process.json",
        ],
        "",
    );
    assert_eq!(run.code, ExitCode::from(2), "stderr: {}", run.err);
    assert!(
        run.err.starts_with(
            "radarr: invalid input for file: cannot read JSON from /nonexistent/radarr-in-process.json: "
        ),
        "{}",
        run.err
    );
}
