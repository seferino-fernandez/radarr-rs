//! `radarr-mcp man`: generate man pages for the server and all subcommands.

use std::fs;
use std::io;
use std::path::Path;

use clap::Command;

/// Generates man pages for `cmd` and all subcommands into `out_dir`, creating
/// the directory if it does not exist.
///
/// Needs no config, so this can run before the server loads any configuration.
pub(crate) fn run(cmd: Command, out_dir: &Path) -> io::Result<()> {
    fs::create_dir_all(out_dir)?;
    clap_mangen::generate_to(cmd, out_dir)
}
