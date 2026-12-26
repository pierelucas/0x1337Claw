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

pub mod adaptive_memory;
pub mod commands;
pub mod config;
pub mod mcp_manager;
pub mod model_registry;
pub mod session;
pub mod storage;

pub use adaptive_memory::{AdaptiveMemoryStore, MemoryExtractor, MemoryRetrieval};
pub use commands::Ox1337CommandHandler;
pub use config::ExtensionsConfig;
pub use mcp_manager::{McpCatalog, McpProfileManager};
pub use model_registry::{ModelRegistry, ModelResolution, ResolvedModel};
pub use session::SessionScope;
pub use storage::ExtensionsStore;

use std::path::Path;
use std::sync::Arc;

/// Initialize the extensions system.
///
/// Loads the extensions config from the ZeroClaw config directory, opens
/// the persistence store, and registers the command handler with the global
/// extension registry.
///
/// Returns `Ok(false)` if extensions are disabled (no config file or all
/// extensions disabled). Returns `Ok(true)` if extensions were initialized.
/// Returns `Err` if the config is malformed.
pub fn init_extensions(config_dir: &Path, data_dir: &Path) -> anyhow::Result<bool> {
    let Some(ext_config) = config::load_extensions_config(config_dir)? else {
        return Ok(false);
    };

    if !ext_config.any_enabled() {
        return Ok(false);
    }

    // Open the persistence store
    let store = Arc::new(ExtensionsStore::open_from_data_dir(data_dir)?);

    // Initialize MCP manager if enabled
    let mcp_manager = if ext_config.mcp.enabled {
        let registry_path = config_dir.join(&ext_config.mcp.registry);
        match mcp_manager::McpCatalog::load(&registry_path) {
            Ok(catalog) => Some(Arc::new(mcp_manager::McpProfileManager::new(Arc::new(catalog)))),
            Err(e) => {
                tracing::warn!("Failed to load MCP catalog: {e}");
                None
            }
        }
    } else {
        None
    };

    // Initialize adaptive memory store if enabled
    let memory_store = if ext_config.memory.enabled {
        let memory_path = data_dir.join("customizations/extensions.sqlite3");
        match adaptive_memory::AdaptiveMemoryStore::open(&memory_path) {
            Ok(store) => Some(Arc::new(store)),
            Err(e) => {
                tracing::warn!("Failed to open adaptive memory store: {e}");
                None
            }
        }
    } else {
        None
    };

    // Create and register the command handler
    let handler = Arc::new(Ox1337CommandHandler::with_managers(
        ext_config,
        store,
        mcp_manager,
        memory_store,
    ));
    handler.register();

    Ok(true)
}
