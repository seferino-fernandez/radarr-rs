//! `radarr-mcp completions`: generate a static shell completion script, and
//! answer `COMPLETE=<shell> radarr-mcp` dynamic completion requests.

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use clap::{Command, ValueEnum};
use clap_complete::env::Shells;
use clap_complete::{Shell, generate};
use clap_complete_nushell::Nushell;
use radarr_core::env::Env;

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

/// Writes a static shell completion script for `cmd` to `out`.
///
/// Static completion scripts need no config, so this can run before the server
/// loads any configuration.
pub(crate) fn run(shell: CompletionShell, mut cmd: Command, out: &mut dyn Write) {
    let name = cmd.get_name().to_string();
    match shell {
        CompletionShell::Bash => generate(Shell::Bash, &mut cmd, name, out),
        CompletionShell::Elvish => generate(Shell::Elvish, &mut cmd, name, out),
        CompletionShell::Fish => generate(Shell::Fish, &mut cmd, name, out),
        CompletionShell::PowerShell => generate(Shell::PowerShell, &mut cmd, name, out),
        CompletionShell::Zsh => generate(Shell::Zsh, &mut cmd, name, out),
        CompletionShell::Nushell => generate(Nushell, &mut cmd, name, out),
    }
}

/// Answers a dynamic completion request when `COMPLETE` names a shell:
/// without words after a `--` in `argv` it writes the shell's registration
/// script, otherwise the completions of those words. Returns whether a
/// request was answered.
///
/// This is `clap_complete`'s `CompleteEnv` protocol, reading `COMPLETE` from
/// `env` and writing to `out` instead of the process's own, so a request
/// can be answered without the process environment.
///
/// # Errors
///
/// Fails when `COMPLETE` names an unknown shell or `out` cannot be written.
pub(crate) fn dynamic(
    env: &impl Env,
    mut cmd: Command,
    argv: &[OsString],
    current_dir: Option<&Path>,
    out: &mut dyn Write,
) -> io::Result<bool> {
    let Some(shell) = env
        .get(COMPLETE)
        .filter(|shell| !shell.is_empty() && shell != "0")
    else {
        return Ok(false);
    };
    let shells = Shells::builtins();
    // `$SHELL` can name the shell by its path.
    let path = Path::new(&shell);
    let stem = path
        .file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let completer = shells.completer(&stem).ok_or_else(|| {
        let known: Vec<&str> = shells.names().collect();
        io::Error::other(format!(
            "unknown shell `{stem}`, expected one of {}",
            known.join(", ")
        ))
    })?;
    cmd.build();
    let (program, args) = argv
        .split_first()
        .map_or((OsString::new(), &[][..]), |(program, args)| {
            (program.clone(), args)
        });
    let words = args
        .iter()
        .position(|arg| arg == "--")
        .and_then(|dash| args.get(dash..))
        .and_then(<[OsString]>::split_first)
        .map_or(&[][..], |(_dash, words)| words);
    if words.is_empty() {
        let mut program = PathBuf::from(program);
        if let Some(current_dir) = current_dir
            && program.components().count() > 1
        {
            program = current_dir.join(program);
        }
        let bin = cmd.get_bin_name().unwrap_or_else(|| cmd.get_name());
        completer.write_registration(
            COMPLETE,
            cmd.get_name(),
            bin,
            &program.to_string_lossy(),
            out,
        )?;
    } else {
        completer.write_complete(&mut cmd, words.to_vec(), current_dir, out)?;
    }
    Ok(true)
}
