//! Snapshots of every leaf command's stdout in table, csv and json.
//!
//! Each area lists its render cases: a list leaf is captured populated and
//! empty, every other leaf with the output it prints. Bodies come from the
//! shared fixtures. `coverage` fails for a leaf with no case.

mod harness;

mod activity;
mod coverage;
mod host_files;
mod library;
mod organizing;
mod profiles;
mod providers;
mod settings;
mod system;
