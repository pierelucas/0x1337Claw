#![allow(
    clippy::to_string_in_format_args,
    clippy::useless_format,
    clippy::manual_inspect
)]
#![recursion_limit = "256"]
#![cfg_attr(not(test), deny(clippy::string_slice))]
//! Agent runtime — orchestration, security, observability, cron, SOP, skills, hardware, and more.

pub use ox1337claw_i18n as i18n;
pub use ox1337claw_infra::cli_input;

pub use ox1337claw_infra::util;
pub use ox1337claw_kernel::identity;
pub use ox1337claw_kernel::live_config_authority;

// Re-export kernel modules from ox1337claw-kernel crate.
// These modules now live in `crates/ox1337claw-kernel`; re-exports here preserve
// existing `ox1337claw_runtime::*` paths so downstream crates and open PRs don't
// churn on move days.
pub use ox1337claw_kernel::agent;
pub mod agent_lifecycle;
pub use ox1337claw_kernel::announcement;
// Re-export approval and security from ox1337claw-security crate.
// The `approval` and `security` modules now live in `crates/ox1337claw-security`;
// re-exports here preserve existing `crate::approval::*` / `crate::security::*`
// paths so internal code and open PRs don't churn on move days.
pub use ox1337claw_config::browse;
pub use ox1337claw_security::approval;

pub mod calendar;
pub mod composition;
pub use ox1337claw_kernel::control_plane;
// Re-export observability from ox1337claw-observability crate.
// The `observability`, `process_stats`, and `cost` modules now live in
// `crates/ox1337claw-observability`; re-exports here preserve the existing
// `crate::observability::*` / `crate::process_stats::*` / `crate::cost::*`
// paths so internal code and open PRs don't churn on move days.
pub use ox1337claw_observability::cost;
pub mod observability {
    pub use ox1337claw_observability::observability::*;

    pub fn create_observer(
        config: &ox1337claw_config::schema::ObservabilityConfig,
    ) -> Box<dyn Observer> {
        create_observer_with_tool_scrubber(config, crate::agent::loop_::scrub_for_export)
    }
}
pub use ox1337claw_observability::process_stats;
pub mod cron;
pub mod daemon;
pub mod doctor;
pub mod enroll;
pub use ox1337claw_infra::health;
pub mod heartbeat;
pub use ox1337claw_kernel::hooks;
pub use ox1337claw_kernel::peers;
pub use ox1337claw_kernel::platform;
pub use ox1337claw_kernel::plugin_runtime;
pub use ox1337claw_kernel::ports;
pub use ox1337claw_providers::integrations;
pub mod quickstart;
pub use ox1337claw_memory::rag;
pub mod relay;
pub mod relay_dashboard;
pub use ox1337claw_infra::restart;
pub mod rpc;
pub use ox1337claw_security::security;
pub use ox1337claw_service as service;
pub mod skills;
pub mod sop;
pub use ox1337claw_kernel::subagent;
pub mod tools;
pub use ox1337claw_tools::verifiable_intent;
pub use ox1337claw_tunnel as tunnel;

pub use ox1337claw_kernel::config_application;
pub use ox1337claw_kernel::{AgentExecutionCapability, LiveConfigAuthority};

/// Register the default `cron`, `skills`, and `sop` runtime ports with `ox1337claw-kernel`.
///
/// Registration is first-wins per port and is intended to be called once during
/// process startup by the composition root (`ox1337claw::composition::install`),
/// or by integration tests exercising full subsystem wiring through `ox1337claw-kernel`.
pub fn install_default_ports() {
    let _ = ox1337claw_kernel::ports::cron::register_cron_port(cron::default_cron_runtime_port());
    let _ =
        ox1337claw_kernel::ports::skills::register_skill_port(skills::default_skill_runtime_port());
    let _ = ox1337claw_kernel::ports::sop::register_sop_port(sop::default_sop_runtime_port());
}

pub use ox1337claw_kernel::native;
