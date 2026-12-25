//! Handlers for unit tests, built without config files or the environment,
//! and an in-memory Radarr for them: canned responses keyed by method and
//! path, and request expectations checked when the server is dropped.

use std::cell::RefCell;
use std::sync::Arc;

use radarr_core::testing::{Canned, InMemory, RequestSpec};
use radarr_core::{Method, RadarrClient, SecretString};
use tracing::level_filters::LevelFilter;

use super::handler::{AppTools, Settings};
use crate::config::ConfirmDestructive;
use crate::logging::Logging;

/// The default settings with an unbounded budget.
pub(crate) const SETTINGS: Settings = Settings {
    max_response_bytes: usize::MAX,
    confirm_destructive: ConfirmDestructive::Auto,
    read_only: false,
};

/// A handler over every tool with `settings` and a Radarr that answers
/// nothing: every request gets a 404.
pub(crate) fn tools_with(settings: Settings) -> AppTools {
    Radarr::new().tools_with(settings)
}

/// A handler over the default settings and a Radarr that answers nothing.
pub(crate) fn tools() -> AppTools {
    tools_with(SETTINGS)
}

/// The API key of every test client.
pub(crate) const KEY: &str = "test-key";

/// An in-memory Radarr that also checks what the tools sent.
///
/// Each [`expect`](Self::expect) names a request the test requires; when the
/// server is dropped, every expectation must have been met by the number of
/// matching requests it names (at least one when it names none).
pub(crate) struct Radarr {
    memory: InMemory,
    expectations: RefCell<Vec<Required>>,
    unreachable: bool,
}

/// Builds one [`Required`] request on a [`Radarr`], started by
/// [`Radarr::expect`].
#[must_use = "an expectation does nothing until `reply` is called"]
pub(crate) struct Expectation<'a> {
    server: &'a Radarr,
    required: Required,
}

/// One required request: its method, encoded path, and optionally its query
/// pairs and how many times it is sent.
struct Required {
    method: Method,
    path: String,
    query: Vec<(String, String)>,
    times: Option<usize>,
}

impl Expectation<'_> {
    /// Requires the query pair `key=value`.
    pub(crate) fn query(mut self, key: &str, value: &str) -> Self {
        self.required.query.push((key.to_owned(), value.to_owned()));
        self
    }

    /// Requires exactly `times` matching requests.
    pub(crate) const fn times(mut self, times: usize) -> Self {
        self.required.times = Some(times);
        self
    }

    /// Queues `response` for the expected method and path and records the
    /// expectation.
    pub(crate) fn reply(self, response: Canned) {
        let Self { server, required } = self;
        server
            .memory
            .respond(required.method.clone(), &required.path, response);
        server.expectations.borrow_mut().push(required);
    }
}

impl Required {
    fn matches(&self, request: &RequestSpec) -> bool {
        *request.method() == self.method
            && request.path() == self.path
            && self.query.iter().all(|pair| request.query().contains(pair))
    }
}

impl Radarr {
    /// A Radarr with nothing queued.
    pub(crate) fn new() -> Self {
        Self {
            memory: InMemory::new(),
            expectations: RefCell::new(Vec::new()),
            unreachable: false,
        }
    }

    /// A Radarr that fails the test, when dropped, if any request reached it.
    pub(crate) fn expecting_no_requests() -> Self {
        let mut server = Self::new();
        server.unreachable = true;
        server
    }

    /// The tools with `settings` on a client whose requests this server
    /// answers.
    pub(crate) fn tools_with(&self, settings: Settings) -> AppTools {
        AppTools::with_settings(self.client(), settings)
    }

    /// A client whose requests this server answers.
    pub(crate) fn client(&self) -> RadarrClient {
        RadarrClient::builder()
            .api_key(SecretString::from(KEY))
            .transport(self.memory.clone())
            .build()
            .expect("the test key builds a client")
    }

    /// Starts an expectation for `method` on the encoded `path`.
    pub(crate) fn expect(&self, method: Method, path: &str) -> Expectation<'_> {
        Expectation {
            server: self,
            required: Required {
                method,
                path: path.to_owned(),
                query: Vec::new(),
                times: None,
            },
        }
    }

    /// Queues `response` for `method` and `route`, a route template or an
    /// encoded path, without requiring the request.
    pub(crate) fn respond(&self, method: Method, route: &str, response: Canned) {
        self.memory.respond(method, route, response);
    }

    /// Answers every request without a queued response with `response`.
    pub(crate) fn fallback(&self, response: Canned) {
        self.memory.fallback(response);
    }

    /// Every request received so far.
    pub(crate) fn requests(&self) -> Vec<RequestSpec> {
        self.memory.requests()
    }

    /// Asserts no request was received.
    pub(crate) fn assert_no_requests(&self) {
        let requests = self.requests();
        assert_eq!(requests, [], "unexpected requests");
    }

    /// Asserts every expectation was met.
    pub(crate) fn verify(&self) {
        if self.unreachable {
            self.assert_no_requests();
        }
        let requests = self.requests();
        for expectation in self.expectations.borrow().iter() {
            let count = requests
                .iter()
                .filter(|request| expectation.matches(request))
                .count();
            match expectation.times {
                Some(times) => assert_eq!(
                    count, times,
                    "{} {} expected {times} time(s), got {count}: {requests:#?}",
                    expectation.method, expectation.path
                ),
                None => assert!(
                    count > 0,
                    "{} {} was never sent as expected: {requests:#?}",
                    expectation.method,
                    expectation.path
                ),
            }
        }
    }
}

impl Drop for Radarr {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.verify();
        }
    }
}

/// The shared response fixture `name` (`<resource>/<case>`) from radarr-core's
/// integration tests.
pub(crate) fn fixture(name: &str) -> serde_json::Value {
    let path = format!(
        "{}/../radarr-core/tests/fixtures/v3/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("parse {path}: {error}"))
}

/// Runs `work` and returns its output with everything a server logging at
/// `trace` writes meanwhile.
pub(crate) async fn logged<T>(work: impl Future<Output = T>) -> (T, String) {
    let log = tempfile::NamedTempFile::new().unwrap();
    let logging = Logging::new(None, Some(LevelFilter::TRACE), None);
    let (subscriber, _invalid) = logging.subscriber(Arc::new(log.reopen().unwrap()));
    let guard = tracing::subscriber::set_default(subscriber);
    let output = work.await;
    drop(guard);
    let written = std::fs::read_to_string(log.path()).unwrap();
    (output, written)
}
