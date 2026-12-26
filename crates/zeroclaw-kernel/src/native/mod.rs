//! Process-owned channel services shared by daemon and standalone channels.
mod commands;
pub mod protocol;

use crate::learning::{LearningCommandHandler, LearningCoordinator, LearningStore, UtilityClient};
use commands::Ox1337CommandHandler;
pub use protocol::{ExtensionCommandContext, ExtensionCommandResult, PersistedRouteSelection};
use protocol::{ExtensionCommandHandler, ExtensionRoutePersistence};
use std::sync::Arc;
use tokio::sync::OnceCell;
use zeroclaw_config::schema::Config;
use zeroclaw_infra::extensions_store::ExtensionsStore;
use zeroclaw_memory::adaptive_memory::AdaptiveMemoryStore;
use zeroclaw_tools::mcp_manager::{McpCatalog, McpProfileManager};

struct Services {
    commands: Ox1337CommandHandler,
    dreaming: LearningCommandHandler,
}
static SERVICES: OnceCell<Services> = OnceCell::const_new();

pub async fn initialize(config: &Config) -> anyhow::Result<()> {
    SERVICES.get_or_try_init(|| build(config)).await?;
    Ok(())
}

async fn build(config: &Config) -> anyhow::Result<Services> {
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
    let presets = Some(Arc::new(McpProfileManager::new(Arc::new(catalog))));
    let store = Arc::new(ExtensionsStore::open_from_data_dir(&config.data_dir)?);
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
        commands: Ox1337CommandHandler::with_managers(store, presets, Some(memory)),
        dreaming: LearningCommandHandler::new(coordinator),
    })
}

pub async fn dispatch(ctx: &ExtensionCommandContext, command: &str) -> ExtensionCommandResult {
    let Some(services) = SERVICES.get() else {
        return ExtensionCommandResult::NotHandled;
    };
    if command == "dreaming" {
        services.dreaming.handle(ctx).await
    } else {
        services.commands.handle_command(ctx, command)
    }
}

pub fn load_persisted_route(key: &str) -> Option<PersistedRouteSelection> {
    SERVICES.get()?.commands.load_route(key)
}

pub fn notify_route_set(key: &str, selection: &PersistedRouteSelection) {
    if let Some(services) = SERVICES.get() {
        services.commands.on_route_set(key, selection);
    }
}

pub fn notify_route_cleared(key: &str) {
    if let Some(services) = SERVICES.get() {
        services.commands.on_route_cleared(key);
    }
}

/// Keep background admission closed until every concurrent channel turn exits.
#[must_use]
pub struct ForegroundTurn(&'static crate::learning::LearningScheduler);

impl Drop for ForegroundTurn {
    fn drop(&mut self) {
        self.0.notify_foreground_end();
    }
}

pub fn foreground_turn() -> Option<ForegroundTurn> {
    let scheduler = &SERVICES.get()?.dreaming.coordinator.scheduler;
    scheduler.notify_foreground_start();
    Some(ForegroundTurn(scheduler))
}

/// Resolve only explicit registry choices. Agent and user overrides stay authoritative.
pub fn registry_route(
    config: &Config,
    key: &str,
    private: bool,
    automatic: bool,
) -> anyhow::Result<Option<zeroclaw_providers::model_registry::ResolvedTarget>> {
    let policy = &config.model_registry;
    let mut reference = if automatic {
        policy.default_model.as_deref()
    } else {
        None
    };
    if policy.uncensored.enabled
        && (private || !policy.uncensored.private_chats_only)
        && let Some(services) = SERVICES.get()
    {
        let scope = zeroclaw_api::session_scope::SessionScope::from_canonical_key(key);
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
            zeroclaw_providers::model_registry::resolve_model_ref(
                config,
                name,
                policy.allow_direct_model_ref,
            )
        })
        .transpose()
        .map_err(Into::into)
}
