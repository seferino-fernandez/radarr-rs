use crate::common;

use radarr_core::testing::Canned;
use radarr_core::{Method, models};

#[tokio::test]
async fn calendar_sends_bounds_and_parses_movies() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_list/dune_and_heat");
    server.respond(Method::GET, "/api/v3/calendar", Canned::json(&fixture));

    let result = client
        .calendar()
        .list(radarr_core::client::CalendarQuery {
            start: Some("2026-06-25T00:00:00Z".parse().unwrap()),
            end: Some("2026-07-02T00:00:00Z".parse().unwrap()),
            unmonitored: Some(false),
            ..Default::default()
        })
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/calendar",
        &[
            ("start", "2026-06-25T00:00:00+00:00"),
            ("end", "2026-07-02T00:00:00+00:00"),
            ("unmonitored", "false"),
        ],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/calendar").len(),
        1,
        "GET /api/v3/calendar"
    );
}

#[tokio::test]
async fn calendar_omits_optional_queries() {
    let (server, client) = common::server();
    let fixture = common::fixture("movie_list/two_ids");
    server.respond(Method::GET, "/api/v3/calendar", Canned::json(&fixture));

    let result = client
        .calendar()
        .list(radarr_core::client::CalendarQuery {
            unmonitored: Some(true),
            ..Default::default()
        })
        .await;
    assert_eq!(
        result.unwrap(),
        serde_json::from_value::<Vec<models::MovieResource>>(fixture).unwrap()
    );
    common::assert_query(
        &server,
        "GET",
        "/api/v3/calendar",
        &[("unmonitored", "true")],
    );
    assert_eq!(
        common::sent_to(&server, &Method::GET, "/api/v3/calendar").len(),
        1,
        "GET /api/v3/calendar"
    );
}
