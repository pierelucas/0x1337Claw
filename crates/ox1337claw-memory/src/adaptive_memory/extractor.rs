//! Memory extractor — asynchronous post-turn memory extraction.
//!
//! Processes queued turns in a bounded background worker. Uses the
//! configured `utility` model alias for extraction. Validates structured
//! JSON operations (ADD, UPDATE, DELETE) against schema and scope.

use super::error::MemoryError;
use super::store::{AdaptiveMemoryStore, MemoryCategory};
use ox1337claw_api::session_scope::SessionScope;
use std::sync::Arc;

/// A memory operation extracted from a turn.
#[derive(Debug, Clone)]
pub enum MemoryOperation {
    /// Add a new memory entry.
    Add {
        category: MemoryCategory,
        content: String,
        confidence: f64,
    },
    /// Update an existing entry (requires ID and revision match).
    Update {
        id: String,
        content: String,
        confidence: f64,
        revision: i64,
    },
    /// Delete an entry (requires explicit confirmation).
    Delete { id: String },
}

/// Memory extractor — processes turns and extracts memory operations.
pub struct MemoryExtractor {
    store: Arc<AdaptiveMemoryStore>,
    min_confidence: f64,
}

impl MemoryExtractor {
    /// Create a new memory extractor.
    pub fn new(store: Arc<AdaptiveMemoryStore>, min_confidence: f64) -> Self {
        Self {
            store,
            min_confidence,
        }
    }

    /// Process a single turn and extract memory operations.
    ///
    /// In a full implementation, this would call the configured utility
    /// model to analyze the turn and produce structured JSON operations.
    /// For now, this is a placeholder that demonstrates the interface.
    pub fn extract_from_turn(
        &self,
        scope: &SessionScope,
        turn_content: &str,
    ) -> Result<Vec<MemoryOperation>, MemoryError> {
        // Placeholder: In production, this calls the utility model with
        // a structured output prompt to extract memory operations.
        // The model output is validated against the schema before applying.

        // For now, return empty (no automatic extraction without model)
        let _ = (scope, turn_content);
        Ok(Vec::new())
    }

    /// Apply a memory operation to the store.
    pub fn apply_operation(
        &self,
        scope: &SessionScope,
        operation: &MemoryOperation,
    ) -> Result<(), MemoryError> {
        match operation {
            MemoryOperation::Add {
                category,
                content,
                confidence,
            } => {
                if *confidence < self.min_confidence {
                    return Err(MemoryError::ConfidenceTooLow(*confidence));
                }
                self.store.store_entry(
                    scope,
                    *category,
                    content,
                    *confidence,
                    "extractor",
                )?;
                Ok(())
            }
            MemoryOperation::Update { .. } => {
                // UPDATE requires existing scoped ID and revision match.
                // Implemented in Phase 3 full implementation.
                Err(MemoryError::InvalidOperation(
                    "UPDATE not yet implemented".to_string(),
                ))
            }
            MemoryOperation::Delete { .. } => {
                // DELETE requires explicit user confirmation.
                // Implemented in Phase 3 full implementation.
                Err(MemoryError::InvalidOperation(
                    "DELETE requires explicit confirmation".to_string(),
                ))
            }
        }
    }

    /// Process pending extraction jobs (bounded).
    pub fn process_pending(&self, limit: usize) -> Result<usize, MemoryError> {
        let pending = self.store.pending_extractions(limit)?;
        let mut processed = 0;

        for job in pending {
            let scope = SessionScope::from_canonical_key(&job.session_key);
            match self.extract_from_turn(&scope, &job.turn_content) {
                Ok(operations) => {
                    for op in &operations {
                        if let Err(e) = self.apply_operation(&scope, op) {
                            tracing::warn!("Failed to apply memory operation: {e}");
                        }
                    }
                    self.store.complete_extraction(job.id, None)?;
                }
                Err(e) => {
                    self.store.complete_extraction(job.id, Some(&e.to_string()))?;
                }
            }
            processed += 1;
        }

        Ok(processed)
    }
}
