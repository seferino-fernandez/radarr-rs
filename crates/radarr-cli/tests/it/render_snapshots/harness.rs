//! One render case: a leaf command, its arguments and stdin, and the replies
//! the in-memory Radarr gives it, run in every output format and snapshotted.
//!
//! The run reads no environment at all, so no `RADARR_*` setting, time zone
//! or colour preference of the developer can reach a capture.

use radarr_core::Method;
use radarr_core::testing::Canned;
use serde_json::{Value, json};

use crate::common::Radarr;

/// A check that runs on the server after the three captures.
type Check = Box<dyn Fn(&Radarr)>;

/// One captured run of a leaf command.
pub(crate) struct Case {
    leaf: String,
    variant: String,
    args: Vec<String>,
    stdin: String,
    replies: Vec<(Method, String, Canned)>,
    check: Option<Check>,
}

impl Case {
    /// The `variant` capture of the leaf at `leaf`, such as `movies list`.
    pub(crate) fn new(leaf: &str, variant: &str) -> Self {
        Self {
            leaf: leaf.to_owned(),
            variant: variant.to_owned(),
            args: Vec::new(),
            stdin: String::new(),
            replies: Vec::new(),
            check: None,
        }
    }

    /// The leaf path below `radarr`.
    pub(crate) fn leaf(&self) -> &str {
        &self.leaf
    }

    /// Passes `args` after the leaf path.
    pub(crate) fn args(mut self, args: &[&str]) -> Self {
        self.args.extend(args.iter().map(|arg| (*arg).to_owned()));
        self
    }

    /// Feeds `body` on stdin, for `--file -`.
    pub(crate) fn stdin(mut self, body: &Value) -> Self {
        self.stdin = body.to_string();
        self
    }

    /// Answers `method route` with `body` as JSON.
    #[track_caller]
    pub(crate) fn json(self, method: Method, route: &str, body: &Value) -> Self {
        self.reply(method, route, Canned::json(body))
    }

    /// Answers `method route` with a 200 and no body.
    pub(crate) fn ok(self, method: Method, route: &str) -> Self {
        self.reply(method, route, Canned::ok())
    }

    /// Answers `method route` with `response`.
    pub(crate) fn reply(mut self, method: Method, route: &str, response: Canned) -> Self {
        self.replies.push((method, route.to_owned(), response));
        self
    }

    /// Runs `check` on the server once every format was captured.
    pub(crate) fn check(mut self, check: impl Fn(&Radarr) + 'static) -> Self {
        self.check = Some(Box::new(check));
        self
    }

    /// The snapshot name before its format: the leaf path and the variant.
    fn name(&self) -> String {
        format!("{}_{}", self.leaf, self.variant).replace([' ', '-'], "_")
    }
}

/// A `GET` leaf answered with `body`.
pub(crate) fn get(leaf: &str, args: &[&str], route: &str, body: &Value) -> Case {
    Case::new(leaf, "populated")
        .args(args)
        .json(Method::GET, route, body)
}

/// The populated and empty captures of a list leaf: `items` and `[]` as the
/// body, or as the records of a page when `paged` is set.
pub(crate) fn list(
    leaf: &str,
    args: &[&str],
    route: &str,
    items: &Value,
    paged: bool,
) -> Vec<Case> {
    [("populated", items.clone()), ("empty", json!([]))]
        .into_iter()
        .map(|(state, records)| {
            let body = if paged { page(&records) } else { records };
            Case::new(leaf, state)
                .args(args)
                .json(Method::GET, route, &body)
        })
        .collect()
}

/// `cases` named as the `prefix` variant of their leaf, such as
/// `movie_populated` for a list filtered by movie.
pub(crate) fn variant(prefix: &str, cases: Vec<Case>) -> Vec<Case> {
    cases
        .into_iter()
        .map(|mut case| {
            case.variant = format!("{prefix}_{}", case.variant);
            case
        })
        .collect()
}

/// The first page of `records`, wrapped as a paging resource.
pub(crate) fn page(records: &Value) -> Value {
    let total = records.as_array().map_or(0, Vec::len);
    json!({"page": 1, "pageSize": 20, "totalRecords": total, "records": records})
}

/// Captures every case in table, csv and json.
pub(crate) fn render(cases: Vec<Case>) {
    for case in cases {
        let name = case.name();
        let server = Radarr::new();
        for (method, route, response) in case.replies {
            server.respond(method, &route, response);
        }
        for format in ["table", "csv", "json"] {
            let argv: Vec<&str> = ["--output", format, "-y"]
                .into_iter()
                .chain(case.leaf.split(' '))
                .chain(case.args.iter().map(String::as_str))
                .collect();
            let run = server.run_with_stdin(argv, &case.stdin);
            let stdout = &run.out;
            // Insta normalizes CRLF and trims trailing whitespace. Reject CR and
            // append an end marker so changes to final newlines/spaces also fail.
            assert!(!stdout.contains('\r'), "unexpected carriage return: {name}");
            // A run that does not exit 0 pins its status and stderr as well.
            let shown = match run.status() {
                0 => format!("{stdout}␄"),
                code => format!("{stdout}␄\nexit {code}\n{}␄", run.err),
            };
            let mut settings = insta::Settings::clone_current();
            settings.set_prepend_module_to_snapshot(false);
            settings.set_snapshot_path("snapshots");
            settings.bind(|| insta::assert_snapshot!(format!("{name}_{format}"), shown));
        }
        if let Some(check) = case.check {
            check(&server);
        }
    }
}
