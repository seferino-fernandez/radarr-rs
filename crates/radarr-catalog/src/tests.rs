//! Invariants over every catalogue entry.

use std::collections::BTreeSet;

use crate::{GROUPS, OPERATION_COUNT, Operation, Policy, Spec, Visitor, names, visit};

/// Every preset the catalogue offers, by name.
const PRESETS: &[(&str, Policy)] = &[
    ("READ", Policy::READ),
    ("SEARCH", Policy::SEARCH),
    ("CLOSED_CREATE", Policy::CLOSED_CREATE),
    ("CLOSED_UPDATE", Policy::CLOSED_UPDATE),
    ("EXTERNAL_CREATE", Policy::EXTERNAL_CREATE),
    ("EXTERNAL_UPDATE", Policy::EXTERNAL_UPDATE),
    ("EXTERNAL_ACTION", Policy::EXTERNAL_ACTION),
    ("DESTRUCTIVE_UPDATE", Policy::DESTRUCTIVE_UPDATE),
    (
        "DESTRUCTIVE_EXTERNAL_ACTION",
        Policy::DESTRUCTIVE_EXTERNAL_ACTION,
    ),
    ("DELETE", Policy::DELETE),
    ("PROCESS_ACTION", Policy::PROCESS_ACTION),
];

/// Every entry's spec, in [`visit`] order.
fn specs() -> Vec<Spec> {
    struct Specs(Vec<Spec>);
    impl Visitor for Specs {
        fn operation<O: Operation>(&mut self) {
            self.0.push(O::SPEC);
        }
    }
    let mut specs = Specs(Vec::new());
    visit(&mut specs);
    specs.0
}

/// Whether `title` is sentence case: a capital first letter, later words
/// lower case unless they are all capitals, and no trailing period.
fn is_sentence_case(title: &str) -> bool {
    let mut words = title.split(' ');
    let first_is_capital = words
        .next()
        .and_then(|word| word.chars().next())
        .is_some_and(|first| first.is_ascii_uppercase());
    let rest_are_lower = words.all(|word| {
        !word.starts_with(|c: char| c.is_ascii_uppercase())
            || word.chars().all(|c| !c.is_ascii_lowercase())
    });
    first_is_capital && rest_are_lower && !title.ends_with('.') && title.trim() == title
}

/// Whether `tool` is `radarr_` followed by two or more lower-case words.
fn is_tool_name(tool: &str) -> bool {
    tool.strip_prefix("radarr_").is_some_and(|rest| {
        let words: Vec<&str> = rest.split('_').collect();
        words.len() >= 2
            && words
                .iter()
                .all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase()))
    })
}

#[test]
fn the_tool_name_check_accepts_only_radarr_verb_noun_names() {
    assert!(is_tool_name("radarr_list_movies"));
    assert!(is_tool_name("radarr_get_auto_tagging"));
    for bad in [
        "radarr_movies",
        "radarr__movies",
        "radarr_list_movies_",
        "radarr_List_movies",
        "radarr_list_movies2",
        "other_list_movies",
        "list_movies",
    ] {
        assert!(!is_tool_name(bad), "{bad}");
    }
}

#[test]
fn the_sentence_case_check_accepts_only_sentence_case() {
    assert!(is_sentence_case("List movies"));
    assert!(is_sentence_case("Get TMDB collection"));
    for bad in ["list movies", "List Movies", "List movies.", " List movies"] {
        assert!(!is_sentence_case(bad), "{bad}");
    }
}

#[test]
fn the_catalogue_declares_the_pinned_number_of_operations() {
    assert_eq!(names().count(), OPERATION_COUNT);
    assert_eq!(specs().len(), OPERATION_COUNT);
}

#[test]
fn names_are_unique() {
    let mut names = BTreeSet::new();
    let mut paths = BTreeSet::new();
    let mut tools = BTreeSet::new();
    for spec in specs() {
        assert!(names.insert(spec.name), "duplicate name {}", spec.name);
        if let Some(cli) = spec.cli {
            assert!(
                paths.insert((cli.group, cli.section, cli.name)),
                "duplicate CLI path {} {:?} {}",
                cli.group,
                cli.section,
                cli.name
            );
        }
        if let Some(mcp) = spec.mcp {
            assert!(tools.insert(mcp.tool), "duplicate tool {}", mcp.tool);
        }
    }
}

#[test]
fn shortcuts_are_unique_and_never_shadow_a_group() {
    let mut shortcuts = BTreeSet::new();
    for spec in specs() {
        let Some(shortcut) = spec.cli.and_then(|cli| cli.shortcut) else {
            continue;
        };
        assert!(shortcuts.insert(shortcut), "duplicate shortcut {shortcut}");
        assert!(
            GROUPS.iter().all(|group| group.name != shortcut),
            "shortcut {shortcut} is also a group"
        );
    }
}

#[test]
fn a_group_holds_either_sections_or_plain_commands() {
    let specs = specs();
    for spec in &specs {
        let Some(cli) = spec.cli else {
            continue;
        };
        let sectioned = |other: &Spec| {
            other
                .cli
                .is_some_and(|o| o.group == cli.group && o.section.is_some())
        };
        assert!(
            specs
                .iter()
                .filter(|other| other.cli.is_some_and(|o| o.group == cli.group))
                .all(|other| sectioned(other) == cli.section.is_some()),
            "{} mixes sections and plain commands",
            cli.group
        );
    }
}

#[test]
fn every_tool_is_named_radarr_verb_noun() {
    for spec in specs() {
        if let Some(mcp) = spec.mcp {
            assert!(is_tool_name(mcp.tool), "{}", mcp.tool);
        }
    }
}

#[test]
fn titles_are_sentence_case_without_a_trailing_period() {
    for spec in specs() {
        assert!(
            is_sentence_case(spec.title),
            "{}: {}",
            spec.name,
            spec.title
        );
        if let Some(mcp) = spec.mcp {
            assert!(is_sentence_case(mcp.title), "{}: {}", mcp.tool, mcp.title);
        }
    }
}

#[test]
fn every_destructive_operation_writes() {
    for spec in specs() {
        if spec.policy.needs_confirmation() {
            assert!(
                spec.policy.destructive == Some(true) && !spec.policy.read_only,
                "{}",
                spec.name
            );
        }
    }
}

#[test]
fn every_policy_is_a_standard_preset() {
    for spec in specs() {
        assert!(
            PRESETS.iter().any(|(_, preset)| *preset == spec.policy),
            "{}: {:?}",
            spec.name,
            spec.policy
        );
    }
}

#[test]
fn every_preset_is_used_by_an_operation() {
    let specs = specs();
    for (name, preset) in PRESETS {
        assert!(
            specs.iter().any(|spec| spec.policy == *preset),
            "{name} is unused"
        );
    }
}

#[test]
fn every_operation_has_a_cli_face_an_mcp_face_or_both() {
    for spec in specs() {
        assert!(spec.cli.is_some() || spec.mcp.is_some(), "{}", spec.name);
    }
}

#[test]
fn every_operation_has_help() {
    for spec in specs() {
        assert!(!spec.about.get().trim().is_empty(), "{}", spec.name);
        if let Some(mcp) = spec.mcp {
            assert!(!mcp.description.get().trim().is_empty(), "{}", mcp.tool);
        }
    }
}

#[test]
fn groups_list_their_operations_contiguously_in_group_order() {
    let mut seen: Vec<&str> = Vec::new();
    for spec in specs() {
        let Some(cli) = spec.cli else {
            continue;
        };
        if seen.last() != Some(&cli.group) {
            assert!(!seen.contains(&cli.group), "{} is split", cli.group);
            seen.push(cli.group);
        }
    }
    let expected: Vec<&str> = GROUPS.iter().map(|group| group.name).collect();
    assert_eq!(seen, expected);
}

#[cfg(feature = "cli")]
#[test]
fn every_cli_face_builds_a_valid_command() {
    use crate::cli::CliOperation;

    struct Commands(usize);
    impl Visitor for Commands {
        fn cli<O: CliOperation>(&mut self) {
            let name = O::SPEC.cli.map_or(O::SPEC.name, |cli| cli.name);
            let command = <O::Args as clap::Args>::augment_args(clap::Command::new(name));
            command.debug_assert();
            self.0 = self.0.saturating_add(1);
        }
    }
    let mut commands = Commands(0);
    visit(&mut commands);
    assert_eq!(
        commands.0,
        specs().iter().filter(|spec| spec.cli.is_some()).count()
    );
}

#[cfg(feature = "mcp")]
#[test]
fn every_tool_has_a_closed_input_schema_and_bounded_schemas() {
    use schemars::generate::SchemaSettings;

    use crate::mcp::McpOperation;

    struct Tools(usize);
    impl Visitor for Tools {
        fn mcp<O: McpOperation>(&mut self) {
            let tool = O::SPEC.mcp.map_or(O::SPEC.name, |mcp| mcp.tool);
            let input = serde_json::to_value(
                SchemaSettings::draft2020_12()
                    .for_deserialize()
                    .into_generator()
                    .into_root_schema_for::<O::Args>(),
            )
            .unwrap();
            assert_eq!(input["type"], "object", "{tool}: {input}");
            assert_eq!(input["additionalProperties"], false, "{tool}: {input}");
            assert!(
                input.to_string().len() <= 4096,
                "{tool}: input schema too large"
            );
            let output = serde_json::to_value(
                SchemaSettings::draft2020_12()
                    .for_serialize()
                    .into_generator()
                    .into_root_schema_for::<O::Result>(),
            )
            .unwrap();
            assert_eq!(output["type"], "object", "{tool}: {output}");
            assert!(
                output.to_string().len() <= 8192,
                "{tool}: output schema too large"
            );
            self.0 = self.0.saturating_add(1);
        }
    }
    let mut tools = Tools(0);
    visit(&mut tools);
    assert_eq!(
        tools.0,
        specs().iter().filter(|spec| spec.mcp.is_some()).count()
    );
}

#[test]
fn only_the_restores_carry_a_cli_note_and_it_names_the_restart() {
    let noted: Vec<(&str, &str)> = specs()
        .iter()
        .filter_map(|spec| Some((spec.name, spec.cli?.note?)))
        .collect();
    let names: Vec<&str> = noted.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["restore_backup", "restore_backup_archive"]);
    for (name, note) in noted {
        assert!(note.contains("radarr system restart"), "{name}: {note}");
    }
}

#[test]
fn a_note_needs_a_cli_face() {
    let spec = Spec::new("x", "X", "x", Policy::READ, crate::View::JsonOnly).note("n");
    assert!(spec.cli.is_none());
    let spec = spec.cli("g", "x").note("n");
    assert_eq!(spec.cli.and_then(|face| face.note), Some("n"));
}

#[test]
fn provider_create_and_update_help_explain_the_stored_secret_placeholder() {
    for spec in specs() {
        let Some(face) = spec.cli else { continue };
        let is_provider_write = ["create", "update"].contains(&face.name)
            && [
                "indexers",
                "download-clients",
                "import-lists",
                "notifications",
                "metadata",
            ]
            .contains(&face.group);
        if !is_provider_write {
            continue;
        }
        let help = spec.long_about.unwrap_or_default();
        assert!(help.contains("`********`"), "{}: {help}", spec.name);
        let start = if face.name == "create" {
            "schema"
        } else {
            "get <ID>"
        };
        assert!(
            help.contains(&format!("`radarr {} {start}", face.group)),
            "{}: {help}",
            spec.name
        );
    }
}
