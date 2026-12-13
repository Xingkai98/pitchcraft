#!/usr/bin/env python3
"""Build per-seed raw JSON + decisions/drives/pairs CSV from S7B0C_RAW log lines.

Input: a cargo test log (default stdin) containing `S7B0C_RAW {json}` lines.
Output: `<out>/raw/<candidate>/seed-<seed>.json`,
        `<out>/csv/<candidate>/seed-<seed>-{decisions,drives,pairs}.csv`.
Raw JSON is authoritative (v15.1 §9).
"""
import argparse
import csv
import json
import os
import sys


def flatten(prefix, obj, out):
    if isinstance(obj, dict):
        for k, v in obj.items():
            flatten(f"{prefix}.{k}" if prefix else k, v, out)
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            flatten(f"{prefix}[{i}]", v, out)
    else:
        out[prefix] = obj


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--log", default="-")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    fh = sys.stdin if args.log == "-" else open(args.log, encoding="utf-8", errors="replace")
    docs = []
    for line in fh:
        line = line.strip()
        if not line.startswith("S7B0C_RAW "):
            continue
        doc = json.loads(line[len("S7B0C_RAW "):])
        header = doc.get("header") or {}
        for key in ("probe_commit", "probe_tree", "manifest"):
            if not header.get(key):
                raise SystemExit(f"raw seed {doc.get('seed')}: missing header.{key}")
        docs.append(doc)
    for doc in docs:
        cand = doc["candidate"]
        seed = int(doc["seed"])
        raw_dir = os.path.join(args.out, "raw", cand)
        csv_dir = os.path.join(args.out, "csv", cand)
        os.makedirs(raw_dir, exist_ok=True)
        os.makedirs(csv_dir, exist_ok=True)
        with open(os.path.join(raw_dir, f"seed-{seed}.json"), "w", encoding="utf-8") as out:
            json.dump(doc, out, indent=2, sort_keys=True, allow_nan=True)
        decisions, drives, pairs = [], [], []
        for d in doc.get("drive_docs", []):
            dr = {k: v for k, v in d.items() if k != "decisions"}
            dr.update({"seed": seed, "candidate": cand})
            drives.append(dr)
            for dec in d.get("decisions", []):
                row = {k: v for k, v in dec.items() if k != "pairs"}
                row.update({"seed": seed, "candidate": cand})
                decisions.append(row)
                for p in dec.get("pairs", []):
                    row2 = dict(p)
                    row2.update({"seed": seed, "candidate": cand,
                                 "decision_idx": dec.get("decision_idx"),
                                 "t": dec.get("t")})
                    pairs.append(row2)
        for name, rows in (("decisions", decisions), ("drives", drives), ("pairs", pairs)):
            path = os.path.join(csv_dir, f"seed-{seed}-{name}.csv")
            if not rows:
                open(path, "w", encoding="utf-8").close()
                continue
            keys = sorted({k for r in rows for k in r})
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
    print(f"RAW_SEEDS={len(docs)} OUT={args.out}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
