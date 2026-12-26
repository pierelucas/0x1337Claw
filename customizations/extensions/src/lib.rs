//! 0x1337Claw optional extensions.
//!
//! This crate provides optional features that wrap and extend existing
//! ZeroClaw infrastructure without duplicating it:
//!
//! - `model_registry`: Named model aliases and persistent per-session overrides
//! - `mcp_manager`: MCP preset catalog and lazy lifecycle management
//!   (re-exported from `zeroclaw_tools::mcp_manager`)
//! - `adaptive_memory`: Post-turn memory extraction and scoped retrieval
//!   (re-exported from `zeroclaw_memory::adaptive_memory`)
//!
//! All modules are disabled by default. Missing configuration means disabled.

pub mod commands;
pub mod config;
pub mod learning;
pub mod model_registry;

pub use zeroclaw_memory::adaptive_memory::{AdaptiveMemoryStore, MemoryExtractor, MemoryRetrieval};
pub use commands::Ox1337CommandHandler;
pub use config::ExtensionsConfig;
pub use learning::{LearningCoordinator, LearningStore};
pub use model_registry::{ModelRegistry, ModelResolution, ResolvedModel};
pub use zeroclaw_api::session_scope::SessionScope;
pub use zeroclaw_infra::extensions_store::ExtensionsStore;
pub use zeroclaw_tools::mcp_manager::{McpCatalog, McpProfileManager};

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
pub async fn init_extensions(
    config_dir: &Path,
    data_dir: &Path,
    zeroclaw_config: Option<&zeroclaw_config::schema::Config>,
) -> anyhow::Result<bool> {
    let Some(ext_config) = config::load_extensions_config(config_dir)? else {
        return Ok(false);
    };

    if !ext_config.any_enabled() {
        return Ok(false);
    }

    // Open the persistence store
    let store = Arc::new(zeroclaw_infra::extensions_store::ExtensionsStore::open_from_data_dir(data_dir)?);

    // Initialize MCP manager if enabled
    let mcp_manager = if ext_config.mcp.enabled {
        let registry_path = config_dir.join(&ext_config.mcp.registry);
        match zeroclaw_tools::mcp_manager::McpCatalog::load(&registry_path) {
            Ok(catalog) => Some(Arc::new(zeroclaw_tools::mcp_manager::McpProfileManager::new(Arc::new(catalog)))),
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
        match zeroclaw_memory::adaptive_memory::AdaptiveMemoryStore::open(&memory_path) {
            Ok(store) => Some(Arc::new(store)),
            Err(e) => {
                tracing::warn!("Failed to open adaptive memory store: {e}");
                None
            }
        }
    } else {
        None
    };

    // Create utility model client if learning is enabled and config is available
    let utility_client = if ext_config.learning.enabled {
        zeroclaw_config.and_then(|zc| {
            let timeout = std::time::Duration::from_secs(ext_config.learning.rem.timeout_seconds);
            match learning::UtilityClient::from_config(
                zc,
                &ext_config.learning.model,
                timeout,
                ext_config.learning.rem.max_input_tokens,
                ext_config.learning.rem.max_output_tokens,
            ) {
                Ok(client) => Some(Arc::new(client)),
                Err(e) => {
                    tracing::warn!("Utility model unavailable, learning will use NOOP: {e}");
                    None
                }
            }
        })
    } else {
        None
    };

    // Initialize learning coordinator if enabled
    let learning_coordinator = if ext_config.learning.enabled {
        let learning_path = data_dir.join("customizations/extensions.sqlite3");
        match learning::LearningStore::open(&learning_path) {
            Ok(learning_store) => {
                let coordinator = Arc::new(learning::LearningCoordinator::with_utility_client(
                    ext_config.learning.clone(),
                    Arc::new(learning_store),
                    utility_client,
                ));
                // Start the coordinator
                if let Err(e) = coordinator.start().await {
                    tracing::warn!("Failed to start learning coordinator: {e}");
                }
                Some(coordinator)
            }
            Err(e) => {
                tracing::warn!("Failed to open learning store: {e}");
                None
            }
        }
    } else {
        None
    };

    // Create and register the command handler
    let handler = Arc::new(Ox1337CommandHandler::with_managers(
        ext_config.clone(),
        store,
        mcp_manager,
        memory_store,
    ));
    handler.register();

    // Register learning command handler if coordinator is available
    if let Some(coordinator) = learning_coordinator {
        let learning_handler = Arc::new(learning::LearningCommandHandler::new(coordinator));
        zeroclaw_api::extensions::register_extension_handler("ox1337-learning", learning_handler);
    }

    Ok(true)
}
