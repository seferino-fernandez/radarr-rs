//! [`McpConnection`]: a JSON-RPC client talking to one [`AppTools`] served
//! in-process over an in-memory pipe, as an MCP client talks to the server
//! over stdio.

use std::time::Duration;

use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf};

use super::handler::Settings;
use super::test_support::Radarr;
use crate::config::McpConfig;

/// The protocol revision every request names in its metadata.
const PROTOCOL: &str = "2026-07-28";

/// One initialized MCP session with a served [`AppTools`](super::AppTools).
pub(crate) struct McpConnection {
    writer: WriteHalf<DuplexStream>,
    lines: tokio::io::Lines<BufReader<ReadHalf<DuplexStream>>>,
    protocol: &'static str,
    eliciting: bool,
    next_id: u64,
}

/// The settings of a server started from the default configuration.
pub(crate) fn default_settings() -> Settings {
    Settings::from(&McpConfig::default())
}

impl McpConnection {
    /// Serves tools with the default settings on `server` and initializes a
    /// client that cannot answer confirmation forms.
    pub(crate) async fn open(server: &Radarr) -> Self {
        Self::start(server, default_settings(), false).await
    }

    /// Serves tools with `settings` on `server` and initializes a `2026-07-28`
    /// client, one that can answer confirmation forms when `eliciting`.
    pub(crate) async fn start(server: &Radarr, settings: Settings, eliciting: bool) -> Self {
        Self::start_with_protocol(server, settings, PROTOCOL, eliciting).await
    }

    /// Serves tools with `settings` on `server` and initializes a client
    /// speaking `protocol`, advertising form elicitation when `eliciting`.
    pub(crate) async fn start_with_protocol(
        server: &Radarr,
        settings: Settings,
        protocol: &'static str,
        eliciting: bool,
    ) -> Self {
        let (client_end, server_end) = tokio::io::duplex(1 << 20);
        let tools = server.tools_with(settings);
        tokio::spawn(async move {
            let service = tools
                .serve(tokio::io::split(server_end))
                .await
                .expect("the server initializes");
            let _closed = service.waiting().await;
        });
        let (reader, writer) = tokio::io::split(client_end);
        let mut connection = Self {
            writer,
            lines: BufReader::new(reader).lines(),
            protocol,
            eliciting,
            next_id: 1,
        };
        let initialized = connection
            .request(
                "initialize",
                json!({
                    "protocolVersion": protocol,
                    "capabilities": connection.capabilities(),
                    "clientInfo": {"name": "in-process-test", "version": "1.0"}
                }),
            )
            .await;
        // rmcp negotiates initialize at the latest handshake revision for
        // 2026-07-28 clients (whose revision travels in request metadata), and
        // echoes earlier negotiated revisions directly.
        let expected_negotiated = if protocol == PROTOCOL {
            "2025-11-25"
        } else {
            protocol
        };
        assert_eq!(
            initialized["result"]["protocolVersion"],
            expected_negotiated
        );
        connection
            .send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        connection
    }

    fn capabilities(&self) -> Value {
        if self.eliciting {
            json!({"elicitation": {"form": {}}})
        } else {
            json!({})
        }
    }

    async fn send(&mut self, message: &Value) {
        let line = format!("{message}\n");
        self.writer
            .write_all(line.as_bytes())
            .await
            .expect("the pipe accepts the message");
        self.writer.flush().await.expect("the pipe flushes");
    }

    /// Sends request `method` with `params` and returns the whole JSON-RPC
    /// response.
    pub(crate) async fn request(&mut self, method: &str, mut params: Value) -> Value {
        if method != "initialize" && self.protocol == PROTOCOL {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": self.protocol,
                "io.modelcontextprotocol/clientCapabilities": self.capabilities()
            });
        }
        let id = self.next_id;
        self.next_id = id.wrapping_add(1);
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        loop {
            let line = tokio::time::timeout(Duration::from_secs(15), self.lines.next_line())
                .await
                .expect("a response before the timeout")
                .expect("the pipe reads")
                .expect("the server answers");
            let response: Value = serde_json::from_str(&line).expect("a JSON-RPC message");
            if response.get("id") == Some(&json!(id)) {
                return response;
            }
            assert!(
                response.get("id").is_none(),
                "unexpected server request: {response}"
            );
        }
    }

    /// Calls tool `name` with `arguments`, answering any server-initiated
    /// `elicitation/create` requests using `reply` (which returns the JSON-RPC
    /// response body minus `"jsonrpc"` and `"id"`, e.g. `{"result": ...}` or
    /// `{"error": ...}`). Returns the tool response and all received
    /// elicitation requests.
    pub(crate) async fn call_handling_elicitations(
        &mut self,
        name: &str,
        arguments: &Value,
        mut reply: impl FnMut(&Value) -> Value,
    ) -> (Value, Vec<Value>) {
        let mut params = json!({"name": name, "arguments": arguments});
        if self.protocol == PROTOCOL {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": self.protocol,
                "io.modelcontextprotocol/clientCapabilities": self.capabilities()
            });
        }
        let id = self.next_id;
        self.next_id = id.wrapping_add(1);
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params}))
            .await;
        let mut elicitations = Vec::new();
        loop {
            let line = tokio::time::timeout(Duration::from_secs(15), self.lines.next_line())
                .await
                .expect("a response before the timeout")
                .expect("the pipe reads")
                .expect("the server answers");
            let message: Value = serde_json::from_str(&line).expect("a JSON-RPC message");
            if message.get("id") == Some(&json!(id)) {
                return (message, elicitations);
            }
            if message.get("method").and_then(Value::as_str) == Some("elicitation/create") {
                let req_id = message.get("id").expect("elicitation request id").clone();
                let mut answer = reply(&message);
                let object = answer.as_object_mut().expect("JSON-RPC reply object");
                object.insert("jsonrpc".to_owned(), json!("2.0"));
                object.insert("id".to_owned(), req_id);
                elicitations.push(message);
                self.send(&answer).await;
                continue;
            }
            assert!(
                message.get("id").is_none(),
                "unexpected server request: {message}"
            );
        }
    }

    /// The tools `tools/list` advertises.
    pub(crate) async fn list(&mut self) -> Vec<Value> {
        let response = self.request("tools/list", json!({})).await;
        response["result"]["tools"]
            .as_array()
            .expect("a tools array")
            .clone()
    }

    /// Calls tool `name` with `arguments` and returns the whole JSON-RPC
    /// response.
    pub(crate) async fn call(&mut self, name: &str, arguments: &Value) -> Value {
        self.request("tools/call", json!({"name": name, "arguments": arguments}))
            .await
    }

    /// Calls tool `name` with `arguments`, answering its confirmation form,
    /// when it asks for one, with `answer` (an elicitation result such as
    /// `{"action": "accept", "content": {"confirm": true}}`).
    pub(crate) async fn call_answering(
        &mut self,
        name: &str,
        arguments: &Value,
        answer: &Value,
    ) -> Value {
        let first = self.call(name, arguments).await;
        let Some(state) = first["result"]["requestState"].as_str() else {
            return first;
        };
        let state = state.to_owned();
        self.request(
            "tools/call",
            json!({
                "name": name, "arguments": arguments,
                "requestState": state, "inputResponses": {"confirm": answer}
            }),
        )
        .await
    }
}

/// The text of the first content block of a `tools/call` response.
pub(crate) fn text(response: &Value) -> &str {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
}

/// Whether a `tools/call` response is a tool error.
pub(crate) fn is_error(response: &Value) -> bool {
    response["result"]["isError"] == true
}

/// Whether a `tools/call` response asks the client to confirm first.
pub(crate) fn asks_to_confirm(response: &Value) -> bool {
    response["result"].get("inputRequests").is_some()
}
