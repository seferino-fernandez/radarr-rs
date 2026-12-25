//! [`visit`]: fn@crate::visit
#![doc = include_str!("../README.md")]

#[cfg(feature = "cli")]
pub mod cli;
mod failure;
mod group;
#[cfg(feature = "mcp")]
mod items;
mod listing;
mod macros;
#[cfg(feature = "mcp")]
pub mod mcp;
mod operation;
pub mod ops;
mod policy;
mod question;
mod receipt;
mod spec;
pub mod view;
pub mod views;
mod visit;

pub use failure::Failure;
pub use group::{GROUPS, Group};
#[cfg(feature = "mcp")]
pub use items::Items;
pub use listing::Listing;
pub use operation::Operation;
pub use policy::Policy;
pub use question::question;
pub use receipt::{Receipt, Targets};
pub use spec::{CliFace, McpFace, Spec};
pub use view::{Column, View};
pub use visit::{OPERATION_COUNT, Visitor, names, visit};

#[cfg(test)]
mod tests;
