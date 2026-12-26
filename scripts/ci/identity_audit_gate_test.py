#!/usr/bin/env python3
"""Test the identity audit gate against a throwaway repository."""

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from datetime import date, timedelta
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "gate", Path(__file__).with_name("identity_audit_gate.py")
)
gate = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(gate)

TODAY = date.today()
FUTURE = (TODAY + timedelta(days=365)).isoformat()
PAST = (TODAY - timedelta(days=1)).isoformat()


def make_repo(root: Path, files: dict[str, str]) -> None:
    for rel, content in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    subprocess.run(["git", "-C", str(root), "add", "-A"], check=True)


def make_exception(path: str, literal: str, expiry: str = FUTURE) -> gate.Exception:
    return gate.Exception(
        path=path,
        literal=literal,
        reason="test exception",
        test="this test file",
        owner="test",
        expiry=expiry,
    )


class IdentityAuditGateTests(unittest.TestCase):
    def run_gate(
        self,
        files: dict[str, str],
        exceptions: tuple[gate.Exception, ...] = (),
    ) -> tuple[list[str], dict[str, int]]:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            make_repo(root, files)
            matches = gate.find_matches(root)
            return gate.find_problems(root, matches, exceptions, TODAY)

    # ── categorization ──

    def test_owned_identity_crate_path_is_categorized(self):
        problems, counts = self.run_gate(
            {"crates/zeroclaw-config/src/lib.rs": "use zeroclaw_config::Config;\n"}
        )
        self.assertEqual(problems, [])
        self.assertEqual(counts[gate.OWNED_IDENTITY], 1)

    def test_attribution_license_is_categorized(self):
        problems, counts = self.run_gate(
            {"LICENSE-MIT": "Copyright (c) zeroclaw contributors\n"}
        )
        self.assertEqual(problems, [])
        self.assertEqual(counts[gate.ATTRIBUTION], 1)

    def test_third_party_vendor_is_categorized(self):
        problems, counts = self.run_gate(
            {"vendor/foo/src/lib.rs": "// zeroclaw vendored copy\n"}
        )
        self.assertEqual(problems, [])
        self.assertEqual(counts[gate.THIRD_PARTY], 1)

    def test_upstream_history_changelog_is_categorized(self):
        problems, counts = self.run_gate(
            {"CHANGELOG.md": "# zeroclaw 0.9.0\n"}
        )
        self.assertEqual(problems, [])
        self.assertEqual(counts[gate.UPSTREAM_HISTORY], 1)

    def test_generated_target_is_categorized(self):
        problems, counts = self.run_gate(
            {"target/debug/build.rs": "// zeroclaw output\n"}
        )
        self.assertEqual(problems, [])
        self.assertEqual(counts[gate.GENERATED], 1)

    # ── unexplained matches fail ──

    def test_unexplained_root_file_fails(self):
        problems, counts = self.run_gate(
            {"random-note.txt": "zeroclaw is great\n"}
        )
        self.assertEqual(len(problems), 1)
        self.assertIn("unexplained", problems[0])
        self.assertEqual(counts["unexplained"], 1)

    def test_forbidden_identifier_in_new_installer_fails(self):
        # The gate scenario from the plan: a new installer referencing the
        # old binary name in a path no rule covers.
        problems, _ = self.run_gate(
            {"new-tool.sh": "#!/bin/sh\nexec zeroclaw --daemon\n"}
        )
        self.assertEqual(len(problems), 1)
        self.assertIn("new-tool.sh", problems[0])

    def test_case_insensitive_match_is_caught(self):
        problems, _ = self.run_gate(
            {"random-note.txt": "ZeroClaw and ZEROCLAW and zeroclaw\n"}
        )
        self.assertEqual(len(problems), 1)

    # ── exceptions ──

    def test_exception_covers_otherwise_unexplained_match(self):
        exc = make_exception("random-note.txt", "zeroclaw")
        problems, counts = self.run_gate(
            {"random-note.txt": "zeroclaw legacy ref\n"},
            exceptions=(exc,),
        )
        self.assertEqual(problems, [])
        self.assertEqual(counts[gate.MIGRATION_BRIDGE], 1)

    def test_expired_exception_fails(self):
        exc = make_exception("random-note.txt", "zeroclaw", expiry=PAST)
        problems, _ = self.run_gate(
            {"random-note.txt": "zeroclaw legacy ref\n"},
            exceptions=(exc,),
        )
        self.assertTrue(any("expired" in p for p in problems), problems)

    def test_stale_exception_no_longer_matching_fails(self):
        exc = make_exception("random-note.txt", "zeroclaw")
        # File exists but no longer contains the literal.
        problems, _ = self.run_gate(
            {"random-note.txt": "all clean now\n"},
            exceptions=(exc,),
        )
        self.assertTrue(any("no longer matches" in p for p in problems), problems)

    def test_exception_with_wrong_literal_does_not_cover(self):
        exc = make_exception("random-note.txt", "other-literal")
        problems, _ = self.run_gate(
            {"random-note.txt": "zeroclaw legacy ref\n"},
            exceptions=(exc,),
        )
        self.assertTrue(any("unexplained" in p for p in problems), problems)

    def test_allowed_upstream_url_in_documented_path_passes(self):
        # The gate scenario from the plan: an upstream URL in a docs path
        # is categorized as upstream_history and passes.
        problems, counts = self.run_gate(
            {"docs/book/src/contributing/architecture-map.md": (
                "See https://github.com/zeroclaw-labs/zeroclaw for upstream.\n"
            )}
        )
        self.assertEqual(problems, [])
        self.assertEqual(counts[gate.UPSTREAM_HISTORY], 1)

    # ── directory prefix exceptions ──

    def test_directory_prefix_exception_covers_nested_file(self):
        exc = make_exception("legacy/", "zeroclaw")
        problems, _ = self.run_gate(
            {"legacy/compat/old.rs": "// zeroclaw compat shim\n"},
            exceptions=(exc,),
        )
        self.assertEqual(problems, [])

    # ── CLI exit codes ──

    def run_cli(self, *args: str) -> subprocess.CompletedProcess:
        code = (
            "import importlib.util, sys; "
            f"spec = importlib.util.spec_from_file_location('gate', {SPEC.origin!r}); "
            "gate = importlib.util.module_from_spec(spec); spec.loader.exec_module(gate); "
            f"sys.exit(gate.main({list(args)!r}, exceptions=()))"
        )
        return subprocess.run(
            [sys.executable, "-c", code],
            capture_output=True,
            text=True,
        )

    def test_cli_exits_1_on_unexplained(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            make_repo(root, {"random-note.txt": "zeroclaw\n"})
            result = self.run_cli(str(root))
        self.assertEqual(result.returncode, 1)
        self.assertIn("::error::", result.stdout)

    def test_cli_exits_0_when_clean(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            make_repo(root, {"crates/zeroclaw-api/src/lib.rs": "// zeroclaw_api\n"})
            result = self.run_cli(str(root))
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_cli_json_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            out = root / "report.json"
            make_repo(root, {"crates/zeroclaw-api/src/lib.rs": "// zeroclaw_api\n"})
            result = self.run_cli(str(root), "--json", str(out))
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            report = json.loads(out.read_text(encoding="utf-8"))
            self.assertEqual(report["needle"], "zeroclaw")
            self.assertIn("categories", report)
            self.assertIn("owned_identity", report["categories"])


if __name__ == "__main__":
    unittest.main()
