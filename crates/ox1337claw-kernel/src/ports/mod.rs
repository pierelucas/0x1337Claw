//! Narrow kernel-owned port traits and shared data contracts.
//!
//! These ports decouple `agent/`, core `tools/`, and `composition` from
//! optional domain subsystems (`cron`, `skills`, `sop`) so that
//! `ox1337claw-kernel` can be extracted below those subsystems without reverse
//! dependencies.

pub mod cron;
pub mod skills;
pub mod sop;
