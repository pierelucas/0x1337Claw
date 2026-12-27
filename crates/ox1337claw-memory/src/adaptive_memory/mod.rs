//! Adaptive memory — post-turn memory extraction with scoped FTS5 retrieval.
//!
//! Extends the existing `ox1337claw-memory` SQLite backend rather than
//! duplicating it. Adds:
//! - Confidence scoring and provenance tracking
//! - Asynchronous post-turn extraction worker
//! - `/memory` and `/forget` commands
//! - Scoped retrieval with token budgeting
//!
//! The existing `SqliteMemory` backend already provides FTS5 with BM25
//! ranking, session-scoped retrieval, and principal isolation.

mod error;
mod extractor;
mod retrieval;
pub mod store;

pub use error::MemoryError;
pub use extractor::MemoryExtractor;
pub use retrieval::MemoryRetrieval;
pub use store::{AdaptiveMemoryStore, MemoryCategory};
