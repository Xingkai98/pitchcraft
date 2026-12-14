#!/usr/bin/env python3
"""S7b-0c v15.1 analyzer and gates (frozen; ANALYZER_SHA256 = GATES_SHA256).

Reads `PROBE_ROOT/raw/<candidate>/seed-<seed>.json` (produced by `build_raw.py`
from `S7B0C_RAW` lines) and writes `PROBE_ROOT/analysis.json`.

v15.1 implementation pins:
- G3 operator is `planned_dx / (CARRIER_SPEED_MS * DECISION_DT)` = planned_dx/2.5,
  with first-movement / first-cap / high-start / exhaustion exclusions; the v12
  no-exclusion proxies are A' n=147 p10=1.000 p99=1.000 and C' n=210
  p10=0.973668 p99=1.000 (verified by selftest against v12 raw).
- P5b (`!movement && entry && !exhausted`) has no movement endpoint; end shot-y
  is 0 by definition and must not STOP. G8.1/G8.2/G8.5 end gates apply only to
  completed drives.
- G8.6 local invariants: endpoint >= 2.2, 0.5 s swept >= 2.14, proj=0,
  sep_inf=0, min margin > -1e-9; sep_dx_internal null/recorded=false is STOP.
- S1 stop-line 18: pair infeasible, unpaired prediction_clipped, 0.5 fallback,
  or real 0.12 absent at the window aggregate => STOP.
- Stage scope: pilot G1/G2/G4/G5 report-only; calibration diagnostics only;
  selection hard. G8/G3/S1/floors/vacuity STOP at calibration and selection.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import sys

A_BRAKE = 6.4
A_LAT = 6.5
A_MAX = 8.0
SIM_DT = 0.1
DECISION_DT = 0.5
CARRIER_SPEED_MS = 5.0
CAP_EPS = 1e-6
KIN_EPS = 1e-9
V_EPS = 1e-3
ALIGN_THRESH = 0.15
CARRIER_Y_CAP_M = 0.10
CARRIER_Y_CAP_STEP_M = 0.02
CARRIER_SHARE = 0.12
END_SHOT_Y_MAX = 0.30
NO_SEP_END_MAX = 0.25
SEP_PUSH_Y_GUARD = 0.80
MAX_ABS_Y_MAX = 0.60
G3_BAND = 4.203125
G3_P10_MIN = 0.90
G3_P99_MAX = 1.052
G3_MEDIAN_BAND = (0.95, 1.00)
SAME_TEAM_MIN_DIST_M = 2.2
SAME_TEAM_SWEPT_MIN_M = 2.14
D_TURN = math.pi * 0.5 / 4.0  # 0.392699
ENTRY_TOL = 0.25

# v15.1 gate-of-record proxies (v12 raw, no align exclusion, band 4.203125).
PROXY_GATE_OF_RECORD = {
    "A_prime": {"n": 147, "median": 1.000, "p10": 1.000, "p99": 1.000},
    "C_prime": {"n": 210, "median": 1.000, "p10": 0.973668, "p99": 1.000},
}

CANDIDATE_PRECISION = {
    "A_prime": True,
    "C_prime": True,
    "B_prime": True,
    "A1": True,
    "A2": True,
    "A3_alone": True,
}


def c1_precision_ok(candidate):
    return CANDIDATE_PRECISION.get(candidate) is True and ENTRY_TOL == 0.25


def c1_precision_false_mutation(candidate):
    return CANDIDATE_PRECISION.get(candidate) is False


STAGE_RANGES = (
    ("pilot", 6881, 6883),
    ("calibration", 6801, 6840),
    ("sentinel", 6880, 6880),
    ("selection", 6901, 6940),
    ("extension", 6941, 6980),
    ("terminal", 7001, 7200),
)


def stage_of(seed):
    for name, lo, hi in STAGE_RANGES:
        if lo <= int(seed) <= hi:
            return name
    return "other"


def pct(vals, p):
    if not vals:
        return float("nan")
    s = sorted(vals)
    k = (len(s) - 1) * p
    lo = int(math.floor(k))
    hi = int(math.ceil(k))
    if lo == hi:
        return s[lo]
    return s[lo] + (s[hi] - s[lo]) * (k - lo)


def median(vals):
    return pct(vals, 0.5)


def finite(v):
    return isinstance(v, (int, float)) and math.isfinite(float(v))


def movement(dr):
    # v15.1: movement decisions are never removed from the population; a missing
    # endpoint is STOP evidence (anti_vacuity / gate8), not a silent filter.
    return [d for d in dr.get("decisions", []) if d.get("movement")]


def has_end(d):
    return d.get("has_end") is True


def angle_eq(a, b, eps=1e-9):
    if not finite(a) or not finite(b):
        return False
    d = math.atan2(math.sin(a - b), math.cos(a - b))
    return abs(d) <= eps


def check_heading(d):
    fails = []
    for tag in ("start", "post"):
        vx = d.get(f"v0x" if tag == "start" else "v1x")
        vy = d.get(f"v0y" if tag == "start" else "v1y")
        h = d.get(f"heading_{tag}")
        if not finite(vx) or not finite(vy) or not finite(h):
            fails.append(f"heading_{tag}_missing")
            continue
        if math.hypot(vx, vy) > V_EPS:
            if not angle_eq(h, math.atan2(vy, vx)):
                fails.append(f"heading_{tag}_not_atan2")
    return fails


def k_i(offset_i, theta_err_i, u0_i, v0y_i, brake=A_BRAKE, include_offset=True,
        include_h=True):
    h_i = 0.0
    if include_h:
        h_i = max(0.0, abs(u0_i) * SIM_DT * abs(theta_err_i) - abs(v0y_i) * SIM_DT)
    k = max(0.10, (v0y_i * v0y_i) / (2.0 * brake))
    if include_offset:
        k += abs(offset_i)
    return k + h_i + KIN_EPS


def joint_ok(kin_dy, sep_push_y, k):
    return abs(kin_dy) + abs(sep_push_y) <= k + CARRIER_Y_CAP_M + KIN_EPS


def gate8_decision(dec):
    """G8.3/G8.4/G8.6 for one movement decision (three distinct fields)."""
    checks = {}
    kin = dec.get("kin_dy")
    sep = dec.get("sep_push_y")
    agg = dec.get("carrier_y_aggregate_m")
    k = k_i(dec.get("offset_i", 0.0), dec.get("theta_err_i", 0.0),
            dec.get("dir", 1.0) * dec.get("v0x", 0.0), dec.get("v0y", 0.0))
    checks["kin"] = finite(kin) and abs(kin) <= k + 1e-9
    checks["sep_recorded"] = finite(sep)
    checks["carrier_aggregate"] = finite(agg) and abs(agg) <= CARRIER_Y_CAP_M + KIN_EPS
    checks["sep_guard"] = finite(sep) and abs(sep) <= SEP_PUSH_Y_GUARD
    checks["joint"] = (finite(kin) and finite(sep)
                       and joint_ok(kin, sep, k))
    # G8.6 local invariants (per decision/segment).
    ep = dec.get("endpoint_min_margin_m", dec.get("endpoint_min_margin"))
    swept = dec.get("min_swept")
    min_margin = dec.get("min_separation_margin_m")
    checks["endpoint"] = finite(ep) and ep >= -1e-9
    checks["swept_0_5"] = finite(swept) and swept >= SAME_TEAM_SWEPT_MIN_M - 1e-9
    checks["projection"] = dec.get("projection_triggers") == 0
    checks["sep_infeasible"] = dec.get("constraint_infeasible_count") == 0
    checks["min_margin"] = finite(min_margin) and min_margin > -1e-9
    checks["sep_dx_recorded"] = dec.get("sep_dx_internal_recorded") is True
    checks["endpoint_recorded"] = has_end(dec)
    return checks


def gate8_drive(dr):
    movs = movement(dr)
    end_checks = [gate8_decision(d) for d in movs]
    y_entry = dr.get("y_entry")
    if movs:
        last = movs[-1].get("raw_actual_end_y")
        end_shot_y = (last - y_entry) if finite(last) and finite(y_entry) else None
        max_abs_y = max((abs(d["raw_actual_end_y"] - y_entry)
                         for d in movs if finite(d.get("raw_actual_end_y"))), default=0.0)
    else:
        # P5b: no movement endpoint; entry y == y_entry by definition.
        end_shot_y = 0.0
        max_abs_y = 0.0
    no_sep_end = dr.get("no_sep_end")
    completed = bool(dr.get("complete", True))
    # Window endpoint evidence (hold/expiry/shared Window segment).
    windows = dr.get("window_docs", []) or []
    win_fails = []
    win_max_abs = 0.0
    win_end_y = None
    for w in windows:
        if not w.get("segment_ran", False):
            continue
        py = w.get("projection_triggers")
        ci = w.get("constraint_infeasible_count")
        ep = w.get("endpoint_min_margin")
        swept = w.get("min_swept")
        margin = w.get("min_margin")
        cy = w.get("carrier_end_y")
        if py != 0:
            win_fails.append("Window G8.6 projection_triggers")
        if ci != 0:
            win_fails.append("Window G8.6 constraint_infeasible_count")
        if not finite(ep) or ep < -1e-9:
            win_fails.append("Window G8.6 endpoint<2.2")
        if not finite(swept) or swept < SAME_TEAM_SWEPT_MIN_M - 1e-9:
            win_fails.append("Window G8.6 swept<2.14")
        if not finite(margin) or margin <= -1e-9:
            win_fails.append("Window G8.6 min margin")
        agg = w.get("carrier_y_aggregate_m")
        if not finite(agg) or abs(agg) > CARRIER_Y_CAP_M + KIN_EPS:
            win_fails.append("Window G8.4 carrier aggregate")
        if w.get("pair_infeasible"):
            win_fails.append("Window S1 pair_infeasible")
        if finite(cy) and finite(y_entry):
            win_max_abs = max(win_max_abs, abs(cy - y_entry))
            win_end_y = cy
    if windows:
        max_abs_y = max(max_abs_y, win_max_abs)
        # The final emitted Window endpoint is the last segment_ran Window record,
        # regardless of a later cleared shot/tackle record (which has no endpoint
        # evidence and must not fall back to the last movement endpoint).
        if finite(win_end_y) and finite(y_entry):
            end_shot_y = win_end_y - y_entry
    return {
        "completed": completed,
        "p5b": (not movs) and bool(dr.get("entry")) and not bool(dr.get("exhausted")),
        "end_shot_y": end_shot_y,
        "no_sep_end": no_sep_end,
        "max_abs_y": max_abs_y,
        "end_ok": (not completed) or (finite(end_shot_y) and abs(end_shot_y) <= END_SHOT_Y_MAX),
        "no_sep_ok": (not completed) or (finite(no_sep_end) and abs(no_sep_end) <= NO_SEP_END_MAX),
        "max_abs_y_ok": (not completed) or (finite(max_abs_y) and abs(max_abs_y) <= MAX_ABS_Y_MAX),
        "decisions": end_checks,
        "window_fails": win_fails,
        "all_decision_ok": all(all(c for c in x.values()) for x in end_checks)
        and not win_fails,
    }


def gate8(drives):
    fails = []
    for dr in drives:
        g = gate8_drive(dr)
        if not g["end_ok"]:
            fails.append(f"G8.1 end_shot_y={g['end_shot_y']} >0.30")
        if not g["no_sep_ok"]:
            fails.append(f"G8.2 no_sep_end={g['no_sep_end']} >0.25")
        if not g["max_abs_y_ok"]:
            fails.append(f"G8.5 max_abs_y={g['max_abs_y']} >0.60")
        if not g["all_decision_ok"]:
            fails.extend(g.get("window_fails", []))
            for d, c in zip(movement(dr), g["decisions"]):
                bad = [k for k, v in c.items() if not v]
                if bad:
                    fails.append(f"G8 decision {d.get('decision_idx')}: {','.join(bad)}")
    return {"pass": not fails, "fails": fails}


def classify_transient(dr):
    mov = movement(dr)
    transient = set()
    runs = []
    run = None
    for d in mov:
        u0 = d.get("dir", 0.0) * d.get("v0x", 0.0)
        u1 = d.get("dir", 0.0) * d.get("v1x", 0.0)
        starts = u0 <= 0.0
        crossing = u0 > 0.0 and u1 < 0.0
        if run is None and (starts or crossing):
            run = []
        if run is not None:
            run.append(d)
            transient.add(id(d))
            if u1 >= 0.0:
                runs.append(run)
                run = None
    if run is not None:
        runs.append(run)
    return runs, [d for d in mov if id(d) in transient]


def gate1(drives):
    out = {"fails": [], "stop": False, "transient": 0, "steady": 0,
           "first_decision_transient": 0, "zero_crossing": 0,
           "high_lateral": 0, "run_sum_fails": 0, "last_u_post_fails": 0,
           "heading_fails": 0, "null_sep": 0}
    for dr in drives:
        runs, tr = classify_transient(dr)
        tr_ids = {id(d) for d in tr}
        mov = movement(dr)
        out["transient"] += len(tr)
        out["steady"] += len(mov) - len(tr)
        if mov and dr.get("dir", mov[0].get("dir", 1.0)) * mov[0].get("v0x", 0.0) <= 0.0:
            out["first_decision_transient"] += 1
        for d in mov:
            if not has_end(d):
                out["fails"].append("G1 movement decision missing endpoint")
                continue
            u0 = d.get("dir", 0.0) * d.get("v0x", 0.0)
            u1 = d.get("dir", 0.0) * d.get("v1x", 0.0)
            if u0 > 0.0 and u1 < 0.0:
                out["zero_crossing"] += 1
            if d.get("sep_dx_internal_recorded") is not True:
                out["null_sep"] += 1
                continue
            sep = d.get("sep_dx_internal")
            actual = d.get("actual_dx", 0.0)
            if not finite(sep):
                out["null_sep"] += 1
                continue
            diff = actual - sep
            sp0 = math.hypot(d.get("v0x", 0.0), d.get("v0y", 0.0))
            sp1 = math.hypot(d.get("v1x", 0.0), d.get("v1y", 0.0))
            d_brake = max(abs(u0) * sp0, abs(u1) * sp1) / (2.0 * A_BRAKE)
            d_rev = d_brake + D_TURN
            if id(d) in tr_ids:
                if diff < -d_rev:
                    out["fails"].append(f"G1 transient {dr.get('origin')}@{d.get('t')}")
                if abs(d.get("v1y", 0.0)) >= 1.0:
                    out["high_lateral"] += 1
            else:
                if diff < -0.05:
                    out["fails"].append(f"G1 steady {dr.get('origin')}@{d.get('t')}")
            fails = check_heading(d)
            if fails:
                out["heading_fails"] += 1
                out["fails"].extend(f"G1 {x}" for x in fails)
            if d.get("k_rev_used") is True:
                out["fails"].append("G1 K_REV used")
        for run in runs:
            total = 0.0
            bound = 0.0
            for d in run:
                sep = d.get("sep_dx_internal", 0.0)
                total += d.get("actual_dx", 0.0) - sep
                u0 = d.get("dir", 0.0) * d.get("v0x", 0.0)
                u1 = d.get("dir", 0.0) * d.get("v1x", 0.0)
                sp0 = math.hypot(d.get("v0x", 0.0), d.get("v0y", 0.0))
                sp1 = math.hypot(d.get("v1x", 0.0), d.get("v1y", 0.0))
                bound += max(abs(u0) * sp0, abs(u1) * sp1) / (2.0 * A_BRAKE) + D_TURN
            if total < -bound:
                out["run_sum_fails"] += 1
                out["fails"].append(f"G1 run_sum {dr.get('origin')}")
        if mov:
            last = mov[-1]
            if last.get("dir", 0.0) * last.get("v1x", 0.0) < 0.0:
                out["last_u_post_fails"] += 1
                out["fails"].append("G1 last u_post<0")
    out["stop"] = out["null_sep"] > 0
    out["pass"] = not out["fails"] and not out["stop"]
    return out


def gate2(drives):
    out = {"pass": False, "stop": False, "fails": [], "null_sep": 0,
           "checked": 0, "max_abs_internal": 0.0, "max_consistency": 0.0}
    for dr in drives:
        for d in movement(dr):
            if not has_end(d):
                out["fails"].append("G2 movement decision missing endpoint")
                continue
            if d.get("sep_dx_internal_recorded") is not True:
                out["null_sep"] += 1
                continue
            internal = d.get("sep_dx_internal")
            endpoint = d.get("sep_dx_endpoint")
            if not finite(internal):
                out["null_sep"] += 1
                continue
            out["checked"] += 1
            out["max_abs_internal"] = max(out["max_abs_internal"], abs(internal))
            if abs(internal) > SEP_PUSH_Y_GUARD:
                out["fails"].append(f"G2 budget abs={abs(internal)}")
            planned = d.get("planned_dx")
            actual = d.get("actual_dx")
            if not finite(planned) or not finite(actual):
                out["fails"].append("G2 consistency missing")
                continue
            consistency = abs((actual - planned) - internal)
            out["max_consistency"] = max(out["max_consistency"], consistency)
            if consistency > 1e-6:
                out["fails"].append(f"G2 internal != actual-planned ({consistency})")
            if not finite(endpoint):
                out["fails"].append("G2 endpoint missing")
            elif abs(endpoint - internal) > 1e-6:
                out["fails"].append("G2 endpoint != internal")
    out["stop"] = out["null_sep"] > 0
    out["pass"] = not out["fails"] and not out["stop"] and out["checked"] > 0
    return out


def _first_cap_index(mov):
    caps = [d.get("decision_idx") for d in mov if d.get("cap_reached")]
    return min(caps) if caps else None


def gate3_drive(dr):
    mov = movement(dr)
    if not mov:
        return []
    first_cap = _first_cap_index(mov)
    out = []
    for i, d in enumerate(mov):
        if i == 0:
            continue
        if not finite(d.get("rem")) or d["rem"] <= G3_BAND + 1e-12:
            continue
        if first_cap is not None and d.get("decision_idx", 0) <= first_cap:
            continue
        u0 = d.get("dir", 0.0) * d.get("v0x", 0.0)
        if abs(u0) > CARRIER_SPEED_MS + CAP_EPS:
            continue
        planned = d.get("planned_dx")
        if not finite(planned):
            continue
        out.append(planned / (CARRIER_SPEED_MS * DECISION_DT))
    return out


def gate3(drives, band=G3_BAND, exclude_align=False):
    vals = []
    excluded = []
    for dr in drives:
        for d in movement(dr):
            if not _g3_eligible(d, dr):
                continue
            planned = d.get("planned_dx")
            if not finite(planned):
                continue
            ratio = planned / (CARRIER_SPEED_MS * DECISION_DT)
            if exclude_align and d.get("align_active"):
                excluded.append(ratio)
            else:
                vals.append(ratio)
    n = len(vals)
    med = median(vals)
    p10 = pct(vals, 0.10)
    p99 = pct(vals, 0.99)
    ok = (n >= 10 and G3_MEDIAN_BAND[0] <= med <= G3_MEDIAN_BAND[1]
          and p10 >= G3_P10_MIN and p99 <= G3_P99_MAX)
    return {"pass": ok, "n": n, "median": med, "p10": p10, "p99": p99,
            "align_excluded_n": len(excluded),
            "align_excluded_p10": pct(excluded, 0.10) if excluded else None,
            "band": band, "exclude_align": exclude_align}


def _g3_eligible(d, dr):
    mov = movement(dr)
    if not mov:
        return False
    try:
        i = next(i for i, x in enumerate(mov) if x is d)
    except StopIteration:
        return False
    if i == 0:
        return False
    if not finite(d.get("rem")) or d["rem"] <= G3_BAND + 1e-12:
        return False
    first_cap = _first_cap_index(mov)
    if first_cap is not None and d.get("decision_idx", 0) <= first_cap:
        return False
    u0 = d.get("dir", 0.0) * d.get("v0x", 0.0)
    if abs(u0) > CARRIER_SPEED_MS + CAP_EPS:
        return False
    # v12 population excludes the entry/exhaustion decision itself, not the
    # whole exhausted drive; decision-level eligibility is handled above.
    return True


def gate3_v12_raw(raw_dir, candidate):
    """Proxy recomputation from v12 raw (off) using the v15.1 operator."""
    import glob
    vals = []
    for path in glob.glob(os.path.join(raw_dir, candidate, "seed-*.json")):
        doc = json.load(open(path, encoding="utf-8"))
        for dr in doc.get("drives", []):
            mov = [x for x in dr.get("decisions", [])
                   if x.get("movement") and x.get("has_end", True)]
            if not mov:
                continue
            first_cap = None
            caps = [x["decision_idx"] for x in mov if x.get("cap_reached")]
            if caps:
                first_cap = min(caps)
            for i, d in enumerate(mov):
                if i == 0:
                    continue
                if not finite(d.get("rem")) or d["rem"] <= G3_BAND + 1e-12:
                    continue
                if first_cap is not None and d["decision_idx"] <= first_cap:
                    continue
                u0 = d.get("dir", 0.0) * d.get("v_start_x", 0.0)
                if abs(u0) > CARRIER_SPEED_MS + CAP_EPS:
                    continue
                planned = d.get("planned_dx")
                if finite(planned):
                    vals.append(planned / (CARRIER_SPEED_MS * DECISION_DT))
    return {"n": len(vals), "median": median(vals), "p10": pct(vals, 0.10),
            "p99": pct(vals, 0.99)}


def gate4(drives):
    out = {"pass": False, "fails": [], "checked": 0, "unreachable": 0}
    for dr in drives:
        if not dr.get("entry"):
            out["unreachable"] += 1
            continue
        out["checked"] += 1
        tol = ENTRY_TOL
        if dr.get("entry_by_ticks") and not dr.get("entry_by_distance"):
            ed = dr.get("entry_dist")
            td = dr.get("target_dist")
            if finite(ed) and finite(td) and ed <= td + tol + 1e-9:
                out["fails"].append("G4 ticks-before-distance")
        backward = dr.get("backward_push_sum", 0.0)
        if not finite(backward):
            backward = 0.0
        rounds = int(math.ceil(backward / (CARRIER_SPEED_MS * DECISION_DT))) if backward > 0 else 0
        if dr.get("exhausted"):
            out["fails"].append("G4 exhausted")
            continue
        entry_idx = dr.get("entry_decision_index", 0)
        ref_idx = dr.get("ref_entry_index", 0)
        if entry_idx > ref_idx + rounds:
            out["fails"].append("G4 index")
        if abs(dr.get("entry_u", 0.0)) < CARRIER_SPEED_MS:
            deficit = dr.get("deficit_at_reference_entry", 0.0)
            if not finite(deficit):
                deficit = 0.0
            if dr.get("entry_dist", float("inf")) - dr.get("ref_entry_dist", 0.0) > min(backward, deficit) + 1e-9:
                out["fails"].append("G4 distance")
    out["pass"] = not out["fails"] and out["checked"] > 0
    return out


def gate5(drives, stage="selection"):
    out = {"pass": False, "fails": [], "p5a_checked": 0, "p5b_checked": 0}
    for dr in drives:
        if not dr.get("entry"):
            continue
        if dr.get("exhausted"):
            continue
        mov = movement(dr)
        ed = dr.get("entry_dist")
        td = dr.get("target_dist")
        if not finite(ed) or not finite(td):
            out["fails"].append("G5 missing entry_dist/target_dist")
            continue
        if mov:
            out["p5a_checked"] += 1
            if not (td - 2.5 <= ed <= td + ENTRY_TOL + 1e-9):
                out["fails"].append(f"G5a band entry_dist={ed} target={td}")
        else:
            out["p5b_checked"] += 1
            if ed > td + ENTRY_TOL + 1e-9:
                out["fails"].append(f"G5b upper entry_dist={ed} target={td}")
    if stage in ("calibration", "selection", "extension", "terminal"):
        if out["p5a_checked"] < 20:
            out["fails"].append("G5a floor <20")
        if out["p5b_checked"] < 20:
            out["fails"].append("G5b floor <20")
    out["pass"] = not out["fails"]
    return out


def _s1_pair_evidence(p):
    """Per-pair S1 checks; returns (fails, real_share)."""
    fails = []
    real = 0
    share = p.get("carrier_share")
    if finite(share) and abs(share - CARRIER_SHARE) < 1e-12:
        if abs(p.get("carrier_delta_m", [0, 0])[1]) > 1e-12:
            real = 1
    elif finite(share) and abs(share - 0.5) < 1e-12:
        fails.append("S1 0.5 share observed")
    # Sign baseline is the RAW carrier-y separation request (pre-share vector
    # before cap/remainder/projection), not the composite carrier_y_requested_m.
    psv = p.get("pre_share_vec_m")
    raw_req_y = psv[1] if isinstance(psv, list) and len(psv) == 2 else None
    if finite(raw_req_y) and abs(raw_req_y) > 1e-9:
        want = -1.0 if raw_req_y > 0 else 1.0
        if p.get("cap_clipped"):
            sign = p.get("teammate_y_remainder_sign")
            if not finite(sign) or sign != want:
                fails.append("S1 teammate remainder sign not opposite raw carrier request")
        proj = p.get("clip_remainder_projected_m")
        resid = p.get("clip_remainder_residual_m")
        clip_present = p.get("clip_remainder_present") is True
        if clip_present or ((finite(proj) and abs(proj) > 1e-9)
                            or (finite(resid) and resid > 1e-9)):
            sign = p.get("clip_remainder_sign")
            if not finite(sign) or sign != want:
                fails.append("S1 clip remainder sign not opposite raw carrier request")
    if p.get("pair_infeasible"):
        fails.append("S1 pair_infeasible")
    if p.get("prediction_clipped"):
        absorbed = p.get("absorbed_m", 0.0)
        proj = p.get("clip_remainder_projected_m", 0.0)
        resid = p.get("clip_remainder_residual_m", 0.0)
        if not (finite(absorbed) and abs(absorbed) > 0.0
                or finite(proj) and abs(proj) > 0.0
                or finite(resid) and resid > 0.0
                or p.get("pair_infeasible")):
            fails.append("S1 unpaired prediction_clipped")
    return fails, real


def s1_gate(drives):
    fails = []
    real_share = 0
    carrier_pairs = 0
    fallback = 0
    for dr in drives:
        fallback += int(dr.get("fallback_0_5_count", 0))
        for d in movement(dr):
            if d.get("cap_violation"):
                fails.append("S1 carrier aggregate cap violation")
            for p in d.get("pairs", []):
                carrier_pairs += 1
                f, r = _s1_pair_evidence(p)
                fails.extend(f)
                real_share += r
        for w in dr.get("window_docs", []) or []:
            if not w.get("segment_ran", False):
                continue
            fallback += int(w.get("fallback_0_5_count", 0))
            agg = w.get("carrier_y_aggregate_m")
            if not finite(agg) or abs(agg) > CARRIER_Y_CAP_M + KIN_EPS:
                fails.append("S1 Window carrier aggregate cap violation")
            if w.get("pair_infeasible"):
                fails.append("S1 Window pair_infeasible")
            wp = w.get("pairs", []) or []
            if wp:
                for p in wp:
                    carrier_pairs += 1
                    f, r = _s1_pair_evidence(p)
                    fails.extend(f)
                    real_share += r
            else:
                real_share += int(w.get("carrier_share_0_12_count", 0))
                carrier_pairs += int(w.get("carrier_prediction_pairs", 0))
    if fallback > 0:
        fails.append("S1 0.5 fallback observed")
    return {"pass": not fails, "fails": fails, "real_share": real_share,
            "carrier_pairs": carrier_pairs, "fallback_0_5": fallback}


def anti_vacuity(docs):
    """Per-seed integrity only; window aggregates are separate (v15.1 §5.3/§6.3)."""
    fails = []
    for doc in docs:
        seed = doc.get("seed")
        stage = stage_of(seed)
        drives = doc.get("drive_docs", [])
        if not drives:
            fails.append(f"seed {seed}: zero drives")
        mov_decisions = [d for dr in drives for d in movement(dr)]
        mov = len(mov_decisions)
        p5b = sum(1 for dr in drives if dr.get("p5b"))
        if mov < 1 and p5b < 1:
            fails.append(f"seed {seed}: no movement/P5b")
        if any(not has_end(d) for d in mov_decisions):
            fails.append(f"seed {seed}: movement decision missing endpoint")
        for key in ("zero_rng_violations", "call_site_violations",
                    "orphan_decisions", "boundary_crossings"):
            if doc.get(key, 0) != 0:
                fails.append(f"seed {seed}: {key}")
        if doc.get("fallback_0_5_count", 0) != 0:
            fails.append(f"seed {seed}: 0.5 fallback")
        if doc.get("missing_nominal"):
            fails.append(f"seed {seed}: missing nominal")
        if doc.get("reported_y_mismatch"):
            fails.append(f"seed {seed}: reported_y != raw")
        if doc.get("pair_infeasible"):
            fails.append(f"seed {seed}: pair infeasible")
        if doc.get("cap_violation"):
            fails.append(f"seed {seed}: carrier aggregate cap violation")
    return {"pass": not fails, "fails": fails}


def window_aggregates(docs):
    seeds = [int(d.get("seed")) for d in docs]
    stage = stage_of(seeds[0]) if seeds else "other"
    s1 = s1_gate([dr for d in docs for dr in d.get("drive_docs", [])])
    real = s1["real_share"]
    pairs = s1["carrier_pairs"]
    contacts = sum(1 for d in docs for dr in d.get("drive_docs", [])
                   for dec in movement(dr)
                   if finite(dec.get("sep_push_y_pre_exemption"))
                   and abs(dec.get("sep_push_y_pre_exemption")) > 1e-9)
    fails = list(s1["fails"])
    if real < 1:
        fails.append("window: real applied 0.12 share absent")
    if pairs < 1:
        fails.append("window: carrier prediction pair absent")
    if stage in ("calibration", "selection", "extension") and contacts < 20:
        fails.append("window: natural contact floor <20")
    return {"pass": not fails, "fails": fails, "real_share": real,
            "carrier_pairs": pairs, "natural_contacts": contacts, "stage": stage}


def calibration_floors(docs):
    drives = [dr for d in docs for dr in d.get("drive_docs", [])]

    def count(pred):
        return sum(1 for dr in drives if pred(dr))

    checks = {
        "p5a": count(lambda d: bool(d.get("p5a"))) >= 20,
        "p5b": count(lambda d: bool(d.get("p5b"))) >= 20,
        "transient": sum(len(classify_transient(dr)[1]) for dr in drives) >= 20,
        "steady": sum(len(movement(dr)) - len(classify_transient(dr)[1]) for dr in drives) >= 20,
        "reachable": count(lambda d: bool(d.get("reachable"))) >= 20,
        "natural_contacts": sum(
            1 for dr in drives for dec in movement(dr)
            if finite(dec.get("sep_push_y_pre_exemption"))
            and abs(dec.get("sep_push_y_pre_exemption")) > 1e-9
        ) >= 20,
        "cap": count(lambda d: bool(d.get("cap_drive"))) >= 2,
        "first_transient": count(lambda d: bool(d.get("first_transient"))) >= 2,
        "open_play": count(lambda d: d.get("origin") == "open_play") >= 20,
        "pass_caught": count(lambda d: d.get("origin") == "pass_caught") >= 20,
        "long_rem": count(lambda d: bool(d.get("long_rem"))) >= 5,
    }
    return {"pass": all(checks.values()) and len(docs) >= 40, "checks": checks,
            "n_docs": len(docs)}


def extension_pooled(sel_docs, ext_docs):
    pooled = sel_docs + ext_docs
    checks = calibration_floors(pooled)["checks"]
    doubled = {k: True for k in checks}
    drives = [dr for d in pooled for dr in d.get("drive_docs", [])]

    def count(pred):
        return sum(1 for dr in drives if pred(dr))

    doubled["p5a"] = count(lambda d: bool(d.get("p5a"))) >= 40
    doubled["p5b"] = count(lambda d: bool(d.get("p5b"))) >= 40
    doubled["transient"] = sum(len(classify_transient(dr)[1]) for dr in drives) >= 40
    doubled["steady"] = sum(len(movement(dr)) - len(classify_transient(dr)[1]) for dr in drives) >= 40
    doubled["reachable"] = count(lambda d: bool(d.get("reachable"))) >= 40
    doubled["natural_contacts"] = sum(
        1 for dr in drives for dec in movement(dr)
        if finite(dec.get("sep_push_y_pre_exemption"))
        and abs(dec.get("sep_push_y_pre_exemption")) > 1e-9
    ) >= 40
    doubled["cap"] = count(lambda d: bool(d.get("cap_drive"))) >= 4
    doubled["first_transient"] = count(lambda d: bool(d.get("first_transient"))) >= 4
    doubled["open_play"] = count(lambda d: d.get("origin") == "open_play") >= 40
    doubled["pass_caught"] = count(lambda d: d.get("origin") == "pass_caught") >= 40
    doubled["long_rem"] = count(lambda d: bool(d.get("long_rem"))) >= 10
    return {"pass": all(doubled.values()), "checks": doubled,
            "selection_checks": checks, "n_docs": len(pooled)}


def pilot_floors(docs):
    ac_docs = [d for d in docs
               if d.get("candidate") in ("A_prime", "C_prime")]
    drives = [dr for d in ac_docs for dr in d.get("drive_docs", [])]
    s1 = window_aggregates(ac_docs)
    fails = []
    if not any(dr.get("origin") == "pass_caught" for dr in drives):
        fails.append("pilot pass_caught<1")
    if not any(dr.get("origin") == "open_play" for dr in drives):
        fails.append("pilot open_play<1")
    if s1["natural_contacts"] < 1:
        fails.append("pilot natural contact<1")
    if s1["real_share"] < 1:
        fails.append("pilot real 0.12<1")
    if s1["carrier_pairs"] < 1:
        fails.append("pilot carrier pair<1")
    fails.extend(s1["fails"])
    return {"pass": not fails, "fails": fails, "aggregates": s1}


def pilot_scope(docs):
    """STOP rows apply to A"/C" only; B" only G3 negative-control direction;
    A1/A2/A3-alone report-only. Carried G1/G2/G4/G5 are report-only in pilot."""
    stops = []
    reports = []
    c_non_selectable = False
    by_cand = {}
    for doc in docs:
        by_cand.setdefault(doc.get("candidate"), []).append(doc)
    for doc in by_cand.get("A_prime", []):
        drives = doc.get("drive_docs", [])
        g8 = gate8(drives)
        g3 = gate3(drives)
        if not g8["pass"]:
            stops.extend([f"A_prime: {x}" for x in g8["fails"]])
        if not g3["pass"]:
            stops.append(f"A_prime: G3 p10={g3['p10']} p99={g3['p99']}")
    for doc in by_cand.get("C_prime", []):
        drives = doc.get("drive_docs", [])
        g8 = gate8(drives)
        g3 = gate3(drives)
        if not g8["pass"] or not g3["pass"]:
            c_non_selectable = True
    for doc in by_cand.get("B_prime", []):
        g3 = gate3(doc.get("drive_docs", []))
        if g3["pass"]:
            stops.append("B_prime: G3 did not fail (negative control broken)")
    for cand in ("A1", "A2", "A3_alone"):
        for doc in by_cand.get(cand, []):
            reports.append({"candidate": cand, "seed": doc.get("seed"),
                            "g8": gate8(doc.get("drive_docs", [])),
                            "g3": gate3(doc.get("drive_docs", [])),
                            "g1_report_only": gate1(doc.get("drive_docs", [])),
                            "g2_report_only": gate2(doc.get("drive_docs", [])),
                            "g4_report_only": gate4(doc.get("drive_docs", [])),
                            "g5_report_only": gate5(doc.get("drive_docs", []), "pilot")})
    return {"pass": not stops, "stops": stops, "report_only": reports,
            "c_non_selectable": c_non_selectable}


def stage_stop_decision(stage, gates):
    """Return the STOP list for one stage from gate results."""
    stops = []
    if stage == "pilot":
        # G1/G2/G4/G5 report-only; G3/G8/S1/populations handled by pilot_scope.
        return stops
    # v15.1 phase rule: pilot report-only for carried G1/G2/G4/G5; calibration
    # diagnostics only; selection/extension/terminal hard.
    if stage == "calibration":
        hard = ["g3", "g8"]
    else:
        hard = ["g1", "g2", "g3", "g4", "g5", "g8"]
    for name in hard:
        g = gates.get(name)
        if g is not None and not g.get("pass", False):
            stops.append(f"{stage}:{name}")
    if not gates.get("anti_vacuity", {}).get("pass", True):
        stops.append(f"{stage}:anti_vacuity")
    if not gates.get("s1", {}).get("pass", True):
        stops.append(f"{stage}:s1")
    if stage != "extension" and not gates.get("floors", {}).get("pass", True):
        stops.append(f"{stage}:floors")
    return stops


def load_raw(raw_root, seeds=None):
    docs = []
    cands = [c for c in sorted(os.listdir(raw_root)) if os.path.isdir(os.path.join(raw_root, c))] \
        if os.path.isdir(raw_root) else []
    for cand in cands:
        dpath = os.path.join(raw_root, cand)
        for fn in sorted(os.listdir(dpath)):
            if not fn.endswith(".json"):
                continue
            seed = int(fn.split("-")[-1].split(".")[0])
            if seeds is not None and seed not in seeds:
                continue
            with open(os.path.join(dpath, fn), encoding="utf-8") as fh:
                doc = json.load(fh)
            doc.setdefault("candidate", cand)
            docs.append(doc)
    return docs


def analyze_docs(docs):
    by_stage = {}
    for doc in docs:
        by_stage.setdefault(stage_of(doc.get("seed")), []).append(doc)
    report = {"gates": {}, "stop": [], "report_only": [], "strata": {}}
    for stage, stage_docs in by_stage.items():
        report["strata"][stage] = len(stage_docs)
        by_cand = {}
        for doc in stage_docs:
            by_cand.setdefault(doc.get("candidate", "unknown"), []).append(doc)
        if stage == "sentinel":
            # 6880 is its own stratum: per-seed floors only; no percentile/floors.
            for doc in stage_docs:
                av = anti_vacuity([doc])
                report["gates"].setdefault(stage, {})[doc.get("candidate")] = {
                    "anti_vacuity": av, "class_presence_report_only": {
                        "pass_caught": any(dr.get("origin") == "pass_caught"
                                           for dr in doc.get("drive_docs", [])),
                        "p5a": any(dr.get("p5a") for dr in doc.get("drive_docs", [])),
                        "p5b": any(dr.get("p5b") for dr in doc.get("drive_docs", [])),
                    },
                }
                if not av["pass"]:
                    report["stop"].append(f"sentinel:{doc.get('candidate')}:anti_vacuity")
            continue
        for cand, cand_docs in by_cand.items():
            drives = [dr for d in cand_docs for dr in d.get("drive_docs", [])]
            gates = {
                "g1": gate1(drives),
                "g2": gate2(drives),
                "g3": gate3(drives),
                "g3_align_excluded_report_only": gate3(drives, exclude_align=True),
                "g4": gate4(drives),
                "g5": gate5(drives, stage),
                "g8": gate8(drives),
                "anti_vacuity": anti_vacuity(cand_docs),
                "s1": window_aggregates(cand_docs),
                "floors": calibration_floors(cand_docs),
            }
            report["gates"].setdefault(stage, {})[cand] = gates
            if stage in ("selection", "extension") and cand == "B_prime":
                # B" is the G3 negative control only; its G8/S1/population items
                # are report-only (v15.1 §7.2).
                if gates["g3"]["pass"]:
                    report["stop"].append(
                        f"{stage}:B_prime:G3 did not fail (negative control broken)")
                continue
            if stage == "pilot":
                report["report_only"].append({"stage": stage, "candidate": cand,
                                              "g1": gates["g1"], "g2": gates["g2"],
                                              "g4": gates["g4"], "g5": gates["g5"]})
                # S1/stop-line 18 remains in pilot STOP scope for A"/C" only.
                if cand in ("A_prime", "C_prime") and not gates["s1"]["pass"]:
                    report["stop"].extend(
                        [f"pilot:{cand}:S1:{x}" for x in gates["s1"]["fails"]])
                continue
            report["stop"].extend(stage_stop_decision(stage, gates))
            if cand not in ("A_prime", "C_prime", "B_prime"):
                # Ablations are pilot-only; if present outside pilot, report-only.
                report["report_only"].append({"stage": stage, "candidate": cand})
    # Extension pooled rule (selection only).
    if "selection" in by_stage and "extension" in by_stage:
        sel_cands = {d.get("candidate") for d in by_stage["selection"]}
        ext_cands = {d.get("candidate") for d in by_stage["extension"]}
        for cand in sorted((sel_cands & ext_cands) & {"A_prime", "C_prime"}):
            sel = [d for d in by_stage["selection"] if d.get("candidate") == cand]
            ext = [d for d in by_stage["extension"] if d.get("candidate") == cand]
            pooled = extension_pooled(sel, ext)
            report["gates"].setdefault("extension_pooled", {})[cand] = pooled
            if not pooled["pass"]:
                report["stop"].append(f"extension_pooled:{cand}:floors")
    elif "extension" in by_stage:
        # Extension is selection-only and requires the selection stratum for the
        # pooled 80-seed floors; never relax to an extension-alone x2 pass.
        report["stop"].append("extension:missing selection stratum (pooled x2 floors)")
    if "pilot" in by_stage:
        ps = pilot_scope(by_stage["pilot"])
        report["pilot_scope"] = ps
        report["stop"].extend(ps["stops"])
        pf = pilot_floors(by_stage["pilot"])
        report["pilot_floors"] = pf
        report["stop"].extend([f"pilot:{x}" for x in pf["fails"]])
    return report


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True, help="probe results root (contains raw/)")
    ap.add_argument("--out", default=None)
    args = ap.parse_args()
    raw_root = os.path.join(args.root, "raw")
    docs = load_raw(raw_root)
    report = analyze_docs(docs)
    report["root"] = args.root
    out = args.out or os.path.join(args.root, "analysis.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=2, sort_keys=True, allow_nan=True)
    print(f"ANALYSIS_STOP={len(report['stop'])} out={out}")
    return 0 if not report["stop"] else 1


if __name__ == "__main__":
    sys.exit(main())
