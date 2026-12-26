//! Model registry errors.

/// Errors from model registry operations.
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("unknown model alias: {0}")]
    UnknownAlias(String),

    #[error("reserved name cannot be used: {0}")]
    ReservedName(String),

    #[error("invalid model reference: {0}")]
    InvalidModelRef(String),

    #[error("unknown provider: {0}")]
    UnknownProvider(String),

    #[error("ambiguous model reference: {0}")]
    AmbiguousRef(String),

    #[error("direct model references are disabled")]
    DirectRefDisabled,

    #[error("model alias not configured: {0}")]
    AliasNotConfigured(String),

    #[error("provider profile not found: {0}")]
    ProviderNotFound(String),
}
