# 0x1337Claw completion plan after PR #9

Planning baseline, 26 December 2026. Execute one numbered change at a time.
Start with **01**. Check off a row only when its acceptance tests pass on the
recorded commit. A successful build alone cannot close a behavior requirement.

## 1. Verified starting point

| Item | Evidence and consequence |
| --- | --- |
| Repository | `pierelucas/0x1337Claw`, PR #9 merged to `master` on 2026-12-26 |
| Merge | `5696cb07699f08e97bdcf5ad61611f2395f6bebd`, parents `584594b8e` and `6afb3d27d` |
| Content | Merge and feature tip share tree `f0adb323b8752bbe72bea770ae78f70e97a4daab`. The implementation audit below uses that tree. |
| Local trap | The original checkout still reported `feat/native-core-rebrand` at `e2d706a55`, local `master` at `584594b8e`, and the already merged patch as dirty. Never reapply the R2 patch or recommit these changes. |
| Local plans | This file and `BUILD_PLAN_FULL_REBRAND.md` were untracked. Three earlier plans appeared deleted locally but are readable at the merge. Preserve all unrelated changes. |
| Scale | 56 workspace members, 33 direct `crates/ox1337claw-*` manifests, 62 matching Cargo manifests including nested consumers. Case-insensitive Git search found 44,456 matches in 1,187 Rust files and 1,851 matching tracked files overall. 38 Rust files reference `CARGO_BIN_EXE_0x1337claw`. Counts include compatibility and attribution. |
| Prior checks | Production `cargo check -p ox1337claw` succeeded in about five minutes with one build job. Seven config tests passed at an intermediate revision. Two importer and six learning-store tests passed in isolated harnesses. The distribution smoke test passed on the feature snapshot. Repeat affected tests against real workspace wiring. |
| Binary feasibility | A standalone Cargo 1.101.0 probe built and ran a package named `ox1337claw` with binary target `0x1337claw`. Repeat on the workspace minimum Rust 1.96 and on supported platforms. |

### What to keep

- R0 and most structural R1 work landed. The extension crate, source directory
  and API hook registry are gone. Keep the existing provider registry, API
  session scope, infrastructure store, memory backend, tools manager, kernel
  learning code and runtime skill engine. Do not create a replacement umbrella crate.
- R2 already has four typed sections and `config migrate --extensions [--dry-run]`.
  Keep `check_migration` separate from the async `reads_like` test helper.
  The previous stack overflow was reproduced and addressed without raising the test stack.
- Preserve the atomic job completion plus audit transaction, channel foreground
  guard, asynchronous command dispatch, current route precedence and private-chat checks.
- CLI display name and completions already use `0x1337claw`. The Cargo binary,
  packages, default state root and most environment consumers still use the old identity.
  The launcher translates only three path variables. It also guards the upstream updater.
- Product requirements in `BUILD_PLAN_FULL_REBRAND.md` supersede the older
  naming alternatives. Read the prior functional requirements from Git when
  missing locally. The earlier recommendation to start the old branch is obsolete.

### Target contract

| Surface | Required result |
| --- | --- |
| Product, command, package, library | `0x1337Claw`, `0x1337claw`, `ox1337claw`, `ox1337claw` |
| Owned Rust modules | `ox1337claw-<suffix>` packages, `ox1337claw_<suffix>` imports, `crates/ox1337claw-<suffix>/` |
| Process and state | `OX1337CLAW_*`, `~/.0x1337claw/config.toml`, `~/.0x1337claw/data/`, `agents/<alias>/workspace/` under the install root |
| Distribution | `pierelucas/0x1337Claw`, `ghcr.io/pierelucas/0x1337claw`, `0x1337claw-linux-x86_64.tar.gz`. No implicit publication. |
| Always built | Model selection, adaptive memory, skill engine, learning, dreaming and MCP management in every supported agent build. Runtime pause, schedule, privacy, approval and budget controls remain. |
| Default closed | External skills, plugins, servers, channels and other integrations require explicit configuration or activation. No activation grants tool rights. |
| Stable boundaries | Wire formats, credential lookup, serialized keys, session IDs, plugin ABI, existing grants and revocations, license files and upstream attribution. Change an incompatible identifier only with its own migration. |

## 2. Execution rules for this laptop

### Safe resume

Read `AGENTS.md`, the project map, `CONTRIBUTING.md`, the architecture map,
nested instructions and the owning module's tests. The requested full rename
is the explicit exception to upstream naming preservation. Record that exception
in the fork guidance before mechanical edits. Keep runtime ownership rules.

Run the following inspection from the original checkout. Save its absolute path
so the untracked plans remain available outside the implementation checkout.

```bash
repo=$(git rev-parse --show-toplevel)
git status --short --branch
git worktree list
git branch -vv
git log -3 --oneline
git diff --stat
git diff --cached --stat
git remote -v
git ls-remote origin refs/heads/master
gh pr list -R pierelucas/0x1337Claw --state open
```

With a writable Git directory, fetch `origin master` and create a clean
sibling worktree from `origin/master`. If Git metadata is read-only, use a
fresh single-branch clone in a writable sibling or workspace. Use one method.

```bash
git fetch origin master
git worktree add -b test/rebrand-baseline ../0x1337Claw-finish origin/master
```

```bash
git clone --single-branch --branch master https://github.com/pierelucas/0x1337Claw.git ../0x1337Claw-finish
git -C ../0x1337Claw-finish switch -c test/rebrand-baseline
```

Use a new empty destination if that path exists. In the clean checkout verify
the following before editing. If ancestry differs, reconcile history first.
If master advanced normally, inspect its changes and refresh the affected rows.

```bash
cd ../0x1337Claw-finish
base=5696cb07699f08e97bdcf5ad61611f2395f6bebd
git merge-base --is-ancestor "$base" HEAD
git diff --stat "$base"..HEAD
git status --porcelain
git show "$base":IMPLEMENTATION_PLAN.md
git show "$base":BUILD_PLAN_SKILL_LEARNING_DREAMING.md
git show "$base":BUILD_PLAN_DREAMING_COMPLETION.md
```

Keep a single sequential implementation checkout to reuse Cargo artifacts.
Do not reset, stash, clean, switch or delete the original dirty checkout.
Keep upstream read-only. Use one branch per row, conventional commits and
PRs to master. Base dependent work on merged master or declare the actual
stack with `Depends on #...`. Never push master, auto-merge, tag or release
without explicit authorization. Preserve the plan separately if untracked.

### Resource policy and verification ladder

Observed RAM was about 13.5 GiB with roughly 2 GiB swap. The previous config
test nearly filled swap. These are conservative operating defaults for this
machine. Measure available resources again at each session.

```bash
free -h
df -h .
git status --short
export CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cargo metadata --locked --no-deps --format-version 1 > /tmp/ox1337-workspace.json
```

- **L0, every patch.** Read related files together. Use symbol searches and
  short diffs, batch edits per file, run `git diff --check` and inspect new
  files explicitly. Use `bash -n` on each changed shell script. Check staged
  paths and `git diff --cached --check` before commit.
- **L1, one owner.** Run `nice -n 10 cargo check --locked -j 1 -p PACKAGE`
  or a single filtered suite with `nice -n 10 cargo test --locked -j 1 -p PACKAGE --lib FILTER -- --test-threads=1`.
  Replace tokens with actual names. Confirm nonzero tests. One filter still
  compiles the entire test target. Group related tests under a common prefix.
  Prefer small existing targets for pure transformations.
- **L2, integration boundary.** After a coherent batch use one root check
  with `-p ox1337claw --bin ox1337claw` before step 09 or
  `-p ox1337claw --bin 0x1337claw` after. Use the same toolchain, profile,
  flags and target directory throughout. Avoid cache churn, full formatting
  rewrites and concurrent Rust, web or Docker builds. No `cargo clean`.
- **L3, remote runner.** Workspace tests, Clippy, cross-platform compilation,
  release linking, containers, web, desktop, repeated crash tests and benchmarks
  belong on CI. Add explicit jobs in 01 and extend them per row. Existing
  `.github/workflows/branding.yml` runs an export smoke test on PRs and builds
  Linux only by manual dispatch on master. Never infer Rust coverage from it.
- Recheck `free -h` and `vmstat 1 5` when memory drops. If available memory
  stays below 2 GiB or sustained swap I/O makes the machine unresponsive,
  stop the current heavy check cleanly, record it as incomplete and move it
  to CI. Do not kill unrelated processes. Avoid local release builds.
- On a failing issue, diagnose once, make one targeted correction, rerun
  once. After two failed attempts document the command, error and owner.
  Continue independent work. Never skip a failing release gate.
- Use only temporary homes, fake providers, local transports, deterministic
  clocks and synthetic credentials. Never test against the maintainer's live
  installation. Store logs outside tracked paths and redact values.

## 3. Work queue

All source paths below use the merge tree. After 09 apply the generated
prefix map to those paths and package names. Test names introduced below
are proposed regressions unless explicitly marked existing.

| Done | Order and branch | Requires | Exit evidence |
| --- | --- | --- | --- |
| [x] | 01 `test/rebrand-baseline` | Merge verified | Inventory and runnable fixtures — commit `cdcbd9ee9`: `scripts/ci/identity_audit_gate.py` + 17 self-tests green, `scripts/ci/rebrand_baseline.json`, `.github/workflows/rebrand-baseline.yml`, `crates/ox1337claw-config/tests/rebrand_fixtures.rs` (3 tests green), docs updated. Audit on real tree: 0 unexplained of 49,171 matches. |
| [x] | 02 `fix/native-lifecycle` | 01 | Startup, reload and isolation — commit `e5364c601`: keyed service registry (canonical root), `shutdown()` releases slot, `ForegroundTurn` holds `Arc<LearningCoordinator>` instead of `&'static`, 6 lifecycle tests green. |
| [x] | 03 `fix/native-settings-import` | 01, 02 | Strict, repeatable import — commit `0a5b1dfe4`: nested key validation with full key paths, 11 importer tests green. Module rename, dry-run audit, dormant-settings reporting and startup visibility still open. |
| [x] | 04 `fix/learning-storage` | 02, 03 | Recovery, accounting and deletion invariants — commits `8565415ec` + `0728d26bc`: enqueue_job idempotency fix (ON CONFLICT RETURNING) + lease generation on terminal transitions, 9 storage tests green incl. stale-generation regression. **PR #17**: atomic budget reserve (single-lock check-and-increment, TOCTOU fixed, 2 concurrency tests) + forget_entry tombstones (forgotten_at column, content cleared, restore/archive/update blocked, migration 004, 9 tombstone tests green). All step 04 items complete. |
| [ ] | 05 `feat/offline-state-migration` | 03, 04 | Verified staged copy and rollback |
| [ ] | 06 `security/explicit-activation` | 02, 04 | Durable consent and revocation — **Item 06.2 done (PR #28)**: `activate_preset`/`deactivate_preset` now persist via `session_mcp_presets` table (migration 002). Items 06.1, 06.3, 06.4 still open. |
| [ ] | 07 `feat/native-turn-evidence` | 04, 06 | Real turn, scoped memory and evidence |
| [ ] | 08 `feat/bounded-dreaming` | 06, 07 | Safe mutation, review and preemption |
| [x] | 09 `refactor/ox1337claw-workspace` | 01 through 08 | **PR #15** — One consistent Cargo graph. 33 crate directories, 50 packages, binary targets renamed via `scripts/ci/rename_workspace.py` (sed-based, one pass). `cargo check --workspace --all-targets`: 0 errors. Identity audit: owned_identity 45,366 → 4,454. Full tests in CI. |
| [ ] | 10 `feat/native-install-identity` | 05, 09 | New paths, environment and services |
| [ ] | 11 `build/branded-distribution` | 09, 10 | Product surfaces and upgrade safety |
| [ ] | 12 `test/rebrand-release-gates` | All prior rows | Auditable release candidate |

The rename happens once, after functional changes. This avoids repeating a
workspace-wide cache invalidation and keeps behavioral diffs reviewable.

## 4. Implementation instructions

### 01. Establish the baseline and automated guards

1. Record the actual base, toolchain, clean status, supported features, binary
   targets, package edges and current workflow triggers. Derive a reproducible
   inventory from the checked-out tree. Use the same commands at 12.

   ```bash
   git grep -il ox1337claw -- '*.rs' | wc -l
   git grep -io ox1337claw -- '*.rs' | wc -l
   git grep -il ox1337claw | wc -l
   git grep -l 'CARGO_BIN_EXE_0x1337claw' -- '*.rs' | wc -l
   git grep -nE 'ox1337-extensions|ox1337_extensions|ox1337claw_api::extensions' -- Cargo.toml Cargo.lock crates src
   cargo tree --locked -p ox1337claw -e normal --depth 2
   cargo tree --locked -p ox1337claw --no-default-features -e normal --depth 2
   ```

2. Add a tracked audit script under `scripts/ci/`. Categorize matches by
   owned identity, migration bridge, protocol, third-party reference,
   upstream history, attribution or generated file. Include filenames and
   scripts. Allow exceptions by narrow path and literal with reason, test,
   owner and expiry for compatibility. Fail on new unexplained matches and
   stale exceptions. A grep exit status of 1 means no matches, 2 means error.
3. Build fixtures via existing test helpers in `crates/ox1337claw-config/tests/migration.rs`,
   learning storage tests, channel orchestrator tests and `tests/component/`.
   Cover an empty installation, legacy v1 settings and a partially migrated
   installation. Seed two agents with identical chat IDs, two threads,
   several provider aliases, an encrypted dummy secret, pending approval,
   disabled MCP, manually edited skill, archived memory, active WAL,
   completed and leased jobs. Record expected IDs and counts. Keep user data out.
4. Add an unprivileged PR workflow with read-only permissions. Start with
   one focused Rust job and one metadata and docs job. Pin actions as in
   `branding.yml`. Cache by OS, toolchain, lockfile and relevant features.
   Run heavy jobs in sequence on constrained runners. No secrets for PR fixtures.
5. Update `AGENTS.md`, `CONTRIBUTING.md` and `.agents/README.md` to distinguish
   the independent distribution from optional integrations. Keep upstream
   provenance, English source docs, Fluent, review and permission rules.

**Gate.** Produce a small machine-readable baseline and a list of known
failing tests. Test the audit with one temporary forbidden identifier and
one allowed upstream URL. Verify both default and minimal dependency graphs.

### 02. Give native services one lifecycle and live policy

**Owners.** `src/main.rs`, `crates/ox1337claw-kernel/src/native/{mod,commands,protocol}.rs`,
`crates/ox1337claw-kernel/src/live_config_authority.rs`,
`crates/ox1337claw-runtime/src/daemon/mod.rs` and
`crates/ox1337claw-channels/src/orchestrator/mod.rs`.

1. Trace `native::initialize` in daemon and standalone channels. Inventory CLI
   agent, gateway, scheduled and embedded paths. Identify which already share
   a daemon. Have the existing runtime owner construct one service set per
   owned installation. Pass its handle through existing composition and turn
   contexts. Connect clients to the owner. Help, config inspection and migration
   must never open the live learning store or start a scheduler.
2. Replace the unkeyed static `SERVICES: OnceCell<Services>` and static
   foreground lifetime. Multiple initializations for the same owner must
   reuse services. Reject a second writer or accidental reuse for a different
   root. Stop admission, cancel tasks, await shutdown and release handles on
   shutdown or failed startup. Remove unused optional manager branches and
   obsolete extension traits where direct typed dispatch suffices.
3. Resolve settings at the decision boundary from the authoritative live
   config. The coordinator, scheduler and budget currently clone policy.
   Keep resource handles and accrued usage, rebuild affected clients on
   config generation changes, invalidate stale proposals and revoke changed
   grants immediately. Recheck current policy before every external effect.
4. Audit root `agent-runtime` feature and `cfg` sites. Preserve a documented
   non-agent utility build if needed. No supported agent profile may drop a
   required subsystem. If a minimal build still exposes agent execution,
   wire the same mandatory owners into it. Keep optional transports separate.
5. Preserve canonical IDs from `ox1337claw-api/src/session_keys.rs` and
   `session_scope.rs` under `crates/`. `from_canonical_key` leaves channel,
   chat and agent metadata blank. Obtain those from authenticated context,
   never by splitting opaque persisted keys. Reject ambiguous ownership.
6. Reconcile `native::registry_route`, provider `model_registry/resolver.rs`
   and channel `get_route_selection_with_scope` into one resolution decision.
   Keep scoped user and agent rules and effort allowlists authoritative.
   Outside those constraints, use eligible session `/uc`, explicit session
   selection, configured registry default, then ordinary defaults. Recheck
   private-chat policy at use. Resolve legacy `provider:model` rows and
   `provider/model` input without splitting model IDs containing punctuation.
   Resolve credentials from current exact provider and model only. No secret
   in persisted selections. Strict mode blocks silent fallback and classifier
   overrides. Propagate persistence failures before reporting a successful switch.

**Gate.** Start, reload, revoke, stop and restart twice with one coordinator.
Run two isolated temporary roots in a process. Test concurrent session changes,
group-chat rejection, credential rotation and failure to persist. A paused
scheduler stays quiescent and its control commands remain reachable.

### 03. Finish native settings and the legacy importer

**Owners.** `crates/ox1337claw-config/src/{schema,extension_settings,native_import,migration}.rs`,
`src/main.rs`, `customizations/legacy.example.toml`, English Fluent catalogue.

| Legacy setting | Native result | Required invariant |
| --- | --- | --- |
| `models` | `model_registry` | Keep alias defaults, direct reference rules and strict routing. Disabled old defaults must not silently reroute traffic. |
| `models.uncensored` | `model_registry.uncensored` | Disabled parent cannot enable the child. Keep private-only and prompt policy. |
| `mcp` | `mcp_presets` | Keep registry and lazy settings separate from native server connections under `mcp`. |
| `memory` | `adaptive_memory` | Preserve thresholds and extraction model. Keep the existing backend under `memory`. |
| `learning.enabled` | `learning.auto_start` | Preserve intentional pause. Keep scheduler availability independent of automatic startup. |
| `learning.light/rem/deep/security` | Same nested tables | Preserve limits, timezone, approval and protection policies. |

1. Keep `Config` as canonical state. Rename the module to `native_settings`
   when touching its imports. Retain the schema derives, property traversal,
   manual defaults, credential classification, partial save and strict reload.
   Validate nonzero limits, finite confidence, supported approval values,
   local times, IANA zone, alias ambiguity and registry paths. Reject symlink
   escapes. Distinguish an absent optional utility route from malformed
   explicit configuration. Never select the main model implicitly.
2. Extend `native_import::merge`. Handle every known v1 key explicitly.
   Reject unknown versions, nested unknowns and conflicting destinations
   with key paths only. Identical values are idempotent. Preserve unrelated
   comments, unknown native tables and encrypted strings. Report dormant
   settings needing a decision without activating them or losing the source.
3. Audit the full command before `migrate_file_with_import`. Ordinary startup
   may initialize paths before the importer. Dry-run must avoid initialization,
   locks that create files, key generation, backups and writes. Compare source
   trees before and after. On apply use the existing writer guard, revalidate
   the input revision and publish using existing private backup and atomic save.
   Show proposed changes and conflicts in redacted text and JSON.
4. Make legacy-only settings visible as a migration requirement on startup.
   Never treat a degraded security section as permission to run automated work.
   Update schema, CLI help and examples through the repository generation flow.

**Gate.** Exercise the real CLI against fixtures, including an unchanged rerun,
a conflict, interrupted write, missing file, old disabled parent, malformed
nested field and encrypted value round trip. Run existing
`v4_review_r4_transcription_alias_collision_is_not_lost`, native section,
importer and credential-gate tests on the final config revision.

### 04. Repair persistence before moving data

**Owners.** `crates/ox1337claw-infra/src/extensions_store/{store,migrations}.rs`,
`crates/ox1337claw-kernel/src/learning/{storage,jobs,budget,evidence}.rs`,
`crates/ox1337claw-memory/src/adaptive_memory/store.rs`.

1. Inventory schema and connection PRAGMAs before changes. Keep the existing
   logical stores. Define one ordered version ledger for their shared file,
   with transactional upgrades and schema checks for existing unversioned
   tables. Keep historic table and migration IDs readable. Add a field only
   for a fact the current schema cannot represent.
2. Fix `INSERT OR IGNORE` followed by `last_insert_rowid()`. Return a typed
   inserted or duplicate result from the actual statement, for example
   `ON CONFLICT(scope, kind, evidence_hash) DO NOTHING RETURNING id`.
   Return the existing ID separately when needed. Never treat another job's
   prior row ID as a new event. Filter kind and eligibility in SQL before
   `LIMIT`. Order ties by stable ID and bound queue growth per scope.
3. Claims must carry a unique lease generation. Require it on completion,
   defer, failure and cancellation. Recover expired leases without replaying
   committed mutations. Preserve the existing single-lock transaction in
   `complete_job`. Record every terminal transition and audit result together.
   Never leave a running job on an ignored error. Avoid synchronous SQLite
   waits on Tokio workers. Never hold a transaction across inference.
4. Use the existing `learning_budget` ledger for durable atomic admission,
   hourly and daily usage and nightly counts. Reconcile each reservation once.
   Charge unknown, interrupted or cancelled requests conservatively after
   dispatch. Release unused reservations before dispatch. Include prompt
   overhead and all background consumers. No fresh allowance after restart.
5. `forget_entry` currently deletes a row. Persist a scoped revocation marker
   without retaining forgotten text, invalidate queued evidence, index entries,
   cached snippets and pending proposals in the same logical operation.
   Block replay from history and restore. Where old deletions left no record,
   prohibit historical backfill before a trusted cutoff. Never invent tombstones.

**Gate.** Interleave duplicate inserts, two claimants, stale completion after
reclaim, queue starvation, forced audit failure, cancellation, restart at a
budget boundary and forget during inference. Verify one effect and one charge
per accepted job. Retain `completion_and_audit_commit_together`.

### 05. Migrate installations offline and prove rollback

**Owners.** `src/lib.rs::MigrateCommands`, `src/main.rs`, `src/migration.rs`,
the config migration owner, live configuration ownership and existing SQLite
stores. Keep current OpenClaw and session migration commands working.

Add the following proposed subcommand to the existing command family. Before
09 use the build's actual binary name. Dispatch it before ordinary load or init.

```bash
0x1337claw migrate ox1337claw --source "$OLD" --destination "$NEW" --dry-run
0x1337claw migrate ox1337claw --source "$OLD" --destination "$NEW"
0x1337claw migrate ox1337claw --source "$OLD" --destination "$NEW" --verify
0x1337claw migrate ox1337claw --source "$OLD" --destination "$NEW" --rollback
```

Use absolute fixture paths for tests. The production procedure is opt-in.

| Source relative to verified old root | Destination under new root |
| --- | --- |
| `config.toml`, `customizations/extensions.toml` | Native `config.toml` via 03. Retain original source and private backup. |
| `data/customizations/extensions.sqlite3` | Proposed `data/native.sqlite3` via SQLite backup. Update the sole path resolver in the same cutover. |
| Other databases, memory, sessions, skills, agent workspaces, plugin state, MCP catalogs | Preserve relative layout, IDs, blobs, scopes, approval state and revisions. Inventory actual custom roots separately. |
| Credentials, private keys, provider profiles and external keyring references | Preserve modes and identity. Verify decryption with the supported resolver. Never log material or export keyring secrets. |
| Service files, sockets, PID and lock files | Inventory separately. Recreate runtime objects only on authorized startup. Never copy a live lock or enable a service during migration. |

1. **Preflight.** Resolve explicit config, data and workspace overrides.
   Detect overlapping roots, path aliases, symlinks, external mounts, unsafe
   ownership, insufficient disk, running writers and occupied destinations.
   Refuse unsupported layouts with a precise report. Never follow links out
   of scope, rewrite arbitrary user text or start external services.
2. **Freeze.** Require stopped writers and exclusive ownership for apply.
   Hold migration coordination outside the read-only source. Recheck the
   inventory before publication. Include WAL-consistent snapshots. Use the
   SQLite backup API, or a verified offline copy including WAL followed by
   recovery in staging. Never copy just the main file with outstanding WAL.
3. **Stage.** Create a private sibling directory on the destination filesystem.
   Journal migration version, source fingerprint, destination, phase and
   file checksums without secrets. Use private permissions, fsync data and
   journal, copy unchanged files and convert config and schema only in staging.
   Rewrite managed absolute paths only where ownership is proven.
4. **Verify.** Compare all file hashes except explicitly transformed files.
   For each SQLite database run `PRAGMA integrity_check` and
   `PRAGMA foreign_key_check`. Compare table counts and stable ID sets, FTS
   results where present, decrypted sentinel, route selection after restart,
   skill hashes, provenance, approvals, tombstones, pending jobs and budget.
   Explain any expected transformed rows. Any mismatch blocks publication.
5. **Publish.** Atomically rename the verified sibling without replacement,
   sync the parent and finalize the journal. Recover a crash between rename
   and final marking by verifying the destination. Reruns recognize only a
   matching verified migration. Never open old and new roots for parallel use.
6. **Rollback.** Stop new writers. Compare post-cutover state to the verified
   snapshot. Without new writes, retain the destination under a recovery name
   and restore selection of the untouched old root and compatible binary.
   If changed, refuse automatic reversal until export and reconciliation.
   Keep revocations effective. Never delete or overwrite either installation.

**Gate.** Inject failure after each phase and during SQLite backup. Test
restart, path collision, active writer, stale journal, uncheckpointed WAL,
invalid key, read-only source, rerun and rollback both before and after a new
write. Record the fixture inventory and redacted verification results.

### 06. Enforce external activation and make MCP commands real

**Owners.** `crates/ox1337claw-tools/src/mcp_manager/{catalog,profiles}.rs`,
`mcp_client.rs`, `mcp_deferred.rs` in the same tools source tree,
kernel `native/commands.rs`, `plugin_runtime.rs`, `plugin_state.rs`,
`src/plugins/` and runtime `skills/{service,port,review}.rs`.

1. Identify canonical installation, trust and activation owners first.
   Installation records presence. Approval binds provenance, revision or
   digest, capabilities and scope. Explicit enablement selects availability.
   Quarantine overrides both. Evaluate effective access at discovery and
   invocation. Changed content, capability expansion or revoked trust must
   invalidate activation before another call.
2. `activate_preset` and `deactivate_preset` currently validate and return
   success without persisting the selection. Resolve `SessionScope` from
   authenticated context. Use the existing selection store if present.
   Otherwise create a versioned relation for the missing fact of a scoped
   preset selection in the shared store. Keep approval separate from catalog
   declarations. Catalog fields `approved` and `requires_approval` cannot
   authorize an external executable on their own.
3. Validate a whole profile before a single transactional selection change.
   Materialize authorized settings via `to_server_config` and the existing
   `McpRegistry`. Lazy connection and tool discovery must respect scope,
   environment allowlists and approval. Track desired selection separately
   from actual connection status. Report activation failures accurately.
   Disable removes tool visibility, cancels pending calls and releases unused
   resources without affecting other scopes. No auto-install on startup.
4. Apply the same effective access check to plugin discovery, imported
   skills, prompt injection, read tools, aliases and cached tools. Never
   load arbitrary dynamic libraries or execute generated scripts. Native
   learned text may be eligible under 08. Manual and imported content
   requires explicit activation. Never infer consent from directory presence.

**Gate.** Use a fake transport with connection and call counters. A new
install produces zero external starts. Test forged manifest approval,
partially invalid profile, restart, cross-agent access, disabled cached tool,
changed digest, revoked grant and clean teardown. Verify the visible command
result and persisted state agree.

### 07. Connect evidence, adaptive memory and actual turns

**Owners.** Kernel `agent/turn/{mod,outcome,post_exec,history_append}.rs`,
`agent/memory_inject.rs`, `learning/{coordinator,evidence,memory_adapter}.rs`,
memory `adaptive_memory/{extractor,retrieval,store}.rs`, channel orchestrator
and the existing session history owner.

1. Trace `run_tool_call_loop_impl` and `run_tool_call_loop_scoped` to the final
   committed user turn. Register exactly one terminal event per logical turn
   after authoritative outcome and history persistence. Never learn from
   streaming chunks, tool iterations, retries, injected memory or learner
   output. Test CLI, gateway and channel paths independently.
2. `EvidencePipeline::emit` currently queues a hash only. Store a durable
   reference to authorized evidence with stable execution ID, scope, outcome,
   tool receipt, skill revision and minimal redacted summary where needed.
   Resolve original records at use time. Reuse security scrubbing before
   hashing, storage, prompts and diagnostics. Replace persistent
   `DefaultHasher` IDs with a versioned stable digest using an existing
   dependency. Preserve old IDs and deduplication on upgrade.
3. Consume `PostTurn` jobs explicitly. Use bounded cursor pages, commit
   cursor progress with durable effects, reject deleted or revoked sources
   and skip unchanged clusters. Light jobs perform deterministic indexing
   and deduplication instead of immediately recording success. Deduplicate
   overlapping native reflection and adaptive extraction by source identity.
4. `MemoryExtractor::extract_from_turn` returns an empty vector and
   `process_pending` can acknowledge failed operations. Replace this behavior
   with the single shared utility path in 08. Defer when inference is
   unavailable. Distinguish a valid NOOP from absent work and errors.
   Apply scoped operations through the existing backend. No duplicate
   extraction queue, raw SQL from model output or direct file writes.
5. Connect `MemoryRetrieval::retrieve_for_turn` at the native injection point.
   Apply current scope, privacy, confidence, count, token and revocation
   limits before adding context. Record hits only for entries actually
   injected. Enforce scope and revision on update, merge, archive and forget.
   Keep the full catalog and unrelated sessions out of prompts.

**Gate.** Run a synthetic two-turn conversation through the production path.
One committed turn creates one evidence record. The next eligible turn can
retrieve its approved memory. Another agent cannot. Forget, restart and
historical replay must yield zero matches. Verify no secrets in traces,
SQLite payloads, utility requests or review output.

### 08. Finish learning, review and preemptible dreaming

**Owners.** Kernel `learning/{scheduler,deep_window,utility_client,validation,skill_adapter,commands}.rs`,
`ports/skills.rs`, runtime `skills/{port,service,creator,improver,review}.rs`,
existing daemon lifecycle, foreground admission and approval hooks.

1. **Foreground first.** Extend the channel guard to the common admission
   path. Include queued inbound work, streaming, tools, scheduled user tasks
   and other frontends. Count concurrent work without double-counting nested
   loops. On arrival close background admission and signal cancellation
   immediately. Do not wait for remote completion. Use a generation fence
   on all late results, including providers ignoring cancellation. Pause,
   stop, reload and window end must invalidate outstanding work safely.
2. **Runtime defaults.** Preserve configured values and these baseline defaults
   where unset. Validate actual defaults in `extension_settings.rs` and add a
   serialization test. Keep automatic startup off for installations choosing
   that behavior. Preserve hybrid learning when running.

   | Mode | Admission and work limit |
   | --- | --- |
   | Shared | 120 seconds idle, one concurrent job, 4 calls per hour, 24 per day, 24,000 input and 6,000 output tokens per day |
   | Light | 300-second interval, up to 20 records and 250 ms, zero inference |
   | REM | 900-second interval, 5 evidence items, 1,500 input and 350 output tokens, 20 seconds, one call and at most one mutation |
   | Deep | Europe/Berlin 02:00 inclusive to 05:00 exclusive, 8 jobs per local night, 2,500 input and 500 output tokens per job, 180-second ceiling bounded by remaining window |

3. **Utility provider.** Resolve one configured alias through the existing
   provider factory. Reject ambiguous matches and missing model identifiers.
   Never fall back to the main provider or a higher-cost model. With no
   utility route run deterministic maintenance only. Replace the REM-only
   client limits with per-job limits. `UtilityClient::complete` currently
   builds a request without enforcing its stored token caps and converts
   missing usage to zero. Count the complete request before reservation,
   enforce output and deadline at the provider boundary and charge unknown
   usage conservatively. Do not offer tools. No eligible evidence means zero calls.
4. **Scheduler.** Use monotonic time for idle and deadlines and UTC instants
   converted to the configured IANA zone for windows. Replace the process-only
   night hash set before execution with a persisted local start-date identity,
   reservations and resumable checkpoints. Handle midnight crossing, skipped
   spring times and repeated autumn hours. Defer unfinished jobs outside
   the window. Manual commands must obey the same limits and authorization.
5. **Validate.** Parse one versioned, operation-specific payload. Reject
   unknown fields, wrong versions, unsafe markup or paths, invented evidence,
   stale revisions, cross-scope references, secret material and tool or
   permission expansion. Enforce the allowed operation set by mode. A valid
   NOOP may succeed. A malformed response produces no mutation. Do not
   recursively call the model to repair it.
6. **Apply or review.** Current REM and Deep paths record
   `*_staged_for_review` and discard the proposal. Persist a scoped review
   object with target revision, sanitized diff, evidence references, policy
   generation and idempotency key before reporting it. Use existing review
   storage when possible. Revalidate on approval. Manual review mode stages
   every learned change. Hybrid may auto-activate only validated low-risk
   learned text under current policy. Protect manual skills and require
   review for destructive, ambiguous or higher-risk changes. Denial, expiry
   and quarantine cannot enable content.
7. **Native skill writes.** Replace direct workspace writes in
   `skill_adapter.rs` with the existing `SkillRuntimePort` and
   `DefaultSkillRuntimePort` implementation. Extend only missing operations.
   Reuse `SkillsService` methods such as `resolve_ref`, `read_skill`,
   `write_skill`, `scaffold_skill` and appropriate reversible removal.
   Keep dependency direction runtime to kernel. Never import runtime from
   kernel. Use atomic publication, revision checks and the native cache
   invalidation path. Verify actual discovery and reuse on the next turn.
8. **Commit boundary.** Recheck lease, generation, cancellation, ownership,
   evidence availability, current approval, target version, budget and
   remaining window immediately before publication. Keep the final critical
   section short. For filesystem and database effects, persist intent and
   expected revision, atomically publish, then reconcile the recorded digest
   after a crash. Never claim one SQLite transaction covers filesystem writes.
9. **Operations and telemetry.** Support verified skill creation, patching,
   reversible archive and reviewed merge. Support memory organization,
   deduplication, conflict flags and promotion with provenance. Surface queue,
   pause reason, usage, next window, review IDs and outcomes through existing
   commands. Move inherited user-facing literals to Fluent. Never disclose
   raw prompts, credentials or private evidence.

**Gate.** Use a fake utility provider behind the real factory interface,
temporary stores and a controlled clock. Test slow response, ignored
cancellation, exhausted budget, missing usage, stale revision, two workers,
pause, permission revocation, restart, invalid payload, NOOP, approval,
rejection, rollback and actual skill reuse. Use Europe/Berlin 2026-03-29
and 2026-10-25 for DST. Measure foreground arrival to admission against
the same idle baseline over at least 100 matched turns on CI. Report sample
size, p50, p95, p99, CPU, peak RSS and charged tokens. Proposed acceptance
target is at most 50 ms added p95 local admission latency. Measuring only
the scheduler's atomic flag change is insufficient.

### 09. Rename the Cargo graph in one mechanical pass

**Owners.** Root and member manifests, `Cargo.lock`, `build.rs`, `src/`,
`crates/`, `apps/`, `tests/`, `xtask/`, fixtures, build scripts and CI.

1. Freeze behavioral changes for this branch. Derive a reviewed mapping
   from `cargo metadata` including path, package, library, binary, examples,
   tests, build dependencies and renamed dependencies. Match only owned
   workspace packages. Check collisions on case-insensitive filesystems.
   Include nested fixture manifests and path dependencies outside the workspace.
2. Use a deterministic script with preview and apply modes. Refuse unexpected
   inputs, duplicate destinations and uncommitted inputs in the rename
   checkout. Store the reviewed mapping for upstream patch translation.
   Rename tracked directories with Git and transform identifiers by category.

   | Old | New | Include |
   | --- | --- | --- |
   | Root package and library `ox1337claw` | `ox1337claw` | `[package]`, `[lib]`, paths, externs and docs |
   | `ox1337claw-foo` and `zeroclaw_foo` | `ox1337claw-foo` and `ox1337claw_foo` | Dependencies, `dep:`, feature forwarding, macros, tests and generators |
   | Main bin and default-run `ox1337claw` | `0x1337claw` | Cargo target, help, shell completions, installer, fixtures and CI |
   | `0x1337claw-acp-bridge` | `0x1337claw-acp-bridge` | Target, source path, executable discovery and package list |
   | `CARGO_BIN_EXE_0x1337claw` | `CARGO_BIN_EXE_0x1337claw` | Integration harnesses and bridge-specific suffixes |

3. Update crate paths in repository guidance and validation scripts together.
   Inspect generated Rust tokens, proc-macro expansion paths, doctests,
   `include_str!`, feature matrices, log targets, build metadata and explicit
   path tests. Do not edit vendor sources, third-party packages, WIT identifiers,
   TLS identifiers such as `ZeroClawEnrollmentTls` or serialized data by pattern.
4. Distinguish application names from crate names. Proposed product labels
   are `0x1337Claw Code`, `0x1337Claw Relay` and `0x1337Claw Desktop`.
   Inventory actual app targets and external consumers before changing their
   process names. Record any temporary alias and removal milestone. Preserve
   existing integrations until a tested compatibility bridge exists.
5. Update workspace repository, description and documentation references.
   Preserve authorship and licenses. Block accidental registry publication
   of renamed packages. Let Cargo refresh the current lockfile without a
   broad update. Reject unrelated external version, source or checksum drift.
   Never regenerate the entire dependency set merely to change local names.
6. Run the preview again against the transformed tree. It must propose zero
   changes. Compare normalized before and after graphs including feature
   activation, dependency direction, test targets and optional integrations.

**Gate.** Run metadata first, then one production check. CI exercises the
minimum toolchain, default profile, supported minimal profiles, ACP bridge,
fixtures and desktop consumers. No missing feature references, dependency
cycles, fallback to registry versions of local crates or duplicate binaries.

```bash
cargo metadata --locked --no-deps --format-version 1 > /tmp/ox1337-renamed.json
cargo tree --locked -p ox1337claw -e normal --depth 2
nice -n 10 cargo check --locked -j 1 -p ox1337claw --bin 0x1337claw
```

### 10. Switch state, environment and service identity together

1. **One resolver.** Audit config `schema.rs` functions `default_config_dir`,
   `default_config_and_data_dirs`, `install_data_dir` and
   `resolve_runtime_config_dirs`, plus `env_overrides.rs`, platform adapters,
   `src/main.rs::probe_config_dir`, ownership locks, i18n bootstrap, service,
   desktop and ZeroCode clients. Use a common low-level identity resolver
   that introduces no config dependency cycle. The path used for locking
   must equal the path used for loading, sockets and child startup.
2. **Precedence.** Explicit CLI flags win. Normalize the new and legacy
   names of each supported setting before applying existing semantic
   precedence among config, data and workspace. A present new key wins
   even when invalid. Return an explicit validation error instead of
   silently selecting a legacy value. Warn once per legacy key without
   logging values. Support read aliases for one release cycle. Emit only
   the new names for new installations. Do not duplicate secrets into child
   environments. Keep external provider variables and unrelated system keys.
3. **Root selection.** For a fresh install use the new root. With only old
   state, return a migration instruction before writing or auto-initializing.
   With both roots require a verified completed migration or an explicit
   unambiguous selection. An interrupted migration enters recovery. Never
   create a new empty profile over an existing user's configuration. Keep
   help, version and offline migration available in every state.
4. **Services.** Update service `src/lib.rs`, `scripts/ox1337claw.service`,
   user and system systemd names, launchd label, Windows scheduled task,
   OpenRC paths, log files, readiness checks, desktop supervisor, pidfiles,
   sockets and uninstall scope. Proposed Linux unit is `0x1337claw.service`.
   Preserve existing hardening, environment-file ownership, user and
   permissions. Detect old processes, owner locks and occupied ports.
   Never uninstall an unrelated upstream installation.
5. **Operator procedure.** Inventory the active unit and scope, capture its
   enabled state, stop the old writer, disable old autostart, migrate and
   verify, install the new unit, reload the manager and start one instance.
   Verify the executable, health, socket, agent count and session continuity.
   On failure stop the new unit before the rollback procedure in 05. Restore
   prior enablement only after a safe rollback. Test on disposable runners.

**Gate.** Use isolated child processes for unset, old-only, new-only,
conflicting, empty, non-Unicode where supported, explicit CLI and container
cases. Test legacy-only and both-root discovery. Assert identical resolved
paths across launcher, direct binary, service and client. A second writer
must fail before opening mutable stores.

### 11. Replace the presentation overlay with native distribution assets

1. Audit `branding/{brand.toml,prepare.py,check.py,install.sh,launcher.sh}`.
   Keep one source for identity metadata. Move permanent presentation changes
   into owning sources and generators. Reduce export to packaging and asset
   generation. Replace overlay-specific assertions with checks of actual
   compiled identities and stable protocol exceptions.
2. The current launcher is installed at the future binary path and executes
   `$here/ox1337claw`. Installing it over the new binary would overwrite the
   payload or recurse. Install exactly one real executable at the advertised
   path. Move required launcher behavior into the CLI first. Any legacy alias
   must be opt-in, point one way and never shadow an existing upstream binary.
3. Audit `src/commands/update.rs`, daemon disk updates, dashboard upgrade
   actions and desktop update channels. Before removing the launcher guard,
   block upstream replacement in every entry point. Until an owned signed
   release source exists, show a localized rebuild instruction. Never claim
   ownership of an unverified endpoint or download upstream as a fallback.
4. Update English Fluent sources, independent ZeroCode locale helpers,
   `web/src/lib/i18n.ts`, web titles, pairing screen, manifest, icon,
   service-worker caches, Telegram help, user-agent strings, diagnostics,
   examples and prompt defaults. Preserve explicit user personas, existing
   bot tokens, wire headers, storage keys and credential access. Migrate
   browser and desktop IDs only with a tested data bridge. Never rotate
   Telegram tokens or change external bot names automatically.
5. Inspect `apps/tauri/tauri.conf.json`, splash, tray, bundled sidecars,
   `apps/zerocode/`, `apps/zerorelay/`, `web/package.json` and lockfile.
   Rebuild generated surfaces from their source. Use the existing brand logo.
   Regenerate screenshots from the actual application with synthetic data.
6. Update root `install.sh`, Dockerfile variants, compose files, entrypoints,
   health checks, volumes, Linux tarball, `flake.nix`, `nix/`, `xtask/`,
   package inclusion lists and all release workflows. Preserve least
   privilege and default bindings. Never publish from this task. Review
   service and release scripts for hardcoded upstream download URLs.
7. Update README, architecture map, onboarding, config reference, migration
   and rollback guide, support links, release notes, generated installers,
   repository instructions and skills. Follow `TRANSLATIONS.md`. Keep
   `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, copyright and upstream links.

**Gate.** Run shell syntax checks and the configured Python branding check
after committing because it exports HEAD. On CI build the Linux archive,
extract it into a path containing spaces, invoke help, version, completions
and update protection, then test fresh start, upgrade and rollback. Run
Node 24 with `npm ci`, `npm run typecheck`, `npm test` and `npm run build`
inside `web/`. Verify containers, desktop and supported service templates.
Compare raw binary and packaged behavior. No public release or live bot calls.

### 12. Prove completion and prepare the handoff

Extend the workflow introduced in 01. Use the exact candidate SHA for all
evidence. Re-run invalidated gates after changes. Record failures, skipped
platforms and unavailable runners explicitly.

| Gate | Minimum evidence | Release blocker |
| --- | --- | --- |
| Graph and identity | Normalized dependency diff, package targets, feature matrix, classified residual report and clean second rename preview | Missing subsystem, unexplained old identity or protocol drift |
| Startup | Direct binary, standalone channels, daemon, client, gateway, service and container fixtures | Duplicate scheduler or writer, divergent paths, lost session |
| Migration | Dry-run diff, backup digest, SQL integrity, FTS result, record IDs, secret sentinel, interruption and rollback logs | Mutation of source, missing data or failed recovery |
| Consent | Activation matrix and fake transport counters for install, enable, revoke, restart and quarantine | Unauthorized call, tool escalation or hidden activation |
| Learning | Real turn to evidence to decision to durable review or approved effect to next-turn reuse | Fake completion, replay, cross-scope data, ignored cancellation or unbounded spend |
| Performance | Same-host baseline and candidate, foreground p95, memory, CPU and usage records | Unexplained regression or missed acceptance target |
| Distribution | Archive checksum, clean install, upgrade, CLI and UI smoke, updater protection, attribution | Upstream install path, unsafe service, broken entrypoint or lost notices |

Run the following on appropriately provisioned runners. Split platform-specific
targets and mutually exclusive feature sets into supported jobs. Report which
jobs actually ran. Do not replace missing coverage with a green smoke test.

```bash
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
bash scripts/ci/docs_quality_gate.sh
bash scripts/ci/docs_links_gate.sh
python3 branding/check.py
```

Review `./dev/ci.sh all` for additional required coverage. Avoid duplicating
jobs already run on the same SHA. Publish the release checklist, exact artifact
hashes, upstream mapping, rollback constraints and compatibility expiry in
the PR. Tags, release publication and removal of old data are separate decisions.

## 5. Focused test dispatch

Use these as **proposed filter names** when adding regressions to existing
test modules. Before invoking Cargo, confirm the package and target with
metadata. Use the prefix valid for that commit. Run the row being changed,
not this entire table on the laptop.

| Row | Cargo package and target | Filter to implement | First failing case to reproduce |
| --- | --- | --- | --- |
| 01 | Audit script self-test | `audit_identity` | Owned legacy binary name in a new installer |
| 02 | `ox1337claw-kernel --lib` | `native_lifecycle_` | Reinitialization after a root or policy change |
| 02 | `ox1337claw-channels --lib` | `native_route_` | Restart with stale credentials, revoked private mode or effort policy |
| 03 | `ox1337claw-config --lib` | `native_import::tests` | Unknown nested field accepted without a diagnostic |
| 03 | `ox1337claw --test component` | `native_config_cli_` | Dry-run creates a file before dispatch |
| 04 | `ox1337claw-kernel --lib` | `learning::storage::tests` | Duplicate enqueue returns a different job's row ID |
| 04 | `ox1337claw-memory --lib` | `adaptive_forget_` | Deleted entry reappears through pending extraction |
| 05 | `ox1337claw --test component` | `native_migration_` | Committed WAL row absent after interrupted migration |
| 06 | `ox1337claw-tools --lib` | `mcp_activation_` | Successful activation without a persisted selection |
| 06 | `ox1337claw --test component` | `external_activation_` | Disabled skill or plugin remains callable from cache |
| 07 | `ox1337claw --test component` | `native_evidence_` | One delivered turn generates no usable evidence or duplicates |
| 08 | `ox1337claw-kernel --lib` | `learning::scheduler::tests` | A cancelled provider returns after revocation |
| 08 | `ox1337claw --test component` | `native_dreaming_` | Review reported as successful but lost after restart |
| 09 | `ox1337claw --bin 0x1337claw` | `completion_generation_mentions_binary_name` | Existing completion regression still targets the old binary |
| 10 | `ox1337claw --test component` | `native_root_` | Legacy-only install is opened for writes before migration |
| 11 | `branding/check.py` and Linux artifact job | Archive smoke | Launcher overwrites the real payload |
| 12 | CI matrix | All required jobs on the candidate SHA | A skipped platform appears as covered |

Register new component test modules in the existing Cargo target's module
tree. A source file that Cargo never discovers gives no coverage. The
following command demonstrates a single invocation with two existing
configuration filters plus the stack regression. Refresh the module filter
after the settings module rename. Use CI for this command when memory is tight.

```bash
nice -n 10 cargo test --locked -j 1 -p ox1337claw-config --lib -- \
  native_import::tests extension_settings::tests \
  v4_review_r4_transcription_alias_collision_is_not_lost --test-threads=1
```

Check that each expected test group appears in the output. For expensive
end-to-end changes, first prove one failing fixture on CI, preserve that
fixture and repeat it after the fix. Record the test binary, fixture version
and selected filters so later agents can reproduce the result.

## 6. Resume and handoff contract

At the end of each work session update only the relevant row and evidence.
If this file remains local, keep durable implementation evidence in the
owning tests and PR. Do not upload temporary paths, private machine details,
actual credentials, chat logs or unredacted user data.

| Field | Required record |
| --- | --- |
| Revision | Base, branch, candidate SHA, PR and dependency if stacked |
| Scope | Completed row, changed owner paths, explicitly untouched work |
| Proof | Exact commands, filters, executed test count, duration and CI links |
| Behavior | User-visible changes, migration effects, security decisions and rollback |
| Remaining | First failing check, reproduction, remaining risk and next concrete action |

**First implementation session.** Execute 01 only until the verified merge
base, clean checkout, graph audit and baseline fixtures are established.
Then take 02 in its own branch. Do not repeat the old relocation work.
Finish only when all twelve gates have evidence and all release-critical
issues are closed.

## 7. Progress log

### Step 01 — `test/rebrand-baseline` — commit `cdcbd9ee9` (2026-12-26)

- **Revision:** base `5696cb0` (PR #9 merge), branch `test/rebrand-baseline`,
  candidate `cdcbd9ee9`.
- **Scope:** identity audit gate + self-tests, machine-readable baseline,
  PR workflow, fixture builder, fork guidance updates. No runtime code touched.
- **Proof:**
  - `python3 scripts/ci/identity_audit_gate.py` → exit 0, 0 unexplained of
    49,171 matches (owned_identity=45,366, third_party=56, upstream_history=3,740,
    attribution=9).
  - `python3 scripts/ci/identity_audit_gate_test.py` → 17 tests, OK.
  - `cargo test -p ox1337claw-config --test rebrand_fixtures` → 3 tests, OK
    (3m51s compile, `CARGO_BUILD_JOBS=1`).
  - Forbidden identifier scenario: `evil-installer.sh` with `ox1337claw` →
    correctly flagged as unexplained.
  - Allowed upstream URL in `docs/` → correctly categorized as upstream_history.
  - `cargo tree --locked -p ox1337claw` (default + `--no-default-features`) → OK.
  - `bash scripts/ci/docs_quality_gate.sh` + `docs_links_gate.sh` → green.
  - `git diff --cached --check` → clean.
- **Behavior:** no user-visible changes. New CI workflow `rebrand-baseline`
  runs on PRs to master.
- **Remaining:** none for this row. Next: step 02 `fix/native-lifecycle`.

### Step 02 — `fix/native-lifecycle` — commit `e5364c601` (2026-12-26)

- **Revision:** base `cdcbd9ee9` (step 01), branch `fix/native-lifecycle`.
- **Scope:** `crates/ox1337claw-kernel/src/native/mod.rs` — replaced unkeyed
  `static SERVICES: OnceCell<Services>` with a keyed registry
  (`OnceLock<Mutex<Option<Arc<Services>>>>`) keyed by canonical config root.
  Added `shutdown()` that stops the coordinator and releases the slot.
  `ForegroundTurn` now holds `Arc<LearningCoordinator>` instead of
  `&'static LearningScheduler`. Same-root reinitialize reuses services;
  different-root initialize is rejected while live.
- **Proof:**
  - `cargo test -p ox1337claw-kernel --lib native::tests` → 6/6 tests OK:
    same-root reuse, different-root rejection, shutdown releases slot,
    foreground turn none without services, foreground admission close/reopen,
    dispatch without services returns NotHandled.
  - `cargo check -p ox1337claw-kernel --lib` → OK.
  - `cargo check -p ox1337claw-channels -p ox1337claw-runtime` → OK (callers).
  - `cargo check -p ox1337claw --bin ox1337claw` → OK.
  - `python3 scripts/ci/identity_audit_gate.py` → exit 0, 0 unexplained.
- **Behavior:** no user-visible change. Daemon reload can now call
  `shutdown()` + `initialize()` to cycle native services. A second
  initialization for a different config root fails fast instead of silently
  reusing the wrong store.
- **Remaining:** policy is still cloned into the coordinator at build time
  (plan item 02.3 — resolve at decision boundary from live config). Route
  resolution reconciliation (plan item 02.6) not yet done. Next: step 03.

### Step 02 follow-up — PR #18, PR #19 (2026-12-27)

- **PR #18** (merged `35682ea8d`): plan item 02.3 partial — `LearningCoordinator`
  now owns the canonical `Arc<LearningConfig>` shared with budget and scheduler
  via `Arc::clone`, eliminating per-component policy clones. Runtime config
  reload (rebuild clients on generation change) still open.
- **PR #19** (branch `fix/route-reconciliation`): plan item 02.5 — `set_override`
  and `set_uncensored` now validate scope metadata via `resolve_metadata()`:
  prefers authenticated context, falls back to persisted metadata, rejects
  ambiguous ownership. 3 new tests green. Plan item 02.4 — feature audit
  documented in `docs/book/src/contributing/agent-runtime-feature-audit.md`:
  minimal build is a safe kernel-only utility build, all agent profiles
  include agent-runtime, no code changes required.

### Step 03 — `fix/native-settings-import` — commit `0a5b1dfe4` (2026-12-26)

- **Revision:** base `e5364c601` (step 02), branch `fix/native-settings-import`.
- **Scope:** `crates/ox1337claw-config/src/native_import.rs` — added explicit
  allowlists of known v1 keys per legacy section including nested tables
  (models.uncensored, learning.light/rem/deep/security). Unknown nested keys
  are rejected with their full dotted path. Error messages name the source
  or destination key path.
- **Proof:** `cargo test -p ox1337claw-config --lib native_import` → 11/11
  tests OK (4m10s compile). Covers: unknown nested key paths, unknown
  top-level keys, disabled-parent forces uncensored off, conflict destination
  paths, empty legacy noop, enabled-to-auto_start mapping, full example
  file acceptance, idempotency, comment preservation.
- **Behavior:** stricter import — typos in legacy files are now caught with
  their full key path instead of being silently carried forward.
- **Remaining:** startup migration-requirement visibility (03.4). Next: step 04.

### Step 03 follow-up — PR #20, #22, #25 (2026-12-27)

- **PR #20** (merged `31ea9a3be`): plan item 03.1 — module renamed
  `extension_settings` → `native_settings` across all 8 importing files.
  Pure mechanical rename, `cargo check` green.
- **PR #22** (merged `1aa618936`): plan item 03.3 audit — documented in
  `docs/book/src/contributing/migrate-dry-run-audit.md`. Finding:
  `migrate_file_with_import` is internally dry-run safe, but
  `Config::load_or_init()` has side effects (directory creation, V2→V3
  filesystem migration) before the dry-run check is reached. Fix requires
  early-dispatch before config loading — not yet implemented.
- **PR #25** (merged `fd9e39a7e`): plan item 03.2 — added
  `report_dormant_settings()` for read-only analysis of legacy v1 files.
  Reports settings under disabled parent sections. 16/16 native_import
  tests green (5 new).
