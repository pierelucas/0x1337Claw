//! MCP catalog — loads and validates `mcps/registry.json`.
//!
//! The catalog is metadata only. Entries map preset names to transport
//! configurations that are materialized as `McpServerConfig` at activation
//! time. Catalog-supplied shell strings are never executed directly.

use super::error::McpError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// MCP catalog file schema version.
pub const CATALOG_SCHEMA_VERSION: u32 = 1;

/// Root catalog structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCatalog {
    /// Catalog schema version.
    pub version: u32,
    /// Available MCP presets keyed by stable name.
    pub presets: HashMap<String, McpCatalogEntry>,
    /// Named profiles mapping to approved preset sets.
    #[serde(default)]
    pub profiles: HashMap<String, McpProfile>,
}

impl Default for McpCatalog {
    fn default() -> Self {
        Self { version: CATALOG_SCHEMA_VERSION, presets: HashMap::new(), profiles: HashMap::new() }
    }
}

/// A single MCP preset entry in the catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCatalogEntry {
    /// Stable preset name.
    pub name: String,
    /// Human-readable description.
    pub description: String,
    /// Transport type: "stdio", "http", or "sse".
    pub transport: String,
    /// Executable command (for stdio transport).
    #[serde(default)]
    pub command: Option<String>,
    /// Command arguments (for stdio transport).
    #[serde(default)]
    pub args: Vec<String>,
    /// Endpoint URL (for http/sse transports).
    #[serde(default)]
    pub url: Option<String>,
    /// Pinned version or digest for provenance verification.
    #[serde(default)]
    pub pinned_version: Option<String>,
    /// Required environment variable names (values come from the environment).
    #[serde(default)]
    pub required_env: Vec<String>,
    /// Capability labels for this preset.
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Timeout in seconds for tool calls.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    /// Whether this preset requires explicit administrator approval.
    #[serde(default = "default_true")]
    pub requires_approval: bool,
    /// Whether this preset is approved for use.
    #[serde(default)]
    pub approved: bool,
}

fn default_true() -> bool {
    true
}

/// A named profile mapping to a set of preset names.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpProfile {
    /// Profile name.
    pub name: String,
    /// Human-readable description.
    pub description: String,
    /// Preset names included in this profile.
    pub presets: Vec<String>,
}

impl McpCatalog {
    /// Load the catalog from a JSON file.
    pub fn load(path: &Path) -> Result<Self, McpError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| McpError::CatalogLoadFailed(format!("{}: {e}", path.display())))?;

        let catalog: McpCatalog = serde_json::from_str(&content)
            .map_err(|e| McpError::CatalogLoadFailed(format!("parse error: {e}")))?;

        catalog.validate()?;
        Ok(catalog)
    }

    /// Validate the catalog structure.
    pub fn validate(&self) -> Result<(), McpError> {
        if self.version != CATALOG_SCHEMA_VERSION {
            return Err(McpError::InvalidCatalogEntry(format!(
                "unsupported catalog version: {}",
                self.version
            )));
        }

        for (key, entry) in &self.presets {
            if key != &entry.name {
                return Err(McpError::InvalidCatalogEntry(format!(
                    "preset key '{key}' does not match entry name '{}'",
                    entry.name
                )));
            }
            entry.validate()?;
        }

        for (key, profile) in &self.profiles {
            if key != &profile.name {
                return Err(McpError::InvalidCatalogEntry(format!(
                    "profile key '{key}' does not match entry name '{}'",
                    profile.name
                )));
            }
            for preset_name in &profile.presets {
                if !self.presets.contains_key(preset_name) {
                    return Err(McpError::InvalidCatalogEntry(format!(
                        "profile '{}' references unknown preset '{preset_name}'",
                        profile.name
                    )));
                }
            }
        }

        Ok(())
    }

    /// Get a preset by name.
    pub fn get_preset(&self, name: &str) -> Option<&McpCatalogEntry> {
        self.presets.get(name)
    }

    /// Get a profile by name.
    pub fn get_profile(&self, name: &str) -> Option<&McpProfile> {
        self.profiles.get(name)
    }

    /// List all approved presets.
    pub fn list_approved_presets(&self) -> Vec<&McpCatalogEntry> {
        self.presets
            .values()
            .filter(|e| e.approved || !e.requires_approval)
            .collect()
    }
}

impl McpCatalogEntry {
    /// Validate a single catalog entry.
    fn validate(&self) -> Result<(), McpError> {
        if self.name.trim().is_empty() {
            return Err(McpError::InvalidCatalogEntry("empty preset name".to_string()));
        }

        match self.transport.as_str() {
            "stdio" => {
                if self.command.is_none() {
                    return Err(McpError::InvalidCatalogEntry(format!(
                        "stdio preset '{}' requires a command",
                        self.name
                    )));
                }
            }
            "http" | "sse" => {
                if self.url.is_none() {
                    return Err(McpError::InvalidCatalogEntry(format!(
                        "{} preset '{}' requires a URL",
                        self.transport, self.name
                    )));
                }
            }
            other => {
                return Err(McpError::InvalidCatalogEntry(format!(
                    "unknown transport '{other}' for preset '{}'",
                    self.name
                )));
            }
        }

        Ok(())
    }

    /// Check if this preset is approved for use.
    pub fn is_approved(&self) -> bool {
        self.approved || !self.requires_approval
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_catalog_passes_validation() {
        let json = r#"{
            "version": 1,
            "presets": {
                "test-server": {
                    "name": "test-server",
                    "description": "A test MCP server",
                    "transport": "stdio",
                    "command": "test-server",
                    "args": ["--stdio"],
                    "approved": true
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

        let catalog: McpCatalog = serde_json::from_str(json).unwrap();
        assert!(catalog.validate().is_ok());
        assert!(catalog.get_preset("test-server").is_some());
        assert!(catalog.get_profile("default").is_some());
    }

    #[test]
    fn invalid_transport_fails_validation() {
        let json = r#"{
            "version": 1,
            "presets": {
                "bad": {
                    "name": "bad",
                    "description": "Bad preset",
                    "transport": "invalid"
                }
            }
        }"#;

        let catalog: McpCatalog = serde_json::from_str(json).unwrap();
        assert!(catalog.validate().is_err());
    }

    #[test]
    fn stdio_without_command_fails() {
        let json = r#"{
            "version": 1,
            "presets": {
                "bad": {
                    "name": "bad",
                    "description": "Bad preset",
                    "transport": "stdio"
                }
            }
        }"#;

        let catalog: McpCatalog = serde_json::from_str(json).unwrap();
        assert!(catalog.validate().is_err());
    }

    #[test]
    fn profile_referencing_unknown_preset_fails() {
        let json = r#"{
            "version": 1,
            "presets": {},
            "profiles": {
                "default": {
                    "name": "default",
                    "description": "Default",
                    "presets": ["nonexistent"]
                }
            }
        }"#;

        let catalog: McpCatalog = serde_json::from_str(json).unwrap();
        assert!(catalog.validate().is_err());
    }
}
