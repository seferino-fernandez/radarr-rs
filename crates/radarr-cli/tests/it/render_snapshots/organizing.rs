//! Tags and auto-tagging rules.

use radarr_core::Method;
use serde_json::json;

use super::harness::{Case, get, list, render};
use crate::fixtures::fixture;

fn tags() -> Vec<Case> {
    let tag = fixture("tag/sci_fi_favourites");
    let details = fixture("tag_details/sci_fi");
    let mut cases = list("tags list", &[], "/api/v3/tag", &json!([tag]), false);
    cases.extend([
        get("tags get", &["2"], "/api/v3/tag/{id}", &tag),
        Case::new("tags create", "ok")
            .args(&["sci-fi, favourites"])
            .json(Method::POST, "/api/v3/tag", &tag),
        Case::new("tags update", "ok")
            .args(&["2", "--label", "sci-fi, favourites"])
            .json(Method::PUT, "/api/v3/tag/{id}", &tag),
        Case::new("tags delete", "ok")
            .args(&["2"])
            .ok(Method::DELETE, "/api/v3/tag/{id}"),
        get(
            "tags get-details",
            &["2"],
            "/api/v3/tag/detail/{id}",
            &details,
        ),
    ]);
    cases.extend(list(
        "tags list-details",
        &[],
        "/api/v3/tag/detail",
        &json!([details]),
        false,
    ));
    cases
}

fn auto_tagging() -> Vec<Case> {
    let rule = fixture("auto_tagging/recent");
    let mut cases = list(
        "auto-tagging list",
        &[],
        "/api/v3/autotagging",
        &json!([rule]),
        false,
    );
    cases.extend([
        get(
            "auto-tagging get",
            &["1"],
            "/api/v3/autotagging/{id}",
            &rule,
        ),
        Case::new("auto-tagging create", "ok")
            .args(&["--file", "-"])
            .stdin(&rule)
            .json(Method::POST, "/api/v3/autotagging", &rule),
        Case::new("auto-tagging update", "ok")
            .args(&["1", "--file", "-"])
            .stdin(&rule)
            .json(Method::PUT, "/api/v3/autotagging/{id}", &rule),
        Case::new("auto-tagging delete", "ok")
            .args(&["1"])
            .ok(Method::DELETE, "/api/v3/autotagging/{id}"),
    ]);
    cases.extend(list(
        "auto-tagging schema",
        &[],
        "/api/v3/autotagging/schema",
        &json!([{"name": "Year", "implementation": "YearSpecification", "fields": [{"name": "min", "value": 2020}]}]),
        false,
    ));
    cases
}

/// Every case of this area.
pub(super) fn cases() -> Vec<Case> {
    [tags(), auto_tagging()].into_iter().flatten().collect()
}

#[test]
fn tags_render() {
    render(tags());
}

#[test]
fn auto_tagging_renders() {
    render(auto_tagging());
}
