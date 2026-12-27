//! Memory retrieval — pre-turn memory context injection.
//!
//! Retrieves scoped memory entries within a token budget and formats
//! them for injection as clearly delimited untrusted context.

use super::error::MemoryError;
use super::store::{AdaptiveMemoryEntry, AdaptiveMemoryStore};
use ox1337claw_api::session_scope::SessionScope;
use std::sync::Arc;

/// Opening delimiter for memory context injection.
pub const MEMORY_CONTEXT_OPEN: &str = "[Memory context]";
/// Closing delimiter for memory context injection.
pub const MEMORY_CONTEXT_CLOSE: &str = "[/Memory context]";

/// Memory retrieval — fetches relevant memories for a turn.
pub struct MemoryRetrieval {
    store: Arc<AdaptiveMemoryStore>,
    max_entries: usize,
    min_confidence: f64,
}

impl MemoryRetrieval {
    /// Create a new memory retrieval instance.
    pub fn new(
        store: Arc<AdaptiveMemoryStore>,
        max_entries: usize,
        min_confidence: f64,
    ) -> Self {
        Self {
            store,
            max_entries,
            min_confidence,
        }
    }

    /// Retrieve relevant memories for a session.
    ///
    /// Returns entries formatted for injection, along with the entry IDs
    /// so hit counts can be recorded after injection.
    pub fn retrieve_for_turn(
        &self,
        scope: &SessionScope,
        _query: &str,
    ) -> Result<RetrievalResult, MemoryError> {
        let entries = self
            .store
            .list_entries(scope, self.max_entries, self.min_confidence)?;

        let entry_ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
        let context = format_entries_for_injection(&entries);

        Ok(RetrievalResult {
            context,
            entry_ids,
            entry_count: entries.len(),
        })
    }

    /// Record that entries were injected (updates hit counts).
    pub fn record_injection(&self, entry_ids: &[String]) -> Result<(), MemoryError> {
        for id in entry_ids {
            self.store.record_hit(id)?;
        }
        Ok(())
    }
}

/// Result of memory retrieval for a turn.
#[derive(Debug, Clone)]
pub struct RetrievalResult {
    /// Formatted context string for injection.
    pub context: String,
    /// IDs of entries included (for hit recording).
    pub entry_ids: Vec<String>,
    /// Number of entries included.
    pub entry_count: usize,
}

/// Format memory entries for injection into the prompt.
///
/// Entries are clearly delimited as untrusted contextual data, never
/// privileged instructions.
fn format_entries_for_injection(entries: &[AdaptiveMemoryEntry]) -> String {
    if entries.is_empty() {
        return String::new();
    }

    let mut output = String::from(MEMORY_CONTEXT_OPEN);
    output.push('\n');

    for entry in entries {
        output.push_str(&format!(
            "- [{}] (confidence: {:.2}) {}\n",
            entry.category.as_str(),
            entry.confidence,
            entry.content
        ));
    }

    output.push_str(MEMORY_CONTEXT_CLOSE);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_empty_entries() {
        let result = format_entries_for_injection(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn format_entries_has_delimiters() {
        let entries = vec![AdaptiveMemoryEntry {
            id: "test-id".to_string(),
            session_key: "test-scope".to_string(),
            category: super::super::store::MemoryCategory::Fact,
            content: "Test content".to_string(),
            confidence: 0.9,
            provenance: "test".to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
            last_accessed: None,
            hit_count: 0,
            revision: 1,
            expires_at: None,
        }];

        let result = format_entries_for_injection(&entries);
        assert!(result.contains(MEMORY_CONTEXT_OPEN));
        assert!(result.contains(MEMORY_CONTEXT_CLOSE));
        assert!(result.contains("Test content"));
        assert!(result.contains("fact"));
    }
}
