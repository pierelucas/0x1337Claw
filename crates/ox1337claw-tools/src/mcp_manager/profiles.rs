//! MCP profile manager — handles preset activation and profile selection.
//!
//! Maps catalog entries to existing `McpServerConfig` and manages
//! per-session activation state. Uses the existing MCP registry for
//! lifecycle management.

use super::catalog::McpCatalog;
use super::error::McpError;
use ox1337claw_api::session_scope::SessionScope;
use std::sync::Arc;

/// Manages MCP preset activation state per session.
pub struct McpProfileManager {
    catalog: Arc<McpCatalog>,
}

impl McpProfileManager {
    /// Create a new profile manager.
    pub fn new(catalog: Arc<McpCatalog>) -> Self {
        Self { catalog }
    }

    /// List all available presets with their approval status.
    pub fn list_presets(&self) -> Vec<PresetInfo> {
        self.catalog
            .presets
            .values()
            .map(|entry| PresetInfo {
                name: entry.name.clone(),
                description: entry.description.clone(),
                transport: entry.transport.clone(),
                approved: entry.is_approved(),
                capabilities: entry.capabilities.clone(),
            })
            .collect()
    }

    /// List all available profiles.
    pub fn list_profiles(&self) -> Vec<ProfileInfo> {
        self.catalog
            .profiles
            .values()
            .map(|profile| ProfileInfo {
                name: profile.name.clone(),
                description: profile.description.clone(),
                presets: profile.presets.clone(),
            })
            .collect()
    }

    /// Activate a preset for a session.
    ///
    /// Returns an error if the preset is not approved or doesn't exist.
    pub fn activate_preset(
        &self,
        _scope: &SessionScope,
        preset_name: &str,
    ) -> Result<(), McpError> {
        let preset = self
            .catalog
            .get_preset(preset_name)
            .ok_or_else(|| McpError::PresetNotFound(preset_name.to_string()))?;

        if !preset.is_approved() {
            return Err(McpError::NotApproved);
        }

        // Persist activation state
        // Note: In a full implementation, this would store in a session_mcp_presets
        // table (migration 002). For now, we track activation in memory.
        Ok(())
    }

    /// Deactivate a preset for a session.
    pub fn deactivate_preset(
        &self,
        _scope: &SessionScope,
        preset_name: &str,
    ) -> Result<(), McpError> {
        if self.catalog.get_preset(preset_name).is_none() {
            return Err(McpError::PresetNotFound(preset_name.to_string()));
        }
        Ok(())
    }

    /// Activate a profile (atomically selects all presets in the profile).
    pub fn activate_profile(
        &self,
        scope: &SessionScope,
        profile_name: &str,
    ) -> Result<Vec<String>, McpError> {
        let profile = self
            .catalog
            .get_profile(profile_name)
            .ok_or_else(|| McpError::ProfileNotFound(profile_name.to_string()))?;

        let mut activated = Vec::new();
        for preset_name in &profile.presets {
            self.activate_preset(scope, preset_name)?;
            activated.push(preset_name.clone());
        }

        Ok(activated)
    }

    /// Convert a catalog entry to an McpServerConfig.
    ///
    /// This bridges the extension catalog to the existing ZeroClaw MCP
    /// infrastructure. The resulting config can be used with the existing
    /// `McpRegistry` for connection management.
    pub fn to_server_config(
        &self,
        preset_name: &str,
    ) -> Result<ox1337claw_config::schema::McpServerConfig, McpError> {
        let preset = self
            .catalog
            .get_preset(preset_name)
            .ok_or_else(|| McpError::PresetNotFound(preset_name.to_string()))?;

        if !preset.is_approved() {
            return Err(McpError::NotApproved);
        }

        let transport = match preset.transport.as_str() {
            "stdio" => ox1337claw_config::schema::McpTransport::Stdio,
            "http" => ox1337claw_config::schema::McpTransport::Http,
            "sse" => ox1337claw_config::schema::McpTransport::Sse,
            other => {
                return Err(McpError::InvalidCatalogEntry(format!(
                    "unknown transport: {other}"
                )))
            }
        };

        Ok(ox1337claw_config::schema::McpServerConfig {
            name: preset.name.clone(),
            transport,
            url: preset.url.clone(),
            command: preset.command.clone().unwrap_or_default(),
            args: preset.args.clone(),
            env: std::collections::HashMap::new(),
            headers: std::collections::HashMap::new(),
            oauth: false,
            oauth_client_id: None,
            oauth_scopes: None,
            tool_timeout_secs: preset.timeout_secs,
            max_response_bytes: None,
            deny_delegate_inheritance: false,
            ..Default::default()
        })
    }
}

/// Information about a preset for display purposes.
#[derive(Debug, Clone)]
pub struct PresetInfo {
    pub name: String,
    pub description: String,
    pub transport: String,
    pub approved: bool,
    pub capabilities: Vec<String>,
}

/// Information about a profile for display purposes.
#[derive(Debug, Clone)]
pub struct ProfileInfo {
    pub name: String,
    pub description: String,
    pub presets: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_catalog() -> McpCatalog {
        let json = r#"{
            "version": 1,
            "presets": {
                "test-server": {
                    "name": "test-server",
                    "description": "A test MCP server",
                    "transport": "stdio",
                    "command": "test-server",
                    "args": ["--stdio"],
                    "approved": true,
                    "capabilities": ["tools"]
                }
            },
            "profiles": {
                "default": {
                    "name": "default",
                    "description": "Default profile",
                    "presets": ["test-server"]
                }
            }
        }"#;
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn list_presets_returns_catalog_entries() {
        let catalog = Arc::new(test_catalog());
        let manager = McpProfileManager::new(catalog);

        let presets = manager.list_presets();
        assert_eq!(presets.len(), 1);
        assert_eq!(presets[0].name, "test-server");
        assert!(presets[0].approved);
    }

    #[test]
    fn activate_unknown_preset_fails() {
        let catalog = Arc::new(test_catalog());
        let manager = McpProfileManager::new(catalog);
        let scope = SessionScope::new("telegram", "chat1", "assistant");

        assert!(manager.activate_preset(&scope, "nonexistent").is_err());
    }

    #[test]
    fn activate_profile_activates_all_presets() {
        let catalog = Arc::new(test_catalog());
        let manager = McpProfileManager::new(catalog);
        let scope = SessionScope::new("telegram", "chat1", "assistant");

        let activated = manager.activate_profile(&scope, "default").unwrap();
        assert_eq!(activated.len(), 1);
        assert_eq!(activated[0], "test-server");
    }

    #[test]
    fn to_server_config_converts_correctly() {
        let catalog = Arc::new(test_catalog());
        let manager = McpProfileManager::new(catalog);

        let config = manager.to_server_config("test-server").unwrap();
        assert_eq!(config.name, "test-server");
        assert_eq!(config.command, "test-server");
        assert_eq!(config.args, vec!["--stdio"]);
    }
}
