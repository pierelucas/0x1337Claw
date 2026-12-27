//! Extension settings consolidated into the native `config.toml` (R2).
//!
//! These types were previously loaded from a separate
//! `customizations/extensions.toml` file by the `ox1337-extensions` crate.
//! They now live in the native config schema as top-level sections:
//!
//! - `[learning]` — autonomous skill learning and dreaming
//! - `[model_registry]` — model alias defaults and uncensored mode
//! - `[mcp_presets]` — MCP preset catalog path and lazy loading
//! - `[adaptive_memory]` — adaptive-memory extraction settings
//!
//! The section types derive [`Configurable`] so they participate in the
//! native property/secret traversal like every other native section.

use serde::{Deserialize, Serialize};
use ox1337claw_macros::Configurable;

impl crate::schema::Config {
    pub fn validate_native_settings(&self) -> Result<(), ConfigError> {
        self.model_registry.validate()?;
        self.mcp_presets.validate()?;
        self.adaptive_memory.validate()?;
        self.learning.validate()
    }
}

/// Model registry configuration (`[model_registry]` section, Phase 1).
///
/// Distinct from the native `[providers.models.*]` provider profiles: this
/// section carries model alias defaults and uncensored-mode settings.
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "model_registry"]
pub struct ModelsConfig {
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
    #[nested]
    pub uncensored: UncensoredConfig,
}

fn default_true() -> bool {
    true
}

impl Default for ModelsConfig {
    fn default() -> Self {
        Self {
            default_model: None,
            uncensored_default: None,
            strict_routing: default_true(),
            allow_direct_model_ref: default_true(),
            uncensored: UncensoredConfig::default(),
        }
    }
}

impl ModelsConfig {
    fn validate(&self) -> Result<(), ConfigError> {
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

/// Uncensored mode configuration (`[model_registry.uncensored]` section).
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "model_registry.uncensored"]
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

impl Default for UncensoredConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            prompt_profile: default_prompt_profile(),
            private_chats_only: default_true(),
        }
    }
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

/// MCP preset manager configuration (`[mcp_presets]` section, Phase 2).
///
/// Distinct from the native `[mcp]` section (external MCP server
/// connections): this carries the preset catalog path and lazy-loading
/// policy for the preset manager.
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "mcp_presets"]
pub struct McpConfig {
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

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            lazy_loading: default_true(),
            registry: default_registry_path(),
        }
    }
}

impl McpConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        if self.registry.trim().is_empty() {
            return Err(ConfigError::EmptyRegistryPath);
        }
        // Registry path must be relative
        if std::path::Path::new(&self.registry).components().any(|c| {
            !matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        }) {
            return Err(ConfigError::AbsoluteRegistryPath(self.registry.clone()));
        }
        Ok(())
    }
}

/// Adaptive memory configuration (`[adaptive_memory]` section, Phase 3).
///
/// Distinct from the native `[memory]` section (memory backend, retrieval
/// and caching): this carries the adaptive-memory extraction settings.
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "adaptive_memory"]
pub struct MemoryConfig {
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

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            extractor_model: default_extractor_model(),
            max_injected_entries: default_max_injected(),
            min_confidence: default_min_confidence(),
        }
    }
}

impl MemoryConfig {
    fn validate(&self) -> Result<(), ConfigError> {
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
    RESERVED_NAMES.iter().any(|r| r.eq_ignore_ascii_case(name))
}

/// Autonomous skill learning and dreaming configuration (`[learning]` section).
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "learning"]
pub struct LearningConfig {
    /// Start background jobs automatically at daemon startup.
    #[serde(default)]
    pub auto_start: bool,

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
    #[nested]
    pub light: LearningLightConfig,

    /// REM mode configuration (free-time micro-jobs).
    #[serde(default)]
    #[nested]
    pub rem: LearningRemConfig,

    /// Deep mode configuration (nightly window only).
    #[serde(default)]
    #[nested]
    pub deep: LearningDeepConfig,

    /// Security settings for learning operations.
    #[serde(default)]
    #[nested]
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

impl Default for LearningConfig {
    fn default() -> Self {
        Self {
            auto_start: false,
            model: default_learning_model(),
            max_concurrent_jobs: default_max_concurrent_jobs(),
            idle_after_seconds: default_idle_after_seconds(),
            foreground_priority: default_true(),
            max_model_calls_per_hour: default_max_calls_per_hour(),
            max_model_calls_per_day: default_max_calls_per_day(),
            max_input_tokens_per_day: default_max_input_tokens_per_day(),
            max_output_tokens_per_day: default_max_output_tokens_per_day(),
            max_attempts: default_max_attempts(),
            light: LearningLightConfig::default(),
            rem: LearningRemConfig::default(),
            deep: LearningDeepConfig::default(),
            security: LearningSecurityConfig::default(),
        }
    }
}

impl LearningConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.model.trim().is_empty() {
            return Err(ConfigError::EmptyAlias("learning.model"));
        }
        if self.max_concurrent_jobs == 0 || self.max_concurrent_jobs > 8 {
            return Err(ConfigError::InvalidMaxConcurrentJobs(
                self.max_concurrent_jobs,
            ));
        }
        self.light.validate()?;
        self.rem.validate()?;
        self.deep.validate()?;
        Ok(())
    }
}

/// Light mode: deterministic indexing, no LLM required (`[learning.light]`).
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "learning.light"]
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
            return Err(ConfigError::InvalidInterval(
                "learning.light.interval_seconds",
            ));
        }
        Ok(())
    }
}

/// REM mode: free-time micro-jobs with optional utility model (`[learning.rem]`).
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "learning.rem"]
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
            return Err(ConfigError::InvalidInterval(
                "learning.rem.interval_seconds",
            ));
        }
        Ok(())
    }
}

/// Deep mode: nightly window only, bounded consolidation (`[learning.deep]`).
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "learning.deep"]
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
        for (field, value) in [
            ("window_start", &self.window_start),
            ("window_end", &self.window_end),
        ] {
            let parts: Vec<&str> = value.split(':').collect();
            if parts.len() != 2 {
                return Err(ConfigError::InvalidTimeFormat(field, value.clone()));
            }
            let hour: u32 = parts[0]
                .parse()
                .map_err(|_| ConfigError::InvalidTimeFormat(field, value.clone()))?;
            let min: u32 = parts[1]
                .parse()
                .map_err(|_| ConfigError::InvalidTimeFormat(field, value.clone()))?;
            if hour > 23 || min > 59 {
                return Err(ConfigError::InvalidTimeFormat(field, value.clone()));
            }
        }
        Ok(())
    }
}

/// Security settings for learning operations (`[learning.security]`).
#[derive(Debug, Clone, Serialize, Deserialize, Configurable)]
#[cfg_attr(feature = "schema-export", derive(schemars::JsonSchema))]
#[prefix = "learning.security"]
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

/// Configuration validation errors for the consolidated extension settings.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Config;

    #[test]
    fn missing_sections_deserialize_to_serde_defaults() {
        let config: Config = toml::from_str("").expect("empty config parses");
        assert!(!config.learning.auto_start);
        assert_eq!(config.learning.model, "utility");
        assert_eq!(config.learning.max_concurrent_jobs, 1);
        assert_eq!(config.learning.idle_after_seconds, 120);
        assert!(config.learning.foreground_priority);
        assert!(config.learning.light.enabled);
        assert_eq!(config.learning.rem.interval_seconds, 900);
        assert_eq!(config.learning.deep.window_start, "02:00");
        assert_eq!(config.learning.security.approval_mode, "hybrid");

        assert!(config.model_registry.strict_routing);
        assert!(config.model_registry.allow_direct_model_ref);
        assert_eq!(config.model_registry.uncensored.prompt_profile, "standard");
        assert!(config.model_registry.uncensored.private_chats_only);

        assert!(config.mcp_presets.lazy_loading);
        assert_eq!(config.mcp_presets.registry, "mcps/registry.json");

        assert_eq!(config.adaptive_memory.extractor_model, "utility");
        assert_eq!(config.adaptive_memory.max_injected_entries, 8);
        assert_eq!(config.adaptive_memory.min_confidence, 0.75);
    }

    #[test]
    fn config_default_matches_deserialization_defaults() {
        let defaulted = Config::default();
        let parsed: Config = toml::from_str("").expect("empty config parses");
        assert_eq!(defaulted.learning.model, parsed.learning.model);
        assert_eq!(
            defaulted.learning.max_model_calls_per_hour,
            parsed.learning.max_model_calls_per_hour
        );
        assert_eq!(
            defaulted.model_registry.strict_routing,
            parsed.model_registry.strict_routing
        );
        assert_eq!(
            defaulted.model_registry.uncensored.prompt_profile,
            parsed.model_registry.uncensored.prompt_profile
        );
        assert_eq!(defaulted.mcp_presets.registry, parsed.mcp_presets.registry);
        assert_eq!(
            defaulted.mcp_presets.lazy_loading,
            parsed.mcp_presets.lazy_loading
        );
        assert_eq!(
            defaulted.adaptive_memory.extractor_model,
            parsed.adaptive_memory.extractor_model
        );
        assert_eq!(
            defaulted.adaptive_memory.min_confidence,
            parsed.adaptive_memory.min_confidence
        );
    }

    #[test]
    fn sections_parse_from_config_toml_without_colliding_with_native_sections() {
        let toml = r#"
            [mcp]
            enabled = false

            [memory]
            auto_save = false

            [learning]
            auto_start = true
            model = "utility"
            max_concurrent_jobs = 2

            [learning.rem]
            interval_seconds = 60

            [model_registry]

            default_model = "daily"
            strict_routing = false

            [model_registry.uncensored]
            enabled = true
            prompt_profile = "minimal"

            [mcp_presets]

            lazy_loading = false
            registry = "mcps/custom.json"

            [adaptive_memory]

            extractor_model = "utility"
            max_injected_entries = 4
            min_confidence = 0.5
        "#;
        let config: Config = toml::from_str(toml).expect("sections parse");
        // New sections carry their own values …
        assert!(config.learning.auto_start);
        assert_eq!(config.learning.max_concurrent_jobs, 2);
        assert_eq!(config.learning.rem.interval_seconds, 60);

        assert_eq!(
            config.model_registry.default_model.as_deref(),
            Some("daily")
        );
        assert!(!config.model_registry.strict_routing);
        assert!(config.model_registry.uncensored.enabled);
        assert_eq!(config.model_registry.uncensored.prompt_profile, "minimal");

        assert!(!config.mcp_presets.lazy_loading);
        assert_eq!(config.mcp_presets.registry, "mcps/custom.json");

        assert_eq!(config.adaptive_memory.max_injected_entries, 4);
        assert_eq!(config.adaptive_memory.min_confidence, 0.5);
        // … while the native [mcp] / [memory] sections stay independent.
        assert!(!config.mcp.enabled);
        assert!(!config.memory.auto_save);
    }

    #[test]
    fn section_types_roundtrip_through_toml() {
        let learning = LearningConfig {
            auto_start: true,
            model: "utility".to_string(),
            max_concurrent_jobs: 3,
            ..Default::default()
        };
        let serialized = toml::to_string(&learning).expect("learning serializes");
        let parsed: LearningConfig = toml::from_str(&serialized).expect("learning re-parses");
        assert_eq!(parsed.auto_start, learning.auto_start);
        assert_eq!(parsed.model, learning.model);
        assert_eq!(parsed.max_concurrent_jobs, 3);
        assert_eq!(parsed.rem.interval_seconds, learning.rem.interval_seconds);
        assert_eq!(parsed.deep.timezone, learning.deep.timezone);

        let models = ModelsConfig {
            default_model: Some("daily".to_string()),
            ..Default::default()
        };
        let serialized = toml::to_string(&models).expect("models serialize");
        let parsed: ModelsConfig = toml::from_str(&serialized).expect("models re-parse");
        assert_eq!(parsed.default_model.as_deref(), Some("daily"));
        assert!(parsed.strict_routing);
        assert_eq!(parsed.uncensored.prompt_profile, "standard");
    }

    #[test]
    fn prop_paths_resolve_through_native_config() {
        let mut config = Config::default();
        assert_eq!(
            config
                .get_prop("learning.model")
                .expect("learning.model readable"),
            "utility"
        );
        assert_eq!(
            config
                .get_prop("model_registry.strict_routing")
                .expect("strict_routing readable"),
            "true"
        );
        assert_eq!(
            config
                .get_prop("mcp_presets.registry")
                .expect("registry readable"),
            "mcps/registry.json"
        );
        assert_eq!(
            config
                .get_prop("adaptive_memory.min_confidence")
                .expect("min_confidence readable"),
            "0.75"
        );
        config
            .set_prop("learning.max_concurrent_jobs", "3")
            .expect("set max_concurrent_jobs");
        assert_eq!(config.learning.max_concurrent_jobs, 3);
        config
            .set_prop("model_registry.default_model", "daily")
            .expect("set default_model");
        assert_eq!(
            config.model_registry.default_model.as_deref(),
            Some("daily")
        );
        config
            .set_prop("learning.rem.interval_seconds", "60")
            .expect("set nested rem interval");
        assert_eq!(config.learning.rem.interval_seconds, 60);
    }

    #[test]
    fn validate_rejects_malformed_enabled_sections() {
        let learning = LearningConfig {
            auto_start: true,
            model: "  ".to_string(),
            ..Default::default()
        };
        assert!(learning.validate().is_err());

        let mcp = McpConfig {
            registry: "/absolute/path.json".to_string(),
            ..Default::default()
        };
        assert!(mcp.validate().is_err());

        let memory = MemoryConfig {
            min_confidence: 1.5,
            ..Default::default()
        };
        assert!(memory.validate().is_err());

        let models = ModelsConfig {
            default_model: Some("default".to_string()),
            ..Default::default()
        };
        assert!(models.validate().is_err());
    }
}
