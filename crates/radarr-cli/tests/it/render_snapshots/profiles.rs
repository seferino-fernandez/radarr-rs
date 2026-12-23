//! Quality profiles and definitions, custom formats, delay and release
//! profiles, languages and indexer flags.

use radarr_core::Method;
use serde_json::{Value, json};

use super::harness::{Case, get, list, render};
use crate::fixtures::fixture;

/// The standard verbs of a resource at `route` whose body is `item` with
/// id `id`: list, get, create, update and delete.
fn crud(group: &str, route: &str, id: &str, item: &Value) -> Vec<Case> {
    let one = format!("{route}/{{id}}");
    let mut cases = list(
        &format!("{group} list"),
        &[],
        route,
        &json!([item.clone()]),
        false,
    );
    cases.extend([
        get(&format!("{group} get"), &[id], &one, item),
        Case::new(&format!("{group} create"), "ok")
            .args(&["--file", "-"])
            .stdin(item)
            .json(Method::POST, route, item),
        Case::new(&format!("{group} update"), "ok")
            .args(&[id, "--file", "-"])
            .stdin(item)
            .json(Method::PUT, &one, item),
        Case::new(&format!("{group} delete"), "ok")
            .args(&[id])
            .ok(Method::DELETE, &one),
    ]);
    cases
}

fn quality_profiles() -> Vec<Case> {
    let mut cases = crud(
        "quality-profiles",
        "/api/v3/qualityprofile",
        "4",
        &fixture("quality_profile/hd_1080p"),
    );
    cases.push(get(
        "quality-profiles schema",
        &[],
        "/api/v3/qualityprofile/schema",
        &json!({"name": "HD-1080p", "upgradeAllowed": true, "cutoff": 7,
            "items": [{"quality": {"id": 7, "name": "Bluray-1080p"}, "allowed": true}]}),
    ));
    cases
}

fn custom_formats() -> Vec<Case> {
    let format = fixture("custom_format/hevc");
    let mut cases = crud("custom-formats", "/api/v3/customformat", "3", &format);
    cases.extend(list(
        "custom-formats schema",
        &[],
        "/api/v3/customformat/schema",
        &json!([{"name": "Release Title", "implementation": "ReleaseTitleSpecification", "fields": [{"name": "value", "value": "HEVC"}]}]),
        false,
    ));
    cases.extend([
        Case::new("custom-formats bulk-edit", "ok")
            .args(&[
                "--ids",
                "3",
                "--include-custom-format-when-renaming",
                "true",
            ])
            .json(Method::PUT, "/api/v3/customformat/bulk", &json!([format])),
        Case::new("custom-formats bulk-delete", "ok")
            .args(&["--ids", "3,1"])
            .ok(Method::DELETE, "/api/v3/customformat/bulk"),
    ]);
    cases
}

fn delay_and_release_profiles() -> Vec<Case> {
    let delay = fixture("delay_profile/usenet_first");
    let mut cases = crud("delay-profiles", "/api/v3/delayprofile", "1", &delay);
    cases.push(
        Case::new("delay-profiles reorder", "ok")
            .args(&["1", "--after", "2"])
            .json(
                Method::PUT,
                "/api/v3/delayprofile/reorder/{id}",
                &json!([delay]),
            ),
    );
    cases.extend(crud(
        "release-profiles",
        "/api/v3/releaseprofile",
        "1",
        &fixture("release_profile/hd_only"),
    ));
    cases
}

fn quality_definitions() -> Vec<Case> {
    let definition = fixture("quality_definition/bluray_1080p");
    let mut cases = list(
        "quality-definitions list",
        &[],
        "/api/v3/qualitydefinition",
        &json!([definition]),
        false,
    );
    cases.extend([
        get(
            "quality-definitions get",
            &["7"],
            "/api/v3/qualitydefinition/{id}",
            &definition,
        ),
        get(
            "quality-definitions limits",
            &[],
            "/api/v3/qualitydefinition/limits",
            &json!({"min": 0, "max": 2000}),
        ),
        Case::new("quality-definitions update", "ok")
            .args(&["7", "--file", "-"])
            .stdin(&definition)
            .json(Method::PUT, "/api/v3/qualitydefinition/{id}", &definition),
        Case::new("quality-definitions bulk-edit", "ok")
            .args(&["--file", "-"])
            .stdin(&json!([definition.clone()]))
            .json(
                Method::PUT,
                "/api/v3/qualitydefinition/update",
                &json!([definition]),
            ),
    ]);
    cases
}

fn languages_and_flags() -> Vec<Case> {
    let mut cases = list(
        "languages list",
        &[],
        "/api/v3/language",
        &json!([{"id": 2, "name": "French", "nameLower": "french"}, {"id": 1, "name": "English", "nameLower": "english"}]),
        false,
    );
    cases.extend(list(
        "indexer-flags list",
        &[],
        "/api/v3/indexerflag",
        &json!([{"id": 2, "name": "Halfleech", "nameLower": "halfleech"}, {"id": 1, "name": "Freeleech", "nameLower": "freeleech"}]),
        false,
    ));
    cases
}

/// Every case of this area.
pub(super) fn cases() -> Vec<Case> {
    [
        quality_profiles(),
        custom_formats(),
        delay_and_release_profiles(),
        quality_definitions(),
        languages_and_flags(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[test]
fn quality_profiles_render() {
    render(quality_profiles());
}

#[test]
fn custom_formats_render() {
    render(custom_formats());
}

#[test]
fn delay_and_release_profiles_render() {
    render(delay_and_release_profiles());
}

#[test]
fn quality_definitions_render() {
    render(quality_definitions());
}

#[test]
fn languages_and_indexer_flags_render() {
    render(languages_and_flags());
}
