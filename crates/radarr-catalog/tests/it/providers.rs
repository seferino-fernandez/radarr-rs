use radarr_catalog::Operation;
use radarr_catalog::ops::providers::{
    BulkDelete, BulkDeleteProviders, BulkEdit, ByBulkKind, ByKind, Delete, DeleteProvider, List,
    ProviderEdit, Schema, Test, TestAll, TestProvider,
};
use radarr_core::providers::{DownloadClient, ImportList, Indexer, Metadata, Notification};
use serde_json::json;

use crate::common::{self, id, sent};
use crate::fixtures::fixture;

/// Request tests for the operations every provider kind has.
macro_rules! kind_tests {
    ($module:ident, $kind:ty, $route:literal, $key:literal) => {
        mod $module {
            use super::*;

            const ROUTE: &str = concat!("/api/v3/", $route);

            #[tokio::test]
            async fn list_reads_every_provider_of_the_kind() {
                let (server, client) = common::start();
                common::ok(&server, "GET", ROUTE, &json!([{ "id": 1, "name": "a" }]));

                let output = List::<$kind>::handle(&client, ()).await.unwrap();

                assert_eq!(common::received(&server), [sent("GET", ROUTE, &[])]);
                assert_eq!(output[0]["name"], "a");
            }

            #[tokio::test]
            async fn schema_shows_the_one_template_of_a_named_implementation() {
                let (server, client) = common::start();
                let path = format!("{ROUTE}/schema");
                common::ok(
                    &server,
                    "GET",
                    &path,
                    &fixture("provider_schema/alpha_and_beta"),
                );

                let output = Schema::<$kind>::handle(&client, Some("beta".to_owned()))
                    .await
                    .unwrap();

                assert_eq!(common::received(&server), [sent("GET", &path, &[])]);
                assert_eq!(output, json!({ "implementation": "Beta" }));
            }

            #[tokio::test]
            async fn schema_refuses_a_name_without_exactly_one_template() {
                for (templates, reason) in [
                    (
                        fixture("provider_schema/alpha_and_beta"),
                        "implementation is named \"gamma\"; the known ones are Alpha, Beta",
                    ),
                    (
                        json!([{ "implementation": "Gamma" }, { "implementation": "GAMMA" }]),
                        "templates match \"gamma\": Gamma, GAMMA",
                    ),
                ] {
                    let (server, client) = common::start();
                    common::ok(&server, "GET", &format!("{ROUTE}/schema"), &templates);

                    let error = Schema::<$kind>::handle(&client, Some("gamma".to_owned()))
                        .await
                        .unwrap_err();

                    let radarr_core::Error::Unmatched { message } = error else {
                        panic!("{error:?}");
                    };
                    assert!(message.ends_with(reason), "{message}");
                }
            }

            #[tokio::test]
            async fn delete_deletes_the_provider_and_reports_its_id() {
                let (server, client) = common::start();
                let path = format!("{ROUTE}/4");
                common::empty(&server, "DELETE", &path);

                let output = Delete::<$kind>::handle(&client, id(4)).await.unwrap();

                assert_eq!(common::received(&server), [sent("DELETE", &path, &[])]);
                assert_eq!(
                    output,
                    json!({ "operation": "delete", $key: [4], "count": 1, "queued": false })
                );
            }

            #[tokio::test]
            async fn testing_sends_the_saved_provider_to_the_test_route() {
                let (server, client) = common::start();
                let path = format!("{ROUTE}/4");
                let test = format!("{ROUTE}/test");
                common::ok(&server, "GET", &path, &json!({ "id": 4, "name": "a" }));
                common::empty(&server, "POST", &test);

                let output = Test::<$kind>::handle(&client, id(4)).await.unwrap();

                assert_eq!(
                    common::received(&server),
                    [sent("GET", &path, &[]), sent("POST", &test, &[])]
                );
                assert_eq!(
                    output,
                    json!({ "isValid": true, "validationFailures": [] })
                );
            }

            #[tokio::test]
            async fn testing_all_tests_every_provider_and_names_them_from_the_list() {
                let (server, client) = common::start();
                let test_all = format!("{ROUTE}/testall");
                common::ok(&server, "POST", &test_all, &fixture("provider_test_all_list/one_valid"));
                common::ok(&server, "GET", ROUTE, &json!([{ "id": 1, "name": "a" }]));

                let output = TestAll::<$kind>::handle(&client, ()).await.unwrap();

                assert_eq!(
                    common::received(&server),
                    [sent("POST", &test_all, &[]), sent("GET", ROUTE, &[])]
                );
                assert_eq!(
                    output,
                    json!([{ "id": 1, "isValid": true, "name": "a" }])
                );
            }
        }
    };
}

kind_tests!(indexers, Indexer, "indexer", "indexerIds");
kind_tests!(
    download_clients,
    DownloadClient,
    "downloadclient",
    "downloadClientIds"
);
kind_tests!(import_lists, ImportList, "importlist", "importListIds");
kind_tests!(
    notifications,
    Notification,
    "notification",
    "notificationIds"
);
kind_tests!(metadata, Metadata, "metadata", "metadataIds");

/// Request tests for the operations of bulk-capable kinds.
macro_rules! bulk_tests {
    ($module:ident, $kind:ty, $route:literal, $key:literal) => {
        mod $module {
            use super::*;

            const BULK: &str = concat!("/api/v3/", $route, "/bulk");

            #[tokio::test]
            async fn bulk_delete_deletes_the_providers_and_reports_their_ids() {
                let (server, client) = common::start();
                common::empty(&server, "DELETE", BULK);

                let output = BulkDelete::<$kind>::handle(&client, vec![id(1), id(2)])
                    .await
                    .unwrap();

                assert_eq!(common::received(&server), [sent("DELETE", BULK, &[])]);
                assert_eq!(common::body(&server, 0)["ids"], json!([1, 2]));
                assert_eq!(output[$key], json!([1, 2]));
            }

            #[tokio::test]
            async fn bulk_delete_without_ids_sends_nothing() {
                let (server, client) = common::start();

                BulkDelete::<$kind>::handle(&client, Vec::new())
                    .await
                    .unwrap_err();

                assert_eq!(common::received(&server), []);
            }

            #[tokio::test]
            async fn bulk_edit_without_a_setting_sends_nothing() {
                let (server, client) = common::start();
                let edit = ProviderEdit {
                    ids: vec![1],
                    ..ProviderEdit::default()
                };

                BulkEdit::<$kind>::handle(&client, edit).await.unwrap_err();

                assert_eq!(common::received(&server), []);
            }

            #[tokio::test]
            async fn bulk_edit_with_tags_but_no_apply_mode_sends_nothing() {
                let (server, client) = common::start();
                let edit = ProviderEdit {
                    ids: vec![1],
                    tags: Some(vec![id(2)]),
                    ..ProviderEdit::default()
                };

                BulkEdit::<$kind>::handle(&client, edit).await.unwrap_err();

                assert_eq!(common::received(&server), []);
            }
        }
    };
}

bulk_tests!(indexer_bulk, Indexer, "indexer", "indexerIds");
bulk_tests!(
    download_client_bulk,
    DownloadClient,
    "downloadclient",
    "downloadClientIds"
);
bulk_tests!(import_list_bulk, ImportList, "importlist", "importListIds");

#[tokio::test]
async fn a_setting_of_another_kind_is_refused_before_any_request() {
    let (server, client) = common::start();
    let edit = ProviderEdit {
        ids: vec![1],
        enable_rss: Some(true),
        ..ProviderEdit::default()
    };

    let failure = BulkEdit::<ImportList>::handle(&client, edit)
        .await
        .unwrap_err();

    assert!(failure.to_string().contains("enable_rss"), "{failure}");
    assert_eq!(common::received(&server), []);
}

#[tokio::test]
async fn delete_provider_deletes_from_the_kind_it_is_given() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/notification/3");

    let output = DeleteProvider::handle(&client, ByKind::Notification(id(3)))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/notification/3", &[])]
    );
    assert_eq!(output["notificationIds"], json!([3]));
}

#[tokio::test]
async fn testing_a_provider_reports_validation_failures() {
    let (server, client) = common::start();
    common::ok(&server, "GET", "/api/v3/indexer/2", &json!({ "id": 2 }));
    common::reply(
        &server,
        "POST",
        "/api/v3/indexer/test",
        400,
        &json!([{ "propertyName": "BaseUrl", "errorMessage": "unreachable" }]),
    );

    let output = TestProvider::handle(&client, ByKind::Indexer(id(2)))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [
            sent("GET", "/api/v3/indexer/2", &[]),
            sent("POST", "/api/v3/indexer/test", &[])
        ]
    );
    assert_eq!(output["isValid"], false);
    assert_eq!(output["validationFailures"][0]["propertyName"], "BaseUrl");
}

#[tokio::test]
async fn testing_a_provider_keeps_every_field_of_a_failure() {
    let (server, client) = common::start();
    let failures = fixture("provider_test/refused_with_details");
    common::ok(&server, "GET", "/api/v3/indexer/2", &json!({ "id": 2 }));
    common::reply(&server, "POST", "/api/v3/indexer/test", 400, &failures);

    let output = TestProvider::handle(&client, ByKind::Indexer(id(2)))
        .await
        .unwrap();

    assert_eq!(output["validationFailures"], failures);
}

#[tokio::test]
async fn testing_every_provider_keeps_every_field_radarr_sends() {
    let (server, client) = common::start();
    let results = json!([{
        "id": 2,
        "name": "from Radarr",
        "isValid": false,
        "validationFailures": fixture("provider_test/refused_with_details"),
        "futureField": "kept",
    }]);
    common::reply(&server, "POST", "/api/v3/indexer/testall", 400, &results);
    common::ok(
        &server,
        "GET",
        "/api/v3/indexer",
        &json!([{ "id": 2, "name": "listed" }]),
    );

    let output = TestAll::<Indexer>::handle(&client, ()).await.unwrap();

    assert_eq!(serde_json::to_value(output).unwrap(), results);
}

#[tokio::test]
async fn testing_every_provider_adds_only_a_name_it_knows() {
    let (server, client) = common::start();
    let results = json!([
        { "id": 2, "isValid": true, "validationFailures": [] },
        { "id": 3, "name": null, "isValid": true, "validationFailures": null },
    ]);
    common::ok(&server, "POST", "/api/v3/indexer/testall", &results);
    common::ok(
        &server,
        "GET",
        "/api/v3/indexer",
        &json!([{ "id": 2, "name": "listed" }]),
    );

    let output = TestAll::<Indexer>::handle(&client, ()).await.unwrap();

    let mut expected = results;
    expected[0]["name"] = json!("listed");
    assert_eq!(output, expected);
}

#[tokio::test]
async fn bulk_delete_providers_deletes_from_the_kind_it_is_given() {
    let (server, client) = common::start();
    common::empty(&server, "DELETE", "/api/v3/importlist/bulk");

    let output = BulkDeleteProviders::handle(&client, ByBulkKind::ImportList(vec![id(4)]))
        .await
        .unwrap();

    assert_eq!(
        common::received(&server),
        [sent("DELETE", "/api/v3/importlist/bulk", &[])]
    );
    assert_eq!(output["importListIds"], json!([4]));
}

#[cfg(feature = "mcp")]
mod tools {
    use radarr_catalog::mcp::McpOperation;
    use radarr_catalog::ops::providers::{BulkEditProviders, GetProviderSchema, ListProviders};
    use serde_json::json;

    use crate::common::{self, sent};

    #[tokio::test]
    async fn a_listing_is_compact_unless_verbose() {
        let (server, client) = common::start();
        common::ok(
            &server,
            "GET",
            "/api/v3/indexer",
            &json!([{ "id": 1, "name": "a", "implementation": "Newznab", "priority": 25 }]),
        );
        let arguments = json!({ "kind": "indexer" });

        let output = common::call_tool::<ListProviders>(&client, arguments).await;

        assert_eq!(
            output,
            json!({
                "items": [{ "id": 1, "name": "a", "implementation": "Newznab" }],
                "count": 1
            })
        );
    }

    #[tokio::test]
    async fn naming_an_implementation_returns_its_whole_template() {
        let (server, client) = common::start();
        common::ok(
            &server,
            "GET",
            "/api/v3/notification/schema",
            &json!([{ "implementation": "Discord", "fields": [] }, { "implementation": "Email" }]),
        );
        let arguments = json!({ "kind": "notification", "implementation": "discord" });

        let output = common::call_tool::<GetProviderSchema>(&client, arguments).await;

        assert_eq!(
            output["items"],
            json!([{ "implementation": "Discord", "fields": [] }])
        );
    }

    #[tokio::test]
    async fn a_bulk_edit_of_import_lists_sends_their_settings() {
        let (server, client) = common::start();
        common::ok(&server, "PUT", "/api/v3/importlist/bulk", &json!([]));
        let arguments = json!({ "kind": "import_list", "ids": [2], "enable_auto": true });

        common::call_tool::<BulkEditProviders>(&client, arguments).await;

        assert_eq!(
            common::received(&server),
            [sent("PUT", "/api/v3/importlist/bulk", &[])]
        );
        assert_eq!(
            common::body(&server, 0),
            json!({ "ids": [2], "enableAuto": true })
        );
    }

    #[test]
    fn the_bulk_kind_lists_only_bulk_capable_kinds() {
        serde_json::from_value::<<BulkEditProviders as McpOperation>::Args>(
            json!({ "kind": "notification", "ids": [1], "enable": true }),
        )
        .unwrap_err();
    }

    #[test]
    fn a_provider_id_below_one_is_refused() {
        let args = serde_json::from_value(json!({ "kind": "indexer", "id": 0 })).unwrap();
        <radarr_catalog::ops::providers::GetProvider as McpOperation>::params(args).unwrap_err();
    }
}
