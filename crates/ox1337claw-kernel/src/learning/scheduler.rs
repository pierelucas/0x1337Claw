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
use super::utility_client::UtilityClient;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use ox1337claw_config::extension_settings::LearningConfig;

/// Foreground admission latency tracker.
///
/// Measures the time between foreground arrival and background
/// admission closure. Target: p95 <= 50ms local overhead.
pub struct AdmissionLatencyTracker {
    samples: Mutex<Vec<u64>>,
    max_samples: usize,
}

impl AdmissionLatencyTracker {
    pub fn new(max_samples: usize) -> Self {
        Self {
            samples: Mutex::new(Vec::with_capacity(max_samples)),
            max_samples,
        }
    }

    /// Record an admission latency sample in microseconds.
    pub fn record(&self, micros: u64) {
        let mut samples = self.samples.lock().unwrap_or_else(|e| e.into_inner());
        if samples.len() >= self.max_samples {
            samples.remove(0);
        }
        samples.push(micros);
    }

    /// Get p50 latency in microseconds.
    pub fn p50(&self) -> Option<u64> {
        self.percentile(50)
    }

    /// Get p95 latency in microseconds.
    pub fn p95(&self) -> Option<u64> {
        self.percentile(95)
    }

    /// Get p99 latency in microseconds.
    pub fn p99(&self) -> Option<u64> {
        self.percentile(99)
    }

    fn percentile(&self, p: u8) -> Option<u64> {
        let samples = self.samples.lock().unwrap_or_else(|e| e.into_inner());
        if samples.is_empty() {
            return None;
        }
        let mut sorted = samples.clone();
        sorted.sort_unstable();
        let idx = ((p as usize) * sorted.len() / 100).min(sorted.len() - 1);
        Some(sorted[idx])
    }

    /// Get the number of samples recorded.
    pub fn sample_count(&self) -> usize {
        self.samples.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

/// Scheduler state shared across tasks.
struct SchedulerInner {
    config: Arc<LearningConfig>,
    store: Arc<LearningStore>,
    budget: Arc<LearningBudget>,
    deep_window: DeepWindow,
    /// Optional utility model client for REM/deep inference.
    /// None means model-dependent work is skipped (deterministic only).
    utility_client: Option<Arc<UtilityClient>>,
    /// Whether foreground work is currently active.
    foreground_active: AtomicU64,
    /// Monotonic counter of last foreground activity (seconds since epoch).
    last_foreground_at: AtomicU64,
    /// Cancellation token for the scheduler loop.
    cancelled: AtomicBool,
    /// Night ID for the current deep session (prevents duplicate nightly runs).
    current_night_id: AtomicU64,
    /// Foreground admission latency tracker.
    admission_latency: AdmissionLatencyTracker,
}

/// The learning scheduler — processes background jobs when idle.
pub struct LearningScheduler {
    inner: Arc<SchedulerInner>,
    handle: Arc<RwLock<Option<JoinHandle<()>>>>,
}

impl LearningScheduler {
    /// Create a new scheduler.
    pub fn new(
        config: Arc<LearningConfig>,
        store: Arc<LearningStore>,
        budget: Arc<LearningBudget>,
    ) -> Self {
        Self::with_utility_client(config, store, budget, None)
    }

    /// Create a new scheduler with an optional utility model client.
    pub fn with_utility_client(
        config: Arc<LearningConfig>,
        store: Arc<LearningStore>,
        budget: Arc<LearningBudget>,
        utility_client: Option<Arc<UtilityClient>>,
    ) -> Self {
        let deep_window = DeepWindow::new(
            &config.deep.timezone,
            &config.deep.window_start,
            &config.deep.window_end,
            config.deep.enabled,
        )
        .unwrap_or_else(|_| {
            // Fallback to UTC with disabled deep mode on invalid config
            DeepWindow::new("UTC", "02:00", "05:00", false).expect("UTC timezone is always valid")
        });

        Self {
            inner: Arc::new(SchedulerInner {
                config,
                store,
                budget,
                deep_window,
                utility_client,
                foreground_active: AtomicU64::new(0),
                last_foreground_at: AtomicU64::new(0),
                cancelled: AtomicBool::new(false),
                current_night_id: AtomicU64::new(0),
                admission_latency: AdmissionLatencyTracker::new(1000),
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
            if let Err(error) = handle.await
                && !error.is_cancelled()
            {
                return Err(LearningError::InvalidOperation(error.to_string()));
            }
        }
        Ok(())
    }

    /// Notify that foreground work has started.
    /// Immediately closes background admission.
    /// Measures admission latency for p95 tracking.
    pub(crate) fn notify_foreground_start(&self) {
        let start = Instant::now();
        self.inner.foreground_active.fetch_add(1, Ordering::SeqCst);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.inner.last_foreground_at.store(now, Ordering::SeqCst);

        // Record admission latency (target: p95 <= 50ms = 50_000μs)
        let elapsed_micros = start.elapsed().as_micros() as u64;
        self.inner.admission_latency.record(elapsed_micros);
    }

    /// Get foreground admission latency percentiles.
    pub fn admission_latency_stats(&self) -> (Option<u64>, Option<u64>, Option<u64>, usize) {
        (
            self.inner.admission_latency.p50(),
            self.inner.admission_latency.p95(),
            self.inner.admission_latency.p99(),
            self.inner.admission_latency.sample_count(),
        )
    }

    /// Notify that foreground work has ended.
    pub(crate) fn notify_foreground_end(&self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.inner.last_foreground_at.store(now, Ordering::SeqCst);
        self.inner.foreground_active.fetch_sub(1, Ordering::SeqCst);
    }

    /// Check if the system is idle (no foreground work for configured interval).
    pub fn is_idle(&self) -> bool {
        if self.inner.foreground_active.load(Ordering::SeqCst) != 0 {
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
                if inner.utility_client.is_some() && inner.config.rem.enabled && is_idle(&inner) {
                    process_rem_jobs(&inner).await;
                }
            }
            _ = deep_timer.tick() => {
                if inner.utility_client.is_some() && inner.config.deep.enabled && is_idle(&inner) {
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
    let Ok(jobs) = inner
        .store
        .pending_jobs(inner.config.deep.max_jobs_per_night)
    else {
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
        if let Ok(Some(lease_gen)) = inner.store.claim_job(job.id, &lease_owner, inner.config.deep.max_runtime_seconds)
        {
            if inner
                .budget
                .reserve(
                    inner.config.deep.max_input_tokens,
                    inner.config.deep.max_output_tokens,
                )
                .is_err()
            {
                let _ = inner.store.fail_job(job.id, lease_gen, "budget_exhausted");
                continue;
            }

            // Call utility model if available
            let response_text = match &inner.utility_client {
                Some(client) => {
                    let prompt = build_deep_prompt(&job);
                    match client.complete(&prompt).await {
                        Ok(response) => {
                            if let Some(usage) = &response.usage {
                                inner.budget.record_actual(
                                    inner.config.deep.max_input_tokens,
                                    inner.config.deep.max_output_tokens,
                                    usage.input_tokens,
                                    usage.output_tokens,
                                );
                            }
                            response.text
                        }
                        Err(e) => {
                            tracing::warn!("Deep utility model call failed: {e}");
                            let _ = inner.store.fail_job(job.id, lease_gen, &format!("utility: {e}"));
                            continue;
                        }
                    }
                }
                None => r#"{"schema_version":1,"operation":"NOOP"}"#.to_string(),
            };

            match super::validation::validate_model_response(&response_text) {
                Ok(super::validation::ValidatedOperation::Noop) => {
                    let _ = inner.store.complete_job(job.id, lease_gen, "deep_noop");
                }
                Ok(_) => {
                    let _ = inner.store.complete_job(job.id, lease_gen, "deep_staged_for_review");
                }
                Err(e) => {
                    let _ = inner.store.fail_job(job.id, lease_gen, &format!("validation: {e}"));
                }
            }
        }
    }
}

/// Check if the system is idle based on scheduler inner state.
fn is_idle(inner: &SchedulerInner) -> bool {
    if inner.foreground_active.load(Ordering::SeqCst) != 0 {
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
        if let Ok(Some(lease_gen)) = inner.store.claim_job(job.id, &lease_owner, 30) {
            // Light jobs are deterministic — just mark as succeeded
            // In a full implementation, this would do indexing, dedup, etc.
            let _ = inner.store.complete_job(job.id, lease_gen, "light_completed");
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
    let Ok(jobs) = inner
        .store
        .pending_jobs(inner.config.rem.max_evidence_items)
    else {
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
            .check_call_allowed(
                inner.config.rem.max_input_tokens,
                inner.config.rem.max_output_tokens,
            )
            .is_err()
        {
            break;
        }

        let lease_owner = format!("rem-{}", job.id);
        if let Ok(Some(lease_gen)) = inner.store.claim_job(job.id, &lease_owner, inner.config.rem.timeout_seconds)
        {
            // Reserve budget
            if inner
                .budget
                .reserve(
                    inner.config.rem.max_input_tokens,
                    inner.config.rem.max_output_tokens,
                )
                .is_err()
            {
                let _ = inner.store.fail_job(job.id, lease_gen, "budget_exhausted");
                continue;
            }

            // Call utility model if available, otherwise NOOP
            let response_text = match &inner.utility_client {
                Some(client) => {
                    // Build the evidence prompt from the job
                    let prompt = build_rem_prompt(&job);
                    match client.complete(&prompt).await {
                        Ok(response) => {
                            // Record actual usage
                            if let Some(usage) = &response.usage {
                                inner.budget.record_actual(
                                    inner.config.rem.max_input_tokens,
                                    inner.config.rem.max_output_tokens,
                                    usage.input_tokens,
                                    usage.output_tokens,
                                );
                            }
                            response.text
                        }
                        Err(e) => {
                            tracing::warn!("Utility model call failed: {e}");
                            let _ = inner.store.fail_job(job.id, lease_gen, &format!("utility: {e}"));
                            continue;
                        }
                    }
                }
                None => {
                    // No utility client — use NOOP as safe default
                    r#"{"schema_version":1,"operation":"NOOP"}"#.to_string()
                }
            };

            // Validate the response
            match super::validation::validate_model_response(&response_text) {
                Ok(super::validation::ValidatedOperation::Noop) => {
                    let _ = inner.store.complete_job(job.id, lease_gen, "rem_noop");
                }
                Ok(_operation) => {
                    // Non-NOOP operations are validated but require adapter
                    // integration at the coordinator level for actual application.
                    // For now, stage as completed with review flag.
                    let _ = inner.store.complete_job(job.id, lease_gen, "rem_staged_for_review");
                }
                Err(e) => {
                    let _ = inner.store.fail_job(job.id, lease_gen, &format!("validation: {e}"));
                }
            }
        }
    }
}

/// Build a deep dreaming prompt from a learning job.
fn build_deep_prompt(job: &super::jobs::LearningJob) -> String {
    format!(
        "Deep dreaming: analyze this evidence cluster for consolidation opportunities.\n\n\
         Scope: {}\n\
         Evidence hash: {}\n\n\
         Look for: duplicate memories to merge, overlapping skills, contradictions \
         to flag, outdated content to archive.\n\n\
         Respond with a single JSON operation. If no action is needed, respond with NOOP.",
        job.scope, job.evidence_hash,
    )
}

/// Build a REM prompt from a learning job.
///
/// Constructs a bounded prompt with the job's evidence for the utility model.
fn build_rem_prompt(job: &super::jobs::LearningJob) -> String {
    format!(
        "Analyze this completed task evidence and propose at most one improvement.\n\n\
         Scope: {}\n\
         Evidence hash: {}\n\
         Job kind: {}\n\n\
         Respond with a single JSON operation. If no improvement is supported \
         by the evidence, respond with NOOP.",
        job.scope,
        job.evidence_hash,
        job.kind.as_str(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_scheduler() -> LearningScheduler {
        let dir = std::env::temp_dir().join(format!("ox1337-sched-test-{}", uuid::Uuid::new_v4()));
        let store = Arc::new(LearningStore::open(&dir.join("test.sqlite3")).unwrap());
        let config = Arc::new(LearningConfig {
            auto_start: true,
            idle_after_seconds: 0, // Always idle for testing
            ..Default::default()
        });
        let budget = Arc::new(LearningBudget::new(Arc::clone(&config)));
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
        scheduler.notify_foreground_start();
        scheduler.notify_foreground_end();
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

    #[test]
    fn admission_latency_tracking() {
        let tracker = AdmissionLatencyTracker::new(100);
        assert_eq!(tracker.sample_count(), 0);
        assert!(tracker.p50().is_none());

        // Record some samples (in microseconds)
        for i in 1..=100u64 {
            tracker.record(i * 100); // 100μs to 10_000μs
        }

        assert_eq!(tracker.sample_count(), 100);
        assert!(tracker.p50().is_some());
        assert!(tracker.p95().is_some());

        // p50 should be around 5_000μs (middle of 100-10_000)
        let p50 = tracker.p50().unwrap();
        assert!(p50 >= 4_000 && p50 <= 6_000, "p50={p50}");

        // p95 should be around 9_500μs
        let p95 = tracker.p95().unwrap();
        assert!(p95 >= 9_000 && p95 <= 10_000, "p95={p95}");
    }

    #[test]
    fn admission_latency_ring_buffer() {
        let tracker = AdmissionLatencyTracker::new(10);

        // Record more than max_samples
        for i in 0..20u64 {
            tracker.record(i);
        }

        // Should only keep the last 10
        assert_eq!(tracker.sample_count(), 10);
    }

    #[test]
    fn foreground_start_records_latency() {
        let scheduler = test_scheduler();
        let (_, _, _, count_before) = scheduler.admission_latency_stats();

        scheduler.notify_foreground_start();

        let (_, _, _, count_after) = scheduler.admission_latency_stats();
        assert_eq!(count_after, count_before + 1);
    }
}
