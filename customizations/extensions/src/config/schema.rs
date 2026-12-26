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

    /// Autonomous skill learning and dreaming (Phase 4).
    #[serde(default)]
    pub learning: LearningConfig,
}

fn default_schema_version() -> u32 {
    1
}

impl ExtensionsConfig {
    /// Returns true if any extension is enabled.
    pub fn any_enabled(&self) -> bool {
        self.models.enabled || self.mcp.enabled || self.memory.enabled || self.learning.enabled
    }

    /// Validate the configuration. Returns an error for malformed enabled config.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.schema_version != 1 {
            return Err(ConfigError::UnsupportedSchemaVersion(self.schema_version));
        }
        self.models.validate()?;
        self.mcp.validate()?;
        self.memory.validate()?;
        self.learning.validate()?;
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

/// Autonomous skill learning and dreaming configuration (Phase 4).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LearningConfig {
    /// Enable the learning system.
    #[serde(default)]
    pub enabled: bool,

    /// Model alias used for model-dependent learning operations.
    #[serde(default = "default_learning_model")]
    pub model: String,

    /// Maximum concurrent learning jobs.
    #[serde(default = "default_max_concurrent_jobs")]
    pub max_concurrent_jobs: usize,

    /// Seconds of idle time before background work is admitted.
    #[serde(default = "default_idle_after_seconds")]
    pub idle_after_seconds: u64,

    /// Whether foreground work takes priority over background learning.
    #[serde(default = "default_true")]
    pub foreground_priority: bool,

    /// Maximum model calls per hour across all learning modes.
    #[serde(default = "default_max_calls_per_hour")]
    pub max_model_calls_per_hour: u32,

    /// Maximum model calls per day across all learning modes.
    #[serde(default = "default_max_calls_per_day")]
    pub max_model_calls_per_day: u32,

    /// Maximum input tokens per day.
    #[serde(default = "default_max_input_tokens_per_day")]
    pub max_input_tokens_per_day: u64,

    /// Maximum output tokens per day.
    #[serde(default = "default_max_output_tokens_per_day")]
    pub max_output_tokens_per_day: u64,

    /// Maximum attempts per job before marking as failed.
    #[serde(default = "default_max_attempts")]
    pub max_attempts: u32,

    /// Light mode configuration (deterministic, no LLM).
    #[serde(default)]
    pub light: LearningLightConfig,

    /// REM mode configuration (free-time micro-jobs).
    #[serde(default)]
    pub rem: LearningRemConfig,

    /// Deep mode configuration (nightly window only).
    #[serde(default)]
    pub deep: LearningDeepConfig,

    /// Security settings for learning operations.
    #[serde(default)]
    pub security: LearningSecurityConfig,
}

fn default_learning_model() -> String {
    "utility".to_string()
}
fn default_max_concurrent_jobs() -> usize {
    1
}
fn default_idle_after_seconds() -> u64 {
    120
}
fn default_max_calls_per_hour() -> u32 {
    4
}
fn default_max_calls_per_day() -> u32 {
    24
}
fn default_max_input_tokens_per_day() -> u64 {
    24000
}
fn default_max_output_tokens_per_day() -> u64 {
    6000
}
fn default_max_attempts() -> u32 {
    2
}

impl LearningConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !self.enabled {
            return Ok(());
        }
        if self.model.trim().is_empty() {
            return Err(ConfigError::EmptyAlias("learning.model"));
        }
        if self.max_concurrent_jobs == 0 || self.max_concurrent_jobs > 8 {
            return Err(ConfigError::InvalidMaxConcurrentJobs(self.max_concurrent_jobs));
        }
        self.light.validate()?;
        self.rem.validate()?;
        self.deep.validate()?;
        Ok(())
    }
}

/// Light mode: deterministic indexing, no LLM required.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningLightConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_light_interval")]
    pub interval_seconds: u64,
    #[serde(default = "default_light_max_records")]
    pub max_records: usize,
    #[serde(default = "default_light_max_runtime_ms")]
    pub max_runtime_ms: u64,
}

fn default_light_interval() -> u64 {
    300
}
fn default_light_max_records() -> usize {
    20
}
fn default_light_max_runtime_ms() -> u64 {
    250
}

impl Default for LearningLightConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_seconds: default_light_interval(),
            max_records: default_light_max_records(),
            max_runtime_ms: default_light_max_runtime_ms(),
        }
    }
}

impl LearningLightConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if self.enabled && self.interval_seconds == 0 {
            return Err(ConfigError::InvalidInterval("learning.light.interval_seconds"));
        }
        Ok(())
    }
}

/// REM mode: free-time micro-jobs with optional utility model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningRemConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_rem_interval")]
    pub interval_seconds: u64,
    #[serde(default = "default_rem_max_input_tokens")]
    pub max_input_tokens: u64,
    #[serde(default = "default_rem_max_output_tokens")]
    pub max_output_tokens: u64,
    #[serde(default = "default_rem_timeout")]
    pub timeout_seconds: u64,
    #[serde(default = "default_rem_max_evidence")]
    pub max_evidence_items: usize,
    #[serde(default = "default_rem_max_mutations")]
    pub max_mutations: usize,
}

fn default_rem_interval() -> u64 {
    900
}
fn default_rem_max_input_tokens() -> u64 {
    1500
}
fn default_rem_max_output_tokens() -> u64 {
    350
}
fn default_rem_timeout() -> u64 {
    20
}
fn default_rem_max_evidence() -> usize {
    5
}
fn default_rem_max_mutations() -> usize {
    1
}

impl Default for LearningRemConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_seconds: default_rem_interval(),
            max_input_tokens: default_rem_max_input_tokens(),
            max_output_tokens: default_rem_max_output_tokens(),
            timeout_seconds: default_rem_timeout(),
            max_evidence_items: default_rem_max_evidence(),
            max_mutations: default_rem_max_mutations(),
        }
    }
}

impl LearningRemConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if self.enabled && self.interval_seconds == 0 {
            return Err(ConfigError::InvalidInterval("learning.rem.interval_seconds"));
        }
        Ok(())
    }
}

/// Deep mode: nightly window only, bounded consolidation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningDeepConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_deep_timezone")]
    pub timezone: String,
    #[serde(default = "default_deep_window_start")]
    pub window_start: String,
    #[serde(default = "default_deep_window_end")]
    pub window_end: String,
    #[serde(default = "default_deep_max_jobs")]
    pub max_jobs_per_night: usize,
    #[serde(default = "default_deep_max_input_tokens")]
    pub max_input_tokens: u64,
    #[serde(default = "default_deep_max_output_tokens")]
    pub max_output_tokens: u64,
    #[serde(default = "default_deep_max_runtime")]
    pub max_runtime_seconds: u64,
}

fn default_deep_timezone() -> String {
    "Europe/Berlin".to_string()
}
fn default_deep_window_start() -> String {
    "02:00".to_string()
}
fn default_deep_window_end() -> String {
    "05:00".to_string()
}
fn default_deep_max_jobs() -> usize {
    8
}
fn default_deep_max_input_tokens() -> u64 {
    2500
}
fn default_deep_max_output_tokens() -> u64 {
    500
}
fn default_deep_max_runtime() -> u64 {
    180
}

impl Default for LearningDeepConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            timezone: default_deep_timezone(),
            window_start: default_deep_window_start(),
            window_end: default_deep_window_end(),
            max_jobs_per_night: default_deep_max_jobs(),
            max_input_tokens: default_deep_max_input_tokens(),
            max_output_tokens: default_deep_max_output_tokens(),
            max_runtime_seconds: default_deep_max_runtime(),
        }
    }
}

impl LearningDeepConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if !self.enabled {
            return Ok(());
        }
        // Validate time format HH:MM
        for (field, value) in [("window_start", &self.window_start), ("window_end", &self.window_end)] {
            let parts: Vec<&str> = value.split(':').collect();
            if parts.len() != 2 {
                return Err(ConfigError::InvalidTimeFormat(field, value.clone()));
            }
            let hour: u32 = parts[0].parse().map_err(|_| ConfigError::InvalidTimeFormat(field, value.clone()))?;
            let min: u32 = parts[1].parse().map_err(|_| ConfigError::InvalidTimeFormat(field, value.clone()))?;
            if hour > 23 || min > 59 {
                return Err(ConfigError::InvalidTimeFormat(field, value.clone()));
            }
        }
        Ok(())
    }
}

/// Security settings for learning operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningSecurityConfig {
    /// Protect manually-authored skills from automatic modification.
    #[serde(default = "default_true")]
    pub protect_manual_skills: bool,
    /// Allow generated skills to include scripts.
    #[serde(default)]
    pub allow_generated_scripts: bool,
    /// Approval mode: "auto", "hybrid", or "manual".
    #[serde(default = "default_approval_mode")]
    pub approval_mode: String,
}

fn default_approval_mode() -> String {
    "hybrid".to_string()
}

impl Default for LearningSecurityConfig {
    fn default() -> Self {
        Self {
            protect_manual_skills: true,
            allow_generated_scripts: false,
            approval_mode: default_approval_mode(),
        }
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

    #[error("invalid max_concurrent_jobs: {0} (expected 1-8)")]
    InvalidMaxConcurrentJobs(usize),

    #[error("invalid interval for {0}: must be > 0")]
    InvalidInterval(&'static str),

    #[error("invalid time format for {0}: '{1}' (expected HH:MM)")]
    InvalidTimeFormat(&'static str, String),
}
