//! What both adapters know about an operation, besides its types.

use std::borrow::Cow;

use crate::{Policy, View};

/// Text that is either written out or built once from shared vocabulary.
#[derive(Clone, Copy, Debug)]
pub enum Text {
    /// Literal text.
    Static(&'static str),
    /// Text built when asked for, such as help naming a generic operation's
    /// resource.
    Computed(fn() -> String),
}

impl Text {
    /// Returns the text, building a computed one on each call.
    #[must_use]
    pub fn get(&self) -> Cow<'static, str> {
        match self {
            Self::Static(text) => Cow::Borrowed(text),
            Self::Computed(build) => Cow::Owned(build()),
        }
    }
}

impl From<&'static str> for Text {
    fn from(text: &'static str) -> Self {
        Self::Static(text)
    }
}

/// Where an operation appears in the CLI's command tree.
#[derive(Clone, Copy, Debug)]
pub struct CliFace {
    /// Top-level command group, one of [`GROUPS`](crate::GROUPS).
    pub group: &'static str,
    /// A command between the group and the leaf, such as `naming` in
    /// `settings naming get`.
    pub section: Option<&'static str>,
    /// Leaf command name within the group, or within the section.
    pub name: &'static str,
    /// A top-level command that runs the same operation, such as `status`.
    pub shortcut: Option<&'static str>,
    /// Explicit position in the group's command list; otherwise the
    /// operation's position in [`visit`](fn@crate::visit) decides.
    pub display_order: Option<usize>,
    /// A line written to stderr after the command's output, such as what to
    /// do next; stdout keeps only the result.
    pub note: Option<&'static str>,
}

/// How an operation appears as an MCP tool.
#[derive(Clone, Copy, Debug)]
pub struct McpFace {
    /// Tool name, `radarr_<verb>_<noun>`.
    pub tool: &'static str,
    /// Sentence-case title, set as the tool's title and annotation title.
    pub title: &'static str,
    /// Tool description: what the tool does and what to call next.
    pub description: Text,
}

/// Everything both adapters know about one operation, besides its types.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Unique `<verb>_<noun>` name of the operation.
    pub name: &'static str,
    /// Sentence-case title without a trailing period.
    pub title: &'static str,
    /// One-line help.
    pub about: Text,
    /// Long help shown by `--help`, when it says more than `about`.
    pub long_about: Option<&'static str>,
    /// Safety policy: one of the [`Policy`] presets.
    pub policy: Policy,
    /// The CLI command, when the CLI exposes the operation.
    pub cli: Option<CliFace>,
    /// The MCP tool, when the MCP server exposes the operation.
    pub mcp: Option<McpFace>,
    /// Default table and CSV view of the output.
    pub view: View,
}

impl Spec {
    /// Creates a spec no adapter exposes until [`Spec::cli`],
    /// [`Spec::cli_section`] or [`Spec::mcp`] adds a face.
    #[must_use]
    pub const fn new(
        name: &'static str,
        title: &'static str,
        about: &'static str,
        policy: Policy,
        view: View,
    ) -> Self {
        Self {
            name,
            title,
            about: Text::Static(about),
            long_about: None,
            policy,
            cli: None,
            mcp: None,
            view,
        }
    }

    /// Adds long help, shown by `--help`.
    #[must_use]
    pub const fn long_about(self, long_about: &'static str) -> Self {
        Self {
            long_about: Some(long_about),
            ..self
        }
    }

    /// Exposes the operation as the CLI command `radarr <group> <name>`.
    #[must_use]
    pub const fn cli(self, group: &'static str, name: &'static str) -> Self {
        Self {
            cli: Some(CliFace {
                group,
                section: None,
                name,
                shortcut: None,
                display_order: None,
                note: None,
            }),
            ..self
        }
    }

    /// Exposes the operation as the CLI command
    /// `radarr <group> <section> <name>`.
    #[must_use]
    pub const fn cli_section(
        self,
        group: &'static str,
        section: &'static str,
        name: &'static str,
    ) -> Self {
        Self {
            cli: Some(CliFace {
                group,
                section: Some(section),
                name,
                shortcut: None,
                display_order: None,
                note: None,
            }),
            ..self
        }
    }

    /// Also exposes the CLI command as the top-level command `radarr <name>`;
    /// an operation without a CLI face stays without one.
    #[must_use]
    pub const fn shortcut(self, name: &'static str) -> Self {
        let Some(cli) = self.cli else {
            return self;
        };
        Self {
            cli: Some(CliFace {
                shortcut: Some(name),
                ..cli
            }),
            ..self
        }
    }

    /// Adds a note the CLI writes to stderr after the command's output; an
    /// operation without a CLI face stays without one.
    #[must_use]
    pub const fn note(self, note: &'static str) -> Self {
        let Some(cli) = self.cli else {
            return self;
        };
        Self {
            cli: Some(CliFace {
                note: Some(note),
                ..cli
            }),
            ..self
        }
    }

    /// Exposes the operation as the MCP tool `tool`, titled with the
    /// operation's title.
    #[must_use]
    pub const fn mcp(self, tool: &'static str, description: &'static str) -> Self {
        Self {
            mcp: Some(McpFace {
                tool,
                title: self.title,
                description: Text::Static(description),
            }),
            ..self
        }
    }
}
