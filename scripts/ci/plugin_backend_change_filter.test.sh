#!/usr/bin/env bash

set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
classifier="${script_dir}/plugin_backend_change_filter.sh"

expect() {
    local name="$1"
    local expected="$2"
    local actual
    shift 2

    actual="$(printf '%s\n' "$@" | bash "$classifier")"

    if [ "$actual" != "$expected" ]; then
        echo "FAIL: expected '$expected' for $name, got '$actual'" >&2
        exit 1
    fi
}

# Plugin-only changes must run the backend job.
expect "plugin crate source" "true" \
    "crates/ox1337claw-plugins/src/wasm_tool.rs"
expect "plugin crate tests" "true" \
    "crates/ox1337claw-plugins/tests/reference_plugin_e2e.rs"
expect "root quickstart plugin step" "true" \
    "src/quickstart_plugins/mod.rs"

# Runtime-only changes must run the backend job: it carries the
# feature-gated live-config regression that protects the Agent
# constructor's live_config forwarding.
expect "kernel agent constructor" "true" \
    "crates/ox1337claw-kernel/src/agent/agent.rs"
expect "kernel live-config regression" "true" \
    "crates/ox1337claw-kernel/src/agent/plugin_live_config.rs"
expect "kernel tools elsewhere" "true" \
    "crates/ox1337claw-kernel/src/tools/mod.rs"
expect "runtime elsewhere" "true" \
    "crates/ox1337claw-runtime/src/tools/mod.rs"

# Config-only changes must run the backend job: ox1337claw-config owns the
# operator-facing plugin config surface that ox1337claw-plugins compiles
# against, so this job can break with nothing under the plugin crate touched.
expect "config plugin entry schema" "true" \
    "crates/ox1337claw-config/src/schema.rs"
expect "config crate elsewhere" "true" \
    "crates/ox1337claw-config/src/lib.rs"
expect "mixed unrelated then config" "true" \
    "web/src/pages/AgentChat.tsx" \
    "crates/ox1337claw-config/src/schema.rs"

# The root-package channel e2e targets must run the backend job. They are the
# pieces of this job's coverage that live outside a crate directory, because
# they drive ox1337claw-runtime from the root `ox1337claw` package.
expect "root channel egress e2e" "true" \
    "tests/channel_egress_e2e.rs"
expect "root channel WebSocket lifecycle e2e" "true" \
    "tests/channel_websocket_e2e.rs"
expect "mixed unrelated then WebSocket lifecycle e2e" "true" \
    "web/src/pages/AgentChat.tsx" \
    "tests/channel_websocket_e2e.rs"
expect "channel WebSocket fixture" "true" \
    "crates/ox1337claw-plugins/tests/fixtures/channel-websocket-fixture/src/lib.rs"
expect "root channel activation e2e" "true" \
    "tests/plugin_channel_runtime_e2e.rs"
expect "mixed unrelated then activation e2e" "true" \
    "web/src/pages/AgentChat.tsx" \
    "tests/plugin_channel_runtime_e2e.rs"

# The plugin CLI component tests drive the real binary with plugin support, so
# only this job runs them; a change to them alone must still run it.
expect "plugin info CLI component test" "true" \
    "tests/component/plugin_info_cli.rs"
expect "plugin update CLI component test" "true" \
    "tests/component/plugin_update_cli.rs"
expect "unrelated component test" "false" \
    "tests/component/skills_bundle_cli.rs"

# The gateway's plugin webhook ingress must run the backend job: its handler,
# HTTP tests, and golden scenarios compile only under the gateway's
# `plugins-wasm` feature, which the default-feature Test job never enables.
expect "gateway plugin webhook handler" "true" \
    "crates/ox1337claw-gateway/src/plugin_webhook.rs"
expect "gateway plugin webhook tests" "true" \
    "crates/ox1337claw-gateway/src/plugin_webhook/tests.rs"
expect "gateway router" "true" "crates/ox1337claw-gateway/src/lib.rs"
expect "gateway manifest" "true" "crates/ox1337claw-gateway/Cargo.toml"
expect "gateway golden harness" "true" \
    "crates/ox1337claw-gateway/tests/golden_frames.rs"
expect "gateway golden fixture" "true" \
    "crates/ox1337claw-gateway/tests/golden/plugin_webhook_delivery.json"
expect "shared webhook types" "true" "crates/ox1337claw-api/src/webhook.rs"
expect "infra plugin webhook ingress" "true" \
    "crates/ox1337claw-infra/src/plugin_webhook.rs"
expect "infra plugin webhook ingress submodule" "true" \
    "crates/ox1337claw-infra/src/plugin_webhook/tests.rs"
expect "mixed unrelated then plugin webhook" "true" \
    "web/src/pages/AgentChat.tsx" \
    "crates/ox1337claw-gateway/src/plugin_webhook.rs"

expect "wit contracts" "true" "wit/v0/tool-plugin.wit"
expect "workspace manifest" "true" "Cargo.toml"
expect "workspace lockfile" "true" "Cargo.lock"
expect "ci workflow" "true" ".github/workflows/ci.yml"
expect "the filter itself" "true" \
    "scripts/ci/plugin_backend_change_filter.sh"
expect "the filter fixture" "true" \
    "scripts/ci/plugin_backend_change_filter.test.sh"

# The artifact smoke harness runs only in this job before a release.
expect "artifact smoke" "true" "scripts/ci/plugin_artifact_smoke.sh"
expect "artifact smoke contract tests" "true" \
    "scripts/ci/plugin_artifact_smoke.test.sh"
expect "scripted provider" "true" "scripts/ci/plugin_smoke_provider.py"
expect "scripted provider tests" "true" \
    "scripts/ci/plugin_smoke_provider_test.py"
expect "smoke package builder" "true" \
    "scripts/ci/build_plugin_smoke_packages.sh"
expect "mixed unrelated then artifact smoke" "true" \
    "web/src/pages/AgentChat.tsx" \
    "scripts/ci/plugin_artifact_smoke.sh"
expect "mixed unrelated then kernel" "true" \
    "docs/book/src/plugins/typed-config.md" \
    "crates/ox1337claw-kernel/src/agent/agent.rs"

expect "plugin TLS credential handler" "true" "crates/ox1337claw-gateway/src/api_config.rs"
expect "plugin TLS credential authorization test" "true" "crates/ox1337claw-gateway/src/principal_gate.rs"

# Unrelated changes must keep the job skipped.
expect "docs-only changes" "false" \
    "docs/book/src/contributing/testing.md"
expect "web-only changes" "false" "web/src/pages/AgentChat.tsx"
expect "unrelated crate changes" "false" \
    "crates/ox1337claw-providers/src/openai.rs"
expect "other workflow changes" "false" \
    ".github/workflows/release.yml"
expect "other ci scripts" "false" "scripts/ci/check_binary_size.sh"
# The activation and channel e2e targets are matched by exact path, not by a
# `tests/*` wildcard, so unrelated root tests must stay outside this job.
expect "other root tests" "false" "tests/test_live.rs"
# Only the plugin webhook paths of the gateway, api, and infra crates are
# listed; the rest of those crates stays with the default-feature Test job.
expect "other gateway source" "false" "crates/ox1337claw-gateway/src/ws.rs"
expect "other gateway test" "false" "crates/ox1337claw-gateway/tests/nodes_mdns.rs"
expect "other api source" "false" "crates/ox1337claw-api/src/lib.rs"
expect "other infra source" "false" "crates/ox1337claw-infra/src/session_queue.rs"
expect "empty input" "false"

expect "shared base helper" "true" "scripts/ci/ensure_ci_base.sh"
expect "shared base regression" "true" "scripts/ci/ensure_ci_base.test.sh"

echo "plugin backend change filter tests: pass"
