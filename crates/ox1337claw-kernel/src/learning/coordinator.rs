//! Learning Coordinator — central orchestrator for all learning modes.
//!
//! One shared coordinator in the execution kernel. Reuses Phase 3
//! storage, session identity, model registry, and memory mutation API.

use super::budget::LearningBudget;
use super::error::LearningError;
use super::jobs::JobKind;
use super::scheduler::LearningScheduler;
use super::storage::LearningStore;
use super::utility_client::UtilityClient;
use std::sync::Arc;
use tokio::sync::RwLock;
use ox1337claw_config::extension_settings::LearningConfig;

/// Coordinator state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinatorState {
    Stopped,
    Running,
    Paused,
}

/// The Learning Coordinator — central entry point for all learning operations.
///
/// Owns the canonical `Arc<LearningConfig>` shared with the budget and
/// scheduler so all components resolve policy from the same source.
pub struct LearningCoordinator {
    config: Arc<LearningConfig>,
    store: Arc<LearningStore>,
    budget: Arc<LearningBudget>,
    pub(crate) scheduler: LearningScheduler,
    state: Arc<RwLock<CoordinatorState>>,
}

impl LearningCoordinator {
    /// Create a new learning coordinator.
    pub fn new(config: LearningConfig, store: Arc<LearningStore>) -> Self {
        Self::with_utility_client(config, store, None)
    }

    /// Create a new learning coordinator with an optional utility model client.
    pub fn with_utility_client(
        config: LearningConfig,
        store: Arc<LearningStore>,
        utility_client: Option<Arc<UtilityClient>>,
    ) -> Self {
        let config = Arc::new(config);
        let budget = Arc::new(LearningBudget::new(Arc::clone(&config)));
        let scheduler = LearningScheduler::with_utility_client(
            Arc::clone(&config),
            store.clone(),
            budget.clone(),
            utility_client,
        );
        Self {
            config,
            store,
            budget,
            scheduler,
            state: Arc::new(RwLock::new(CoordinatorState::Stopped)),
        }
    }

    /// Start the learning coordinator and scheduler.
    pub async fn start(&self) -> Result<(), LearningError> {
        let mut state = self.state.write().await;
        if *state != CoordinatorState::Stopped {
            return Err(LearningError::AlreadyRunning);
        }

        // Recover any expired leases from previous runs
        self.store.recover_expired_leases()?;

        self.scheduler.start().await?;
        *state = CoordinatorState::Running;
        Ok(())
    }

    /// Stop the learning coordinator.
    pub async fn stop(&self) -> Result<(), LearningError> {
        let mut state = self.state.write().await;
        if *state == CoordinatorState::Stopped {
            return Ok(());
        }

        self.scheduler.stop().await?;

        *state = CoordinatorState::Stopped;
        Ok(())
    }

    /// Pause background learning (foreground work continues).
    pub async fn pause(&self) -> Result<(), LearningError> {
        let mut state = self.state.write().await;
        if *state != CoordinatorState::Running {
            return Err(LearningError::InvalidOperation("not running".to_string()));
        }
        self.scheduler.stop().await?;
        *state = CoordinatorState::Paused;
        Ok(())
    }

    /// Resume background learning.
    pub async fn resume(&self) -> Result<(), LearningError> {
        let mut state = self.state.write().await;
        if *state != CoordinatorState::Paused {
            return Err(LearningError::InvalidOperation("not paused".to_string()));
        }
        self.scheduler.start().await?;
        *state = CoordinatorState::Running;
        Ok(())
    }

    /// Get current coordinator state.
    pub async fn state(&self) -> CoordinatorState {
        *self.state.read().await
    }

    /// Enqueue a post-turn evidence job.
    pub fn enqueue_post_turn(
        &self,
        scope: &str,
        evidence_hash: &str,
    ) -> Result<i64, LearningError> {
        self.store
            .enqueue_job(JobKind::PostTurn, scope, evidence_hash, 10)
    }

    /// Enqueue a light (deterministic) job.
    pub fn enqueue_light(&self, scope: &str, evidence_hash: &str) -> Result<i64, LearningError> {
        if !self.config.light.enabled {
            return Err(LearningError::NotEnabled);
        }
        self.store
            .enqueue_job(JobKind::Light, scope, evidence_hash, 5)
    }

    /// Enqueue a REM (free-time) job.
    pub fn enqueue_rem(&self, scope: &str, evidence_hash: &str) -> Result<i64, LearningError> {
        if !self.config.rem.enabled {
            return Err(LearningError::NotEnabled);
        }
        self.store
            .enqueue_job(JobKind::Rem, scope, evidence_hash, 3)
    }

    /// Get queue statistics.
    pub fn queue_stats(&self) -> Result<super::storage::QueueStats, LearningError> {
        self.store.queue_stats()
    }

    /// Get budget usage.
    pub fn budget_usage(&self) -> super::budget::BudgetUsage {
        self.budget.usage()
    }

    /// Get the configuration.
    pub fn config(&self) -> &LearningConfig {
        self.config.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_coordinator() -> LearningCoordinator {
        let dir = std::env::temp_dir().join(format!("ox1337-coord-test-{}", uuid::Uuid::new_v4()));
        let store = Arc::new(LearningStore::open(&dir.join("test.sqlite3")).unwrap());
        let config = LearningConfig {
            auto_start: true,
            ..Default::default()
        };
        LearningCoordinator::new(config, store)
    }

    #[tokio::test]
    async fn start_and_stop() {
        let coord = test_coordinator();
        assert_eq!(coord.state().await, CoordinatorState::Stopped);

        coord.start().await.unwrap();
        assert_eq!(coord.state().await, CoordinatorState::Running);

        coord.stop().await.unwrap();
        assert_eq!(coord.state().await, CoordinatorState::Stopped);
    }

    #[tokio::test]
    async fn pause_and_resume() {
        let coord = test_coordinator();
        coord.start().await.unwrap();

        coord.pause().await.unwrap();
        assert_eq!(coord.state().await, CoordinatorState::Paused);

        coord.resume().await.unwrap();
        assert_eq!(coord.state().await, CoordinatorState::Running);

        coord.stop().await.unwrap();
    }

    #[tokio::test]
    async fn double_start_fails() {
        let coord = test_coordinator();
        coord.start().await.unwrap();
        assert!(coord.start().await.is_err());
        coord.stop().await.unwrap();
    }

    #[test]
    fn enqueue_post_turn() {
        let coord = test_coordinator();
        let job_id = coord.enqueue_post_turn("scope1", "hash1").unwrap();
        assert!(job_id > 0);
    }
}
