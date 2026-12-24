//! `radarr completions`: generate a static shell completion script, and
//! answer `COMPLETE=<shell> radarr` dynamic completion requests.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use clap::{Command, ValueEnum};
use clap_complete::env::Shells;
use clap_complete::{Shell, generate};
use clap_complete_nushell::Nushell;
use radarr_core::env::Env;

use crate::error::{CliResult, IoError};
use crate::input::InvalidInput;

/// The variable that asks for dynamic completions.
const COMPLETE: &str = "COMPLETE";

/// Shells a static completion script can be generated for.
///
/// Extends `clap_complete`'s built-in [`Shell`] set with Nushell (via
/// `clap_complete_nushell`), which `clap_complete` does not ship.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum CompletionShell {
    Bash,
    Elvish,
    Fish,
    Nushell,
    #[value(name = "powershell")]
    PowerShell,
    Zsh,
}

/// A static shell completion script for `cmd`.
///
/// The script is generated into a buffer because `generate` panics on a write
/// error; the emitter's guarded writer then carries any failure to the caller.
pub(crate) fn run(shell: CompletionShell, mut cmd: Command) -> String {
    let name = cmd.get_name().to_string();
    let mut script = Vec::new();
    match shell {
        CompletionShell::Bash => generate(Shell::Bash, &mut cmd, name, &mut script),
        CompletionShell::Elvish => generate(Shell::Elvish, &mut cmd, name, &mut script),
        CompletionShell::Fish => generate(Shell::Fish, &mut cmd, name, &mut script),
        CompletionShell::PowerShell => generate(Shell::PowerShell, &mut cmd, name, &mut script),
        CompletionShell::Zsh => generate(Shell::Zsh, &mut cmd, name, &mut script),
        CompletionShell::Nushell => generate(Nushell, &mut cmd, name, &mut script),
    }
    String::from_utf8_lossy(&script).into_owned()
}

/// The shell asking for dynamic completions, named by `COMPLETE` in `env`.
pub(crate) fn requested(env: &dyn Env) -> Option<String> {
    env.get(COMPLETE)
        .filter(|shell| !shell.is_empty() && shell != "0")
}

/// The answer to a dynamic completion request from `shell`: without words
/// after a `--` in `argv` the shell's registration script, otherwise the
/// completions of those words.
///
/// This is `clap_complete`'s `CompleteEnv` protocol. `CompleteEnv` itself
/// writes to the process's stdout and reports a failed write without its
/// kind, so a closed pipe could not be told from a full disk.
pub(crate) fn dynamic(shell: &str, mut cmd: Command, argv: &[OsString]) -> CliResult<Vec<u8>> {
    let shells = Shells::builtins();
    // `$SHELL` can name the shell by its path.
    let path = Path::new(shell);
    let stem = path
        .file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let completer = shells.completer(&stem).ok_or_else(|| {
        let known: Vec<&str> = shells.names().collect();
        InvalidInput::message(format!(
            "unknown shell `{stem}`, expected one of {}",
            known.join(", ")
        ))
    })?;
    cmd.build();
    let current_dir = std::env::current_dir().ok();
    let mut words = argv
        .iter()
        .skip_while(|arg| *arg != "--")
        .skip(1)
        .peekable();
    let mut answer = Vec::new();
    if words.peek().is_none() {
        let mut program = argv.first().map_or_default(PathBuf::from);
        if let Some(current_dir) = &current_dir
            && program.components().count() > 1
        {
            program = current_dir.join(program);
        }
        let name = cmd.get_name();
        completer.write_registration(
            COMPLETE,
            name,
            cmd.get_bin_name().unwrap_or(name),
            &program.to_string_lossy(),
            &mut answer,
        )
    } else {
        let words = words.cloned().collect();
        completer.write_complete(&mut cmd, words, current_dir.as_deref(), &mut answer)
    }
    .map_err(|error| IoError::new("failed completing the command line", error))?;
    Ok(answer)
}
