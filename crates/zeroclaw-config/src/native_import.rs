//! Offline conversion of the version-one customization file.
//! The existing config migration owns validation, backups and atomic publication.
use anyhow::{Context, Result, ensure};
use toml::{Table, Value};

pub(crate) fn merge(native: &str, legacy: &str) -> Result<String> {
    let current: Table = toml::from_str(native)?;
    let mut source: Table =
        toml::from_str(legacy).map_err(|_| anyhow::anyhow!("Invalid extensions.toml"))?;
    if let Some(version) = source.remove("schema_version") {
        ensure!(
            version.as_integer() == Some(1),
            "Unsupported extensions.toml schema"
        );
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
            .context("Expected a legacy settings table")?;
        let active = fields
            .remove("enabled")
            .map(|v| v.as_bool().context("Invalid enabled field"))
            .transpose()?
            .unwrap_or(false);
        if old == "learning" {
            ensure!(
                !fields.contains_key("auto_start"),
                "Conflicting learning.auto_start"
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
                "Conflicting config.toml section [{new}]"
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
}
