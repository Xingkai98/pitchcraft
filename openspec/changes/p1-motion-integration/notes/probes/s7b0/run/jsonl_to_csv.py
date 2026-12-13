#!/usr/bin/env python3
"""Convert S7B0_DRIVE_JSON lines from probe logs to drives.csv + decisions.csv."""
import argparse
import csv
import json

DRIVE_FIELDS = [
    "seed",
    "drive_id",
    "idx",
    "t_start",
    "dir",
    "origin",
    "already_in_range",
    "target_dist",
    "start_dist",
    "start_rem",
    "start_vx",
    "start_vy",
    "r16",
    "reachable",
    "entry",
    "exhausted",
    "entry_decision",
    "entry_dist",
    "entry_ticks_left",
    "entry_y_drift",
    "cumulative_lateral",
    "max_decision_lateral",
    "max_substep_lateral",
    "complete",
]
DECISION_FIELDS = [
    "seed",
    "drive_id",
    "decision_idx",
    "has_end",
    "t",
    "heading_start",
    "heading_err_deg",
    "start_x",
    "start_y",
    "v0_x",
    "v0_y",
    "dist_start",
    "rem",
    "target_x",
    "planned_step_end_x",
    "pred_x",
    "pred_y",
    "pred_vx",
    "pred_vy",
    "actual_x",
    "actual_y",
    "actual_dx",
    "actual_dy",
    "planned_dx",
    "lateral_signed",
    "speed_along_x",
    "ss",
    "cap_reached",
    "proj_triggers",
    "sep_infeasible",
    "min_margin",
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--log", required=True)
    ap.add_argument("--drives-out", required=True)
    ap.add_argument("--decisions-out", required=True)
    a = ap.parse_args()
    drives = []
    with open(a.log, "r", encoding="utf-8", errors="replace") as fh:
        for line in fh:
            marker = "S7B0_DRIVE_JSON "
            idx = line.find(marker)
            if idx < 0:
                continue
            try:
                drives.append(json.loads(line[idx + len(marker):]))
            except json.JSONDecodeError:
                continue
    with open(a.drives_out, "w", newline="", encoding="utf-8") as fh:
        w = csv.DictWriter(fh, fieldnames=DRIVE_FIELDS, extrasaction="ignore")
        w.writeheader()
        for d in drives:
            w.writerow(d)
    with open(a.decisions_out, "w", newline="", encoding="utf-8") as fh:
        w = csv.DictWriter(fh, fieldnames=DECISION_FIELDS, extrasaction="ignore")
        w.writeheader()
        for d in drives:
            for r in d["decisions"]:
                row = dict(r)
                row["seed"] = d["seed"]
                row["drive_id"] = d["drive_id"]
                w.writerow(row)
    print(f"{a.log}: drives={len(drives)} -> {a.drives_out}, {a.decisions_out}")


if __name__ == "__main__":
    main()
