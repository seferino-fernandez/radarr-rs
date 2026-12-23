use radarr_catalog::Operation;
use radarr_catalog::ops::remote_path_mappings;
use serde_json::json;

use crate::common::{self, id, sent};

#[tokio::test]
async fn delete_remote_path_mapping_deletes_it_and_reports_the_id() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/remotepathmapping/2");

    let output = remote_path_mappings::Delete::handle(&client, id(2))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/remotepathmapping/2", &[])]
    );
    assert_eq!(output.as_value()["remotePathMappingIds"], json!([2]));
}
