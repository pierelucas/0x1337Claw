#!/usr/bin/env python3
"""Deterministic Cargo graph rename: zeroclaw* -> ox1337claw* / 0x1337claw.

Step 09 of ACTUAL-REBRAND-STATE.md. Optimized for speed: generates a sed
script for bulk text replacement and uses git mv for directory renames.

Usage:
  rename_workspace.py --preview          # show mapping + affected file count
  rename_workspace.py --apply            # execute the rename
  rename_workspace.py --verify           # re-run preview; must propose zero changes
  rename_workspace.py --sed-script FILE  # emit the sed script for inspection

Mapping (owned workspace packages only):
  package zeroclaw           -> ox1337claw
  package zeroclaw-<suffix>  -> ox1337claw-<suffix>
  lib/import zeroclaw        -> ox1337claw
  lib/import zeroclaw_<s>    -> ox1337claw_<s>
  binary zeroclaw            -> 0x1337claw
  binary zeroclaw-acp-bridge -> 0x1337claw-acp-bridge
  dir crates/zeroclaw-<s>/   -> crates/ox1337claw-<s>/
  CARGO_BIN_EXE_zeroclaw     -> CARGO_BIN_EXE_0x1337claw

Not renamed (separate product surfaces, step 11): zerocode, zerorelay,
fill-translations, mcp-echo-fixture, runtime-composition-consumer, xtask.
Not renamed (stable boundaries): WIT identifiers, TLS identifiers, wire
formats, serialized keys, license files, vendor/.
"""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent

KEEP_PACKAGES = {
    "zerocode", "zerorelay", "fill-translations", "mcp-echo-fixture",
    "runtime-composition-consumer", "xtask",
}

SKIP_CONTENT_PATHS = ("vendor/", "target/", "LICENSE-", "NOTICE", "wit/", "scripts/ci/rename_workspace.py", "scripts/ci/identity_audit_gate.py", "scripts/ci/identity_audit_gate_test.py", "scripts/ci/rebrand_baseline.json")

CONTENT_EXTENSIONS = {
    ".rs", ".toml", ".lock", ".md", ".yml", ".yaml", ".sh", ".py",
    ".ts", ".tsx", ".json", ".nix", ".ftl", ".c", ".h", ".cpp", ".tsv", ".example", ".ps1", ".bat", ".service", ".rc",
}
CONTENT_FILENAMES = {
    "Cargo.lock", "Cargo.toml", "Dockerfile", "Containerfile", "Makefile",
    "Justfile", "install.sh", "setup.bat", "flake.nix",
}


def run(cmd: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)


def fail(msg: str) -> None:
    print(f"ERROR: {msg}", file=sys.stderr)
    sys.exit(2)


def check_clean() -> None:
    r = run(["git", "status", "--porcelain"])
    if r.stdout.strip():
        fail("uncommitted changes present; commit or stash before renaming")


def load_metadata() -> dict:
    r = run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"])
    if r.returncode != 0:
        fail(f"cargo metadata failed: {r.stderr}")
    return json.loads(r.stdout)


def build_mapping(metadata: dict) -> dict[str, str]:
    mapping: dict[str, str] = {}
    for pkg in metadata["packages"]:
        name = pkg["name"]
        if name in KEEP_PACKAGES:
            continue
        if name == "zeroclaw":
            mapping[name] = "ox1337claw"
        elif name.startswith("zeroclaw-"):
            mapping[name] = "ox1337claw-" + name[len("zeroclaw-"):]
    return mapping


def build_binary_mapping(metadata: dict) -> dict[str, str]:
    mapping: dict[str, str] = {}
    for pkg in metadata["packages"]:
        if pkg["name"] in KEEP_PACKAGES:
            continue
        for target in pkg["targets"]:
            if "bin" not in target["kind"]:
                continue
            name = target["name"]
            if name == "zeroclaw":
                mapping[name] = "0x1337claw"
            elif name == "zeroclaw-acp-bridge":
                mapping[name] = "0x1337claw-acp-bridge"
            elif name.startswith("zeroclaw-"):
                mapping[name] = "ox1337claw-" + name[len("zeroclaw-"):]
    return mapping


def check_collisions(mapping: dict[str, str], binary_mapping: dict[str, str]) -> None:
    for label, m in (("package", mapping), ("binary", binary_mapping)):
        seen: dict[str, str] = {}
        for old, new in m.items():
            if new in seen:
                fail(f"duplicate {label} destination '{new}' from '{seen[new]}' and '{old}'")
            seen[new] = old
    lower_seen: dict[str, str] = {}
    for old, new in {**mapping, **binary_mapping}.items():
        low = new.lower()
        if low in lower_seen and lower_seen[low] != old:
            fail(f"case-insensitive collision: '{lower_seen[low]}' vs '{old}' both -> '{new}'")
        lower_seen[low] = old


def dir_renames(metadata: dict) -> list[tuple[str, str]]:
    """Only top-level crates/zeroclaw-* directories. Nested fixtures move
    with their parent."""
    renames: list[tuple[str, str]] = []
    seen: set[str] = set()
    for pkg in metadata["packages"]:
        name = pkg["name"]
        if name in KEEP_PACKAGES or not name.startswith("zeroclaw-"):
            continue
        manifest = Path(pkg["manifest_path"])
        try:
            rel = manifest.parent.relative_to(ROOT)
        except ValueError:
            continue
        parts = rel.parts
        if len(parts) == 2 and parts[0] == "crates" and parts[1].startswith("zeroclaw-"):
            old_dir = f"crates/{parts[1]}"
            if old_dir in seen:
                continue
            seen.add(old_dir)
            renames.append((old_dir, f"crates/ox1337claw-{parts[1][len('zeroclaw-'):]}"))
    return sorted(renames)


def should_transform_content(rel: str) -> bool:
    if any(rel.startswith(p) for p in SKIP_CONTENT_PATHS):
        return False
    path = Path(rel)
    if path.name in CONTENT_FILENAMES:
        return True
    # Dockerfile.* variants (Dockerfile.debian, Dockerfile.alpine, ...)
    if path.name.startswith("Dockerfile."):
        return True
    return path.suffix in CONTENT_EXTENSIONS


def build_sed_script(pkg_map: dict[str, str], bin_map: dict[str, str]) -> list[str]:
    """Generate sed expressions. Order matters: longest/most-specific first."""
    expressions: list[str] = []

    # 1. CARGO_BIN_EXE_zeroclaw -> CARGO_BIN_EXE_0x1337claw (most specific)
    expressions.append("s/CARGO_BIN_EXE_zeroclaw/CARGO_BIN_EXE_0x1337claw/g")

    # 2. Crate imports with underscores: zeroclaw_foo -> ox1337claw_foo
    #    Longest first to avoid partial matches.
    import_pairs = []
    for old, new in pkg_map.items():
        old_imp = old.replace("-", "_")
        new_imp = new.replace("-", "_")
        if old_imp != old:
            import_pairs.append((old_imp, new_imp))
    for old_imp, new_imp in sorted(import_pairs, key=lambda x: len(x[0]), reverse=True):
        expressions.append(f"s/\\b{re.escape(old_imp)}\\b/{new_imp}/g")

    # 3. Hyphenated package names: zeroclaw-foo -> ox1337claw-foo
    hyphen_pairs = [(old, new) for old, new in pkg_map.items() if old != "zeroclaw"]
    for old, new in sorted(hyphen_pairs, key=lambda x: len(x[0]), reverse=True):
        expressions.append(f"s/\\b{re.escape(old)}\\b/{new}/g")

    # 4. acp-bridge binary (before bare zeroclaw)
    expressions.append("s/zeroclaw-acp-bridge/0x1337claw-acp-bridge/g")

    # 5. Bare word zeroclaw -> ox1337claw (crate/lib references)
    expressions.append("s/\\bzeroclaw\\b/ox1337claw/g")

    # 6. Quoted binary name: \"zeroclaw\" -> \"0x1337claw\"
    expressions.append('s/"zeroclaw"/"0x1337claw"/g')

    # 7. default-run
    expressions.append('s/default-run = "zeroclaw"/default-run = "0x1337claw"/g')

    return expressions


def find_candidate_files() -> list[str]:
    """Files containing 'zeroclaw' (case-insensitive) via git grep."""
    r = run(["git", "grep", "-l", "-i", "zeroclaw", "--"])
    if r.returncode not in (0, 1):
        fail(f"git grep failed: {r.stderr}")
    return [f for f in r.stdout.strip().split("\n") if f and should_transform_content(f)]


def preview(metadata: dict) -> None:
    pkg_map = build_mapping(metadata)
    bin_map = build_binary_mapping(metadata)
    check_collisions(pkg_map, bin_map)
    dirs = dir_renames(metadata)
    candidates = find_candidate_files()

    print("=== Package mapping ===")
    for old, new in sorted(pkg_map.items()):
        print(f"  {old} -> {new}")
    print("\n=== Binary mapping ===")
    for old, new in sorted(bin_map.items()):
        print(f"  {old} -> {new}")
    print("\n=== Directory renames ===")
    for old, new in dirs:
        print(f"  {old}/ -> {new}/")
    print(f"\n=== {len(candidates)} candidate files for content transform ===")
    for rel in candidates[:30]:
        print(f"  {rel}")
    if len(candidates) > 30:
        print(f"  ... and {len(candidates) - 30} more")

    sed_exprs = build_sed_script(pkg_map, bin_map)
    print(f"\n=== {len(sed_exprs)} sed expressions ===")
    for expr in sed_exprs[:10]:
        print(f"  {expr}")
    if len(sed_exprs) > 10:
        print(f"  ... and {len(sed_exprs) - 10} more")


def emit_sed_script(metadata: dict, output: Path) -> None:
    pkg_map = build_mapping(metadata)
    bin_map = build_binary_mapping(metadata)
    expressions = build_sed_script(pkg_map, bin_map)
    output.write_text("\n".join(f"-e '{e}'" for e in expressions) + "\n", encoding="utf-8")
    print(f"Wrote {len(expressions)} sed expressions to {output}")


def apply(metadata: dict) -> None:
    check_clean()
    pkg_map = build_mapping(metadata)
    bin_map = build_binary_mapping(metadata)
    check_collisions(pkg_map, bin_map)
    dirs = dir_renames(metadata)

    # 1. Directory renames via git mv.
    for old, new in dirs:
        print(f"git mv {old} {new}")
        r = run(["git", "mv", old, new])
        if r.returncode != 0:
            fail(f"git mv {old} {new} failed: {r.stderr}")

    # 2. Bulk content transform via sed (much faster than Python per-file).
    candidates = find_candidate_files()
    expressions = build_sed_script(pkg_map, bin_map)

    print(f"Applying {len(expressions)} sed expressions to {len(candidates)} files...")
    sed_exprs: list[str] = []
    for expr in expressions:
        sed_exprs.extend(["-e", expr])
    batch_size = 200
    total_batches = (len(candidates) + batch_size - 1) // batch_size
    for i in range(0, len(candidates), batch_size):
        batch = candidates[i:i + batch_size]
        sed_args = ["sed", "-i"] + sed_exprs + batch
        r = subprocess.run(sed_args, cwd=ROOT, capture_output=True, text=True)
        if r.returncode != 0:
            print(f"WARNING: sed batch {i//batch_size} had errors: {r.stderr[:300]}")
        print(f"  batch {i//batch_size + 1}/{total_batches} done")

    print(f"\nDone: {len(dirs)} directories renamed, {len(candidates)} files transformed.")
    print("Next: cargo check --workspace --all-targets to find remaining issues.")


def verify(metadata: dict) -> None:
    pkg_map = build_mapping(metadata)
    bin_map = build_binary_mapping(metadata)
    remaining = [
        p["name"] for p in metadata["packages"]
        if p["name"].startswith("zeroclaw") and p["name"] not in KEEP_PACKAGES
    ]
    if remaining:
        fail(f"packages still named zeroclaw*: {remaining}")
    dirs = dir_renames(metadata)
    if dirs:
        fail(f"directories still named crates/zeroclaw-*: {dirs}")
    candidates = find_candidate_files()
    if candidates:
        print(f"WARNING: {len(candidates)} files still contain 'zeroclaw':")
        for rel in candidates[:30]:
            print(f"  {rel}")
        sys.exit(1)
    print("Verify passed: zero remaining zeroclaw references in transformable files.")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--preview", action="store_true")
    mode.add_argument("--apply", action="store_true")
    mode.add_argument("--verify", action="store_true")
    mode.add_argument("--sed-script", type=Path)
    args = parser.parse_args()

    metadata = load_metadata()
    if args.preview:
        preview(metadata)
    elif args.apply:
        apply(metadata)
    elif args.verify:
        verify(metadata)
    elif args.sed_script:
        emit_sed_script(metadata, args.sed_script)


if __name__ == "__main__":
    main()
