//! Model registry — maps aliases to configured provider routes.

use super::error::RegistryError;
use std::collections::HashMap;
use ox1337claw_config::extension_settings::is_reserved_name;
use ox1337claw_config::schema::Config;

/// A resolved model target: provider profile reference + model ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    /// Dotted provider profile reference (e.g. "anthropic.default").
    pub provider_ref: String,
    /// Provider-local model identifier.
    pub model: String,
    /// Optional route-specific API key override.
    pub api_key: Option<String>,
}

/// Model registry mapping aliases to configured routes.
///
/// The registry is built from the existing ZeroClaw `Config` — it does not
/// duplicate provider configuration. Aliases are resolved at use time against
/// the canonical config.
#[derive(Debug, Clone)]
pub struct ModelRegistry {
    /// Alias → route hint mappings (e.g. "daily" → "daily" hint in model_routes).
    alias_to_hint: HashMap<String, String>,
    /// Whether direct `provider/model` references are allowed.
    allow_direct_ref: bool,
}

impl ModelRegistry {
    /// Build a registry from the existing ZeroClaw config.
    ///
    /// Aliases are derived from `[[model_routes]]` hints. The well-known aliases
    /// `daily`, `code`, `utility`, `uncensored` map to their same-named hints.
    pub fn from_config(config: &Config, allow_direct_ref: bool) -> Self {
        let mut alias_to_hint = HashMap::new();

        // Map well-known aliases to their hint names
        for alias in ["daily", "code", "utility", "uncensored"] {
            // Check if a route with this hint exists
            if config
                .model_routes
                .iter()
                .any(|r| r.hint.eq_ignore_ascii_case(alias))
            {
                alias_to_hint.insert(alias.to_string(), alias.to_string());
            }
        }

        // Also map any additional route hints as aliases
        for route in &config.model_routes {
            if !route.hint.is_empty() && !is_reserved_name(&route.hint) {
                alias_to_hint
                    .entry(route.hint.clone())
                    .or_insert_with(|| route.hint.clone());
            }
        }

        Self {
            alias_to_hint,
            allow_direct_ref,
        }
    }

    /// Resolve an alias or direct reference to a provider route.
    ///
    /// Returns the resolved target or an error.
    pub fn resolve(
        &self,
        config: &Config,
        reference: &str,
    ) -> Result<ResolvedTarget, RegistryError> {
        let reference = reference.trim();

        if reference.is_empty() {
            return Err(RegistryError::InvalidModelRef(
                "empty reference".to_string(),
            ));
        }

        if is_reserved_name(reference) {
            return Err(RegistryError::ReservedName(reference.to_string()));
        }

        // Try alias resolution first
        if let Some(hint) = self.alias_to_hint.get(reference) {
            return self.resolve_hint(config, hint);
        }

        // Try direct provider/model reference
        if self.allow_direct_ref && reference.contains('/') {
            return resolve_direct_ref(config, reference);
        }

        // Try matching by route hint directly
        if config
            .model_routes
            .iter()
            .any(|r| r.hint.eq_ignore_ascii_case(reference))
        {
            return self.resolve_hint(config, reference);
        }

        // Try matching by model ID
        if let Some(route) = config
            .model_routes
            .iter()
            .find(|r| r.model.eq_ignore_ascii_case(reference))
        {
            return Ok(ResolvedTarget {
                provider_ref: route.model_provider.clone(),
                model: route.model.clone(),
                api_key: route.api_key.clone(),
            });
        }

        Err(RegistryError::UnknownAlias(reference.to_string()))
    }

    /// Resolve a route hint to its target.
    fn resolve_hint(&self, config: &Config, hint: &str) -> Result<ResolvedTarget, RegistryError> {
        let route = config
            .model_routes
            .iter()
            .find(|r| r.hint.eq_ignore_ascii_case(hint))
            .ok_or_else(|| RegistryError::AliasNotConfigured(hint.to_string()))?;

        // Validate the provider reference exists
        validate_provider_ref(config, &route.model_provider)?;

        Ok(ResolvedTarget {
            provider_ref: route.model_provider.clone(),
            model: route.model.clone(),
            api_key: route.api_key.clone(),
        })
    }

    /// List all available aliases.
    pub fn list_aliases(&self) -> Vec<&str> {
        let mut aliases: Vec<&str> = self.alias_to_hint.keys().map(|s| s.as_str()).collect();
        aliases.sort();
        aliases
    }

    /// Check if an alias exists.
    pub fn has_alias(&self, alias: &str) -> bool {
        self.alias_to_hint.contains_key(alias)
    }
}

/// Resolve a direct `provider/model` reference.
///
/// The provider part can be a dotted profile ref (`anthropic.default`) or a
/// family name (`anthropic`). The model part preserves slashes within model IDs.
fn resolve_direct_ref(config: &Config, reference: &str) -> Result<ResolvedTarget, RegistryError> {
    let (provider_part, model) = reference.split_once('/').ok_or_else(|| {
        RegistryError::InvalidModelRef(format!("expected provider/model, got: {reference}"))
    })?;

    if provider_part.is_empty() || model.is_empty() {
        return Err(RegistryError::InvalidModelRef(reference.to_string()));
    }

    // Resolve provider reference
    let provider_ref = resolve_provider_ref(config, provider_part)?;

    Ok(ResolvedTarget {
        provider_ref,
        model: model.to_string(),
        api_key: None,
    })
}

/// Resolve a provider reference to a dotted `<family>.<alias>` form.
fn resolve_provider_ref(config: &Config, raw: &str) -> Result<String, RegistryError> {
    let raw = raw.trim();

    // Already in dotted form
    if raw.contains('.') {
        validate_provider_ref(config, raw)?;
        return Ok(raw.to_string());
    }

    // Family-only: find the default or first alias for this family
    let mut matches: Vec<String> = config
        .providers
        .models
        .iter_entries()
        .filter(|(family, _, _)| family.eq_ignore_ascii_case(raw))
        .map(|(family, alias, _)| format!("{family}.{alias}"))
        .collect();

    match matches.len() {
        0 => Err(RegistryError::UnknownProvider(raw.to_string())),
        1 => Ok(matches.remove(0)),
        _ => {
            // Prefer "default" alias if present
            if let Some(default) = matches.iter().find(|m| m.ends_with(".default")) {
                return Ok(default.clone());
            }
            Err(RegistryError::AmbiguousRef(format!(
                "{raw} matches: {}",
                matches.join(", ")
            )))
        }
    }
}

/// Validate that a dotted provider reference exists in config.
fn validate_provider_ref(config: &Config, provider_ref: &str) -> Result<(), RegistryError> {
    let (family, alias) = provider_ref.split_once('.').ok_or_else(|| {
        RegistryError::InvalidModelRef(format!(
            "provider ref must be dotted <family>.<alias>, got: {provider_ref}"
        ))
    })?;

    if config.providers.models.find(family, alias).is_none() {
        return Err(RegistryError::ProviderNotFound(provider_ref.to_string()));
    }

    Ok(())
}

/// Resolve a model reference string to a resolved target.
///
/// This is the public entry point for resolution. It handles:
/// - Alias names (e.g. "daily", "code")
/// - Route hints (e.g. "fast", "reasoning")
/// - Direct `provider/model` references (e.g. "anthropic.default/claude-sonnet-4")
/// - Bare model IDs (matched against configured routes)
pub fn resolve_model_ref(
    config: &Config,
    reference: &str,
    allow_direct_ref: bool,
) -> Result<ResolvedTarget, RegistryError> {
    let registry = ModelRegistry::from_config(config, allow_direct_ref);
    registry.resolve(config, reference)
}
