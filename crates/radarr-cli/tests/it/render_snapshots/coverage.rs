//! Every leaf of the command tree has a render case.

use std::collections::BTreeSet;

use super::harness::Case;
use super::{activity, host_files, library, organizing, profiles, providers, settings, system};

/// The leaves that print no API output: they write scripts and pages.
const LOCAL: &[&str] = &["completions", "man"];

/// Every leaf command's path below `radarr`, such as `movies list`.
fn leaves() -> BTreeSet<String> {
    fn walk(command: &clap::Command, path: &str, leaves: &mut BTreeSet<String>) {
        for sub in command.get_subcommands() {
            let path = if path.is_empty() {
                sub.get_name().to_owned()
            } else {
                format!("{path} {}", sub.get_name())
            };
            if sub.has_subcommands() {
                walk(sub, &path, leaves);
            } else {
                leaves.insert(path);
            }
        }
    }
    let mut leaves = BTreeSet::new();
    walk(&radarr_cli::command(), "", &mut leaves);
    leaves
}

/// The leaf of every render case.
fn rendered() -> BTreeSet<String> {
    let areas: [fn() -> Vec<Case>; 8] = [
        library::cases,
        activity::cases,
        organizing::cases,
        profiles::cases,
        providers::cases,
        settings::cases,
        host_files::cases,
        system::cases,
    ];
    areas
        .iter()
        .flat_map(|cases| cases())
        .map(|case| case.leaf().to_owned())
        .collect()
}

#[test]
fn every_leaf_has_a_render_case() {
    let rendered = rendered();
    let missing: Vec<String> = leaves()
        .into_iter()
        .filter(|leaf| !LOCAL.contains(&leaf.as_str()) && !rendered.contains(leaf))
        .collect();
    assert!(
        missing.is_empty(),
        "leaves with no render case: {missing:?}"
    );
}

#[test]
fn every_render_case_is_a_leaf() {
    let leaves = leaves();
    let unknown: Vec<String> = rendered()
        .into_iter()
        .filter(|leaf| !leaves.contains(leaf))
        .collect();
    assert!(
        unknown.is_empty(),
        "render cases naming no leaf: {unknown:?}"
    );
}
