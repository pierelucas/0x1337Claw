# 0x1337Claw — Full Rebrand and Native Core Integration

Status: implementation specification; repository state must be verified before edits. Supersedes earlier extension-layout decisions, not functional or security acceptance criteria. Target: `pierelucas/0x1337Claw`.

## 1. Objectives and invariants

- Product identity: `0x1337Claw`; executable and CLI: `0x1337claw`; Rust package prefix: `ox1337claw` (letter o, because Rust identifiers cannot start with a digit); environment prefix: `OX1337CLAW_`; default state root: `~/.0x1337claw`.
- Remove the extension architecture, not modularity. Native model registry, session switching, MCP manager, adaptive memory, skill engine, learning coordinator and dreaming scheduler are mandatory compiled components. No extension enable flag, optional dependency or alternative legacy execution path for these components.
- Individual plugins, external integrations, MCP servers and installed skills are opt-in. The native skill engine and learning pipeline are always present. In the default autonomous-learning mode, safe learned skills can become active under the configured hybrid approval policy; imported/manual skills require explicit activation. Provide a runtime review-only mode for users who want explicit approval of every learned skill. Never grant tool permissions by activating a skill.
- Utility model is optional configuration, not an optional subsystem. No utility model means deterministic maintenance only, no silent fallback. Runtime pause, budget limits, privacy controls and cancellation remain available.
- Preserve user data, session identities, model overrides, memory provenance, forget tombstones, skill versions, pending approvals, MCP settings, job checkpoints and credentials. Preserve foreground priority and existing security policies, including in `/uc` mode.
- Preserve copyright, license, attribution and upstream history. Rebranding is not a license change or a claim of original authorship.

## 2. Phase R0 — audit and baseline

Read AGENTS.md and all existing build plans. Inspect actual workspace members, crate dependency graph, feature flags, extension call sites, configuration loaders, database migrations, skill registry, runtime hooks, packaging, service definitions, Docker, CI, docs and external interfaces. Inventory all case variants of ZeroClaw and extension identifiers using tracked-file searches. Classify references as runtime identity, compatibility, attribution or third-party dependency. Record actual paths, current commit, dirty state, baseline tests and known failures. Verify which previous dreaming completion tasks are truly functional; do not mark placeholders complete. Create a migration inventory with old/new paths and identifiers. Do not start destructive changes until a backup/restore test exists. Work on `feat/native-core-rebrand` from the actual default branch; use small reviewable commits and no direct push to master.

## 3. Phase R1 — native module relocation

Use existing workspace boundaries, not a new monolithic crate. Proposed target ownership (names are illustrative until audit):

| Current responsibility | Native owner |
|---|---|
| model_registry | config/provider routing and runtime session selection |
| mcp_manager | runtime MCP/tool management |
| adaptive_memory | existing memory crate/backend |
| skill adapter | existing native skill engine |
| learning coordinator, evidence, dreaming | runtime learning module |
| shared session | existing session identity owner |
| shared storage/migrations | existing persistence owner |
| extension config | native typed config schema |
| commands | existing channel/CLI command dispatcher |

Move modules using git mv where appropriate; retain tests, documentation and history. Keep dependency direction config/types -> services -> runtime -> channels/CLI. Use dependency injection or existing interfaces to avoid cycles; do not create a second runtime, registry, provider factory or database backend. Keep business logic channel-independent. Replace extension bootstrap and optional hooks with native lifecycle wiring. Register commands and services exactly once. Reuse native skill functions and existing phase-3 persistence. Keep a single learning coordinator. Remove obsolete extension crate workspace entry, feature flags, dependencies, adapters that no longer serve a boundary, and finally the extension source directory after all references and tests are migrated. Do not delete user state directories during source cleanup.

## 4. Phase R2 — unified native configuration

Consolidate extension settings into native config.toml using existing schema conventions. Preserve model aliases/default/uncensored_default, session selection, MCP presets, memory settings, skill policy, learning budgets and schedule. Remove architectural `extensions.enabled` gates. Runtime settings such as learning pause, approval mode, retention and per-integration activation remain supported. Default native services initialize once; invalid settings fail with explicit diagnostics, not silent fallback. Provide versioned config migration with conflict detection; do not silently override native settings with old extension values. Preserve unknown fields where possible or report unsupported keys. Secrets remain in existing secure credential mechanisms. Document all removed and renamed keys.

## 5. Phase R3 — state and data migration

Target layout (adapt to actual native backend):

```
~/.0x1337claw/
  config.toml
  data/
  memory/
  sessions/
  skills/
  mcps/
  plugins/
  logs/
```

Keep SQLite stores separate if existing ownership or migration safety requires it; a single physical database is not a requirement for native integration. Rename legacy extension database only if safe, preserving schema versions, FTS5 indexes, foreign keys, IDs and job state. If consolidation is needed, implement explicit transactional import and reconciliation, never copy rows blindly. Stop legacy writer before migration. Use SQLite backup API or consistent offline snapshot including WAL state; preserve permissions and secret handling. Inventory files and row counts; verify integrity_check, foreign_key_check, FTS queries, representative retrieval, skill hashes and session override resolution. Use staging, migration journal and atomic cutover where supported; make restart recovery and reruns idempotent. Never overwrite an existing destination silently. Preserve old directory read-only until explicit cleanup. Test interrupted migration and rollback. Rollback restores a consistent snapshot; warn that writes made after cutover need export/reconciliation before reverting.

Provide proposed CLI: `0x1337claw migrate --dry-run`, `0x1337claw migrate`, `0x1337claw migrate --verify`. Resolve actual CLI conventions first. No automatic deletion or network transfer of state. Maintain forget tombstones and prevent historical sessions from resurrecting deleted knowledge.

## 6. Phase R4 — full identity rename

Rename workspace packages, Rust imports, binaries, CLI help, build metadata, service units, container images, installer, completion scripts, config/state defaults, environment variables, user-agent strings, logs, Telegram identity, README, documentation, examples, screenshots and release workflows. Use `ox1337claw` for Rust identifiers and `0x1337claw` for executable/product-facing lowercase names. Verify package registry naming availability if publishing; do not publish or transfer domains without authorization. Update Cargo.lock through Cargo. Preserve wire protocols and serialized identifiers where renaming would break clients unless a versioned migration exists. Preserve license/NOTICE/upstream references and third-party names. Avoid blind global replacement.

Provide one-release-cycle legacy compatibility where useful: old env variables accepted with deprecation warning, explicit new variables take precedence; old binary alias optional; old state detected but never silently opened for concurrent writes. Update systemd/launchd/Windows service names with documented stop/disable old service and enable new service procedure. Avoid duplicate gateway processes and port conflicts. Existing Telegram bot token remains unchanged unless user explicitly rotates it. External BotFather names and registry publication require separate authorized actions.

## 7. Phase R5 — opt-in ecosystem

Native plugin/skill/MCP management is available by default; third-party code and tools are not activated by default. Reuse existing registries and command dispatch. Define installed vs enabled vs approved vs quarantined states. Require explicit user/admin activation for external plugins, imported skills and MCP servers. Validate manifests, provenance, scope, capability requests and filesystem boundaries. No arbitrary dynamic library loading in the initial release; prefer existing supported plugin mechanism or isolated subprocess interfaces. Use environment allowlists and existing sandbox/approval rules. No automatic network installs, generated script execution or permission escalation. Disable/uninstall revokes availability and releases resources; preserve user data unless explicitly requested. Lazy-load skill bodies and MCP tool definitions; do not inject the full catalog. Native autonomous learning may activate validated low-risk learned skills under hybrid policy, never external executables. Support explicit review-only policy and audit log.

## 8. Phase R6 — native learning and dreaming integration

Preserve the completion plan requirements. Wire post-turn evidence into the single learning coordinator; deterministic redaction, deduplication, scope and outcome validation. Reuse memory and skill mutation APIs; no direct model SQL or arbitrary writes. Light maintenance is deterministic, REM uses one bounded utility call and at most one mutation, Deep runs only inside configured IANA local night window and is split into resumable micro-jobs. No utility fallback, no idle inference without new evidence, no recursive learning. Preserve existing budgets and configuration; proposed previous defaults remain 120s idle, 15min REM interval, 02:00–05:00 Europe/Berlin deep window, one concurrent job. Foreground tasks preempt background work; no locks during inference; reject late responses and recheck cancellation/version/permissions before commit. Preserve durable queue, leases, idempotency, token accounting and DST handling. Do not declare feature complete if model calls remain placeholders. Reuse existing functionality instead of rewriting it during rename.

## 9. Phase R7 — testing and release gates

Run baseline-equivalent checks and targeted tests. Verify workspace builds without extension crate or extension feature flags; all native services register exactly once; no runtime dependency on legacy source layout; model switch and persistence survive restart; memory/FTS and forget semantics survive migration; skill learning end-to-end with mock utility provider; no utility means deterministic maintenance; REM/Deep cancellation, budgets, DST and crash recovery; malicious evidence, path traversal, symlinks, secrets, cross-scope access and permission escalation rejected; plugins/MCP/imported skills disabled by default; migration dry-run, duplicate destination, interrupted migration, WAL, rollback, legacy env precedence; clean install and upgrade; CLI help and packaging identity; Docker/service startup and no duplicate processes. Run cargo fmt, targeted cargo test, workspace tests and clippy according to repository CI. Measure foreground latency and background token usage against baseline; report actual results, not estimates. Batch related edits and tests; max two fix/verification attempts per failing issue, then report blocker. Do not suppress failures.

## 10. Release and upstream policy

Keep upstream remote and history; tag pre-rebrand baseline and release candidate. Prefer selective upstream security fixes/cherry-picks after rename, with a maintained path mapping and regression tests. Full rename increases merge conflict cost; do not promise seamless upstream merges. Preserve license obligations. Publish only after explicit approval and all release gates pass. Provide migration guide, configuration reference, changelog, rollback guide and known limitations. No direct push to default branch. Separate structural moves, behavioral changes, data migration and identity changes into reviewable commits.

## 11. Definition of done

- No extension source directory, extension crate, extension bootstrap or optional native-feature gate remains.
- All native modules are compiled, initialized and reachable through production paths.
- Existing skills, memory, model overrides, MCP settings and jobs migrate without loss; rollback tested.
- Product identity is consistent; remaining ZeroClaw references are documented compatibility, attribution or upstream references.
- External plugins, imported skills and MCP servers are opt-in; permissions unchanged.
- Autonomous learning and dreaming retain bounded, preemptible behavior and all previous security criteria.
- No placeholders or duplicate infrastructure in required production paths.
- Tests and actual measurements documented; no unresolved release-critical blockers.

## Agent execution instruction

Read AGENTS.md and prior build plans. Begin with R0 and produce exact file mapping, dependency graph, migration inventory and baseline report. Implement R1–R7 sequentially on a dedicated branch. Preserve existing functionality and data; use native modules, not a renamed extension layer. Report changed files, migration verification, tests, performance, residual legacy references and blockers. Never delete user data, publish releases or push directly to master without authorization.
