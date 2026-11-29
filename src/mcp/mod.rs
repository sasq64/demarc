//! MCP debug server (`--mcp`), so an agent can drive demarc interactively.
//!
//! The process Claude talks to ([`bridge`]) is not the one that plays demos
//! ([`agent`]): the bridge starts and restarts the latter, so the MCP connection
//! outlives a crash or a rebuild. They talk [`protocol`] over loopback TCP,
//! because cores write to stdout.

pub mod agent;
mod android;
pub mod bridge;
mod memory;
mod protocol;
