use ox1337claw_api::session_scope::SessionScope;
use ox1337claw_memory::adaptive_memory::store::{AdaptiveMemoryStore, MemoryCategory};

fn test_scope() -> SessionScope {
    SessionScope::new("test", "chat1", "agent")
}

fn other_scope() -> SessionScope {
    SessionScope::new("test", "chat2", "agent")
}

#[test]
fn forget_entry_clears_content_and_sets_tombstone() {
    let dir = tempfile::tempdir().unwrap();
    let store = AdaptiveMemoryStore::open(&dir.path().join("test.db")).unwrap();
    let scope = test_scope();

    let id = store
        .store_entry(&scope, MemoryCategory::Fact, "sensitive data", 0.9, "test")
        .unwrap();

    // Entry is visible before forget
    let entries = store.list_entries(&scope, 10, 0.0).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].content, "sensitive data");

    // Forget it
    let changed = store.forget_entry(&scope, &id).unwrap();
    assert!(changed);

    // Entry is no longer returned by list_entries
    let entries = store.list_entries(&scope, 10, 0.0).unwrap();
    assert_eq!(entries.len(), 0);
}

#[test]
fn forget_entry_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let store = AdaptiveMemoryStore::open(&dir.path().join("test.db")).unwrap();
    let scope = test_scope();

    let id = store
        .store_entry(&scope, MemoryCategory::Fact, "data", 0.9, "test")
        .unwrap();

    assert!(store.forget_entry(&scope, &id).unwrap());
    // Second forget returns false (already forgotten)
    assert!(!store.forget_entry(&scope, &id).unwrap());
}

#[test]
fn forget_entry_respects_scope() {
    let dir = tempfile::tempdir().unwrap();
    let store = AdaptiveMemoryStore::open(&dir.path().join("test.db")).unwrap();
    let scope = test_scope();
    let other = other_scope();

    let id = store
        .store_entry(&scope, MemoryCategory::Fact, "data", 0.9, "test")
        .unwrap();

    // Wrong scope cannot forget
    assert!(!store.forget_entry(&other, &id).unwrap());

    // Entry still visible in original scope
    let entries = store.list_entries(&scope, 10, 0.0).unwrap();
    assert_eq!(entries.len(), 1);
}

#[test]
fn restore_entry_blocked_after_forget() {
    let dir = tempfile::tempdir().unwrap();
    let store = AdaptiveMemoryStore::open(&dir.path().join("test.db")).unwrap();
    let scope = test_scope();

    let id = store
        .store_entry(&scope, MemoryCategory::Fact, "data", 0.9, "test")
        .unwrap();

    store.forget_entry(&scope, &id).unwrap();

    // Restore must not resurrect a forgotten entry
    assert!(!store.restore_entry(&scope, &id).unwrap());

    // Still not visible
    let entries = store.list_entries(&scope, 10, 0.0).unwrap();
    assert_eq!(entries.len(), 0);
}

#[test]
fn archive_entry_blocked_after_forget() {
    let dir = tempfile::tempdir().unwrap();
    let store = AdaptiveMemoryStore::open(&dir.path().join("test.db")).unwrap();
    let scope = test_scope();

    let id = store
        .store_entry(&scope, MemoryCategory::Fact, "data", 0.9, "test")
        .unwrap();

    store.forget_entry(&scope, &id).unwrap();

    // Archive must not touch a forgotten entry
    assert!(!store.archive_entry(&scope, &id).unwrap());
}

#[test]
fn update_entry_blocked_after_forget() {
    let dir = tempfile::tempdir().unwrap();
    let store = AdaptiveMemoryStore::open(&dir.path().join("test.db")).unwrap();
    let scope = test_scope();

    let id = store
        .store_entry(&scope, MemoryCategory::Fact, "data", 0.9, "test")
        .unwrap();

    store.forget_entry(&scope, &id).unwrap();

    // Update must fail with EntryNotFound for forgotten entries
    let result = store.update_entry(&scope, &id, "new content", 1, None, None);
    assert!(result.is_err());
}

#[test]
fn store_entry_after_forget_creates_new_entry() {
    let dir = tempfile::tempdir().unwrap();
    let store = AdaptiveMemoryStore::open(&dir.path().join("test.db")).unwrap();
    let scope = test_scope();

    let id1 = store
        .store_entry(&scope, MemoryCategory::Fact, "data", 0.9, "test")
        .unwrap();
    store.forget_entry(&scope, &id1).unwrap();

    // Storing the same content again must create a new entry (dedup ignores forgotten rows)
    let id2 = store
        .store_entry(&scope, MemoryCategory::Fact, "data", 0.9, "test")
        .unwrap();
    assert_ne!(id1, id2);

    // New entry is visible
    let entries = store.list_entries(&scope, 10, 0.0).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, id2);
    assert_eq!(entries[0].content, "data");
}

#[test]
fn forget_entry_does_not_affect_other_entries() {
    let dir = tempfile::tempdir().unwrap();
    let store = AdaptiveMemoryStore::open(&dir.path().join("test.db")).unwrap();
    let scope = test_scope();

    let id1 = store
        .store_entry(&scope, MemoryCategory::Fact, "keep me", 0.9, "test")
        .unwrap();
    let id2 = store
        .store_entry(&scope, MemoryCategory::Fact, "forget me", 0.8, "test")
        .unwrap();

    store.forget_entry(&scope, &id2).unwrap();

    let entries = store.list_entries(&scope, 10, 0.0).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, id1);
    assert_eq!(entries[0].content, "keep me");
}

#[test]
fn migration_adds_forgotten_at_to_existing_db() {
    // Simulate a pre-migration-004 database without the forgotten_at column
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("legacy.db");

    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE adaptive_memory_entries (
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
                expires_at TEXT
            )",
        )
        .unwrap();
    }

    // Opening with AdaptiveMemoryStore must apply migration 004
    let store = AdaptiveMemoryStore::open(&db_path).unwrap();
    let scope = test_scope();

    let id = store
        .store_entry(&scope, MemoryCategory::Fact, "legacy data", 0.9, "test")
        .unwrap();
    assert!(store.forget_entry(&scope, &id).unwrap());

    let entries = store.list_entries(&scope, 10, 0.0).unwrap();
    assert_eq!(entries.len(), 0);
}
