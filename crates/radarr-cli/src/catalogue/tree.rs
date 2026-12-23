//! The API part of the clap command tree.

use clap::{Args, Command};
use radarr_catalog::cli::CliOperation;
use radarr_catalog::{CliFace, GROUPS, Operation, Visitor, visit};

use super::examples::examples;

/// Builds the leaf command `name` from an operation's help and arguments.
pub(super) fn leaf<O: CliOperation>(name: &'static str, face: &CliFace) -> Command {
    let mut command = O::Args::augment_args(Command::new(name))
        .about(O::SPEC.about.get().into_owned())
        .long_about(O::SPEC.long_about);
    if let Some(text) = examples(face) {
        command = command.after_long_help(text);
    }
    if let Some(order) = face.display_order {
        command = command.display_order(order);
    }
    command
}

/// One group's commands: leaves, or sections holding leaves.
#[derive(Default)]
struct Group {
    leaves: Vec<Command>,
    sections: Vec<(&'static str, Vec<Command>)>,
}

impl Group {
    fn add(&mut self, face: &CliFace, command: Command) {
        let Some(section) = face.section else {
            self.leaves.push(command);
            return;
        };
        match self.sections.iter_mut().find(|(name, _)| *name == section) {
            Some((_, leaves)) => leaves.push(command),
            None => self.sections.push((section, vec![command])),
        }
    }

    fn into_commands(self) -> impl Iterator<Item = Command> {
        let sections = self.sections.into_iter().map(|(name, leaves)| {
            Command::new(name)
                .about(format!(
                    "Read and replace the {} settings",
                    name.replace('-', " ")
                ))
                .subcommand_required(true)
                .arg_required_else_help(true)
                .subcommands(leaves)
        });
        self.leaves.into_iter().chain(sections)
    }
}

/// Adds the shortcut commands and the command groups, in catalogue order.
pub(crate) fn augment(command: Command) -> Command {
    struct Tree {
        shortcuts: Vec<Command>,
        groups: Vec<Group>,
    }
    impl Visitor for Tree {
        fn cli<O: CliOperation>(&mut self) {
            let Some(face) = O::SPEC.cli else {
                return;
            };
            if let Some(shortcut) = face.shortcut {
                let about = format!(
                    "{} (shortcut for `{} {}`)",
                    O::SPEC.about.get(),
                    face.group,
                    face.name
                );
                self.shortcuts.push(leaf::<O>(shortcut, &face).about(about));
            }
            if let Some(index) = GROUPS.iter().position(|group| group.name == face.group)
                && let Some(group) = self.groups.get_mut(index)
            {
                group.add(&face, leaf::<O>(face.name, &face));
            }
        }
    }
    let mut tree = Tree {
        shortcuts: Vec::new(),
        groups: GROUPS.iter().map(|_group| Group::default()).collect(),
    };
    visit(&mut tree);
    let groups = GROUPS.iter().zip(tree.groups).map(|(group, commands)| {
        Command::new(group.name)
            .about(group.about)
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommands(commands.into_commands())
    });
    command.subcommands(tree.shortcuts).subcommands(groups)
}

/// Whether `name` is a shortcut or a command group.
pub(crate) fn has_command(name: &str) -> bool {
    struct Shortcut<'a>(&'a str, bool);
    impl Visitor for Shortcut<'_> {
        fn operation<O: Operation>(&mut self) {
            self.1 |= O::SPEC
                .cli
                .and_then(|face| face.shortcut)
                .is_some_and(|shortcut| shortcut == self.0);
        }
    }
    let mut shortcut = Shortcut(name, false);
    visit(&mut shortcut);
    shortcut.1 || GROUPS.iter().any(|group| group.name == name)
}
