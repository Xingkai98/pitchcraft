#!/usr/bin/env python3
"""Build the S7b-0 per-seed counts JSON from `S7B0_SEED_COUNTS` lines.

Input line format (one per seed, zero-denominator seeds included):
  S7B0_SEED_COUNTS seed=401 box=.. box_goal=.. ... n_goal_in_rect=.. goals=..

Aggregation rule is sum(num)/sum(den); this script only stores counts + provenance.
"""
import argparse
import datetime as _dt
import json
import re
import sys

FIELDS = [
    "box",
    "box_goal",
    "box_saved",
    "box_off",
    "arc",
    "arc_goal",
    "arc_saved",
    "arc_off",
    "far",
    "far_goal",
    "far_saved",
    "far_off",
    "regular",
    "n_goal_in_rect",
    "goals",
]


def parse_line(line: str):
    line = line.strip()
    m = re.match(r"^S7B0_SEED_COUNTS\s+(.*)$", line)
    if not m:
        return None
    kv = {}
    for tok in m.group(1).split():
        if "=" not in tok:
            continue
        k, v = tok.split("=", 1)
        kv[k] = v
    if "seed" not in kv:
        return None
    rec = {"seed": int(kv["seed"])}
    for f in FIELDS:
        rec[f] = int(kv.get(f, 0))
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--counts", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--base-sha", required=True)
    ap.add_argument("--probe-commit", required=True)
    ap.add_argument("--patch-sha256", required=True)
    ap.add_argument("--command", required=True)
    ap.add_argument("--seed-start", type=int, required=True)
    ap.add_argument("--seed-end", type=int, required=True)
    a = ap.parse_args()

    recs = []
    with open(a.counts, "r", encoding="utf-8") as fh:
        for line in fh:
            rec = parse_line(line)
            if rec is not None:
                recs.append(rec)
    recs.sort(key=lambda r: r["seed"])
    expected = list(range(a.seed_start, a.seed_end + 1))
    got = [r["seed"] for r in recs]
    if got != expected:
        print(
            f"ERROR: seed coverage mismatch: got {len(got)} seeds, "
            f"expected {len(expected)} ({a.seed_start}-{a.seed_end})",
            file=sys.stderr,
        )
        sys.exit(3)
    doc = {
        "schema": "s7b0-counts-v1",
        "aggregation": "sum(num)/sum(den)",
        "base_sha": a.base_sha,
        "probe_commit": a.probe_commit,
        "counts_print_patch_sha256": a.patch_sha256,
        "command": a.command,
        "generated_utc": _dt.datetime.now(_dt.timezone.utc).isoformat(),
        "seed_start": a.seed_start,
        "seed_end": a.seed_end,
        "n_seeds": len(recs),
        "fields": FIELDS,
        "per_seed": recs,
    }
    with open(a.out, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=1, sort_keys=False)
        fh.write("\n")
    print(f"wrote {a.out}: {len(recs)} seeds")


if __name__ == "__main__":
    main()
