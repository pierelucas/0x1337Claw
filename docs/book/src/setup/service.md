# Service Management

ZeroClaw ships with first-class service integration for systemd (Linux), launchctl (macOS), and Task Scheduler (Windows). All three are driven by one CLI surface:

<div class="os-tabs-src">

#### sh

```sh
ox1337claw service install     # register the service
ox1337claw service start       # start it
ox1337claw service stop        # stop it
ox1337claw service restart     # stop + start
ox1337claw service status      # running / stopped, last exit code
ox1337claw service uninstall   # remove it
```

</div>

The platform-specific backends are implemented in `crates/ox1337claw-service/src/`. You don't have to think about them, but knowing what they produce helps when debugging.

## Linux: systemd

`ox1337claw service install` writes a user-scoped unit at `~/.config/systemd/user/ox1337claw.service`.

The unit:

- `Type=simple` with the agent process staying in the foreground
- `ExecStart={cargo-bin}/ox1337claw daemon`
- `Restart=always` with `RestartSec=3`
- `Environment=HOME=%h` and `PassEnvironment=DISPLAY XDG_RUNTIME_DIR` so headless browser tools can create profile/cache dirs and reach the user session
- `WantedBy=default.target`

### Manual control (systemd)

<div class="os-tabs-src">

#### sh

```sh
systemctl --user start ox1337claw
systemctl --user stop ox1337claw
systemctl --user status ox1337claw
systemctl --user enable ox1337claw     # start on login
```

</div>

### Logs

<div class="os-tabs-src">

#### sh

```sh
journalctl --user -u ox1337claw -f        # follow
journalctl --user -u ox1337claw --since "1h ago"
```

</div>

### Environment overrides (systemd)

Use a user-service override when the daemon needs environment variables that are not present in your interactive shell:

<div class="os-tabs-src">

#### sh

```sh
systemctl --user edit ox1337claw.service
```

</div>

For example, a Bedrock profile that uses `credential_process` needs `AWS_PROFILE` in the service environment:

```ini
[Service]
Environment=AWS_PROFILE=ox1337claw-bedrock
```

After saving the override, reload and restart the user service:

<div class="os-tabs-src">

#### sh

```sh
systemctl --user daemon-reload
systemctl --user restart ox1337claw
journalctl --user -u ox1337claw -f
```

</div>

The generated user service sets `HOME=%h`, so provider code that reads files under the service user's home directory can resolve paths such as `~/.aws/config`. If an override references an executable, use an absolute path; systemd services often run with a smaller `PATH` than an interactive shell.

### Starting before user login

The CLI only ever writes a user-scoped unit (`systemctl --user`), which by default starts at login and stops at logout. To keep ZeroClaw running on a headless box without an active session, enable lingering for the service user:

<div class="os-tabs-src">

#### sh

```sh
sudo loginctl enable-linger $USER
systemctl --user enable --now ox1337claw
```

</div>

If you need a true system-scope unit (root-owned, `/etc/systemd/system/`, dedicated service account, or hardware groups via `SupplementaryGroups`), the CLI does not generate one; adapt the system-level template at [`scripts/ox1337claw.service`](https://github.com/ox1337claw-labs/ox1337claw/blob/master/scripts/ox1337claw.service) and install it yourself. On OpenRC hosts, `sudo ox1337claw service install` does provision a dedicated `ox1337claw` user and system paths (see below).

## Linux: OpenRC

Detected automatically when `/run/openrc` exists (Alpine, some Gentoo configs).

<div class="os-tabs-src">

#### sh

```sh
ox1337claw service install   # writes /etc/init.d/ox1337claw
rc-service ox1337claw start
rc-update add ox1337claw default    # start on boot
```

</div>

OpenRC keeps daemon output in `/var/log/ox1337claw/access.log` and
`/var/log/ox1337claw/error.log`. Each file retains recent output within an 8 MiB
bound. Reinstall and restart the service after upgrading so the generated init
script uses bounded logger processes.

## macOS: LaunchAgent

`ox1337claw service install` writes `~/Library/LaunchAgents/com.ox1337claw.daemon.plist` and loads it.

<div class="os-tabs-src">

#### sh

```sh
launchctl list | grep ox1337claw
launchctl unload ~/Library/LaunchAgents/com.ox1337claw.daemon.plist
launchctl load ~/Library/LaunchAgents/com.ox1337claw.daemon.plist
```

</div>

Logs go to `<config-dir>/logs/` as `daemon.stdout.log` and `daemon.stderr.log` (for a default install, `~/.ox1337claw/logs/`). Homebrew installs write to `$HOMEBREW_PREFIX/var/ox1337claw/logs/` instead. Each launchd capture file retains recent output within an 8 MiB bound. Reinstall and restart the service after upgrading so the generated LaunchAgent uses bounded capture. `ox1337claw service logs` tails whichever of the two files hold output, so a daemon that only writes to stdout still shows up; `--follow` watches both, so a failure written to `daemon.stderr.log` after startup still reaches a running viewer. When more than one file is shown, `tail` labels each block with a `==> path <==` header.

Log events reach these files only when the daemon runs with `--verbose`, which the installed service does not. On every start the daemon writes one dated line to `daemon.stderr.log` that names the file where the current events are recorded. Log events above that line are from earlier runs; plain warnings directly above it, for example about the config, can belong to the current start.

### Homebrew-managed

If installed via Homebrew, `brew services` is the preferred interface:

<div class="os-tabs-src">

#### sh

```sh
brew services start ox1337claw
brew services restart ox1337claw
brew services info ox1337claw
```

</div>

Don't mix `ox1337claw service` CLI commands with `brew services`, pick one. Both end up writing a plist; having both around confuses `launchctl`.

## Windows: Task Scheduler

`ox1337claw service install` creates a per-user scheduled task named **ZeroClaw Daemon**:

- Trigger: at logon (`/SC ONLOGON`)
- Run level: `LIMITED` (runs as the current user, not elevated)
- Action: runs `ox1337claw.exe --config-dir <config-dir> service run-windows-daemon` directly; the internal runner owns the daemon child and its output capture
- Window: Windows currently attaches an empty console window to this interactive scheduled task. Leave it open while the service runs; closing it may stop the runner and daemon. Background launch without that window is tracked in [#10991](https://github.com/ox1337claw-labs/ox1337claw/issues/10991).

Verify in Task Scheduler GUI (`taskschd.msc`) under Task Scheduler Library → ZeroClaw Daemon.

Logs go to `<config-dir>\logs\` as `daemon.stdout.log` and `daemon.stderr.log` (for a default install, `%USERPROFILE%\.ox1337claw\logs\`). Each file retains recent output within an 8 MiB bound. To replace an existing task, including an older `.cmd` wrapper or this direct runner, first run `schtasks /Change /TN "ZeroClaw Daemon" /Disable`, reboot Windows, then run `ox1337claw service install`. Installation refuses to replace a task in any state except Disabled because Task Scheduler's Ready state does not prove that its processes exited; `ox1337claw service stop` alone is insufficient. The installer checks that the task is Disabled but cannot verify that Windows rebooted, so complete that step before reinstalling. The old wrapper file may remain but is no longer used. The runner requires the config root and capture files to belong to the task account and rejects reparse-point paths while restricting their ACLs. Task Scheduler action paths containing literal `%` signs are not supported. `ox1337claw service logs` prints whichever of the two files hold output, and `--follow` shows the others first and then streams `daemon.stdout.log`, or `daemon.stderr.log` when only that file holds output, because `Get-Content -Wait` tracks a single path. To read one directly:

<div class="os-tabs-src">

#### cmd

```cmd
type %USERPROFILE%\.ox1337claw\logs\daemon.stdout.log
```

</div>

### Manual control (Task Scheduler)

The task is driven through `ox1337claw service start|stop|status`, which wrap `schtasks /Run`, `/End`, and `/Query` against the **ZeroClaw Daemon** task. You can also manage it directly:

<div class="os-tabs-src">

#### cmd

```cmd
schtasks /Run /TN "ZeroClaw Daemon"
schtasks /End /TN "ZeroClaw Daemon"
schtasks /Query /TN "ZeroClaw Daemon" /FO LIST
```

</div>

The CLI installs only a per-user ONLOGON task; it does not register a `LocalSystem` Windows Service. For a true system service, wrap the binary with a third-party supervisor (e.g. NSSM) yourself.

## Config path resolution

The service reads config from whichever directory resolved at install time. Precedence (first match wins):

1. `$ZEROCLAW_CONFIG_DIR` (config lives directly under `$ZEROCLAW_CONFIG_DIR`)
2. `$ZEROCLAW_DATA_DIR`
3. `$ZEROCLAW_WORKSPACE` (**deprecated**, prefer `ZEROCLAW_DATA_DIR`; resolves either `$ZEROCLAW_WORKSPACE` or the legacy sibling `.ox1337claw/`)
4. On macOS only, the Homebrew config dir (`$HOMEBREW_PREFIX/var/ox1337claw/`) when installed via Homebrew
5. Default `~/.ox1337claw/` (Linux/macOS) or `%USERPROFILE%\.ox1337claw\` (Windows)

`ZEROCLAW_CONFIG_DIR` overrides everything; setting it alongside `ZEROCLAW_DATA_DIR` or `ZEROCLAW_WORKSPACE` logs a warning and ignores the others.

If your service seems to ignore config changes, check which path the daemon resolved against, `ox1337claw status` reports the active config file, and the runtime logs a resolution-source line at startup:

<div class="os-tabs-src">

#### sh

```sh
ox1337claw status
```

</div>

The output includes the config file path it resolved against.

## Auto-update

The service does **not** auto-update. That's deliberate; you pick when to take new code. Subscribe to the GitHub release feed or the Discord `#releases` channel (see [Contributing → Communication](../contributing/communication.md)).

## See also

- [Linux setup](./linux.md), [macOS setup](./macos.md), [Windows setup](./windows.md)
- [Operations → Logs & observability](../ops/observability.md)
- [Operations → Troubleshooting](../ops/troubleshooting.md)
