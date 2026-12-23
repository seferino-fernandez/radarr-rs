//! `radarr man`: generate man pages for the CLI and all subcommands.

use std::fs;
use std::path::Path;

use clap::Command;

use crate::error::IoError;

/// Generates man pages for `cmd` and all subcommands into `out_dir`, creating
/// the directory if it does not exist.
///
/// Needs no config or API client, so this can run before any client is built.
pub(crate) fn run(cmd: Command, out_dir: &Path) -> Result<(), IoError> {
    fs::create_dir_all(out_dir)
        .map_err(|error| IoError::new("failed creating the man page directory", error))?;
    clap_mangen::generate_to(cmd, out_dir)
        .map_err(|error| IoError::new("failed writing man pages", error))
}
