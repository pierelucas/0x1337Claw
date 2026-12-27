//! Adaptive memory store — extends the extensions SQLite database with
//! memory-specific tables (migration 003).
//!
//! The store tracks extraction queue state, confidence scores, and
//! provenance. Actual memory content is stored in the existing
//! `ox1337claw-memory` backend.

use super::error::MemoryError;
use ox1337claw_api::session_scope::SessionScope;
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Memory entry category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryCategory {
    Fact,
    Preference,
    Workflow,
    Mistake,
}

impl MemoryCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fact => "fact",
            Self::Preference => "preference",
            Self::Workflow => "workflow",
            Self::Mistake => "mistake",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "fact" => Some(Self::Fact),
            "preference" => Some(Self::Preference),
            "workflow" => Some(Self::Workflow),
            "mistake" => Some(Self::Mistake),
            _ => None,
        }
    }
}

/// A memory entry with adaptive metadata.
#[derive(Debug, Clone)]
pub struct AdaptiveMemoryEntry {
    /// Unique entry ID.
    pub id: String,
    /// Session scope this entry belongs to.
    pub session_key: String,
    /// Entry category.
    pub category: MemoryCategory,
    /// Memory content.
    pub content: String,
    /// Confidence score (0.0-1.0).
    pub confidence: f64,
    /// Provenance description.
    pub provenance: String,
    /// Creation timestamp (RFC 3339).
    pub created_at: String,
    /// Last update timestamp (RFC 3339).
    pub updated_at: String,
    /// Last access timestamp (RFC 3339).
    pub last_accessed: Option<String>,
    /// Number of times this entry was injected into context.
    pub hit_count: i64,
    /// Revision for optimistic concurrency.
    pub revision: i64,
    /// Optional expiry timestamp (RFC 3339).
    pub expires_at: Option<String>,
}

/// SQLite-backed store for adaptive memory metadata.
pub struct AdaptiveMemoryStore {
    conn: Arc<Mutex<Connection>>,
}

impl AdaptiveMemoryStore {
    /// Open or create the adaptive memory store.
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")?;

        // Run adaptive memory migrations
        Self::run_migrations(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Run migrations: create adaptive memory tables (003) and add
    /// tombstone column for forget_entry (004).
    fn run_migrations(conn: &Connection) -> anyhow::Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS adaptive_memory_entries (
                id TEXT PRIMARY KEY,
                session_key TEXT NOT NULL,
                category TEXT NOT NULL,
                content TEXT NOT NULL,
                content_hash TEXT NOT NULL,
                confidence REAL NOT NULL DEFAULT 0.0,
                provenance TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                last_accessed TEXT,
                hit_count INTEGER NOT NULL DEFAULT 0,
                revision INTEGER NOT NULL DEFAULT 1,
                expires_at TEXT,
                forgotten_at TEXT
            )",
        )?;

        // Migration 004: add forgotten_at column to existing databases.
        let has_forgotten_at: bool = conn
            .prepare("SELECT COUNT(*) FROM pragma_table_info('adaptive_memory_entries') WHERE name = 'forgotten_at'")
            .and_then(|mut stmt| stmt.query_row([], |row| row.get::<_, i64>(0)))
            .map(|count| count > 0)
            .unwrap_or(false);

        if !has_forgotten_at {
            conn.execute_batch(
                "ALTER TABLE adaptive_memory_entries ADD COLUMN forgotten_at TEXT",
            )?;
        }

        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_adaptive_memory_scope
             ON adaptive_memory_entries(session_key)",
        )?;

        conn.execute_batch(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_adaptive_memory_dedup
             ON adaptive_memory_entries(session_key, content_hash)",
        )?;

        // Extraction queue for async post-turn processing
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS adaptive_memory_queue (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_key TEXT NOT NULL,
                turn_content TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                processed_at TEXT,
                error TEXT
            )",
        )?;

        Ok(())
    }

    /// Store a memory entry. Returns the entry ID.
    pub fn store_entry(
        &self,
        scope: &SessionScope,
        category: MemoryCategory,
        content: &str,
        confidence: f64,
        provenance: &str,
    ) -> Result<String, MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let id = uuid::Uuid::new_v4().to_string();
        let content_hash = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            content.hash(&mut hasher);
            format!("{:x}", hasher.finish())
        };

        // Check for duplicate
        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM adaptive_memory_entries WHERE session_key = ?1 AND content_hash = ?2 AND forgotten_at IS NULL",
                rusqlite::params![scope.key(), content_hash],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        if let Some(existing_id) = existing {
            // Return existing ID for deduplication
            return Ok(existing_id);
        }

        conn.execute(
            "INSERT INTO adaptive_memory_entries
             (id, session_key, category, content, content_hash, confidence, provenance)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                id,
                scope.key(),
                category.as_str(),
                content,
                content_hash,
                confidence,
                provenance,
            ],
        )
        .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        Ok(id)
    }

    /// Update an existing memory entry with optimistic revision check.
    ///
    /// Returns the new revision number on success.
    /// Returns error if entry not found, scope mismatch, or revision mismatch.
    pub fn update_entry(
        &self,
        scope: &SessionScope,
        entry_id: &str,
        content: &str,
        expected_revision: i64,
        new_confidence: Option<f64>,
        new_category: Option<MemoryCategory>,
    ) -> Result<i64, MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        // First, verify the entry exists and belongs to this scope
        let current: Option<(i64, String)> = conn
            .query_row(
                "SELECT revision, content FROM adaptive_memory_entries WHERE id = ?1 AND session_key = ?2 AND forgotten_at IS NULL",
                rusqlite::params![entry_id, scope.key()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        let (current_revision, _old_content) = current.ok_or_else(|| {
            MemoryError::EntryNotFound(entry_id.to_string())
        })?;

        // Optimistic revision check
        if current_revision != expected_revision {
            return Err(MemoryError::InvalidOperation(format!(
                "Revision mismatch: expected {expected_revision}, actual {current_revision}"
            )));
        }

        let new_revision = current_revision + 1;
        let content_hash = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            content.hash(&mut hasher);
            format!("{:x}", hasher.finish())
        };

        // Build the UPDATE query dynamically based on which fields are provided
        let new_confidence = new_confidence.unwrap_or(-1.0); // -1 means "don't update"
        let new_category_str = new_category.map(|c| c.as_str().to_string());

        conn.execute(
            "UPDATE adaptive_memory_entries
             SET content = ?3,
                 content_hash = ?4,
                 confidence = CASE WHEN ?5 >= 0.0 THEN ?5 ELSE confidence END,
                 category = COALESCE(?6, category),
                 updated_at = datetime('now'),
                 revision = ?7
             WHERE id = ?1 AND session_key = ?2 AND forgotten_at IS NULL",
            rusqlite::params![
                entry_id,
                scope.key(),
                content,
                content_hash,
                new_confidence,
                new_category_str,
                new_revision,
            ],
        )
        .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        Ok(new_revision)
    }

    /// Get entries for a session, ordered by confidence descending.
    pub fn list_entries(
        &self,
        scope: &SessionScope,
        limit: usize,
        min_confidence: f64,
    ) -> Result<Vec<AdaptiveMemoryEntry>, MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let mut stmt = conn
            .prepare(
                "SELECT id, session_key, category, content, confidence, provenance,
                        created_at, updated_at, last_accessed, hit_count, revision, expires_at
                 FROM adaptive_memory_entries
                 WHERE session_key = ?1 AND confidence >= ?2
                   AND forgotten_at IS NULL
                   AND (expires_at IS NULL OR expires_at > datetime('now'))
                 ORDER BY confidence DESC, updated_at DESC
                 LIMIT ?3",
            )
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        let rows = stmt
            .query_map(rusqlite::params![scope.key(), min_confidence, limit as i64], |row| {
                Ok(AdaptiveMemoryEntry {
                    id: row.get(0)?,
                    session_key: row.get(1)?,
                    category: MemoryCategory::from_str(&row.get::<_, String>(2)?)
                        .unwrap_or(MemoryCategory::Fact),
                    content: row.get(3)?,
                    confidence: row.get(4)?,
                    provenance: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                    last_accessed: row.get(8)?,
                    hit_count: row.get(9)?,
                    revision: row.get(10)?,
                    expires_at: row.get(11)?,
                })
            })
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| MemoryError::StorageError(e.to_string()))
    }

    /// Archive a memory entry (reversible — sets expiry far in the future).
    ///
    /// Unlike forget_entry, the entry is preserved and can be restored.
    pub fn archive_entry(
        &self,
        scope: &SessionScope,
        entry_id: &str,
    ) -> Result<bool, MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let changed = conn
            .execute(
                "UPDATE adaptive_memory_entries
                 SET expires_at = datetime('now', '+100 years'),
                     updated_at = datetime('now')
                 WHERE id = ?1 AND session_key = ?2 AND forgotten_at IS NULL",
                rusqlite::params![entry_id, scope.key()],
            )
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        Ok(changed > 0)
    }

    /// Restore an archived memory entry (clear expiry).
    pub fn restore_entry(
        &self,
        scope: &SessionScope,
        entry_id: &str,
    ) -> Result<bool, MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let changed = conn
            .execute(
                "UPDATE adaptive_memory_entries
                 SET expires_at = NULL,
                     updated_at = datetime('now')
                 WHERE id = ?1 AND session_key = ?2 AND forgotten_at IS NULL",
                rusqlite::params![entry_id, scope.key()],
            )
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        Ok(changed > 0)
    }

    /// Forget a memory entry by ID (tombstone-based revocation).
    ///
    /// The entry's content and content_hash are irreversibly cleared and a
    /// `forgotten_at` timestamp is set. The row remains as a tombstone so
    /// that queued evidence, index entries, or cached snippets cannot
    /// replay the forgotten content. Revocation is permanent: `restore_entry`
    /// and `archive_entry` refuse to touch forgotten rows.
    ///
    /// Only applies if the entry belongs to the given scope and is not
    /// already forgotten.
    pub fn forget_entry(
        &self,
        scope: &SessionScope,
        entry_id: &str,
    ) -> Result<bool, MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let changed = conn
            .execute(
                "UPDATE adaptive_memory_entries
                 SET forgotten_at = datetime('now'),
                     content = '',
                     content_hash = 'forgotten:' || id,
                     updated_at = datetime('now')
                 WHERE id = ?1 AND session_key = ?2 AND forgotten_at IS NULL",
                rusqlite::params![entry_id, scope.key()],
            )
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        Ok(changed > 0)
    }

    /// Record that an entry was injected into context.
    pub fn record_hit(&self, entry_id: &str) -> Result<(), MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        conn.execute(
            "UPDATE adaptive_memory_entries
             SET hit_count = hit_count + 1,
                 last_accessed = datetime('now')
             WHERE id = ?1 AND forgotten_at IS NULL",
            rusqlite::params![entry_id],
        )
        .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        Ok(())
    }

    /// Enqueue a turn for async extraction.
    pub fn enqueue_extraction(
        &self,
        scope: &SessionScope,
        turn_content: &str,
    ) -> Result<i64, MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        conn.execute(
            "INSERT INTO adaptive_memory_queue (session_key, turn_content) VALUES (?1, ?2)",
            rusqlite::params![scope.key(), turn_content],
        )
        .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        Ok(conn.last_insert_rowid())
    }

    /// Get pending extraction jobs.
    pub fn pending_extractions(&self, limit: usize) -> Result<Vec<PendingExtraction>, MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let mut stmt = conn
            .prepare(
                "SELECT id, session_key, turn_content, created_at
                 FROM adaptive_memory_queue
                 WHERE status = 'pending'
                 ORDER BY created_at ASC
                 LIMIT ?1",
            )
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        let rows = stmt
            .query_map(rusqlite::params![limit as i64], |row| {
                Ok(PendingExtraction {
                    id: row.get(0)?,
                    session_key: row.get(1)?,
                    turn_content: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })
            .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| MemoryError::StorageError(e.to_string()))
    }

    /// Mark an extraction job as completed.
    pub fn complete_extraction(&self, job_id: i64, error: Option<&str>) -> Result<(), MemoryError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let status = if error.is_some() { "failed" } else { "completed" };
        conn.execute(
            "UPDATE adaptive_memory_queue
             SET status = ?1, processed_at = datetime('now'), error = ?2
             WHERE id = ?3",
            rusqlite::params![status, error, job_id],
        )
        .map_err(|e| MemoryError::StorageError(e.to_string()))?;

        Ok(())
    }
}

/// A pending extraction job.
#[derive(Debug, Clone)]
pub struct PendingExtraction {
    pub id: i64,
    pub session_key: String,
    pub turn_content: String,
    pub created_at: String,
}
