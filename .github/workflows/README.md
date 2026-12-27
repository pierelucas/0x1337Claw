# Automation for 0x1337Claw

The fork uses GitHub Actions for focused checks. Inspect the live settings
before diagnosing missing runs. Workflow files alone do not show which jobs
GitHub has enabled.

```bash
gh workflow list -R pierelucas/0x1337Claw --all --limit 100
gh run list -R pierelucas/0x1337Claw --limit 10
```

## Day-to-day checks

| Trigger | Workflow | Work |
| --- | --- | --- |
| Pull request to master | [PR Check](pr-check.yml) | `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy -D warnings` |
| Pull request to master | [rebrand-baseline](rebrand-baseline.yml) | Identity audit gate, fixture tests, dependency graph, docs gates |
| Pull request to master | [Branding smoke test](branding.yml) | Distribution export smoke test |
| Pull request to master | [Semgrep](ci-code-analysis.yml) | Static analysis + code scanning |
| Pull request to master | [PR title](pr-title.yml) | Conventional commit title validation |
| Pull request (web/ changes) | [npm Dependency Review](npm-deps-review.yml) | `npm audit` on production dependencies |
| Nightly on master | [Nightly Full Test](nightly-full.yml) | Full `cargo test --workspace` + `clippy --all-targets` |
| Specific paths or labels | Translation pin validation, platform tests, mutation reports | Path-filtered deep checks |
| Manual distribution run on master | Linux x86-64 build and checksum for review, with no public release | |

Inspect both the Semgrep job and its code scanning result. Check queued,
skipped and failed jobs separately. A green PR does not prove a full Rust,
desktop or container build — the nightly workflow covers the full test
suite. Use [local checks](../../AGENTS.md#validation) for the affected
surface. Dependency audits and SBOM jobs are separate.

## High-Throughput Mode

Local development follows the [High-Throughput Mode](../../AGENTS.md#high-throughput-mode-rust-workspace)
rules: `cargo check -p <crate>` during work, one `cargo check --workspace
--all-targets` per batch, tests at task end. The PR Check workflow mirrors
this: fast `cargo check` on every PR, full tests only in the nightly run.

## Upstream compatibility

The fork disables the Blacksmith-dependent Quality Gate ([ci.yml](ci.yml)),
Docker Image PR Check and Advisory Windows Tests, plus PR Path Labeler,
PR Risk Report and PR Size Labeler. The PR Check workflow provides lean
PR coverage instead of the monolithic Quality Gate.

Upstream Pages, crate publication, stable release, Discord and tweet workflows
are disabled on this fork. Additional publishing jobs use repository guards.
Do not enable publishing or configure upstream credentials for a local build.

These switches live in GitHub and do not transfer to a new fork. Keep the
upstream files needed by tests and generators. For example, runner checks
read [ci.yml](ci.yml), and packaging tests read
[release-stable-manual.yml](release-stable-manual.yml). The
[upstream CI reference](../../docs/book/src/maintainers/ci-and-actions.md)
describes the original project's complete pipeline.

After an upstream merge, inspect new workflow names, triggers, runner labels,
permissions, external destinations and secrets before enabling anything.
To restore a disabled workflow, review those requirements and use Actions in
the fork. Reverting a commit does not change repository settings.

## Deprecated workflows

These files exist as test fixtures or historical reference but should not be
enabled without reviewing their external service requirements:

| File | Status | Reason |
| --- | --- | --- |
| `ci.yml` | disabled | Monolithic Quality Gate (130KB); replaced by `pr-check.yml` + `nightly-full.yml`. Retained as test fixture. |
| `release-stable-manual.yml` | disabled | Upstream release process; retained as test fixture for `release_workflow.rs` and `desktop_release.rs`. |
| `discord-release.yml` | disabled | External service (Discord webhook); not configured. |
| `tweet-release.yml` | disabled | External service (X/Twitter); not configured. |
| `reddit-release.yml` | not configured | External service (Reddit); not configured. |
| `docs-deploy.yml` | disabled | GitHub Pages; not used by this fork. |
| `docker-image-pr.yml` | disabled | Docker build on PRs; replaced by manual rehearsal. |
| `docker-hub-mirror.yml` | not configured | Docker Hub credentials; not configured. |
| `docker-publish.yml` | not configured | Docker Hub publish; not configured. |
| `pub-crates.yml` | disabled | crates.io publishing; not configured. |
| `pr-path-labeler.yml` | disabled | PR labeling; not needed for solo project. |
| `pr-size-labeler.yml` | disabled | PR labeling; not needed for solo project. |
| `windows-tests.yml` | disabled | Advisory Windows tests; platform tests cover this. |
| `project-dashboard-plan.yml` | removed | Upstream project management; removed in workflow optimization. |
| `pr-risk-labeler.yml` | removed | PR risk labeling; removed in workflow optimization. |
