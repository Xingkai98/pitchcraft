#!/usr/bin/env python3
"""S7b-0 probe log analyzer: gates, calibration mask decision, selection.

Reads `S7B0_DRIVE_JSON {...}` lines from a probe log (see harness/s7b0_probe.rs).

Frozen percentile convention (declared before any seed run): linear interpolation on
the sorted sample at position (n-1)*p; median = p50. This applies to gate-3 ss
statistics and the selection arrival-offset p95.
"""
import argparse
import json
import math
import sys

ARRIVE_RADIUS_M = 1.0
STEP_M = 2.5
SS_MEDIAN_BAND = (0.95, 1.00)
SS_P10_MIN = 0.90
SS_P99_MAX = 1.02
LAT_PER_DECISION = 0.10
LAT_CUMULATIVE = 0.30

ENTRY_TOL = {"A": 0.25, "C": 1.0, "B": 0.25, "PROXY": 0.25}


def pct(vals, p):
    if not vals:
        return float("nan")
    vals = sorted(vals)
    n = len(vals)
    if n == 1:
        return vals[0]
    pos = (n - 1) * p
    lo = int(math.floor(pos))
    hi = min(lo + 1, n - 1)
    frac = pos - lo
    return vals[lo] * (1.0 - frac) + vals[hi] * frac


def load_drives(path):
    drives = []
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        for line in fh:
            line = line.strip()
            marker = "S7B0_DRIVE_JSON "
            idx = line.find(marker)
            if idx < 0:
                continue
            try:
                drives.append(json.loads(line[idx + len(marker):]))
            except json.JSONDecodeError:
                continue
    return drives


def movement(d):
    return [x for x in d["decisions"] if x.get("has_end")]


def drive_gate1(d, tol, out):
    mv = movement(d)
    ddir = d.get("dir", 1.0)
    for i, r in enumerate(mv):
        if i == 0:
            continue  # exclude first acceleration decision
        adv = r["actual_dx"] * ddir  # attack-direction progress
        if adv >= -0.05:
            continue
        turn = r["heading_err_deg"] > 30.0
        last_approach = r["rem"] <= 2.0 * ARRIVE_RADIUS_M + tol
        boundary = r["target_x"] <= 1e-9 or r["target_x"] >= 105.0 - 1e-9
        ev = {
            "drive_id": d["drive_id"],
            "decision_idx": r["decision_idx"],
            "actual_dx_attack": adv,
            "heading_err_deg": r["heading_err_deg"],
            "rem": r["rem"],
            "last_approach": last_approach,
            "turn_in_place": turn,
            "boundary_clamp": boundary,
        }
        if turn:
            out["turn_in_place"].append(ev)
        elif adv < -0.25:
            out["fail"].append(ev)
        elif last_approach:
            out["last_approach_report"].append(ev)
        else:
            out["fail"].append(ev)
        if boundary:
            out["boundary"].append(ev)


def drive_gate2(d, out):
    ddir = d.get("dir", 1.0)
    for r in movement(d):
        adv = r["actual_dx"] * ddir
        plandx = r["planned_dx"] * ddir
        if adv > plandx + 0.05 + 1e-9:
            out.append(
                {
                    "drive_id": d["drive_id"],
                    "decision_idx": r["decision_idx"],
                    "actual_dx_attack": adv,
                    "planned_dx_attack": plandx,
                }
            )


def drive_ss_samples(d, tol):
    mv = movement(d)
    if len(mv) <= 1:
        return []
    ddir = d.get("dir", 1.0)
    cap_idx = None
    for i, r in enumerate(mv):
        if r["cap_reached"]:
            cap_idx = i
            break
    out = []
    for i, r in enumerate(mv):
        # Always exclude the first acceleration decision (drive first 0.5s).
        if i == 0:
            continue
        # Steady-state population: exclude the final approach/braking decisions,
        # using the same last-approach definition as gate 1.
        if r["rem"] <= 2.0 * ARRIVE_RADIUS_M + tol:
            continue
        # Cap-reaching drives exclude pre-cap decisions; never-cap drives use all
        # decisions after the first 0.5s.
        if cap_idx is not None and i <= cap_idx:
            continue
        out.append(r["actual_dx"] * ddir / (5.0 * 0.5))
    return out


def analyze(drives, cand):
    tol = ENTRY_TOL[cand]
    gate1 = {"fail": [], "turn_in_place": [], "last_approach_report": [], "boundary": []}
    gate2_fail = []
    ss = []
    gate4_fail = []
    gate5_fail = []
    gate5_checked = 0
    lateral_dec = []
    drive_lateral = []
    sep = {"max_proj": 0, "max_infeas": 0, "min_margin": float("inf")}
    offsets = []
    immediate_entries = []
    entries = 0
    exhausted_entries = 0
    incomplete = 0
    rem30_34 = 0
    origins = {"open_play": 0, "pass_caught": 0, "pass_caught_in_range": 0, "other": 0}
    per_seed = {}

    for d in drives:
        seed = d["seed"]
        ps = per_seed.setdefault(
            seed,
            {"drives": 0, "decisions": 0, "rem_gt20": 0, "origins": set(), "immediate": 0},
        )
        ps["drives"] += 1
        ps["decisions"] += len(d["decisions"])
        if d["start_rem"] > 20.0:
            ps["rem_gt20"] += 1
        if d["already_in_range"]:
            ps["immediate"] += 1
            origins["pass_caught_in_range"] += 1
        elif d["origin"] == "open_play":
            origins["open_play"] += 1
        elif d["origin"] == "pass_caught":
            origins["pass_caught"] += 1
        else:
            origins["other"] += 1
        if d["start_rem"] > 30.0 and d["start_rem"] <= 34.0:
            rem30_34 += 1

        drive_gate1(d, tol, gate1)
        drive_gate2(d, gate2_fail)
        ss.extend(drive_ss_samples(d, tol))

        for r in movement(d):
            lateral_dec.append(abs(r["lateral_signed"]))
            sep["max_proj"] = max(sep["max_proj"], r["proj_triggers"])
            sep["max_infeas"] = max(sep["max_infeas"], r["sep_infeasible"])
            if math.isfinite(r["min_margin"]):
                sep["min_margin"] = min(sep["min_margin"], r["min_margin"])

        mv = movement(d)
        if mv:
            cum = sum(abs(r["lateral_signed"]) for r in mv)
            end_drift = abs(mv[-1]["actual_y"] - mv[0]["start_y"])
            drive_lateral.append(max(cum, end_drift))

        if d["entry"]:
            entries += 1
            off = d["entry_dist"] - d["target_dist"]
            immediate = d["entry_decision"] <= 1 and len(movement(d)) == 0
            if immediate:
                # Immediate entries enter without a drive step; reported separately
                # (anti-vacuity class) and outside the drive arrival-offset band.
                immediate_entries.append(
                    {"seed": seed, "drive_id": d["drive_id"], "offset": off, "origin": d["origin"]}
                )
            elif d["exhausted"]:
                exhausted_entries += 1
            else:
                gate5_checked += 1
                offsets.append(off)
                if off < -STEP_M - 1e-9 or off > tol + 0.05 + 1e-9:
                    gate5_fail.append(
                        {"seed": seed, "drive_id": d["drive_id"], "offset": off}
                    )
        elif d["complete"]:
            pass
        else:
            incomplete += 1
        if d["reachable"] and d["exhausted"]:
            gate4_fail.append(
                {
                    "seed": seed,
                    "drive_id": d["drive_id"],
                    "start_rem": d["start_rem"],
                    "r16": d["r16"],
                }
            )

    ss_n = len(ss)
    ss_med = pct(ss, 0.50)
    ss_p10 = pct(ss, 0.10)
    ss_p99 = pct(ss, 0.99)
    ss_ok = (
        ss_n >= 10
        and SS_MEDIAN_BAND[0] <= ss_med <= SS_MEDIAN_BAND[1]
        and ss_p10 >= SS_P10_MIN
        and ss_p99 <= SS_P99_MAX
    )
    max_lat_dec = max(lateral_dec) if lateral_dec else 0.0
    max_lat_drive = max(drive_lateral) if drive_lateral else 0.0
    gate8_ok = max_lat_dec <= LAT_PER_DECISION + 1e-12 and max_lat_drive <= LAT_CUMULATIVE + 1e-12

    anti = {"per_seed_fail": []}
    for seed, ps in sorted(per_seed.items()):
        ok = ps["drives"] >= 1 and ps["decisions"] >= 5
        if not ok:
            anti["per_seed_fail"].append(
                {"seed": seed, **{k: v for k, v in ps.items() if k != "origins"}}
            )
    total_drives = len(drives)
    rem_gt20 = sum(ps["rem_gt20"] for ps in per_seed.values())
    immediate_count = sum(1 for d in drives if d["entry_decision"] <= 1 and len(movement(d)) == 0)
    anti_ok = (
        not anti["per_seed_fail"]
        and total_drives > 0
        and rem_gt20 >= math.ceil(0.10 * total_drives - 1e-9)
        and origins["open_play"] >= 1
        and origins["pass_caught"] >= 1
        and immediate_count >= 1
    )
    anti["rem_gt20_share"] = rem_gt20 / total_drives if total_drives else 0.0
    anti["immediate_count"] = immediate_count

    hard = {
        "gate1": len(gate1["fail"]) == 0,
        "gate2": len(gate2_fail) == 0,
        "gate3": ss_ok,
        "gate4": len(gate4_fail) == 0,
        "gate5": len(gate5_fail) == 0,
        "gate8": gate8_ok,
    }
    return {
        "candidate": cand,
        "drives": len(drives),
        "entries": entries,
        "exhausted_entries": exhausted_entries,
        "incomplete": incomplete,
        "origins": origins,
        "anti_vacuity_ok": anti_ok,
        "anti_vacuity_fail_seeds": anti["per_seed_fail"],
        "anti_vacuity_rem_gt20_share": anti["rem_gt20_share"],
        "anti_vacuity_immediate_count": anti["immediate_count"],
        "gate1": {"ok": hard["gate1"], **{k: len(v) for k, v in gate1.items()}, "examples_fail": gate1["fail"][:5]},
        "gate2": {"ok": hard["gate2"], "fails": len(gate2_fail), "examples": gate2_fail[:5]},
        "gate3": {
            "ok": ss_ok,
            "n": ss_n,
            "median": ss_med,
            "p10": ss_p10,
            "p99": ss_p99,
            "band_median": list(SS_MEDIAN_BAND),
            "p10_min": SS_P10_MIN,
            "p99_max": SS_P99_MAX,
        },
        "gate4": {
            "ok": hard["gate4"],
            "reachable_exhausted_fails": len(gate4_fail),
            "examples": gate4_fail[:5],
            "rem30_34_share": rem30_34 / len(drives) if drives else 0.0,
        },
        "gate5": {
            "ok": hard["gate5"],
            "checked": gate5_checked,
            "fails": len(gate5_fail),
            "examples": gate5_fail[:5],
            "p95_offset": pct(offsets, 0.95),
            "median_offset": pct(offsets, 0.50),
            "raw_entry_offsets": offsets,
            "immediate_entries": immediate_entries,
            "immediate_count": len(immediate_entries),
        },
        "gate8": {
            "ok": gate8_ok,
            "max_abs_per_decision": max_lat_dec,
            "max_cumulative_or_drift": max_lat_drive,
            "per_decision_threshold": LAT_PER_DECISION,
            "cumulative_threshold": LAT_CUMULATIVE,
        },
        "local_separation": sep,
        "hard_pass": all(hard.values()) and anti_ok,
        "hard_gates": hard,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--log", required=True)
    ap.add_argument("--candidate", required=True, choices=["A", "C", "B", "PROXY"])
    ap.add_argument("--mode", required=True, choices=["calibration", "candidate"])
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    drives = load_drives(a.log)
    if not drives:
        print("ERROR: no S7B0_DRIVE_JSON lines", file=sys.stderr)
        sys.exit(3)
    res = analyze(drives, a.candidate)
    if a.mode == "calibration":
        on = (
            res["gate8"]["max_abs_per_decision"] > LAT_PER_DECISION
            or res["gate8"]["max_cumulative_or_drift"] > LAT_CUMULATIVE
        )
        res["mask_decision"] = "ON" if on else "OFF"
    with open(a.out, "w", encoding="utf-8") as fh:
        json.dump(res, fh, indent=1)
        fh.write("\n")
    print(json.dumps({k: res[k] for k in ("candidate", "drives", "entries", "hard_pass", "hard_gates")}))
    if a.mode == "calibration":
        print(
            "MASK_DECISION={} per_decision_max={:.6f} cumulative_max={:.6f}".format(
                res["mask_decision"],
                res["gate8"]["max_abs_per_decision"],
                res["gate8"]["max_cumulative_or_drift"],
            )
        )
    else:
        print(
            "GATES gate1={} gate2={} gate3={} gate4={} gate5={} gate8={} anti={} p95_offset={:.6f}".format(
                res["hard_gates"]["gate1"],
                res["hard_gates"]["gate2"],
                res["hard_gates"]["gate3"],
                res["hard_gates"]["gate4"],
                res["hard_gates"]["gate5"],
                res["hard_gates"]["gate8"],
                res["anti_vacuity_ok"],
                res["gate5"]["p95_offset"],
            )
        )


if __name__ == "__main__":
    main()
