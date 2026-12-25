//! `radarr-mcp completions`: generate a static shell completion script, and
//! answer `COMPLETE=<shell> radarr-mcp` dynamic completion requests.

use std::ffi::OsString;
use std::io;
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

/// A static shell completion script for `cmd`.
///
/// Static completion scripts need no config, so this can run before the server
/// loads any configuration. The script is generated into a buffer because
/// `generate` panics on a write error.
pub(crate) fn run(shell: CompletionShell, mut cmd: Command) -> Vec<u8> {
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
    script
}

/// The answer to a dynamic completion request, made by naming a shell in
/// `COMPLETE`: without words after a `--` in `argv` the shell's registration
/// script, otherwise the completions of those words. `None` without a request.
///
/// This is `clap_complete`'s `CompleteEnv` protocol, reading `COMPLETE` from
/// `env` and returning the answer instead of writing it to the process's
/// stdout, so a request can be answered without the process environment.
///
/// # Errors
///
/// Fails when `COMPLETE` names an unknown shell or nothing can be completed.
pub(crate) fn dynamic(
    env: &impl Env,
    mut cmd: Command,
    argv: &[OsString],
    current_dir: Option<&Path>,
) -> io::Result<Option<Vec<u8>>> {
    let Some(shell) = env
        .get(COMPLETE)
        .filter(|shell| !shell.is_empty() && shell != "0")
    else {
        return Ok(None);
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
    let mut answer = Vec::new();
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
            &mut answer,
        )?;
    } else {
        completer.write_complete(&mut cmd, words.to_vec(), current_dir, &mut answer)?;
    }
    Ok(Some(answer))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::io::{self, Write};
    use std::process::ExitCode;

    use radarr_core::env::MapEnv;

    use crate::app::{Startup, start};

    /// An output whose every write fails with an error of this kind.
    struct Failing(io::ErrorKind);

    impl Write for Failing {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(self.0.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(self.0.into())
        }
    }

    /// The exit status and the error text of a static completion, a dynamic
    /// completion and a help request whose output fails with `kind`.
    fn failed_writes(kind: io::ErrorKind) -> [(ExitCode, String); 3] {
        [
            (&["radarr-mcp", "completions", "bash"][..], MapEnv::new()),
            (&["radarr-mcp"], MapEnv::new().with("COMPLETE", "bash")),
            (&["radarr-mcp", "--help"], MapEnv::new()),
        ]
        .map(|(args, env)| {
            let argv: Vec<OsString> = args.iter().map(OsString::from).collect();
            let mut err = Vec::new();
            let Startup::Exit(code) = start(&argv, &env, None, &mut Failing(kind), &mut err) else {
                panic!("{args:?} started a server");
            };
            (code, String::from_utf8(err).unwrap())
        })
    }

    #[test]
    fn a_closed_pipe_ends_the_output_quietly() {
        for ended in failed_writes(io::ErrorKind::BrokenPipe) {
            assert_eq!(ended, (ExitCode::SUCCESS, String::new()));
        }
    }

    #[test]
    fn output_that_cannot_be_written_is_reported_and_exits_1() {
        for (code, err) in failed_writes(io::ErrorKind::StorageFull) {
            assert_eq!(code, ExitCode::FAILURE);
            assert_eq!(
                err,
                "radarr-mcp: failed writing to stdout: no storage space\n"
            );
        }
    }
}
