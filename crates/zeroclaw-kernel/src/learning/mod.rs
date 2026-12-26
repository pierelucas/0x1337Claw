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
mod deep_window;
mod error;
mod evidence;
mod jobs;
mod memory_adapter;
mod scheduler;
mod skill_adapter;
mod storage;
mod utility_client;
mod validation;

pub use budget::LearningBudget;
pub use commands::LearningCommandHandler;
pub use coordinator::LearningCoordinator;
pub use deep_window::{DeepWindow, DeepWindowStatus};
pub use error::LearningError;
pub use evidence::{EvidenceEvent, EvidenceOutcome, EvidencePipeline};
pub use jobs::{JobKind, JobState, LearningJob};
pub use memory_adapter::MemoryAdapter;
pub use scheduler::LearningScheduler;
pub use skill_adapter::SkillAdapter;
pub use storage::LearningStore;
pub use utility_client::{UtilityClient, UtilityResponse};
pub use validation::{ValidatedOperation, validate_model_response};
