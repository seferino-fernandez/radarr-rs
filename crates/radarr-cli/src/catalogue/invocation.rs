//! A parsed API command and its dispatch to the operation.

use std::future::Future;
use std::io::Read;
use std::pin::Pin;

use clap::{ArgMatches, FromArgMatches};
use radarr_catalog::cli::CliOperation;
use radarr_catalog::{CliFace, Failure, View, Visitor, visit};
use radarr_core::RadarrClient;

use super::tree::leaf;
use crate::confirm::Confirmation;
use crate::error::{CliError, CliResult};
use crate::input::InvalidInput;
use crate::output::{Formats, Outcome};

/// A parsed API command.
pub(crate) trait Invocation {
    /// The command's path below `radarr`, such as `settings naming get`.
    fn path(&self) -> String;

    /// The output formats the command's view can be written in, known before
    /// any request.
    fn formats(&self) -> Formats;

    /// Decodes the operation's parameters, reading any JSON body given as
    /// `-` from `stdin`.
    ///
    /// # Errors
    ///
    /// Returns a usage error when a body cannot be read or decoded.
    fn prepare(self: Box<Self>, stdin: &mut dyn Read) -> CliResult<Box<dyn Prepared>>;
}

/// An API command whose parameters are decoded, ready to run.
pub(crate) trait Prepared {
    /// What the command is about to do, when its policy is destructive.
    fn confirmation(&self) -> Option<Confirmation>;

    /// Runs the operation and builds its redacted outcome.
    fn run<'a>(
        self: Box<Self>,
        client: &'a RadarrClient,
    ) -> Pin<Box<dyn Future<Output = CliResult<Outcome>> + 'a>>;
}

struct Parsed<O: CliOperation> {
    args: O::Args,
    face: CliFace,
    /// The positional and `--ids` values, naming what a destructive command
    /// acts on when the operation does not say.
    targets: Vec<String>,
}

struct Ready<O: CliOperation> {
    params: O::Params,
    path: String,
    target: Option<String>,
}

/// The command path of `face`, without the shortcut.
fn path_of(face: &CliFace) -> String {
    match face.section {
        Some(section) => format!("{} {section} {}", face.group, face.name),
        None => format!("{} {}", face.group, face.name),
    }
}

/// The view's formats: JSON always, a table and CSV unless the view has
/// none, and no CSV for plain text.
pub(crate) const fn formats(view: View) -> Formats {
    match view {
        View::JsonOnly => Formats::JSON_ONLY,
        View::Text { .. } => Formats::NO_CSV,
        View::Columns { .. }
        | View::Nested { .. }
        | View::Fields { .. }
        | View::AllFields
        | View::Receipt => Formats::ALL,
    }
}

impl<O: CliOperation> Invocation for Parsed<O> {
    fn path(&self) -> String {
        path_of(&self.face)
    }

    fn formats(&self) -> Formats {
        formats(O::SPEC.view)
    }

    fn prepare(self: Box<Self>, stdin: &mut dyn Read) -> CliResult<Box<dyn Prepared>> {
        let params = O::params(&self.args, stdin).map_err(|failure| unusable_input(&failure))?;
        let target = O::target(&self.args)
            .or_else(|| (!self.targets.is_empty()).then(|| self.targets.join(", ")));
        Ok(Box::new(Ready::<O> {
            params,
            path: path_of(&self.face),
            target,
        }))
    }
}

/// A failure decoding parameters, which makes the input a usage error. A
/// body that does not decode is named by its position, never quoted.
fn unusable_input(failure: &Failure) -> CliError {
    let message = match failure {
        Failure::Core(error) => error.public_message().into_owned(),
        Failure::Serialize(error) => format!(
            "{failure} (line {}, column {})",
            error.line(),
            error.column()
        ),
    };
    CliError::Usage(InvalidInput::message(message))
}

impl<O: CliOperation> Prepared for Ready<O> {
    fn confirmation(&self) -> Option<Confirmation> {
        O::SPEC
            .policy
            .needs_confirmation()
            .then(|| Confirmation::new(&self.path, O::SPEC.title, self.target.as_deref()))
    }

    fn run<'a>(
        self: Box<Self>,
        client: &'a RadarrClient,
    ) -> Pin<Box<dyn Future<Output = CliResult<Outcome>> + 'a>> {
        Box::pin(async move {
            let data = O::handle(client, self.params)
                .await
                .map_err(|failure| match failure {
                    // The client refuses input before sending anything.
                    Failure::Core(error @ radarr_core::Error::InvalidInput { .. }) => {
                        unusable_input(&Failure::Core(error))
                    }
                    Failure::Core(error) => CliError::Runtime(error),
                    Failure::Serialize(error) => {
                        CliError::Runtime(radarr_core::Error::InvalidInput {
                            field: "output",
                            message: error.to_string(),
                        })
                    }
                })?;
            let failed_check = O::failed_check(data.as_value());
            let mut outcome = Outcome::view(data.erase(), O::SPEC.view);
            if let Some(note) = O::SPEC.cli.and_then(|face| face.note) {
                outcome = outcome.note(note.to_owned());
            }
            Ok(match failed_check {
                Some(message) => outcome.check_failed(message),
                None => outcome,
            })
        })
    }
}

/// The raw values of the leaf's positional arguments and of `--ids`.
fn targets<O: CliOperation>(face: &CliFace, matches: &ArgMatches) -> Vec<String> {
    let command = leaf::<O>(face.name, face);
    command
        .get_arguments()
        .filter(|arg| arg.is_positional() || arg.get_id() == "ids")
        .filter_map(|arg| matches.get_raw(arg.get_id().as_str()))
        .flatten()
        .map(|value| value.to_string_lossy().into_owned())
        .collect()
}

/// Parses the matched API command, given the top-level matches.
///
/// # Errors
///
/// Returns clap's error when no API command matched or its arguments do not
/// parse.
pub(crate) fn invocation(matches: &ArgMatches) -> Result<Box<dyn Invocation>, clap::Error> {
    struct Find<'a> {
        top: &'a str,
        group: &'a ArgMatches,
        found: Option<Result<Box<dyn Invocation>, clap::Error>>,
    }
    impl Find<'_> {
        /// The matches of the leaf `face` names, when it is the one matched.
        fn leaf(&self, face: &CliFace) -> Option<&ArgMatches> {
            if face.shortcut.is_some_and(|shortcut| shortcut == self.top) {
                return Some(self.group);
            }
            if face.group != self.top {
                return None;
            }
            let (name, matches) = self.group.subcommand()?;
            let (name, matches) = match face.section {
                Some(section) if section == name => matches.subcommand()?,
                Some(_) => return None,
                None => (name, matches),
            };
            (name == face.name).then_some(matches)
        }
    }
    impl Visitor for Find<'_> {
        fn cli<O: CliOperation>(&mut self) {
            if self.found.is_some() {
                return;
            }
            let Some(face) = O::SPEC.cli else {
                return;
            };
            let Some(matches) = self.leaf(&face) else {
                return;
            };
            let targets = targets::<O>(&face, matches);
            self.found = Some(O::Args::from_arg_matches(matches).map(|args| {
                Box::new(Parsed::<O> {
                    args,
                    face,
                    targets,
                }) as Box<dyn Invocation>
            }));
        }
    }
    let Some((top, group)) = matches.subcommand() else {
        return Err(clap::Error::new(clap::error::ErrorKind::MissingSubcommand));
    };
    let mut find = Find {
        top,
        group,
        found: None,
    };
    visit(&mut find);
    find.found
        .unwrap_or_else(|| Err(clap::Error::new(clap::error::ErrorKind::InvalidSubcommand)))
}
