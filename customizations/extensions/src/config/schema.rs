//! Extension configuration schema.
//!
//! Source of truth: this file defines the canonical config structure.
//! The example at `extensions.example.toml` mirrors this schema.

use serde::{Deserialize, Serialize};

/// Root extension configuration. Loaded from `customizations/extensions.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExtensionsConfig {
    /// Config schema version for migration support.
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,

    /// Model registry and Telegram switching (Phase 1).
    #[serde(default)]
    pub models: ModelsConfig,

    /// MCP preset manager (Phase 2).
    #[serde(default)]
    pub mcp: McpConfig,

    /// Adaptive memory (Phase 3).
    #[serde(default)]
    pub memory: MemoryConfig,
}

fn default_schema_version() -> u32 {
    1
}

impl ExtensionsConfig {
    /// Returns true if any extension is enabled.
    pub fn any_enabled(&self) -> bool {
        self.models.enabled || self.mcp.enabled || self.memory.enabled
    }

    /// Validate the configuration. Returns an error for malformed enabled config.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.schema_version != 1 {
            return Err(ConfigError::UnsupportedSchemaVersion(self.schema_version));
        }
        self.models.validate()?;
        self.mcp.validate()?;
        self.memory.validate()?;
        Ok(())
    }
}

/// Model registry configuration (Phase 1).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelsConfig {
    /// Enable the model registry extension.
    #[serde(default)]
    pub enabled: bool,

    /// Default model alias when no override is set.
    #[serde(default)]
    pub default_model: Option<String>,

    /// Default model alias for uncensored mode.
    #[serde(default)]
    pub uncensored_default: Option<String>,

    /// When true, strict routing prevents any fallback from the selected model.
    #[serde(default = "default_true")]
    pub strict_routing: bool,

    /// Allow direct `provider/model` references (not just aliases).
    #[serde(default = "default_true")]
    pub allow_direct_model_ref: bool,

    /// Uncensored mode settings.
    #[serde(default)]
    pub uncensored: UncensoredConfig,
}

fn default_true() -> bool {
    true
}

impl ModelsConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if !self.enabled {
            return Ok(());
        }
        // Validate that default_model is a non-empty string if set
        if let Some(ref default) = self.default_model {
            if default.trim().is_empty() {
                return Err(ConfigError::EmptyAlias("models.default_model"));
            }
            if is_reserved_name(default) {
                return Err(ConfigError::ReservedName(default.clone()));
            }
        }
        if let Some(ref uc_default) = self.uncensored_default {
            if uc_default.trim().is_empty() {
                return Err(ConfigError::EmptyAlias("models.uncensored_default"));
            }
            if is_reserved_name(uc_default) {
                return Err(ConfigError::ReservedName(uc_default.clone()));
            }
        }
        self.uncensored.validate()?;
        Ok(())
    }
}

/// Uncensored mode configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UncensoredConfig {
    /// Enable uncensored mode toggle.
    #[serde(default)]
    pub enabled: bool,

    /// Prompt profile: "standard" or "minimal".
    #[serde(default = "default_prompt_profile")]
    pub prompt_profile: String,

    /// Restrict uncensored mode to private chats only.
    #[serde(default = "default_true")]
    pub private_chats_only: bool,
}

fn default_prompt_profile() -> String {
    "standard".to_string()
}

impl UncensoredConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if !self.enabled {
            return Ok(());
        }
        match self.prompt_profile.as_str() {
            "standard" | "minimal" => Ok(()),
            other => Err(ConfigError::InvalidPromptProfile(other.to_string())),
        }
    }
}

/// MCP preset manager configuration (Phase 2).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpConfig {
    /// Enable the MCP preset manager.
    #[serde(default)]
    pub enabled: bool,

    /// Lazy-load MCP servers on first use.
    #[serde(default = "default_true")]
    pub lazy_loading: bool,

    /// Path to the MCP registry catalog (relative to config dir).
    #[serde(default = "default_registry_path")]
    pub registry: String,
}

fn default_registry_path() -> String {
    "mcps/registry.json".to_string()
}

impl McpConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if !self.enabled {
            return Ok(());
        }
        if self.registry.trim().is_empty() {
            return Err(ConfigError::EmptyRegistryPath);
        }
        // Registry path must be relative
        if std::path::Path::new(&self.registry).is_absolute() {
            return Err(ConfigError::AbsoluteRegistryPath(self.registry.clone()));
        }
        Ok(())
    }
}

/// Adaptive memory configuration (Phase 3).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryConfig {
    /// Enable adaptive memory.
    #[serde(default)]
    pub enabled: bool,

    /// Model alias used for memory extraction.
    #[serde(default = "default_extractor_model")]
    pub extractor_model: String,

    /// Maximum memory entries injected per turn.
    #[serde(default = "default_max_injected")]
    pub max_injected_entries: usize,

    /// Minimum confidence threshold for injection (0.0-1.0).
    #[serde(default = "default_min_confidence")]
    pub min_confidence: f64,
}

fn default_extractor_model() -> String {
    "utility".to_string()
}

fn default_max_injected() -> usize {
    8
}

fn default_min_confidence() -> f64 {
    0.75
}

impl MemoryConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if !self.enabled {
            return Ok(());
        }
        if self.extractor_model.trim().is_empty() {
            return Err(ConfigError::EmptyAlias("memory.extractor_model"));
        }
        if self.max_injected_entries == 0 || self.max_injected_entries > 64 {
            return Err(ConfigError::InvalidMaxInjected(self.max_injected_entries));
        }
        if !(0.0..=1.0).contains(&self.min_confidence) {
            return Err(ConfigError::InvalidConfidence(self.min_confidence));
        }
        Ok(())
    }
}

/// Reserved names that cannot be used as model aliases.
pub const RESERVED_NAMES: &[&str] = &["default", "auto", "on", "off", "none", "null"];

/// Check if a name is reserved.
pub fn is_reserved_name(name: &str) -> bool {
    RESERVED_NAMES
        .iter()
        .any(|r| r.eq_ignore_ascii_case(name))
}

/// Configuration validation errors.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("unsupported schema version: {0}")]
    UnsupportedSchemaVersion(u32),

    #[error("empty alias in {0}")]
    EmptyAlias(&'static str),

    #[error("reserved name cannot be used as alias: {0}")]
    ReservedName(String),

    #[error("invalid prompt profile: {0} (expected 'standard' or 'minimal')")]
    InvalidPromptProfile(String),

    #[error("empty MCP registry path")]
    EmptyRegistryPath,

    #[error("MCP registry path must be relative: {0}")]
    AbsoluteRegistryPath(String),

    #[error("invalid max_injected_entries: {0} (expected 1-64)")]
    InvalidMaxInjected(usize),

    #[error("invalid min_confidence: {0} (expected 0.0-1.0)")]
    InvalidConfidence(f64),
}
