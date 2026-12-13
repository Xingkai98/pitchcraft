#!/usr/bin/env python3
"""S7b-0 11-metric paired report from per-seed counts JSON.

Aggregation is sum(num)/sum(den). For the 20-seed candidate window this is
report-only (no assertions). The terminal 401-600 gate (selected candidate only)
would assert paired |Δ|<=0.02; it is not run when no candidate is selected.
"""
import argparse
import json
import sys

KNOWN_RED = {
    "box_goal_r",
    "box_saved_r",
    "box_off_r",
    "arc_goal_r",
    "arc_saved_r",
    "far_saved_r",
    "box_shot_share",
}
NON_KNOWN_RED_ABS = {
    "arc_off_r": (0.61, 0.75),
    "far_goal_r": (0.0, 0.08),
    "far_off_r": (0.78, 0.92),
    "inside_goal_share_rect": (0.80, 0.91),
}
METRICS = [
    "box_goal_r",
    "box_saved_r",
    "box_off_r",
    "arc_goal_r",
    "arc_saved_r",
    "arc_off_r",
    "far_goal_r",
    "far_saved_r",
    "far_off_r",
    "box_shot_share",
    "inside_goal_share_rect",
]


def load(path):
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


def sums(doc, start, end):
    recs = [r for r in doc["per_seed"] if start <= r["seed"] <= end]
    if [r["seed"] for r in recs] != list(range(start, end + 1)):
        raise SystemExit(f"seed coverage mismatch in {doc.get('command','?')}")
    s = {}
    for f in [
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
    ]:
        s[f] = sum(r[f] for r in recs)
    return s


def metrics(s):
    def r(n, d):
        return s[n] / s[d] if s[d] else float("nan")

    return {
        "box_goal_r": r("box_goal", "box"),
        "box_saved_r": r("box_saved", "box"),
        "box_off_r": r("box_off", "box"),
        "arc_goal_r": r("arc_goal", "arc"),
        "arc_saved_r": r("arc_saved", "arc"),
        "arc_off_r": r("arc_off", "arc"),
        "far_goal_r": r("far_goal", "far"),
        "far_saved_r": r("far_saved", "far"),
        "far_off_r": r("far_off", "far"),
        "box_shot_share": r("box", "regular"),
        "inside_goal_share_rect": r("n_goal_in_rect", "goals"),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--baseline", required=True)
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--start", type=int, required=True)
    ap.add_argument("--end", type=int, required=True)
    ap.add_argument("--label", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    b = load(a.baseline)
    c = load(a.candidate)
    sb = sums(b, a.start, a.end)
    sc = sums(c, a.start, a.end)
    mb = metrics(sb)
    mc = metrics(sc)
    rows = []
    for m in METRICS:
        delta = mc[m] - mb[m]
        row = {
            "metric": m,
            "baseline": mb[m],
            "candidate": mc[m],
            "delta": delta,
            "paired_abs_ok_002": abs(delta) <= 0.02 + 1e-12,
            "known_red": m in KNOWN_RED,
        }
        if m in NON_KNOWN_RED_ABS:
            lo, hi = NON_KNOWN_RED_ABS[m]
            row["absolute_band"] = [lo, hi]
            row["absolute_ok"] = lo <= mc[m] <= hi
        rows.append(row)
    doc = {
        "schema": "s7b0-paired-report-v1",
        "label": a.label,
        "seed_start": a.start,
        "seed_end": a.end,
        "aggregation": "sum(num)/sum(den)",
        "baseline_meta": {k: b.get(k) for k in ("base_sha", "probe_commit", "command", "generated_utc")},
        "candidate_meta": {k: c.get(k) for k in ("base_sha", "probe_commit", "command", "generated_utc")},
        "baseline_counts": sb,
        "candidate_counts": sc,
        "rows": rows,
    }
    with open(a.out, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=1)
        fh.write("\n")
    print(f"{'metric':24s} {'baseline':>10s} {'candidate':>10s} {'delta':>10s} band")
    for row in rows:
        band = ""
        if "absolute_band" in row:
            band = f"{row['absolute_band']} abs_ok={row['absolute_ok']}"
        elif row["known_red"]:
            band = "known-red (paired-only)"
        print(
            f"{row['metric']:24s} {row['baseline']:10.6f} {row['candidate']:10.6f} "
            f"{row['delta']:+10.6f} {band}"
        )
    n_fail = sum(1 for r in rows if not r["paired_abs_ok_002"])
    print(f"report-only: {n_fail}/{len(rows)} metrics exceed |Δ|>0.02")


if __name__ == "__main__":
    main()
