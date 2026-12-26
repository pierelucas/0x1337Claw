//! Extension persistence — SQLite-backed store for session overrides.
//!
//! Uses the existing `rusqlite` dependency (already in the workspace via
//! `ox1337claw-memory` and `ox1337claw-infra`). The database lives at
//! `customizations/extensions.sqlite3` relative to the ZeroClaw data directory.
//!
//! Migration 001 creates `session_model_overrides` for Phase 1.
//! Future phases add their own migrations (002, 003, ...).

mod migrations;
mod store;

pub use store::ExtensionsStore;
pub use store::SessionModelOverride;
