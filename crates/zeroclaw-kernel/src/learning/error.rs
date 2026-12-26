//! Learning system errors.

/// Errors from learning operations.
#[derive(Debug, thiserror::Error)]
pub enum LearningError {
    #[error("learning is not enabled")]
    NotEnabled,

    #[error("job not found: {0}")]
    JobNotFound(i64),

    #[error("budget exhausted: {0}")]
    BudgetExhausted(String),

    #[error("utility model unavailable: {0}")]
    UtilityUnavailable(String),

    #[error("foreground work active — background admission closed")]
    ForegroundActive,

    #[error("outside deep window: {0}")]
    OutsideDeepWindow(String),

    #[error("storage error: {0}")]
    StorageError(String),

    #[error("invalid operation: {0}")]
    InvalidOperation(String),

    #[error("skill mutation rejected: {0}")]
    MutationRejected(String),

    #[error("scheduler already running")]
    AlreadyRunning,
}
