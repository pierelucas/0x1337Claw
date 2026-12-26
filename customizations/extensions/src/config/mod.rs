//! Extension configuration loaded from `customizations/extensions.toml`
//! relative to the ZeroClaw config directory.
//!
//! Missing file means all extensions disabled. Malformed enabled config
//! is an explicit error.

mod loader;
pub mod schema;

pub use loader::load_extensions_config;
pub use schema::ExtensionsConfig;
