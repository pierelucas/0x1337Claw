//! Database migrations for the extensions store.
//!
//! Migrations are versioned and transactional. Each migration is applied
//! exactly once, tracked in the `_extensions_migrations` table.

use rusqlite::Connection;

/// Apply all pending migrations.
pub fn run_migrations(conn: &Connection) -> anyhow::Result<()> {
    // Create migrations tracking table
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _extensions_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )?;

    let current_version: u32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM _extensions_migrations",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if current_version < 1 {
        migration_001_session_model_overrides(conn)?;
    }
    if current_version < 2 {
        migration_002_session_mcp_presets(conn)?;
    }

    Ok(())
}

/// Migration 001: Create `session_model_overrides` table.
///
/// Stores per-session model overrides keyed by canonical session scope.
/// No credentials are stored — only model references.
fn migration_001_session_model_overrides(conn: &Connection) -> anyhow::Result<()> {
    let tx = conn.unchecked_transaction()?;

    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS session_model_overrides (
            session_key TEXT PRIMARY KEY,
            channel TEXT NOT NULL,
            chat_id TEXT NOT NULL,
            agent_alias TEXT NOT NULL,
            selected_model_ref TEXT,
            uncensored_enabled INTEGER NOT NULL DEFAULT 0,
            previous_model_ref TEXT,
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            revision INTEGER NOT NULL DEFAULT 1
        )",
    )?;

    // Index for scope-based lookups
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_session_overrides_scope
         ON session_model_overrides(channel, chat_id, agent_alias)",
    )?;

    tx.execute(
        "INSERT INTO _extensions_migrations (version) VALUES (1)",
        [],
    )?;

    tx.commit()?;
    Ok(())
}

/// Migration 002: Create `session_mcp_presets` table.
///
/// Stores per-session MCP preset activation state keyed by canonical session
/// scope. No credentials are stored — only preset names and activation state.
/// Implements plan item 06.2: activate_preset/deactivate_preset must persist
/// the selection instead of returning success without side effects.
fn migration_002_session_mcp_presets(conn: &Connection) -> anyhow::Result<()> {
    let tx = conn.unchecked_transaction()?;

    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS session_mcp_presets (
            session_key TEXT NOT NULL,
            preset_name TEXT NOT NULL,
            channel TEXT NOT NULL,
            chat_id TEXT NOT NULL,
            agent_alias TEXT NOT NULL,
            activated_at TEXT NOT NULL DEFAULT (datetime('now')),
            revision INTEGER NOT NULL DEFAULT 1,
            PRIMARY KEY (session_key, preset_name)
        )",
    )?;

    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_session_mcp_presets_scope
         ON session_mcp_presets(channel, chat_id, agent_alias)",
    )?;

    tx.execute(
        "INSERT INTO _extensions_migrations (version) VALUES (2)",
        [],
    )?;

    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn).unwrap();
        run_migrations(&conn).unwrap(); // Should not fail on re-run

        let version: u32 = conn
            .query_row("SELECT MAX(version) FROM _extensions_migrations", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(version, 2);
    }

    #[test]
    fn migration_creates_table() {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn).unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='session_model_overrides'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
}
