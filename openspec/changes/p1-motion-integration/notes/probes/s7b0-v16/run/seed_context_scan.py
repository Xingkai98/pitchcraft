#!/usr/bin/env python3
"""S7b v16.1 repo-wide seed-context freshness scan (design freeze).

Window/ID scope: 6801–7599 (`(?:68\\d\\d|69\\d\\d|7[0-5]\\d\\d)` with token
boundaries), covering the v16.1 pilot 6841–6843, calibration 6801–6840,
sentinel 6880, selection 6901–6940, extension 6941–6980, terminal 7001–7200,
reserved 7221–7500, and the consumed historical 6881–6883 / 7201–7220.
The STOP condition is **0 fresh seed uses in 6801–7500** (and therefore in
6801–7200). Official L1 401–600 (v5 consumed 401–420/401–440) is scanned
separately as report-only.

Scans tracked + untracked files including `.scratch/notes/`; excludes
`.git/`, `target/`, `node_modules/`, `engine/target/`.

Classification:
  DEFINITION              design/probe/historical file defining windows/ids
  HISTORICAL_CONSUMED     a path-and-hash-frozen DEFINITION subclass
  SOURCE_RANGE            a source-path line/range (e.g. `.rs:6841-6843`)
  DECIMAL_FALSE_POSITIVE  a seed-like token inside a decimal (e.g. 64.6842)
  USE                     any other seed-context hit; STOP

Historical files/trees are hash-verified from HISTORICAL_CONSUMED.json; a
changed hash, missing file, or extra file under a historical prefix is a STOP
and is reported as HISTORICAL_MISMATCH. Controls live outside the scan tree.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys

SCAN_LO, SCAN_HI = 6801, 7599
STOP_LO, STOP_HI = 6801, 7500
PILOT_HI = 7200
REPORT_LO, REPORT_HI = 401, 600


def in_scan(n: int) -> bool:
    return SCAN_LO <= n <= SCAN_HI


def in_stop(n: int) -> bool:
    return STOP_LO <= n <= STOP_HI


def in_pilot(n: int) -> bool:
    return STOP_LO <= n <= PILOT_HI


def in_report(n: int) -> bool:
    return REPORT_LO <= n <= REPORT_HI


def seed_id() -> str:
    # Built from character classes so this script never scans itself as a use.
    return r"(?:68\d\d|69\d\d|7[0-5]\d\d)"


ID = seed_id()
REPORT_ID = r"(?:4\d\d|5\d\d|600)"


def patterns_for(ident: str):
    return [
        ("seed_assign", re.compile(r"\bseed\s*[=:]\s*(" + ident + r")\b")),
        ("id_seed", re.compile(r"\b(" + ident + r")\s+seed\b")),
        ("json_seeds", re.compile(r"\"seeds\"\s*:\s*\[[^\]]*?\b(" + ident + r")\b")),
        ("start", re.compile(r"\bstart\s*[=:]\s*(" + ident + r")\b")),
        ("w", re.compile(r"\bw\s*[=:]\s*(" + ident + r")\b")),
        ("range", re.compile(r"\b(" + ident + r")\s*[-–]\s*(" + ident + r")\b")),
    ]


PATTERNS = patterns_for(ID)
REPORT_PATTERNS = patterns_for(REPORT_ID)


def load_json(path: str) -> dict:
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def norm(path: str) -> str:
    return path.replace(os.sep, "/")


def is_definition(path: str, defs: dict) -> bool:
    p = norm(path)
    if p in defs.get("definition_files", {}):
        return True
    for prefix in defs.get("definition_prefixes", []):
        if p == prefix or p.startswith(prefix):
            return True
    return False


def is_historical(path: str, defs: dict) -> bool:
    p = norm(path)
    for prefix in defs.get("historical_consumed_prefixes", []):
        if p == prefix or p.startswith(prefix):
            return True
    return p in defs.get("historical_consumed_files", {})


def decimal_false_positive(line: str, start: int, end: int) -> bool:
    """Token is part of a decimal (e.g. 64.6842, 0.6881, 6881.5)."""
    before = line[start - 1] if start > 0 else ""
    before2 = line[start - 2] if start > 1 else ""
    after = line[end] if end < len(line) else ""
    after2 = line[end + 1] if end + 1 < len(line) else ""
    if before == "." and before2.isdigit():
        return True
    if after == "." and after2.isdigit():
        return True
    if before.isdigit() or after.isdigit():
        return True
    return False


def source_range(match_start: int, line: str) -> bool:
    prev = line[match_start - 1] if match_start > 0 else ""
    if prev in (":", "/"):
        return True
    return bool(re.search(r"[\w./-]+\.(?:rs|py|js|mjs|json|md|toml|sh|txt):\d", line))


def classify(path: str, line: str, start: int, end: int, defs: dict) -> str:
    if is_definition(path, defs):
        return "DEFINITION"
    if decimal_false_positive(line, start, end):
        return "DECIMAL_FALSE_POSITIVE"
    if source_range(start, line):
        return "SOURCE_RANGE"
    return "USE"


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


def sha256_file(path: str) -> str:
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def tree_hash(paths: list, base: str) -> str:
    h = hashlib.sha256()
    for p in sorted(paths):
        rel = os.path.relpath(p, base)
        h.update(rel.encode() + b"\0")
        h.update(hashlib.sha256(open(p, "rb").read()).hexdigest().encode() + b"\n")
    return h.hexdigest()


def walk_files(path: str) -> list:
    out = []
    for dp, dn, fn in os.walk(path):
        dn[:] = [d for d in dn if d not in (".git", "target", "node_modules")]
        for f in fn:
            out.append(os.path.join(dp, f))
    return sorted(out)


def verify_historical(root: str, hist: dict) -> tuple[bool, list]:
    ok = True
    lines = []
    for rel, want in sorted(hist.get("files", {}).items()):
        p = os.path.join(root, rel)
        if not os.path.isfile(p):
            ok = False
            lines.append(f"HISTORICAL_MISMATCH missing file {rel}")
            continue
        got = sha256_file(p)
        if got != want:
            ok = False
            lines.append(f"HISTORICAL_MISMATCH hash {rel} want={want} got={got}")
    for tree in hist.get("trees", []):
        rel = tree["path"]
        p = os.path.join(root, rel)
        if not os.path.isdir(p):
            ok = False
            lines.append(f"HISTORICAL_MISMATCH missing tree {rel}")
            continue
        files = walk_files(p)
        got = tree_hash(files, p)
        if got != tree["sha256"] or len(files) != tree["files"]:
            ok = False
            lines.append(
                f"HISTORICAL_MISMATCH tree {rel} want={tree['sha256']}/{tree['files']} "
                f"got={got}/{len(files)}")
        else:
            lines.append(f"HISTORICAL_TREE_OK {rel} files={len(files)} sha256={got}")
    git_tree = hist.get("git_tree")
    if git_tree:
        commit = git_tree["commit"]
        roots = tuple(git_tree["roots"])
        exclude = set(git_tree.get("exclude_basenames", []))
        try:
            out = subprocess.run(
                ["git", "-C", root, "ls-tree", "-r", "--name-only", "-z", commit],
                check=True, capture_output=True).stdout
            rels = [p for p in out.decode().split("\0") if p and any(p.startswith(r) for r in roots)
                    and os.path.basename(p) not in exclude]
            h = hashlib.sha256()
            for rel in sorted(rels):
                blob = subprocess.run(["git", "-C", root, "show", f"{commit}:{rel}"],
                                      check=True, capture_output=True).stdout
                h.update(rel.encode() + b"\0" + hashlib.sha256(blob).hexdigest().encode() + b"\n")
            got = h.hexdigest()
            if got != git_tree["sha256"] or len(rels) != git_tree["files"]:
                ok = False
                lines.append(
                    f"HISTORICAL_MISMATCH git_tree {commit} want={git_tree['sha256']}/{git_tree['files']} "
                    f"got={got}/{len(rels)}")
            else:
                lines.append(f"HISTORICAL_GIT_TREE_OK {commit} files={len(rels)} sha256={got}")
        except (subprocess.CalledProcessError, FileNotFoundError) as exc:
            ok = False
            lines.append(f"HISTORICAL_MISMATCH git_tree {commit} error={exc}")
    return ok, lines


def verify_definition_hashes(root: str, defs: dict) -> tuple[bool, list]:
    ok = True
    lines = []
    for rel, want in sorted(defs.get("definition_files", {}).items()):
        if want is None:
            continue
        p = os.path.join(root, rel)
        if not os.path.isfile(p):
            ok = False
            lines.append(f"DEFINITION_MISMATCH missing file {rel}")
            continue
        got = sha256_file(p)
        if got != want:
            ok = False
            lines.append(f"DEFINITION_MISMATCH hash {rel} want={want} got={got}")
    lines.append(f"DEFINITION_HASHES_OK={str(ok).lower()}")
    return ok, lines


def scan_text(path: str, text: str, hits: list, defs: dict, patterns,
              window_check) -> None:
    for ln, line in enumerate(text.splitlines(), 1):
        for name, rx in patterns:
            for m in rx.finditer(line):
                nums = [g for g in m.groups() if g is not None]
                if not all(window_check(int(n)) for n in nums):
                    continue
                cls = classify(path, line, m.start(), m.end(), defs)
                hits.append({
                    "file": path,
                    "line": ln,
                    "pattern": name,
                    "text": line.strip()[:240],
                    "class": cls,
                    "historical": is_historical(path, defs),
                    "nums": [int(n) for n in nums],
                })


def run_controls(path: str, defs: dict) -> dict:
    out = {}
    cases = json.loads(open(path, encoding="utf-8").read())
    for case in cases:
        name, line, expect = case["name"], case["line"], bool(case["expect"])
        found_by = []
        for pname, rx in PATTERNS + REPORT_PATTERNS:
            for m in rx.finditer(line):
                nums = [g for g in m.groups() if g is not None]
                if all(in_scan(int(n)) or in_report(int(n)) for n in nums):
                    found_by.append((pname, classify("controls.txt", line, m.start(), m.end(), defs)))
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
    ap.add_argument("--definitions", default=os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "DEFINITION_PATHS.json"))
    ap.add_argument("--historical", default=os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "HISTORICAL_CONSUMED.json"))
    ap.add_argument("--controls", default=os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "CONTROLS.json"))
    ap.add_argument("--negative-controls", default=os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "NEGATIVE_CONTROLS.json"))
    ap.add_argument("--out", default=os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "FRESHNESS_SCAN.txt"))
    args = ap.parse_args()
    root = os.path.abspath(args.root)
    defs = load_json(args.definitions)
    hist = load_json(args.historical)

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
        scan_text(rel, raw.decode("utf-8", "replace"), hits, defs, PATTERNS, in_scan)

    report_hits = []
    for rel in files:
        abs_path = os.path.join(root, rel)
        try:
            raw = open(abs_path, "rb").read()
        except OSError:
            continue
        if b"\x00" in raw:
            continue
        scan_text(rel, raw.decode("utf-8", "replace"), report_hits, defs,
                  REPORT_PATTERNS, in_report)

    controls = run_controls(args.controls, defs)
    negatives = run_controls(args.negative_controls, defs)
    hist_ok, hist_lines = verify_historical(root, hist)
    def_ok, def_lines = verify_definition_hashes(root, defs)
    use_hits = [h for h in hits if h["class"] == "USE"]
    sr_hits = [h for h in hits if h["class"] == "SOURCE_RANGE"]
    dec_hits = [h for h in hits if h["class"] == "DECIMAL_FALSE_POSITIVE"]
    def_hits = [h for h in hits if h["class"] == "DEFINITION"]
    hist_hits = [h for h in hits if h["class"] == "DEFINITION" and h["historical"]]
    use_7200 = [h for h in use_hits if any(in_pilot(n) for n in h["nums"])]
    use_7500 = [h for h in use_hits if any(in_stop(n) for n in h["nums"])]
    controls_ok = (bool(controls) and all(c["ok"] for c in controls.values())
                   and bool(negatives) and all(c["ok"] for c in negatives.values()))
    freshness_ok = (not use_7500) and (not use_7200) and controls_ok and hist_ok and def_ok

    lines = [
        "# S7b v16.1 seed-context freshness scan (design freeze)",
        f"SCAN_ROOT={root}",
        "WINDOW pilot 6841-6843",
        "WINDOW calibration 6801-6840",
        "WINDOW sentinel 6880",
        "WINDOW selection 6901-6940",
        "WINDOW extension 6941-6980",
        "WINDOW terminal 7001-7200",
        "WINDOW reserved 7221-7500",
        "WINDOW consumed 6881-6883,7201-7220",
        "WINDOW report_only 401-600 (v5 401-420/401-440 consumed; not blind)",
        f"SCAN_RANGE={SCAN_LO}-{SCAN_HI}",
        f"STOP_RANGE={STOP_LO}-{STOP_HI}",
        f"FILES_SCANNED={len(files)}",
        f"HITS_TOTAL={len(hits)}",
        f"HITS_DEFINITION={len(def_hits)}",
        f"HITS_HISTORICAL_CONSUMED={len(hist_hits)}",
        f"HITS_SOURCE_RANGE={len(sr_hits)}",
        f"HITS_DECIMAL_FALSE_POSITIVE={len(dec_hits)}",
        f"HITS_USE={len(use_hits)}",
        f"USE_6801_7200={len(use_7200)}",
        f"USE_6801_7500={len(use_7500)}",
        f"REPORT_ONLY_401_600_HITS={len(report_hits)}",
        "CONTROL_SOURCE=outside-scan-tree",
        f"HISTORICAL_VERIFY_OK={str(hist_ok).lower()}",
        f"HISTORICAL_FILES_VERIFIED={len(hist.get('files', {}))}",
        f"HISTORICAL_TREES_VERIFIED={len(hist.get('trees', []))}",
        f"DEFINITION_FILES_HASHED={sum(1 for v in defs.get('definition_files', {}).values() if v)}",
        f"DEFINITION_HASHES_OK={str(def_ok).lower()}",
    ]
    lines.extend(hist_lines)
    lines.extend(def_lines)
    for h in hits:
        tag = "DEFINITION_HISTORICAL_CONSUMED" if h["historical"] and h["class"] == "DEFINITION" else h["class"]
        lines.append(
            f"{tag}_HIT {h['file']}:{h['line']} pattern={h['pattern']} text={h['text']}"
        )
    for name, c in controls.items():
        lines.append(f"CONTROL_{name}_FOUND={'true' if c['found'] else 'false'} "
                     f"expect={str(c['expect_found']).lower()} classes={','.join(c['classes']) or 'none'} "
                     f"ok={str(c['ok']).lower()}")
    for name, c in negatives.items():
        lines.append(f"NEGATIVE_{name}_FOUND={'true' if c['found'] else 'false'} "
                     f"expect={str(c['expect_found']).lower()} classes={','.join(c['classes']) or 'none'} "
                     f"ok={str(c['ok']).lower()}")
    # report-only 401-600 summary (no STOP)
    from collections import Counter
    rc = Counter(h["class"] for h in report_hits)
    lines.append("REPORT_ONLY_401_600_CLASSES=" +
                 ",".join(f"{k}:{v}" for k, v in sorted(rc.items())))
    lines.append(f"CONTROLS_OK={str(controls_ok).lower()}")
    lines.append(f"FRESHNESS_OK={str(freshness_ok).lower()}")
    # Keep the generated log free of trailing whitespace inherited from hit text.
    lines = [ln.rstrip() for ln in lines]
    text = "\n".join(lines) + "\n"
    with open(args.out, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    print("\n".join(lines[:32]))
    return 0 if freshness_ok else 3


if __name__ == "__main__":
    sys.exit(main())
