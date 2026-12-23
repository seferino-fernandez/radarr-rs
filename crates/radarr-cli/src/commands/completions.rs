//! `radarr completions`: generate a static shell completion script.

use clap::{Command, ValueEnum};
use clap_complete::{Shell, generate};
use clap_complete_nushell::Nushell;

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
