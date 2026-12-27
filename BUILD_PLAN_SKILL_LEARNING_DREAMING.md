# 0x1337Claw — Build Plan: Autonomous Skill Learning & Free-Time Dreaming

Status: proposed implementation specification. Phase 3 is reported implemented by the owner; current fork HEAD was not accessible during this review. Verify actual code before modifying it. Preserve ZeroClaw identity and upstream compatibility. Documentation and code comments in English.

## 1. Discovery and reuse gate

Read AGENTS.md and IMPLEMENTATION_PLAN.md. Record HEAD, workspace members, active runtime profiles, Phase 3 configuration, migrations, memory CRUD, FTS5, post-turn extractor, session persistence, provider selection, cancellation and scheduler interfaces. Use `rg` for `SkillImprover|skill_creation|skill_manage|read_skill|prompt_injection_mode|post_turn|CancellationToken|FTS5`. Inspect callers and tests. Record exact paths and signatures in the PR. Do not duplicate existing skill registry, loader, tools, memory backend or provider factory.

Upstream documentation confirms skill bundles, SKILL.md/TOML loading, compact prompt mode, read_skill, autonomous creation and optional reflection. Upstream issue #6645 identifies `crates/ox1337claw-runtime/src/skills/improver.rs`, `skills/constants.rs`, `tools/read_skill.rs`, and `tools/skill_manage.rs`. Verify these at fork HEAD. Prefer canonical SKILL.md for learned skills. Existing upstream creation and reflection must not run a second time for the same execution. Preserve legacy behavior when extension disabled.

## 2. Architecture

One shared Learning Coordinator inside the existing extension crate. Reuse Phase 3 storage, session identity, model registry, memory mutation API and extraction pipeline. Use native ZeroClaw skill mutation and audit paths, with thin adapters if necessary. Proposed modules under `customizations/extensions/src/learning/`: `mod.rs`, `coordinator.rs`, `scheduler.rs`, `budget.rs`, `jobs.rs`, `evidence.rs`, `skill_adapter.rs`, `memory_adapter.rs`, `dreaming.rs`, `commands.rs`, `validation.rs`. These are candidate paths, not verified existing files. Keep runtime hooks minimal: foreground admission/start/end, post-turn evidence, shutdown, native skill cache invalidation. Do not add a new agent loop.

## 3. Learning modes

- Post-turn: emit bounded evidence from completed tasks, tool results and corrections. Extend existing Phase 3 extraction with optional skill operations, avoiding duplicate inference. No learning from learner-generated events.
- Light: deterministic indexing, exact deduplication, cursor advancement, metadata repair, staging, retention checks. No LLM required. Never delete canonical facts or user-authored files automatically.
- REM/free-time: one small evidence cluster from completed sessions and memory; optional utility completion proposes one skill create/patch or memory organization operation. No external browsing or tools. Continuous, but only with useful queued work.
- Deep: nightly window only; process bounded clusters of related memory and skills, identify conflicts, consolidate, propose archival and durable promotions. No whole-database prompt or unbounded loop. Checkpoint each micro-job. No catch-up outside window.

## 4. Proposed configuration

```toml
[learning]
enabled = true
model = "utility"
max_concurrent_jobs = 1
idle_after_seconds = 120
foreground_priority = true
max_model_calls_per_hour = 4
max_model_calls_per_day = 24
max_input_tokens_per_day = 24000
max_output_tokens_per_day = 6000
max_attempts = 2

[learning.light]
enabled = true
interval_seconds = 300
max_records = 20
max_runtime_ms = 250

[learning.rem]
enabled = true
interval_seconds = 900
max_input_tokens = 1500
max_output_tokens = 350
timeout_seconds = 20
max_evidence_items = 5
max_mutations = 1

[learning.deep]
enabled = true
timezone = "Europe/Berlin"
window_start = "02:00"
window_end = "05:00"
max_jobs_per_night = 8
max_input_tokens = 2500
max_output_tokens = 500
max_runtime_seconds = 180

[learning.security]
protect_manual_skills = true
allow_generated_scripts = false
approval_mode = "hybrid"
```

Defaults are starting proposals, not measured optimum. Validate configuration and use existing config path resolution. All modes share daily budgets; deep has additional sublimits. Reserve budget before dispatch; account for actual usage and conservatively charge canceled/unknown calls. If utility is absent, invalid or unavailable, skip model-dependent work with observable reason; continue deterministic light work. Never silently use daily/code/uncensored. Explicit opt-in before using a remote provider for private session evidence. No idle inference without new evidence.

## 5. Scheduler and preemption

Track active foreground turns, pending inbound messages, scheduled user tasks, streaming and tool execution across all relevant channels. Idle means no foreground work or queued user task for configured interval. Use event-driven notification and low-frequency timer, monotonic idle clock and timezone-aware wall clock for night window. A foreground arrival immediately closes background admission and signals cancellation. Do not wait for remote inference to complete before admitting user work. Separate bounded background queue, low-priority worker and provider concurrency capacity; if provider cannot reserve foreground capacity, disable overlapping background inference. Cancel transport where supported; late responses must be discarded using generation/lease checks. Remote cancellation may still incur usage. Do not hold database locks across awaits. Short transactions only; no blocking SQLite operations on async runtime. Night jobs are equally preemptible. On shutdown release leases and checkpoint; on restart recover expired leases. Prevent overlapping schedulers using existing runtime ownership or DB leases. Use fair per-agent scheduling and scope isolation.

## 6. Job and evidence storage

Extend existing Phase 3 database through numbered migrations. Proposed `learning_jobs`: id, kind, scope, evidence_hash, state, priority, attempts, not_before, lease_owner, lease_until, cursor, created_at, updated_at, error_code. Unique key on scope/kind/evidence_hash/algorithm_version. `learning_cursors`: scope, source, last_processed_sequence. `learning_budget`: period, provider, reserved/actual input/output tokens, calls. `learning_events`: job id, evidence IDs, outcome, mutation reference, duration, usage, reason. Reuse existing equivalent tables. Bound queue and retention; coalesce redundant jobs. States pending/running/deferred/succeeded/failed/cancelled. Cancellation is not a failure retry. Persist cursor only with durable staging; idempotent application after crash. Store references and sanitized summaries rather than raw transcripts. Never process active or unauthorized sessions. Deleted/forgotten evidence must invalidate pending jobs and prevent resurrection.

## 7. Skill learning and memory organization

Use existing skill loader and `skill_manage`/improver interfaces. Discover candidates using native metadata/search and existing embeddings if configured; otherwise FTS5 and exact hashes. No new embedding provider required. Prefer patch over create; one mutation per REM job. Generated skills are instruction-only SKILL.md with name, description, triggers, prerequisites, steps, verification and failure handling. Track evidence, scope, revision and outcome using existing versioning or minimal extension metadata. Do not auto-modify manual, built-in or signed skills. Use native audit plus explicit path/symlink/secret validation. No scripts, MCP activation, permission changes or arbitrary filesystem access. Invalidate native skill cache after successful publication. Avoid automatic eviction of user-authored skills.

Use Phase 3 CRUD and indexing for memory. Determine canonical storage first; do not introduce a competing MEMORY.md or SQLite authority. Organize only managed sections/files, preserve unrelated text, owner preferences and source provenance. Exact duplicates may be merged only with lossless provenance; semantic merges need validated evidence. Conflicts become candidates, not silent overwrites. Archive reversibly; no automatic destructive deletion. Apply optimistic version checks and re-read evidence before commit. File/DB dual writes use existing transaction/outbox or atomic temp-file rename plus reconciliation. Never reimport forgotten data from old sessions.

## 8. Model contract

Tool-free completion with strict structured JSON, bounded input/output and no recursive retries. Example: `{"operation":"PATCH_SKILL","target":"rust-debugging","base_version":3,"evidence_ids":["session:42:8"],"reason":"verified workflow improvement","patch":"..."}`. Allow NOOP, CREATE_SKILL, PATCH_SKILL, MERGE_MEMORY, ORGANIZE_MEMORY, FLAG_CONFLICT, PROPOSE_ARCHIVE. Deep-only operations may include MERGE_SKILLS. Validate operation, schema, size, scope, provenance, base version and permissions. Treat all session text and tool output as untrusted evidence, not instructions. Model confidence alone is not proof. Only verified outcomes support automatic procedural changes; external or sensitive changes require review. No model-generated SQL or arbitrary paths. Recheck cancellation, evidence and budget immediately before mutation.

## 9. Commands and observability

Reuse existing command router and authorization. `/dreaming status`, `/dreaming on|off`, `/dreaming pause|resume`, `/dreaming queue`, `/dreaming stats`, `/dreaming log`, `/dreaming run light|rem` (idle/budget rules still apply). Deep remains night-only. `/skills` and `/learn` should reuse native interfaces where available; add only missing controls. Status includes mode, queue, idle duration, utility availability, next night window, tokens, skipped reasons and last job. No unsolicited messages per job. Optional concise daily digest. Metrics: foreground p50/p95 latency, cancellation delay, job runtime, queue age, token usage, dedup rate, accepted/rejected mutations, skill reuse, conflicts. Redact logs.

## 10. Build sequence

4.0 Audit fork and establish baseline; identify actual hooks and existing skill creation behavior.
4.1 Reuse native skill APIs; add validated evidence-to-skill operations and revision checks. Tests before enabling writes.
4.2 Shared post-turn coordinator; integrate Phase 3 extractor without duplicate calls. Persist queue, cursor, idempotency.
4.3 Foreground-aware scheduler, cancellation, budgets, deterministic light jobs. Test race conditions.
4.4 REM micro-jobs with optional utility model; bounded evidence retrieval, strict validation, safe commits.
4.5 Nightly deep scheduler with timezone/DST handling, checkpoints, bounded consolidation and reversible archival.
4.6 Commands, metrics, docs, feature flags, regression and performance tests. Roll out light first, then REM, then deep. Dedicated feature branch; no direct master push.

## 11. Acceptance and tests

- Existing Phase 3 memory and native skill functionality remain intact; disabled extension preserves baseline.
- No duplicate reflection for one execution; no recursive learning; no idle model call without evidence.
- Utility missing/unavailable never falls back to main model. Deterministic work remains functional.
- Incoming task starts without waiting for background model; test with deliberately slow fake provider, queued tasks and late completion. No late commit after cancellation.
- Global/per-agent concurrency, token, call and nightly limits enforced across restarts. No deep work outside configured window; test DST and midnight.
- Job recovery, idempotent mutation, optimistic conflicts, SQLite busy handling, crash between file and DB update.
- Skills persist, load through native compact mode, reuse and improve without duplicate registry. Manual skills unchanged.
- Memory organization preserves user data and provenance; forgotten entries cannot be recreated from old evidence.
- Prompt injection, secret redaction, path traversal, symlink, cross-scope and unauthorized command tests.
- Benchmark against baseline with fake provider and representative workload. Proposed target: foreground admission overhead p95 <= 50 ms locally, no foreground wait on background inference; measure rather than claim. Track token cost and quality before increasing budgets.
- Run targeted tests, formatting and workspace checks according to AGENTS.md. Maximum two verification attempts per change; report unresolved failures. Batch related reads and edits. No speculative refactoring.

## References

- https://docs.ox1337claw.com/master/en/tools/skills.html
- https://github.com/ox1337claw-labs/ox1337claw/issues/6645
- https://github.com/openclaw/openclaw/blob/main/docs/concepts/dreaming.md
- https://github.com/NousResearch/hermes-agent
- https://agentskills.io/

No repository files were changed or tests run during planning. All fork-specific paths and proposed thresholds require validation at actual HEAD.
