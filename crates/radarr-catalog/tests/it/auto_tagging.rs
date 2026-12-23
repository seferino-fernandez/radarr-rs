use radarr_catalog::Operation;
use radarr_catalog::ops::auto_tagging;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn delete_auto_tagging_deletes_the_rule() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/autotagging/3");

    let output = auto_tagging::Delete::handle(&client, id(3)).await.unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/autotagging/3", &[])]
    );
    assert_eq!(output.as_value()["autoTaggingIds"], json!([3]));
}
