#!/usr/bin/env python3
"""Build v16.1 per-seed raw JSON / CSV and forced fixture records from a log.

Input: a cargo test log (default stdin) with
  S7B0C_V16_RAW {json}          per-seed raw (authoritative)
  S7B0C_V16_FORCED_RAW {json}   six forced lateral levels
  S7B0C_V16_OTHER_RAW {json}    forced other-player contact fixture
Output: <out>/raw/<candidate>/seed-<seed>.json,
        <out>/csv/<candidate>/seed-<seed>-{decisions,drives,pairs}.csv,
        <out>/forced/level-<vy0>.json, <out>/forced/other-player.json.
Raw JSON is authoritative.
"""
import argparse
import csv
import json
import os
import sys

RAW_PREFIX = "S7B0C_V16_RAW "
FORCED_PREFIX = "S7B0C_V16_FORCED_RAW "
OTHER_PREFIX = "S7B0C_V16_OTHER_RAW "


def flatten(prefix, obj, out):
    if isinstance(obj, dict):
        for k, v in obj.items():
            flatten(f"{prefix}.{k}" if prefix else k, v, out)
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            flatten(f"{prefix}[{i}]", v, out)
    else:
        out[prefix] = obj


def write_csvs(doc, out_root):
    cand = doc["candidate"]
    seed = int(doc["seed"])
    raw_dir = os.path.join(out_root, "raw", cand)
    csv_dir = os.path.join(out_root, "csv", cand)
    os.makedirs(raw_dir, exist_ok=True)
    os.makedirs(csv_dir, exist_ok=True)
    with open(os.path.join(raw_dir, f"seed-{seed}.json"), "w", encoding="utf-8") as out:
        json.dump(doc, out, indent=2, sort_keys=True, allow_nan=True)
    decisions, drives, pairs = [], [], []
    for di, d in enumerate(doc.get("drive_docs", [])):
        dr = {k: v for k, v in d.items() if k not in ("decisions", "window_docs")}
        dr.update({"seed": seed, "candidate": cand, "drive_idx": di})
        drives.append(dr)
        for dec in d.get("decisions", []):
            row = {k: v for k, v in dec.items() if k != "pairs"}
            row.update({"seed": seed, "candidate": cand, "drive_idx": di})
            decisions.append(row)
            for p in dec.get("pairs", []):
                row2 = dict(p)
                row2.update({
                    "seed": seed,
                    "candidate": cand,
                    "drive_idx": di,
                    "decision_idx": dec.get("decision_idx"),
                    "t": dec.get("t"),
                })
                pairs.append(row2)
    for name, rows in (("decisions", decisions), ("drives", drives), ("pairs", pairs)):
        path = os.path.join(csv_dir, f"seed-{seed}-{name}.csv")
        if not rows:
            open(path, "w", encoding="utf-8").close()
            continue
        flat = []
        for r in rows:
            f = {}
            flatten("", r, f)
            flat.append(f)
        keys = sorted({k for r in flat for k in r})
        with open(path, "w", newline="", encoding="utf-8") as out:
            w = csv.DictWriter(out, fieldnames=keys)
            w.writeheader()
            w.writerows(flat)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--log", default="-")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    fh = sys.stdin if args.log == "-" else open(args.log, encoding="utf-8", errors="replace")
    docs = []
    forced = []
    other = None
    errors = []
    for line in fh:
        line = line.strip()
        try:
            if line.startswith(RAW_PREFIX):
                doc = json.loads(line[len(RAW_PREFIX):])
                header = doc.get("header") or {}
                for key in ("probe_commit", "probe_tree", "manifest"):
                    if not header.get(key):
                        errors.append(f"raw seed {doc.get('seed')}: missing header.{key}")
                docs.append(doc)
            elif line.startswith(FORCED_PREFIX):
                forced.append(json.loads(line[len(FORCED_PREFIX):]))
            elif line.startswith(OTHER_PREFIX):
                other = json.loads(line[len(OTHER_PREFIX):])
        except json.JSONDecodeError as exc:
            errors.append(f"malformed raw line: {exc}")
    expected = {
        "probe_commit": os.environ.get("S7B0C_V16_PROBE_COMMIT", ""),
        "probe_tree": os.environ.get("S7B0C_V16_PROBE_TREE", ""),
        "manifest": os.environ.get("S7B0C_V16_MANIFEST", ""),
    }
    for doc in docs:
        header = doc.get("header") or {}
        for key, want in expected.items():
            if want and header.get(key) != want:
                errors.append(
                    f"raw seed {doc.get('seed')}: header.{key}={header.get(key)} != {want}"
                )
    if errors:
        for e in errors:
            print(f"BUILD_RAW_ERROR {e}", file=sys.stderr)
        return 1
    os.makedirs(args.out, exist_ok=True)
    # Stage-level collection flags are injected into every per-seed raw doc so
    # the frozen schema carries the actual arm/raw/forced counts.
    arms = sorted({d.get("candidate") for d in docs if d.get("candidate")})
    for doc in docs:
        doc["arms_collected"] = len(arms)
        doc["raw_files"] = len(docs)
        doc["forced_levels_collected"] = len(forced)
    for doc in docs:
        write_csvs(doc, args.out)
    forced_dir = os.path.join(args.out, "forced")
    os.makedirs(forced_dir, exist_ok=True)
    for rec in forced:
        level = rec.get("level")
        if level is None:
            print("BUILD_RAW_ERROR forced record without level", file=sys.stderr)
            return 1
        with open(os.path.join(forced_dir, f"level-{level}.json"), "w", encoding="utf-8") as out:
            json.dump(rec, out, indent=2, sort_keys=True, allow_nan=True)
    if other is not None:
        with open(os.path.join(forced_dir, "other-player.json"), "w", encoding="utf-8") as out:
            json.dump(other, out, indent=2, sort_keys=True, allow_nan=True)
    print(
        f"RAW_SEEDS={len(docs)} FORCED_LEVELS={len(forced)} OTHER_PLAYER={int(other is not None)} OUT={args.out}",
        file=sys.stderr,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
