//! Compatibility re-export of `ox1337claw_kernel::composition`.

pub use ox1337claw_kernel::composition::*;

#[cfg(all(test, unix))]
mod supplied_only_traps;
