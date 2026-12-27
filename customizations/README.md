# Native settings and migration

The daemon and standalone channels start one set of kernel services per
process. The provider crate resolves model aliases. The tools crate owns MCP
presets. The memory and infrastructure crates own adaptive memory and session
overrides. The kernel owns the scheduler and command dispatch.

## Upgrade an existing installation

Stop the daemon and standalone channels. Back up the entire installation,
including credentials, SQLite sidecars and agent workspaces. Keep it private.
The default root remains `~/.ox1337claw` during this transition. The Linux
launcher accepts `OX1337CLAW_CONFIG_DIR`, `OX1337CLAW_DATA_DIR` and
`OX1337CLAW_WORKSPACE` in preference to their `ZEROCLAW_` counterparts.

For installations with a version-one `customizations/extensions.toml`, run
the following commands against the same configuration directory. The first
command validates the proposed configuration. The second uses the existing
config migration backup and atomic replacement mechanism.

```sh
0x1337claw config migrate --extensions --dry-run
0x1337claw config migrate --extensions
```

The importer leaves the legacy file intact. Inspect the new sections before
restarting. Unknown top-level sections and conflicting native tables stop the
import. Repeating an unchanged import is safe. Once the native settings change,
use only the native file. The old file is never a runtime fallback.

| Legacy section | Native section | Changes |
| --- | --- | --- |
| `models` | `model_registry` | Remove the parent switch. A disabled parent keeps uncensored mode off. |
| `mcp` | `mcp_presets` | Remove the parent switch. Server connections remain under the separate native MCP configuration. |
| `memory` | `adaptive_memory` | Remove the parent switch. Keep retrieval and extraction settings. |
| `learning` | `learning` | Convert `enabled` to `auto_start`. Preserve the nested schedules and security settings. |

The default catalog path is `mcps/registry.json` under the config directory.
A missing catalog provides an empty list. The [example](mcps/registry.example.json)
is metadata only. The repository's [legacy fixture](legacy.example.toml)
illustrates the import format.

## Operational limits and rollback

Automatic scheduling defaults to off. Agent administrators can control the
scheduler with `/dreaming`. Without a utility model, REM and deep inference
are skipped. Explicit effort routing takes precedence over registry defaults.
The learning pipeline still needs end-to-end verification and implementation
of durable proposal review and approved skill mutations. Do not rely on a
review outcome as proof that a proposal was saved.

The import does not relocate databases. Existing overrides, memory and jobs
remain in `data/customizations/extensions.sqlite3`. Starting the runtime creates
missing tables. To roll back, stop all writers, preserve any newer writes for
reconciliation, restore the offline snapshot and restart the previous binary.
For a configuration-only rollback before restarting, restore the backup path
reported by the migration. Never run two writers against the same state.
