#!/usr/bin/env python3
"""PROBE_TREE_V16_SHA256 (prereg r2 §5.4/§9; detached-manifest treatment).

Hashes the v16.1 probe paths under `engine/` and
`openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/`, excluding the
detached manifest/FREEZE files and every stage results tree:

    sha256( concat( sorted(relative_path + "\\0" + sha256(file) + "\\n") ) )

Modes:
  --commit <sha>   read the tree from git (frozen evidence)
  (default)        read the working tree (pre-commit check)
"""
import argparse
import hashlib
import os
import subprocess
import sys

ROOTS = ("engine/", "openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/")
EXCLUDE = (
    "MANIFEST.md",
    "MANIFEST_V16.md",
    "PROBE_TREE_SHA256.txt",
    "FREEZE.json",
    "FREEZE_V16.json",
)
EXCLUDE_PREFIXES = (
    "engine/target/",
    "node_modules/",
    ".git/",
    "__pycache__/",
    "openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/results/",
    "openspec/changes/p1-motion-integration/notes/probes/s7b0-v16-results/",
)


def wanted(path: str) -> bool:
    if not any(path.startswith(r) for r in ROOTS):
        return False
    if path.startswith(EXCLUDE_PREFIXES):
        return False
    if os.path.basename(path) in EXCLUDE:
        return False
    return True


def git_files(root: str, commit: str):
    out = subprocess.run(
        ["git", "-C", root, "ls-tree", "-r", "--name-only", "-z", commit],
        check=True, capture_output=True,
    ).stdout
    return [p for p in out.decode().split("\0") if p and wanted(p)]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True)
    ap.add_argument("--commit")
    ap.add_argument("--out")
    args = ap.parse_args()
    root = os.path.abspath(args.root)
    lines = []
    if args.commit:
        files = sorted(git_files(root, args.commit))
        for rel in files:
            blob = subprocess.run(
                ["git", "-C", root, "show", f"{args.commit}:{rel}"],
                check=True, capture_output=True,
            ).stdout
            lines.append(f"{rel}\0{hashlib.sha256(blob).hexdigest()}\n")
    else:
        files = []
        for rel_root in ROOTS:
            base = os.path.join(root, rel_root)
            for dirpath, dirnames, filenames in os.walk(base):
                dirnames[:] = [
                    d for d in dirnames
                    if d not in (".git", "target", "node_modules", "__pycache__")
                ]
                for fn in filenames:
                    rel = os.path.relpath(os.path.join(dirpath, fn), root)
                    if wanted(rel):
                        files.append(rel)
        for rel in sorted(files):
            blob = open(os.path.join(root, rel), "rb").read()
            lines.append(f"{rel}\0{hashlib.sha256(blob).hexdigest()}\n")
    text = "".join(sorted(lines))
    digest = hashlib.sha256(text.encode()).hexdigest()
    print(f"PROBE_TREE_FILES={len(lines)}")
    print(f"PROBE_TREE_SHA256={digest}")
    if args.out:
        with open(args.out, "w", encoding="utf-8") as fh:
            fh.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
