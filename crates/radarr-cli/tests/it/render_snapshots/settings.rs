//! The configuration sections and the naming examples.

use radarr_core::Method;

use super::harness::{Case, get, render};
use crate::fixtures::fixture;

/// Each section's command, route and fixture.
const SECTIONS: &[(&str, &str, &str)] = &[
    ("naming", "naming", "naming_config/smart_colons"),
    (
        "media-management",
        "mediamanagement",
        "media_management_config/recycle_bin",
    ),
    ("indexer", "indexer", "indexer_config/rss_every_15_minutes"),
    (
        "download-client",
        "downloadclient",
        "download_client_config/redownload_failed",
    ),
    (
        "import-list",
        "importlist",
        "import_list_config/sync_disabled",
    ),
    ("metadata", "metadata", "metadata_config/us"),
    ("host", "host", "host_config/populated"),
    ("ui", "ui", "ui_config/dark_theme"),
];

/// `get` and `set --file -` of every section, and the naming examples.
pub(super) fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for (section, route, name) in SECTIONS {
        let body = fixture(name);
        let route = format!("/api/v3/config/{route}");
        cases.push(get(&format!("settings {section} get"), &[], &route, &body));
        cases.push(
            Case::new(&format!("settings {section} set"), "ok")
                .args(&["--file", "-"])
                .stdin(&body)
                .json(Method::PUT, &format!("{route}/{{id}}"), &body),
        );
    }
    cases.push(get(
        "settings naming examples",
        &[],
        "/api/v3/config/naming/examples",
        &fixture("naming_example/heat"),
    ));
    cases
}

#[test]
fn settings_render() {
    render(cases());
}
