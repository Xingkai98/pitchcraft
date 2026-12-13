#!/usr/bin/env python3
"""Build authoritative per-seed raw JSON + per-drive/decision CSV from a probe log.

Input markers (one JSON object per line):
  S7B0B_DRIVE_JSON {...}
  S7B0B_WINDOW_JSON {...}
  S7B0B_ENTRY_JSON {...}
  S7B0B_SEED_SUMMARY {...}

Every raw JSON header cites PROBE_COMMIT / PROBE_TREE_SHA256 / MANIFEST_SHA256
(v12 §12.2: raw headers are stable before results exist).
"""
import argparse
import csv
import json
import os
import sys

MARKERS = {
    "S7B0B_DRIVE_JSON ": "drive",
    "S7B0B_WINDOW_JSON ": "window",
    "S7B0B_ENTRY_JSON ": "entry",
    "S7B0B_SEED_SUMMARY ": "summary",
}

DRIVE_CSV = [
    "seed", "candidate", "drive_id", "origin", "t_start", "target_dist",
    "start_dist", "start_rem", "start_vx", "start_vy", "dir", "r16",
    "ref_entry_index", "ref_entry_dist", "ref_ticks_left", "unreachable",
    "already_in_range", "entry", "entry_decision_index", "entry_dist",
    "entry_u", "entry_by_distance", "entry_by_ticks", "exhausted", "complete",
    "protection", "cumulative_r1_abs", "cumulative_r1_sum", "end_r1_drift",
    "max_decision_r1", "cumulative_sep_push_abs",
    "cumulative_sep_push_pre_abs", "sep_dx_drive", "forward_push_sum",
    "net_drive", "backward_push_sum", "deficit_at_reference_entry",
    "min_swept", "min_swept_substep", "natural_contacts",
]

DECISION_CSV = [
    "seed", "candidate", "drive_id", "decision_idx", "phase", "movement", "t",
    "start_x", "start_y", "end_x", "end_y", "v_start_x", "v_start_y",
    "v_post_x", "v_post_y", "actual_dx", "actual_dy", "planned_dx",
    "predicted_precommit_x", "sep_dx_internal", "sep_dx_endpoint",
    "separation_push_dx", "reallocation_dx", "r1_total", "sep_push_y",
    "sep_push_y_pre_exemption", "kin_dy", "min_swept_separation_m",
    "min_swept_substep_m", "endpoint_min_margin", "proj_triggers",
    "sep_infeasible", "min_margin", "cap_reached", "zero_rng_ok",
    "swept_light", "swept_share", "swept_fallback",
]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--log", required=True)
    ap.add_argument("--raw-root", required=True)
    ap.add_argument("--csv-root", required=True)
    ap.add_argument("--probe-commit", required=True)
    ap.add_argument("--probe-tree-sha256", required=True)
    ap.add_argument("--manifest-sha256", required=True)
    ap.add_argument("--protection", default="off")
    args = ap.parse_args()

    groups = {}
    for line in open(args.log, "r", encoding="utf-8", errors="replace"):
        for marker, kind in MARKERS.items():
            idx = line.find(marker)
            if idx < 0:
                continue
            try:
                obj = json.loads(line[idx + len(marker):])
            except json.JSONDecodeError:
                continue
            key = (obj["seed"], obj["candidate"])
            g = groups.setdefault(key, {"drives": [], "windows": [], "entries": [], "summary": None})
            if kind == "drive":
                g["drives"].append(obj)
            elif kind == "window":
                g["windows"].append(obj)
            elif kind == "entry":
                g["entries"].append(obj)
            else:
                g["summary"] = obj
            break

    if not groups:
        raise SystemExit("no S7B0B_* records found in log")
    os.makedirs(args.raw_root, exist_ok=True)
    os.makedirs(args.csv_root, exist_ok=True)
    n = 0
    for (seed, cand), g in sorted(groups.items()):
        raw_dir = os.path.join(args.raw_root, cand)
        csv_dir = os.path.join(args.csv_root, cand)
        os.makedirs(raw_dir, exist_ok=True)
        os.makedirs(csv_dir, exist_ok=True)
        doc = {
            "seed": seed,
            "candidate": cand,
            "protection": args.protection,
            "PROBE_COMMIT": args.probe_commit,
            "PROBE_TREE_SHA256": args.probe_tree_sha256,
            "MANIFEST_SHA256": args.manifest_sha256,
            "drives": g["drives"],
            "windows": g["windows"],
            "entry_checks": g["entries"],
            "summary": g["summary"],
        }
        with open(os.path.join(raw_dir, f"seed-{seed}.json"), "w", encoding="utf-8") as fh:
            json.dump(doc, fh, indent=2, allow_nan=True)
            fh.write("\n")
        with open(os.path.join(csv_dir, f"seed-{seed}-decisions.csv"), "w", newline="", encoding="utf-8") as fh:
            w = csv.DictWriter(fh, fieldnames=DECISION_CSV)
            w.writeheader()
            for dr in g["drives"]:
                for d in dr["decisions"]:
                    w.writerow({k: d.get(k) for k in DECISION_CSV})
        with open(os.path.join(csv_dir, f"seed-{seed}-drives.csv"), "w", newline="", encoding="utf-8") as fh:
            w = csv.DictWriter(fh, fieldnames=DRIVE_CSV)
            w.writeheader()
            for dr in g["drives"]:
                w.writerow({k: dr.get(k) for k in DRIVE_CSV})
        n += 1
    print(f"BUILD_RAW_OK groups={n} raw_root={args.raw_root}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
