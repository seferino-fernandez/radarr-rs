//! The generated command tree: its verbs, groups and clap's own checks.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use radarr_catalog::cli::CliOperation;
use radarr_catalog::{Visitor, visit};
use radarr_core::env::MapEnv;

use crate::{Input, command, run_with_env};

/// The commands that run without the API and so belong to no operation.
const LOCAL: &[&str] = &["completions", "man"];

/// The verbs every resource group uses.
const STANDARD_VERBS: &[&str] = &[
    "list",
    "get",
    "create",
    "update",
    "delete",
    "bulk-edit",
    "bulk-delete",
    "test",
    "test-all",
    "schema",
];

/// The catalogue's domain verbs: actions that are none of the standard ones.
const DOMAIN_VERBS: &[&str] = &[
    "alternative-titles",
    "api-info",
    "browse",
    "bulk-create",
    "cancel",
    "clear",
    "commit",
    "credits",
    "cutoff",
    "disk-space",
    "examples",
    "extra-files",
    "file",
    "files",
    "get-details",
    "grab",
    "health",
    "import",
    "limits",
    "list-details",
    "lookup",
    "media-files",
    "missing",
    "ping",
    "refresh",
    "rename",
    "rename-preview",
    "reorder",
    "reprocess",
    "rescan",
    "restart",
    "restore",
    "retry",
    "rss-sync",
    "run",
    "search",
    "search-cutoff",
    "search-missing",
    "search-movies",
    "set",
    "set-monitored",
    "shutdown",
    "status",
    "task",
    "tasks",
    "title",
    "type",
    "updates",
    "upload-restore",
];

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
    walk(&command(), "", &mut leaves);
    leaves
}

#[test]
fn every_leaf_verb_is_standard_or_a_catalogue_domain_verb() {
    let unknown: Vec<String> = leaves()
        .into_iter()
        .filter(|leaf| {
            let verb = leaf.rsplit(' ').next().unwrap_or(leaf);
            !LOCAL.contains(&leaf.as_str())
                && !STANDARD_VERBS.contains(&verb)
                && !DOMAIN_VERBS.contains(&verb)
        })
        .collect();
    assert!(unknown.is_empty(), "leaves with unknown verbs: {unknown:?}");
}

#[test]
fn no_leaf_uses_a_retired_verb() {
    let retired = [
        "add",
        "bulk-update",
        "bulk-add",
        "remove",
        "remove-bulk",
        "grab-bulk",
        "testall",
    ];
    for leaf in leaves() {
        let verb = leaf.rsplit(' ').next().unwrap_or(&leaf);
        assert!(!retired.contains(&verb), "{leaf}");
    }
}

#[test]
fn every_domain_verb_is_used() {
    let verbs: BTreeSet<String> = leaves()
        .iter()
        .filter_map(|leaf| leaf.rsplit(' ').next().map(str::to_owned))
        .collect();
    for verb in DOMAIN_VERBS {
        assert!(verbs.contains(*verb), "{verb} is listed but unused");
    }
}

#[test]
fn every_group_requires_a_subcommand() {
    fn check(command: &clap::Command, path: &str) {
        for sub in command.get_subcommands() {
            let path = format!("{path} {}", sub.get_name());
            if sub.has_subcommands() {
                assert!(sub.is_subcommand_required_set(), "{path}");
                check(sub, &path);
            }
        }
    }
    check(&command(), "radarr");
}

#[test]
fn the_shortcut_and_the_settings_sections_are_in_the_tree() {
    let leaves = leaves();
    for leaf in [
        "status",
        "system status",
        "settings naming get",
        "settings naming set",
        "settings naming examples",
        "settings host set",
        "movies create",
        "indexers test-all",
        "quality-definitions bulk-edit",
        "completions",
        "man",
    ] {
        assert!(leaves.contains(leaf), "{leaf} is missing");
    }
    assert!(!leaves.iter().any(|leaf| leaf.starts_with("config ")));
}

#[test]
fn the_command_tree_passes_clap_debug_assertions() {
    command().debug_assert();
}

#[test]
fn the_main_commands_show_examples_in_long_help() {
    let mut root = command();
    root.build();
    for path in [
        &["movies", "list"][..],
        &["movies", "create"],
        &["movies", "delete"],
        &["queue", "list"],
        &["commands", "search-movies"],
        &["settings", "naming", "set"],
        &["indexers", "create"],
    ] {
        let mut leaf = &root;
        for name in path {
            leaf = leaf
                .find_subcommand(name)
                .unwrap_or_else(|| panic!("{path:?}"));
        }
        let examples = leaf
            .get_after_long_help()
            .map_or_default(ToString::to_string);
        assert!(
            examples.starts_with("Examples:") && examples.contains("radarr "),
            "{path:?}: {examples}"
        );
    }
}

#[test]
fn only_the_named_commands_have_examples() {
    let mut root = command();
    root.build();
    for path in [
        &["movies", "get"][..],
        &["tags", "list"],
        &["queue", "delete"],
        &["settings", "naming", "get"],
        &["settings", "host", "set"],
        &["indexers", "update"],
        &["download-clients", "create"],
    ] {
        let mut leaf = &root;
        for name in path {
            leaf = leaf
                .find_subcommand(name)
                .unwrap_or_else(|| panic!("{path:?}"));
        }
        assert!(leaf.get_after_long_help().is_none(), "{path:?}");
    }
}

/// Every leaf path the catalogue's CLI faces declare, shortcuts included,
/// with the operations that declare it.
fn declared_leaves() -> BTreeMap<String, Vec<&'static str>> {
    struct Faces(BTreeMap<String, Vec<&'static str>>);
    impl Visitor for Faces {
        fn cli<O: CliOperation>(&mut self) {
            let Some(face) = O::SPEC.cli else {
                return;
            };
            let path = match face.section {
                Some(section) => format!("{} {section} {}", face.group, face.name),
                None => format!("{} {}", face.group, face.name),
            };
            self.0.entry(path).or_default().push(O::SPEC.name);
            if let Some(shortcut) = face.shortcut {
                self.0
                    .entry(shortcut.to_owned())
                    .or_default()
                    .push(O::SPEC.name);
            }
        }
    }
    let mut faces = Faces(BTreeMap::new());
    visit(&mut faces);
    faces.0
}

#[test]
fn every_operation_with_a_cli_face_has_exactly_one_leaf() {
    let leaves = leaves();
    let mut problems = Vec::new();
    for (path, operations) in declared_leaves() {
        for operation in &operations {
            if !leaves.contains(&path) {
                problems.push(format!("{operation}: no CLI leaf `radarr {path}`"));
            }
        }
        if operations.len() > 1 {
            problems.push(format!(
                "{}: share the leaf `radarr {path}`",
                operations.join(", ")
            ));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn every_leaf_is_a_catalogue_operation_or_a_local_command() {
    let declared = declared_leaves();
    let strays: Vec<String> = leaves()
        .into_iter()
        .filter(|leaf| !LOCAL.contains(&leaf.as_str()) && !declared.contains_key(leaf))
        .collect();
    assert!(strays.is_empty(), "leaves without an operation: {strays:?}");
}

#[test]
fn the_leaf_set_is_approved() {
    let listing: Vec<String> = leaves()
        .into_iter()
        .map(|leaf| format!("radarr {leaf}"))
        .collect();
    insta::assert_snapshot!(listing.join("\n"));
}

#[test]
fn every_leaf_renders_its_help_and_exits_zero() {
    let mut failures = Vec::new();
    for leaf in leaves() {
        let argv: Vec<&str> = std::iter::once("radarr")
            .chain(leaf.split(' '))
            .chain(["--help"])
            .collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run_with_env(
            argv,
            &MapEnv::new(),
            &mut out,
            &mut err,
            Input::new(&mut "".as_bytes()),
        );
        let help = String::from_utf8_lossy(&out);
        if code != ExitCode::SUCCESS
            || !err.is_empty()
            || !help.contains(&format!("Usage: radarr {leaf}"))
        {
            failures.push(format!(
                "{leaf}: {code:?}\n{help}{}",
                String::from_utf8_lossy(&err)
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
