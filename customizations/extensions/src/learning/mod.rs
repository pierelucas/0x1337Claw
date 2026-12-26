//! Autonomous skill learning and free-time dreaming (Phase 4).
//!
//! One shared Learning Coordinator inside the extension crate. Reuses
//! Phase 3 storage, session identity, model registry, and memory mutation
//! API. Uses native ZeroClaw skill mutation and audit paths.
//!
//! Learning modes:
//! - Post-turn: bounded evidence from completed tasks
//! - Light: deterministic indexing, no LLM required
//! - REM: free-time micro-jobs with optional utility model
//! - Deep: nightly window only, bounded consolidation

mod budget;
mod commands;
mod coordinator;
mod error;
mod jobs;
mod scheduler;
mod storage;

pub use budget::LearningBudget;
pub use commands::LearningCommandHandler;
pub use coordinator::LearningCoordinator;
pub use error::LearningError;
pub use jobs::{LearningJob, JobKind, JobState};
pub use scheduler::LearningScheduler;
pub use storage::LearningStore;
