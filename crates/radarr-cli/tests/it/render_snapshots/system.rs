//! System status and lifecycle, commands, backups and logs.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::json;
use tempfile::NamedTempFile;

use super::harness::{Case, get, list, render, variant};
use crate::fixtures::fixture;

fn system() -> Vec<Case> {
    let status = fixture("system_status/docker");
    let task = fixture("task/rss_sync");
    let mut cases = vec![
        get("status", &[], "/api/v3/system/status", &status),
        get("system status", &[], "/api/v3/system/status", &status),
        get("system ping", &[], "/ping", &json!({"status": "OK"})),
        get(
            "system api-info",
            &[],
            "/api",
            &json!({"current": "v3", "deprecated": []}),
        ),
        get("system task", &["4"], "/api/v3/system/task/{id}", &task),
        Case::new("system restart", "ok").json(
            Method::POST,
            "/api/v3/system/restart",
            &json!({"restarting": true}),
        ),
        Case::new("system shutdown", "ok").json(
            Method::POST,
            "/api/v3/system/shutdown",
            &json!({"shuttingDown": true}),
        ),
    ];
    cases.extend(list(
        "system health",
        &[],
        "/api/v3/health",
        &json!([{"source": "DownloadClientCheck", "type": "warning", "message": "No download client is available", "wikiUrl": "https://wiki.servarr.com/radarr/system"}]),
        false,
    ));
    cases.extend(list(
        "system disk-space",
        &[],
        "/api/v3/diskspace",
        &json!([{"path": "/movies", "label": "Media", "freeSpace": 1_099_511_627_776_i64, "totalSpace": 2_199_023_255_552_i64}]),
        false,
    ));
    cases.extend(list(
        "system tasks",
        &[],
        "/api/v3/system/task",
        &json!([task]),
        false,
    ));
    cases.extend(list(
        "system updates",
        &[],
        "/api/v3/update",
        &json!([{"version": "5.2.6.8376", "branch": "master", "releaseDate": "2024-05-01T12:30:00Z", "installed": false, "installable": true, "latest": true, "changes": {"new": ["New indexer support"], "fixed": ["Import handling"]}}]),
        false,
    ));
    cases
}

fn commands() -> Vec<Case> {
    let command = fixture("command/refresh_movie_completed");
    let queued = fixture("command/queued");
    let mut cases = list(
        "commands list",
        &[],
        "/api/v3/command",
        &json!([command]),
        false,
    );
    cases.extend([
        get("commands get", &["7"], "/api/v3/command/{id}", &command),
        Case::new("commands cancel", "ok")
            .args(&["7"])
            .ok(Method::DELETE, "/api/v3/command/{id}"),
    ]);
    for (leaf, args) in [
        ("commands search-movies", &["--movie-ids", "7"][..]),
        ("commands search-missing", &[]),
        ("commands search-cutoff", &[]),
        ("commands refresh", &["--movie-id", "7"]),
        ("commands rescan", &["--movie-id", "7"]),
        ("commands rename", &["--movie-id", "7"]),
        ("commands rss-sync", &[]),
        ("commands run", &["Backup"]),
    ] {
        cases.push(Case::new(leaf, "queued").args(args).reply(
            Method::POST,
            "/api/v3/command",
            Canned::status(201).with_json(&queued),
        ));
    }
    cases
}

/// The backup archive `upload-restore` sends, in a temporary file removed
/// when the returned handle drops.
#[expect(
    clippy::expect_used,
    reason = "the temporary directory is writable on every test host"
)]
fn archive() -> NamedTempFile {
    let archive = NamedTempFile::with_suffix(".zip").expect("create the archive");
    std::fs::write(&archive, b"archive").expect("write the archive");
    archive
}

fn backups() -> Vec<Case> {
    let restore = json!({"restartRequired": true});
    let archive = archive();
    let mut cases = list(
        "backups list",
        &[],
        "/api/v3/system/backup",
        &json!([{"id": 1, "name": "radarr_backup_v5.0.0_2024.05.01.zip", "path": "/backup/scheduled/radarr.zip", "type": "scheduled", "size": 10_485_760, "time": "2024-05-01T12:30:00Z"}]),
        false,
    );
    cases.extend([
        Case::new("backups delete", "ok")
            .args(&["1"])
            .ok(Method::DELETE, "/api/v3/system/backup/{id}"),
        Case::new("backups restore", "ok").args(&["1"]).json(
            Method::POST,
            "/api/v3/system/backup/restore/{id}",
            &restore,
        ),
        Case::new("backups upload-restore", "ok")
            .args(&[&archive.path().to_string_lossy()])
            .json(
                Method::POST,
                "/api/v3/system/backup/restore/upload",
                &restore,
            )
            // The check owns the archive, so the file lasts until the case has run.
            .check(move |_| assert!(archive.path().exists(), "the upload keeps the archive")),
    ]);
    cases
}

fn logs() -> Vec<Case> {
    let mut cases = list(
        "logs list",
        &[],
        "/api/v3/log",
        &json!([{"id": 1, "time": "2024-05-01T12:30:00Z", "level": "Warn", "logger": "ImportDecisionMaker", "message": "No files found, waiting for download", "exception": null}]),
        true,
    );
    cases.extend(list(
        "logs files",
        &[],
        "/api/v3/log/file",
        &json!([{"filename": "radarr.txt", "lastWriteTime": "2024-05-01T12:30:00Z", "contentsUrl": "/log/file/radarr.txt", "downloadUrl": "/log/file/radarr.txt"}]),
        false,
    ));
    cases.extend(variant(
        "update",
        list(
            "logs files",
            &["--source", "update"],
            "/api/v3/log/file/update",
            &json!([{"filename": "radarr.update.txt", "lastWriteTime": "2024-05-01T12:30:00Z"}]),
            false,
        ),
    ));
    cases.push(Case::new("logs file", "ok").args(&["radarr.txt"]).reply(
        Method::GET,
        "/api/v3/log/file/{filename}",
        Canned::ok().text("first line\nsecond line\n"),
    ));
    cases
}

/// Every case of this area.
pub(super) fn cases() -> Vec<Case> {
    [system(), commands(), backups(), logs()]
        .into_iter()
        .flatten()
        .collect()
}

#[test]
fn system_renders() {
    render(system());
}

#[test]
fn commands_render() {
    render(commands());
}

#[test]
fn backups_render() {
    render(backups());
}

#[test]
fn logs_render() {
    render(logs());
}
