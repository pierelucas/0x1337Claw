#!/usr/bin/env python3
"""Deterministic Cargo graph rename: zeroclaw* -> ox1337claw* / 0x1337claw.

Step 09 of ACTUAL-REBRAND-STATE.md. Preview mode prints the mapping and the
files that would change; apply mode performs the rename. Refuses to run on a
dirty tree, on duplicate destinations, or on unexpected inputs.

Usage:
  rename_workspace.py --preview          # show mapping + affected files
  rename_workspace.py --apply            # execute the rename
  rename_workspace.py --verify           # re-run preview; must propose zero changes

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

# Packages that keep their name (not part of the zeroclaw* Cargo graph).
KEEP_PACKAGES = {
    "zerocode",
    "zerorelay",
    "fill-translations",
    "mcp-echo-fixture",
    "runtime-composition-consumer",
    "xtask",
}

# File extensions / names that get content transforms.
CONTENT_EXTENSIONS = {".rs", ".toml", ".lock", ".md", ".yml", ".yaml", ".sh", ".py", ".ts", ".tsx", ".json", ".nix", ".ftl"}
CONTENT_FILENAMES = {
    "Cargo.lock", "Cargo.toml", "Dockerfile", "Containerfile", "Makefile",
    "Justfile", "install.sh", "setup.bat", "flake.nix",
}

# Paths never touched by content transforms.
SKIP_CONTENT_PATHS = ("vendor/", "target/", "LICENSE-", "NOTICE", "wit/")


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
    """Package name -> new package name, for owned zeroclaw* packages."""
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
    """Binary target name -> new binary target name."""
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
    # Within each mapping, destinations must be unique.
    for label, m in (("package", mapping), ("binary", binary_mapping)):
        seen: dict[str, str] = {}
        for old, new in m.items():
            if new in seen:
                fail(f"duplicate {label} destination '{new}' from '{seen[new]}' and '{old}'")
            seen[new] = old
    # Case-insensitive collision check across both mappings. A package and
    # its same-named binary target mapping to the same destination is fine
    # (they are the same entity); different old names colliding is not.
    lower_seen: dict[str, str] = {}
    for old, new in {**mapping, **binary_mapping}.items():
        low = new.lower()
        if low in lower_seen and lower_seen[low] != old:
            fail(f"case-insensitive collision: '{lower_seen[low]}' vs '{old}' both -> '{new}'")
        lower_seen[low] = old


def dir_renames(metadata: dict) -> list[tuple[str, str]]:
    """Directory renames for crates/zeroclaw-* -> crates/ox1337claw-*."""
    renames: list[tuple[str, str]] = []
    for pkg in metadata["packages"]:
        name = pkg["name"]
        if name in KEEP_PACKAGES or not name.startswith("zeroclaw-"):
            continue
        manifest = Path(pkg["manifest_path"])
        try:
            rel = manifest.parent.relative_to(ROOT)
        except ValueError:
            continue
        rel_str = str(rel)
        if rel_str.startswith("crates/zeroclaw-"):
            new_rel = "crates/ox1337claw-" + rel_str[len("crates/zeroclaw-"):]
            renames.append((rel_str, new_rel))
    return sorted(renames)


def content_transform(text: str, pkg_map: dict[str, str], bin_map: dict[str, str]) -> str:
    """Apply identifier transforms to file content. Order matters."""
    # 1. CARGO_BIN_EXE_zeroclaw -> CARGO_BIN_EXE_0x1337claw (before generic)
    text = text.replace("CARGO_BIN_EXE_zeroclaw", "CARGO_BIN_EXE_0x1337claw")
    # 2. Crate imports: zeroclaw_foo -> ox1337claw_foo (longest first)
    for old in sorted(pkg_map, key=len, reverse=True):
        new = pkg_map[old]
        old_import = old.replace("-", "_")
        new_import = new.replace("-", "_")
        if old_import != old:
            text = re.sub(rf"\b{re.escape(old_import)}\b", new_import, text)
    # 3. Package names with hyphens: zeroclaw-foo -> ox1337claw-foo
    for old in sorted(pkg_map, key=len, reverse=True):
        new = pkg_map[old]
        if old == "zeroclaw":
            continue  # handled below
        text = re.sub(rf"\b{re.escape(old)}\b", new, text)
    # 4. Root package/lib: bare zeroclaw -> ox1337claw (word boundary)
    #    But NOT when part of a longer identifier already handled above.
    text = re.sub(r"\bzeroclaw\b", "ox1337claw", text)
    # 5. Binary name in strings/paths: "zeroclaw" as binary -> "0x1337claw"
    #    Handle default-run, bin names, and quoted binary references.
    text = text.replace('"zeroclaw"', '"0x1337claw"')
    text = text.replace("default-run = \"zeroclaw\"", "default-run = \"0x1337claw\"")
    # 6. acp-bridge binary
    text = text.replace("zeroclaw-acp-bridge", "0x1337claw-acp-bridge")
    return text


def should_transform_content(rel: str) -> bool:
    if any(rel.startswith(p) for p in SKIP_CONTENT_PATHS):
        return False
    path = Path(rel)
    if path.name in CONTENT_FILENAMES:
        return True
    return path.suffix in CONTENT_EXTENSIONS


def find_affected_files(pkg_map: dict[str, str], bin_map: dict[str, str]) -> list[str]:
    """Tracked files whose content would change. Uses git grep as a fast
    pre-filter, then applies the transform only to matching files."""
    # Fast pre-filter: every old identifier contains "zeroclaw".
    r = run(["git", "grep", "-l", "-i", "zeroclaw", "--"])
    if r.returncode not in (0, 1):
        fail(f"git grep failed: {r.stderr}")
    candidates = [f for f in r.stdout.strip().split("\n") if f]

    affected = []
    for rel in candidates:
        if not should_transform_content(rel):
            continue
        path = ROOT / rel
        if not path.is_file():
            continue
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        new_text = content_transform(text, pkg_map, bin_map)
        if new_text != text:
            affected.append(rel)
    return affected


def preview(metadata: dict) -> None:
    pkg_map = build_mapping(metadata)
    bin_map = build_binary_mapping(metadata)
    check_collisions(pkg_map, bin_map)
    dirs = dir_renames(metadata)

    print("=== Package mapping ===")
    for old, new in sorted(pkg_map.items()):
        print(f"  {old} -> {new}")
    print("\n=== Binary mapping ===")
    for old, new in sorted(bin_map.items()):
        print(f"  {old} -> {new}")
    print("\n=== Directory renames ===")
    for old, new in dirs:
        print(f"  {old}/ -> {new}/")

    affected = find_affected_files(pkg_map, bin_map)
    print(f"\n=== {len(affected)} files with content changes ===")
    for rel in affected[:50]:
        print(f"  {rel}")
    if len(affected) > 50:
        print(f"  ... and {len(affected) - 50} more")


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

    # 2. Content transforms.
    affected = find_affected_files(pkg_map, bin_map)
    for rel in affected:
        path = ROOT / rel
        text = path.read_text(encoding="utf-8", errors="replace")
        new_text = content_transform(text, pkg_map, bin_map)
        if new_text != text:
            path.write_text(new_text, encoding="utf-8")
            print(f"transformed {rel}")

    print(f"\nDone: {len(dirs)} directories renamed, {len(affected)} files transformed.")
    print("Next: cargo metadata to refresh Cargo.lock, then cargo check.")


def verify(metadata: dict) -> None:
    """Re-run preview against the transformed tree; must propose zero changes."""
    pkg_map = build_mapping(metadata)
    bin_map = build_binary_mapping(metadata)
    # After rename, no zeroclaw* packages should exist (except KEEP_PACKAGES).
    remaining = [
        p["name"] for p in metadata["packages"]
        if p["name"].startswith("zeroclaw") and p["name"] not in KEEP_PACKAGES
    ]
    if remaining:
        fail(f"packages still named zeroclaw*: {remaining}")
    dirs = dir_renames(metadata)
    if dirs:
        fail(f"directories still named crates/zeroclaw-*: {dirs}")
    affected = find_affected_files(pkg_map, bin_map)
    if affected:
        print(f"WARNING: {len(affected)} files still contain old identifiers:")
        for rel in affected[:30]:
            print(f"  {rel}")
        sys.exit(1)
    print("Verify passed: zero proposed changes.")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--preview", action="store_true")
    mode.add_argument("--apply", action="store_true")
    mode.add_argument("--verify", action="store_true")
    args = parser.parse_args()

    metadata = load_metadata()
    if args.preview:
        preview(metadata)
    elif args.apply:
        apply(metadata)
    elif args.verify:
        verify(metadata)


if __name__ == "__main__":
    main()
