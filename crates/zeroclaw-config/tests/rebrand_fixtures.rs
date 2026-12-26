//! Shared fixture builders for rebrand baseline and migration tests.
//!
//! Three installation scenarios are covered:
//! - `empty`: a fresh installation root with no state.
//! - `legacy_v1`: a V1-era configuration with no native sections.
//! - `partially_migrated`: a V4 configuration that still carries legacy
//!   V1 keys alongside native sections, plus seeded state directories.
//!
//! All data is synthetic. No real credentials, chat logs or user data.

use std::path::{Path, PathBuf};

/// A synthetic V1-era configuration body. Uses placeholder values only.
pub const LEGACY_V1_CONFIG: &str = r#"
api_key = "sk-test-fixture-not-a-real-key"
api_url = "https://api.example.invalid"
default_provider = "openai"
default_model = "gpt-4o-mini"
default_temperature = 0.5
provider_timeout_secs = 90
provider_max_tokens = 4096
locale = "en"

[model_providers.openai]
name = "openai"
base_url = "https://api.openai.com"
wire_api = "chat_completions"

[model_providers.anthropic]
name = "anthropic"
base_url = "https://api.anthropic.com"

[[model_routes]]
pattern = "^gpt-4o"
provider = "openai"
model = "gpt-4o"
"#;

/// A synthetic partially-migrated configuration: V4 schema version with
/// native sections present but legacy V1 keys still at the top level.
pub const PARTIALLY_MIGRATED_CONFIG: &str = r#"
schema_version = 4

# Legacy V1 keys that should have been folded into native sections.
api_key = "sk-test-fixture-not-a-real-key"
default_provider = "openai"
default_model = "gpt-4o-mini"

[model_providers.openai]
name = "openai"
base_url = "https://api.openai.com"
wire_api = "chat_completions"

[model_providers.anthropic]
name = "anthropic"
base_url = "https://api.anthropic.com"

[model_registry]
default_alias = "default"

[model_registry.aliases.default]
provider = "openai"
model = "gpt-4o-mini"

[model_registry.aliases.fast]
provider = "anthropic"
model = "claude-haiku"

[adaptive_memory]
enabled = true
extraction_model_alias = "fast"

[learning]
auto_start = false

[mcp]
enabled = false
"#;

/// Builder for synthetic installation roots used across rebrand tests.
pub struct FixtureRoot {
    root: PathBuf,
}

impl FixtureRoot {
    /// Create an empty installation root inside `base`.
    pub fn empty(base: &Path, name: &str) -> Self {
        let root = base.join(name);
        std::fs::create_dir_all(&root).expect("create empty fixture root");
        Self { root }
    }

    /// Create a legacy V1 installation: only `config.toml` with V1 keys.
    pub fn legacy_v1(base: &Path, name: &str) -> Self {
        let root = base.join(name);
        std::fs::create_dir_all(&root).expect("create legacy fixture root");
        std::fs::write(root.join("config.toml"), LEGACY_V1_CONFIG)
            .expect("write legacy v1 config");
        Self { root }
    }

    /// Create a partially migrated installation: V4 config with legacy
    /// leftovers, plus seeded data directories.
    pub fn partially_migrated(base: &Path, name: &str) -> Self {
        let root = base.join(name);
        std::fs::create_dir_all(&root).expect("create partial fixture root");
        std::fs::write(root.join("config.toml"), PARTIALLY_MIGRATED_CONFIG)
            .expect("write partially migrated config");

        // Seed data directory layout matching the target contract.
        let data = root.join("data");
        std::fs::create_dir_all(data.join("memory")).expect("create memory dir");
        std::fs::create_dir_all(data.join("sessions")).expect("create sessions dir");
        std::fs::create_dir_all(data.join("skills")).expect("create skills dir");

        // Two agents sharing an identical chat ID (scope-collision fixture).
        let agents = root.join("agents");
        for alias in ["alpha", "beta"] {
            let ws = agents.join(alias).join("workspace");
            std::fs::create_dir_all(&ws).expect("create agent workspace");
            std::fs::write(ws.join("SHARED_CHAT_ID"), "chat-12345\n")
                .expect("write shared chat id marker");
        }

        // A manually edited skill (not learned, not imported).
        let skill_dir = data.join("skills").join("manual-skill");
        std::fs::create_dir_all(&skill_dir).expect("create manual skill dir");
        std::fs::write(skill_dir.join("SKILL.md"), "# Manual Skill\n\nHand-written.\n")
            .expect("write manual skill");

        Self { root }
    }

    /// The root path of this fixture.
    pub fn path(&self) -> &Path {
        &self.root
    }

    /// The config.toml path inside this fixture.
    pub fn config_path(&self) -> PathBuf {
        self.root.join("config.toml")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_root_has_no_config() {
        let tmp = std::env::temp_dir().join("ox1337-fixture-empty-test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create temp base");
        let fixture = FixtureRoot::empty(&tmp, "install");
        assert!(fixture.path().exists());
        assert!(!fixture.config_path().exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn legacy_v1_root_has_v1_config() {
        let tmp = std::env::temp_dir().join("ox1337-fixture-v1-test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create temp base");
        let fixture = FixtureRoot::legacy_v1(&tmp, "install");
        let content = std::fs::read_to_string(fixture.config_path()).expect("read config");
        assert!(content.contains("api_key"));
        assert!(!content.contains("schema_version"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn partially_migrated_root_has_v4_and_legacy_keys() {
        let tmp = std::env::temp_dir().join("ox1337-fixture-partial-test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create temp base");
        let fixture = FixtureRoot::partially_migrated(&tmp, "install");
        let content = std::fs::read_to_string(fixture.config_path()).expect("read config");
        assert!(content.contains("schema_version = 4"));
        assert!(content.contains("api_key")); // legacy leftover
        assert!(content.contains("[model_registry]")); // native section
        // Two agents with identical chat IDs.
        let alpha = fixture.path().join("agents/alpha/workspace/SHARED_CHAT_ID");
        let beta = fixture.path().join("agents/beta/workspace/SHARED_CHAT_ID");
        assert!(alpha.exists());
        assert!(beta.exists());
        let a = std::fs::read_to_string(&alpha).expect("read alpha chat id");
        let b = std::fs::read_to_string(&beta).expect("read beta chat id");
        assert_eq!(a, b, "both agents share the same chat ID");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
