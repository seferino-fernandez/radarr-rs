//! The real `radarr-mcp` binary serving MCP over its stdin and stdout.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

/// A running `radarr-mcp`, killed when dropped so a failing test leaves no
/// process behind.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
}

/// The binary with a cleared environment holding only an API key and a base
/// URL, and the coverage profile path when a coverage run set one, so the
/// child's coverage is recorded too.
fn binary() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_radarr-mcp"));
    command
        .env_clear()
        .env("RADARR_API_KEY", "test-key")
        .env("RADARR_BASE_URL", "http://127.0.0.1:9");
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

impl Server {
    /// Starts the binary with piped stdin and stdout.
    #[expect(
        clippy::expect_used,
        reason = "the binary was built for this test and runs with piped stdio"
    )]
    fn start() -> Self {
        let mut child = binary()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("radarr-mcp starts");
        let stdin = child.stdin.take().expect("a piped stdin");
        let stdout = child.stdout.take().expect("a piped stdout");
        let (sender, lines) = channel();
        // A reader thread lets each read time out instead of hanging the test.
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            stdin: Some(stdin),
            lines,
        }
    }

    #[expect(
        clippy::expect_used,
        reason = "the server keeps stdin open until the test disconnects"
    )]
    fn send(&mut self, message: &Value) {
        let stdin = self.stdin.as_mut().expect("stdin is open");
        writeln!(stdin, "{message}").expect("the server reads stdin");
        stdin.flush().expect("stdin flushes");
    }

    /// Sends request `id` and returns its response.
    #[expect(
        clippy::expect_used,
        reason = "the server answers every request with one JSON-RPC line"
    )]
    fn request(&mut self, id: u64, method: &str, params: &Value) -> Value {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let line = self
                .lines
                .recv_timeout(Duration::from_secs(30))
                .expect("a response before the timeout");
            let message: Value = serde_json::from_str(&line).expect("a JSON-RPC message");
            if message.get("id") == Some(&json!(id)) {
                return message;
            }
        }
    }
}

impl Server {
    /// Disconnects as a client does, by closing stdin, and waits for the
    /// server to exit. Exiting on its own lets a coverage run record the
    /// child's profile, which a killed process never writes.
    #[expect(
        clippy::expect_used,
        reason = "the server process was started by this test"
    )]
    fn disconnect(mut self) -> ExitStatus {
        drop(self.stdin.take());
        self.child.wait().expect("the server exits")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // The process may already have exited; there is nothing else to clean up.
        let _already_exited = self.child.kill();
        let _status = self.child.wait();
    }
}

#[test]
fn the_binary_initializes_and_lists_its_tools_over_stdio() {
    let mut server = Server::start();
    let initialized = server.request(
        1,
        "initialize",
        &json!({
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "stdio-smoke-test", "version": "1.0"}
        }),
    );
    assert_eq!(
        initialized["result"]["serverInfo"]["name"], "radarr-mcp",
        "{initialized}"
    );
    server.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));

    let listed = server.request(2, "tools/list", &json!({}));

    let tools = listed["result"]["tools"].as_array().expect("a tools array");
    assert!(
        tools
            .iter()
            .any(|tool| tool["name"] == "radarr_list_movies"),
        "{listed}"
    );
    assert!(server.disconnect().success());
}

#[test]
fn logs_written_to_a_pipe_carry_no_colour() {
    let ended = binary()
        .stdin(Stdio::null())
        .output()
        .expect("radarr-mcp runs");

    let log = String::from_utf8_lossy(&ended.stderr);
    assert!(log.contains("radarr-mcp starting"), "{log}");
    assert!(!log.contains('\u{1b}'), "{log}");
}
