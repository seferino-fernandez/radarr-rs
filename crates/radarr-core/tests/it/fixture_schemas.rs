//! Every shared fixture under the fixture root is valid JSON.

use std::fs;

use crate::common::{self, fixture};

/// Every `<resource>/<case>` fixture under the fixture root.
#[expect(
    clippy::expect_used,
    reason = "the fixture tree is checked in and readable, with UTF-8 names"
)]
fn fixture_names() -> Vec<String> {
    let mut names = Vec::new();
    for resource in fs::read_dir(common::fixture_root()).expect("read the fixture root") {
        let resource = resource.expect("read a fixture directory");
        if !resource.path().is_dir() {
            continue;
        }
        let directory = resource.file_name().to_string_lossy().into_owned();
        for case in fs::read_dir(resource.path()).expect("read a fixture directory") {
            let case = case.expect("read a fixture file").path();
            assert_eq!(
                case.extension().and_then(|extension| extension.to_str()),
                Some("json"),
                "{} is not a .json fixture",
                case.display()
            );
            let stem = case
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a UTF-8 fixture name");
            names.push(format!("{directory}/{stem}"));
        }
    }
    names.sort();
    names
}

#[test]
fn every_fixture_parses_as_json() {
    let names = fixture_names();
    assert!(!names.is_empty(), "no fixtures found");
    for name in names {
        fixture(&name);
    }
}
