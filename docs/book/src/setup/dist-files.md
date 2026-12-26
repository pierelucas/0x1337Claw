# Platform-specific install files

ZeroClaw ships ready-to-use packaging and service files for several platforms under [`dist/`](https://github.com/ox1337claw-labs/ox1337claw/tree/master/dist). These are operator-facing: copy them to your host instead of hand-writing package or service definitions.

| Platform | Directory | Contents |
|---|---|---|
| Arch Linux | [`dist/aur/`](https://github.com/ox1337claw-labs/ox1337claw/tree/master/dist/aur) | `PKGBUILD` for the AUR package. |
| Windows | [`dist/scoop/`](https://github.com/ox1337claw-labs/ox1337claw/tree/master/dist/scoop) | `ox1337claw.json` Scoop manifest. |
| FreeBSD | [`dist/freebsd/`](https://github.com/ox1337claw-labs/ox1337claw/tree/master/dist/freebsd) | `rc.d` service scripts, a hardened variant, an end-to-end jail provisioner, and sample configs. See the [FreeBSD setup guide](./freebsd.md). |

Linux (systemd), macOS (launchd), and Windows (Task Scheduler) service units are generated for you by `ox1337claw service install`: see [Service management](./service.md). The files above cover the platforms that command does not target.
