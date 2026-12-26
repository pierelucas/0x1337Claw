//! MCP preset manager — catalog-based MCP server presets with lazy loading.
//!
//! Wraps existing ZeroClaw MCP infrastructure (`McpServerConfig`, `McpRegistry`,
//! `DeferredMcpToolStub`) rather than replacing it. The catalog (`registry.json`)
//! maps preset names to existing MCP server configurations.
//!
//! Catalog entries are metadata, not trusted executable instructions.

mod catalog;
mod error;
mod profiles;

pub use catalog::{McpCatalog, McpCatalogEntry};
pub use error::McpError;
pub use profiles::McpProfileManager;
