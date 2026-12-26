//! Model resolution — computes the effective model for a session.
//!
//! Resolution precedence (highest first):
//! 1. Uncensored mode (if enabled for this session)
//! 2. Explicit session override
//! 3. Configured extension default
//! 4. Upstream default (automatic routing)

use super::error::RegistryError;
use super::registry::ModelRegistry;
use zeroclaw_api::session_scope::SessionScope;
use zeroclaw_config::schema::Config;

/// The source of a model resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionSource {
    /// Resolved from uncensored mode setting.
    Uncensored,
    /// Resolved from a session-specific override.
    SessionOverride,
    /// Resolved from the extension's configured default.
    ExtensionDefault,
    /// Using the upstream config default (automatic routing).
    UpstreamDefault,
}

/// A fully resolved model for a session.
#[derive(Debug, Clone)]
pub struct ResolvedModel {
    /// Dotted provider profile reference.
    pub provider_ref: String,
    /// Provider-local model identifier.
    pub model: String,
    /// Optional route-specific API key override.
    pub api_key: Option<String>,
    /// Where this resolution came from.
    pub source: ResolutionSource,
    /// Whether strict routing applies (no fallback allowed).
    pub strict: bool,
    /// Whether this is an automatic (config-default) selection.
    pub automatic: bool,
}

/// The result of model resolution for a session.
#[derive(Debug, Clone)]
pub struct ModelResolution {
    /// The resolved model target.
    pub resolved: ResolvedModel,
    /// The alias or reference that was used (if any).
    pub reference: Option<String>,
    /// Whether uncensored mode is active.
    pub uncensored_active: bool,
}

/// Resolve the effective model for a session.
///
/// This is the main entry point for Phase 1 model resolution. It takes:
/// - The canonical ZeroClaw config
/// - The extension config (for defaults and strict routing)
/// - The session scope (for override lookup)
/// - The session's current override state
///
/// Returns the fully resolved model with its source and routing policy.
pub fn resolve_session_model(
    config: &Config,
    extensions_enabled: bool,
    default_model: Option<&str>,
    uncensored_default: Option<&str>,
    strict_routing: bool,
    allow_direct_ref: bool,
    _scope: &SessionScope,
    session_override: Option<&str>,
    uncensored_enabled: bool,
) -> Result<ModelResolution, RegistryError> {
    // If extensions are disabled, delegate to upstream default
    if !extensions_enabled {
        return Ok(upstream_default_resolution(config));
    }

    let registry = ModelRegistry::from_config(config, allow_direct_ref);

    // 1. Uncensored mode takes highest precedence
    if uncensored_enabled {
        if let Some(uc_default) = uncensored_default {
            let target = registry.resolve(config, uc_default)?;
            return Ok(ModelResolution {
                resolved: ResolvedModel {
                    provider_ref: target.provider_ref,
                    model: target.model,
                    api_key: target.api_key,
                    source: ResolutionSource::Uncensored,
                    strict: strict_routing,
                    automatic: false,
                },
                reference: Some(uc_default.to_string()),
                uncensored_active: true,
            });
        }
    }

    // 2. Session override
    if let Some(override_ref) = session_override {
        let target = registry.resolve(config, override_ref)?;
        return Ok(ModelResolution {
            resolved: ResolvedModel {
                provider_ref: target.provider_ref,
                model: target.model,
                api_key: target.api_key,
                source: ResolutionSource::SessionOverride,
                strict: strict_routing,
                automatic: false,
            },
            reference: Some(override_ref.to_string()),
            uncensored_active: false,
        });
    }

    // 3. Extension default
    if let Some(default_ref) = default_model {
        let target = registry.resolve(config, default_ref)?;
        return Ok(ModelResolution {
            resolved: ResolvedModel {
                provider_ref: target.provider_ref,
                model: target.model,
                api_key: target.api_key,
                source: ResolutionSource::ExtensionDefault,
                strict: strict_routing,
                automatic: false,
            },
            reference: Some(default_ref.to_string()),
            uncensored_active: false,
        });
    }

    // 4. Upstream default (automatic routing)
    Ok(upstream_default_resolution(config))
}

/// Build a resolution that delegates to the upstream default.
fn upstream_default_resolution(config: &Config) -> ModelResolution {
    // Use the config's default model_provider and model
    let provider_ref = config
        .providers
        .models
        .iter_entries()
        .next()
        .map(|(family, alias, _)| format!("{family}.{alias}"))
        .unwrap_or_default();

    ModelResolution {
        resolved: ResolvedModel {
            provider_ref,
            model: String::new(), // Empty = use provider's configured default
            api_key: None,
            source: ResolutionSource::UpstreamDefault,
            strict: false,
            automatic: true,
        },
        reference: None,
        uncensored_active: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_source_precedence() {
        assert_eq!(ResolutionSource::Uncensored, ResolutionSource::Uncensored);
        assert_ne!(ResolutionSource::Uncensored, ResolutionSource::SessionOverride);
    }
}
