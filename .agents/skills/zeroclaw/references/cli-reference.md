# ZeroClaw CLI Reference

Curated operational reference for common `ox1337claw` commands. It is not an exhaustive command tree; use `ox1337claw --help` and `ox1337claw <command> --help` for the commands and flags in the installed build.

## Table of Contents

1. [Agent](#agent)
2. [Onboarding](#onboarding)
3. [Status & Diagnostics](#status--diagnostics)
4. [Memory](#memory)
5. [Cron](#cron)
6. [Providers & Models](#providers--models)
7. [Gateway & Daemon](#gateway--daemon)
8. [Service Management](#service-management)
9. [Channels](#channels)
10. [Security & Emergency Stop](#security--emergency-stop)
11. [Hardware Peripherals](#hardware-peripherals)
12. [Skills](#skills)
13. [Shell Completions](#shell-completions)

---

## Agent

Interactive chat or single-message mode.

```bash
ox1337claw agent -a assistant                                          # Interactive REPL
ox1337claw agent -a assistant -m "Summarize today's logs"              # Single message
ox1337claw agent -a assistant -p anthropic --model claude-sonnet-4-6   # Override provider/model
ox1337claw agent -a assistant -t 0.3                                   # Set temperature
ox1337claw agent -a assistant --peripheral nucleo-f401re:/dev/ttyACM0  # Attach hardware
```

`-a <alias>` is required and must match a configured `[agents.<alias>]` entry — there is no default agent.

**Key flags:**
- `-m <message>` — single message mode (no REPL)
- `-p <provider>` — override provider (openrouter, anthropic, openai, ollama)
- `--model <model>` — override model
- `-t <float>` — temperature (0.0–2.0)
- `--peripheral <name>:<port>` — attach hardware peripheral

The agent has access to 30+ tools gated by security policy: shell, file_read, file_write, file_edit, glob_search, content_search, memory_store, memory_recall, memory_forget, browser, http_request, web_fetch, web_search, cron, delegate, git, and more. Max tool iterations defaults to 10.

---

## Quickstart

First-time setup. Picks a model provider, writes a working `~/.ox1337claw/config.toml`, and binds one agent to that provider in a single shot.

```bash
ox1337claw quickstart                                                           # Interactive prompts
ox1337claw quickstart --model-provider ollama --model qwen2.5:7b                # Non-interactive (local)
ox1337claw quickstart --model-provider openrouter --model openrouter/auto \
                    --api-key sk-or-... --agent or                            # Non-interactive (hosted)
```

**Flags:**
- `--model-provider <name>` — anthropic, openai, openrouter, ollama, gemini, glm, telnyx, …
- `--model <id>` — model id to write for the new provider entry
- `--api-key <key>` — API key (omit for local providers like ollama)
- `--agent <alias>` — agent alias (defaults to a sanitized provider name)

Creates `~/.ox1337claw/config.toml` with `0600` permissions. Quickstart is idempotent: re-running it on a configured install leaves the existing config alone. To change one field afterward, use `ox1337claw config set <path> <value>`; to reconfigure channels, use `ox1337claw config set channels.<type>.<alias>.<field> <value>`. For secret fields, omit the value to use the masked input prompt, for example `ox1337claw config set channels.telegram.default.bot-token`. Per-channel guides live under [Channels → Overview](../../../../docs/book/src/channels/overview.md).

---

## Status & Diagnostics

```bash
ox1337claw status                    # System overview
ox1337claw doctor                    # Run all diagnostic checks
ox1337claw doctor models             # Probe model connectivity
ox1337claw doctor traces             # Query execution traces
```

---

## Memory

```bash
ox1337claw memory list                              # List all entries
ox1337claw memory list --category core --limit 10   # Filtered list
ox1337claw memory get "some-key"                    # Get specific entry
ox1337claw memory stats                             # Usage statistics
ox1337claw memory clear --key "prefix" --yes        # Delete entries (requires --yes)
```

**Key flags:**
- `--category <name>` — filter by category (core, daily, conversation, custom)
- `--limit <n>` — limit results
- `--key <prefix>` — key prefix for clear operations
- `--yes` — skip confirmation (required for clear)

---

## Cron

```bash
ox1337claw cron list                                                      # List all jobs
ox1337claw cron add '0 9 * * 1-5' 'Good morning' --tz America/New_York   # Recurring (cron expr)
ox1337claw cron add-at '2026-03-11T10:00:00Z' 'Remind me about meeting'  # One-time at specific time
ox1337claw cron add-every 3600000 'Check server health'                   # Interval in milliseconds
ox1337claw cron once 30m 'Follow up on that task'                         # Delay from now
ox1337claw cron pause <id>                                                # Pause job
ox1337claw cron resume <id>                                               # Resume job
ox1337claw cron remove <id>                                               # Delete job
```

**Subcommands:**
- `add <cron-expr> <command>` — standard cron expression (5-field)
- `add-at <iso-datetime> <command>` — fire once at exact time
- `add-every <ms> <command>` — repeating interval
- `once <duration> <command>` — delay from now (e.g., `30m`, `2h`, `1d`)

---

## Providers & Models

```bash
ox1337claw providers                                # List all 40+ supported providers
ox1337claw models list                              # Show cached model catalog
ox1337claw models refresh --all                     # Refresh catalogs from all providers
ox1337claw models set anthropic/claude-sonnet-4-6   # Set default model
ox1337claw models status                            # Current model info
```

Model routing in config.toml:

```toml
[[model_routes]]
hint = "reasoning"
model_provider = "openrouter"
model = "anthropic/claude-sonnet-4-6"
```

---

## Gateway & Daemon

```bash
ox1337claw gateway                                 # Start HTTP gateway (foreground)
ox1337claw gateway -p 8080 --host 127.0.0.1        # Custom port/host

ox1337claw daemon                                  # Gateway + channels + scheduler + heartbeat
ox1337claw daemon -p 8080 --host 0.0.0.0           # Custom bind
```

**Gateway defaults:**
- Port: 42617
- Host: 127.0.0.1
- Pairing required: true
- Public bind allowed: false

---

## Service Management

OS service lifecycle (systemd on Linux, launchd on macOS).

```bash
ox1337claw service install     # Install as system service
ox1337claw service start       # Start the service
ox1337claw service status      # Check service status
ox1337claw service stop        # Stop the service
ox1337claw service restart     # Restart the service
ox1337claw service uninstall   # Remove the service
```

**Logs:**
- macOS: `~/.ox1337claw/logs/daemon.stdout.log`
- Linux: `journalctl -u ox1337claw`

---

## Channels

Channels use alias-keyed entries under `[channels.<type>.<alias>]`. Availability depends on the installed build's feature set; consult the current channel guide and generated config reference before configuring a channel.

```bash
ox1337claw channels list       # List configured channels
ox1337claw channel doctor      # Check channel health
```

---

## Security & Emergency Stop

**Emergency stop is not enforced.** No running agent, daemon, or tool reads the state file `ox1337claw estop` used to write, so it stops nothing. Every form of the command (including `status` and `resume`) refuses to run and changes no state. Do not use it to halt the agent. To halt the agent now, stop the ZeroClaw process itself.

The command still accepts `--level kill-all|network-kill|domain-block|tool-freeze`, `--domain`, `--tool`, `resume --network|--domain|--tool`, and `resume --otp`, but each invocation ends with the not-enforced error.

Autonomy lives on a risk profile and a runtime profile, both alias-keyed; the agent points at them via `[agents.<alias>] risk_profile = "..."` and `runtime_profile = "..."`:

```toml
[risk_profiles.assistant]
level = "supervised"                           # readonly | supervised | full
workspace_only = true
allowed_commands = ["git", "cargo", "python"]
forbidden_paths = ["/etc", "/root", "~/.ssh"]

[runtime_profiles.assistant]
max_actions_per_hour = 20
max_cost_per_day_cents = 500
```

---

## Hardware Peripherals

```bash
ox1337claw hardware discover                              # Find USB devices
ox1337claw hardware introspect /dev/ttyACM0               # Probe device capabilities
ox1337claw peripheral list                                # List configured peripherals
ox1337claw peripheral add nucleo-f401re /dev/ttyACM0      # Add peripheral
ox1337claw peripheral flash-nucleo                        # Flash STM32 firmware
ox1337claw peripheral flash --port /dev/cu.usbmodem101    # Flash Arduino firmware
```

**Supported boards:** STM32 Nucleo-F401RE, Arduino Uno R4, Raspberry Pi GPIO, ESP32.

Attach to agent session: `ox1337claw agent -a assistant --peripheral nucleo-f401re:/dev/ttyACM0`

---

## Skills

```bash
ox1337claw skills list         # List installed skills
ox1337claw skills install <path-or-url>  # Install a skill
ox1337claw skills audit        # Audit installed skills
ox1337claw skills remove <name>  # Remove a skill
```

---

## Shell Completions

```bash
ox1337claw completions zsh     # Generate Zsh completions
ox1337claw completions bash    # Generate Bash completions
ox1337claw completions fish    # Generate Fish completions
```

---

## Config File

Default location: `~/.ox1337claw/config.toml`

Config resolution order (first match wins):
1. `ZEROCLAW_CONFIG_DIR` environment variable
2. `ZEROCLAW_WORKSPACE` environment variable
3. `~/.ox1337claw/active_workspace.toml` marker file
4. `~/.ox1337claw/config.toml` (default)
