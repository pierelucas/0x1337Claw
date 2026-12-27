# Agent-Runtime Feature Audit

Audit of the root `agent-runtime` feature gate and its `cfg` sites, per
rebrand plan item 02.4. Conducted 2026-12-27 on master `35682ea8d`.

## Feature definition

`agent-runtime` is a **default feature** in the root `Cargo.toml`:

```toml
default = ["agent-runtime", "default-channels", "acp-bridge", "gateway", ...]

agent-runtime = [
    "dep:ox1337claw-i18n", "dep:similar", "dep:zeroize",
    "dep:ox1337claw-runtime", "dep:ox1337claw-eval", "dep:ox1337claw-channels",
    "dep:ox1337claw-tools", "dep:rusqlite", "dep:which", "dep:shell-words",
    "dep:glob", "dep:regex", "dep:crossterm", "dep:tokio-tungstenite",
    "dep:rustls", ...
]
```

## cfg site inventory

| Metric | Count |
| --- | --- |
| `cfg(feature = "agent-runtime")` sites | 397 |
| `cfg(not(feature = "agent-runtime"))` sites | 29 |
| Files with agent-runtime cfg | 6 |

Files: `src/lib.rs`, `src/main.rs`, `src/memory/cli.rs`, `src/commands/mod.rs`,
`src/commands/update.rs`, `src/alias_cli/mod.rs`.

The 29 negative sites are almost exclusively i18n fallbacks (English text
when Fluent is unavailable) and minor command-output fallbacks. They do not
gate security-relevant behavior.

## Distribution profiles (xtask `Selection`)

| Selection | ID | agent-runtime | Agent execution |
| --- | --- | --- | --- |
| Full | `default` | Yes | Yes |
| Minimal | `minimal` | **No** | **No** (kernel-only utility) |
| Dist | `dist` | Yes | Yes |
| DistBroad | `dist-broad` | Yes | Yes |
| DistCompat | `dist-compat` | Yes | Yes |
| CliOnly | `cli-only` | Yes (test-verified) | Yes |
| All | `all` | Yes | Yes |

## Findings

### F1: Minimal build does not expose agent execution — OK

The `Minimal` selection (`--no-default-features`) excludes `agent-runtime`.
Without it:

- `composition::install()` is not called (`src/main.rs:9716` is gated),
  so no provider factory is registered — providers cannot be constructed.
- No channels, tools, runtime, or eval crates are linked.
- The binary provides config management, migration, and basic CLI
  utilities only. This is a safe kernel-only utility build.

**Verdict:** No change needed. The minimal build is correctly separated.

### F2: All agent-capable distributions include agent-runtime — OK

`CliOnly` (standard distribution without dashboard) test-verified to include
`agent-runtime` (`xtask/src/generate/spec.rs:1648`). All other agent-capable
selections (`Full`, `Dist`, `DistBroad`, `DistCompat`, `All`) include it by
construction.

**Verdict:** No supported agent profile drops a required subsystem.

### F3: Optional transports are separate — OK

Channels are opt-in via `default-channels`, `channels-full`, and individual
`channel-*` features. They are not pulled in by `agent-runtime` itself.
Hardware features (`hardware`, `peripherals`) are similarly separate.

**Verdict:** Optional transports are correctly separated from the core
agent runtime.

### F4: CI covers the minimal dependency graph — OK

`.github/workflows/rebrand-baseline.yml` verifies
`cargo tree --locked -p ox1337claw --no-default-features -e normal --depth 1`
resolves. `cross-platform-target.yml` builds release artifacts with
`--no-default-features --features "${FEATURES}"` where features are resolved
per-distribution by xtask.

**Verdict:** The minimal build is continuously verified in CI.

## Conclusion

The `agent-runtime` feature gate is correctly designed and implemented:

- The minimal (non-agent) build is a safe utility build that cannot execute
  agents — no provider factory, no channels, no tools.
- All supported agent profiles include the full runtime with all mandatory
  subsystems.
- Optional transports (channels, hardware) are independently selectable.
- CI continuously verifies both the default and minimal dependency graphs.

No code changes required. This document serves as the audit record for
plan item 02.4.
