//! Extension command handler — implements `ExtensionCommandHandler` from
//! `zeroclaw-api` and registers with the global registry at startup.
//!
//! Handles `/uc`, `/mcp`, `/memory`, and `/forget` commands.

use crate::config::schema::ExtensionsConfig;
use zeroclaw_api::session_scope::SessionScope;
use zeroclaw_infra::extensions_store::ExtensionsStore;
use std::sync::Arc;
use zeroclaw_api::extensions::{
    ExtensionCommandContext, ExtensionCommandHandler, ExtensionCommandResult,
    ExtensionRoutePersistence, PersistedRouteSelection,
};

/// Command handler for 0x1337Claw extensions.
pub struct Ox1337CommandHandler {
    extensions_config: ExtensionsConfig,
    store: Arc<ExtensionsStore>,
    mcp_manager: Option<Arc<zeroclaw_tools::mcp_manager::McpProfileManager>>,
    memory_store: Option<Arc<zeroclaw_memory::adaptive_memory::AdaptiveMemoryStore>>,
}

impl Ox1337CommandHandler {
    /// Create a new command handler.
    pub fn new(
        extensions_config: ExtensionsConfig,
        store: Arc<ExtensionsStore>,
    ) -> Self {
        Self {
            extensions_config,
            store,
            mcp_manager: None,
            memory_store: None,
        }
    }

    /// Create a new command handler with MCP and memory support.
    pub fn with_managers(
        extensions_config: ExtensionsConfig,
        store: Arc<ExtensionsStore>,
        mcp_manager: Option<Arc<zeroclaw_tools::mcp_manager::McpProfileManager>>,
        memory_store: Option<Arc<zeroclaw_memory::adaptive_memory::AdaptiveMemoryStore>>,
    ) -> Self {
        Self {
            extensions_config,
            store,
            mcp_manager,
            memory_store,
        }
    }

    /// Register this handler with the global extension registry.
    pub fn register(self: Arc<Self>) {
        zeroclaw_api::extensions::register_extension_handler("ox1337", self.clone());
        zeroclaw_api::extensions::register_route_persistence(self);
    }

    /// Handle the `/uc` command.
    fn handle_uc(&self, ctx: &ExtensionCommandContext) -> ExtensionCommandResult {
        if !self.extensions_config.models.enabled {
            return ExtensionCommandResult::Error(
                "Model extensions are not enabled".to_string(),
            );
        }

        if !self.extensions_config.models.uncensored.enabled {
            return ExtensionCommandResult::Error(
                "Uncensored mode is not enabled in configuration".to_string(),
            );
        }

        // Private chats only check
        if self.extensions_config.models.uncensored.private_chats_only && !ctx.is_private_chat {
            return ExtensionCommandResult::Error(
                "Uncensored mode is restricted to private chats".to_string(),
            );
        }

        let scope = SessionScope::from_canonical_key(&ctx.session_key);
        let args = ctx.args.trim().to_ascii_lowercase();

        match args.as_str() {
            "" => {
                match self.store.get_override(&scope) {
                    Ok(Some(override_)) => {
                        let status = if override_.uncensored_enabled { "on" } else { "off" };
                        let model = override_.selected_model_ref.as_deref().unwrap_or("default");
                        ExtensionCommandResult::Handled(format!(
                            "Uncensored mode: {status}\nCurrent model: {model}"
                        ))
                    }
                    Ok(None) => ExtensionCommandResult::Handled(
                        "Uncensored mode: off\nCurrent model: default".to_string(),
                    ),
                    Err(e) => ExtensionCommandResult::Error(format!("Storage error: {e}")),
                }
            }
            "on" => self.set_uncensored(ctx, &scope, true),
            "off" => self.set_uncensored(ctx, &scope, false),
            _ => ExtensionCommandResult::Handled(
                "Usage: /uc [on|off]".to_string(),
            ),
        }
    }

    /// Set the uncensored mode for a session.
    fn set_uncensored(
        &self,
        _ctx: &ExtensionCommandContext,
        scope: &SessionScope,
        enabled: bool,
    ) -> ExtensionCommandResult {
        match self.store.set_uncensored(scope, enabled) {
            Ok(_revision) => {
                let status = if enabled { "enabled" } else { "disabled" };
                ExtensionCommandResult::Handled(format!("Uncensored mode {status}."))
            }
            Err(e) => ExtensionCommandResult::Error(format!("Failed to persist: {e}")),
        }
    }

    /// Handle the `/mcp` command.
    fn handle_mcp(&self, ctx: &ExtensionCommandContext) -> ExtensionCommandResult {
        if !self.extensions_config.mcp.enabled {
            return ExtensionCommandResult::Error(
                "MCP extensions are not enabled".to_string(),
            );
        }

        let Some(ref manager) = self.mcp_manager else {
            return ExtensionCommandResult::Error(
                "MCP manager not initialized".to_string(),
            );
        };

        let args = ctx.args.trim();
        let parts: Vec<&str> = args.split_whitespace().collect();

        match parts.first().map(|s| s.to_ascii_lowercase()) {
            None => {
                let presets = manager.list_presets();
                if presets.is_empty() {
                    return ExtensionCommandResult::Handled(
                        "No MCP presets configured.".to_string(),
                    );
                }
                let mut text = String::from("MCP Presets:\n");
                for preset in presets {
                    let status = if preset.approved { "approved" } else { "pending approval" };
                    text.push_str(&format!(
                        "  {} [{}] - {} ({})\n",
                        preset.name, preset.transport, preset.description, status
                    ));
                }
                ExtensionCommandResult::Handled(text)
            }
            Some(cmd) if cmd == "list" => {
                let presets = manager.list_presets();
                let mut text = String::from("MCP Presets:\n");
                for preset in presets {
                    let status = if preset.approved { "approved" } else { "pending" };
                    text.push_str(&format!("  {} - {} ({})\n", preset.name, preset.description, status));
                }
                ExtensionCommandResult::Handled(text)
            }
            Some(cmd) if cmd == "on" => {
                let Some(preset_name) = parts.get(1) else {
                    return ExtensionCommandResult::Handled(
                        "Usage: /mcp on <preset>".to_string(),
                    );
                };
                let scope = SessionScope::from_canonical_key(&ctx.session_key);
                match manager.activate_preset(&scope, preset_name) {
                    Ok(()) => ExtensionCommandResult::Handled(
                        format!("MCP preset '{}' activated.", preset_name),
                    ),
                    Err(e) => ExtensionCommandResult::Error(format!("Activation failed: {e}")),
                }
            }
            Some(cmd) if cmd == "off" => {
                let Some(preset_name) = parts.get(1) else {
                    return ExtensionCommandResult::Handled(
                        "Usage: /mcp off <preset>".to_string(),
                    );
                };
                let scope = SessionScope::from_canonical_key(&ctx.session_key);
                match manager.deactivate_preset(&scope, preset_name) {
                    Ok(()) => ExtensionCommandResult::Handled(
                        format!("MCP preset '{}' deactivated.", preset_name),
                    ),
                    Err(e) => ExtensionCommandResult::Error(format!("Deactivation failed: {e}")),
                }
            }
            Some(cmd) if cmd == "profile" => {
                let Some(profile_name) = parts.get(1) else {
                    return ExtensionCommandResult::Handled(
                        "Usage: /mcp profile <name>".to_string(),
                    );
                };
                let scope = SessionScope::from_canonical_key(&ctx.session_key);
                match manager.activate_profile(&scope, profile_name) {
                    Ok(activated) => ExtensionCommandResult::Handled(
                        format!("Profile '{}' activated: {}", profile_name, activated.join(", ")),
                    ),
                    Err(e) => ExtensionCommandResult::Error(format!("Profile activation failed: {e}")),
                }
            }
            Some(_) => ExtensionCommandResult::Handled(
                "Usage: /mcp [list|on <preset>|off <preset>|profile <name>]".to_string(),
            ),
        }
    }

    /// Handle the `/memory` command.
    fn handle_memory(&self, ctx: &ExtensionCommandContext) -> ExtensionCommandResult {
        if !self.extensions_config.memory.enabled {
            return ExtensionCommandResult::Error(
                "Memory extensions are not enabled".to_string(),
            );
        }

        let Some(ref memory_store) = self.memory_store else {
            return ExtensionCommandResult::Error(
                "Memory store not initialized".to_string(),
            );
        };

        let scope = SessionScope::from_canonical_key(&ctx.session_key);
        let min_confidence = self.extensions_config.memory.min_confidence;
        let max_entries = self.extensions_config.memory.max_injected_entries;

        match memory_store.list_entries(&scope, max_entries, min_confidence) {
            Ok(entries) => {
                if entries.is_empty() {
                    return ExtensionCommandResult::Handled(
                        "No memory entries for this session.".to_string(),
                    );
                }
                let mut text = String::from("Memory Entries:\n");
                for entry in entries {
                    text.push_str(&format!(
                        "  [{}] {} (confidence: {:.2}, hits: {})\n    ID: {}\n",
                        entry.category.as_str(),
                        entry.content,
                        entry.confidence,
                        entry.hit_count,
                        entry.id
                    ));
                }
                ExtensionCommandResult::Handled(text)
            }
            Err(e) => ExtensionCommandResult::Error(format!("Failed to list memories: {e}")),
        }
    }

    /// Handle the `/forget` command.
    fn handle_forget(&self, ctx: &ExtensionCommandContext) -> ExtensionCommandResult {
        if !self.extensions_config.memory.enabled {
            return ExtensionCommandResult::Error(
                "Memory extensions are not enabled".to_string(),
            );
        }

        let Some(ref memory_store) = self.memory_store else {
            return ExtensionCommandResult::Error(
                "Memory store not initialized".to_string(),
            );
        };

        let entry_id = ctx.args.trim();
        if entry_id.is_empty() {
            return ExtensionCommandResult::Handled(
                "Usage: /forget <id>".to_string(),
            );
        }

        let scope = SessionScope::from_canonical_key(&ctx.session_key);
        match memory_store.forget_entry(&scope, entry_id) {
            Ok(true) => ExtensionCommandResult::Handled(
                format!("Memory entry '{}' deleted.", entry_id),
            ),
            Ok(false) => ExtensionCommandResult::Handled(
                format!("Memory entry '{}' not found.", entry_id),
            ),
            Err(e) => ExtensionCommandResult::Error(format!("Failed to delete: {e}")),
        }
    }
}

impl ExtensionRoutePersistence for Ox1337CommandHandler {
    fn on_route_set(
        &self,
        session_key: &str,
        selection: &PersistedRouteSelection,
    ) {
        if !self.extensions_config.models.enabled {
            return;
        }

        let scope = SessionScope::from_canonical_key(session_key);
        let model_ref = format!("{}:{}", selection.model_provider, selection.model);
        if let Err(e) = self.store.set_override(&scope, Some(&model_ref), false, None) {
            tracing::warn!("Failed to persist route selection: {e}");
        }
    }

    fn on_route_cleared(&self, session_key: &str) {
        if !self.extensions_config.models.enabled {
            return;
        }

        let scope = SessionScope::from_canonical_key(session_key);
        if let Err(e) = self.store.clear_override(&scope) {
            tracing::warn!("Failed to clear route selection: {e}");
        }
    }

    fn load_route(&self, session_key: &str) -> Option<PersistedRouteSelection> {
        if !self.extensions_config.models.enabled {
            return None;
        }

        let scope = SessionScope::from_canonical_key(session_key);
        let override_ = self.store.get_override(&scope).ok()??;

        let model_ref = override_.selected_model_ref?;
        let (provider_ref, model) = model_ref.split_once(':')?;

        Some(PersistedRouteSelection {
            model_provider: provider_ref.to_string(),
            model: model.to_string(),
            api_key: None,
            automatic: false,
        })
    }
}

impl ExtensionCommandHandler for Ox1337CommandHandler {
    fn handle_command(
        &self,
        ctx: &ExtensionCommandContext,
        command: &str,
    ) -> ExtensionCommandResult {
        match command {
            "uc" | "uncensored" => self.handle_uc(ctx),
            "mcp" => self.handle_mcp(ctx),
            "memory" => self.handle_memory(ctx),
            "forget" => self.handle_forget(ctx),
            _ => ExtensionCommandResult::NotHandled,
        }
    }

    fn handles_command(&self, command: &str) -> bool {
        matches!(command, "uc" | "uncensored" | "mcp" | "memory" | "forget")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::schema::{ExtensionsConfig, ModelsConfig, UncensoredConfig};

    fn test_handler() -> Ox1337CommandHandler {
        let dir = std::env::temp_dir().join(format!("ox1337-cmd-test-{}", uuid::Uuid::new_v4()));
        let store = Arc::new(ExtensionsStore::open(&dir.join("test.sqlite3")).unwrap());
        let config = ExtensionsConfig {
            schema_version: 1,
            models: ModelsConfig {
                enabled: true,
                default_model: Some("daily".to_string()),
                uncensored_default: Some("uncensored".to_string()),
                strict_routing: true,
                allow_direct_model_ref: true,
                uncensored: UncensoredConfig {
                    enabled: true,
                    prompt_profile: "standard".to_string(),
                    private_chats_only: true,
                },
            },
            mcp: Default::default(),
            memory: Default::default(),
            learning: Default::default(),
        };
        Ox1337CommandHandler::new(config, store)
    }

    fn test_ctx(session_key: &str, args: &str, is_private: bool) -> ExtensionCommandContext {
        ExtensionCommandContext {
            channel: "telegram".to_string(),
            session_key: session_key.to_string(),
            sender: "user1".to_string(),
            agent_alias: "assistant".to_string(),
            args: args.to_string(),
            is_private_chat: is_private,
        }
    }

    #[test]
    fn handles_uc_command() {
        let handler = test_handler();
        assert!(handler.handles_command("uc"));
        assert!(handler.handles_command("uncensored"));
        assert!(handler.handles_command("mcp"));
        assert!(handler.handles_command("memory"));
        assert!(handler.handles_command("forget"));
        assert!(!handler.handles_command("unknown"));
    }

    #[test]
    fn uc_status_shows_default() {
        let handler = test_handler();
        let ctx = test_ctx("telegram_chat1_assistant", "", true);
        let result = handler.handle_command(&ctx, "uc");
        match result {
            ExtensionCommandResult::Handled(text) => {
                assert!(text.contains("off"));
            }
            _ => panic!("expected Handled"),
        }
    }

    #[test]
    fn uc_on_enables() {
        let handler = test_handler();
        let ctx = test_ctx("telegram_chat1_assistant", "on", true);
        let result = handler.handle_command(&ctx, "uc");
        match result {
            ExtensionCommandResult::Handled(text) => {
                assert!(text.contains("enabled"));
            }
            _ => panic!("expected Handled"),
        }
    }

    #[test]
    fn uc_off_disables() {
        let handler = test_handler();
        let ctx_on = test_ctx("telegram_chat1_assistant", "on", true);
        let _ = handler.handle_command(&ctx_on, "uc");

        let ctx_off = test_ctx("telegram_chat1_assistant", "off", true);
        let result = handler.handle_command(&ctx_off, "uc");
        match result {
            ExtensionCommandResult::Handled(text) => {
                assert!(text.contains("disabled"));
            }
            _ => panic!("expected Handled"),
        }
    }

    #[test]
    fn uc_rejects_group_chat_when_private_only() {
        let handler = test_handler();
        let ctx = test_ctx("telegram_group1_assistant", "on", false);
        let result = handler.handle_command(&ctx, "uc");
        match result {
            ExtensionCommandResult::Error(text) => {
                assert!(text.contains("private"));
            }
            _ => panic!("expected Error for group chat"),
        }
    }

    #[test]
    fn uc_unknown_arg_shows_usage() {
        let handler = test_handler();
        let ctx = test_ctx("telegram_chat1_assistant", "invalid", true);
        let result = handler.handle_command(&ctx, "uc");
        match result {
            ExtensionCommandResult::Handled(text) => {
                assert!(text.contains("Usage"));
            }
            _ => panic!("expected Handled with usage"),
        }
    }

    #[test]
    fn unknown_command_not_handled() {
        let handler = test_handler();
        let ctx = test_ctx("telegram_chat1_assistant", "", true);
        let result = handler.handle_command(&ctx, "unknown");
        assert!(matches!(result, ExtensionCommandResult::NotHandled));
    }
}
