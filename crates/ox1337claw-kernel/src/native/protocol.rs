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
    pub uncensored: ox1337claw_config::extension_settings::UncensoredConfig,
    pub memory: ox1337claw_config::extension_settings::MemoryConfig,
}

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

pub trait ExtensionRoutePersistence: Send + Sync {
    /// Called when a route selection is set for a session.
    /// The extension should persist this selection.
    fn on_route_set(&self, session_key: &str, selection: &PersistedRouteSelection);

    /// Called when a route selection is cleared for a session.
    fn on_route_cleared(&self, session_key: &str);

    /// Called when loading a route selection for a session.
    /// Returns a persisted selection if one exists, or None.
    fn load_route(&self, session_key: &str) -> Option<PersistedRouteSelection>;
}
