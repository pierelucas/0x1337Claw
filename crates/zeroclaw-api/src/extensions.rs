//! Extension command handler registry.
//!
//! Allows optional extension crates (e.g. `ox1337-extensions`) to register
//! command handlers without creating a dependency from core crates to the
//! extension. The registry uses a static `LazyLock` pattern similar to
//! `model_picker_delivery`.
//!
//! Core crates check the registry at command dispatch time. If no handler
//! is registered, the command is treated as unknown (upstream behavior).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

/// Result of handling an extension command.
#[derive(Debug, Clone)]
pub enum ExtensionCommandResult {
    /// Command was handled; respond with this text.
    Handled(String),
    /// Command was not recognized by this extension.
    NotHandled,
    /// Command was recognized but failed.
    Error(String),
}

/// Context passed to extension command handlers.
#[derive(Debug, Clone)]
pub struct ExtensionCommandContext {
    /// Channel name (e.g. "telegram").
    pub channel: String,
    /// Canonical session key for this conversation.
    pub session_key: String,
    /// Sender identifier.
    pub sender: String,
    /// Agent alias owning this session.
    pub agent_alias: String,
    /// The raw command arguments (after the command token).
    pub args: String,
    /// Whether this is a private (1:1) chat.
    pub is_private_chat: bool,
}

/// Trait for extension command handlers.
///
/// Implementations are registered at startup by the extension crate.
/// The orchestrator consults the registry when it encounters a command
/// it does not handle natively.
pub trait ExtensionCommandHandler: Send + Sync {
    /// Handle a command. Returns `NotHandled` if the command is not
    /// recognized by this extension.
    fn handle_command(
        &self,
        ctx: &ExtensionCommandContext,
        command: &str,
    ) -> ExtensionCommandResult;

    /// Returns true if this extension handles the given command name.
    fn handles_command(&self, command: &str) -> bool;
}

/// Global registry of extension command handlers.
static EXTENSION_HANDLERS: LazyLock<Mutex<HashMap<String, Arc<dyn ExtensionCommandHandler>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Register an extension command handler.
///
/// Called by the extension crate at startup. Registration is idempotent —
/// registering the same name twice replaces the previous handler.
pub fn register_extension_handler(
    name: &str,
    handler: Arc<dyn ExtensionCommandHandler>,
) {
    let mut registry = EXTENSION_HANDLERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    registry.insert(name.to_string(), handler);
}

/// Find a handler that can process the given command.
pub fn find_handler_for_command(
    command: &str,
) -> Option<Arc<dyn ExtensionCommandHandler>> {
    let registry = EXTENSION_HANDLERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    registry
        .values()
        .find(|h| h.handles_command(command))
        .cloned()
}

/// Check if any extension handles the given command.
pub fn is_extension_command(command: &str) -> bool {
    find_handler_for_command(command).is_some()
}

/// Clear all registered handlers (for testing).
#[cfg(test)]
pub fn clear_extension_handlers() {
    let mut registry = EXTENSION_HANDLERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    registry.clear();
}

// ── Route selection persistence hooks ──────────────────────────────────────

/// A persisted route selection returned by an extension.
#[derive(Debug, Clone)]
pub struct PersistedRouteSelection {
    /// Dotted provider profile reference.
    pub model_provider: String,
    /// Provider-local model identifier.
    pub model: String,
    /// Optional route-specific API key override.
    pub api_key: Option<String>,
    /// Whether this is an automatic (config-default) selection.
    pub automatic: bool,
}

/// Trait for extension route selection persistence.
///
/// Implementations are registered at startup by the extension crate.
/// The orchestrator calls these hooks when route selections change
/// or are loaded, allowing extensions to persist overrides across restarts.
pub trait ExtensionRoutePersistence: Send + Sync {
    /// Called when a route selection is set for a session.
    /// The extension should persist this selection.
    fn on_route_set(
        &self,
        session_key: &str,
        selection: &PersistedRouteSelection,
    );

    /// Called when a route selection is cleared for a session.
    fn on_route_cleared(&self, session_key: &str);

    /// Called when loading a route selection for a session.
    /// Returns a persisted selection if one exists, or None.
    fn load_route(&self, session_key: &str) -> Option<PersistedRouteSelection>;
}

/// Global registry of extension route persistence handlers.
static ROUTE_PERSISTENCE_HANDLERS: LazyLock<Mutex<Vec<Arc<dyn ExtensionRoutePersistence>>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

/// Register an extension route persistence handler.
pub fn register_route_persistence(handler: Arc<dyn ExtensionRoutePersistence>) {
    let mut registry = ROUTE_PERSISTENCE_HANDLERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    registry.push(handler);
}

/// Notify all registered handlers that a route was set.
pub fn notify_route_set(session_key: &str, selection: &PersistedRouteSelection) {
    let registry = ROUTE_PERSISTENCE_HANDLERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for handler in registry.iter() {
        handler.on_route_set(session_key, selection);
    }
}

/// Notify all registered handlers that a route was cleared.
pub fn notify_route_cleared(session_key: &str) {
    let registry = ROUTE_PERSISTENCE_HANDLERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for handler in registry.iter() {
        handler.on_route_cleared(session_key);
    }
}

/// Load a persisted route selection from all registered handlers.
/// Returns the first non-None result.
pub fn load_persisted_route(session_key: &str) -> Option<PersistedRouteSelection> {
    let registry = ROUTE_PERSISTENCE_HANDLERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for handler in registry.iter() {
        if let Some(selection) = handler.load_route(session_key) {
            return Some(selection);
        }
    }
    None
}

/// Clear all registered route persistence handlers (for testing).
#[cfg(test)]
pub fn clear_route_persistence_handlers() {
    let mut registry = ROUTE_PERSISTENCE_HANDLERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    registry.clear();
}
