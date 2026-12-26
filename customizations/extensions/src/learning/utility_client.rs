//! Utility model client — tool-free completion for learning operations.
//!
//! Uses the existing provider factory to create a model provider for the
//! configured utility model alias. Direct completion, not agent loop.
//! No fallback to main model. Missing utility: skip with reason.

use super::error::LearningError;
use zeroclaw_api::model_provider::{ChatMessage, ChatRequest, ModelProvider};
use zeroclaw_config::schema::Config;
use std::sync::Arc;
use std::time::Duration;

/// System prompt for learning operations.
/// Constrains the model to emit strict structured JSON.
const LEARNING_SYSTEM_PROMPT: &str = r#"You are a learning assistant that analyzes completed task evidence and proposes skill or memory improvements.

You MUST respond with ONLY a single JSON object and nothing else. No markdown fences, no commentary.

Allowed operations:
- NOOP: No change needed. Use when evidence doesn't support a mutation.
- CREATE_SKILL: Create a new reusable skill from verified evidence.
- PATCH_SKILL: Improve an existing skill with verified changes.
- ADD_MEMORY: Store a new fact, preference, or workflow.
- UPDATE_MEMORY: Update an existing memory entry.
- MERGE_MEMORY: Merge duplicate memory entries.
- FLAG_CONFLICT: Flag contradictory information for review.
- PROPOSE_ARCHIVE: Suggest archival of outdated content.

Response schema:
{"schema_version":1,"operation":"...","target_id":"...","expected_version":0,"confidence":0.0,"evidence_ids":["..."],"reason":"...","content":"...","category":"fact|preference|workflow|mistake","changes":[{"section":"...","action":"append|prepend|replace|remove","content":"..."}]}

Rules:
- Only propose changes supported by the evidence provided.
- Model confidence is not proof — only verified outcomes support automatic changes.
- Never include secrets, credentials, or personal data in content.
- Keep content concise and generalizable.
- If unsure, respond with NOOP."#;

/// A client for making tool-free completion calls to the utility model.
pub struct UtilityClient {
    provider: Arc<dyn ModelProvider>,
    model: String,
    timeout: Duration,
    max_input_tokens: u64,
    max_output_tokens: u64,
}

impl UtilityClient {
    /// Create a utility client from the ZeroClaw config.
    ///
    /// Resolves the utility model alias through the model registry and
    /// creates a provider using the existing factory.
    pub fn from_config(
        config: &Config,
        model_alias: &str,
        timeout: Duration,
        max_input_tokens: u64,
        max_output_tokens: u64,
    ) -> Result<Self, LearningError> {
        // Resolve the model alias to a provider reference
        let (family, alias, model) = resolve_utility_model(config, model_alias)?;

        // Create the provider using the existing factory
        let provider = zeroclaw_providers::create_model_provider_for_alias(
            config,
            &family,
            &alias,
            None,
            &zeroclaw_providers::ModelProviderRuntimeOptions::default(),
        )
        .map_err(|e| LearningError::UtilityUnavailable(format!("Factory error: {e}")))?;

        Ok(Self {
            provider: Arc::from(provider),
            model,
            timeout,
            max_input_tokens,
            max_output_tokens,
        })
    }

    /// Create a utility client from an existing provider (for testing).
    pub fn from_provider(
        provider: Arc<dyn ModelProvider>,
        model: String,
        timeout: Duration,
        max_input_tokens: u64,
        max_output_tokens: u64,
    ) -> Self {
        Self {
            provider,
            model,
            timeout,
            max_input_tokens,
            max_output_tokens,
        }
    }

    /// Make a tool-free completion call.
    ///
    /// Returns the raw text response. The caller is responsible for
    /// validating the JSON structure.
    pub async fn complete(&self, user_message: &str) -> Result<UtilityResponse, LearningError> {
        let messages = vec![
            ChatMessage::system(LEARNING_SYSTEM_PROMPT),
            ChatMessage::user(user_message),
        ];

        let request = ChatRequest::new(&messages);

        let response = tokio::time::timeout(
            self.timeout,
            self.provider.chat(request, &self.model, Some(0.0)),
        )
        .await
        .map_err(|_| LearningError::UtilityUnavailable("Request timed out".to_string()))?
        .map_err(|e| LearningError::UtilityUnavailable(format!("Provider error: {e}")))?;

        let text = response.text_or_empty().to_string();
        let usage = response.usage.map(|u| TokenUsage {
            input_tokens: u.input_tokens.unwrap_or(0),
            output_tokens: u.output_tokens.unwrap_or(0),
        });

        Ok(UtilityResponse { text, usage })
    }

    /// Get the model identifier.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Get the max input tokens configured.
    pub fn max_input_tokens(&self) -> u64 {
        self.max_input_tokens
    }

    /// Get the max output tokens configured.
    pub fn max_output_tokens(&self) -> u64 {
        self.max_output_tokens
    }
}

/// Response from a utility model call.
#[derive(Debug, Clone)]
pub struct UtilityResponse {
    /// Raw text response (expected to be JSON).
    pub text: String,
    /// Token usage if reported by the provider.
    pub usage: Option<TokenUsage>,
}

/// Token usage from a model call.
#[derive(Debug, Clone)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

/// Resolve the utility model alias to (family, alias, model_id).
fn resolve_utility_model(
    config: &Config,
    model_alias: &str,
) -> Result<(String, String, String), LearningError> {
    // First, check if it's a model route hint
    for route in &config.model_routes {
        if route.hint.eq_ignore_ascii_case(model_alias) {
            // Parse the dotted provider reference
            let (family, alias) = route.model_provider.split_once('.').ok_or_else(|| {
                LearningError::UtilityUnavailable(format!(
                    "Invalid provider ref: {}",
                    route.model_provider
                ))
            })?;
            return Ok((
                family.to_string(),
                alias.to_string(),
                route.model.clone(),
            ));
        }
    }

    // Try to find a provider with this alias
    for (family, alias, profile) in config.providers.models.iter_entries() {
        if alias.eq_ignore_ascii_case(model_alias) {
            let model = profile.model.clone().unwrap_or_else(|| "default".to_string());
            return Ok((family.to_string(), alias.to_string(), model));
        }
    }

    Err(LearningError::UtilityUnavailable(format!(
        "Utility model alias not found: {model_alias}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_prompt_constrains_output() {
        assert!(LEARNING_SYSTEM_PROMPT.contains("ONLY a single JSON object"));
        assert!(LEARNING_SYSTEM_PROMPT.contains("NOOP"));
        assert!(LEARNING_SYSTEM_PROMPT.contains("No markdown fences"));
    }
}
