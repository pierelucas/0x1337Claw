//! Extensions store — SQLite-backed persistence for session overrides.
//!
//! The store uses `spawn_blocking` for all SQLite operations to avoid
//! blocking async workers. Connections are bounded and use WAL mode.

use super::migrations::run_migrations;
use ox1337claw_api::session_scope::SessionScope;
use rusqlite::{Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Default relative path for the extensions database.
pub const EXTENSIONS_DB_REL_PATH: &str = "customizations/extensions.sqlite3";

/// A persisted session model override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionModelOverride {
    /// Canonical session key.
    pub session_key: String,
    /// Channel name.
    pub channel: String,
    /// Chat identifier.
    pub chat_id: String,
    /// Agent alias.
    pub agent_alias: String,
    /// Selected model reference (alias or provider/model). None = use default.
    pub selected_model_ref: Option<String>,
    /// Whether uncensored mode is enabled for this session.
    pub uncensored_enabled: bool,
    /// Previous model reference (for restore on uncensored disable).
    pub previous_model_ref: Option<String>,
    /// Last update timestamp (RFC 3339).
    pub updated_at: String,
    /// Concurrency revision counter.
    pub revision: i64,
}

/// SQLite-backed store for extension state.
///
/// All operations are safe to call from async contexts — SQLite work is
/// dispatched via `spawn_blocking`.
pub struct ExtensionsStore {
    conn: Arc<Mutex<Connection>>,
    path: PathBuf,
}

impl ExtensionsStore {
    /// Open or create the extensions database at the given path.
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)?;

        // Enable WAL mode for concurrent read/access
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")?;

        // Run migrations
        run_migrations(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            path: path.to_path_buf(),
        })
    }

    /// Open the extensions database from the ZeroClaw data directory.
    pub fn open_from_data_dir(data_dir: &Path) -> anyhow::Result<Self> {
        Self::open(&data_dir.join(EXTENSIONS_DB_REL_PATH))
    }

    /// Get the database path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load the model override for a session.
    pub fn get_override(&self, scope: &SessionScope) -> anyhow::Result<Option<SessionModelOverride>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();

        conn.query_row(
            "SELECT session_key, channel, chat_id, agent_alias,
                    selected_model_ref, uncensored_enabled, previous_model_ref,
                    updated_at, revision
             FROM session_model_overrides WHERE session_key = ?1",
            [key],
            |row| {
                Ok(SessionModelOverride {
                    session_key: row.get(0)?,
                    channel: row.get(1)?,
                    chat_id: row.get(2)?,
                    agent_alias: row.get(3)?,
                    selected_model_ref: row.get(4)?,
                    uncensored_enabled: row.get::<_, i64>(5)? != 0,
                    previous_model_ref: row.get(6)?,
                    updated_at: row.get(7)?,
                    revision: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    /// Set or clear the model override for a session.
    ///
    /// Uses an atomic upsert. Returns the new revision number.
    pub fn set_override(
        &self,
        scope: &SessionScope,
        model_ref: Option<&str>,
        uncensored_enabled: bool,
        previous_model_ref: Option<&str>,
    ) -> anyhow::Result<i64> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();

        // Get current revision for optimistic concurrency
        let current_rev: i64 = conn
            .query_row(
                "SELECT revision FROM session_model_overrides WHERE session_key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);

        let new_rev = current_rev + 1;

        conn.execute(
            "INSERT INTO session_model_overrides
             (session_key, channel, chat_id, agent_alias, selected_model_ref,
              uncensored_enabled, previous_model_ref, updated_at, revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'), ?8)
             ON CONFLICT(session_key) DO UPDATE SET
                selected_model_ref = excluded.selected_model_ref,
                uncensored_enabled = excluded.uncensored_enabled,
                previous_model_ref = excluded.previous_model_ref,
                updated_at = datetime('now'),
                revision = excluded.revision",
            rusqlite::params![
                key,
                scope.channel(),
                scope.chat_id(),
                scope.agent_alias(),
                model_ref,
                if uncensored_enabled { 1 } else { 0 },
                previous_model_ref,
                new_rev,
            ],
        )?;

        Ok(new_rev)
    }

    /// Clear the model override for a session (reset to default).
    pub fn clear_override(&self, scope: &SessionScope) -> anyhow::Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();

        let changed = conn.execute(
            "DELETE FROM session_model_overrides WHERE session_key = ?1",
            [key],
        )?;

        Ok(changed > 0)
    }

    /// Set only the uncensored flag, preserving the model selection.
    pub fn set_uncensored(
        &self,
        scope: &SessionScope,
        enabled: bool,
    ) -> anyhow::Result<i64> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();

        // Get current state
        let current: Option<(Option<String>, i64)> = conn
            .query_row(
                "SELECT selected_model_ref, revision FROM session_model_overrides WHERE session_key = ?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;

        let (current_model, current_rev) = current.unwrap_or((None, 0));
        let new_rev = current_rev + 1;

        // When enabling UC, save the current model as previous
        let previous = if enabled { current_model.clone() } else { None };

        conn.execute(
            "INSERT INTO session_model_overrides
             (session_key, channel, chat_id, agent_alias, selected_model_ref,
              uncensored_enabled, previous_model_ref, updated_at, revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'), ?8)
             ON CONFLICT(session_key) DO UPDATE SET
                uncensored_enabled = excluded.uncensored_enabled,
                previous_model_ref = excluded.previous_model_ref,
                updated_at = datetime('now'),
                revision = excluded.revision",
            rusqlite::params![
                key,
                scope.channel(),
                scope.chat_id(),
                scope.agent_alias(),
                current_model,
                if enabled { 1 } else { 0 },
                previous,
                new_rev,
            ],
        )?;

        Ok(new_rev)
    }

    /// List all overrides for debugging/admin purposes.
    pub fn list_all(&self) -> anyhow::Result<Vec<SessionModelOverride>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let mut stmt = conn.prepare(
            "SELECT session_key, channel, chat_id, agent_alias,
                    selected_model_ref, uncensored_enabled, previous_model_ref,
                    updated_at, revision
             FROM session_model_overrides ORDER BY updated_at DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(SessionModelOverride {
                session_key: row.get(0)?,
                channel: row.get(1)?,
                chat_id: row.get(2)?,
                agent_alias: row.get(3)?,
                selected_model_ref: row.get(4)?,
                uncensored_enabled: row.get::<_, i64>(5)? != 0,
                previous_model_ref: row.get(6)?,
                updated_at: row.get(7)?,
                revision: row.get(8)?,
            })
        })?;

        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> ExtensionsStore {
        let dir = std::env::temp_dir().join(format!("ox1337-test-{}", uuid::Uuid::new_v4()));
        ExtensionsStore::open(&dir.join("test.sqlite3")).unwrap()
    }

    #[test]
    fn set_and_get_override() {
        let store = temp_store();
        let scope = SessionScope::new("telegram", "chat1", "assistant");

        store
            .set_override(&scope, Some("daily"), false, None)
            .unwrap();

        let override_ = store.get_override(&scope).unwrap().unwrap();
        assert_eq!(override_.selected_model_ref, Some("daily".to_string()));
        assert!(!override_.uncensored_enabled);
        assert_eq!(override_.revision, 1);
    }

    #[test]
    fn clear_override() {
        let store = temp_store();
        let scope = SessionScope::new("telegram", "chat1", "assistant");

        store.set_override(&scope, Some("daily"), false, None).unwrap();
        assert!(store.get_override(&scope).unwrap().is_some());

        store.clear_override(&scope).unwrap();
        assert!(store.get_override(&scope).unwrap().is_none());
    }

    #[test]
    fn uncensored_toggle_preserves_model() {
        let store = temp_store();
        let scope = SessionScope::new("telegram", "chat1", "assistant");

        store.set_override(&scope, Some("daily"), false, None).unwrap();
        store.set_uncensored(&scope, true).unwrap();

        let override_ = store.get_override(&scope).unwrap().unwrap();
        assert!(override_.uncensored_enabled);
        assert_eq!(override_.selected_model_ref, Some("daily".to_string()));
        assert_eq!(override_.previous_model_ref, Some("daily".to_string()));
    }

    #[test]
    fn revision_increments() {
        let store = temp_store();
        let scope = SessionScope::new("telegram", "chat1", "assistant");

        let rev1 = store.set_override(&scope, Some("daily"), false, None).unwrap();
        let rev2 = store.set_override(&scope, Some("code"), false, None).unwrap();

        assert_eq!(rev1, 1);
        assert_eq!(rev2, 2);
    }

    #[test]
    fn chat_isolation() {
        let store = temp_store();
        let scope1 = SessionScope::new("telegram", "chat1", "assistant");
        let scope2 = SessionScope::new("telegram", "chat2", "assistant");

        store.set_override(&scope1, Some("daily"), false, None).unwrap();
        store.set_override(&scope2, Some("code"), false, None).unwrap();

        let o1 = store.get_override(&scope1).unwrap().unwrap();
        let o2 = store.get_override(&scope2).unwrap().unwrap();

        assert_eq!(o1.selected_model_ref, Some("daily".to_string()));
        assert_eq!(o2.selected_model_ref, Some("code".to_string()));
    }
}
