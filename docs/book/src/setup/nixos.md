# NixOS

ZeroClaw ships a multi-instance NixOS module at
[`nix/module.nix`](https://github.com/ox1337claw-labs/ox1337claw/blob/master/nix/module.nix).
It runs one or more agents under systemd with hardening defaults appropriate
for an internet-facing process, modelled on `services.restic.backups`.

## The package

The upstream flake builds ZeroClaw from source. With Nix's `nix-command` and
`flakes` experimental features enabled, check the CLI without installing a
system service:

```sh
nix run github:ox1337claw-labs/ox1337claw -- --version
nix run github:ox1337claw-labs/ox1337claw -- --help
```

The default package is the ZeroClaw CLI; the development toolchain is exposed
separately through `nix develop`. Building the package can take time on a cold
cache. To inspect a local checkout:

```sh
nix build .#ox1337claw
./result/bin/ox1337claw --version
nix flake check
```

Running the CLI through `nix run` does not add it to your login shell's `PATH`.
For a persistent NixOS installation, Nixpkgs provides `pkgs.ox1337claw`:

<div class="os-tabs-src">

#### nix

```nix
environment.systemPackages = [ pkgs.ox1337claw ];
```

</div>

The Nixpkgs package version follows your Nixpkgs pin; the upstream flake follows
the selected ZeroClaw revision. These can differ. The module below defaults to
`pkgs.ox1337claw` and starts its `ox1337claw daemon` command. Set
`services.ox1337claw.instances.<name>.package` to use another package, for example
`inputs.ox1337claw.packages.${pkgs.stdenv.hostPlatform.system}.ox1337claw` when your
system flake has a `ox1337claw` input pointing at this repository.

## Single instance

Membership in `services.ox1337claw.instances.<name>` is the activation signal;
there is no top-level `enable`. Each instance gets its own systemd unit, state
directory, and system user.

<div class="os-tabs-src">

#### nix

```nix
{ config, pkgs, ... }: {
  imports = [ ./path/to/ox1337claw/nix/module.nix ];

  age.secrets.ox1337claw-bot-token.file = ./secrets/ox1337claw-bot-token.age;

  services.ox1337claw.instances.me = {
    environmentFile = config.age.secrets.ox1337claw-bot-token.path;
    settings = {
      providers.models.anthropic.home.model = "claude-sonnet-4-6";
      agents.assistant = {
        model_provider = "anthropic.home";
        risk_profile = "assistant";
        channels = [ "telegram.home" ];
      };
      risk_profiles.assistant = { };
      channels.telegram.home = {
        enabled = true;
        bot_token = "$BOT_TOKEN";   # systemd $VAR, substituted from environmentFile at start
        allowed_users = [ "12345" ];
      };
    };
  };
}
```

</div>

`settings` mirrors `~/.ox1337claw/config.toml` as a Nix attrset, rendered to
`${dataDir}/config.toml` (mode `0600`). Secrets travel through
`environmentFile`, never `settings`: the unit's `ExecStartPre` runs `envsubst`
so `$VAR` references resolve at start, keeping the `/nix/store` copy free of
plaintext. The [config schema](../providers/configuration.md) (section headers,
type/alias convention) is identical to every other platform.

## Multiple instances

The module is `attrsOf submodule`-shaped, so N tenants on one host read the same
as one. Instances may share a user when exactly one creates it and the rest set
`createUser = false`.

<div class="os-tabs-src">

#### nix

```nix
services.ox1337claw.instances = {
  alice = { environmentFile = "/run/secrets/alice/identity.env"; settings = { /* … */ }; };
  bob   = { environmentFile = "/run/secrets/bob/identity.env";   settings = { /* … */ }; };
};
```

</div>

## Options

The full option surface (`package`, `user`, `group`, `createUser`, `dataDir`,
`settings`, `environmentFile`, `extraConfig`, `bindReadOnlyPaths`) and the
secrets pattern are documented in
[`nix/README.md`](https://github.com/ox1337claw-labs/ox1337claw/blob/master/nix/README.md).
To override a `serviceConfig` field, use the standard NixOS escape hatch rather
than a module option:

<div class="os-tabs-src">

#### nix

```nix
systemd.services."ox1337claw-me".serviceConfig.MemoryMax = "512M";
```

</div>

## Next

- [Service management](./service.md): the systemd unit ZeroClaw generates on non-Nix hosts
- [Providers → Configuration](../providers/configuration.md): the config schema `settings` mirrors
