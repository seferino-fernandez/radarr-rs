//! Adapts [`AppTools`] to the MCP server protocol: every call passes the
//! pipeline in order (read-only gate, undeclared keys, decode, confirm), runs
//! its decoded call, then is finished (hints, budget).

use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
    Implementation, PaginatedRequestParams, ProtocolVersion, ServerCapabilities, Tool,
};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    model::{ListToolsResult, ServerConfig},
    service::RequestContext,
};

use super::confirm::{confirmation_channel, elicit_legacy};
use super::handler::AppTools;
use super::pipeline::Admission;

impl AppTools {
    /// The tools `tools/list` advertises in the configured mode.
    pub(super) fn advertised(&self) -> &[Tool] {
        if self.settings.read_only {
            &self.catalog.read_only_tools
        } else {
            &self.catalog.all_tools
        }
    }
}

impl ServerHandler for AppTools {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        // Named explicitly rather than inherited from `ProtocolVersion::LATEST`,
        // so an SDK bump cannot change the version this server advertises.
        info.protocol_version = ProtocolVersion::V_2026_07_28;
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
            .with_description(env!("CARGO_PKG_DESCRIPTION"));
        info.instructions = Some(include_str!("instructions.md").to_string());
        info
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, McpError>> + rmcp::service::MaybeSendFuture + '_
    {
        std::future::ready(Ok(ListToolsResult::with_all_items(
            self.advertised().to_vec(),
        )
        .with_ttl_ms(300_000)
        .with_cache_scope(CacheScope::Private)))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        tracing::info!(tool = %request.name, "call_tool");
        let Some(entry) = self.catalog.entries.get(request.name.as_ref()) else {
            return Err(McpError::invalid_params("tool not found", None));
        };
        Ok(
            match self.admit(entry, &request, confirmation_channel(&context)) {
                Admission::Run(call) => self.finish(&request.name, call.await).into(),
                Admission::ElicitThenRun(call, message) => {
                    match elicit_legacy(message, &context.peer).await {
                        Ok(()) => self.finish(&request.name, call.await).into(),
                        Err(refusal) => {
                            CallToolResult::error(vec![ContentBlock::text(refusal)]).into()
                        }
                    }
                }
                Admission::Respond(response) => response,
            },
        )
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        let advertised = self.advertised();
        advertised
            .binary_search_by(|tool| tool.name.as_ref().cmp(name))
            .ok()
            .and_then(|index| advertised.get(index))
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use rmcp::ServerHandler;

    use crate::tools::handler::AppTools;
    use crate::tools::test_support::{SETTINGS, tools, tools_with};

    /// The exact document `get_info` serves as the server instructions.
    const INSTRUCTIONS: &str = include_str!("instructions.md");

    fn test_tools() -> AppTools {
        tools()
    }

    #[test]
    fn read_only_mode_serves_exactly_the_tools_marked_read_only() {
        let all = tools();
        let read_only = tools_with(crate::tools::handler::Settings {
            read_only: true,
            ..SETTINGS
        });
        for tool in all.advertised() {
            let hinted = tool
                .annotations
                .as_ref()
                .and_then(|hints| hints.read_only_hint)
                == Some(true);
            assert_eq!(all.get_tool(&tool.name).as_ref(), Some(tool));
            assert_eq!(
                read_only.get_tool(&tool.name).is_some(),
                hinted,
                "{}",
                tool.name
            );
        }
        assert!(read_only.advertised().len() < all.advertised().len());
        assert!(all.get_tool("not_a_tool").is_none());
    }

    fn registered_tool_names() -> BTreeSet<String> {
        test_tools()
            .advertised()
            .iter()
            .map(|tool| tool.name.to_string())
            .collect()
    }

    /// Every token in `text` shaped like a tool name: each maximal run of
    /// `[a-z_]` characters that starts with `radarr_` and goes on.
    fn tool_names_in(text: &str) -> impl Iterator<Item = &str> {
        text.split(|c: char| !(c.is_ascii_lowercase() || c == '_'))
            .filter(|token| token.len() > "radarr_".len() && token.starts_with("radarr_"))
    }

    #[test]
    fn instructions_stay_under_two_kibibytes_and_name_no_tool() {
        assert!(
            INSTRUCTIONS.len() < 2048,
            "instructions.md is {} bytes",
            INSTRUCTIONS.len()
        );
        let named: Vec<&str> = tool_names_in(INSTRUCTIONS).collect();
        assert!(named.is_empty(), "instructions.md names tools: {named:?}");
        assert_eq!(
            tool_names_in("call radarr_get_command, not radarr_").collect::<Vec<_>>(),
            ["radarr_get_command"]
        );
    }

    #[test]
    fn the_served_instructions_are_the_document() {
        assert_eq!(
            test_tools().get_info().instructions.as_deref(),
            Some(INSTRUCTIONS)
        );
    }

    /// The crate README, whose `## Tools` section documents every tool.
    const README: &str = include_str!("../../README.md");

    /// The README's `## Tools` section: the body after its heading, up to
    /// the next `## ` heading.
    fn readme_tools_section() -> &'static str {
        let (_, rest) = README
            .split_once("\n## Tools\n")
            .expect("README has a `## Tools` section");
        rest.split_once("\n## ")
            .map_or(rest, |(section, _)| section)
    }

    /// Tool-column names and their rows, excluding prose and other cells.
    fn readme_tool_rows() -> impl Iterator<Item = (&'static str, &'static str)> {
        readme_tools_section().lines().filter_map(|line| {
            let line = line.trim();
            let first_cell = line.strip_prefix('|')?.split('|').next()?.trim();
            let name = first_cell.strip_prefix('`')?.strip_suffix('`')?;
            Some((name, line))
        })
    }

    fn readme_tool_names() -> BTreeSet<String> {
        readme_tool_rows()
            .map(|(name, _)| name.to_owned())
            .collect()
    }

    #[test]
    fn readme_tools_table_lists_every_registered_tool() {
        let mut counts = BTreeMap::new();
        let mut rows = 0;
        for (name, _) in readme_tool_rows() {
            *counts.entry(name).or_insert(0) += 1;
            rows += 1;
        }
        let registered = registered_tool_names();
        let wrong: Vec<_> = registered
            .iter()
            .filter_map(|name| {
                let count = counts.get(name.as_str()).copied().unwrap_or(0);
                (count != 1).then_some((name, count))
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "README.md `## Tools` must list each registered tool exactly once; row counts: {wrong:?}"
        );
        assert_eq!(
            rows,
            registered.len(),
            "README.md `## Tools` row count must equal the catalog tool count"
        );
    }

    #[test]
    fn readme_tools_table_names_only_registered_tools() {
        let registered = registered_tool_names();
        let unknown: Vec<String> = readme_tool_names()
            .into_iter()
            .filter(|name| !registered.contains(name))
            .collect();
        assert!(
            unknown.is_empty(),
            "README.md `## Tools` names tools that are not registered: {unknown:?}"
        );
    }

    #[test]
    fn readme_tools_table_flags_destructive_tools() {
        let destructive: BTreeMap<String, bool> = test_tools()
            .advertised()
            .iter()
            .map(|tool| {
                let hint = tool.annotations.as_ref().and_then(|a| a.destructive_hint);
                (tool.name.to_string(), hint == Some(true))
            })
            .collect();
        let mut rows = 0;
        let mut wrong = Vec::new();
        for (name, line) in readme_tool_rows() {
            let flag = line
                .trim_end()
                .trim_end_matches('|')
                .rsplit('|')
                .next()
                .unwrap_or_default()
                .trim();
            rows += 1;
            let expected = destructive.get(name).copied().unwrap_or(false);
            if (flag == "yes") != expected || !(flag.is_empty() || flag == "yes") {
                wrong.push(format!("{name}: `{flag}`"));
            }
        }
        assert!(rows > 0, "README.md `## Tools` has no table rows");
        assert!(
            wrong.is_empty(),
            "README.md `## Tools` Destructive cells disagree with destructive_hint: {wrong:?}"
        );
    }

    /// Every string `description` anywhere in a JSON schema: the root, each
    /// property, and nested objects and `$defs`.
    fn schema_descriptions(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    match (key.as_str(), child) {
                        ("description", serde_json::Value::String(text)) => {
                            out.push(text.clone());
                        }
                        _ => schema_descriptions(child, out),
                    }
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    schema_descriptions(item, out);
                }
            }
            serde_json::Value::Null
            | serde_json::Value::Bool(_)
            | serde_json::Value::Number(_)
            | serde_json::Value::String(_) => {}
        }
    }

    /// Every tool-like token in `text`: each maximal run of `[a-z0-9_]`
    /// characters that is `snake_case` and ends in `_get`, `_list`, `_schema`
    /// or `_search`.
    fn tool_like_tokens(text: &str) -> impl Iterator<Item = &str> {
        text.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
            .filter(|token| {
                ["_get", "_list", "_schema", "_search"]
                    .iter()
                    .any(|suffix| token.len() > suffix.len() && token.ends_with(suffix))
            })
    }

    /// Every string a JSON schema lists under `enum` or as a `const`.
    fn enum_values(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    match (key.as_str(), child) {
                        ("enum", serde_json::Value::Array(values)) => out.extend(
                            values
                                .iter()
                                .filter_map(serde_json::Value::as_str)
                                .map(str::to_owned),
                        ),
                        ("const", serde_json::Value::String(text)) => out.push(text.clone()),
                        _ => enum_values(child, out),
                    }
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    enum_values(item, out);
                }
            }
            serde_json::Value::Null
            | serde_json::Value::Bool(_)
            | serde_json::Value::Number(_)
            | serde_json::Value::String(_) => {}
        }
    }

    #[test]
    fn descriptions_name_only_registered_tools() {
        let registered = registered_tool_names();
        let mut unknown = Vec::new();
        for tool in test_tools().advertised() {
            let mut texts: Vec<String> = tool.description.iter().map(ToString::to_string).collect();
            let schema = serde_json::Value::Object(tool.input_schema.as_ref().clone());
            schema_descriptions(&schema, &mut texts);
            let mut values = Vec::new();
            enum_values(&schema, &mut values);
            let tokens = texts
                .iter()
                .flat_map(|text| tool_like_tokens(text).chain(tool_names_in(text)));
            // An argument value the schema enumerates, such as the config
            // section `import_list`, is not a tool name.
            let tokens = tokens.filter(|token| !values.iter().any(|value| value == token));
            for token in tokens.filter(|token| !registered.contains(*token)) {
                unknown.push(format!("{}: `{token}`", tool.name));
            }
        }
        assert!(
            unknown.is_empty(),
            "tool or parameter descriptions name tools that are not registered: {unknown:?}"
        );
    }
}
