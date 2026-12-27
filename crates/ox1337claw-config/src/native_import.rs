//! Offline conversion of the version-one customization file.
//! The existing config migration owns validation, backups and atomic publication.
//!
//! Every known v1 key is handled explicitly. Unknown versions, nested unknown
//! keys and conflicting destinations are rejected with their full key path.
//! Identical values are idempotent. Unrelated comments, unknown native tables
//! and encrypted strings in the destination are preserved untouched.
use anyhow::{Context, Result, ensure};
use toml::{Table, Value};

/// Allowed keys per legacy section, including nested tables. A key path not
/// listed here is rejected with its full dotted path.
///
/// The legacy v1 file uses `enabled` as a parent switch; the native schema
/// uses `auto_start` (learning) or omits the switch entirely (the presence of
/// the section is the opt-in). The `enabled` key is consumed during merge and
/// never appears in the output.
const MODELS_KEYS: &[&str] = &[
    "enabled",
    "default_model",
    "uncensored_default",
    "strict_routing",
    "allow_direct_model_ref",
];
const MODELS_UNCENSORED_KEYS: &[&str] = &["enabled", "prompt_profile", "private_chats_only"];
const MCP_KEYS: &[&str] = &["enabled", "lazy_loading", "registry"];
const MEMORY_KEYS: &[&str] = &[
    "enabled",
    "extractor_model",
    "max_injected_entries",
    "min_confidence",
];
const LEARNING_KEYS: &[&str] = &[
    "enabled",
    "model",
    "max_concurrent_jobs",
    "idle_after_seconds",
    "foreground_priority",
    "max_model_calls_per_hour",
    "max_model_calls_per_day",
    "max_input_tokens_per_day",
    "max_output_tokens_per_day",
    "max_attempts",
];
const LEARNING_LIGHT_KEYS: &[&str] = &[
    "enabled",
    "interval_seconds",
    "max_records",
    "max_runtime_ms",
];
const LEARNING_REM_KEYS: &[&str] = &[
    "enabled",
    "interval_seconds",
    "max_input_tokens",
    "max_output_tokens",
    "timeout_seconds",
    "max_evidence_items",
    "max_mutations",
];
const LEARNING_DEEP_KEYS: &[&str] = &[
    "enabled",
    "timezone",
    "window_start",
    "window_end",
    "max_jobs_per_night",
    "max_input_tokens",
    "max_output_tokens",
    "max_runtime_seconds",
];
const LEARNING_SECURITY_KEYS: &[&str] = &[
    "protect_manual_skills",
    "allow_generated_scripts",
    "approval_mode",
];

/// A nested table schema: (name, allowed_keys). One level of nesting is all
/// the legacy format uses (e.g. `models.uncensored`, `learning.rem`).
type NestedSchema<'a> = &'a [(&'a str, &'a [&'a str])];

/// Validate that every key in `table` is in `allowed`, rejecting unknowns with
/// their full dotted path. Nested tables listed in `nested` are recursed into.
fn validate_keys(table: &Table, allowed: &[&str], nested: NestedSchema<'_>, path: &str) -> Result<()> {
    for (key, value) in table {
        let key_path = if path.is_empty() {
            key.clone()
        } else {
            format!("{path}.{key}")
        };
        if let Some((_, sub_allowed)) = nested.iter().find(|(name, _)| name == key) {
            let sub_table = value
                .as_table()
                .with_context(|| format!("Expected a table at [{key_path}]"))?;
            validate_keys(sub_table, sub_allowed, &[], &key_path)?;
        } else {
            ensure!(
                allowed.contains(&key.as_str()),
                "Unknown legacy key: {key_path}"
            );
        }
    }
    Ok(())
}

/// Nested schema for the `learning` section.
const LEARNING_NESTED: NestedSchema<'static> = &[
    ("light", LEARNING_LIGHT_KEYS),
    ("rem", LEARNING_REM_KEYS),
    ("deep", LEARNING_DEEP_KEYS),
    ("security", LEARNING_SECURITY_KEYS),
];

/// Nested schema for the `models` section.
const MODELS_NESTED: NestedSchema<'static> = &[("uncensored", MODELS_UNCENSORED_KEYS)];

pub(crate) fn merge(native: &str, legacy: &str) -> Result<String> {
    let current: Table = toml::from_str(native)?;
    let mut source: Table =
        toml::from_str(legacy).map_err(|_| anyhow::Error::msg("Invalid extensions.toml"))?;
    if let Some(version) = source.remove("schema_version") {
        ensure!(
            version.as_integer() == Some(1),
            "Unsupported extensions.toml schema_version: expected 1"
        );
    }

    // Validate every known section's keys before transforming anything, so a
    // typo deep in the file is caught with its full path rather than being
    // silently carried into the native config.
    if let Some(Value::Table(models)) = source.get("models") {
        validate_keys(models, MODELS_KEYS, MODELS_NESTED, "models")?;
    }
    if let Some(Value::Table(mcp)) = source.get("mcp") {
        validate_keys(mcp, MCP_KEYS, &[], "mcp")?;
    }
    if let Some(Value::Table(memory)) = source.get("memory") {
        validate_keys(memory, MEMORY_KEYS, &[], "memory")?;
    }
    if let Some(Value::Table(learning)) = source.get("learning") {
        validate_keys(learning, LEARNING_KEYS, LEARNING_NESTED, "learning")?;
    }

    let mut additions = Table::new();
    for (old, new) in [
        ("models", "model_registry"),
        ("mcp", "mcp_presets"),
        ("memory", "adaptive_memory"),
        ("learning", "learning"),
    ] {
        let Some(mut section) = source.remove(old) else {
            continue;
        };
        let fields = section
            .as_table_mut()
            .with_context(|| format!("Expected a legacy settings table at [{old}]"))?;
        let active = fields
            .remove("enabled")
            .map(|v| {
                v.as_bool()
                    .with_context(|| format!("Invalid enabled field at [{old}].enabled"))
            })
            .transpose()?
            .unwrap_or(false);
        if old == "learning" {
            ensure!(
                !fields.contains_key("auto_start"),
                "Conflicting destination: learning.auto_start already set in legacy source"
            );
            fields.insert("auto_start".into(), Value::Boolean(active));
        }
        // A disabled parent must never opt a user into an uncensored profile.
        if old == "models"
            && !active
            && let Some(profile) = fields.get_mut("uncensored")
        {
            profile
                .as_table_mut()
                .context("Expected models.uncensored table")?
                .insert("enabled".into(), Value::Boolean(false));
        }
        if let Some(existing) = current.get(new) {
            ensure!(
                existing == &section,
                "Conflicting destination: config.toml section [{new}] differs from legacy [{old}]"
            );
        } else {
            additions.insert(new.into(), section);
        }
    }
    ensure!(
        source.is_empty(),
        "Unsupported extensions.toml sections: {:?}",
        source.keys().collect::<Vec<_>>()
    );
    if additions.is_empty() {
        return Ok(native.to_owned());
    }
    // Append only new tables. Preserve the original comments and encrypted values.
    Ok(format!("{native}\n{}", toml::to_string(&additions)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_is_repeatable_and_preserves_nested_policy() {
        let legacy = include_str!("../../../customizations/legacy.example.toml");
        let initial = "# keep\nschema_version = 4\n[memory]\nauto_save = false\n";
        let result = merge(initial, legacy).unwrap();
        assert!(result.starts_with(initial));
        assert_eq!(merge(&result, legacy).unwrap(), result);
        let parsed: Table = toml::from_str(&result).unwrap();
        assert_eq!(parsed["learning"]["auto_start"].as_bool(), Some(false));
        assert_eq!(
            parsed["learning"]["security"]["approval_mode"].as_str(),
            Some("hybrid")
        );
        assert_eq!(
            parsed["adaptive_memory"]["max_injected_entries"].as_integer(),
            Some(8)
        );
    }

    #[test]
    fn refuses_ambiguous_or_unknown_input() {
        assert!(
            merge(
                "[learning]\nauto_start = true",
                "[learning]\nenabled = false"
            )
            .is_err()
        );
        assert!(merge("", "schema_version = 2").is_err());
        assert!(merge("", "[other]").is_err());
        assert!(merge("", "[models]\nenabled = 1").is_err());
    }

    #[test]
    fn rejects_unknown_nested_key_with_full_path() {
        let err = merge("", "[learning.rem]\nunknown_field = 1").unwrap_err();
        let msg = format!("{:#}", err);
        assert!(
            msg.contains("learning.rem.unknown_field"),
            "expected full key path, got: {msg}"
        );
    }

    #[test]
    fn rejects_unknown_models_nested_key_with_full_path() {
        let err = merge("", "[models.uncensored]\nbogus = true").unwrap_err();
        let msg = format!("{:#}", err);
        assert!(
            msg.contains("models.uncensored.bogus"),
            "expected full key path, got: {msg}"
        );
    }

    #[test]
    fn rejects_unknown_top_level_key_in_known_section() {
        let err = merge("", "[mcp]\nenabled = false\ntypo_key = 1").unwrap_err();
        let msg = format!("{:#}", err);
        assert!(
            msg.contains("mcp.typo_key"),
            "expected full key path, got: {msg}"
        );
    }

    #[test]
    fn rejects_unknown_learning_deep_key() {
        let err = merge("", "[learning.deep]\ntimezno = \"Europe/Berlin\"").unwrap_err();
        let msg = format!("{:#}", err);
        assert!(
            msg.contains("learning.deep.timezno"),
            "expected full key path, got: {msg}"
        );
    }

    #[test]
    fn accepts_all_known_legacy_keys() {
        let legacy = include_str!("../../../customizations/legacy.example.toml");
        // The full example file must pass validation without errors.
        merge("schema_version = 4\n", legacy).unwrap();
    }

    #[test]
    fn disabled_models_parent_forces_uncensored_off() {
        let legacy = "[models]\nenabled = false\n[models.uncensored]\nenabled = true\n";
        let result = merge("schema_version = 4\n", legacy).unwrap();
        let parsed: Table = toml::from_str(&result).unwrap();
        assert_eq!(
            parsed["model_registry"]["uncensored"]["enabled"].as_bool(),
            Some(false),
            "disabled parent must force uncensored off"
        );
    }

    #[test]
    fn conflict_reports_destination_path() {
        let err = merge(
            "[model_registry]\ndefault_model = \"other\"",
            "[models]\ndefault_model = \"daily\"",
        )
        .unwrap_err();
        let msg = format!("{:#}", err);
        assert!(
            msg.contains("model_registry"),
            "expected destination path in error, got: {msg}"
        );
    }

    #[test]
    fn empty_legacy_is_noop() {
        let native = "schema_version = 4\n";
        assert_eq!(merge(native, "").unwrap(), native);
        assert_eq!(merge(native, "schema_version = 1\n").unwrap(), native);
    }

    #[test]
    fn learning_enabled_maps_to_auto_start() {
        let result = merge("schema_version = 4\n", "[learning]\nenabled = true\n").unwrap();
        let parsed: Table = toml::from_str(&result).unwrap();
        assert_eq!(parsed["learning"]["auto_start"].as_bool(), Some(true));
        // The legacy `enabled` key must not leak into the output.
        assert!(parsed["learning"].get("enabled").is_none());
    }
}
