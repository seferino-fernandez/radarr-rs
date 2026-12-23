use radarr_catalog::Operation;
use radarr_catalog::ops::languages;
use serde_json::json;

use crate::common::{self, sent};

#[tokio::test]
async fn list_languages_reads_every_language() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/language",
        &json!([{ "id": 1, "name": "English" }]),
    );

    let output = languages::List::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/language", &[])]
    );
    assert_eq!(output.as_value()[0]["name"], "English");
}
