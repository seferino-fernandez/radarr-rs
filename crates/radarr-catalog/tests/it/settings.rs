use radarr_catalog::Operation;
use radarr_catalog::ops::settings::Get;
use radarr_core::client::config::{
    DownloadClient, Host, ImportList, Indexer, MediaManagement, Metadata, Naming, Ui,
};
use serde_json::json;

use crate::common::{self, sent};

/// Declares a module testing that reading `$section` sends
/// `GET /api/v3/config/$route`.
macro_rules! section_tests {
    ($module:ident, $section:ty, $route:literal) => {
        mod $module {
            use super::*;

            #[tokio::test]
            async fn get_reads_the_section() {
                let (server, client) = common::start();
                let path = concat!("/api/v3/config/", $route);
                common::ok(&server, "GET", path, &json!({ "id": 1 }));

                let output = Get::<$section>::handle(&client, ()).await.unwrap();

                assert_eq!(common::received(&server), [sent("GET", path, &[])]);
                assert_eq!(output["id"], 1);
            }
        }
    };
}

mod naming {
    use super::*;
    section_tests!(read, Naming, "naming");
}
mod media_management {
    use super::*;
    section_tests!(read, MediaManagement, "mediamanagement");
}
mod indexer {
    use super::*;
    section_tests!(read, Indexer, "indexer");
}
mod download_client {
    use super::*;
    section_tests!(read, DownloadClient, "downloadclient");
}
mod import_list {
    use super::*;
    section_tests!(read, ImportList, "importlist");
}
mod metadata {
    use super::*;
    section_tests!(read, Metadata, "metadata");
}
mod ui {
    use super::*;
    section_tests!(read, Ui, "ui");
}
mod host {
    use super::*;
    section_tests!(read, Host, "host");
}

#[tokio::test]
async fn get_host_config_returns_its_secrets_as_radarr_sent_them() {
    let (server, client) = common::start();
    let config = json!({
        "id": 1,
        "apiKey": "host-key",
        "password": "stored-hash",
        "proxyPassword": "proxy-password",
        "oidcClientSecret": "********",
    });
    common::ok(&server, "GET", "/api/v3/config/host", &config);

    let output = Get::<Host>::handle(&client, ()).await.unwrap();

    assert_eq!(output, config);
}

#[cfg(feature = "mcp")]
mod tools {
    use radarr_catalog::mcp::McpOperation;
    use radarr_catalog::ops::settings::{GetConfig, SetConfig};
    use serde_json::json;

    use crate::common::{self, sent};

    #[tokio::test]
    async fn the_section_key_picks_the_route() {
        let (server, client) = common::start();
        common::ok(
            &server,
            "GET",
            "/api/v3/config/downloadclient",
            &json!({ "id": 1 }),
        );
        let args = serde_json::from_value(json!({ "section": "download_client" })).unwrap();

        GetConfig::handle_tool(&client, args).await.unwrap();

        assert_eq!(
            common::received(&server),
            [sent("GET", "/api/v3/config/downloadclient", &[])]
        );
    }

    #[test]
    fn the_shared_write_refuses_the_host_section() {
        serde_json::from_value::<<SetConfig as McpOperation>::Args>(
            json!({ "section": "host", "config": { "id": 1 } }),
        )
        .unwrap_err();
    }

    #[test]
    fn a_config_that_is_not_an_object_is_refused() {
        let args = serde_json::from_value(json!({ "section": "ui", "config": [1] })).unwrap();
        <SetConfig as McpOperation>::params(args).unwrap_err();
    }
}
