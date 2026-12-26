//! Session scope — identifies a conversation for override persistence.
//!
//! Reuses the existing `zeroclaw_api::session_keys` sanitization to ensure
//! consistent key construction across the runtime, persistence, and memory.

mod scope;

pub use scope::SessionScope;
