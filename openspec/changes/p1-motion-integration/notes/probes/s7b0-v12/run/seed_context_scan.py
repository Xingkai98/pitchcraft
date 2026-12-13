#!/usr/bin/env python3
"""S7b-0b repo-wide seed-context freshness scan (v12 §7.3).

Scans every tracked + untracked file (including `.scratch/notes`), excluding
`.git/`, `target/`, and `node_modules/`, for seed-context uses of the v12
windows 7201-7500. Every hit is recorded with file:line and classified:

  DEFINITION -- the v12 prereg/changelog/sign-off, the probe artifact tree,
                or the freeze record itself (these files define the window;
                they are not seed uses).
  USE        -- any other file. Any USE hit is STOP.

Positive controls live OUTSIDE the scan tree (--controls path) and are matched
separately: seed=, JSON "seeds":[...], start=, w=, and range forms. Negative
controls (decimals / longer ids) must not match. Control flags are printed
separately from the real scan result so they cannot be confused with hits.
"""
import argparse
import json
import os
import re
import subprocess
import sys

WINDOW_LO = 7201
WINDOW_HI = 7500

DEFINITION_PATHS = (
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v12.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v12-changelog.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v12-signoff.md",
    "openspec/changes/p1-motion-integration/notes/s7b0a-verification.md",
    "openspec/changes/p1-motion-integration/notes/s7b0b-freeze-record.md",
    "openspec/changes/p1-motion-integration/tasks.md",
    "openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/",
)


def in_window(n: int) -> bool:
    return WINDOW_LO <= n <= WINDOW_HI


def seed_id() -> str:
    # Built without literal window ids so this script never scans itself as a use.
    return r"7(?:2\d\d|3\d\d|4\d\d|500)"


ID = seed_id()
PATTERNS = [
    ("seed_assign", re.compile(r"\bseed\s*[=:]\s*(" + ID + r")\b")),
    ("id_seed", re.compile(r"\b(" + ID + r")\s+seed\b")),
    ("json_seeds", re.compile(r"\"seeds\"\s*:\s*\[[^\]]*?\b(" + ID + r")\b")),
    ("start", re.compile(r"\bstart\s*[=:]\s*(" + ID + r")\b")),
    ("w", re.compile(r"\bw\s*[=:]\s*(" + ID + r")\b")),
    ("range", re.compile(r"\b(" + ID + r")\s*[-–]\s*(" + ID + r")\b")),
]


def classify(path: str) -> str:
    for p in DEFINITION_PATHS:
        if path == p or path.startswith(p):
            return "DEFINITION"
    return "USE"


def scan_text(path: str, text: str, hits: list) -> None:
    for ln, line in enumerate(text.splitlines(), 1):
        for name, rx in PATTERNS:
            for m in rx.finditer(line):
                nums = [g for g in m.groups() if g is not None]
                if all(in_window(int(n)) for n in nums):
                    hits.append({
                        "file": path,
                        "line": ln,
                        "pattern": name,
                        "text": line.strip()[:240],
                        "class": classify(path),
                    })


def git_files(root: str) -> list:
    out = subprocess.run(
        ["git", "-C", root, "ls-files", "-z", "-co", "--exclude-standard"],
        check=True, capture_output=True,
    ).stdout
    files = [f for f in out.decode("utf-8", "replace").split("\0") if f]
    # Also include ignored-but-present study notes when they exist.
    for extra_root in (".scratch/notes",):
        abs_extra = os.path.join(root, extra_root)
        if os.path.isdir(abs_extra):
            for dirpath, dirnames, filenames in os.walk(abs_extra):
                dirnames[:] = [d for d in dirnames if d not in ("node_modules", ".git", "target")]
                for fn in filenames:
                    rel = os.path.relpath(os.path.join(dirpath, fn), root)
                    if rel not in files:
                        files.append(rel)
    skip = (".git/", "target/", "node_modules/", "engine/target/")
    return [f for f in files if not f.startswith(skip)]


def run_controls(controls_path: str) -> dict:
    ctl = {}
    text = open(controls_path, "r", encoding="utf-8").read()
    cases = json.loads(text)
    for case in cases:
        name, line, expect = case["name"], case["line"], bool(case["expect"])
        found = False
        for pname, rx in PATTERNS:
            for m in rx.finditer(line):
                nums = [g for g in m.groups() if g is not None]
                if all(in_window(int(n)) for n in nums):
                    found = True
        ctl[name] = {"line": line, "expect_found": expect, "found": found,
                     "ok": found == expect}
    return ctl


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True)
    ap.add_argument("--controls", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    root = os.path.abspath(args.root)
    hits = []
    out_rel = os.path.relpath(os.path.abspath(args.out), root)
    files = [f for f in git_files(root) if f != out_rel]
    for rel in files:
        abs_path = os.path.join(root, rel)
        try:
            raw = open(abs_path, "rb").read()
        except OSError:
            continue
        if b"\x00" in raw:
            continue
        text = raw.decode("utf-8", "replace")
        scan_text(rel, text, hits)
    controls = run_controls(args.controls)
    use_hits = [h for h in hits if h["class"] == "USE"]
    def_hits = [h for h in hits if h["class"] == "DEFINITION"]
    lines = [
        "# S7b-0b seed-context freshness scan (v12 §7.3)",
        f"SCAN_ROOT={root}",
        f"FILES_SCANNED={len(files)}",
        f"HITS_TOTAL={len(hits)}",
        f"HITS_DEFINITION={len(def_hits)}",
        f"HITS_USE={len(use_hits)}",
        f"USE_HITS={'0' if not use_hits else str(len(use_hits))}",
        "CONTROL_SOURCE=outside-scan-tree",
    ]
    for h in hits:
        lines.append(
            f"{h['class']}_HIT {h['file']}:{h['line']} pattern={h['pattern']} text={h['text']}"
        )
    for name, c in controls.items():
        flag = "TRUE" if c["found"] else "FALSE"
        lines.append(f"CONTROL_{name}_FOUND={flag} expect={str(c['expect_found']).lower()} ok={str(c['ok']).lower()}")
    controls_ok = all(c["ok"] for c in controls.values()) and bool(controls)
    lines.append(f"CONTROLS_OK={str(controls_ok).lower()}")
    lines.append(f"FRESHNESS_OK={str(not use_hits and controls_ok).lower()}")
    out = "\n".join(lines) + "\n"
    with open(args.out, "w", encoding="utf-8") as fh:
        fh.write(out)
    print(out, end="")
    return 0 if (not use_hits and controls_ok) else 3


if __name__ == "__main__":
    sys.exit(main())
