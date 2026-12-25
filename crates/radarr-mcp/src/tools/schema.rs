//! Tool schemas: output schemas that describe what a result serializes to,
//! and closing input schemas so they advertise that unexpected properties are
//! not accepted.
//!
//! Closing a schema only changes what is advertised; the call pipeline rejects
//! undeclared keys and decodes arguments before anything runs.

use std::sync::Arc;

use rmcp::model::JsonObject;
use schemars::generate::SchemaSettings;
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema};
use serde_json::{Map, Value};

/// The draft 2020-12 schema of what serde emits for `T`, without a root
/// `title`.
///
/// rmcp's own output schema describes what `T` accepts when decoded, which
/// differs from what a tool returns wherever serialization differs, such as
/// optional fields that are omitted rather than sent as `null`. Output
/// schemas stay open and their ids may be 0: a result carries what Radarr
/// sent, with a 0 where an id is not set, and a `verbose` one has more fields
/// than the compact view the schema describes.
pub(super) fn output_schema<T: JsonSchema>() -> Arc<JsonObject> {
    let mut schema = SchemaSettings::draft2020_12()
        .for_serialize()
        .with_transform(RecursiveTransform(allow_zero))
        .into_generator()
        .into_root_schema_for::<T>();
    let object = schema.ensure_object();
    object.remove("title");
    Arc::new(std::mem::take(object))
}

/// Removes the lower bound an id has.
fn allow_zero(schema: &mut Schema) {
    if schema.get("minimum") == Some(&Value::from(1)) {
        schema.remove("minimum");
    }
}

/// Recursively sets `additionalProperties: false` on every object schema node
/// within a JSON Schema value: the root, nested `properties`, `items`, and any
/// `$defs`/`definitions`. Idempotent.
pub(super) fn close_object_schemas(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            close_object_map(map);
        }
        Value::Array(items) => {
            for item in items {
                close_object_schemas(item);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Closes a single object schema map in place: for every object schema node it
/// sets `additionalProperties: false` and `required: []` when those keys are
/// absent, then recurses into nested values. Idempotent.
///
/// The empty `required: []` truthfully declares "no fields are required" for
/// parameterless/all-optional tools (schemars omits the key entirely when a
/// struct has no mandatory fields), satisfying scanners that require an explicit
/// `required` declaration. An existing `required` array is preserved verbatim.
pub(super) fn close_object_map(map: &mut Map<String, Value>) {
    let is_object_schema =
        map.get("type").and_then(Value::as_str) == Some("object") || map.contains_key("properties");
    if is_object_schema {
        if !map.contains_key("additionalProperties") {
            map.insert("additionalProperties".to_string(), Value::Bool(false));
        }
        if !map.contains_key("required") {
            map.insert("required".to_string(), Value::Array(Vec::new()));
        }
    }
    for (_key, value) in map.iter_mut() {
        close_object_schemas(value);
    }
}

#[cfg(test)]
mod tests {
    use super::close_object_schemas;
    use serde_json::json;

    #[test]
    fn closes_top_level_object() {
        let mut schema = json!({"type": "object", "properties": {"a": {"type": "string"}}});
        close_object_schemas(&mut schema);
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["required"], json!([]));
    }

    #[test]
    fn closes_nested_object_and_defs() {
        let mut schema = json!({
            "type": "object",
            "properties": {
                "items": {
                    "type": "array",
                    "items": {"type": "object", "properties": {"x": {"type": "number"}}}
                }
            },
            "$defs": {"Inner": {"type": "object", "properties": {"y": {"type": "string"}}}}
        });
        close_object_schemas(&mut schema);
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["required"], json!([]));
        assert_eq!(
            schema["properties"]["items"]["items"]["additionalProperties"],
            json!(false)
        );
        assert_eq!(
            schema["properties"]["items"]["items"]["required"],
            json!([])
        );
        assert_eq!(
            schema["$defs"]["Inner"]["additionalProperties"],
            json!(false)
        );
        assert_eq!(schema["$defs"]["Inner"]["required"], json!([]));
    }

    #[test]
    fn closes_empty_no_arg_object() {
        let mut schema = json!({"type": "object", "properties": {}});
        close_object_schemas(&mut schema);
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["required"], json!([]));
    }

    #[test]
    fn inserts_empty_required_when_absent() {
        let mut schema = json!({"type": "object", "properties": {"a": {"type": "string"}}});
        assert!(schema.get("required").is_none());
        close_object_schemas(&mut schema);
        assert_eq!(schema["required"], json!([]));
    }

    #[test]
    fn preserves_existing_non_empty_required() {
        // A populated `required` (e.g. from schemars for a mandatory field) must
        // be preserved verbatim, never overwritten or emptied.
        let mut schema = json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        });
        close_object_schemas(&mut schema);
        assert_eq!(schema["required"], json!(["id"]));
        assert_eq!(schema["additionalProperties"], json!(false));
    }

    #[test]
    fn preserves_existing_additional_properties() {
        let mut schema = json!({"type": "object", "additionalProperties": true});
        close_object_schemas(&mut schema);
        assert_eq!(schema["additionalProperties"], json!(true));
    }
}

#[cfg(test)]
mod router_tests {
    use super::close_object_schemas;
    use crate::tools::handler::AppTools;
    use serde_json::{Value, json};

    fn test_tools() -> AppTools {
        crate::tools::test_support::tools()
    }

    #[test]
    fn every_listed_tool_schema_is_closed() {
        let tools = test_tools();
        for tool in tools.advertised() {
            let mut v = Value::Object((*tool.input_schema).clone());
            close_object_schemas(&mut v); // already closed once: closing again must not panic
            assert_eq!(
                v["additionalProperties"],
                Value::Bool(false),
                "tool {} root schema must be closed",
                tool.name
            );
            // Every advertised tool's root schema must declare `required`
            // explicitly (either `[]` for all-optional/no-arg tools or a
            // populated array), so deterministic scanners don't flag a missing
            // `required` key.
            let required = v.get("required").unwrap_or_else(|| {
                panic!("tool {} root schema must declare `required`", tool.name)
            });
            assert!(
                required.is_array(),
                "tool {} root `required` must be an array, got {required}",
                tool.name
            );
        }
    }

    /// How many tools the server serves.
    const TOOL_COUNT: usize = 149;

    /// The largest input schema a tool may advertise.
    const MAX_INPUT_SCHEMA_BYTES: usize = 4 * 1024;

    /// The largest output schema a tool may advertise.
    const MAX_OUTPUT_SCHEMA_BYTES: usize = 8 * 1024;

    /// Whether `title` is sentence case: a capital first letter, and later
    /// words lower case unless written in capitals throughout, such as `TMDB`.
    fn is_sentence_case(title: &str) -> bool {
        let mut words = title.split(' ');
        let first_is_capitalized = words
            .next()
            .and_then(|word| word.chars().next())
            .is_some_and(char::is_uppercase);
        first_is_capitalized
            && words.all(|word| {
                word.chars().all(|c| !c.is_lowercase()) || word.chars().all(|c| !c.is_uppercase())
            })
    }

    #[test]
    fn sentence_case_allows_capitals_only_first_or_throughout() {
        assert!(is_sentence_case("Look up movies"));
        assert!(is_sentence_case("Get TMDB credits"));
        assert!(!is_sentence_case("Add Movie"));
        assert!(!is_sentence_case("add movie"));
        assert!(!is_sentence_case(""));
    }

    #[test]
    fn every_tool_has_a_typed_output_a_sentence_case_title_and_bounded_closed_schemas() {
        let tools = test_tools();
        assert_eq!(tools.advertised().len(), TOOL_COUNT);
        for tool in tools.advertised() {
            let name = &tool.name;
            let output = tool
                .output_schema
                .as_ref()
                .unwrap_or_else(|| panic!("{name} advertises no output schema"));
            let title = tool.title.as_deref().unwrap_or_default();
            assert_eq!(
                Some(title),
                tool.annotations
                    .as_ref()
                    .and_then(|annotations| annotations.title.as_deref()),
                "{name}"
            );
            assert!(is_sentence_case(title), "{name}: `{title}`");
            assert_eq!(
                tool.input_schema.get("additionalProperties"),
                Some(&Value::Bool(false)),
                "{name}"
            );
            let input = serde_json::to_string(&tool.input_schema).unwrap().len();
            assert!(
                input <= MAX_INPUT_SCHEMA_BYTES,
                "{name} input schema is {input} bytes"
            );
            let output = serde_json::to_string(output).unwrap().len();
            assert!(
                output <= MAX_OUTPUT_SCHEMA_BYTES,
                "{name} output schema is {output} bytes"
            );
        }
    }

    #[test]
    fn a_list_tool_advertises_its_compact_items() {
        let tools = test_tools();
        let output = tool_named(&tools, "radarr_list_movies")
            .output_schema
            .unwrap();
        assert_eq!(output["type"], "object");
        let records = &output["properties"]["records"];
        assert_eq!(records["type"], json!(["array", "null"]), "{records}");
        let reference = records["items"]["$ref"].as_str().unwrap();
        let summary = reference.rsplit('/').next().unwrap();
        let properties = &output["$defs"][summary]["properties"];
        assert!(properties.get("tmdbId").is_some(), "{output:?}");
        assert!(properties.get("images").is_none(), "{output:?}");
    }

    #[test]
    fn an_output_schema_allows_the_zero_radarr_sends_for_an_unset_id() {
        for tool in test_tools().advertised() {
            let output = serde_json::to_string(&tool.output_schema).unwrap();
            assert!(
                !output.contains(r#""minimum":1"#),
                "{}: {output}",
                tool.name
            );
        }
    }

    #[test]
    fn an_output_schema_allows_enum_values_the_client_does_not_know() {
        let tools = test_tools();
        for (tool, property) in [
            ("radarr_list_queue", "status"),
            ("radarr_list_queue", "protocol"),
            ("radarr_list_history", "eventType"),
        ] {
            let output = tool_named(&tools, tool).output_schema.unwrap();
            let reference = output["properties"]["records"]["items"]["$ref"]
                .as_str()
                .unwrap();
            let item = reference.rsplit('/').next().unwrap();
            let schema = &output["$defs"][item]["properties"][property];
            // The first alternative is the enum, the second `null`.
            assert_eq!(
                schema["anyOf"][0]["anyOf"][1],
                json!({"type": "string"}),
                "{tool} {property}: {schema}"
            );
        }
    }

    #[test]
    fn add_movie_takes_a_tmdb_id_and_no_search_term() {
        let tools = test_tools();
        assert_eq!(
            input_property_names(&tools, "radarr_add_movie"),
            [
                "minimum_availability",
                "monitored",
                "quality_profile_id",
                "root_folder_path",
                "search_for_movie",
                "tmdb_id"
            ]
        );
        let tool = tool_named(&tools, "radarr_add_movie");
        let required = tool.input_schema["required"].as_array().unwrap();
        assert!(required.contains(&json!("tmdb_id")), "{required:?}");
        assert!(!required.contains(&json!("minimum_availability")));
    }

    #[test]
    fn run_command_is_destructive_open_world_and_takes_name_and_body() {
        let tools = test_tools();
        let tool = tool_named(&tools, "radarr_run_command");
        let description = tool.description.as_deref().unwrap_or_default();
        assert!(
            description.starts_with("Queue any Radarr command by name"),
            "{description}"
        );
        assert!(description.contains("radarr_get_command"), "{description}");
        let annotations = tool.annotations.as_ref().expect("tool annotations");
        assert_eq!(annotations.title.as_deref(), Some("Run command"));
        assert_eq!(annotations.read_only_hint, Some(false));
        assert_eq!(annotations.destructive_hint, Some(true));
        assert_eq!(annotations.idempotent_hint, Some(false));
        assert_eq!(annotations.open_world_hint, Some(true));
        assert_eq!(
            input_property_names(&tools, "radarr_run_command"),
            ["body", "name"]
        );
        assert_eq!(tool.input_schema.get("required"), Some(&json!(["name"])));
    }

    #[test]
    fn string_params_documented_non_blank_advertise_min_length_one() {
        // `#[schemars(length(min = 1))]` on a string field advertises
        // `minLength: 1`. Every string param documented "Must not be blank."
        // must carry it, so dropping the attribute from any such field fails.
        let tools = test_tools();
        let mut checked = 0;
        for tool in tools.advertised() {
            let Some(properties) = tool
                .input_schema
                .get("properties")
                .and_then(Value::as_object)
            else {
                continue;
            };
            for (field, schema) in properties {
                let documented_non_blank = schema
                    .get("description")
                    .and_then(Value::as_str)
                    .is_some_and(|text| text.contains("Must not be blank."));
                if schema.get("type").and_then(Value::as_str) == Some("string")
                    && documented_non_blank
                {
                    checked += 1;
                    assert_eq!(
                        schema.get("minLength"),
                        Some(&json!(1)),
                        "{}.{field} is documented non-blank: {schema}",
                        tool.name
                    );
                }
            }
        }
        assert!(checked > 0, "no string param is documented non-blank");
    }

    #[test]
    fn vec_params_declared_non_empty_advertise_min_items_one() {
        // `#[schemars(length(min = 1))]` on a `Vec` field advertises
        // `minItems: 1`. Nothing else in the schema marks these fields, so
        // every tool whose arguments declare one is listed here.
        let tools = test_tools();
        for (tool_name, field) in [
            ("radarr_bulk_edit_movies", "ids"),
            ("radarr_bulk_delete_movies", "ids"),
            ("radarr_bulk_delete_movie_files", "ids"),
            ("radarr_bulk_edit_collections", "ids"),
            ("radarr_bulk_edit_custom_formats", "ids"),
            ("radarr_bulk_delete_custom_formats", "ids"),
            ("radarr_bulk_edit_providers", "ids"),
            ("radarr_bulk_delete_providers", "ids"),
            ("radarr_bulk_delete_exclusions", "ids"),
            ("radarr_remove_queue_items", "ids"),
            ("radarr_grab_queue_items", "ids"),
            ("radarr_search_movie", "movie_ids"),
            ("radarr_preview_movie_rename", "movie_ids"),
            ("radarr_commit_manual_import", "files"),
        ] {
            let tool = tool_named(&tools, tool_name);
            let schema = &tool.input_schema["properties"][field];
            assert_eq!(schema["type"], "array", "{tool_name}.{field}: {schema}");
            assert_eq!(
                schema.get("minItems"),
                Some(&json!(1)),
                "{tool_name}.{field} must not be empty: {schema}"
            );
        }
    }

    /// The registered tool called `name`.
    fn tool_named(tools: &AppTools, name: &str) -> rmcp::model::Tool {
        tools
            .catalog
            .entries
            .get(name)
            .map_or_else(|| panic!("missing tool {name}"), |entry| entry.tool.clone())
    }

    /// The sorted input property names of the tool called `name`, as
    /// advertised by the catalog.
    fn input_property_names(tools: &AppTools, name: &str) -> Vec<String> {
        let mut names: Vec<String> = tool_named(tools, name)
            .input_schema
            .get("properties")
            .and_then(Value::as_object)
            .map_or_default(|properties| properties.keys().cloned().collect());
        names.sort();
        names
    }

    /// Asserts that every `type: object` schema under `schema` is closed.
    fn assert_objects_closed(tool_name: &str, pointer: &str, schema: &Value) {
        match schema {
            Value::Object(map) => {
                if map.get("type").and_then(Value::as_str) == Some("object") {
                    assert_eq!(
                        map.get("additionalProperties"),
                        Some(&Value::Bool(false)),
                        "tool {tool_name} object at `{pointer}` must be closed"
                    );
                }
                for (key, child) in map {
                    assert_objects_closed(tool_name, &format!("{pointer}/{key}"), child);
                }
            }
            Value::Array(items) => {
                for (index, child) in items.iter().enumerate() {
                    assert_objects_closed(tool_name, &format!("{pointer}/{index}"), child);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }

    /// The provider and custom-format write tools: `(name, title,
    /// destructive, idempotent, open_world)`.
    const PROVIDER_WRITE_TOOLS: [(&str, &str, bool, bool, bool); 6] = [
        (
            "radarr_create_provider",
            "Create provider",
            false,
            false,
            true,
        ),
        (
            "radarr_update_provider",
            "Update provider",
            false,
            true,
            true,
        ),
        (
            "radarr_bulk_edit_custom_formats",
            "Bulk edit custom formats",
            false,
            true,
            false,
        ),
        (
            "radarr_bulk_delete_custom_formats",
            "Bulk delete custom formats",
            true,
            true,
            false,
        ),
        (
            "radarr_bulk_edit_providers",
            "Bulk edit providers",
            false,
            true,
            false,
        ),
        (
            "radarr_bulk_delete_providers",
            "Bulk delete providers",
            true,
            true,
            false,
        ),
    ];

    #[test]
    fn provider_write_tools_are_registered_with_their_annotations() {
        let tools = test_tools();
        for (name, title, destructive, idempotent, open_world) in PROVIDER_WRITE_TOOLS {
            let tool = tool_named(&tools, name);
            let annotations = tool.annotations.as_ref().expect("tool annotations");
            assert_eq!(annotations.title.as_deref(), Some(title), "{name}");
            assert_eq!(annotations.read_only_hint, Some(false), "{name}");
            assert_eq!(annotations.destructive_hint, Some(destructive), "{name}");
            assert_eq!(annotations.idempotent_hint, Some(idempotent), "{name}");
            assert_eq!(annotations.open_world_hint, Some(open_world), "{name}");
            let schema = Value::Object((*tool.input_schema).clone());
            assert_eq!(
                schema["additionalProperties"],
                Value::Bool(false),
                "{name} must reject unknown keys"
            );
            assert_objects_closed(name, "", &schema);
        }
    }

    #[test]
    fn reprocess_manual_import_is_read_only() {
        let tools = test_tools();
        let tool = tool_named(&tools, "radarr_reprocess_manual_import");
        let annotations = tool.annotations.as_ref().expect("tool annotations");
        assert_eq!(annotations.read_only_hint, Some(true));
        assert_eq!(annotations.destructive_hint, Some(false));
        assert_eq!(annotations.idempotent_hint, Some(true));
        assert_eq!(annotations.open_world_hint, Some(false));
    }

    #[test]
    fn commit_manual_import_is_destructive() {
        let tools = test_tools();
        let tool = tool_named(&tools, "radarr_commit_manual_import");
        let annotations = tool.annotations.as_ref().expect("tool annotations");
        assert_eq!(annotations.read_only_hint, Some(false));
        assert_eq!(annotations.destructive_hint, Some(true));
        assert_eq!(annotations.idempotent_hint, Some(false));
        assert_eq!(annotations.open_world_hint, Some(true));
    }

    #[test]
    fn movie_file_edit_tools_are_registered_with_their_annotations() {
        let tools = test_tools();
        for (name, title, destructive, properties) in [
            (
                "radarr_update_movie_file",
                "Update movie file",
                false,
                &["id", "resource"][..],
            ),
            (
                "radarr_bulk_edit_movie_files",
                "Bulk edit movie files",
                false,
                &["resource", "verbose"][..],
            ),
            (
                "radarr_bulk_delete_movie_files",
                "Bulk delete movie files",
                true,
                &["ids"][..],
            ),
        ] {
            let tool = tool_named(&tools, name);
            let annotations = tool.annotations.as_ref().expect("tool annotations");
            assert_eq!(annotations.title.as_deref(), Some(title), "{name}");
            assert_eq!(annotations.read_only_hint, Some(false), "{name}");
            assert_eq!(annotations.destructive_hint, Some(destructive), "{name}");
            assert_eq!(annotations.idempotent_hint, Some(true), "{name}");
            assert_eq!(annotations.open_world_hint, Some(false), "{name}");
            assert_eq!(
                input_property_names(&tools, name),
                properties,
                "{name} input properties"
            );
        }
    }

    /// Pins the advertised protocol version. The server names its version
    /// explicitly instead of following `ProtocolVersion::LATEST`, so an SDK
    /// bump cannot silently change it.
    #[test]
    fn advertises_current_protocol_version() {
        use rmcp::ServerHandler;
        use rmcp::model::ProtocolVersion;

        let tools = test_tools();
        assert_eq!(
            tools.get_info().protocol_version,
            ProtocolVersion::V_2026_07_28
        );
    }

    /// The server must identify itself, not the SDK. `Implementation::default()`
    /// and `from_build_env()` both expand `env!` inside rmcp, so they report
    /// `"rmcp"` at rmcp's own version.
    #[test]
    fn identifies_itself_rather_than_the_sdk() {
        use rmcp::ServerHandler;

        let tools = test_tools();
        let server_info = tools.get_info().server_info;

        assert_eq!(server_info.name, env!("CARGO_PKG_NAME"));
        assert_eq!(server_info.version, env!("CARGO_PKG_VERSION"));
        assert_ne!(
            server_info.name, "rmcp",
            "server_info must not report the SDK's identity"
        );
    }
}
