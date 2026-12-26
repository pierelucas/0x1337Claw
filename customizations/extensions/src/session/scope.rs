//! Session scope identification.
//!
//! Uses the same canonical key construction as the existing runtime:
//! `sanitize_session_key` from `zeroclaw_api::session_keys`.

use zeroclaw_api::session_keys::sanitize_session_key;

/// Identifies a conversation session for override persistence.
///
/// Scope is constructed from:
/// - Channel instance (e.g. "telegram")
/// - Chat ID (the conversation identifier)
/// - Agent identity (the agent alias)
///
/// The canonical key is the sanitized form, matching the existing runtime's
/// session key construction.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionScope {
    /// Canonical session key (sanitized).
    key: String,
    /// Original channel name.
    channel: String,
    /// Original chat identifier.
    chat_id: String,
    /// Agent alias.
    agent_alias: String,
}

impl SessionScope {
    /// Create a new session scope.
    pub fn new(channel: &str, chat_id: &str, agent_alias: &str) -> Self {
        let raw_key = format!("{channel}_{chat_id}_{agent_alias}");
        let key = sanitize_session_key(&raw_key);
        Self {
            key,
            channel: channel.to_string(),
            chat_id: chat_id.to_string(),
            agent_alias: agent_alias.to_string(),
        }
    }

    /// Create from an already-canonical key.
    pub fn from_canonical_key(key: &str) -> Self {
        Self {
            key: key.to_string(),
            channel: String::new(),
            chat_id: String::new(),
            agent_alias: String::new(),
        }
    }

    /// The canonical session key used for persistence lookups.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The channel name.
    pub fn channel(&self) -> &str {
        &self.channel
    }

    /// The chat identifier.
    pub fn chat_id(&self) -> &str {
        &self.chat_id
    }

    /// The agent alias.
    pub fn agent_alias(&self) -> &str {
        &self.agent_alias
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_scope_sanitizes_key() {
        let scope = SessionScope::new("telegram", "chat@123", "assistant");
        // @ is replaced with _
        assert!(!scope.key().contains('@'));
        assert!(scope.key().contains("telegram"));
    }

    #[test]
    fn session_scope_preserves_canonical_chars() {
        let scope = SessionScope::new("telegram", "chat-123", "my-agent");
        assert_eq!(scope.key(), "telegram_chat-123_my-agent");
    }

    #[test]
    fn session_scope_from_canonical() {
        let scope = SessionScope::from_canonical_key("telegram_123_assistant");
        assert_eq!(scope.key(), "telegram_123_assistant");
    }
}
