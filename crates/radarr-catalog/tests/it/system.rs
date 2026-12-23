use radarr_catalog::Operation;
use radarr_catalog::ops::system;
use radarr_core::{RadarrClient, SecretString};
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn get_system_status_reads_the_status() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/system/status",
        &json!({ "appName": "Radarr", "version": "5.0.0" }),
    );

    let output = system::Status::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/system/status", &[])]
    );
    assert_eq!(output.as_value()["version"], "5.0.0");
}

#[tokio::test]
async fn list_health_checks_reads_the_health_warnings() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/health",
        &json!([{ "source": "IndexerCheck", "type": "warning", "message": "No indexers" }]),
    );

    let output = system::Health::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/health", &[])]
    );
    assert_eq!(output.as_value()[0]["source"], "IndexerCheck");
}

#[tokio::test]
async fn ping_reports_ok_for_a_successful_answer_without_reading_its_body() {
    let (server, client) = common::start();
    common::empty(&server, "GET", "/ping");

    let output = system::Ping::handle(&client, ()).await.unwrap();

    assert_eq!(common::received(&server), [sent("GET", "/ping", &[])]);
    assert_eq!(
        output.as_value(),
        &json!({ "status": "ok", "httpStatus": 200 })
    );
}

#[tokio::test]
async fn ping_reports_error_with_the_status_of_a_failed_answer() {
    let (server, client) = common::start();
    common::reply(&server, "GET", "/ping", 503, &json!({}));

    let output = system::Ping::handle(&client, ()).await.unwrap();

    assert_eq!(
        output.as_value(),
        &json!({ "status": "error", "httpStatus": 503 })
    );
}

#[tokio::test]
async fn ping_reports_an_unreachable_server_as_a_result() {
    let client = RadarrClient::builder()
        .base_url("http://127.0.0.1:1")
        .api_key(SecretString::from("catalogue-test-key"))
        .build()
        .unwrap();

    let output = system::Ping::handle(&client, ()).await.unwrap();

    assert_eq!(output.as_value(), &json!({ "status": "unreachable" }));
}

#[tokio::test]
async fn get_api_info_reads_the_api_versions() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api",
        &json!({ "current": "v3", "deprecated": [] }),
    );

    let output = system::ApiInfo::handle(&client, ()).await.unwrap();

    assert_eq!(common::received(&server), [sent("GET", "/api", &[])]);
    assert_eq!(output.as_value()["current"], "v3");
}

#[tokio::test]
async fn get_task_reads_one_scheduled_task() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/system/task/4",
        &json!({ "id": 4, "name": "Backup" }),
    );

    let output = system::Task::handle(&client, id(4)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/system/task/4", &[])]
    );
    assert_eq!(output.as_value()["name"], "Backup");
}

#[tokio::test]
async fn restart_posts_the_restart() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "POST",
        "/api/v3/system/restart",
        &json!({ "restarting": true }),
    );

    let output = system::Restart::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("POST", "/api/v3/system/restart", &[])]
    );
    assert_eq!(output.as_value()["restarting"], true);
}

#[tokio::test]
async fn shutdown_posts_the_shutdown() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "POST",
        "/api/v3/system/shutdown",
        &json!({ "shuttingDown": true }),
    );

    let output = system::Shutdown::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("POST", "/api/v3/system/shutdown", &[])]
    );
    assert_eq!(output.as_value()["shuttingDown"], true);
}
