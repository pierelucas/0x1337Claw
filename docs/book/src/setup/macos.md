# macOS

Install, update, run as a LaunchAgent, and uninstall on macOS (Intel or Apple Silicon).

## Install

```sh
./install.sh
```

That is the whole install. Run it from a clone, or pipe it from `curl`:

<div class="os-tabs-src">

#### sh

<!-- >>> generated:unix-fast-command by `cargo generate installers` - do not edit <<< -->
```sh
curl -fsSL https://raw.githubusercontent.com/ox1337claw-labs/ox1337claw/master/install.sh | sh
```
<!-- >>> end generated:unix-fast-command <<< -->

</div>

The [canonical installation paths](../getting-started/quickstart.md#install) explain the fast and guided routes, explicit source builds, app selection, PATH handoff, and the next Quickstart step.

### Homebrew

<div class="os-tabs-src">

#### sh

```sh
brew install ox1337claw
```

</div>

Gets you `brew services` integration. Binary lives at `$HOMEBREW_PREFIX/bin/ox1337claw`.

The Homebrew service uses the data directory under the Homebrew prefix.
To point an interactive ZeroClaw CLI at the same directory:

<div class="os-tabs-src">

#### sh

```sh
export ZEROCLAW_DATA_DIR="$(brew --prefix)/var/ox1337claw"
```

</div>

Add that to your shell profile if you want it permanent.

## System dependencies

Most features work with a stock macOS install. Optional extras:

| Feature | Install |
|---|---|
| Docs translation | `brew install gettext` |
| Browser tool | Playwright pulls Chromium automatically on first use |
| Hardware | No native GPIO on macOS; use a USB-attached board. See [Hardware](../hardware/index.md) |
| iMessage channel | Requires macOS 11+. See [Channels → Other chat platforms](../channels/chat-others.md) |

## Running as a service

<div class="os-tabs-src">

#### sh

```sh
ox1337claw service install   # writes ~/Library/LaunchAgents/com.ox1337claw.daemon.plist
ox1337claw service start
ox1337claw service status
```

</div>

Logs go to `~/.ox1337claw/logs/` (Homebrew installs: `$HOMEBREW_PREFIX/var/ox1337claw/logs/`):

<div class="os-tabs-src">

#### sh

```sh
tail -f ~/.ox1337claw/logs/daemon.stdout.log
```

</div>

For Homebrew installs, prefer:

<div class="os-tabs-src">

#### sh

```sh
brew services start ox1337claw
brew services info ox1337claw
```

</div>

Both methods produce the same end state, a loaded LaunchAgent that starts on login. Pick one and stick with it.

Full details: [Service management](./service.md).

## Update

Standard release updates carry the native adapters for both minimal and full
tool settings. Full stays the default for new and existing installations,
including configurations without `[tools]`. Minimal, eleven tools in Chat and
eight in Code/ACP, is opt-in through `optional = []`. Explicit selections are
preserved; named entries select individual extras. Full preserves existing
integration prerequisites and
permission gates. Plain Cargo-default source builds, including a Homebrew formula
that uses only those defaults, can still omit adapters. See
[minimal/full tools and build recovery](../tools/overview.md#builds-and-upgrade-path).

Re-run the installer, it detects the existing install and upgrades in place:

<div class="os-tabs-src">

#### sh

```sh
curl -fsSL https://raw.githubusercontent.com/ox1337claw-labs/ox1337claw/master/install.sh | sh -s -- --skip-quickstart
ox1337claw service restart
```

</div>

Or from a clone:

<div class="os-tabs-src">

#### sh

```sh
cd /path/to/ox1337claw
git pull
./install.sh --skip-quickstart
ox1337claw service restart
```

</div>

If installed via Homebrew instead:

<div class="os-tabs-src">

#### sh

```sh
brew update && brew upgrade ox1337claw
brew services restart ox1337claw
```

</div>

## Uninstall

<div class="os-tabs-src">

#### sh

```sh
# stop and unregister the service
ox1337claw service stop
ox1337claw service uninstall

# Homebrew
brew uninstall ox1337claw

# bootstrap / cargo
rm ~/.cargo/bin/ox1337claw
```

</div>

Remove config and workspace (optional: this deletes conversation history):

<div class="os-tabs-src">

#### sh

```sh
# Homebrew workspace
rm -rf "$HOMEBREW_PREFIX/var/ox1337claw"

# Default workspace (includes logs at ~/.ox1337claw/logs)
rm -rf ~/.ox1337claw ~/.config/ox1337claw
```

</div>

## Gotchas

- **Homebrew config path mismatch.** The `brew services` daemon reads config from `$HOMEBREW_PREFIX/var/ox1337claw/`, not `~/.ox1337claw/`. If your service is reading stale config, check which one the daemon sees and set `ZEROCLAW_DATA_DIR` accordingly.
- **First launch of the browser tool** downloads Chromium (~150 MB) via Playwright.
- **Apple Silicon and Intel:** the bootstrap script detects the architecture and uses a matching prebuilt release artifact when one is available. If the release has no matching artifact, the installer stops. Use `--source` to compile locally. Homebrew selects the appropriate package for the host.

## Next

- [Service management](./service.md)
- [Quickstart](../getting-started/quickstart.md)
- [Operations → Overview](../ops/overview.md)
