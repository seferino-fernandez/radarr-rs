//! Production modules carry no test-only items: `#[cfg(test)]` gates only
//! test modules, so what a test needs is either real API or lives in the test.

use std::fs;
use std::path::{Path, PathBuf};

/// Every `.rs` file below `dir`.
#[expect(
    clippy::expect_used,
    reason = "the workspace source tree is readable while its tests run"
)]
fn sources(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read a source directory") {
        let path = entry.expect("read a source entry").path();
        if path.is_dir() {
            sources(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// The 1-based line of each `#[cfg(test)]` in `text` whose item, after any
/// further attributes, is not a `mod`.
fn gated_items(text: &str) -> Vec<usize> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let tails = std::iter::successors(Some(lines.as_slice()), |tail| {
        tail.split_first()
            .map(|(_, rest)| rest)
            .filter(|rest| !rest.is_empty())
    });
    let mut offenders = Vec::new();
    for (number, tail) in (1_usize..).zip(tails) {
        let Some((first, after)) = tail.split_first() else {
            continue;
        };
        let Some(rest) = first.strip_prefix("#[cfg(test)]") else {
            continue;
        };
        let item = if rest.is_empty() {
            item_after_attributes(after)
        } else {
            rest.trim_start()
        };
        let item = item
            .strip_prefix("pub(crate) ")
            .or_else(|| item.strip_prefix("pub(super) "))
            .or_else(|| item.strip_prefix("pub "))
            .unwrap_or(item);
        if !item.starts_with("mod ") {
            offenders.push(number);
        }
    }
    offenders
}

/// The first line of `lines` outside the attributes they start with, which
/// may span several lines.
fn item_after_attributes<'a>(lines: &[&'a str]) -> &'a str {
    let mut depth = 0_i32;
    for line in lines {
        if depth == 0 && !line.starts_with("#[") {
            return line;
        }
        for character in line.chars() {
            match character {
                '[' => depth = depth.saturating_add(1),
                ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    ""
}

#[test]
fn cfg_test_gates_only_test_modules_in_production_code() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for member in fs::read_dir(&crates).expect("read the crates directory") {
        let src = member.expect("read a crate entry").path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    assert!(files.len() > 50, "found only {} source files", files.len());
    let mut offenders = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("read a source file");
        for line in gated_items(&text) {
            offenders.push(format!("{}:{line}", file.display()));
        }
    }
    offenders.sort();
    assert_eq!(offenders, [] as [String; 0], "test-only items in src");
}

#[test]
fn a_gated_module_passes_and_a_gated_item_is_named() {
    let text = "\
#[cfg(test)]
mod tests;

#[cfg(test)]
#[expect(
    unreachable_pub,
    reason = \"why\"
)]
mod macro_tests {}

#[cfg(test)]
#[cfg(feature = \"config\")]
pub(crate) mod config_tests {}

#[cfg(test)]
impl Thing {
    fn helper() {}
}

#[cfg(test)]
pub(crate) fn helper() {}
#[cfg(test)] mod inline;
#[cfg(test)] const LIMIT: usize = 1;
";
    assert_eq!(gated_items(text), [15, 20, 23]);
}
