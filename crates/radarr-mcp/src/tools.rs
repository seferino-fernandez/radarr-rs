//! MCP tools for the Radarr API, routed from the operation catalogue.

mod arguments;
#[cfg(test)]
mod body_tests;
mod budget;
mod catalog;
mod confirm;
#[cfg(test)]
mod connection;
#[cfg(test)]
mod envelope_tests;
mod error;
mod handler;
#[cfg(test)]
mod inventory_tests;
#[cfg(test)]
mod matrix_tests;
mod pipeline;
#[cfg(test)]
mod protocol_tests;
mod schema;
mod server;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod verbose_tests;

pub(crate) use handler::AppTools;
