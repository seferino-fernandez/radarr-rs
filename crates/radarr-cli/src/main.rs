//! The `radarr` binary: a thin shell over [`radarr_cli::run`].

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    radarr_cli::run(
        std::env::args_os(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
        radarr_cli::Input::stdin(&mut io::stdin().lock()),
    )
}
