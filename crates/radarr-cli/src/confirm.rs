//! The gate a destructive command passes before it sends anything.
//!
//! The catalogue policy decides which commands are destructive. `--yes`
//! skips the gate. Otherwise a terminal on stdin is asked on stderr, and
//! without one the command refuses, so a script never destroys anything it
//! did not opt into.

use std::io::{self, BufRead, Write};

use crate::error::{CliError, CliResult, IoError};
use crate::input::{Input, InvalidInput};

/// What a destructive command is about to do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Confirmation {
    /// The command path, such as `movies delete`.
    command: String,
    /// The question, such as `Delete movie 5 and its files?`.
    question: String,
}

impl Confirmation {
    /// Describes running the operation titled `title` on `target` through
    /// the command at `path`.
    pub(crate) fn new(path: &str, title: &str, target: Option<&str>) -> Self {
        let question = match target {
            Some(target) => format!("{title} {target}?"),
            None => format!("{title}?"),
        };
        Self {
            command: path.to_owned(),
            question,
        }
    }
}

/// Lets the command run when `yes` is set or the person at the terminal
/// answers `y` or `yes`.
///
/// # Errors
///
/// Returns a usage error (exit 2) when stdin is not a terminal, and
/// [`CliError::Aborted`] (exit 1) for any other answer.
pub(crate) fn confirm(
    confirmation: &Confirmation,
    yes: bool,
    input: &mut Input<'_>,
    prompt: &mut dyn Write,
) -> CliResult<()> {
    if yes {
        return Ok(());
    }
    if !input.is_terminal {
        return Err(CliError::Usage(InvalidInput::message(format!(
            "`{}` is destructive and stdin is not a terminal to confirm it; pass --yes to run it",
            confirmation.command
        ))));
    }
    write!(prompt, "{} [y/N] ", confirmation.question)
        .and_then(|()| prompt.flush())
        .map_err(|error| IoError::new("failed writing the confirmation prompt", error))?;
    if accepted(input.reader)
        .map_err(|error| IoError::new("failed reading the confirmation answer", error))?
    {
        Ok(())
    } else {
        Err(CliError::Aborted)
    }
}

fn accepted(reader: &mut dyn BufRead) -> io::Result<bool> {
    let mut answer = String::new();
    reader.read_line(&mut answer)?;
    let answer = answer.trim();
    Ok(answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes"))
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;

    use super::*;

    fn ask(yes: bool, answer: &str, is_terminal: bool) -> (CliResult<()>, String) {
        let confirmation = Confirmation::new("movies delete", "Delete movie", Some("5"));
        let mut reader = answer.as_bytes();
        let mut input = Input {
            reader: &mut reader,
            is_terminal,
        };
        let mut prompt = Vec::new();
        let result = confirm(&confirmation, yes, &mut input, &mut prompt);
        (result, String::from_utf8(prompt).unwrap())
    }

    #[test]
    fn yes_skips_the_prompt() {
        let (result, prompt) = ask(true, "", false);
        result.unwrap();
        assert_eq!(prompt, "");
    }

    #[test]
    fn without_a_terminal_the_command_refuses_with_a_usage_error() {
        let (result, prompt) = ask(false, "y\n", false);
        let error = result.unwrap_err();
        assert_eq!(error.exit_code(), ExitCode::from(2));
        let text = crate::error::error_text(&error);
        assert!(text.contains("pass --yes"), "{text}");
        assert_eq!(prompt, "");
    }

    #[test]
    fn y_or_yes_in_any_case_runs_the_command() {
        for answer in ["y\n", "Y\n", "yes\n", "YES\n", " yes \n"] {
            let (result, prompt) = ask(false, answer, true);
            result.unwrap();
            assert_eq!(prompt, "Delete movie 5? [y/N] ");
        }
    }

    #[test]
    fn any_other_answer_aborts() {
        for answer in ["n\n", "\n", "nope\n", ""] {
            let (result, _prompt) = ask(false, answer, true);
            let error = result.unwrap_err();
            assert!(matches!(error, CliError::Aborted), "{answer:?}");
            assert_eq!(error.exit_code(), ExitCode::FAILURE);
        }
    }

    #[test]
    fn a_question_without_a_target_is_the_title() {
        let confirmation = Confirmation::new("system restart", "Restart Radarr", None);
        assert_eq!(confirmation.question, "Restart Radarr?");
        assert_eq!(confirmation.command, "system restart");
    }
}
