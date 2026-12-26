//! Learning commands — `/dreaming` subcommand handler.
//!
//! Reuses the existing command router and authorization.
//! Subcommands: status, on|off, pause|resume, queue, stats, run light|rem

use super::coordinator::{CoordinatorState, LearningCoordinator};
use std::sync::Arc;
use zeroclaw_api::extensions::{
    ExtensionCommandContext, ExtensionCommandHandler, ExtensionCommandResult,
};

/// Command handler for `/dreaming` subcommands.
pub struct LearningCommandHandler {
    coordinator: Arc<LearningCoordinator>,
}

impl LearningCommandHandler {
    /// Create a new learning command handler.
    pub fn new(coordinator: Arc<LearningCoordinator>) -> Self {
        Self { coordinator }
    }

    /// Handle a `/dreaming` command.
    pub async fn handle(&self, ctx: &ExtensionCommandContext) -> ExtensionCommandResult {
        let args = ctx.args.trim();
        let parts: Vec<&str> = args.split_whitespace().collect();

        match parts.first().map(|s| s.to_ascii_lowercase()) {
            None => self.handle_status().await,
            Some(cmd) if cmd == "status" => self.handle_status().await,
            Some(cmd) if cmd == "on" => self.handle_on().await,
            Some(cmd) if cmd == "off" => self.handle_off().await,
            Some(cmd) if cmd == "pause" => self.handle_pause().await,
            Some(cmd) if cmd == "resume" => self.handle_resume().await,
            Some(cmd) if cmd == "queue" => self.handle_queue().await,
            Some(cmd) if cmd == "stats" => self.handle_stats().await,
            Some(cmd) if cmd == "run" => self.handle_run(&parts).await,
            Some(_) => ExtensionCommandResult::Handled(
                "Usage: /dreaming [status|on|off|pause|resume|queue|stats|run light|rem]".to_string(),
            ),
        }
    }

    async fn handle_status(&self) -> ExtensionCommandResult {
        let state = self.coordinator.state().await;
        let stats = self.coordinator.queue_stats();
        let usage = self.coordinator.budget_usage();
        let config = self.coordinator.config();

        let state_str = match state {
            CoordinatorState::Stopped => "stopped",
            CoordinatorState::Running => "running",
            CoordinatorState::Paused => "paused",
        };

        let queue_str = match stats {
            Ok(s) => format!("pending: {}, running: {}, succeeded: {}, failed: {}", s.pending, s.running, s.succeeded, s.failed),
            Err(e) => format!("error: {e}"),
        };

        ExtensionCommandResult::Handled(format!(
            "Dreaming Status:\n  State: {state_str}\n  Queue: {queue_str}\n  Budget: {}/{} calls today, {}/{} input tokens\n  Model: {}\n  Idle after: {}s",
            usage.calls_day,
            config.max_model_calls_per_day,
            usage.input_tokens_day,
            config.max_input_tokens_per_day,
            config.model,
            config.idle_after_seconds,
        ))
    }

    async fn handle_on(&self) -> ExtensionCommandResult {
        match self.coordinator.start().await {
            Ok(()) => ExtensionCommandResult::Handled("Dreaming enabled.".to_string()),
            Err(e) => ExtensionCommandResult::Error(format!("Failed to start: {e}")),
        }
    }

    async fn handle_off(&self) -> ExtensionCommandResult {
        match self.coordinator.stop().await {
            Ok(()) => ExtensionCommandResult::Handled("Dreaming disabled.".to_string()),
            Err(e) => ExtensionCommandResult::Error(format!("Failed to stop: {e}")),
        }
    }

    async fn handle_pause(&self) -> ExtensionCommandResult {
        match self.coordinator.pause().await {
            Ok(()) => ExtensionCommandResult::Handled("Dreaming paused.".to_string()),
            Err(e) => ExtensionCommandResult::Error(format!("Failed to pause: {e}")),
        }
    }

    async fn handle_resume(&self) -> ExtensionCommandResult {
        match self.coordinator.resume().await {
            Ok(()) => ExtensionCommandResult::Handled("Dreaming resumed.".to_string()),
            Err(e) => ExtensionCommandResult::Error(format!("Failed to resume: {e}")),
        }
    }

    async fn handle_queue(&self) -> ExtensionCommandResult {
        match self.coordinator.queue_stats() {
            Ok(stats) => ExtensionCommandResult::Handled(format!(
                "Queue: {} pending, {} running, {} succeeded, {} failed",
                stats.pending, stats.running, stats.succeeded, stats.failed
            )),
            Err(e) => ExtensionCommandResult::Error(format!("Failed to get queue: {e}")),
        }
    }

    async fn handle_stats(&self) -> ExtensionCommandResult {
        let usage = self.coordinator.budget_usage();
        let config = self.coordinator.config();
        ExtensionCommandResult::Handled(format!(
            "Budget Usage:\n  Calls: {}/{} today, {}/{} this hour\n  Input tokens: {}/{}\n  Output tokens: {}/{}",
            usage.calls_day,
            config.max_model_calls_per_day,
            usage.calls_hour,
            config.max_model_calls_per_hour,
            usage.input_tokens_day,
            config.max_input_tokens_per_day,
            usage.output_tokens_day,
            config.max_output_tokens_per_day,
        ))
    }

    async fn handle_run(&self, parts: &[&str]) -> ExtensionCommandResult {
        let Some(mode) = parts.get(1) else {
            return ExtensionCommandResult::Handled(
                "Usage: /dreaming run light|rem".to_string(),
            );
        };

        match mode.to_ascii_lowercase().as_str() {
            "light" => {
                match self.coordinator.enqueue_light("manual", &format!("manual-{}", uuid::Uuid::new_v4())) {
                    Ok(id) => ExtensionCommandResult::Handled(format!("Light job {id} enqueued.")),
                    Err(e) => ExtensionCommandResult::Error(format!("Failed to enqueue: {e}")),
                }
            }
            "rem" => {
                match self.coordinator.enqueue_rem("manual", &format!("manual-{}", uuid::Uuid::new_v4())) {
                    Ok(id) => ExtensionCommandResult::Handled(format!("REM job {id} enqueued.")),
                    Err(e) => ExtensionCommandResult::Error(format!("Failed to enqueue: {e}")),
                }
            }
            _ => ExtensionCommandResult::Handled(
                "Usage: /dreaming run light|rem".to_string(),
            ),
        }
    }
}

impl ExtensionCommandHandler for LearningCommandHandler {
    fn handle_command(
        &self,
        ctx: &ExtensionCommandContext,
        command: &str,
    ) -> ExtensionCommandResult {
        if command != "dreaming" {
            return ExtensionCommandResult::NotHandled;
        }

        // Block on the async handler — this is called from a sync context
        // in the orchestrator. In production, this should be spawned.
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(self.handle(ctx))
        })
    }

    fn handles_command(&self, command: &str) -> bool {
        command == "dreaming"
    }
}
