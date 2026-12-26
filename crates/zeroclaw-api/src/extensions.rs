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
