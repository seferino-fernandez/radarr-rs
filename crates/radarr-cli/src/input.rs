//! The CLI's input: standard input, and the usage error unusable input is.

use std::error::Error;
use std::fmt;
use std::io::{BufRead, IsTerminal};

/// Standard input as the CLI reads it: JSON bodies given as `-`, and the
/// answer to a destructive command's confirmation prompt.
pub struct Input<'a> {
    /// The stream itself.
    pub reader: &'a mut dyn BufRead,
    /// Whether a person can answer a prompt on it; without one, destructive
    /// commands refuse to run unless `--yes` is given.
    pub is_terminal: bool,
}

impl<'a> Input<'a> {
    /// Wraps a stream no one answers prompts on, such as a pipe or a file.
    pub fn new(reader: &'a mut dyn BufRead) -> Self {
        Self {
            reader,
            is_terminal: false,
        }
    }

    /// Wraps the process's standard input, marked as a terminal when it is one.
    pub fn stdin(stdin: &'a mut std::io::StdinLock<'static>) -> Self {
        let is_terminal = stdin.is_terminal();
        Self {
            reader: stdin,
            is_terminal,
        }
    }
}

/// Input the command cannot use: an unreadable or mistyped JSON body, or an
/// argument value the command rejects. It makes the failure a usage error.
#[derive(Debug)]
pub(crate) struct InvalidInput {
    message: String,
}

impl InvalidInput {
    /// A rejection that `message` explains on its own.
    pub(crate) fn message(message: String) -> Self {
        Self { message }
    }
}

impl fmt::Display for InvalidInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for InvalidInput {}
