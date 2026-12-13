#!/usr/bin/env python3
"""S7b-0c v15.1 repo-wide seed-context freshness scan (frozen; SCAN_SCRIPT_SHA256).

Window 6801–7200, ID regex `(?:68\\d\\d|69\\d\\d|70\\d\\d|71\\d\\d|7200)` with token
boundaries. Scans tracked + untracked files including `.scratch/notes/`; excludes
`.git/`, `target/`, and `node_modules/`.

Only **seed-context patterns** are hits (a bare 68xx/69xx/70xx/71xx/7200 number is
not a seed use). Each hit is classified:

  DEFINITION    the v15/v13/v14/v12 prereg/changelog/sign-off, tasks.md, the v12
                STOP record/errata/harness README, the freeze record, or the probe
                tree itself (these files define the windows/IDs).
  SOURCE_RANGE  a source-path line-number/range hit (`path.rs:6873-6955`,
                `:7142-7149`) — a code reference, not a seed use.
  USE           any other seed-context hit. Any USE hit is STOP.

Positive and negative controls live outside the scan tree (--controls /
--negative-controls JSON) and are matched separately; they cannot be confused
with real hits. `SOURCE_RANGE` control cases must be found but classified
SOURCE_RANGE, never USE.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys

WINDOW_LO = 6801
WINDOW_HI = 7200


def in_window(n: int) -> bool:
    return WINDOW_LO <= n <= WINDOW_HI


def seed_id() -> str:
    # Built without literal window ids so this script never scans itself as a use.
    return r"(?:68\d\d|69\d\d|70\d\d|71\d\d|7200)"


ID = seed_id()
PATTERNS = [
    ("seed_assign", re.compile(r"\bseed\s*[=:]\s*(" + ID + r")\b")),
    ("id_seed", re.compile(r"\b(" + ID + r")\s+seed\b")),
    ("json_seeds", re.compile(r"\"seeds\"\s*:\s*\[[^\]]*?\b(" + ID + r")\b")),
    ("start", re.compile(r"\bstart\s*[=:]\s*(" + ID + r")\b")),
    ("w", re.compile(r"\bw\s*[=:]\s*(" + ID + r")\b")),
    ("range", re.compile(r"\b(" + ID + r")\s*[-–]\s*(" + ID + r")\b")),
]

DEFINITION_PATHS = (
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v12.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v12-changelog.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v12-signoff.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v13.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v14.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v15.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v15.1.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v15.1-changelog.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v15.1-signoff.md",
    "openspec/changes/p1-motion-integration/notes/s7b0a-verification.md",
    "openspec/changes/p1-motion-integration/notes/s7b0b-stopped.md",
    "openspec/changes/p1-motion-integration/notes/s7b0b-freeze-record.md",
    "openspec/changes/p1-motion-integration/notes/s7b0c-probe-freeze.md",
    "openspec/changes/p1-motion-integration/notes/s7b-prereg-v15.1-freeze-errata.md",
    "openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/CALIBRATION_STOP_ERRATA.md",
    "openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/harness/README.md",
    "openspec/changes/p1-motion-integration/tasks.md",
    "engine/src/s7b0c_probe.rs",
)


def is_definition(path: str) -> bool:
    path = path.replace(os.sep, "/")
    for p in DEFINITION_PATHS:
        if path == p or path.startswith(p):
            return True
    for prefix in (
        "openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/",
        "openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/",
    ):
        if path.startswith(prefix):
            return True
    return False


def git_files(root: str) -> list:
    out = subprocess.run(
        ["git", "-C", root, "ls-files", "-z", "-co", "--exclude-standard"],
        check=True, capture_output=True,
    ).stdout
    files = [f for f in out.decode("utf-8", "replace").split("\0") if f]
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


def source_range(match_start: int, line: str) -> bool:
    """A range immediately preceded by `:`/`/` in a source-path line is a code
    reference. Source-path lines carry a `*.rs`/`*.md`/... token with `:`."""
    prev = line[match_start - 1] if match_start > 0 else ""
    if prev in (":", "/"):
        return True
    return bool(re.search(r"[\w./-]+\.(?:rs|py|js|mjs|json|md|toml|sh|txt):\d", line))


def classify(path: str, line: str, match_start: int) -> str:
    if is_definition(path):
        return "DEFINITION"
    if source_range(match_start, line):
        return "SOURCE_RANGE"
    return "USE"


def scan_text(path: str, text: str, hits: list) -> None:
    for ln, line in enumerate(text.splitlines(), 1):
        for name, rx in PATTERNS:
            for m in rx.finditer(line):
                nums = [g for g in m.groups() if g is not None]
                if not all(in_window(int(n)) for n in nums):
                    continue
                hits.append({
                    "file": path,
                    "line": ln,
                    "pattern": name,
                    "text": line.strip()[:240],
                    "class": classify(path, line, m.start()),
                })


def run_controls(path: str) -> dict:
    out = {}
    cases = json.loads(open(path, encoding="utf-8").read())
    for case in cases:
        name, line, expect = case["name"], case["line"], bool(case["expect"])
        found_by = []
        for pname, rx in PATTERNS:
            for m in rx.finditer(line):
                nums = [g for g in m.groups() if g is not None]
                if all(in_window(int(n)) for n in nums):
                    found_by.append((pname, classify("controls.txt", line, m.start())))
        found = bool(found_by)
        want_class = case.get("class")
        class_ok = True
        if found and want_class:
            class_ok = all(c == want_class for _, c in found_by)
        out[name] = {"line": line, "expect_found": expect, "found": found,
                     "classes": [c for _, c in found_by],
                     "ok": (found == expect) and class_ok}
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True)
    ap.add_argument("--controls", default=os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                                       "CONTROLS.json"))
    ap.add_argument("--negative-controls", default=os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "NEGATIVE_CONTROLS.json"))
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                                  "FRESHNESS_SCAN.txt"))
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
        scan_text(rel, raw.decode("utf-8", "replace"), hits)
    controls = run_controls(args.controls)
    negatives = run_controls(args.negative_controls)
    use_hits = [h for h in hits if h["class"] == "USE"]
    sr_hits = [h for h in hits if h["class"] == "SOURCE_RANGE"]
    def_hits = [h for h in hits if h["class"] == "DEFINITION"]
    controls_ok = bool(controls) and all(c["ok"] for c in controls.values()) and bool(negatives) \
        and all(c["ok"] for c in negatives.values())
    ok = not use_hits and controls_ok
    lines = [
        "# S7b-0c seed-context freshness scan (v15.1 §6.2)",
        f"SCAN_ROOT={root}",
        f"FILES_SCANNED={len(files)}",
        f"HITS_TOTAL={len(hits)}",
        f"HITS_DEFINITION={len(def_hits)}",
        f"HITS_SOURCE_RANGE={len(sr_hits)}",
        f"HITS_USE={len(use_hits)}",
        "CONTROL_SOURCE=outside-scan-tree",
    ]
    for h in hits:
        lines.append(
            f"{h['class']}_HIT {h['file']}:{h['line']} pattern={h['pattern']} text={h['text']}"
        )
    for name, c in controls.items():
        lines.append(f"CONTROL_{name}_FOUND={'true' if c['found'] else 'false'} "
                     f"expect={str(c['expect_found']).lower()} classes={','.join(c['classes']) or 'none'} "
                     f"ok={str(c['ok']).lower()}")
    for name, c in negatives.items():
        lines.append(f"NEGATIVE_{name}_FOUND={'true' if c['found'] else 'false'} "
                     f"expect={str(c['expect_found']).lower()} classes={','.join(c['classes']) or 'none'} "
                     f"ok={str(c['ok']).lower()}")
    lines.append(f"CONTROLS_OK={str(controls_ok).lower()}")
    lines.append(f"FRESHNESS_OK={str(ok).lower()}")
    text = "\n".join(lines) + "\n"
    with open(args.out, "w", encoding="utf-8") as fh:
        fh.write(text)
    print("\n".join(lines[:20]))
    return 0 if ok else 3


if __name__ == "__main__":
    sys.exit(main())
