//! The CLI adapter over the operation catalogue: every API command, its
//! arguments and its dispatch come from [`radarr_catalog::visit`].

mod examples;
mod invocation;
mod tree;

pub(crate) use invocation::{Invocation, invocation};
pub(crate) use tree::{augment, has_command};

#[cfg(test)]
mod tests;
