//! Learning storage — SQLite migrations and CRUD for learning state.
//!
//! Migration 004 creates learning_jobs, learning_cursors, learning_budget,
//! and learning_events tables. Extends the existing extensions database.

use super::error::LearningError;
use super::jobs::{JobKind, JobState, LearningJob};
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// SQLite-backed store for learning state.
pub struct LearningStore {
    conn: Arc<Mutex<Connection>>,
}

/// Result of an enqueue: whether a new row was inserted or an existing
/// duplicate was found. The id is always the id of the row matching
/// (scope, kind, evidence_hash) — never another job's row id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnqueueResult {
    Inserted(i64),
    Duplicate(i64),
}

impl EnqueueResult {
    /// The job id regardless of whether the row was newly inserted.
    pub fn id(self) -> i64 {
        match self {
            Self::Inserted(id) | Self::Duplicate(id) => id,
        }
    }
}

impl LearningStore {
    /// Open or create the learning store at the given path.
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")?;

        Self::run_migrations(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Run migration 004: create learning tables.
    fn run_migrations(conn: &Connection) -> anyhow::Result<()> {
        // Learning jobs queue
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS learning_jobs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL,
                scope TEXT NOT NULL,
                evidence_hash TEXT NOT NULL,
                state TEXT NOT NULL DEFAULT 'pending',
                priority INTEGER NOT NULL DEFAULT 0,
                attempts INTEGER NOT NULL DEFAULT 0,
                not_before TEXT,
                lease_owner TEXT,
                lease_until TEXT,
                cursor TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                error_code TEXT,
                UNIQUE(scope, kind, evidence_hash)
            )",
        )?;

        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_learning_jobs_state
             ON learning_jobs(state, priority DESC, created_at ASC)",
        )?;

        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_learning_jobs_lease
             ON learning_jobs(lease_until) WHERE state = 'running'",
        )?;

        // Learning cursors for incremental processing
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS learning_cursors (
                scope TEXT NOT NULL,
                source TEXT NOT NULL,
                last_processed_sequence INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (scope, source)
            )",
        )?;

        // Learning budget tracking
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS learning_budget (
                period TEXT NOT NULL,
                provider TEXT NOT NULL,
                reserved_input_tokens INTEGER NOT NULL DEFAULT 0,
                reserved_output_tokens INTEGER NOT NULL DEFAULT 0,
                actual_input_tokens INTEGER NOT NULL DEFAULT 0,
                actual_output_tokens INTEGER NOT NULL DEFAULT 0,
                calls INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (period, provider)
            )",
        )?;

        // Learning events for observability
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS learning_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                job_id INTEGER,
                evidence_ids TEXT,
                outcome TEXT NOT NULL,
                mutation_ref TEXT,
                duration_ms INTEGER,
                input_tokens INTEGER,
                output_tokens INTEGER,
                reason TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                FOREIGN KEY (job_id) REFERENCES learning_jobs(id)
            )",
        )?;

        Ok(())
    }

    /// Enqueue a learning job. Returns the job ID.
    ///
    /// Uses `ON CONFLICT DO NOTHING RETURNING id` so a duplicate never
    /// surfaces another job's row id (the old `INSERT OR IGNORE` +
    /// `last_insert_rowid()` pattern could return a prior insert's id).
    pub fn enqueue_job(
        &self,
        kind: JobKind,
        scope: &str,
        evidence_hash: &str,
        priority: i32,
    ) -> Result<i64, LearningError> {
        Ok(self.enqueue_job_typed(kind, scope, evidence_hash, priority)?.id())
    }

    /// Enqueue a learning job, reporting whether the row was inserted or
    /// already existed.
    pub fn enqueue_job_typed(
        &self,
        kind: JobKind,
        scope: &str,
        evidence_hash: &str,
        priority: i32,
    ) -> Result<EnqueueResult, LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let inserted: Option<i64> = conn
            .query_row(
                "INSERT INTO learning_jobs (kind, scope, evidence_hash, priority)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(scope, kind, evidence_hash) DO NOTHING
                 RETURNING id",
                rusqlite::params![kind.as_str(), scope, evidence_hash, priority],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| LearningError::StorageError(e.to_string()))?;

        match inserted {
            Some(id) => Ok(EnqueueResult::Inserted(id)),
            None => {
                // Conflict: fetch the existing row's id explicitly. Never
                // fall back to last_insert_rowid(), which could belong to
                // an unrelated prior insert on this connection.
                let existing = conn
                    .query_row(
                        "SELECT id FROM learning_jobs
                         WHERE scope = ?1 AND kind = ?2 AND evidence_hash = ?3",
                        rusqlite::params![scope, kind.as_str(), evidence_hash],
                        |row| row.get(0),
                    )
                    .map_err(|e| LearningError::StorageError(e.to_string()))?;
                Ok(EnqueueResult::Duplicate(existing))
            }
        }
    }

    /// Get pending jobs ordered by priority and age.
    pub fn pending_jobs(&self, limit: usize) -> Result<Vec<LearningJob>, LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let mut stmt = conn
            .prepare(
                "SELECT id, kind, scope, evidence_hash, state, priority, attempts,
                        not_before, lease_owner, lease_until, cursor, created_at, updated_at, error_code
                 FROM learning_jobs
                 WHERE state = 'pending'
                   AND (not_before IS NULL OR not_before <= datetime('now'))
                 ORDER BY priority DESC, created_at ASC
                 LIMIT ?1",
            )
            .map_err(|e| LearningError::StorageError(e.to_string()))?;

        let rows = stmt
            .query_map(rusqlite::params![limit as i64], |row| {
                Ok(LearningJob {
                    id: row.get(0)?,
                    kind: JobKind::from_str(&row.get::<_, String>(1)?).unwrap_or(JobKind::Light),
                    scope: row.get(2)?,
                    evidence_hash: row.get(3)?,
                    state: JobState::from_str(&row.get::<_, String>(4)?)
                        .unwrap_or(JobState::Pending),
                    priority: row.get(5)?,
                    attempts: row.get(6)?,
                    not_before: row.get(7)?,
                    lease_owner: row.get(8)?,
                    lease_until: row.get(9)?,
                    cursor: row.get(10)?,
                    created_at: row.get(11)?,
                    updated_at: row.get(12)?,
                    error_code: row.get(13)?,
                })
            })
            .map_err(|e| LearningError::StorageError(e.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| LearningError::StorageError(e.to_string()))
    }

    /// Claim a job for processing (atomic state transition).
    /// Claim a job for processing (atomic state transition).
    ///
    /// Returns the lease generation on success. The generation is the
    /// post-increment `attempts` value: it changes on every claim, so a
    /// stale worker holding an older generation cannot complete, fail or
    /// cancel a job that has been reclaimed by another worker.
    pub fn claim_job(
        &self,
        job_id: i64,
        lease_owner: &str,
        lease_secs: u64,
    ) -> Result<Option<u64>, LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let changed = conn
            .execute(
                "UPDATE learning_jobs
                 SET state = 'running',
                     lease_owner = ?2,
                     lease_until = datetime('now', '+' || ?3 || ' seconds'),
                     attempts = attempts + 1,
                     updated_at = datetime('now')
                 WHERE id = ?1 AND state = 'pending'",
                rusqlite::params![job_id, lease_owner, lease_secs as i64],
            )
            .map_err(|e| LearningError::StorageError(e.to_string()))?;

        if changed == 0 {
            return Ok(None);
        }
        let generation: u64 = conn
            .query_row(
                "SELECT attempts FROM learning_jobs WHERE id = ?1",
                [job_id],
                |row| row.get(0),
            )
            .map_err(|e| LearningError::StorageError(e.to_string()))?;
        Ok(Some(generation))
    }

    /// Mark a job as succeeded. Requires the lease generation returned by
    /// [`Self::claim_job`] so a stale worker cannot complete a reclaimed job.
    pub fn complete_job(
        &self,
        job_id: i64,
        lease_generation: u64,
        outcome: &str,
    ) -> Result<(), LearningError> {
        // A single transaction avoids re-entering the connection mutex and
        // prevents a crash between completion and the audit event.
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let storage_error = |e: rusqlite::Error| LearningError::StorageError(e.to_string());
        let tx = conn.transaction().map_err(storage_error)?;
        let changed = tx
            .execute(
                "UPDATE learning_jobs
             SET state = 'succeeded', lease_owner = NULL, lease_until = NULL,
                 updated_at = datetime('now')
             WHERE id = ?1 AND state = 'running' AND attempts = ?2",
                rusqlite::params![job_id, lease_generation as i64],
            )
            .map_err(storage_error)?;
        if changed != 1 {
            return Err(LearningError::InvalidOperation(
                "job is not running under this lease generation".into(),
            ));
        }
        tx.execute(
            "INSERT INTO learning_events (job_id, outcome) VALUES (?1, ?2)",
            rusqlite::params![job_id, outcome],
        )
        .map_err(storage_error)?;
        tx.commit().map_err(storage_error)
    }

    /// Mark a job as failed. Requires the lease generation from claim.
    pub fn fail_job(
        &self,
        job_id: i64,
        lease_generation: u64,
        error_code: &str,
    ) -> Result<(), LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let changed = conn
            .execute(
                "UPDATE learning_jobs
                 SET state = 'failed', error_code = ?3, lease_owner = NULL, lease_until = NULL,
                     updated_at = datetime('now')
                 WHERE id = ?1 AND state = 'running' AND attempts = ?2",
                rusqlite::params![job_id, lease_generation as i64, error_code],
            )
            .map_err(|e| LearningError::StorageError(e.to_string()))?;

        if changed != 1 {
            return Err(LearningError::InvalidOperation(
                "job is not running under this lease generation".into(),
            ));
        }
        Ok(())
    }

    /// Cancel a job (not a failure — no retry). Requires the lease generation.
    pub fn cancel_job(&self, job_id: i64, lease_generation: u64) -> Result<(), LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let changed = conn
            .execute(
                "UPDATE learning_jobs
                 SET state = 'cancelled', lease_owner = NULL, lease_until = NULL,
                     updated_at = datetime('now')
                 WHERE id = ?1 AND state IN ('pending', 'running') AND attempts = ?2",
                rusqlite::params![job_id, lease_generation as i64],
            )
            .map_err(|e| LearningError::StorageError(e.to_string()))?;

        if changed != 1 {
            return Err(LearningError::InvalidOperation(
                "job is not running under this lease generation".into(),
            ));
        }
        Ok(())
    }

    /// Recover expired leases (called on restart).
    pub fn recover_expired_leases(&self) -> Result<usize, LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let changed = conn
            .execute(
                "UPDATE learning_jobs
                 SET state = 'pending', lease_owner = NULL, lease_until = NULL,
                     updated_at = datetime('now')
                 WHERE state = 'running'
                   AND lease_until < datetime('now')",
                [],
            )
            .map_err(|e| LearningError::StorageError(e.to_string()))?;

        Ok(changed)
    }

    /// Get the cursor for a scope/source pair.
    pub fn get_cursor(&self, scope: &str, source: &str) -> Result<i64, LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        conn.query_row(
            "SELECT last_processed_sequence FROM learning_cursors WHERE scope = ?1 AND source = ?2",
            rusqlite::params![scope, source],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| LearningError::StorageError(e.to_string()))
        .map(|opt| opt.unwrap_or(0))
    }

    /// Advance the cursor for a scope/source pair.
    pub fn advance_cursor(
        &self,
        scope: &str,
        source: &str,
        sequence: i64,
    ) -> Result<(), LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        conn.execute(
            "INSERT INTO learning_cursors (scope, source, last_processed_sequence, updated_at)
             VALUES (?1, ?2, ?3, datetime('now'))
             ON CONFLICT(scope, source) DO UPDATE SET
                 last_processed_sequence = excluded.last_processed_sequence,
                 updated_at = datetime('now')",
            rusqlite::params![scope, source, sequence],
        )
        .map_err(|e| LearningError::StorageError(e.to_string()))?;

        Ok(())
    }

    /// Get queue statistics.
    pub fn queue_stats(&self) -> Result<QueueStats, LearningError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let pending: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM learning_jobs WHERE state = 'pending'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let running: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM learning_jobs WHERE state = 'running'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let succeeded: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM learning_jobs WHERE state = 'succeeded'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let failed: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM learning_jobs WHERE state = 'failed'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        Ok(QueueStats {
            pending,
            running,
            succeeded,
            failed,
        })
    }
}

/// Queue statistics for observability.
#[derive(Debug, Clone)]
pub struct QueueStats {
    pub pending: i64,
    pub running: i64,
    pub succeeded: i64,
    pub failed: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_store() -> LearningStore {
        let dir =
            std::env::temp_dir().join(format!("ox1337-learning-test-{}", uuid::Uuid::new_v4()));
        LearningStore::open(&dir.join("test.sqlite3")).unwrap()
    }

    #[test]
    fn enqueue_and_claim_job() {
        let store = test_store();
        let job_id = store
            .enqueue_job(JobKind::Light, "scope1", "hash1", 0)
            .unwrap();
        assert!(job_id > 0);

        let lease_gen = store.claim_job(job_id, "worker-1", 60).unwrap();
        assert!(lease_gen.is_some(), "first claim succeeds with a generation");

        // Second claim should fail (already running)
        let claimed_again = store.claim_job(job_id, "worker-2", 60).unwrap();
        assert!(claimed_again.is_none(), "second claim fails while running");
    }

    #[test]
    fn stale_generation_cannot_complete_reclaimed_job() {
        let store = test_store();
        let id = store.enqueue_job(JobKind::Light, "a", "b", 1).unwrap();

        // Worker 1 claims the job (generation 1).
        let gen1 = store.claim_job(id, "worker-1", 0).unwrap().unwrap();

        // Lease expires immediately (0 seconds); recover and reclaim by worker 2.
        {
            let conn = store.conn.lock().unwrap();
            conn.execute(
                "UPDATE learning_jobs SET lease_until = datetime('now', '-1 second') WHERE id = ?1",
                [id],
            )
            .unwrap();
        }
        store.recover_expired_leases().unwrap();
        let gen2 = store.claim_job(id, "worker-2", 60).unwrap().unwrap();
        assert_ne!(gen1, gen2, "reclaim increments the generation");

        // Worker 1's stale generation must not complete the job.
        assert!(store.complete_job(id, gen1, "stale").is_err());
        // Worker 2's current generation succeeds.
        store.complete_job(id, gen2, "fresh").unwrap();
        assert_eq!(store.queue_stats().unwrap().succeeded, 1);
    }

    #[test]
    fn completion_and_audit_commit_together() {
        let store = test_store();
        let id = store.enqueue_job(JobKind::Light, "a", "b", 1).unwrap();
        let lease_gen = store.claim_job(id, "worker", 30).unwrap().unwrap();
        store
            .conn
            .lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER reject_event BEFORE INSERT ON learning_events
             BEGIN SELECT RAISE(ABORT, 'test'); END;",
            )
            .unwrap();
        assert!(store.complete_job(id, lease_gen, "done").is_err());
        assert_eq!(store.queue_stats().unwrap().running, 1);
        store
            .conn
            .lock()
            .unwrap()
            .execute_batch("DROP TRIGGER reject_event")
            .unwrap();
        store.complete_job(id, lease_gen, "done").unwrap();
        assert!(store.complete_job(id, lease_gen, "again").is_err());
        assert_eq!(store.queue_stats().unwrap().succeeded, 1);
        let count: i64 = store
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT count(*) FROM learning_events WHERE job_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn deduplicate_jobs() {
        let store = test_store();
        let id1 = store
            .enqueue_job(JobKind::Light, "scope1", "hash1", 0)
            .unwrap();
        let id2 = store
            .enqueue_job(JobKind::Light, "scope1", "hash1", 0)
            .unwrap();
        // ON CONFLICT DO NOTHING RETURNING — second insert conflicts and the
        // existing row's id is fetched explicitly, so both return the same id.
        assert_eq!(id1, id2);
    }

    #[test]
    fn enqueue_typed_reports_inserted_then_duplicate() {
        let store = test_store();
        let first = store
            .enqueue_job_typed(JobKind::Light, "scope1", "hash1", 0)
            .unwrap();
        assert!(matches!(first, EnqueueResult::Inserted(_)));
        let second = store
            .enqueue_job_typed(JobKind::Light, "scope1", "hash1", 0)
            .unwrap();
        assert!(matches!(second, EnqueueResult::Duplicate(_)));
        assert_eq!(first.id(), second.id());
    }

    #[test]
    fn duplicate_enqueue_never_returns_another_jobs_id() {
        // Regression: the old INSERT OR IGNORE + last_insert_rowid() pattern
        // returned the *previous* insert's row id when the second insert was
        // ignored. Enqueue job A, then job B (different hash), then a
        // duplicate of A. The duplicate must return A's id, not B's.
        let store = test_store();
        let id_a = store
            .enqueue_job(JobKind::Light, "scope1", "hash-a", 0)
            .unwrap();
        let id_b = store
            .enqueue_job(JobKind::Light, "scope1", "hash-b", 0)
            .unwrap();
        assert_ne!(id_a, id_b, "distinct jobs must have distinct ids");
        let id_a_dup = store
            .enqueue_job(JobKind::Light, "scope1", "hash-a", 0)
            .unwrap();
        assert_eq!(id_a_dup, id_a, "duplicate must return the original job's id");
        assert_ne!(id_a_dup, id_b, "duplicate must not return another job's id");
    }

    #[test]
    fn cursor_roundtrip() {
        let store = test_store();
        assert_eq!(store.get_cursor("scope1", "memory").unwrap(), 0);
        store.advance_cursor("scope1", "memory", 42).unwrap();
        assert_eq!(store.get_cursor("scope1", "memory").unwrap(), 42);
    }

    #[test]
    fn recover_expired_leases() {
        let store = test_store();
        let job_id = store
            .enqueue_job(JobKind::Rem, "scope1", "hash1", 0)
            .unwrap();
        store.claim_job(job_id, "worker-1", 0).unwrap(); // 0 second lease = immediately expired

        // Force the lease to be in the past
        {
            let conn = store.conn.lock().unwrap();
            conn.execute(
                "UPDATE learning_jobs SET lease_until = datetime('now', '-1 second') WHERE id = ?1",
                rusqlite::params![job_id],
            )
            .unwrap();
        }

        let recovered = store.recover_expired_leases().unwrap();
        assert_eq!(recovered, 1);
    }

    #[test]
    fn queue_stats() {
        let store = test_store();
        store
            .enqueue_job(JobKind::Light, "scope1", "hash1", 0)
            .unwrap();
        store
            .enqueue_job(JobKind::Light, "scope1", "hash2", 0)
            .unwrap();

        let stats = store.queue_stats().unwrap();
        assert_eq!(stats.pending, 2);
        assert_eq!(stats.running, 0);
    }
}
