use radarr_catalog::Operation;
use radarr_catalog::ops::indexer_flags;
use serde_json::json;

use crate::common::{self, sent};

#[tokio::test]
async fn list_indexer_flags_reads_every_flag() {
    let (server, client) = common::start();
    common::ok(
        &server,
        "GET",
        "/api/v3/indexerflag",
        &json!([{ "id": 1, "name": "G_Freeleech" }]),
    );

    let output = indexer_flags::List::handle(&client, ()).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("GET", "/api/v3/indexerflag", &[])]
    );
    assert_eq!(output.as_value()[0]["name"], "G_Freeleech");
}
