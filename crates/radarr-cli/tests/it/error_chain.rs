//! Tests that an error's cause chain prints each cause once.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::ExitCode;

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::json;

use crate::common::{Radarr, Run, empty_config};

/// Runs `radarr` in-process with only `vars` and an empty config file set.
fn run_with(vars: &[(&str, &str)], args: &[&str]) -> Run {
    let (_config, env) = empty_config();
    let env = vars
        .iter()
        .fold(env, |env, &(key, value)| env.with(key, value));
    let argv: Vec<&str> = std::iter::once("radarr")
        .chain(args.iter().copied())
        .collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = radarr_cli::run_with_env(
        argv,
        &env,
        &mut out,
        &mut err,
        radarr_cli::Input::new(&mut "".as_bytes()),
    );
    Run {
        code,
        out: String::from_utf8_lossy(&out).into_owned(),
        err: String::from_utf8_lossy(&err).into_owned(),
    }
}

/// The stderr of a run that must fail.
fn failure_stderr(run: &Run) -> String {
    assert_ne!(run.code, ExitCode::SUCCESS, "radarr should fail: {run:?}");
    run.err.clone()
}

#[test]
fn closed_port_prints_the_transport_cause_once() {
    let stderr = failure_stderr(&run_with(
        &[
            ("RADARR_BASE_URL", "http://127.0.0.1:9"),
            ("RADARR_API_KEY", "test-key"),
        ],
        &["status"],
    ));

    assert_eq!(stderr, "radarr: HTTP transport error: connection refused\n");
    assert_eq!(
        stderr.to_lowercase().matches("connection refused").count(),
        1,
        "{stderr}"
    );
    assert!(!stderr.contains("127.0.0.1"), "{stderr}");
    assert!(!stderr.contains("http://"), "{stderr}");
}

/// The stderr of `radarr status` against a server that reads one request,
/// answers it with `reply` and closes the connection.
#[expect(
    clippy::unwrap_used,
    reason = "a loopback listener serves the one connection the CLI opens"
)]
fn stderr_after_reply(reply: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut byte = [0_u8; 1];
        while !request.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            request.extend_from_slice(&byte);
        }
        stream.write_all(reply).unwrap();
    });
    let run = run_with(
        &[
            ("RADARR_BASE_URL", base_url.as_str()),
            ("RADARR_API_KEY", "test-key"),
        ],
        &["status"],
    );
    server.join().unwrap();
    failure_stderr(&run)
}

#[test]
fn a_connection_closed_without_an_answer_is_named_on_one_line() {
    assert_eq!(
        stderr_after_reply(b""),
        "radarr: HTTP transport error: connection closed early\n"
    );
}

#[test]
fn an_answer_that_is_not_http_prints_its_causes_without_the_url() {
    assert_eq!(
        stderr_after_reply(b"SSH-2.0-OpenSSH_9.9\r\n"),
        "radarr: HTTP transport error\n  caused by: error sending request\n  caused by: client error (SendRequest)\n  caused by: invalid HTTP version parsed\n"
    );
}

#[test]
fn missing_api_key_file_prints_the_os_error_once() {
    let key_file = "/nonexistent/radarr-cli-error-chain-api-key";
    let os_error = std::fs::read_to_string(key_file)
        .expect_err("the key file does not exist")
        .to_string();
    let stderr = failure_stderr(&run_with(
        &[
            ("RADARR_BASE_URL", "http://127.0.0.1:9"),
            ("RADARR_API_KEY_FILE", key_file),
        ],
        &["status"],
    ));

    assert!(
        stderr.contains(&format!("RADARR_API_KEY_FILE {key_file}")),
        "{stderr}"
    );
    assert_eq!(stderr.matches(os_error.as_str()).count(), 1, "{stderr}");
}

#[test]
fn a_named_config_file_that_is_missing_is_an_error_naming_it() {
    let config = "/nonexistent/radarr-cli-error-chain-config.toml";
    let os_error = std::fs::read_to_string(config)
        .expect_err("the config file does not exist")
        .to_string();
    let expected =
        format!("radarr: cannot read the config file {config}\n  caused by: {os_error}\n");

    let flag = run_with(
        &[("RADARR_API_KEY", "test-key")],
        &["--config", config, "status"],
    );
    assert_eq!(failure_stderr(&flag), expected);
    let variable = run_with(
        &[("RADARR_API_KEY", "test-key"), ("RADARR_CONFIG", config)],
        &["status"],
    );
    assert_eq!(failure_stderr(&variable), expected);
}

#[test]
fn partial_movie_file_bulk_delete_prints_the_failed_request_once() {
    let server = Radarr::new();
    server
        .respond(
            Method::GET,
            "/api/v3/moviefile",
            Canned::json(&json!([
                {"id": 101, "movieId": 1, "relativePath": "Movie (2024) WEBDL-1080p.mkv"},
                {"id": 205, "movieId": 2, "relativePath": "Other (2023) WEBDL-1080p.mkv"}
            ])),
        )
        .respond(Method::DELETE, "/api/v3/moviefile/bulk", Canned::ok())
        .respond(
            Method::DELETE,
            "/api/v3/moviefile/bulk",
            Canned::status(500).text("disk gone"),
        );

    let stderr =
        failure_stderr(&server.run(["-y", "movie-files", "bulk-delete", "--ids", "101,205"]));

    assert_eq!(
        stderr,
        "radarr: bulk delete failed after deleting ids [101]\n  caused by: API error (500): disk gone\n"
    );
    assert_eq!(stderr.matches("disk gone").count(), 1, "{stderr}");
    let sent: Vec<(String, String, Option<serde_json::Value>)> = server
        .requests()
        .iter()
        .map(|request| {
            (
                request.method().to_string(),
                request.path(),
                request.body().cloned(),
            )
        })
        .collect();
    assert_eq!(
        sent,
        [
            ("GET".to_owned(), "/api/v3/moviefile".to_owned(), None),
            (
                "DELETE".to_owned(),
                "/api/v3/moviefile/bulk".to_owned(),
                Some(json!({"movieFileIds": [101]}))
            ),
            (
                "DELETE".to_owned(),
                "/api/v3/moviefile/bulk".to_owned(),
                Some(json!({"movieFileIds": [205]}))
            ),
        ]
    );
}

#[test]
fn a_redirect_prints_the_redirected_message_without_the_location() {
    let server = Radarr::new();
    server.server().fallback(
        Canned::status(302).header("Location", "https://proxy.example/radarr/?apikey=secret"),
    );

    let stderr = failure_stderr(&server.run(["status"]));

    assert_eq!(
        stderr,
        "radarr: Radarr redirected the request (HTTP 302); set base_url to the final URL\n"
    );
}
