//! Learning Scheduler — foreground-aware background job processor.
//!
//! Tracks active foreground turns and only admits background work when
//! the system has been idle for the configured interval. Foreground
//! arrival immediately closes background admission and signals cancellation.

use super::budget::LearningBudget;
use super::deep_window::{DeepWindow, DeepWindowStatus};
use super::error::LearningError;
use super::jobs::JobKind;
use super::storage::LearningStore;
use crate::config::schema::LearningConfig;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tokio::task::JoinHandle;

/// Scheduler state shared across tasks.
struct SchedulerInner {
    config: LearningConfig,
    store: Arc<LearningStore>,
    budget: Arc<LearningBudget>,
    deep_window: DeepWindow,
    /// Whether foreground work is currently active.
    foreground_active: AtomicBool,
    /// Monotonic counter of last foreground activity (seconds since epoch).
    last_foreground_at: AtomicU64,
    /// Cancellation token for the scheduler loop.
    cancelled: AtomicBool,
    /// Night ID for the current deep session (prevents duplicate nightly runs).
    current_night_id: AtomicU64,
}

/// The learning scheduler — processes background jobs when idle.
pub struct LearningScheduler {
    inner: Arc<SchedulerInner>,
    handle: Arc<RwLock<Option<JoinHandle<()>>>>,
}

impl LearningScheduler {
    /// Create a new scheduler.
    pub fn new(
        config: LearningConfig,
        store: Arc<LearningStore>,
        budget: Arc<LearningBudget>,
    ) -> Self {
        let deep_window = DeepWindow::new(
            &config.deep.timezone,
            &config.deep.window_start,
            &config.deep.window_end,
            config.deep.enabled,
        )
        .unwrap_or_else(|_| {
            // Fallback to UTC with disabled deep mode on invalid config
            DeepWindow::new("UTC", "02:00", "05:00", false)
                .expect("UTC timezone is always valid")
        });

        Self {
            inner: Arc::new(SchedulerInner {
                config,
                store,
                budget,
                deep_window,
                foreground_active: AtomicBool::new(false),
                last_foreground_at: AtomicU64::new(0),
                cancelled: AtomicBool::new(false),
                current_night_id: AtomicU64::new(0),
            }),
            handle: Arc::new(RwLock::new(None)),
        }
    }

    /// Start the scheduler loop.
    pub async fn start(&self) -> Result<(), LearningError> {
        let mut handle = self.handle.write().await;
        if handle.is_some() {
            return Err(LearningError::AlreadyRunning);
        }

        self.inner.cancelled.store(false, Ordering::SeqCst);
        let inner = Arc::clone(&self.inner);

        *handle = Some(tokio::spawn(async move {
            scheduler_loop(inner).await;
        }));

        Ok(())
    }

    /// Stop the scheduler loop.
    pub async fn stop(&self) -> Result<(), LearningError> {
        self.inner.cancelled.store(true, Ordering::SeqCst);

        if let Some(handle) = self.handle.write().await.take() {
            handle.abort();
        }
        Ok(())
    }

    /// Notify that foreground work has started.
    /// Immediately closes background admission.
    pub fn notify_foreground_start(&self) {
        self.inner.foreground_active.store(true, Ordering::SeqCst);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.inner.last_foreground_at.store(now, Ordering::SeqCst);
    }

    /// Notify that foreground work has ended.
    pub fn notify_foreground_end(&self) {
        self.inner.foreground_active.store(false, Ordering::SeqCst);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.inner.last_foreground_at.store(now, Ordering::SeqCst);
    }

    /// Check if the system is idle (no foreground work for configured interval).
    pub fn is_idle(&self) -> bool {
        if self.inner.foreground_active.load(Ordering::SeqCst) {
            return false;
        }

        let last = self.inner.last_foreground_at.load(Ordering::SeqCst);
        if last == 0 {
            return true; // No foreground work ever recorded
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        now.saturating_sub(last) >= self.inner.config.idle_after_seconds
    }
}

/// Main scheduler loop — runs until cancelled.
async fn scheduler_loop(inner: Arc<SchedulerInner>) {
    let light_interval = Duration::from_secs(inner.config.light.interval_seconds.max(1));
    let rem_interval = Duration::from_secs(inner.config.rem.interval_seconds.max(1));
    // Check deep window every minute
    let deep_interval = Duration::from_secs(60);

    let mut light_timer = tokio::time::interval(light_interval);
    let mut rem_timer = tokio::time::interval(rem_interval);
    let mut deep_timer = tokio::time::interval(deep_interval);

    loop {
        if inner.cancelled.load(Ordering::SeqCst) {
            break;
        }

        tokio::select! {
            _ = light_timer.tick() => {
                if inner.config.light.enabled && is_idle(&inner) {
                    process_light_jobs(&inner).await;
                }
            }
            _ = rem_timer.tick() => {
                if inner.config.rem.enabled && is_idle(&inner) {
                    process_rem_jobs(&inner).await;
                }
            }
            _ = deep_timer.tick() => {
                if inner.config.deep.enabled && is_idle(&inner) {
                    process_deep_jobs(&inner).await;
                }
            }
        }
    }
}

/// Process deep jobs — only inside the configured nightly window.
async fn process_deep_jobs(inner: &SchedulerInner) {
    let now = chrono::Utc::now();
    let status = inner.deep_window.check(now);

    let night_id = match status {
        DeepWindowStatus::Inside { night_id } => night_id,
        DeepWindowStatus::Outside { .. } | DeepWindowStatus::Disabled => return,
    };

    // Check if we already processed this night
    let night_hash = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        night_id.hash(&mut hasher);
        hasher.finish()
    };

    let last_night = inner.current_night_id.load(Ordering::SeqCst);
    if last_night == night_hash {
        return; // Already processed this night
    }

    // Check nightly job cap
    let Ok(jobs) = inner.store.pending_jobs(inner.config.deep.max_jobs_per_night) else {
        return;
    };

    let deep_jobs: Vec<_> = jobs
        .into_iter()
        .filter(|j| j.kind == JobKind::Deep)
        .take(inner.config.deep.max_jobs_per_night)
        .collect();

    if deep_jobs.is_empty() {
        return;
    }

    // Mark this night as processed
    inner.current_night_id.store(night_hash, Ordering::SeqCst);

    for job in deep_jobs {
        if inner.cancelled.load(Ordering::SeqCst) || !is_idle(inner) {
            break;
        }

        // Re-check window before each job (window may have ended)
        let status = inner.deep_window.check(chrono::Utc::now());
        if !matches!(status, DeepWindowStatus::Inside { .. }) {
            break;
        }

        // Check budget
        if inner
            .budget
            .check_call_allowed(
                inner.config.deep.max_input_tokens,
                inner.config.deep.max_output_tokens,
            )
            .is_err()
        {
            break;
        }

        let lease_owner = format!("deep-{}", job.id);
        if let Ok(true) =
            inner
                .store
                .claim_job(job.id, &lease_owner, inner.config.deep.max_runtime_seconds)
        {
            let _ = inner.budget.reserve(
                inner.config.deep.max_input_tokens,
                inner.config.deep.max_output_tokens,
            );

            // In production: call utility model with deep operations
            // (consolidate, merge, review, organize, flag, promote, archive)
            let _ = inner.store.complete_job(job.id, "deep_completed");
        }
    }
}

/// Check if the system is idle based on scheduler inner state.
fn is_idle(inner: &SchedulerInner) -> bool {
    if inner.foreground_active.load(Ordering::SeqCst) {
        return false;
    }

    let last = inner.last_foreground_at.load(Ordering::SeqCst);
    if last == 0 {
        return true;
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    now.saturating_sub(last) >= inner.config.idle_after_seconds
}

/// Process pending light jobs (deterministic, no LLM).
async fn process_light_jobs(inner: &SchedulerInner) {
    let Ok(jobs) = inner.store.pending_jobs(inner.config.light.max_records) else {
        return;
    };

    for job in jobs {
        if inner.cancelled.load(Ordering::SeqCst) || !is_idle(inner) {
            break;
        }

        if job.kind != JobKind::Light {
            continue;
        }

        let lease_owner = format!("light-{}", job.id);
        if let Ok(true) = inner.store.claim_job(job.id, &lease_owner, 30) {
            // Light jobs are deterministic — just mark as succeeded
            // In a full implementation, this would do indexing, dedup, etc.
            let _ = inner.store.complete_job(job.id, "light_completed");
        }
    }
}

/// Process pending REM jobs (optional utility model).
///
/// In production, this would:
/// 1. Select one new evidence cluster
/// 2. Retrieve relevant memory and skills lazily
/// 3. Reserve budget
/// 4. Call utility model once (tool-free completion)
/// 5. Validate response with strict JSON schema
/// 6. Apply at most one mutation or stage review
/// 7. Checkpoint
///
/// NOOP is success. No new evidence means no call.
/// Missing utility: skip model jobs with reason, deterministic light continues.
async fn process_rem_jobs(inner: &SchedulerInner) {
    let Ok(jobs) = inner.store.pending_jobs(inner.config.rem.max_evidence_items) else {
        return;
    };

    for job in jobs {
        if inner.cancelled.load(Ordering::SeqCst) || !is_idle(inner) {
            break;
        }

        if job.kind != JobKind::Rem {
            continue;
        }

        // Check budget before processing
        if inner
            .budget
            .check_call_allowed(inner.config.rem.max_input_tokens, inner.config.rem.max_output_tokens)
            .is_err()
        {
            break;
        }

        let lease_owner = format!("rem-{}", job.id);
        if let Ok(true) = inner.store.claim_job(job.id, &lease_owner, inner.config.rem.timeout_seconds) {
            // Reserve budget
            if inner.budget.reserve(
                inner.config.rem.max_input_tokens,
                inner.config.rem.max_output_tokens,
            ).is_err() {
                let _ = inner.store.fail_job(job.id, "budget_exhausted");
                continue;
            }

            // In production: call utility model via provider registry
            // For now: validate a NOOP response as the default safe action
            let noop_response = r#"{"schema_version":1,"operation":"NOOP"}"#;
            match super::validation::validate_model_response(noop_response) {
                Ok(super::validation::ValidatedOperation::Noop) => {
                    let _ = inner.store.complete_job(job.id, "rem_noop");
                }
                Ok(_) => {
                    // Non-NOOP operations require full adapter integration
                    let _ = inner.store.complete_job(job.id, "rem_staged");
                }
                Err(e) => {
                    let _ = inner.store.fail_job(job.id, &format!("validation: {e}"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_scheduler() -> LearningScheduler {
        let dir = std::env::temp_dir().join(format!("ox1337-sched-test-{}", uuid::Uuid::new_v4()));
        let store = Arc::new(LearningStore::open(&dir.join("test.sqlite3")).unwrap());
        let config = LearningConfig {
            enabled: true,
            idle_after_seconds: 0, // Always idle for testing
            ..Default::default()
        };
        let budget = Arc::new(LearningBudget::new(config.clone()));
        LearningScheduler::new(config, store, budget)
    }

    #[tokio::test]
    async fn start_and_stop() {
        let scheduler = test_scheduler();
        scheduler.start().await.unwrap();
        scheduler.stop().await.unwrap();
    }

    #[test]
    fn foreground_blocks_idle() {
        let scheduler = test_scheduler();
        scheduler.notify_foreground_start();
        assert!(!scheduler.is_idle());
        scheduler.notify_foreground_end();
        // With idle_after_seconds=0, should be idle immediately after
        assert!(scheduler.is_idle());
    }

    #[tokio::test]
    async fn double_start_fails() {
        let scheduler = test_scheduler();
        scheduler.start().await.unwrap();
        assert!(scheduler.start().await.is_err());
        scheduler.stop().await.unwrap();
    }
}
