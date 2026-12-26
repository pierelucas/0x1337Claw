#!/usr/bin/env python3
"""Audit case-insensitive 'zeroclaw' matches in tracked files.

Every match must fall into exactly one category. Matches outside every
category are unexplained and fail the gate. Exceptions pin a narrow path
and literal with a reason, covering test, owner and expiry; stale
exceptions (expired, or no longer matching any file) also fail.

Categories:
  owned_identity    crate, binary, package and path names owned by this
                    fork and scheduled for rename in the ox1337claw pass
  migration_bridge  intentional legacy-compatibility shims with an expiry
  protocol          wire formats, serialized keys, ABI -- must stay stable
  third_party       vendored or external code not owned by this fork
  upstream_history  changelogs and docs describing the upstream project
  attribution       licenses, NOTICE, copyright and upstream credits
  generated         build output and auto-generated files

Usage: identity_audit_gate.py [repo-root] [--json OUTPUT]
Exit status: 0 = clean, 1 = unexplained matches or stale exceptions,
2 = usage or tool error (mirrors grep semantics).
"""

import json
import subprocess
import sys
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path

GATE = "scripts/ci/identity_audit_gate.py"
NEEDLE = "zeroclaw"

OWNED_IDENTITY = "owned_identity"
MIGRATION_BRIDGE = "migration_bridge"
PROTOCOL = "protocol"
THIRD_PARTY = "third_party"
UPSTREAM_HISTORY = "upstream_history"
ATTRIBUTION = "attribution"
GENERATED = "generated"

CATEGORIES = (
    OWNED_IDENTITY,
    MIGRATION_BRIDGE,
    PROTOCOL,
    THIRD_PARTY,
    UPSTREAM_HISTORY,
    ATTRIBUTION,
    GENERATED,
)


@dataclass(frozen=True)
class Exception:
    """A narrow, expiring allowance for a legacy literal."""

    path: str  # exact tracked path, or directory prefix with trailing /
    literal: str  # case-insensitive substring that must appear in the file
    reason: str
    test: str  # test that covers this exception
    owner: str
    expiry: str  # ISO date; the exception is stale after this day


@dataclass(frozen=True)
class Rule:
    """A path-prefix rule assigning a category."""

    category: str
    prefixes: tuple[str, ...]
    note: str


# First matching rule wins. Order matters: specific before general.
RULES = (
    Rule(ATTRIBUTION, ("LICENSE-", "NOTICE", "COPYING"), "license and notice files"),
    Rule(THIRD_PARTY, ("vendor/", "firmware/"), "vendored or external code"),
    Rule(GENERATED, ("target/", "web/node_modules/"), "build output"),
    Rule(
        UPSTREAM_HISTORY,
        (
            "CHANGELOG",
            "docs/",
            "rebranding-plan.md",
            "IMPLEMENTATION_PLAN.md",
            "BUILD_PLAN_",
            "ACTUAL-REBRAND-STATE.md",
        ),
        "changelogs, plans and docs describing the upstream project",
    ),
    Rule(
        OWNED_IDENTITY,
        (
            "crates/",
            "src/",
            "apps/",
            "tests/",
            "xtask/",
            "benches/",
            "tools/",
            "evals/",
            "fuzz/",
            "demo/",
            "web/",
            "wit/",
        ),
        "owned crate, binary and source paths scheduled for rename",
    ),
    Rule(
        OWNED_IDENTITY,
        (
            "Cargo.toml",
            "Cargo.lock",
            "build.rs",
            "rustfmt.toml",
            "clippy.toml",
            "deny.toml",
            "taplo.toml",
            "locales.toml",
            "release-plz.toml",
        ),
        "owned workspace manifests and tool configuration",
    ),
    Rule(
        OWNED_IDENTITY,
        (
            ".github/",
            ".cargo/",
            ".agents/",
            ".githooks/",
            "branding/",
            "customizations/",
            "scripts/",
            "dev/",
            "dist/",
            "deploy-k8s/",
            "nix/",
        ),
        "owned CI, branding, packaging and automation",
    ),
    Rule(
        OWNED_IDENTITY,
        (
            "Containerfile",
            "Dockerfile",
            "docker-compose",
            "install.sh",
            "setup.bat",
            "Makefile",
            "Justfile",
            "flake.nix",
            "flake.lock",
        ),
        "owned build and installation entry points",
    ),
    Rule(
        OWNED_IDENTITY,
        (
            "README.md",
            "CONTRIBUTING.md",
            "AGENTS.md",
            "SECURITY.md",
            "CODE_OF_CONDUCT.md",
            "TRANSLATIONS.md",
        ),
        "owned repository guidance",
    ),
    Rule(
        OWNED_IDENTITY,
        (
            ".actrc",
            ".env.example",
            ".envrc",
            ".editorconfig",
            ".gitattributes",
            ".gitignore",
            ".gitmodules",
            ".nvmrc",
            ".dockerignore",
            ".semgrepignore",
            ".markdownlint-cli2.yaml",
        ),
        "owned dotfiles",
    ),
)

# Narrow exceptions for literals that must remain for compatibility.
# Each entry needs a reason, a covering test, an owner and an expiry.
# Exceptions only apply to files that no Rule covers; files already
# categorized by a Rule do not need one.
EXCEPTIONS: tuple[Exception, ...] = ()


def covers(entry: str, rel: str) -> bool:
    """True when an exception entry covers the tracked path.

    Exact match, or directory-prefix match when the entry ends with '/'.
    """
    return rel == entry or (entry.endswith("/") and rel.startswith(entry))


def categorize(rel: str) -> str | None:
    """Return the category for a tracked path, or None if unexplained.

    Rule prefixes use plain startswith so that e.g. 'LICENSE-' matches
    'LICENSE-MIT' and 'CHANGELOG' matches 'CHANGELOG.md'.
    """
    for rule in RULES:
        if any(rel.startswith(prefix) for prefix in rule.prefixes):
            return rule.category
    return None


def find_matches(root: Path) -> dict[str, list[str]]:
    """Scan tracked files for the needle. Returns {relpath: [line, ...]}."""
    listed = subprocess.run(
        ["git", "-C", str(root), "ls-files", "-z"],
        check=True,
        capture_output=True,
    ).stdout.decode("utf-8", errors="replace")
    matches: dict[str, list[str]] = {}
    for rel in listed.split("\0"):
        if not rel:
            continue
        path = root / rel
        if not path.is_file():
            continue
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        lines = [line for line in text.splitlines() if NEEDLE in line.lower()]
        if lines:
            matches[rel] = lines
    return matches


def find_problems(
    root: Path,
    matches: dict[str, list[str]],
    exceptions: tuple[Exception, ...],
    today: date,
) -> tuple[list[str], dict[str, int]]:
    """Return (problems, category_counts)."""
    problems: list[str] = []
    counts: dict[str, int] = {category: 0 for category in CATEGORIES}
    counts["unexplained"] = 0

    exception_hit: set[int] = set()

    for rel, lines in sorted(matches.items()):
        category = categorize(rel)
        if category is None:
            # Check whether an exception covers this file.
            matched_exception = False
            for idx, exc in enumerate(exceptions):
                if covers(exc.path, rel) and exc.literal.lower() in "\n".join(lines).lower():
                    exception_hit.add(idx)
                    matched_exception = True
                    counts[MIGRATION_BRIDGE] += len(lines)
                    break
            if not matched_exception:
                counts["unexplained"] += len(lines)
                problems.append(
                    f"{rel}: {len(lines)} unexplained '{NEEDLE}' match(es). "
                    f"Add a Rule in {GATE} or a narrow Exception with reason, test, owner and expiry."
                )
        else:
            counts[category] += len(lines)

    # Stale exceptions: expired or no longer matching any file.
    for idx, exc in enumerate(exceptions):
        try:
            expiry = date.fromisoformat(exc.expiry)
        except ValueError:
            problems.append(f"{GATE}: exception for '{exc.path}' has invalid expiry '{exc.expiry}'.")
            continue
        if expiry < today:
            problems.append(
                f"{GATE}: exception for '{exc.path}' (literal '{exc.literal}') expired on {exc.expiry}. "
                "Remove the reference or renew with a new reason and test."
            )
        if idx not in exception_hit:
            problems.append(
                f"{GATE}: exception for '{exc.path}' (literal '{exc.literal}') no longer matches any file. Remove it."
            )

    return problems, counts


def main(argv: list[str] | None = None, exceptions: tuple[Exception, ...] = EXCEPTIONS) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    json_output = None
    if "--json" in args:
        idx = args.index("--json")
        json_output = args[idx + 1]
        del args[idx : idx + 2]
    root = Path(args[0] if args else ".").resolve()
    today = date.today()

    try:
        matches = find_matches(root)
    except subprocess.CalledProcessError as err:
        print(f"FATAL: git ls-files failed: {err}", file=sys.stderr)
        return 2

    problems, counts = find_problems(root, matches, exceptions, today)

    try:
        base_ref = subprocess.run(
            ["git", "-C", str(root), "rev-parse", "HEAD"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
    except subprocess.CalledProcessError:
        base_ref = "unknown"

    report = {
        "needle": NEEDLE,
        "base_ref": base_ref,
        "files_with_matches": len(matches),
        "total_matches": sum(len(lines) for lines in matches.values()),
        "categories": counts,
        "exceptions": [
            {
                "path": exc.path,
                "literal": exc.literal,
                "reason": exc.reason,
                "test": exc.test,
                "owner": exc.owner,
                "expiry": exc.expiry,
            }
            for exc in exceptions
        ],
        "problems": problems,
    }

    if json_output:
        Path(json_output).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

    for problem in problems:
        print(f"::error::{problem}")
    if problems:
        return 1

    summary = ", ".join(f"{k}={v}" for k, v in counts.items() if v)
    print(f"Identity audit passed ({len(matches)} files, {summary}).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
