#!/usr/bin/env python3
"""S7b-0b analyzer and gate implementation (v12 §8/§9/§13/§14).

Frozen before the first calibration seed. Reads per-seed raw JSON produced by
`build_raw.py` and applies:

- the v12 §9 calibration protection decision (max-operator screen);
- the v12 §14 anti-vacuity floors;
- the v12 hard gates 1-5 and 8 for selection/terminal (calibration reports them
  as diagnostics only; the calibration decision is the §9 rule).

Percentile convention (frozen): sorted ascending, linear interpolation at
position (n-1)*p; median = p50.
"""
import argparse
import json
import math
import os
import sys

# ---- frozen constants (v12 §19 / candidates.json) ----
STEP_M = 2.5
FAR_WAYPOINT_M = 8.0
CARRIER_SPEED_MS = 5.0
DECISION_DT = 0.5
SIM_DT = 0.1
SHOT_DRIVE_MAX_TICKS = 16
A_MAX = 8.0
A_BRAKE = 6.4
V_REVERSE = 0.5
MAX_TURN_RATE = 4.0
D_TURN = V_REVERSE * math.pi / MAX_TURN_RATE  # 0.392699...
SAME_TEAM_MIN_DIST_M = 2.2
SAME_TEAM_SWEPT_MIN_M = 2.14
SWEPT_LIGHT_SHARE = 0.12
ENTRY_EPS = 1e-9
CAP_EPS = 1e-6
EPS_SEP_X = 0.80
R1_DECISION_MAX = 0.10
R1_CUMULATIVE_MAX = 0.30
SS_MEDIAN_BAND = (0.95, 1.00)
SS_P10_MIN = 0.90
SS_P99_MAX = 1.052
ARRIVE_RADIUS_M = 1.0
ENTRY_TOL = {"A_prime": 0.25, "C_prime": 1.0, "B_prime": 0.25}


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


def median(vals):
    return pct(vals, 0.5)


def is_movement(d):
    return bool(d.get("movement")) and bool(d.get("has_end"))


def movement(drive):
    return [d for d in drive.get("decisions", []) if is_movement(d)]


def entry_tol(candidate):
    return ENTRY_TOL.get(candidate, 0.25)


def angle_eq(a, b, eps=1e-9):
    if not (math.isfinite(a) and math.isfinite(b)):
        return False
    d = math.atan2(math.sin(a - b), math.cos(a - b))
    return abs(d) <= eps


def check_heading(d):
    """Bit-replay heading check (v12 §8.1). Returns list of failures."""
    fails = []
    for tag in ("start", "post"):
        vx = d.get(f"v_{tag}_x")
        vy = d.get(f"v_{tag}_y")
        h = d.get(f"heading_{tag}")
        if vx is None or vy is None or h is None:
            continue
        if math.hypot(vx, vy) > 1e-9:
            if not angle_eq(h, math.atan2(vy, vx)):
                fails.append(f"heading_{tag}_not_atan2")
    return fails


def classify_transient(drive):
    """Return (runs, transient_decisions, steady_decisions).

    A transient run starts at the first movement decision with u_start <= 0, or
    at a zero-crossing decision (u_start > 0 and u_post < 0), and ends at the
    first decision whose u_post >= 0.
    """
    runs = []
    run = None
    for d in movement(drive):
        u0 = d.get("dir", 0.0) * d.get("v_start_x", 0.0)
        u1 = d.get("dir", 0.0) * d.get("v_post_x", 0.0)
        starts = u0 <= 0.0
        crossing = u0 > 0.0 and u1 < 0.0
        if run is None and (starts or crossing):
            run = []
        if run is not None:
            run.append(d)
            if u1 >= 0.0:
                runs.append(run)
                run = None
    if run is not None:
        runs.append(run)
    transient = [d for r in runs for d in r]
    steady = [d for d in movement(drive) if d not in transient]
    return runs, transient, steady


def gate1(drives):
    out = {"fails": [], "runs": 0, "transient": 0, "steady": 0,
           "first_decision_transient": 0, "zero_crossing": 0,
           "high_lateral": 0, "run_sum_fails": 0, "last_u_post_fails": 0,
           "heading_fails": 0, "null_sep": 0}
    for dr in drives:
        runs, tr, st = classify_transient(dr)
        out["transient"] += len(tr)
        out["steady"] += len(st)
        out["runs"] += len(runs)
        movs = movement(dr)
        if movs:
            d0 = movs[0]
            if d0.get("dir", 0.0) * d0.get("v_start_x", 0.0) <= 0.0:
                out["first_decision_transient"] += 1
        for d in movs:
            u0 = d.get("dir", 0.0) * d.get("v_start_x", 0.0)
            u1 = d.get("dir", 0.0) * d.get("v_post_x", 0.0)
            if u0 > 0.0 and u1 < 0.0:
                out["zero_crossing"] += 1
            if not d.get("report", {}) or not d["report"].get("sep_dx_internal_recorded"):
                out["null_sep"] += 1
                continue
            sep = d.get("sep_dx_internal", 0.0)
            actual = d.get("actual_dx", 0.0)
            diff = actual - sep
            if d in tr:
                sp0 = math.hypot(d.get("v_start_x", 0.0), d.get("v_start_y", 0.0))
                sp1 = math.hypot(d.get("v_post_x", 0.0), d.get("v_post_y", 0.0))
                d_brake = max(abs(u0) * sp0, abs(u1) * sp1) / (2.0 * A_BRAKE)
                d_rev = d_brake + D_TURN
                if diff < -d_rev:
                    out["fails"].append(f"g1_transient:{dr['seed']}:{dr['drive_id']}:{d['decision_idx']}")
                if abs(d.get("v_post_y", 0.0)) >= 1.0:
                    out["high_lateral"] += 1
            else:
                if diff < -0.05:
                    out["fails"].append(f"g1_steady:{dr['seed']}:{dr['drive_id']}:{d['decision_idx']}")
            fails = check_heading(d)
            if fails:
                out["heading_fails"] += 1
                out["fails"].extend(f"g1_{x}:{dr['seed']}:{dr['drive_id']}:{d['decision_idx']}" for x in fails)
        for run in runs:
            total = 0.0
            bound = 0.0
            for d in run:
                sep = d.get("sep_dx_internal", 0.0)
                total += d.get("actual_dx", 0.0) - sep
                u0 = d.get("dir", 0.0) * d.get("v_start_x", 0.0)
                u1 = d.get("dir", 0.0) * d.get("v_post_x", 0.0)
                sp0 = math.hypot(d.get("v_start_x", 0.0), d.get("v_start_y", 0.0))
                sp1 = math.hypot(d.get("v_post_x", 0.0), d.get("v_post_y", 0.0))
                bound += max(abs(u0) * sp0, abs(u1) * sp1) / (2.0 * A_BRAKE) + D_TURN
            if total < -bound:
                out["run_sum_fails"] += 1
                out["fails"].append(f"g1_run_sum:{dr['seed']}:{dr['drive_id']}")
        if movs:
            last = movs[-1]
            if last.get("dir", 0.0) * last.get("v_post_x", 0.0) < 0.0:
                out["last_u_post_fails"] += 1
                out["fails"].append(f"g1_last_u_post:{dr['seed']}:{dr['drive_id']}")
    out["pass"] = not out["fails"]
    out["stop"] = out["null_sep"] > 0
    return out


def gate2(drives, candidate):
    out = {"fails": [], "null_sep": 0, "checked": 0, "max_abs_internal": 0.0,
           "max_consistency": 0.0}
    for dr in drives:
        for d in movement(dr):
            rep = d.get("report") or {}
            if not rep.get("sep_dx_internal_recorded"):
                out["null_sep"] += 1
                continue
            out["checked"] += 1
            internal = d["sep_dx_internal"]
            out["max_abs_internal"] = max(out["max_abs_internal"], abs(internal))
            if abs(internal) > EPS_SEP_X:
                out["fails"].append(f"g2_budget:{dr['seed']}:{dr['drive_id']}:{d['decision_idx']}")
            planned_dx = d["planned_dx"]
            consistency = abs((d["actual_dx"] - planned_dx) - internal)
            out["max_consistency"] = max(out["max_consistency"], consistency)
            if consistency > 1e-6:
                out["fails"].append(f"g2_consistency:{dr['seed']}:{dr['drive_id']}:{d['decision_idx']}")
    out["pass"] = not out["fails"]
    out["stop"] = out["null_sep"] > 0
    return out


def gate3_drive(dr):
    movs = movement(dr)
    if not movs:
        return []
    cap = any(d.get("cap_reached") for d in movs)
    first_cap = None
    if cap:
        for d in movs:
            if d.get("cap_reached"):
                first_cap = d["decision_idx"]
                break
    tol = entry_tol(dr.get("candidate"))
    out = []
    for i, d in enumerate(movs):
        if i == 0:
            continue
        if d.get("rem", 0.0) <= 2.0 * ARRIVE_RADIUS_M + tol:
            continue
        if cap and first_cap is not None and d["decision_idx"] <= first_cap:
            continue
        u0 = d.get("dir", 0.0) * d.get("v_start_x", 0.0)
        if abs(u0) > CARRIER_SPEED_MS + CAP_EPS:
            continue
        out.append(d["planned_dx"] / (CARRIER_SPEED_MS * DECISION_DT))
    return out


def gate3(drives, candidate):
    ss = []
    for dr in drives:
        ss.extend(gate3_drive(dr))
    n = len(ss)
    res = {
        "n": n, "median": median(ss), "p10": pct(ss, 0.10), "p99": pct(ss, 0.99),
        "fails": [],
    }
    if n < 10:
        res["fails"].append("g3_sample_floor")
    if not (SS_MEDIAN_BAND[0] <= res["median"] <= SS_MEDIAN_BAND[1]):
        res["fails"].append("g3_median")
    if not (res["p10"] >= SS_P10_MIN):
        res["fails"].append("g3_p10")
    if not (res["p99"] <= SS_P99_MAX):
        res["fails"].append("g3_p99")
    res["pass"] = not res["fails"]
    return res


def gate4(drives):
    out = {"fails": [], "checked": 0, "unreachable": 0}
    for dr in drives:
        if not dr.get("entry"):
            continue
        if dr.get("unreachable"):
            out["unreachable"] += 1
            continue
        out["checked"] += 1
        if dr.get("entry_by_ticks") and not dr.get("entry_by_distance"):
            if dr.get("entry_dist", float("inf")) <= dr.get("target_dist", 0.0) + entry_tol(dr.get("candidate")) + ENTRY_EPS:
                out["fails"].append(f"g4_ticks_before_distance:{dr['seed']}:{dr['drive_id']}")
        backward = dr.get("backward_push_sum", 0.0)
        tol = int(math.ceil(backward / (CARRIER_SPEED_MS * DECISION_DT))) if backward > 0 else 0
        if dr.get("exhausted"):
            out["fails"].append(f"g4_exhausted:{dr['seed']}:{dr['drive_id']}")
            continue
        if dr["entry_decision_index"] > dr["ref_entry_index"] + tol:
            out["fails"].append(f"g4_index:{dr['seed']}:{dr['drive_id']}")
        if abs(dr.get("entry_u", 0.0)) < CARRIER_SPEED_MS:
            deficit = dr.get("deficit_at_reference_entry", 0.0)
            if dr["entry_dist"] - dr["ref_entry_dist"] > min(backward, deficit) + ENTRY_EPS:
                out["fails"].append(f"g4_distance:{dr['seed']}:{dr['drive_id']}")
    out["pass"] = not out["fails"]
    return out


def gate5(drives, candidate):
    tol = entry_tol(candidate)
    out = {"p5a_checked": 0, "p5a_fails": [], "p5b_checked": 0, "p5b_fails": [],
           "exhaustion": 0, "pass": True, "fails": []}
    for dr in drives:
        if not dr.get("entry"):
            continue
        if dr.get("exhausted"):
            out["exhaustion"] += 1
            continue
        movs = movement(dr)
        td = dr["target_dist"]
        if movs:
            out["p5a_checked"] += 1
            lo = td - STEP_M
            hi = td + tol + ENTRY_EPS
            if not (lo <= dr["entry_dist"] <= hi):
                out["p5a_fails"].append(f"g5a_band:{dr['seed']}:{dr['drive_id']}")
        else:
            out["p5b_checked"] += 1
            if dr["entry_dist"] > td + tol + ENTRY_EPS:
                out["p5b_fails"].append(f"g5b_upper:{dr['seed']}:{dr['drive_id']}")
    if out["p5a_checked"] < 10:
        out["fails"].append("g5a_floor")
    if out["p5b_checked"] < 10:
        out["fails"].append("g5b_floor")
    out["fails"].extend(out["p5a_fails"])
    out["fails"].extend(out["p5b_fails"])
    out["pass"] = not out["fails"]
    return out


def gate8(drives, protection):
    out = {"fails": [], "max_decision_r1": 0.0, "max_cumulative_r1": 0.0,
           "natural_contacts": 0, "min_swept": float("inf"),
           "min_endpoint_margin": float("inf"), "shares": [],
           "fallback_0_5": 0, "restore_detected": 0}
    for dr in drives:
        cum = dr.get("cumulative_r1_abs", 0.0)
        end = dr.get("end_r1_drift", 0.0)
        out["max_cumulative_r1"] = max(out["max_cumulative_r1"], cum, end)
        if cum > R1_CUMULATIVE_MAX or end > R1_CUMULATIVE_MAX:
            out["fails"].append(f"g8_cumulative:{dr['seed']}:{dr['drive_id']}")
        for d in movement(dr):
            r1 = d.get("r1_total", 0.0)
            out["max_decision_r1"] = max(out["max_decision_r1"], abs(r1))
            if abs(r1) > R1_DECISION_MAX:
                out["fails"].append(f"g8_decision:{dr['seed']}:{dr['drive_id']}:{d['decision_idx']}")
            if abs(d.get("sep_push_y_pre_exemption", 0.0)) > 1e-9:
                out["natural_contacts"] += 1
            if math.isfinite(d.get("min_swept_separation_m", float("inf"))):
                out["min_swept"] = min(out["min_swept"], d["min_swept_separation_m"])
            if math.isfinite(d.get("endpoint_min_margin", float("inf"))):
                out["min_endpoint_margin"] = min(out["min_endpoint_margin"], d["endpoint_min_margin"])
            if d.get("swept_light"):
                out["shares"].append(d.get("swept_share", 0.0))
                if d.get("swept_fallback"):
                    out["fallback_0_5"] += 1
            if d.get("reported_y") != d.get("raw_actual_end_y"):
                out["restore_detected"] += 1
                out["fails"].append(f"g8_reported_y:{dr['seed']}:{dr['drive_id']}:{d['decision_idx']}")
            if abs(d.get("r1_total", 0.0) - (d.get("raw_actual_end_y", 0.0) - d.get("start_y", 0.0))) > 1e-9:
                out["fails"].append(f"g8_r1_operator:{dr['seed']}:{dr['drive_id']}:{d['decision_idx']}")
    if protection:
        if out["min_swept"] < SAME_TEAM_SWEPT_MIN_M:
            out["fails"].append("g8_min_swept")
        if out["min_endpoint_margin"] < -1e-9:
            out["fails"].append("g8_endpoint")
    out["pass"] = not out["fails"]
    return out


def anti_vacuity(drives):
    contacts = 0
    for dr in drives:
        contacts += sum(
            1 for d in movement(dr)
            if abs(d.get("sep_push_y_pre_exemption", 0.0)) > 1e-9
        )
    transient = 0
    steady = 0
    first_tr = 0
    zero_cross = 0
    high_lat = 0
    for dr in drives:
        runs, tr, st = classify_transient(dr)
        transient += len(tr)
        steady += len(st)
        movs = movement(dr)
        if movs and movs[0].get("dir", 0.0) * movs[0].get("v_start_x", 0.0) <= 0.0:
            first_tr += 1
        for d in movs:
            u0 = d.get("dir", 0.0) * d.get("v_start_x", 0.0)
            u1 = d.get("dir", 0.0) * d.get("v_post_x", 0.0)
            if u0 > 0.0 and u1 < 0.0:
                zero_cross += 1
            if d in tr and abs(d.get("v_post_y", 0.0)) >= 1.0:
                high_lat += 1
    reachable = sum(1 for dr in drives if not dr.get("unreachable"))
    cap_drives = sum(
        1 for dr in drives if any(d.get("cap_reached") for d in movement(dr))
    )
    open_play = sum(1 for dr in drives if dr.get("origin") == "open_play")
    pass_caught = sum(1 for dr in drives if dr.get("origin") == "pass_caught")
    long_rem = sum(1 for dr in drives if dr.get("start_rem", 0.0) > 20.0)
    p5a = sum(
        1 for dr in drives
        if dr.get("entry") and not dr.get("exhausted") and movement(dr)
    )
    p5b = sum(
        1 for dr in drives
        if dr.get("entry") and not dr.get("exhausted") and not movement(dr)
    )
    total_drives = len(drives)
    floors = {
        "p5a": (p5a, 10), "p5b": (p5b, 10),
        "transient": (transient, 10), "steady": (steady, 10),
        "reachable": (reachable, 10), "natural_contacts": (contacts, 10),
        "cap_drives": (cap_drives, 1),
        "first_decision_transient": (first_tr, 1),
        "zero_crossing": (zero_cross, 1),
        "high_lateral_reversal": (high_lat, 1),
        "open_play": (open_play, 1), "pass_caught": (pass_caught, 1),
    }
    fails = [k for k, (v, f) in floors.items() if v < f]
    long_share = (long_rem / total_drives) if total_drives else 0.0
    if long_share < 0.10:
        fails.append("long_rem_share")
    return {"floors": {k: {"value": v, "floor": f} for k, (v, f) in floors.items()},
            "long_rem_share": long_share, "fails": fails, "pass": not fails}


def calibration_metrics(seed_docs):
    movement_decisions = [d for doc in seed_docs for dr in doc["drives"] for d in movement(dr)]
    drives = [dr for doc in seed_docs for dr in doc["drives"]]
    max_dec = max((abs(d.get("r1_total", 0.0)) for d in movement_decisions), default=0.0)
    max_cum = max(
        (max(dr.get("cumulative_r1_abs", 0.0), dr.get("end_r1_drift", 0.0)) for dr in drives),
        default=0.0,
    )
    contacts = sum(
        1 for d in movement_decisions
        if abs(d.get("sep_push_y_pre_exemption", 0.0)) > 1e-9
    )
    swept = [d["min_swept_separation_m"] for d in movement_decisions
             if math.isfinite(d.get("min_swept_separation_m", float("inf")))]
    endpoint = [d["endpoint_min_margin"] for d in movement_decisions
                if math.isfinite(d.get("endpoint_min_margin", float("inf")))]
    proj = sum(d.get("proj_triggers", 0) for d in movement_decisions)
    sep_inf = sum(d.get("sep_infeasible", 0) for d in movement_decisions)
    min_margin = min(
        (d.get("min_margin", float("inf")) for d in movement_decisions),
        default=float("inf"),
    )
    null_sep = sum(
        1 for d in movement_decisions
        if not (d.get("report") or {}).get("sep_dx_internal_recorded")
    )
    zero_checks = 0
    zero_viol = 0
    for d in movement_decisions:
        zero_checks += 1
        if not d.get("zero_rng_ok"):
            zero_viol += 1
    for doc in seed_docs:
        for chk in doc.get("entry_checks", []):
            zero_checks += 1
            if not chk.get("zero_rng_ok"):
                zero_viol += 1
        for w in doc.get("windows", []):
            if w.get("segment_ran"):
                zero_checks += 1
                if not w.get("zero_rng_ok"):
                    zero_viol += 1
    shares = [d.get("swept_share", 0.0) for d in movement_decisions if d.get("swept_light")]
    fallback = sum(1 for d in movement_decisions if d.get("swept_fallback"))
    return {
        "seeds": len(seed_docs),
        "drives": len(drives),
        "movement_decisions": len(movement_decisions),
        "max_decision_r1": max_dec,
        "max_cumulative_r1": max_cum,
        "natural_contacts": contacts,
        "min_swept": min(swept) if swept else float("nan"),
        "min_endpoint_margin": min(endpoint) if endpoint else float("nan"),
        "projection_triggers": proj,
        "constraint_infeasible": sep_inf,
        "min_separation_margin": min_margin,
        "sep_dx_internal_null": null_sep,
        "zero_rng_checks": zero_checks,
        "zero_rng_violations": zero_viol,
        "swept_shares": sorted(set(shares)),
        "swept_fallback_0_5_decisions": fallback,
    }


def protection_decision(calib_by_candidate):
    """v12 §9 frozen decision order (pre-selection, no PROXY)."""
    reasons = []
    local_fail = False
    r1_fail = False
    for cand, m in calib_by_candidate.items():
        if m["projection_triggers"] > 0:
            local_fail = True
            reasons.append(f"{cand}:proj>0")
        if m["constraint_infeasible"] > 0:
            local_fail = True
            reasons.append(f"{cand}:sep_inf>0")
        if not math.isnan(m["min_separation_margin"]) and m["min_separation_margin"] <= -1e-9:
            local_fail = True
            reasons.append(f"{cand}:min<=-1e-9")
        if m["sep_dx_internal_null"] > 0:
            return {"mode": "STOP", "reasons": [f"{cand}:sep_dx_internal_null"]}
        if m["max_decision_r1"] > R1_DECISION_MAX:
            r1_fail = True
            reasons.append(f"{cand}:per_decision_r1>{R1_DECISION_MAX}")
        if m["max_cumulative_r1"] > R1_CUMULATIVE_MAX:
            r1_fail = True
            reasons.append(f"{cand}:cumulative_end_r1>{R1_CUMULATIVE_MAX}")
    if local_fail:
        return {"mode": "on", "reasons": reasons, "basis": "local_separation"}
    if r1_fail:
        return {"mode": "on", "reasons": reasons, "basis": "r1_total"}
    return {"mode": "off", "reasons": reasons, "basis": "clean"}


def post_exemption_check(calib_by_candidate):
    fails = []
    for cand, m in calib_by_candidate.items():
        if m["max_decision_r1"] > R1_DECISION_MAX:
            fails.append(f"{cand}:post_exemption_per_decision")
        if m["max_cumulative_r1"] > R1_CUMULATIVE_MAX:
            fails.append(f"{cand}:post_exemption_cumulative")
        if m["projection_triggers"] > 0 or m["constraint_infeasible"] > 0:
            fails.append(f"{cand}:post_exemption_local_separation")
        if m["swept_fallback_0_5_decisions"] > 0:
            fails.append(f"{cand}:swept_0_5_fallback_observed")
        if not math.isnan(m["min_swept"]) and m["min_swept"] < SAME_TEAM_SWEPT_MIN_M:
            fails.append(f"{cand}:min_swept<2.14")
        if not math.isnan(m["min_endpoint_margin"]) and m["min_endpoint_margin"] < -1e-9:
            fails.append(f"{cand}:endpoint<2.2")
    return {"pass": not fails, "fails": fails}


def load_raw(raw_root, candidate, seeds):
    docs = []
    for seed in seeds:
        path = os.path.join(raw_root, candidate, f"seed-{seed}.json")
        if not os.path.exists(path):
            raise SystemExit(f"missing raw: {path}")
        docs.append(json.load(open(path, encoding="utf-8")))
    return docs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--raw", required=True, help="raw JSON root (raw/<candidate>/seed-<seed>.json)")
    ap.add_argument("--candidates", required=True)
    ap.add_argument("--seeds", required=True, help="start:end inclusive")
    ap.add_argument("--mode", choices=["calibration", "selection"], required=True)
    ap.add_argument("--protection", choices=["on", "off"], default="off")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    lo, hi = [int(x) for x in args.seeds.split(":")]
    seeds = list(range(lo, hi + 1))
    cands = [c.strip() for c in args.candidates.split(",") if c.strip()]
    result = {"mode": args.mode, "protection": args.protection,
              "seeds": seeds, "candidates": {}, "stop": []}
    per_candidate = {}
    for cand in cands:
        docs = load_raw(args.raw, cand, seeds)
        drives = [dr for doc in docs for dr in doc["drives"]]
        metrics = calibration_metrics(docs)
        av = anti_vacuity(drives)
        g1 = gate1(drives)
        g2 = gate2(drives, cand)
        g3 = gate3(drives, cand)
        g4 = gate4(drives)
        g5 = gate5(drives, cand)
        g8 = gate8(drives, args.protection == "on")
        per_candidate[cand] = metrics
        entry = {
            "metrics": metrics,
            "anti_vacuity": av,
            "gates": {"g1": g1, "g2": g2, "g3": g3, "g4": g4, "g5": g5, "g8": g8},
        }
        result["candidates"][cand] = entry
        if metrics["zero_rng_violations"] > 0:
            result["stop"].append(f"{cand}:zero_rng")
        if metrics["sep_dx_internal_null"] > 0:
            result["stop"].append(f"{cand}:sep_dx_internal_null")
        if args.mode == "calibration" and not av["pass"]:
            result["stop"].append(f"{cand}:anti_vacuity_floors")
    if args.mode == "calibration":
        decision = protection_decision(per_candidate)
        result["protection_decision"] = decision
        if decision["mode"] == "STOP":
            result["stop"].append("protection_decision_STOP")
        if args.protection == "on":
            post = post_exemption_check(per_candidate)
            result["post_exemption"] = post
            if not post["pass"]:
                result["stop"].append("post_exemption_STOP")
        else:
            result["post_exemption"] = None
    else:
        # Selection: A' then C'; B' must fail gate 3 measurably.
        order = [c for c in ["A_prime", "C_prime"] if c in result["candidates"]]
        for cand in order:
            g = result["candidates"][cand]["gates"]
            for key in ("g1", "g2", "g3", "g4", "g5", "g8"):
                if g[key].get("stop"):
                    result["stop"].append(f"{cand}:{key}_STOP")
                elif not g[key].get("pass"):
                    result["stop"].append(f"{cand}:{key}_fail")
            if not result["candidates"][cand]["anti_vacuity"]["pass"]:
                result["stop"].append(f"{cand}:anti_vacuity")
        if "B_prime" in result["candidates"]:
            b3 = result["candidates"]["B_prime"]["gates"]["g3"]
            if b3["pass"] or not (b3["median"] < 0.90):
                result["stop"].append("B_prime_did_not_fail_gate3")
    result["stop"] = sorted(set(result["stop"]))
    result["ok"] = not result["stop"]
    text = json.dumps(result, indent=2, sort_keys=True, allow_nan=True)
    with open(args.out, "w", encoding="utf-8") as fh:
        fh.write(text + "\n")
    print(text)
    return 0 if result["ok"] else 3


if __name__ == "__main__":
    sys.exit(main())
