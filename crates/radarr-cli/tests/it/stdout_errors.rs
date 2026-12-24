//! Tests for stdout write failures: a closed pipe exits 0 silently, a full
//! device fails with `radarr: failed writing to stdout: ...`, and no path
//! panics. Runs in-process with an `out` that fails like the real stream.

use std::io::{self, Write};
use std::process::ExitCode;

use radarr_core::env::MapEnv;
use radarr_core::testing::Canned;
use radarr_core::{Method, RadarrClient, SecretString};

use crate::common::{KEY, Radarr};

/// An `out` whose every write fails with `error`.
struct Failing(fn() -> io::Error);

impl Write for Failing {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err((self.0)())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err((self.0)())
    }
}

/// The error a write to `/dev/full` reports.
fn device_full() -> io::Error {
    io::Error::from_raw_os_error(28)
}

/// The error a write to a pipe whose reader has gone reports.
fn broken_pipe() -> io::Error {
    io::Error::from(io::ErrorKind::BrokenPipe)
}

/// A Radarr answering `GET /api/v3/indexer/1` with a minimal indexer.
fn indexer_server() -> Radarr {
    let server = Radarr::new();
    server.respond(
        Method::GET,
        "/api/v3/indexer/{id}",
        Canned::json(&serde_json::json!({
            "id": 1,
            "name": "Test Indexer",
            "implementation": "Torznab",
            "protocol": "torrent",
            "fields": [],
        })),
    );
    server
}

/// A client on `server`'s in-memory transport.
#[expect(
    clippy::expect_used,
    reason = "a fixed test key always builds a client"
)]
fn client_of(server: &Radarr) -> RadarrClient {
    RadarrClient::builder()
        .api_key(SecretString::from(KEY))
        .transport(server.server().clone())
        .build()
        .expect("the test key builds a client")
}

/// Runs `args` against `server` writing stdout into a [`Failing`] `out`.
fn run_failing(server: &Radarr, args: &[&str], error: fn() -> io::Error) -> (ExitCode, String) {
    let argv: Vec<&str> = std::iter::once("radarr")
        .chain(args.iter().copied())
        .collect();
    let mut err = Vec::new();
    let code = radarr_cli::run_with_client(
        argv,
        client_of(server),
        &mut Failing(error),
        &mut err,
        radarr_cli::Input::new(&mut "".as_bytes()),
    );
    (code, String::from_utf8_lossy(&err).into_owned())
}

/// Asserts a full-device write failed cleanly: exit 1, the stdout error on
/// stderr, and no panic.
fn assert_full_device_failure(code: ExitCode, stderr: &str) {
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(
        stderr.contains("failed writing to stdout"),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("No space left on device"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
}

#[test]
fn csv_to_full_device_fails_with_stdout_error() {
    let (code, stderr) = run_failing(
        &indexer_server(),
        &["indexers", "get", "1", "--output", "csv"],
        device_full,
    );
    assert_full_device_failure(code, &stderr);
}

#[test]
fn json_to_full_device_fails_with_stdout_error() {
    let (code, stderr) = run_failing(
        &indexer_server(),
        &["indexers", "get", "1", "--output", "json"],
        device_full,
    );
    assert_full_device_failure(code, &stderr);
}

#[test]
fn csv_to_closed_pipe_exits_zero_silently() {
    let (code, stderr) = run_failing(
        &indexer_server(),
        &["indexers", "get", "1", "--output", "csv"],
        broken_pipe,
    );
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
    assert_eq!(stderr, "");
}

#[test]
fn a_dynamic_completion_to_full_device_fails_with_stdout_error() {
    let mut err = Vec::new();
    let code = radarr_cli::run_with_env(
        ["radarr"],
        &MapEnv::new().with("COMPLETE", "bash"),
        &mut Failing(device_full),
        &mut err,
        radarr_cli::Input::new(&mut "".as_bytes()),
    );
    assert_full_device_failure(code, &String::from_utf8_lossy(&err));
}

#[test]
fn completions_to_full_device_fails_without_panic() {
    let (code, stderr) = run_failing(&Radarr::new(), &["completions", "bash"], device_full);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
}
