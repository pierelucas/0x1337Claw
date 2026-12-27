//! Process-owned channel services shared by daemon and standalone channels.
//!
//! Services are keyed by the canonical configuration root. Multiple
//! initializations for the same root reuse the live service set; a second
//! root is rejected while services are live. [`shutdown`] stops background
//! admission, awaits coordinator teardown and releases the registry slot so
//! a later initialization (for example after a daemon reload) starts clean.
mod commands;
pub mod protocol;

use crate::learning::{LearningCommandHandler, LearningCoordinator, LearningStore, UtilityClient};
use commands::Ox1337CommandHandler;
pub use protocol::{ExtensionCommandContext, ExtensionCommandResult, PersistedRouteSelection};
use protocol::{ExtensionCommandHandler, ExtensionRoutePersistence};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use ox1337claw_config::schema::Config;
use ox1337claw_infra::extensions_store::ExtensionsStore;
use ox1337claw_memory::adaptive_memory::AdaptiveMemoryStore;
use ox1337claw_tools::mcp_manager::{McpCatalog, McpProfileManager};

struct Services {
    /// Canonical configuration directory that owns this service set.
    root: PathBuf,
    commands: Ox1337CommandHandler,
    dreaming: LearningCommandHandler,
    coordinator: Arc<LearningCoordinator>,
}

/// The registry holds at most one live service set, keyed by canonical root.
/// A `Mutex` (not `OnceCell`) so `shutdown` can release the slot for a
/// subsequent initialization after a daemon reload.
static SERVICES: OnceLock<Mutex<Option<Arc<Services>>>> = OnceLock::new();

fn registry() -> &'static Mutex<Option<Arc<Services>>> {
    SERVICES.get_or_init(|| Mutex::new(None))
}

fn lock_registry() -> std::sync::MutexGuard<'static, Option<Arc<Services>>> {
    registry().lock().unwrap_or_else(|e| e.into_inner())
}

/// Snapshot of the live services, if any.
fn current() -> Option<Arc<Services>> {
    lock_registry().clone()
}

/// Canonical configuration root that keys the service set.
fn canonical_root(config: &Config) -> anyhow::Result<PathBuf> {
    let dir = config
        .config_path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Missing config directory"))?;
    Ok(dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf()))
}

pub async fn initialize(config: &Config) -> anyhow::Result<()> {
    let root = canonical_root(config)?;

    // Fast path: already live for this root, or reject a different root.
    {
        let guard = lock_registry();
        if let Some(existing) = guard.as_ref() {
            if existing.root == root {
                return Ok(());
            }
            anyhow::bail!(
                "native services already live for root {}; shut them down before initializing {}",
                existing.root.display(),
                root.display()
            );
        }
    }

    // Slow path: build outside the lock so no guard is held across await.
    let services = build(config, root.clone()).await?;

    // Install with a double-check against a concurrent initializer.
    let mut guard = lock_registry();
    if let Some(existing) = guard.as_ref() {
        if existing.root == root {
            // Another task built the same root first; drop our duplicate.
            drop(guard);
            services.coordinator.stop().await?;
            return Ok(());
        }
        anyhow::bail!(
            "native services already live for root {}; shut them down before initializing {}",
            existing.root.display(),
            root.display()
        );
    }
    *guard = Some(Arc::new(services));
    Ok(())
}

/// Stop background admission, await coordinator teardown and release the
/// registry slot. Safe to call when no services are live.
pub async fn shutdown() -> anyhow::Result<()> {
    let services = lock_registry().take();
    if let Some(services) = services {
        services.coordinator.stop().await?;
    }
    Ok(())
}

async fn build(config: &Config, root: PathBuf) -> anyhow::Result<Services> {
    let dir = config
        .config_path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Missing config directory"))?;
    config.validate_native_settings()?;
    let path = dir.join(&config.mcp_presets.registry);
    let catalog = if path.try_exists()? {
        anyhow::ensure!(
            path.canonicalize()?.starts_with(dir.canonicalize()?),
            "MCP catalog outside configuration directory"
        );
        McpCatalog::load(&path)?
    } else {
        McpCatalog::default()
    };
    let store = Arc::new(ExtensionsStore::open_from_data_dir(&config.data_dir)?);
    let presets = Some(Arc::new(McpProfileManager::new(
        Arc::new(catalog),
        store.clone(),
    )));
    let memory = Arc::new(AdaptiveMemoryStore::open(store.path())?);
    let jobs = Arc::new(LearningStore::open(store.path())?);
    let policy = &config.learning;
    let utility = if config
        .model_routes
        .iter()
        .any(|r| r.hint.eq_ignore_ascii_case(&policy.model))
        || config
            .providers
            .models
            .iter_entries()
            .any(|(_, alias, _)| alias.eq_ignore_ascii_case(&policy.model))
    {
        Some(Arc::new(UtilityClient::from_config(
            config,
            &policy.model,
            std::time::Duration::from_secs(policy.rem.timeout_seconds),
            policy.rem.max_input_tokens,
            policy.rem.max_output_tokens,
        )?))
    } else {
        None
    };
    let coordinator = Arc::new(LearningCoordinator::with_utility_client(
        policy.clone(),
        jobs,
        utility,
    ));
    if policy.auto_start {
        coordinator.start().await?;
    }
    Ok(Services {
        root,
        commands: Ox1337CommandHandler::with_managers(store, presets, Some(memory)),
        dreaming: LearningCommandHandler::new(Arc::clone(&coordinator)),
        coordinator,
    })
}

pub async fn dispatch(ctx: &ExtensionCommandContext, command: &str) -> ExtensionCommandResult {
    let Some(services) = current() else {
        return ExtensionCommandResult::NotHandled;
    };
    if command == "dreaming" {
        services.dreaming.handle(ctx).await
    } else {
        services.commands.handle_command(ctx, command)
    }
}

pub fn load_persisted_route(key: &str) -> Option<PersistedRouteSelection> {
    current()?.commands.load_route(key)
}

pub fn notify_route_set(key: &str, selection: &PersistedRouteSelection) {
    if let Some(services) = current() {
        services.commands.on_route_set(key, selection);
    }
}

pub fn notify_route_cleared(key: &str) {
    if let Some(services) = current() {
        services.commands.on_route_cleared(key);
    }
}

/// Keep background admission closed until every concurrent channel turn exits.
///
/// Holds an `Arc` to the owning coordinator rather than a `&'static`
/// scheduler reference so the service set can be shut down and replaced
/// across a daemon reload without dangling references.
#[must_use]
pub struct ForegroundTurn(Arc<LearningCoordinator>);

impl Drop for ForegroundTurn {
    fn drop(&mut self) {
        self.0.scheduler.notify_foreground_end();
    }
}

pub fn foreground_turn() -> Option<ForegroundTurn> {
    let services = current()?;
    services.coordinator.scheduler.notify_foreground_start();
    Some(ForegroundTurn(Arc::clone(&services.coordinator)))
}

/// Resolve only explicit registry choices. Agent and user overrides stay authoritative.
pub fn registry_route(
    config: &Config,
    key: &str,
    private: bool,
    automatic: bool,
) -> anyhow::Result<Option<ox1337claw_providers::model_registry::ResolvedTarget>> {
    let policy = &config.model_registry;
    let mut reference = if automatic {
        policy.default_model.as_deref()
    } else {
        None
    };
    if policy.uncensored.enabled
        && (private || !policy.uncensored.private_chats_only)
        && let Some(services) = current()
    {
        let scope = ox1337claw_api::session_scope::SessionScope::from_canonical_key(key);
        if services
            .commands
            .store
            .get_override(&scope)?
            .is_some_and(|row| row.uncensored_enabled)
        {
            reference = Some(policy.uncensored_default.as_deref().unwrap_or("uncensored"));
        }
    }
    reference
        .map(|name| {
            ox1337claw_providers::model_registry::resolve_model_ref(
                config,
                name,
                policy.allow_direct_model_ref,
            )
        })
        .transpose()
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Test-only handle that counts live `ForegroundTurn` guards so tests can
    /// assert admission closes and reopens around a turn.
    static FOREGROUND_DEPTH: AtomicUsize = AtomicUsize::new(0);

    fn test_config(root: &std::path::Path) -> Config {
        let mut config = Config::default();
        config.config_path = root.join("config.toml");
        config.data_dir = root.join("data");
        config
    }

    #[tokio::test]
    async fn native_lifecycle_reinitialize_same_root_reuses_services() {
        let dir = std::env::temp_dir().join(format!("ox1337-lifecycle-same-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = test_config(&dir);

        shutdown().await.unwrap();
        initialize(&config).await.unwrap();
        let first = current().expect("services live after first initialize");
        initialize(&config).await.unwrap();
        let second = current().expect("services live after second initialize");
        assert!(Arc::ptr_eq(&first, &second), "same root must reuse services");
        shutdown().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn native_lifecycle_rejects_different_root_while_live() {
        let dir_a = std::env::temp_dir().join(format!("ox1337-lifecycle-a-{}", uuid::Uuid::new_v4()));
        let dir_b = std::env::temp_dir().join(format!("ox1337-lifecycle-b-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir_a).unwrap();
        std::fs::create_dir_all(&dir_b).unwrap();

        shutdown().await.unwrap();
        initialize(&test_config(&dir_a)).await.unwrap();
        let result = initialize(&test_config(&dir_b)).await;
        assert!(result.is_err(), "different root must be rejected while live");
        let msg = format!("{:#}", result.unwrap_err());
        assert!(msg.contains("already live"), "unexpected error: {msg}");
        shutdown().await.unwrap();

        // After shutdown a different root is accepted.
        initialize(&test_config(&dir_b)).await.unwrap();
        shutdown().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir_a);
        let _ = std::fs::remove_dir_all(&dir_b);
    }

    #[tokio::test]
    async fn native_lifecycle_shutdown_releases_slot() {
        let dir = std::env::temp_dir().join(format!("ox1337-lifecycle-stop-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = test_config(&dir);

        shutdown().await.unwrap();
        assert!(current().is_none(), "registry starts empty");
        initialize(&config).await.unwrap();
        assert!(current().is_some(), "services live after initialize");
        shutdown().await.unwrap();
        assert!(current().is_none(), "registry empty after shutdown");
        // Re-initialize after shutdown works (daemon reload path).
        initialize(&config).await.unwrap();
        assert!(current().is_some(), "services live after re-initialize");
        shutdown().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn native_lifecycle_foreground_turn_without_services_is_none() {
        shutdown().await.unwrap();
        assert!(foreground_turn().is_none(), "no foreground turn without services");
    }

    #[tokio::test]
    async fn native_lifecycle_foreground_turn_closes_and_reopens_admission() {
        let dir = std::env::temp_dir().join(format!("ox1337-lifecycle-fg-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = test_config(&dir);

        shutdown().await.unwrap();
        initialize(&config).await.unwrap();
        {
            let turn = foreground_turn().expect("foreground turn with live services");
            FOREGROUND_DEPTH.fetch_add(1, Ordering::SeqCst);
            drop(turn);
            FOREGROUND_DEPTH.fetch_sub(1, Ordering::SeqCst);
        }
        assert_eq!(FOREGROUND_DEPTH.load(Ordering::SeqCst), 0);
        // After the turn drops, a new turn can be admitted.
        assert!(foreground_turn().is_some(), "admission reopens after turn drop");
        shutdown().await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn native_lifecycle_dispatch_without_services_not_handled() {
        shutdown().await.unwrap();
        let ctx = ExtensionCommandContext {
            channel: "test".to_string(),
            session_key: "test_chat_test".to_string(),
            sender: "user".to_string(),
            agent_alias: "assistant".to_string(),
            args: String::new(),
            is_private_chat: true,
            uncensored: Default::default(),
            memory: Default::default(),
        };
        let result = dispatch(&ctx, "uc").await;
        assert!(matches!(result, ExtensionCommandResult::NotHandled));
    }
}
