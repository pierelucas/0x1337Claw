# NixOS test for `services.ox1337claw.instances.<name>`.
#
# Run via the standard nixosTest entry point:
#
#   nix-build -E '
#     (import <nixpkgs/nixos/lib/testing-python.nix> { })
#       .makeTest (import ./nix/test.nix { })
#   '
#
# Or wire into a flake's `checks.${system}` block via
# `pkgs.testers.runNixOSTest`. Either entry point requires KVM on the
# builder.
#
# Asserts:
#   1. Two instances declared in `services.ox1337claw.instances` produce two
#      `ox1337claw-<name>.service` units that both reach `active` within 30 s.
#   2. Each instance has its own state directory under `/var/lib/ox1337claw-<name>`,
#      owned by its own per-instance system user.
#   3. The two per-instance UIDs are distinct (multi-instance isolation).
#   4. `${dataDir}/config.toml` exists, mode 0600, owned by the per-instance
#      user, and round-trips through a TOML parser to the input `settings`.
#   5. The unit's effective hardening profile mentions `ProtectSystem=strict`
#      (sanity check that the module's defaults actually applied).
#   6. The `$VAR` secrets path resolves end-to-end: a third instance with
#      `bot_token = "$BOT_TOKEN"` and an `environmentFile` containing
#      `BOT_TOKEN=secret-from-env-file` produces a `config.toml` whose
#      `bot_token` field is the literal `secret-from-env-file`, not the
#      placeholder.
#   7. A `dataDir` outside `/var/lib/<basename>` (e.g. `/srv/ox1337claw-srv`
#      or `/var/lib/ox1337claw/nested`) is created at the configured path
#      with the correct ownership, and the unit starts cleanly. Regression
#      guard for the previous `StateDirectory = baseNameOf dataDir` shape
#      that silently created the wrong directory.
#   8. A second instance may share another instance's user/group when it sets
#      `createUser = false`, matching the documented "bring your own user"
#      contract.
#   9. The dashboard bundle is wired through `gateway.web_dist_dir`: the
#      `test` instance (with `webUiPackage` set) renders a `web_dist_dir`
#      ending in `/share/ox1337claw-web` whose directory contains
#      `index.html`, while the `other` instance (no bundle) renders no
#      `gateway` section at all (API-only mode).
#   10. A raw `[gateway]` table in the `test` instance's `extraConfig` merges
#      with the bundle default into a single valid table (`gateway.port`
#      renders alongside `gateway.web_dist_dir`).
#
# A no-op stub binary stands in for the real `ox1337claw daemon` so the test
# does not depend on a working ZeroClaw build. The stub validates everything
# we need from the *module*: unit generation, file rendering, user creation,
# hardening defaults.
{
  pkgs ? import <nixpkgs> { },
}:

let
  # Stub `ox1337claw` binary: ignore arguments, sleep forever so systemd's
  # Type=simple treats the unit as active.
  zeroclawStub = pkgs.writeShellApplication {
    name = "ox1337claw";
    text = ''
      # Ignore the daemon argument; just stay alive.
      exec sleep infinity
    '';
  };

  # Wrap the script so `${cfg.package}/bin/ox1337claw` resolves to it, and so
  # `lib.getExe` (which reads `meta.mainProgram`) finds a single binary.
  stubPackage =
    pkgs.runCommand "ox1337claw-stub"
      {
        meta.mainProgram = "ox1337claw";
      }
      ''
        mkdir -p $out/bin
        cp ${zeroclawStub}/bin/ox1337claw $out/bin/ox1337claw
      '';

  # Minimal stand-in for `packages.ox1337claw-web`: the module only needs the
  # bundle layout (`share/ox1337claw-web/`) referenced via
  # `gateway.web_dist_dir`.
  stubWebPackage = pkgs.runCommand "ox1337claw-web-stub" { } ''
    mkdir -p $out/share/ox1337claw-web
    echo '<html></html>' > $out/share/ox1337claw-web/index.html
  '';

  moduleUnderTest = ./module.nix;

in
{
  name = "ox1337claw-module";

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ moduleUnderTest ];

      services.ox1337claw.instances.test = {
        package = stubPackage;
        webUiPackage = stubWebPackage;
        settings = {
          default_provider = "anthropic";
          default_model = "claude-sonnet-4-6";
          default_temperature = 0.4;
          channels.telegram = {
            enabled = true;
            bot_token = "fake-token-for-test";
            allowed_users = [ "12345" ];
          };
        };
        # Raw `[gateway]` table merges with the bundle's injected
        # `gateway.web_dist_dir` into a single valid table (no duplicate).
        extraConfig = ''
          [gateway]
          port = 42618
        '';
      };

      services.ox1337claw.instances.other = {
        package = stubPackage;
        settings = {
          default_provider = "anthropic";
          default_model = "claude-haiku-4-6";
        };
      };

      # Third instance exercises the `$VAR` secret path: `bot_token` is
      # the literal placeholder in `settings`; an `environmentFile`
      # provides `BOT_TOKEN=...`; the unit's ExecStartPre envsubst step
      # is expected to expand it on disk under `/var/lib/ox1337claw-secret/`.
      environment.etc."ox1337claw-secret-env".text = ''
        BOT_TOKEN=secret-from-env-file
      '';

      services.ox1337claw.instances.secret = {
        package = stubPackage;
        environmentFile = "/etc/ox1337claw-secret-env";
        settings = {
          default_provider = "anthropic";
          channels.telegram = {
            enabled = true;
            bot_token = "$BOT_TOKEN";
            allowed_users = [ "12345" ];
          };
        };
      };

      # Fourth instance exercises a non-`/var/lib/<basename>` `dataDir`.
      # Under the previous `StateDirectory = baseNameOf dataDir` shape
      # systemd would have created `/var/lib/srv-test` and the unit's
      # WorkingDirectory= would have pointed at the absent `/srv/ox1337claw-srv`.
      services.ox1337claw.instances.srv-test = {
        package = stubPackage;
        dataDir = "/srv/ox1337claw-srv";
        settings = {
          default_provider = "anthropic";
        };
      };

      # Fifth instance shares the `test` user/group but does not ask the
      # module to create them again. This is the documented shared-user
      # contract and should not trip the eval-time uniqueness assertion.
      services.ox1337claw.instances.shared-user = {
        package = stubPackage;
        user = "ox1337claw-test";
        group = "ox1337claw-test";
        createUser = false;
        dataDir = "/var/lib/ox1337claw-shared-user";
        settings = {
          default_provider = "anthropic";
        };
      };

      # `yq -p toml` (binary name from `pkgs.yq-go`) parses the rendered
      # TOML for the round-trip check.
      environment.systemPackages = [
        pkgs.yq-go
        pkgs.coreutils
      ];
    };

  testScript = ''
    machine.start()

    with subtest("both instances start within 30 s"):
        machine.wait_for_unit("ox1337claw-test.service", timeout=30)
        machine.wait_for_unit("ox1337claw-other.service", timeout=30)

    with subtest("each instance has its own dataDir owned by its own user"):
        machine.succeed("test -d /var/lib/ox1337claw-test")
        machine.succeed("test -d /var/lib/ox1337claw-other")
        owner_test = machine.succeed("stat -c '%U' /var/lib/ox1337claw-test").strip()
        owner_other = machine.succeed("stat -c '%U' /var/lib/ox1337claw-other").strip()
        assert owner_test == "ox1337claw-test", f"expected ox1337claw-test, got {owner_test}"
        assert owner_other == "ox1337claw-other", f"expected ox1337claw-other, got {owner_other}"

    with subtest("UIDs are distinct (multi-instance isolation)"):
        uid_test = machine.succeed("id -u ox1337claw-test").strip()
        uid_other = machine.succeed("id -u ox1337claw-other").strip()
        assert uid_test != uid_other, f"both instances share UID {uid_test}"

    with subtest("config.toml exists with mode 0600 and correct owner"):
        machine.succeed("test -f /var/lib/ox1337claw-test/config.toml")
        mode = machine.succeed("stat -c '%a' /var/lib/ox1337claw-test/config.toml").strip()
        owner = machine.succeed("stat -c '%U:%G' /var/lib/ox1337claw-test/config.toml").strip()
        assert mode == "600", f"expected 600, got {mode}"
        assert owner == "ox1337claw-test:ox1337claw-test", f"unexpected owner {owner}"

    with subtest("rendered TOML round-trips through a parser"):
        model = machine.succeed(
            "yq -p toml -o json '.default_model' /var/lib/ox1337claw-test/config.toml"
        ).strip().strip('"')
        assert model == "claude-sonnet-4-6", f"expected claude-sonnet-4-6, got {model}"

        other_model = machine.succeed(
            "yq -p toml -o json '.default_model' /var/lib/ox1337claw-other/config.toml"
        ).strip().strip('"')
        assert other_model == "claude-haiku-4-6", f"expected claude-haiku-4-6, got {other_model}"

    with subtest("hardening defaults applied (ProtectSystem=strict)"):
        out = machine.succeed(
            "systemctl show -p ProtectSystem ox1337claw-test.service"
        ).strip()
        assert out == "ProtectSystem=strict", (
            f"hardening defaults not applied: {out!r}"
        )

    with subtest("$VAR secret expansion: bot_token resolved from environmentFile"):
        machine.wait_for_unit("ox1337claw-secret.service", timeout=30)
        rendered = machine.succeed(
            "yq -p toml -o json '.channels.telegram.bot_token' "
            "/var/lib/ox1337claw-secret/config.toml"
        ).strip().strip('"')
        assert rendered == "secret-from-env-file", (
            f"envsubst did not resolve $BOT_TOKEN — config.toml has {rendered!r}"
        )
        # The build-time copy in /nix/store must still contain the literal
        # placeholder; otherwise the secret would be world-readable.
        nix_store_copy = machine.succeed(
            "systemctl show -p ExecStartPre ox1337claw-secret.service"
        )
        assert "/nix/store/" in nix_store_copy, (
            "ExecStartPre is not pointing at a /nix/store source"
        )

    with subtest("non-/var/lib dataDir: directory created at the configured path"):
        machine.wait_for_unit("ox1337claw-srv-test.service", timeout=30)
        machine.succeed("test -d /srv/ox1337claw-srv")
        owner_srv = machine.succeed("stat -c '%U:%G' /srv/ox1337claw-srv").strip()
        assert owner_srv == "ox1337claw-srv-test:ox1337claw-srv-test", (
            f"unexpected owner {owner_srv}"
        )
        # Regression guard: the old StateDirectory=baseNameOf shape would
        # have created /var/lib/ox1337claw-srv (matching the basename) instead
        # of the configured /srv/ox1337claw-srv path.
        machine.fail("test -d /var/lib/ox1337claw-srv")
        machine.succeed("test -f /srv/ox1337claw-srv/config.toml")

    with subtest("shared user is allowed when createUser=false"):
        machine.wait_for_unit("ox1337claw-shared-user.service", timeout=30)
        machine.succeed("test -d /var/lib/ox1337claw-shared-user")
        owner_shared = machine.succeed(
            "stat -c '%U:%G' /var/lib/ox1337claw-shared-user"
        ).strip()
        assert owner_shared == "ox1337claw-test:ox1337claw-test", (
            f"unexpected owner {owner_shared}"
        )
        machine.succeed("test -f /var/lib/ox1337claw-shared-user/config.toml")

    with subtest("web UI bundle wired via gateway.web_dist_dir"):
        dist = machine.succeed(
            "yq -p toml -o json '.gateway.web_dist_dir' "
            "/var/lib/ox1337claw-test/config.toml"
        ).strip().strip('"')
        assert dist.endswith("/share/ox1337claw-web"), (
            f"unexpected web_dist_dir {dist!r}"
        )
        machine.succeed(f"test -f {dist}/index.html")

    with subtest("API-only instance omits gateway.web_dist_dir"):
        gateway = machine.succeed(
            "yq -p toml -o json '.gateway' "
            "/var/lib/ox1337claw-other/config.toml"
        ).strip()
        assert gateway == "null", (
            f"expected no gateway section, got {gateway!r}"
        )

    with subtest("extraConfig gateway table merges with the bundle default"):
        port = machine.succeed(
            "yq -p toml -o json '.gateway.port' "
            "/var/lib/ox1337claw-test/config.toml"
        ).strip().strip('"')
        assert port == "42618", (
            f"extraConfig did not merge into [gateway], got {port!r}"
        )
  '';
}
