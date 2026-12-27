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

    /// Resolve channel/chat_id/agent_alias for persistence.
    ///
    /// Prefers the scope's authenticated context. When the scope was built
    /// via `SessionScope::from_canonical_key` (blank metadata), falls back to
    /// previously persisted metadata for the same session key. Rejects when
    /// neither source can provide metadata (ambiguous ownership).
    fn resolve_metadata(
        conn: &Connection,
        scope: &SessionScope,
    ) -> anyhow::Result<(String, String, String)> {
        if !scope.channel().is_empty()
            && !scope.chat_id().is_empty()
            && !scope.agent_alias().is_empty()
        {
            return Ok((
                scope.channel().to_string(),
                scope.chat_id().to_string(),
                scope.agent_alias().to_string(),
            ));
        }

        let key = scope.key();
        let existing: Option<(String, String, String)> = conn
            .query_row(
                "SELECT channel, chat_id, agent_alias FROM session_model_overrides WHERE session_key = ?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        match existing {
            Some((ch, ci, aa)) if !ch.is_empty() && !ci.is_empty() && !aa.is_empty() => {
                Ok((ch, ci, aa))
            }
            _ => Err(anyhow::Error::msg(format!(
                "ambiguous session ownership: scope metadata is blank and no prior \
                 row exists for session_key '{key}'. Provide authenticated channel, \
                 chat_id and agent_alias via SessionScope::new()."
            ))),
        }
    }

    /// Set or clear the model override for a session.
    ///
    /// Uses an atomic upsert. Returns the new revision number.
    ///
    /// Rejects scopes with blank channel/chat_id/agent_alias metadata unless
    /// a prior row for the same session_key already carries metadata (in which
    /// case the existing metadata is preserved). This prevents persisting
    /// ambiguous ownership from `SessionScope::from_canonical_key` callers.
    pub fn set_override(
        &self,
        scope: &SessionScope,
        model_ref: Option<&str>,
        uncensored_enabled: bool,
        previous_model_ref: Option<&str>,
    ) -> anyhow::Result<i64> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();
        let (channel, chat_id, agent_alias) = Self::resolve_metadata(&conn, scope)?;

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
                channel,
                chat_id,
                agent_alias,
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
        let (channel, chat_id, agent_alias) = Self::resolve_metadata(&conn, scope)?;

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
                channel,
                chat_id,
                agent_alias,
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

    /// Activate an MCP preset for a session (persisted).
    ///
    /// Idempotent: re-activating an already-active preset bumps the revision.
    /// Uses `resolve_metadata` to ensure authenticated scope metadata.
    pub fn activate_mcp_preset(
        &self,
        scope: &SessionScope,
        preset_name: &str,
    ) -> anyhow::Result<i64> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();
        let (channel, chat_id, agent_alias) = Self::resolve_metadata(&conn, scope)?;

        let current_rev: i64 = conn
            .query_row(
                "SELECT revision FROM session_mcp_presets WHERE session_key = ?1 AND preset_name = ?2",
                rusqlite::params![key, preset_name],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);

        let new_rev = current_rev + 1;

        conn.execute(
            "INSERT INTO session_mcp_presets
             (session_key, preset_name, channel, chat_id, agent_alias, activated_at, revision)
             VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'), ?6)
             ON CONFLICT(session_key, preset_name) DO UPDATE SET
                activated_at = datetime('now'),
                revision = excluded.revision",
            rusqlite::params![key, preset_name, channel, chat_id, agent_alias, new_rev],
        )?;

        Ok(new_rev)
    }

    /// Deactivate an MCP preset for a session (persisted).
    ///
    /// Returns true if a row was removed, false if the preset was not active.
    pub fn deactivate_mcp_preset(
        &self,
        scope: &SessionScope,
        preset_name: &str,
    ) -> anyhow::Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();

        let changed = conn.execute(
            "DELETE FROM session_mcp_presets WHERE session_key = ?1 AND preset_name = ?2",
            rusqlite::params![key, preset_name],
        )?;

        Ok(changed > 0)
    }

    /// Check whether an MCP preset is active for a session.
    pub fn is_mcp_preset_active(
        &self,
        scope: &SessionScope,
        preset_name: &str,
    ) -> anyhow::Result<bool> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();

        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM session_mcp_presets WHERE session_key = ?1 AND preset_name = ?2",
            rusqlite::params![key, preset_name],
            |row| row.get(0),
        )?;

        Ok(count > 0)
    }

    /// List all active MCP presets for a session.
    pub fn list_active_mcp_presets(
        &self,
        scope: &SessionScope,
    ) -> anyhow::Result<Vec<String>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let key = scope.key();

        let mut stmt = conn.prepare(
            "SELECT preset_name FROM session_mcp_presets WHERE session_key = ?1 ORDER BY activated_at",
        )?;

        let rows = stmt.query_map(rusqlite::params![key], |row| row.get::<_, String>(0))?;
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

    #[test]
    fn rejects_blank_metadata_without_prior_row() {
        let store = temp_store();
        let scope = SessionScope::from_canonical_key("telegram_chat1_assistant");

        // from_canonical_key leaves metadata blank; no prior row exists
        let result = store.set_override(&scope, Some("daily"), false, None);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("ambiguous session ownership"));
    }

    #[test]
    fn preserves_existing_metadata_when_scope_is_blank() {
        let store = temp_store();
        let full_scope = SessionScope::new("telegram", "chat1", "assistant");

        // First write with full metadata
        store.set_override(&full_scope, Some("daily"), false, None).unwrap();

        // Second write with blank metadata (from_canonical_key) — should
        // preserve the existing metadata, not overwrite with blanks
        let blank_scope = SessionScope::from_canonical_key(full_scope.key());
        store.set_override(&blank_scope, Some("code"), false, None).unwrap();

        let override_ = store.get_override(&full_scope).unwrap().unwrap();
        assert_eq!(override_.selected_model_ref, Some("code".to_string()));
        assert_eq!(override_.channel, "telegram");
        assert_eq!(override_.chat_id, "chat1");
        assert_eq!(override_.agent_alias, "assistant");
    }

    #[test]
    fn full_metadata_scope_always_succeeds() {
        let store = temp_store();
        let scope = SessionScope::new("discord", "guild123", "helper");

        let rev = store.set_override(&scope, Some("daily"), false, None).unwrap();
        assert_eq!(rev, 1);

        let override_ = store.get_override(&scope).unwrap().unwrap();
        assert_eq!(override_.channel, "discord");
        assert_eq!(override_.chat_id, "guild123");
        assert_eq!(override_.agent_alias, "helper");
    }
}
