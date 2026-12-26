//! MCP manager errors.

/// Errors from MCP manager operations.
#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("MCP preset not found: {0}")]
    PresetNotFound(String),

    #[error("MCP profile not found: {0}")]
    ProfileNotFound(String),

    #[error("invalid catalog entry: {0}")]
    InvalidCatalogEntry(String),

    #[error("catalog load failed: {0}")]
    CatalogLoadFailed(String),

    #[error("preset activation failed: {0}")]
    ActivationFailed(String),

    #[error("preset is not approved for use")]
    NotApproved,
}
