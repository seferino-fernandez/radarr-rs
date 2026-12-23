//! The `radarr` binary: a thin shell over [`radarr_cli::run`].

use std::io;
use std::process::ExitCode;

use clap_complete::CompleteEnv;

fn main() -> ExitCode {
    // A completion request is answered and the process exits before any config is read.
    CompleteEnv::with_factory(radarr_cli::command).complete();
    radarr_cli::run(
        std::env::args_os(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
        radarr_cli::Input::stdin(&mut io::stdin().lock()),
    )
}
