//! ModelProvider subsystem — re-exported from `ox1337claw-providers`.

pub use ox1337claw_providers::*;

// Keep traits.rs as a file module so its #[cfg(test)] block compiles.
#[path = "traits.rs"]
pub mod traits;
