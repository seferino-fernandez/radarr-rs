//! [`McpConnection`]: a JSON-RPC client talking to one [`AppTools`] served
//! in-process over an in-memory pipe, as an MCP client talks to the server
//! over stdio.

use std::time::Duration;

use radarr_core::RadarrClient;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf};

use super::handler::{AppTools, Settings};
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
    /// Serves tools with the default settings on `client` and initializes a
    /// client that cannot answer confirmation forms.
    pub(crate) async fn over(client: RadarrClient) -> Self {
        let tools = AppTools::with_settings(client, default_settings());
        Self::serve(tools, PROTOCOL, false).await
    }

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
        Self::serve(server.tools_with(settings), protocol, eliciting).await
    }

    /// Serves `tools` and initializes a client speaking `protocol`,
    /// advertising form elicitation when `eliciting`.
    async fn serve(tools: AppTools, protocol: &'static str, eliciting: bool) -> Self {
        let (client_end, server_end) = tokio::io::duplex(1 << 20);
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

    /// Sends one message.
    async fn send(&mut self, message: &Value) {
        self.send_all(std::slice::from_ref(message)).await;
    }

    /// Sends `messages` in one write, so the server reads them together.
    async fn send_all(&mut self, messages: &[Value]) {
        let mut lines = messages
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        lines.push('\n');
        self.writer
            .write_all(lines.as_bytes())
            .await
            .expect("the pipe accepts the message");
        self.writer.flush().await.expect("the pipe flushes");
    }

    /// Sends request `method` with `params` and returns the whole JSON-RPC
    /// response.
    pub(crate) async fn request(&mut self, method: &str, mut params: Value) -> Value {
        if method != "initialize" && self.protocol == PROTOCOL {
            params["_meta"] = self.metadata();
        }
        let id = self.next_id;
        self.next_id = id.wrapping_add(1);
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        self.response(id).await
    }

    /// The response to request `id`, the next one the server sends.
    pub(crate) async fn response(&mut self, id: u64) -> Value {
        loop {
            let response = self.next_message().await;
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
        let (id, call) = self.tool_call(name, arguments);
        self.send(&call).await;
        let mut elicitations = Vec::new();
        loop {
            let message = self.next_message().await;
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

    /// Calls tool `name` with `arguments` and cancels the call before the
    /// server starts it, by sending both messages at once.
    ///
    /// The server drops the response of a cancelled call, so this returns once
    /// the server has answered another request.
    pub(crate) async fn call_and_cancel(&mut self, name: &str, arguments: &Value) {
        let (id, call) = self.tool_call(name, arguments);
        self.send_all(&[call, cancelled(id)]).await;
        self.list().await;
    }

    /// Calls tool `name` with `arguments` and returns the call's id without
    /// waiting for its response.
    pub(crate) async fn begin(&mut self, name: &str, arguments: &Value) -> u64 {
        let (id, call) = self.tool_call(name, arguments);
        self.send(&call).await;
        id
    }

    /// Cancels call `id` and returns once the server has answered another
    /// request, so it has read the cancellation.
    pub(crate) async fn cancel(&mut self, id: u64) {
        self.send(&cancelled(id)).await;
        self.list().await;
    }

    /// Calls tool `name` with `arguments` on a legacy client, cancels the call
    /// while its confirmation form is open, then accepts the form.
    ///
    /// The server drops the response of a cancelled call, so this returns once
    /// the server has answered another request.
    pub(crate) async fn call_and_cancel_the_form(&mut self, name: &str, arguments: &Value) {
        let (id, call) = self.tool_call(name, arguments);
        self.send_all(&[call]).await;
        let form = self.next_message().await;
        assert_eq!(form["method"], "elicitation/create", "{form}");
        let accepted = json!({
            "jsonrpc": "2.0", "id": form["id"],
            "result": {"action": "accept", "content": {"confirm": true}}
        });
        self.send_all(&[cancelled(id), accepted]).await;
        self.list().await;
    }

    /// The id and the message of a new `tools/call` request.
    fn tool_call(&mut self, name: &str, arguments: &Value) -> (u64, Value) {
        let mut params = json!({"name": name, "arguments": arguments});
        if self.protocol == PROTOCOL {
            params["_meta"] = self.metadata();
        }
        let id = self.next_id;
        self.next_id = id.wrapping_add(1);
        let call = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params});
        (id, call)
    }

    /// The metadata of each request of a `2026-07-28` client.
    fn metadata(&self) -> Value {
        json!({
            "io.modelcontextprotocol/protocolVersion": self.protocol,
            "io.modelcontextprotocol/clientCapabilities": self.capabilities()
        })
    }

    /// The next message the server sends.
    async fn next_message(&mut self) -> Value {
        let line = tokio::time::timeout(Duration::from_secs(15), self.lines.next_line())
            .await
            .expect("a message before the timeout")
            .expect("the pipe reads")
            .expect("the server answers");
        serde_json::from_str(&line).expect("a JSON-RPC message")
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

/// The notification cancelling request `id`.
fn cancelled(id: u64) -> Value {
    json!({
        "jsonrpc": "2.0", "method": "notifications/cancelled",
        "params": {"requestId": id, "reason": "the user changed their mind"}
    })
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
