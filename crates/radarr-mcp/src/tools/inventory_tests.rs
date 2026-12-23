//! The advertised tool inventory per mode, one compact line per tool, and
//! the cross-check that the tools are exactly the catalogue's MCP faces.

use std::collections::{BTreeMap, BTreeSet};

use radarr_catalog::{Operation, Visitor, visit};
use serde_json::Value;

use super::connection::{McpConnection, default_settings};
use super::handler::Settings;
use super::test_support::Radarr;

/// Every catalogue operation with an MCP face: its tool name, its operation
/// name and its CLI command path (`-` without a CLI face).
fn faces() -> Vec<(&'static str, &'static str, String)> {
    struct Faces(Vec<(&'static str, &'static str, String)>);
    impl Visitor for Faces {
        fn operation<O: Operation>(&mut self) {
            let spec = O::SPEC;
            if let Some(mcp) = spec.mcp {
                let cli = spec.cli.map_or_else(
                    || "-".to_owned(),
                    |cli| {
                        [Some(cli.group), cli.section, Some(cli.name)]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>()
                            .join(" ")
                    },
                );
                self.0.push((mcp.tool, spec.name, cli));
            }
        }
    }
    let mut faces = Faces(Vec::new());
    visit(&mut faces);
    faces.0
}

/// The tools a server with `settings` advertises.
async fn advertised(settings: Settings) -> Vec<Value> {
    let server = Radarr::expecting_no_requests();
    McpConnection::start(&server, settings, false)
        .await
        .list()
        .await
}

fn hint(tool: &Value, name: &str) -> String {
    tool["annotations"][name]
        .as_bool()
        .map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn names(values: Option<&Value>) -> String {
    let names: Vec<&str> = match values {
        Some(Value::Object(properties)) => properties.keys().map(String::as_str).collect(),
        Some(Value::Array(required)) => required.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if names.is_empty() {
        "-".to_owned()
    } else {
        names.join(",")
    }
}

/// One line per tool: name, CLI path, title, the read-only, destructive,
/// idempotent and open-world hints, properties and required properties.
fn inventory(tools: &[Value]) -> String {
    let cli: BTreeMap<&str, String> = faces()
        .into_iter()
        .map(|(tool, _name, cli)| (tool, cli))
        .collect();
    tools
        .iter()
        .map(|tool| {
            let name = tool["name"].as_str().unwrap_or_default();
            format!(
                "{name} | {} | {} | ro={} destructive={} idempotent={} open={} | {} | {}",
                cli.get(name).map_or("?", String::as_str),
                tool["title"].as_str().unwrap_or_default(),
                hint(tool, "readOnlyHint"),
                hint(tool, "destructiveHint"),
                hint(tool, "idempotentHint"),
                hint(tool, "openWorldHint"),
                names(tool["inputSchema"].get("properties")),
                names(tool["inputSchema"].get("required")),
            )
        })
        .map(|line| line + "\n")
        .collect::<Vec<_>>()
        .concat()
}

#[tokio::test]
async fn the_default_inventory() {
    insta::assert_snapshot!(inventory(&advertised(default_settings()).await));
}

#[tokio::test]
async fn the_read_only_inventory() {
    let settings = Settings {
        read_only: true,
        ..default_settings()
    };
    insta::assert_snapshot!(inventory(&advertised(settings).await));
}

#[tokio::test]
async fn the_tools_are_exactly_the_catalogue_mcp_faces() {
    let advertised: BTreeSet<String> = advertised(default_settings())
        .await
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect();
    let faces = faces();
    let mut problems: Vec<String> = faces
        .iter()
        .filter(|(tool, _name, _cli)| !advertised.contains(*tool))
        .map(|(tool, name, _cli)| format!("{name}: no MCP tool `{tool}`"))
        .collect();
    let declared: BTreeSet<&str> = faces.iter().map(|(tool, _name, _cli)| *tool).collect();
    problems.extend(
        advertised
            .iter()
            .filter(|tool| !declared.contains(tool.as_str()))
            .map(|tool| format!("{tool}: no catalogue operation")),
    );
    assert_eq!(problems, [] as [String; 0]);
    assert_eq!(
        declared.len(),
        faces.len(),
        "two operations share a tool name"
    );
}
