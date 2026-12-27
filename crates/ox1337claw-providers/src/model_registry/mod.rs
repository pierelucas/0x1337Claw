//! Model registry — named aliases mapping to configured provider routes.
//!
//! Maps `daily`, `code`, `utility`, `uncensored` to existing configured
//! model routes/provider profiles. Resolution precedence:
//! 1. Uncensored mode (if enabled)
//! 2. Explicit session override
//! 3. Configured default
//! 4. Upstream default (automatic routing)

mod error;
mod registry;
mod resolver;

pub use error::RegistryError;
pub use registry::{ModelRegistry, ResolvedTarget, resolve_model_ref};
pub use resolver::{ModelResolution, ResolutionSource, ResolvedModel, resolve_session_model};
