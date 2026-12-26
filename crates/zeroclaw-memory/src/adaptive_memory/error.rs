//! Adaptive memory errors.

/// Errors from adaptive memory operations.
#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("memory entry not found: {0}")]
    EntryNotFound(String),

    #[error("invalid memory operation: {0}")]
    InvalidOperation(String),

    #[error("extraction failed: {0}")]
    ExtractionFailed(String),

    #[error("scope violation: cannot access another session's memory")]
    ScopeViolation,

    #[error("confidence threshold not met: {0}")]
    ConfidenceTooLow(f64),

    #[error("storage error: {0}")]
    StorageError(String),
}
