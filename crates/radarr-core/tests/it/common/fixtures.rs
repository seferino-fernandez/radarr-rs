//! Shared response fixtures for integration tests.
//!
//! Fixtures live once, under `crates/radarr-core/tests/fixtures/v3/`, as
//! `<resource>/<case>.json`. The other crates' tests include this file by path,
//! so every crate reads the same files.

use serde_json::Value;

/// The fixture root, from any crate in the workspace.
const ROOT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../radarr-core/tests/fixtures/v3"
);

/// The fixture `name` (`<resource>/<case>`, as `movie/populated`).
#[expect(
    clippy::panic,
    reason = "a missing or malformed fixture is a broken test"
)]
pub(crate) fn fixture(name: &str) -> Value {
    assert!(
        name.contains('/'),
        "fixture {name:?} is not <resource>/<case>"
    );
    let path = format!("{ROOT}/{name}.json");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("parse {path}: {error}"))
}

/// The directory holding every fixture resource.
pub(crate) fn fixture_root() -> &'static str {
    ROOT
}
