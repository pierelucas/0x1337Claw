//! 0x1337Claw optional extensions.
//!
//! This crate provides optional features that wrap and extend existing
//! ZeroClaw infrastructure without duplicating it:
//!
//! - `model_registry`: Named model aliases and persistent per-session overrides
//! - `mcp_manager`: MCP preset catalog and lazy lifecycle management
//! - `adaptive_memory`: Post-turn memory extraction and scoped retrieval
//!
//! All modules are disabled by default. Missing configuration means disabled.

pub mod commands;
pub mod config;
pub mod model_registry;
pub mod session;
pub mod storage;

pub use commands::Ox1337CommandHandler;
pub use config::ExtensionsConfig;
pub use model_registry::{ModelRegistry, ModelResolution, ResolvedModel};
pub use session::SessionScope;
pub use storage::ExtensionsStore;
