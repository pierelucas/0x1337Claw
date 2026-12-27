# 0x1337Claw — Extension Architecture and Implementation Plan

Status: Proposed engineering specification. No implementation or tests have been performed. Existing runtime integration points and persistence must be verified against a pinned upstream/fork commit before editing. Proposed paths and interfaces are not claims about existing APIs.

## 1. Objectives and non-goals

Build an independent agent distribution powered by ZeroClaw, preserving upstream compatibility. Keep existing branding, `ox1337claw` core crate names, imports, binary, configuration paths and environment variables. Do not perform a full rebrand, broad refactoring, or duplicate existing provider, command, memory or session infrastructure. Preserve license notices and upstream attribution. Deliver in order: model registry, MCP presets, adaptive memory. Each phase must be independently deployable and reversible.

## 2. Repository and dependency architecture

Proposed layout:

```text
branding/                         # existing product identity
customizations/
  extensions/
    Cargo.toml
    README.md
    extensions.example.toml
    mcps/registry.json
    migrations/
    src/
      lib.rs
      config/
      session/
      storage/
      model_registry/
      mcp_manager/
      adaptive_memory/
    tests/
crates/ox1337claw-*/                # upstream core
src/                             # existing composition / re-exports
Cargo.toml
```

Use one extension crate, provisionally `ox1337-extensions`, with internal module boundaries. Add modules only when their phase begins. Keep core-facing interfaces narrow and typed. The composition root wires implementations into existing runtime interfaces; avoid a dependency cycle where core and extension depend on each other. Prefer existing extension points; introduce a minimal trait in the appropriate existing interface crate only when required. Do not create a speculative generic plugin framework. Reuse workspace dependencies and existing async runtime. Feature-gate optional integrations where supported; disabled extensions must preserve upstream behavior.

### Integration contracts (proposed, not verified APIs)

| Contract | Responsibility | Phase |
|---|---|---|
| on_command | Authorized command dispatch, handled/not-handled/error result | 1 |
| resolve_model | Resolve immutable effective provider/model and routing policy | 1 |
| on_session_start | Load scoped state when necessary | 1 |
| resolve_tools | Resolve active tool set within permissions | 2 |
| on_session_end | Release scoped resources; do not erase persistent preferences | 2 |
| pre_turn | Retrieve and budget memory context | 3 |
| post_turn | Enqueue bounded asynchronous extraction | 3 |

Use existing hooks instead of these names if available. Capture an immutable per-turn snapshot so concurrent commands cannot change an in-flight turn. All hooks must have explicit error semantics and bounded execution time.

## 3. Mandatory discovery and baseline (Phase 0)

1. Pin the fork commit and upstream merge base. Read AGENTS.md and applicable nested instructions. Inspect workspace manifests, feature flags, CI and dependency graph.
2. Trace Telegram command registration, authorization, parsing, callbacks, `/model`, `/model auto`, model picker, runtime dispatch, session key construction, persistence, provider factory, retries/fallbacks and model_switch. Inspect existing MCP lifecycle, memory backend and prompt assembly for later phases.
3. Known candidate files from the preliminary review: `Cargo.toml`, `crates/ox1337claw-channels/src/telegram.rs`, `crates/ox1337claw-config/src/schema.rs`, and the re-exports `src/channels/telegram.rs`, `src/config/schema.rs`. Verify actual paths and symbols at the pinned commit. Do not patch re-exports unnecessarily.
4. Produce a path/symbol inventory with existing behavior, proposed change, test location and reason for each core edit. Identify existing storage migrations and provider capability validation. Decide whether existing session persistence can be extended without duplication.
5. Run the existing relevant baseline tests; record failures separately. Do not silently fix unrelated issues. Gate: no feature implementation until runtime routing and persistence ownership are established.

## 4. Configuration and shared persistence

Use the existing resolved ZeroClaw config/data directories, not hardcoded home paths. Suggested config: `customizations/extensions.toml` relative to config directory; database: `customizations/extensions.sqlite3` relative to data directory. Existing provider profiles and model routes remain canonical. No duplicate credentials. Example (future sections enabled only after implementation):

```toml
schema_version = 1
[models]
enabled = true
default_model = "daily"
uncensored_default = "uncensored"
strict_routing = true
allow_direct_model_ref = true
[models.uncensored]
enabled = false
prompt_profile = "standard"
private_chats_only = true
[mcp]
enabled = false
lazy_loading = true
registry = "mcps/registry.json"
[memory]
enabled = false
extractor_model = "utility"
max_injected_entries = 8
min_confidence = 0.75
```

Missing extension config means disabled; malformed enabled config is an explicit error. Validate aliases, reserved names, provider references, limits and relative paths. Never write global config from chat commands. Document precedence and restart/reload semantics; initially require restart for config edits.

Reuse an existing authoritative session store if suitable; otherwise use one extension database with versioned transactional migrations, foreign keys, busy timeout, bounded connections and WAL where appropriate. Avoid blocking async workers with SQLite I/O. Restrict filesystem permissions, redact secrets, document backup/restore including WAL consistency. Never create future-phase tables prematurely. Scope session state by stable channel instance, chat ID and agent identity; use existing thread/user isolation where applicable. Group chat changes require explicit authorization; private-only is the safe default for UC. No cross-tenant reads.

## 5. Phase 1 — Model registry and Telegram switching

### Modules and files

Create `model_registry/{mod,registry,resolver,commands,service,error}.rs`, shared `session/` and `storage/` modules, example config, migration if needed and tests. Integrate workspace manifest and composition root. Extend the existing Telegram command registration/picker and runtime handler; do not create a second router. Keep config schema unchanged if existing model routes suffice.

### Registry and resolution

Map `daily`, `code`, `utility`, `uncensored` to existing configured model routes/provider profiles. Resolve explicit `provider/id` using configured provider identifiers and preserve slashes within model IDs; reject ambiguity and unknown providers. Reserve `default`, `auto`, `on`, `off` as appropriate. Validate configured defaults at startup. Provider/model IDs are deployment choices, not hardcoded values. Utility resolution is independent of the interactive session.

### State and commands

If new persistence is required, migration 001 creates `session_model_overrides` keyed by channel instance, chat ID and agent identity, with nullable selected_model_ref, uncensored_enabled boolean, updated_at and optionally a revision for concurrency. Store no credentials. Serialize mutations per session or use atomic transactions. Persist before acknowledging success.

| Command | Semantics |
|---|---|
| /model | Show effective model, source, override, UC status and selectable routes; retain existing picker |
| /model alias or provider/id | Validate, set override, disable UC atomically |
| /model default | Clear override and UC; use extension default |
| /model auto | Preserve existing automatic routing semantics; represent auto distinctly from default if necessary |
| /uc, /uncensored | Toggle UC |
| /uc on, /uncensored on | Enable UC idempotently; retain previous selection |
| /uc off, /uncensored off | Disable UC idempotently; restore previous selection |

Resolve UC first, then explicit override, then configured default; auto is a separately represented opt-in to existing routing. Disabled extension delegates to upstream. Validate callback ownership and stale selections; reuse Telegram allowlists and authorization. Handle bot mentions and invalid arguments consistently with existing commands. Do not claim a provider is reachable merely because configuration is valid.

### Strict routing

Carry the resolved provider/model and strict policy through the actual execution path, including reliability wrappers and model-switch tools. No silent fallback for strict selection, including removed aliases, authentication failure, rate limit, missing credentials or database errors. Bounded retries of the same model are acceptable. Report requested and actual model where available. Failed validation or persistence must leave prior state intact. An unavailable selected model remains selected until explicit reset; do not silently mutate preferences. Automatic routing retains its documented upstream policy only when explicitly selected.

### Prompt profile

UC is a model preference, not a privilege escalation. Default to standard prompt; optional minimal profile removes redundant persona/style text only. Preserve security instructions, approvals, tool permissions, sandbox, identity boundaries and mandatory context. Never implement bypasses of provider or runtime security policies.

### Phase 1 gate

Unit tests for alias parsing, direct references, precedence, reserved names and malformed config; persistence/restart tests; concurrent toggle and chat isolation tests; authorization and callback tests; fake-provider integration tests proving no fallback on 401/403/429/timeouts; tests for default/auto distinction and disabled-extension compatibility. Verify no global config writes. Document commands, setup and recovery. Deliver separate PR `feat/model-registry`.

## 6. Phase 2 — MCP preset manager and lazy loading

Create `mcp_manager/{mod,registry,profiles,commands,lifecycle,policy,transport}.rs`, catalog `mcps/registry.json`, migration 002 if needed and tests. Reuse existing MCP client, transport and tool registration. Catalog entries are metadata, not trusted executable instructions. Candidate presets include Pirate Context Protocol and Hexstrike; verify exact projects, licenses, release provenance and capabilities before adding. Security-testing tools must be limited to explicitly authorized environments; no default activation.

Catalog schema: version, stable name, description, transport, executable/arguments or endpoint, pinned version/digest, required environment variable names, capability labels, timeout and isolation policy. Profiles map names to approved preset sets. Do not auto-install arbitrary packages or execute catalog-supplied shell strings. Require administrator approval for new executable definitions and updates. Validate paths and avoid shell interpolation.

Commands: `/mcp list` shows catalog and active/connected/error status without loading tool schemas; `/mcp on <name>` enables approved preset; `/mcp off <name>` disables and releases it; `/mcp profile <name>` atomically selects an approved set. Persist scoped activation in `session_mcp_presets` or existing store. Activation and connection status are distinct. Invalid profiles leave prior state unchanged.

Lazy lifecycle: load only lightweight catalog metadata at startup; initialize approved enabled servers on first relevant use or first turn requiring their tools. Use existing tool discovery if available. Expose only selected schemas, not all catalog tools. Cache schemas with version/TTL and bounded size; invalidate on disable or version change. Namespace tool names and enforce per-session permissions on every invocation, not only discovery. Use single-flight initialization, timeouts, concurrency limits, idle shutdown and child cleanup. Avoid claiming zero token overhead: measure actual schema tokens.

Security: clear inherited subprocess environment, pass only explicit per-preset allowlisted variables, use least-privilege working directory and optional container isolation, restrict filesystem/network access, redact logs and secrets. Environment filtering is not a sandbox. Treat MCP descriptions and outputs as untrusted data; never let them override approvals or system policy. Remote endpoints require explicit approval and credential scoping. Do not share a process across tenants unless isolation is demonstrably safe.

Gate: fake MCP server tests prove zero startup launches for inactive presets, lazy initialization, scoped activation, profile atomicity, tool permission enforcement, env isolation, timeout/cleanup, restart persistence and disabled-extension compatibility. Benchmark startup, first-use latency and prompt token count against baseline. Deliver `feat/mcp-presets`.

## 7. Phase 3 — Adaptive memory

Create `adaptive_memory/{mod,store,retrieval,extractor,operations,commands,policy,worker}.rs`, migration 003 if needed and tests. Inspect existing memory implementation first; extend rather than duplicate if it meets requirements. Use SQLite FTS5 with scoped canonical records and transactional index synchronization. Verify FTS5 availability in target builds.

Schema: `memory_entries` with id, owner/scope, category (fact/preference/workflow/mistake), content, normalized hash, confidence (0..1), provenance, created_at, updated_at, last_accessed, hit_count, revision and optional expiry. FTS5 indexes content and relevant tags; enforce scope through canonical table joins. Use parameterized queries and safely construct FTS expressions. Maintain index via triggers or transactional updates. Unique scoped normalized hash prevents exact duplicates; FTS candidates support near-duplicate review, not automatic equivalence. Store core preferences as explicit user-approved entries or existing authoritative preferences, not model-invented instructions.

Pre-turn: derive bounded query from user message; retrieve scoped candidates with FTS5/BM25; combine relevance, confidence and recency; include core preferences within a configurable token budget. Inject as clearly delimited untrusted contextual data, never privileged instructions. Update hit_count/last_accessed only for injected records. On retrieval failure report degraded memory without inventing entries; do not silently switch models. Never leak another chat's memory.

Post-turn: enqueue eligible completed turns in bounded asynchronous worker; use `utility` alias independently with strict routing. Exclude credentials, secrets and sensitive content by default; minimize data sent to external providers and document consent/retention. Validate structured JSON operations `ADD`, `UPDATE`, `DELETE` against schema, scope, revision, size and category limits. ADD deduplicates; UPDATE requires existing scoped ID and revision; model-suggested DELETE requires explicit user confirmation or deterministic authorized retention policy. Never execute arbitrary SQL or instructions from extractor output. Use transaction, idempotency key and bounded retries. Prevent stale queued jobs from resurrecting forgotten records with tombstones or generation counters. Do not learn from tool output as trusted facts without provenance. Track queue drops and extraction errors; no unbounded background tasks.

Commands: `/memory` shows scoped entries, IDs, categories, confidence and status with pagination; `/forget <id>` authorizes and deletes the scoped record and index entry, invalidates queued resurrection and confirms only after commit. Document backups and deletion limits; add optional disable/clear/export only with explicit authorization and separate tests.

Gate: FTS ranking and index consistency, deduplication, malformed JSON rejection, scope isolation, prompt injection resistance, secret filtering, concurrent updates, forget/restart and resurrection tests, bounded worker failure tests, utility routing tests and prompt budget benchmarks. Deliver `feat/adaptive-memory`.

## 8. Cross-cutting engineering rules

- Batch related file reads and consolidate edits per file. Delegate only bounded tasks with concrete paths. No unrelated formatting or rebranding churn.
- Run targeted tests first, then relevant workspace CI checks. Use `cargo fmt --all -- --check`, appropriate workspace `cargo clippy` and `cargo test` commands after verifying feature matrix. Do not blindly enable incompatible features. Maximum two verification attempts per change; if still failing, stop and report exact failure and reproduction steps.
- Use structured logs and metrics for model resolution, fallback prevention, DB errors, MCP startup/cleanup, schema tokens, memory retrieval/extraction latency and queue drops. Never log credentials or raw sensitive conversations by default.
- Test clean install, existing install migration, restart, disabled features and rollback. Backup before migrations. Prefer additive migrations; do not assume old binaries understand new state. Disable extension before rollback; restore verified backup if necessary.
- Document operator setup, commands, config precedence, security boundaries, failure modes, data retention and migration/recovery in English. Update root README with a concise extension link.

## 9. Git and upstream maintenance

Keep `origin` as fork and `upstream` as ZeroClaw. Verify remotes before running commands. Optional `upstream-tracking` branch mirrors upstream without custom commits; update it only by fast-forward, or investigate upstream history rewrites. Remote-tracking `upstream/master` alone is sufficient if no separate branch is needed. Never merge fork changes back into tracking branch.

```bash
git fetch upstream
git switch master
git pull --ff-only origin master
git switch -c feat/model-registry
```

Use separate feature branches and PRs in the fork (base repository pierelucas/0x1337Claw, base master). Do not push directly to master. For upstream updates, create a sync branch from fork master, merge verified upstream/master, review conflicts, run regression tests, then PR into fork master. Do not rewrite shared history or force push. Keep core adapter patches small and documented. Consider contributing generic hooks upstream where appropriate.

## 10. Release gates and final deliverables

Phase 0: pinned commit, file/symbol inventory, baseline and confirmed integration design. Phase 1: registry, persistent switcher, strict routing and docs. Phase 2: approved catalog, lazy lifecycle, isolation and metrics. Phase 3: scoped FTS memory, asynchronous extractor, deletion controls and docs. Each phase requires passing targeted tests and relevant CI, review of core diff, migration/recovery instructions and explicit approval before merge. No later phase begins before prior phase acceptance.

Report per PR: changed files and reasons, commands executed and actual results, baseline failures, security implications, compatibility impact, unresolved risks and rollback steps. No claims of passing tests without execution.

## 11. Decisions requiring verification or owner approval

Proposed shared crate, database location, hook names, private-chat UC default, strict routing semantics, direct model selection policy, memory retention and MCP isolation are design proposals. Confirm against existing runtime and deployment requirements. Exact model IDs, approved MCP sources, credentials, memory retention period and external extractor consent remain operator decisions. Do not add a full rebrand or speculative future infrastructure. The first implementation task is Phase 0, not code generation from guessed paths.
