# 0x1337Claw Extensions

Optional features that wrap and extend existing ZeroClaw infrastructure.
Nothing here is loaded automatically — each extension is opt-in via
`customizations/extensions.toml` in the ZeroClaw config directory.

## Phase 1: Model Registry

Named model aliases (`daily`, `code`, `utility`, `uncensored`) mapped to
existing `[[model_routes]]` hints. Persistent per-session model overrides
with `/model` and `/uc` Telegram commands.

- **Config:** `[models]` section in `extensions.toml`
- **Persistence:** `customizations/extensions.sqlite3` (migration 001)
- **Commands:** `/model <alias>`, `/model default`, `/uc on|off`
- **Disable:** Set `models.enabled = false` or remove the config file

## Phase 2: MCP Preset Manager (planned)

Catalog-based MCP server presets with lazy loading. Maps catalog entries
to existing `McpServerConfig` and uses the existing `McpRegistry` lifecycle.

- **Config:** `[mcp]` section in `extensions.toml`
- **Commands:** `/mcp list`, `/mcp on <name>`, `/mcp off <name>`

## Phase 3: Adaptive Memory (planned)

Post-turn memory extraction with scoped FTS5 retrieval. Extends the
existing `zeroclaw-memory` SQLite backend.

- **Config:** `[memory]` section in `extensions.toml`
- **Commands:** `/memory`, `/forget <id>`

## Configuration

See `extensions.example.toml` for the full schema. Key rules:

- Missing file = all extensions disabled
- Malformed enabled config = explicit startup error
- Config changes require restart (no hot reload in Phase 1)
- No credentials are stored in the extensions database

## Development

```bash
# Check compilation
cargo check -p ox1337-extensions

# Run tests
cargo test -p ox1337-extensions
```
