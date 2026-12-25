//! Command results and the one emitter that writes them.

use std::io::{BufWriter, Write};

use radarr_catalog::View;
use serde_json::Value;

use super::{OutputFormat, StdoutError, TableWidth, print_raw, view};
use crate::error::{CliError, CliResult, IoError};

/// What a command produced, before anything is written.
enum Body {
    /// An API result and the view that shows it.
    View(Value, View),
    /// Text written as is in every format.
    Raw(String),
    /// Files written to disk; nothing goes to stdout.
    Written,
}

/// A command's complete result: its body, the notes written to stderr after
/// it, and the runtime error or failed check it reports, if any.
pub(crate) struct Outcome {
    body: Body,
    notes: Vec<String>,
    runtime_error: Option<String>,
    failed_check: Option<String>,
}

impl Outcome {
    const fn new(body: Body) -> Self {
        Self {
            body,
            notes: Vec::new(),
            runtime_error: None,
            failed_check: None,
        }
    }

    /// Adds a line written to stderr once stdout is flushed, so stdout keeps
    /// only the result.
    #[must_use]
    pub(crate) fn note(mut self, note: String) -> Self {
        self.notes.push(note);
        self
    }

    /// An API result, written as `view` shows it.
    pub(crate) const fn view(data: Value, view: View) -> Self {
        Self::new(Body::View(data, view))
    }

    /// Text written as is, with a final newline added when missing.
    pub(crate) const fn raw(text: String) -> Self {
        Self::new(Body::Raw(text))
    }

    /// Files already written to disk.
    pub(crate) const fn written() -> Self {
        Self::new(Body::Written)
    }

    /// Marks the result as a runtime error (a ping without an answer),
    /// reported with `message` after the output and exit status 1.
    #[must_use]
    pub(crate) fn failed(mut self, message: String) -> Self {
        self.runtime_error = Some(message);
        self
    }

    /// Marks the result as a failed check (a provider test, a health check),
    /// reported with `message` after the output and exit status 3.
    #[must_use]
    pub(crate) fn check_failed(mut self, message: String) -> Self {
        self.failed_check = Some(message);
        self
    }

    /// How the run ends once the output is written: a runtime error, a failed
    /// check, work Radarr only queued, or success.
    fn status(&self) -> CliResult<()> {
        if let Some(message) = &self.runtime_error {
            return Err(CliError::Failed(message.clone()));
        }
        if let Some(message) = &self.failed_check {
            return Err(CliError::CheckFailed(message.clone()));
        }
        match &self.body {
            Body::View(command, View::Queued { .. }) => {
                Err(CliError::Queued(queued_message(command)))
            }
            Body::View(..) | Body::Raw(_) | Body::Written => Ok(()),
        }
    }
}

/// What to tell the user about the `command` Radarr queued.
fn queued_message(command: &Value) -> String {
    let name = command.get("name").and_then(Value::as_str);
    let name = name.unwrap_or("the command");
    command.get("id").map_or_else(
        || format!("{name} is queued; follow it with `radarr commands list`"),
        |id| format!("{name} is queued as command {id}; follow it with `radarr commands get {id}`"),
    )
}

/// Bytes of output gathered before each write to stdout, eight times the
/// `BufWriter` default, so a large result takes fewer system calls.
const STDOUT_BUFFER_BYTES: usize = 65_536;

/// Writes `outcome` to `out` in `format` and flushes it, then writes its
/// notes to `err`. A runtime error, a failed check or a queued command is
/// returned as the error that sets the exit status, once everything is
/// written; a failed write wins over them, and a failed stdout write skips the
/// notes.
pub(crate) fn emit(
    outcome: &Outcome,
    format: OutputFormat,
    width: TableWidth,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> CliResult<()> {
    let status = outcome.status();
    let mut w = BufWriter::with_capacity(STDOUT_BUFFER_BYTES, out);
    let written = match &outcome.body {
        Body::View(data, shown) => view::write(&mut w, format, width, shown, data),
        Body::Raw(text) => print_raw(&mut w, text),
        Body::Written => Ok(()),
    }
    .and_then(|()| w.flush().map_err(StdoutError));
    // Dropping the buffer would retry a write that already failed.
    let (_out, _unwritten) = w.into_parts();
    written?;
    let paging_note = match &outcome.body {
        Body::View(data, _) => view::paging_note(data, format),
        Body::Raw(_) | Body::Written => None,
    };
    for note in paging_note.iter().chain(&outcome.notes) {
        writeln!(err, "{note}").map_err(|error| IoError::new("failed writing to stderr", error))?;
    }
    status
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::cell::RefCell;
    use std::io;
    use std::rc::Rc;

    use radarr_catalog::Column;
    use serde_json::json;

    use super::*;

    /// Emits `outcome` as a full-width table into buffers, returning the
    /// result, stdout and stderr.
    fn emitted(outcome: &Outcome, format: OutputFormat) -> (CliResult<()>, Vec<u8>, Vec<u8>) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let result = emit(outcome, format, TableWidth::Full, &mut out, &mut err);
        (result, out, err)
    }

    #[test]
    fn a_receipt_renders_in_the_requested_format() {
        let receipt = Outcome::view(
            json!({"operation": "delete", "tagIds": [9], "count": 1}),
            View::Receipt,
        );
        let (result, out, _) = emitted(&receipt, OutputFormat::Csv);
        result.unwrap();
        assert_eq!(out, b"Operation,Tag ID,Count\ndelete,9,1\n");
    }

    #[test]
    fn a_queued_command_is_written_then_reported_as_queued() {
        const QUEUED: View = View::Queued {
            columns: &[Column::new("name", "Name")],
        };
        for (command, written, reported) in [
            (
                json!({"id": 42, "name": "RssSync", "queued": "2026-01-02T03:04:05Z"}),
                "name\nRssSync\n",
                "RssSync is queued as command 42; follow it with `radarr commands get 42`",
            ),
            (
                json!({}),
                "name\n\n",
                "the command is queued; follow it with `radarr commands list`",
            ),
        ] {
            let (result, out, _) = emitted(&Outcome::view(command, QUEUED), OutputFormat::Csv);
            assert_eq!(String::from_utf8(out).unwrap(), written);
            let error = result.unwrap_err();
            assert_matches!(error, CliError::Queued(message) if message == reported);
        }
    }

    #[test]
    fn raw_text_ignores_the_format_and_ends_with_a_newline() {
        let (result, out, _) = emitted(&Outcome::raw("script".to_owned()), OutputFormat::Json);
        result.unwrap();
        assert_eq!(out, b"script\n");
    }

    #[test]
    fn written_files_print_nothing() {
        let (result, out, err) = emitted(&Outcome::written(), OutputFormat::Table);
        result.unwrap();
        assert_eq!(out, b"");
        assert_eq!(err, b"");
    }

    #[test]
    fn a_failed_check_is_written_then_reported() {
        let outcome = Outcome::raw("invalid".to_owned())
            .note("hint".to_owned())
            .check_failed("indexer test failed".to_owned());
        let (result, out, err) = emitted(&outcome, OutputFormat::Table);
        assert_eq!(out, b"invalid\n");
        assert_eq!(err, b"hint\n");
        let error = result.unwrap_err();
        assert_matches!(error, CliError::CheckFailed(message) if message == "indexer test failed");
    }

    type Events = Rc<RefCell<Vec<(&'static str, String)>>>;

    struct Recorder(&'static str, Events);

    impl Write for Recorder {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let text = String::from_utf8_lossy(bytes);
            let mut events = self.1.borrow_mut();
            match events.last_mut() {
                Some((stream, written)) if *stream == self.0 => written.push_str(&text),
                _ => events.push((self.0, text.into_owned())),
            }
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn notes_follow_the_whole_of_stdout() {
        let events = Events::default();
        let outcome = Outcome::raw("one\ntwo".to_owned())
            .note("first".to_owned())
            .note("second".to_owned());
        let mut out = Recorder("out", Rc::clone(&events));
        let mut err = Recorder("err", Rc::clone(&events));
        emit(
            &outcome,
            OutputFormat::Table,
            TableWidth::Full,
            &mut out,
            &mut err,
        )
        .unwrap();
        assert_eq!(
            *events.borrow(),
            [
                ("out", "one\ntwo\n".to_owned()),
                ("err", "first\nsecond\n".to_owned())
            ]
        );
    }

    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_failed_write_wins_over_the_status() {
        let outcome = Outcome::raw("text".to_owned()).check_failed("failed".to_owned());
        let error = emit(
            &outcome,
            OutputFormat::Table,
            TableWidth::Full,
            &mut Closed,
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(error.is_stdout_broken_pipe(), "{error:?}");
    }

    #[test]
    fn a_failed_stdout_write_skips_the_notes() {
        let mut err = Vec::new();
        let error = emit(
            &Outcome::raw("text".to_owned()).note("hint".to_owned()),
            OutputFormat::Table,
            TableWidth::Full,
            &mut Closed,
            &mut err,
        )
        .unwrap_err();
        assert!(error.is_stdout_broken_pipe());
        assert_eq!(err, b"");
    }

    fn paged_outcome() -> Outcome {
        Outcome::view(
            json!({"page": 2, "pageSize": 2, "totalRecords": 5, "records": [1]}),
            View::JsonOnly,
        )
        .note("hint".to_owned())
    }

    #[test]
    fn paging_note_precedes_static_notes() {
        let (result, _, err) = emitted(&paged_outcome(), OutputFormat::Json);
        result.unwrap();
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "Showing 3-3 of 5; pass --page or --page-size for more.\nhint\n"
        );
    }

    #[test]
    fn failed_stdout_skips_the_paging_note() {
        let mut err = Vec::new();
        let error = emit(
            &paged_outcome(),
            OutputFormat::Json,
            TableWidth::Full,
            &mut Closed,
            &mut err,
        )
        .unwrap_err();
        assert!(error.is_stdout_broken_pipe());
        assert_eq!(err, b"");
    }

    #[test]
    fn a_note_that_cannot_reach_stderr_is_an_error() {
        let error = emit(
            &Outcome::raw("text".to_owned()).note("hint".to_owned()),
            OutputFormat::Table,
            TableWidth::Full,
            &mut Vec::new(),
            &mut Closed,
        )
        .unwrap_err();
        assert_matches!(error, CliError::Io(_));
        assert!(!error.is_stdout_broken_pipe());
    }
}
