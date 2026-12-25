//! The `radarr` command line: global options, the catalogue's commands and
//! the commands that need no server.

use std::path::PathBuf;

use clap::{ArgMatches, FromArgMatches, Parser, Subcommand};
use clap_verbosity_flag::Verbosity;

use crate::catalogue::{self, Invocation};
use crate::commands::completions;
use crate::output::OutputFormat;

/// Help heading of the options every command accepts.
const GLOBAL: &str = "Global options";

/// Help of `-v`. The flattened flags bring their own, which names no level.
const VERBOSE: &str = "Raise the log level from the default, error: -v for warn, -vv for info, -vvv for debug, -vvvv for trace";

#[derive(Parser)]
#[command(name = "radarr", about = "Radarr from the terminal", version)]
#[command(mut_arg("verbose", |arg| arg.help(VERBOSE).long_help(format!(
    "{VERBOSE}\n\n-v and -q override RADARR_LOG_LEVEL and `[log] level`; RUST_LOG overrides them all."
))))]
#[command(mut_arg("quiet", |arg| arg.help("Log nothing").long_help("Log nothing")))]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,

    /// Output format; piping does not change it.
    #[arg(short, long, global = true, default_value = "table", help_heading = GLOBAL)]
    pub(crate) output: OutputFormat,

    // The core loader reads the configuration variables and owns their
    // precedence, so the help names them in text: clap's `env` would read
    // them a second time, from the process rather than the injected
    // environment.
    #[arg(
        long,
        global = true,
        value_name = "PATH",
        help_heading = GLOBAL,
        help = "Path to config.toml [env: RADARR_CONFIG]"
    )]
    pub(crate) config: Option<PathBuf>,

    #[arg(
        long,
        global = true,
        value_name = "URL",
        help_heading = GLOBAL,
        help = "Radarr base URL [env: RADARR_BASE_URL]"
    )]
    pub(crate) base_url: Option<String>,

    #[arg(
        long,
        global = true,
        value_name = "KEY",
        help_heading = GLOBAL,
        help = "Radarr API key [env: RADARR_API_KEY]",
        long_help = "Radarr API key [env: RADARR_API_KEY]\n\nPrefer RADARR_API_KEY, RADARR_API_KEY_FILE or the config file: a key on the command line shows in process listings."
    )]
    pub(crate) api_key: Option<String>,

    /// Run destructive commands without asking.
    ///
    /// Without it, a destructive command asks `[y/N]` on stderr when stdin is
    /// a terminal, and refuses to run when it is not.
    #[arg(short, long, global = true, help_heading = GLOBAL)]
    pub(crate) yes: bool,

    #[command(flatten, next_help_heading = GLOBAL)]
    pub(crate) verbosity: Verbosity,
}

/// Every top-level command.
pub(crate) enum Command {
    /// A command from the operation catalogue.
    Operation(Box<dyn Invocation>),
    /// A command that needs no server.
    Local(Local),
}

#[derive(Subcommand)]
pub(crate) enum Local {
    /// Generate a shell completion script (bash, elvish, fish, nushell,
    /// powershell, zsh).
    Completions {
        /// Shell to generate the completion script for.
        shell: completions::CompletionShell,
    },
    /// Generate man pages for the CLI and every subcommand into `OUT_DIR`.
    Man {
        /// Directory to write the man pages into, created when missing.
        out_dir: PathBuf,
    },
}

impl FromArgMatches for Command {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        match matches.subcommand_name() {
            Some(name) if Local::has_subcommand(name) => {
                Ok(Self::Local(Local::from_arg_matches(matches)?))
            }
            _ => Ok(Self::Operation(catalogue::invocation(matches)?)),
        }
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

impl Subcommand for Command {
    fn augment_subcommands(command: clap::Command) -> clap::Command {
        Local::augment_subcommands(catalogue::augment(command))
    }

    fn augment_subcommands_for_update(command: clap::Command) -> clap::Command {
        Self::augment_subcommands(command)
    }

    fn has_subcommand(name: &str) -> bool {
        catalogue::has_command(name) || Local::has_subcommand(name)
    }
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, FromArgMatches, Subcommand};

    use super::{Cli, Command};

    #[test]
    fn help_names_the_level_of_each_verbosity_flag() {
        let levels = "-v for warn, -vv for info, -vvv for debug, -vvvv for trace";
        let short = Cli::command().render_help().to_string();
        let long = Cli::command().render_long_help().to_string();
        for help in [&short, &long] {
            assert!(help.contains(levels), "{help}");
            assert!(help.contains("Log nothing"), "{help}");
        }
        for text in ["RADARR_LOG_LEVEL", "RUST_LOG"] {
            assert!(long.contains(text), "{text}: {long}");
        }
    }

    #[test]
    fn groups_shortcuts_and_local_commands_are_subcommands() {
        for name in ["movies", "settings", "status", "completions", "man"] {
            assert!(Command::has_subcommand(name), "{name}");
        }
        for name in ["config", "system-status", "movie"] {
            assert!(!Command::has_subcommand(name), "{name}");
        }
    }

    #[test]
    fn the_update_tree_is_the_tree() {
        let names = |command: &clap::Command| -> Vec<String> {
            command
                .get_subcommands()
                .map(|sub| sub.get_name().to_owned())
                .collect()
        };
        let update = Command::augment_subcommands_for_update(clap::Command::new("radarr"));
        let tree = Command::augment_subcommands(clap::Command::new("radarr"));
        assert!(names(&update).contains(&"movies".to_owned()));
        assert_eq!(names(&update), names(&tree));
    }

    #[test]
    fn updating_from_matches_replaces_the_command() {
        let matches = Cli::command()
            .try_get_matches_from(["radarr", "completions", "zsh"])
            .unwrap();
        let mut command = Command::from_arg_matches(
            &Cli::command()
                .try_get_matches_from(["radarr", "status"])
                .unwrap(),
        )
        .unwrap();
        assert!(matches!(command, Command::Operation(_)));
        command.update_from_arg_matches(&matches).unwrap();
        assert!(matches!(command, Command::Local(_)));
    }
}
