# Dry-Run Audit: `config migrate` Side-Effect Analysis

Audit of the full command path before `migrate_file_with_import`, per
rebrand plan item 03.3. Conducted 2026-12-27 on master `9c97a27af`.

## Requirement

> Dry-run must avoid initialization, locks that create files, key generation,
> backups and writes. Compare source trees before and after.

## Findings

### F1: `migrate_file_with_import` itself is dry-run safe — OK

`crates/ox1337claw-config/src/migration.rs:2328` — the function checks
`if dry_run || migrated == raw` at line 2352 and returns `Ok(None)` **before**
any filesystem writes (backup, temp file, atomic save). All parsing,
validation, and import merging happen in-memory before this check.

**Verdict:** The function correctly handles dry-run internally.

### F2: `Config::load_or_init()` has side effects before dispatch — ISSUE

`src/main.rs:10702` calls `Config::load_or_init()` for **all** commands
before dispatching to the `ConfigCommands::Migrate` arm (line 14212).
`load_or_init()` (`crates/ox1337claw-config/src/schema.rs:27919`):

| Side effect | Location | Dry-run impact |
| --- | --- | --- |
| V2→V3 filesystem migration | schema.rs:27952 | Moves `<install>/workspace/` → `<install>/agents/default/workspace/` |
| Skills relocation | schema.rs:27963 | Moves skills to `<install>/shared/` |
| Creates data directory | schema.rs:27998 | `create_owner_only_dir(&data_dir)` unconditionally |
| Creates shared directory | schema.rs:28005+ | `<install>/shared/` created |
| May create default config | (further down) | Fresh-install seeding |

**Verdict:** Even `config migrate --dry-run` triggers directory creation and
potential file moves before the dry-run check is reached.

### F3: No read-only config load exists — ISSUE

The only public entry point is `Config::load_or_init()`. There is no
`Config::load()` that reads without initializing. Path resolution functions
(`default_config_dir`, `resolve_runtime_config_dirs`) are private.

**Verdict:** Callers cannot resolve the config path without triggering
initialization side effects.

### F4: Ownership guards not acquired for Config commands — OK

`standalone_ownership` (main.rs:10600) is only acquired for `Commands::Agent`
and `Commands::Acp`. `daemon_ownership` (main.rs:10657) only for
`Commands::Daemon`. `Commands::Config` does not trigger lock file creation.

**Verdict:** No lock files are created for config commands.

### F5: Early-dispatch pattern exists — OK

`Commands::Completions` (main.rs:10445), `Commands::MarkdownHelp`, and
`Commands::MarkdownSchema` (main.rs:10449) all return before config loading.
This pattern can be extended to `config migrate --dry-run`.

**Verdict:** The codebase already has the pattern needed for the fix.

## Required fix (not yet implemented)

1. Make `default_config_dir` (or a wrapper) public in `ox1337claw-config`
2. Add early-dispatch block in `async_main_inner` (after line 10466, before
   ownership guards at line 10596) for:
   `Commands::Config { config_command: ConfigCommands::Migrate { dry_run: true, .. } }`
3. The early dispatch resolves the config path from `cli.config_dir` or
   `default_config_dir()`, calls `migrate_file_with_import` with
   `dry_run=true`, prints the result, and returns — all before
   `Config::load_or_init()` is reached.
4. Add a test that compares source trees before and after a dry-run,
   verifying zero filesystem changes.

## Comparison: source trees before/after dry-run

To be verified after fix implementation. Expected: zero differences.
Currently: data directory and shared directory are created even for dry-run.
