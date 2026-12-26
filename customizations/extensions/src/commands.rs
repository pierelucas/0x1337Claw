//! Extension command handler — implements `ExtensionCommandHandler` from
//! `zeroclaw-api` and registers with the global registry at startup.
//!
//! Handles `/uc` and `/uncensored` commands for uncensored mode toggling.

use crate::config::schema::ExtensionsConfig;
use crate::session::SessionScope;
use crate::storage::ExtensionsStore;
use std::sync::Arc;
use zeroclaw_api::extensions::{
    ExtensionCommandContext, ExtensionCommandHandler, ExtensionCommandResult,
};

/// Command handler for 0x1337Claw extensions.
pub struct Ox1337CommandHandler {
    extensions_config: ExtensionsConfig,
    store: Arc<ExtensionsStore>,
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
        }
    }

    /// Register this handler with the global extension registry.
    pub fn register(self: Arc<Self>) {
        zeroclaw_api::extensions::register_extension_handler("ox1337", self);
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
                // Show current status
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

}

impl ExtensionCommandHandler for Ox1337CommandHandler {
    fn handle_command(
        &self,
        ctx: &ExtensionCommandContext,
        command: &str,
    ) -> ExtensionCommandResult {
        match command {
            "uc" | "uncensored" => self.handle_uc(ctx),
            _ => ExtensionCommandResult::NotHandled,
        }
    }

    fn handles_command(&self, command: &str) -> bool {
        matches!(command, "uc" | "uncensored")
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
        assert!(!handler.handles_command("model"));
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
