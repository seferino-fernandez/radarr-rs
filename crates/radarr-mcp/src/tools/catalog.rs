//! The tool table: every tool, its schemas and its handler come from the
//! operation catalogue's MCP faces, built once per handler.

use std::any::TypeId;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use radarr_catalog::mcp::{McpOperation, NoArgs};
use radarr_catalog::{View, Visitor, question, visit};
use radarr_core::RadarrClient;
use rmcp::handler::server::common::{schema_for_empty_input, schema_for_input};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, JsonObject, Tool, ToolAnnotations};
use schemars::JsonSchema;
use serde_json::Value;

use super::arguments::decode;
use super::error::{refusal, render, tool_error};
use super::schema::{close_object_map, output_schema};

/// A tool call whose arguments are checked, ready to run.
pub(super) type ToolFuture = Pin<Box<dyn Future<Output = CallToolResult> + Send>>;

/// A tool call whose arguments are checked, ready to be confirmed and run.
pub(super) struct Prepared {
    /// Runs the call.
    pub(super) call: ToolFuture,
    /// The question that confirms it, for a tool whose policy is destructive.
    pub(super) question: Option<String>,
}

/// Decodes and checks a call's arguments for a call through the client, or
/// returns the `invalid_arguments` message of arguments the operation refuses.
pub(super) type Prepare = fn(RadarrClient, &JsonObject) -> Result<Prepared, String>;

/// One tool: its advertised definition and the facts every call checks.
pub(crate) struct Entry {
    /// The tool as advertised, its input schema closed.
    pub(crate) tool: Tool,
    /// The argument names its input schema declares, in schema order.
    pub(crate) declared_keys: Box<[Box<str>]>,
    /// Whether its policy only reads.
    pub(crate) read_only: bool,
    /// Decodes its arguments, runs the operation's own checks and builds the
    /// call.
    pub(crate) prepare: Prepare,
    /// The tool that lists or shows what this tool reads or changes.
    pub(crate) list_tool: Option<&'static str>,
    /// Whether it queues a command Radarr runs later.
    pub(crate) queues: bool,
}

impl Entry {
    /// The other tool that lists the ids this tool takes, if it takes any.
    pub(super) fn id_source(&self) -> Option<&'static str> {
        let name = self.tool.name.as_ref();
        let noun = noun(name)?;
        let ids = [
            "id".to_owned(),
            "ids".to_owned(),
            format!("{noun}_id"),
            format!("{noun}_ids"),
        ];
        let takes_id = self
            .declared_keys
            .iter()
            .any(|key| ids.iter().any(|id| **id == **key));
        self.list_tool
            .filter(|list_tool| takes_id && *list_tool != name)
    }
}

/// The entry table and the advertised tool lists.
pub(crate) struct Catalog {
    pub(crate) entries: HashMap<&'static str, Entry>,
    /// Every tool, sorted by name, as `tools/list` advertises it.
    pub(crate) all_tools: Arc<[Tool]>,
    /// The read-only tools, sorted by name.
    pub(crate) read_only_tools: Arc<[Tool]>,
}

impl Catalog {
    /// Builds one entry per catalogue operation with an MCP face, closing
    /// each input schema once.
    pub(crate) fn new() -> Self {
        let tools = tools();
        let names: Vec<&'static str> = tools.iter().map(|(name, _entry)| *name).collect();
        let entries: HashMap<&'static str, Entry> = tools
            .into_iter()
            .map(|(name, mut entry)| {
                entry.list_tool = list_tool(name, &names);
                (name, entry)
            })
            .collect();
        let mut all_tools: Vec<Tool> = entries.values().map(|entry| entry.tool.clone()).collect();
        all_tools.sort_by(|left, right| left.name.cmp(&right.name));
        let read_only_tools = all_tools
            .iter()
            .filter(|tool| {
                entries
                    .get(tool.name.as_ref())
                    .is_some_and(|entry| entry.read_only)
            })
            .cloned()
            .collect();
        Self {
            entries,
            all_tools: all_tools.into(),
            read_only_tools,
        }
    }
}

/// Every catalogue operation the MCP server exposes, in catalogue order.
fn tools() -> Vec<(&'static str, Entry)> {
    struct Entries(Vec<(&'static str, Entry)>);
    impl Visitor for Entries {
        fn mcp<O: McpOperation>(&mut self) {
            if let Some(entry) = entry::<O>() {
                self.0.push(entry);
            }
        }
    }
    let mut entries = Entries(Vec::new());
    visit(&mut entries);
    entries.0
}

/// The entry of operation `O`, when it has an MCP face.
///
/// The title is set both at the top level and in the annotations, because
/// clients read either one.
fn entry<O: McpOperation>() -> Option<(&'static str, Entry)> {
    let face = O::SPEC.mcp?;
    let policy = O::SPEC.policy;
    let mut input = input_schema::<O::Args>();
    close_object_map(Arc::make_mut(&mut input));
    let declared_keys = input
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|properties| properties.keys().map(|key| key.as_str().into()))
        .collect();
    let tool = Tool::new_with_raw(face.tool, Some(face.description.into()), input)
        .with_title(face.title)
        .with_raw_output_schema(output_schema::<O::Result>())
        .with_annotations(ToolAnnotations::from_raw(
            Some(face.title.to_owned()),
            Some(policy.read_only),
            Some(policy.destructive),
            Some(policy.idempotent),
            Some(policy.open_world),
        ));
    Some((
        face.tool,
        Entry {
            tool,
            declared_keys,
            read_only: policy.read_only,
            prepare: prepare::<O>,
            list_tool: None,
            queues: matches!(O::SPEC.view, View::Queued { .. }),
        },
    ))
}

/// The input schema of a tool with arguments `A`; a tool without input
/// advertises the empty object schema.
#[expect(
    clippy::expect_used,
    reason = "every catalogue argument type has an object root, checked by the catalogue's schema test"
)]
fn input_schema<A: JsonSchema + 'static>() -> Arc<JsonObject> {
    if TypeId::of::<A>() == TypeId::of::<NoArgs>() {
        schema_for_empty_input()
    } else {
        schema_for_input::<Parameters<A>>().expect("tool input schema has an object root")
    }
}

/// Decodes and checks the arguments of operation `O` and builds the call that
/// runs it.
fn prepare<O: McpOperation>(
    client: RadarrClient,
    arguments: &JsonObject,
) -> Result<Prepared, String> {
    let args = decode::<O::Args>(arguments)?;
    let (params, shape) = O::params(args).map_err(|failure| refusal(&failure))?;
    O::check(&params).map_err(|error| refusal(&error.into()))?;
    let question = O::SPEC
        .policy
        .needs_confirmation()
        .then(|| question::<O>(&params));
    let call = Box::pin(async move {
        match O::handle_tool(&client, params, shape).await {
            Ok(result) => CallToolResult::structured(result),
            Err(error) => tool_error(render(&error)),
        }
    });
    Ok(Prepared { call, question })
}

/// What tool `name` acts on: the noun of `radarr_<verb>_<noun>` or
/// `radarr_bulk_<verb>_<noun>`, without the `_item` or `_items` that names an
/// entry of the queue, the history or the blocklist.
fn noun(name: &str) -> Option<&str> {
    let action = name.strip_prefix("radarr_")?;
    let (_verb, noun) = action
        .strip_prefix("bulk_")
        .unwrap_or(action)
        .split_once('_')?;
    let entries = noun
        .strip_suffix("_items")
        .or_else(|| noun.strip_suffix("_item"));
    Some(entries.unwrap_or(noun))
}

/// The changes whose name does not lead to the tool that shows their result,
/// and that tool.
const SHOWN_BY: [(&str, &str); 4] = [
    // Its movies are in the library; radarr_list_import_list_movies shows what
    // the import lists hold.
    ("radarr_create_import_list_movies", "radarr_list_movies"),
    ("radarr_set_config", "radarr_get_config"),
    ("radarr_set_host_config", "radarr_get_config"),
    ("radarr_set_movie_monitored", "radarr_list_movies"),
];

/// The tool that lists or shows what tool `name` reads or changes: the one
/// [`SHOWN_BY`] names, else the list tool for its noun, when one is registered.
/// `radarr_get_movie_file` lists with `radarr_list_movie_files`,
/// `radarr_delete_delay_profile` with `radarr_list_delay_profiles`.
fn list_tool(name: &str, names: &[&'static str]) -> Option<&'static str> {
    if let Some((_, shown_by)) = SHOWN_BY.iter().find(|(change, _)| *change == name) {
        return Some(shown_by);
    }
    let noun = noun(name)?;
    let candidates = [
        format!("radarr_list_{noun}s"),
        noun.strip_suffix('y')
            .map_or_else(String::new, |stem| format!("radarr_list_{stem}ies")),
        format!("radarr_list_{noun}"),
    ];
    candidates
        .iter()
        .find_map(|candidate| names.iter().find(|known| **known == candidate.as_str()))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::{Catalog, SHOWN_BY, list_tool};

    #[test]
    fn declared_keys_follow_the_input_schema() {
        let catalog = Catalog::new();
        let keys = |name: &str| -> Vec<String> {
            catalog.entries[name]
                .declared_keys
                .iter()
                .map(ToString::to_string)
                .collect()
        };
        assert_eq!(keys("radarr_get_movie"), ["id"]);
        assert_eq!(keys("radarr_list_tags"), Vec::<String>::new());
    }

    #[test]
    fn every_entry_names_the_list_tool_of_its_noun_when_one_exists() {
        let catalog = Catalog::new();
        assert_eq!(
            catalog.entries["radarr_get_movie"].list_tool,
            Some("radarr_list_movies")
        );
        assert_eq!(
            catalog.entries["radarr_delete_provider"].list_tool,
            Some("radarr_list_providers")
        );
        assert_eq!(catalog.entries["radarr_ping_server"].list_tool, None);
    }

    #[test]
    fn every_tool_named_by_hand_is_registered() {
        let catalog = Catalog::new();
        for (change, shown_by) in SHOWN_BY {
            assert!(!catalog.entries[change].read_only, "{change}");
            assert!(catalog.entries[shown_by].read_only, "{shown_by}");
        }
    }

    #[test]
    fn a_tool_names_the_list_tool_of_its_noun() {
        let names = [
            "radarr_list_movies",
            "radarr_list_movie_files",
            "radarr_list_delay_profiles",
            "radarr_list_history",
            "radarr_list_quality_definitions",
            "radarr_list_entries",
        ];
        for (tool, list) in [
            ("radarr_get_movie", Some("radarr_list_movies")),
            ("radarr_delete_movie_file", Some("radarr_list_movie_files")),
            (
                "radarr_update_delay_profile",
                Some("radarr_list_delay_profiles"),
            ),
            (
                "radarr_get_quality_definition",
                Some("radarr_list_quality_definitions"),
            ),
            ("radarr_retry_history_item", Some("radarr_list_history")),
            ("radarr_bulk_edit_movies", Some("radarr_list_movies")),
            (
                "radarr_bulk_delete_movie_files",
                Some("radarr_list_movie_files"),
            ),
            ("radarr_get_entry", Some("radarr_list_entries")),
            ("radarr_delete_tag", None),
            ("radarr_ping", None),
        ] {
            assert_eq!(list_tool(tool, &names), list, "{tool}");
        }
    }
}
