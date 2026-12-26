#![allow(
    clippy::to_string_in_format_args,
    clippy::useless_format,
    clippy::manual_inspect
)]
#![cfg_attr(not(test), deny(clippy::string_slice))]
//! Core ZeroClaw kernel: agent loop, runtime composition, control plane,
//! live config authority, hooks, identity, peers, subagent orchestration,
//! narrow subsystem ports, and core agent-callable tools.

pub use ox1337claw_i18n as i18n;
pub use ox1337claw_infra::cli_input;
pub use ox1337claw_infra::util;
pub use ox1337claw_memory::rag;
pub use ox1337claw_observability::cost;
pub use ox1337claw_observability::observability;
pub use ox1337claw_observability::process_stats;
pub use ox1337claw_security::approval;
pub use ox1337claw_security::security;
pub use ox1337claw_service as service;
pub use ox1337claw_tools::verifiable_intent;

pub mod agent;
pub mod announcement;
pub mod composition;
pub mod config_application;
pub mod control_plane;
pub mod hooks;
pub mod identity;
pub mod live_config_authority;
pub mod peers;
pub mod platform;
pub mod plugin_runtime;
#[cfg(feature = "plugins-wasm")]
pub(crate) mod plugin_state;
pub mod ports;
pub mod subagent;
pub mod tools;

pub use live_config_authority::{AgentExecutionCapability, LiveConfigAuthority};

pub mod learning;
pub mod native;
