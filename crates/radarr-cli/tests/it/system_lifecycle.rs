//! `radarr system restart|shutdown` and `radarr backups restore|upload-restore`,
//! run in-process against an in-memory Radarr.

use std::io::{Read, Write};
use std::net::TcpListener;

use radarr_core::Method;
use radarr_core::env::MapEnv;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use crate::common::{KEY, Radarr, Run};

/// A Radarr answering `POST endpoint` with `body`.
fn posting(endpoint: &str, body: &Value) -> Radarr {
    let server = Radarr::new();
    server.respond(Method::POST, endpoint, Canned::json(body));
    server
}

/// Asserts `server` received exactly one request, a `POST` to `path`.
fn assert_posted_once(server: &Radarr, path: &str) {
    let sent: Vec<(Method, String)> = server
        .requests()
        .iter()
        .map(|request| (request.method().clone(), request.path()))
        .collect();
    assert_eq!(sent, [(Method::POST, path.to_owned())]);
}

/// Runs `args` against `server` and returns stdout, asserting success.
fn stdout(server: &Radarr, args: &[&str]) -> String {
    server.run(args).success().to_owned()
}

#[test]
fn system_restart_json_prints_radarrs_object() {
    let server = posting("/api/v3/system/restart", &json!({"restarting": true}));

    let out = stdout(&server, &["-y", "--output", "json", "system", "restart"]);
    assert_posted_once(&server, "/api/v3/system/restart");
    let body: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(body, json!({"restarting": true}));
}

#[test]
fn system_shutdown_csv_prints_the_lifecycle_row() {
    let server = posting("/api/v3/system/shutdown", &json!({"shuttingDown": true}));

    let out = stdout(&server, &["-y", "--output", "csv", "system", "shutdown"]);
    assert_posted_once(&server, "/api/v3/system/shutdown");
    assert_eq!(out, "restarting,shuttingDown\n,true\n");
}

#[test]
fn backups_restore_by_id_prints_the_card_and_hints_restart_on_stderr() {
    let server = posting(
        "/api/v3/system/backup/restore/{id}",
        &json!({"restartRequired": true}),
    );

    let run = server.run(["-y", "--output", "table", "backups", "restore", "7"]);
    let out = run.success();
    assert_posted_once(&server, "/api/v3/system/backup/restore/7");
    let rows: Vec<Vec<&str>> = out
        .lines()
        .filter(|line| line.starts_with('|') && line.ends_with('|'))
        .map(|line| line.trim_matches('|').split('|').map(str::trim).collect())
        .collect();
    assert!(rows.contains(&vec!["Restart Required", "Yes"]), "{out}");
    assert!(!out.contains("radarr system restart"), "{out}");
    assert_eq!(
        run.err,
        "Radarr loads the restored backup on its next restart; run `radarr system restart`.\n"
    );
}

#[test]
fn backups_restore_file_sends_the_multipart_upload() {
    let (base_url, received) = one_shot_server(&json!({"restartRequired": true}));

    let dir =
        std::env::temp_dir().join(format!("radarr-cli-restore-upload-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let archive = dir.join("radarr_backup.zip");
    std::fs::write(&archive, b"PK\x03\x04synthetic-archive").unwrap();

    let run = run_against(
        &base_url,
        &[
            "-y",
            "--output",
            "csv",
            "backups",
            "upload-restore",
            archive.to_str().unwrap(),
        ],
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(run.success(), "restartRequired\ntrue\n");
    assert!(
        run.err.contains("run `radarr system restart`"),
        "{}",
        run.err
    );

    let request = received.join().unwrap();
    let (head, body) = request.split_once("\r\n\r\n").unwrap();
    let mut lines = head.lines();
    assert_eq!(
        lines.next(),
        Some("POST /api/v3/system/backup/restore/upload HTTP/1.1")
    );
    let content_type = lines
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-type")
                .then(|| value.trim())
        })
        .unwrap();
    assert!(
        content_type.starts_with("multipart/form-data; boundary="),
        "content-type: {content_type}"
    );
    assert!(body.contains(r#"filename="radarr_backup.zip""#), "{body}");
    assert!(body.contains("synthetic-archive"), "{body}");
}

#[test]
fn backups_restore_needs_its_backup_id_or_archive() {
    let server = Radarr::new();
    for (args, missing) in [
        (&["-y", "backups", "restore"][..], "<ID>"),
        (&["-y", "backups", "upload-restore"][..], "<PATH>"),
    ] {
        let run = server.run(args);
        assert!(run.failure(2).contains(missing), "{run:?}");
    }
    assert_eq!(server.requests(), []);
}

/// Runs `radarr` in-process with `args` against the Radarr at `base_url`.
fn run_against(base_url: &str, args: &[&str]) -> Run {
    let env = MapEnv::new()
        .with(
            "RADARR_CONFIG",
            "/nonexistent/radarr-cli-system-lifecycle-config.toml",
        )
        .with("RADARR_BASE_URL", base_url)
        .with("RADARR_API_KEY", KEY);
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

/// A loopback HTTP server that answers one request with `body` as JSON. The
/// multipart upload streams its body, which only a real connection carries
/// byte for byte; the handle yields the raw request once it is answered.
#[expect(
    clippy::unwrap_used,
    reason = "a loopback listener binds and serves the one connection the CLI opens"
)]
fn one_shot_server(body: &Value) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let body = body.to_string();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut chunk = [0_u8; 4096];
        // A streamed body is sent chunked and ends with the zero-length chunk.
        while !request.ends_with(b"\r\n0\r\n\r\n") {
            let read = stream.read(&mut chunk).unwrap();
            assert_ne!(read, 0, "the connection closed mid-request");
            request.extend_from_slice(chunk.get(..read).unwrap_or_default());
        }
        write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        String::from_utf8_lossy(&request).into_owned()
    });
    (base_url, handle)
}
