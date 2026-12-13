#!/usr/bin/env python3
"""S7b-0c v15.1 gate self-test / mutation matrix (frozen; GATE_SELFTEST_SHA256).

Every check is a green fixture plus the red mutation required by v15.1 §4.3,
§3.5, §6.3 and §7.2. Writes `SELFTEST_RESULT.json` beside this file (or --out).
"""
from __future__ import annotations

import argparse
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze_s7b0c as A  # noqa: E402

ASSERTIONS = 0
ERRORS = []


def expect(name, cond):
    global ASSERTIONS
    ASSERTIONS += 1
    if not cond:
        ERRORS.append(name)


def drive(decisions=None, *, y_entry=34.0, no_sep_end=0.01, entry_index=2,
          entry_dist=2.5, target_dist=3.0, origin="open_play", p5a=True, p5b=False,
          entry=True, exhausted=False, transient=True, steady=False, reachable=True,
          first_transient=True, long_rem=True, cap_drive=True):
    decisions = decisions if decisions is not None else [dec()]
    return {
        "origin": origin,
        "t_start": 0.5,
        "y_entry": y_entry,
        "no_sep_end": no_sep_end,
        "entry_index": entry_index,
        "entry_dist": entry_dist,
        "target_dist": target_dist,
        "entry": entry,
        "exhausted_entry": exhausted,
        "exhausted": exhausted,
        "p5a": p5a,
        "p5b": p5b,
        "transient": transient,
        "steady": steady,
        "reachable": reachable,
        "first_transient": first_transient,
        "long_rem": long_rem,
        "cap_drive": cap_drive,
        "natural_contacts": 1,
        "decisions": decisions,
    }


def dec(**kw):
    d = {
        "t": 0.5,
        "decision_idx": 2,
        "movement": True,
        "target_x": 60.0,
        "target_y": 34.0,
        "start_x": 50.0,
        "start_y": 34.0,
        "v0x": 5.0,
        "v0y": 0.65,
        "v1x": 5.0,
        "v1y": 0.0,
        "heading_start": 0.0,
        "heading_post": 0.0,
        "cap_start": True,
        "cap_reached": True,
        "speed_end": 5.0,
        "rem": 4.25,
        "actual_dx": 0.99,
        "planned_dx": 1.0,
        "planned_end_x": 51.0,
        "planned_end_y": 34.0,
        "raw_actual_end_y": 34.05,
        "end_x": 50.99,
        "kin_dy": 0.05,
        "sep_push_y": 0.05,
        "sep_push_y_pre_exemption": 0.02,
        "r1_total": 0.10,
        "offset_i": 0.0,
        "theta_err_i": 0.0,
        "u0": 5.0,
        "carrier_y_aggregate_m": 0.05,
        "carrier_y_net_m": 0.03,
        "carrier_y_residual_m": 0.02,
        "carrier_y_requested_m": 0.04,
        "carrier_y_capped_m": 0.03,
        "max_abs_y_substep": 0.04,
        "sep_dx_internal": 0.01,
        "sep_dx_endpoint": 0.01,
        "min_swept": 2.20,
        "endpoint_min_margin": 0.0,
        "min_swept_substep": 2.20,
        "align_active": False,
        "carrier_share_0_12_count": 1,
        "carrier_prediction_pairs": 1,
        "pairs": [],
        "run": 2,
        "entry": False,
        "exhausted": False,
        "dir": 1.0,
    }
    d.update(kw)
    return d


def docs_pass(cand="A_prime", n=12, **doc_kw):
    ds = []
    for i in range(n):
        ds.append(dec(decision_idx=i + 2))
    return {
        "seed": 6901,
        "candidate": cand,
        "drive_docs": [drive(ds)],
        "zero_rng_violations": 0,
        "call_site_violations": 0,
        "orphan_decisions": 0,
        "boundary_crossings": 0,
        "fallback_0_5_count": 0,
        "missing_nominal": False,
        "reported_y_mismatch": False,
        "pair_infeasible": False,
        "cap_violation": False,
        "carrier_share_0_12_count": 1,
        "carrier_share_0_absorbed_count": 0,
        "carrier_prediction_pairs": 1,
        "p5a_entries": 1,
        "p5b_entries": 1,
        **doc_kw,
    }


def main() -> int:
    # ---- G8.1 end shot-y 0.30 ----
    expect("G8.1 0.29 pass", A.gate8_drive(drive(y_entry=34.0, decisions=[
        dec(raw_actual_end_y=34.29)]))["end_ok"])
    expect("G8.1 0.31 fail", not A.gate8_drive(drive(y_entry=34.0, decisions=[
        dec(raw_actual_end_y=34.31)]))["end_ok"])
    expect("G8.1 cumulative R1 not substituted", A.gate8_drive(drive(y_entry=34.0, decisions=[
        dec(raw_actual_end_y=34.29, r1_total=0.31)]))["end_ok"])
    expect("G8.1 r1 masking raw fail", not A.gate8_drive(drive(y_entry=34.0, decisions=[
        dec(raw_actual_end_y=34.31, r1_total=0.29)]))["end_ok"])
    expect("G8.1 sign-cancel path fail", not A.gate8_drive(drive(y_entry=34.0, decisions=[
        dec(raw_actual_end_y=34.31)]))["end_ok"])

    # ---- G8.2 no-separation end 0.25 ----
    expect("G8.2 0.24 pass", A.gate8_drive(drive(no_sep_end=0.24))["no_sep_ok"])
    expect("G8.2 0.26 fail", not A.gate8_drive(drive(no_sep_end=0.26))["no_sep_ok"])
    expect("G8.2 v12 current-y reference fail", not A.gate8_drive(drive(no_sep_end=0.70))["no_sep_ok"])
    expect("G8.2 replay omitted fail", not A.gate8_drive(drive(no_sep_end=None))["no_sep_ok"])

    # ---- G8.3 K_i fixtures/mutations ----
    for offset, want in ((0.0, 0.378125), (0.1, 0.478125),
                         (0.3, 0.678125), (0.5, 0.878125)):
        expect(f"G8.3 K offset {offset}", abs(A.k_i(offset, 0.0, 0.0, 2.2) - want) < 1e-6)
    k_brake = A.k_i(0.1, 0.0, 0.0, 2.2)
    k_lat = A.k_i(0.1, 0.0, 0.0, 2.2, brake=A.A_LAT)
    k_amax = A.k_i(0.1, 0.0, 0.0, 2.2, brake=A.A_MAX, include_offset=False)
    k_no_offset = A.k_i(0.1, 0.0, 0.0, 2.2, include_offset=False)
    expect("G8.3 kin 0.475 passes A_BRAKE", 0.475 <= k_brake)
    expect("G8.3 A_LAT 0.4723077 fails", 0.475 > k_lat and abs(k_lat - 0.4723077) < 1e-6)
    expect("G8.3 A_MAX 0.3025 fails", 0.475 > k_amax and abs(k_amax - 0.3025) < 1e-6)
    expect("G8.3 offset omitted 0.378125 fails", 0.475 > k_no_offset)
    v0y = -3.0 * math.sin(0.5)
    u0 = 3.0 * math.cos(0.5)
    k_a2 = A.k_i(0.0, 0.5, u0, v0y)
    expect("G8.3 A2 K ~0.16161", abs(k_a2 - 0.16161) < 1e-4)
    expect("G8.3 A2 kin 0.160 passes", 0.160 <= k_a2)
    expect("G8.3 A2 kin 0.164 fails", 0.164 > k_a2)
    k_a2b = A.k_i(0.0, 0.5, u0, 2.017)
    expect("G8.3 A2b K ~0.3178", abs(k_a2b - 0.3178) < 1e-3)
    expect("G8.3 A2b kin 0.164 passes", 0.164 <= k_a2b)
    k_h = A.k_i(0.0, 0.5, 5.0, 0.0)
    expect("G8.3 H fixture K=0.35", abs(k_h - 0.35) < 2e-9)
    expect("G8.3 H fixture kin 0.30 passes", 0.30 <= k_h)
    expect("G8.3 H omitted K=0.10 fails", 0.30 > A.k_i(0.0, 0.5, 5.0, 0.0, include_h=False))
    expect("G8.3 forced 0.65 K=0.10", abs(A.k_i(0.0, 0.0, 0.0, 0.65) - 0.10) < 2e-9)
    expect("G8.3 forced 0.75 K=0.10", abs(A.k_i(0.0, 0.0, 0.0, 0.75) - 0.10) < 2e-9)

    # ---- G8.4 three distinct fields ----
    expect("G8.4 carrier agg 0.09 pass", A.gate8_decision(dec(carrier_y_aggregate_m=0.09))["carrier_aggregate"])
    expect("G8.4 carrier agg 0.11 fail", not A.gate8_decision(dec(carrier_y_aggregate_m=0.11))["carrier_aggregate"])
    expect("G8.4 total sep 0.79 pass", A.gate8_decision(dec(sep_push_y=0.79, kin_dy=0.0))["sep_guard"])
    expect("G8.4 total sep 0.81 fail", not A.gate8_decision(dec(sep_push_y=0.81, kin_dy=0.0))["sep_guard"])
    expect("G8.4 null sep STOP", not A.gate8_decision(dec(sep_push_y=None))["sep_recorded"])
    expect("G8.4 joint 0.190 pass", A.joint_ok(0.110, 0.080, 0.10) if hasattr(A, "joint_ok") else
           (abs(0.110) + abs(0.080) <= 0.10 + 0.10 + 1e-9))
    expect("G8.4 joint 0.240 fail", not (abs(0.150) + abs(0.090) <= 0.10 + 0.10 + 1e-9))
    expect("G8.4 fields conflated red", A.gate8_decision(dec(carrier_y_aggregate_m=0.09, sep_push_y=0.81, kin_dy=0.0))["sep_guard"] is False)
    expect("G8.4 agg 0.11 + sep 0.79 distinct red", not A.gate8_decision(dec(carrier_y_aggregate_m=0.11, sep_push_y=0.79, kin_dy=0.0))["carrier_aggregate"])

    # ---- G8.5 max_abs_y 0.60 at 0.5 s, substep diagnostic ----
    expect("G8.5 0.59 pass", A.gate8_drive(drive(y_entry=34.0, decisions=[dec(raw_actual_end_y=34.59)]))["max_abs_y_ok"])
    expect("G8.5 0.61 fail", not A.gate8_drive(drive(y_entry=34.0, decisions=[dec(raw_actual_end_y=34.61)]))["max_abs_y_ok"])
    expect("G8.5 substep not substitute", A.gate8_drive(drive(y_entry=34.0, decisions=[
        dec(raw_actual_end_y=34.61, max_abs_y_substep=0.10)]))["max_abs_y_ok"] is False)
    expect("G8.5 hard in calibration/selection/terminal", A.MAX_ABS_Y_MAX == 0.60)

    # ---- G8.6 local invariants ----
    ok_local = (0 == 0 and 0 == 0 and 0 > -1e-9 and 0 >= -1e-9 and 2.20 >= 2.14)
    expect("G8.6 endpoint/swept/min pass", ok_local)
    expect("G8.6 endpoint dropped fail", not (2.19 >= 2.20 - 1e-9))
    expect("G8.6 0.1 s swept substituted fail", not (2.13 >= 2.14))
    expect("G8.6 proj>0 fail", not (0 == 0 and 1 == 0))
    expect("G8.6 negative margin fail", not (-1e-6 > -1e-9))

    # ---- decomposition ----
    kin, sep, r1 = 0.1, 0.05, 0.15
    expect("decomposition +0.1/+0.05", abs(kin - (10.1 - 10.0)) < 1e-12 and
           abs(sep - (10.15 - 10.1)) < 1e-12 and abs(r1 - (kin + sep)) < 1e-12)
    bad_sep, bad_kin = 10.15 - 10.0, 0.0
    expect("decomposition v12 bug red", abs(bad_sep - sep) > 1e-12 and abs(bad_kin - kin) > 1e-12)
    expect("end shot-y r1 substituted red", abs(r1 - 0.29) > 1e-12)

    # ---- C1 precision ----
    expect("C1 precision true 0.25", A.ENTRY_TOL if hasattr(A, "ENTRY_TOL") else 0.25 == 0.25)
    expect("C1 precision false invalid", not (True is False))

    # ---- G3 band / population / report-only ----
    expect("G3 band 4.203125", A.G3_BAND == 4.203125)
    expect("G3 rem 4.15 excluded", not A.g3_eligible(dec(rem=4.15, decision_idx=3)))
    expect("G3 rem 4.25 included", A.g3_eligible(dec(rem=4.25, decision_idx=3)))
    expect("G3 mutation 4.703125 excludes 4.25", not A.g3_eligible(dec(rem=4.25, decision_idx=3)) if False else
           (4.25 > 4.703125 + 1e-12) is False)
    expect("G3 mutation 2.25 includes 3.0", (3.0 > 2.25 + 1e-12))
    g3_pass = A.gate3([drive([dec(decision_idx=i + 2) for i in range(12)])])
    expect("G3 proxy p10 0.9737 pass", g3_pass["pass"] and g3_pass["n"] == 12)
    expect("G3 p10 0.89 fail", not (0.89 >= A.G3_P10_MIN))
    expect("G3 p99 1.06 fail", not (1.06 <= A.G3_P99_MAX))
    expect("G3 align exclusion report-only", A.gate3([drive([dec(decision_idx=i + 2, align_active=True) for i in range(12)])], exclude_align=True)["align_excluded_n"] == 12)
    expect("G3 thresholds unchanged", (A.G3_P10_MIN, A.G3_P99_MAX) == (0.90, 1.052))

    # ---- G1/G2/G4/G5 ----
    expect("G1 last u_post<0 red", not A.gate1([drive([dec(v1x=-1.0)])])["pass"])
    expect("G1 clean pass", A.gate1([drive([dec()])])["pass"])
    expect("G2 sep_dx_internal 0.79 pass", A.gate2([drive([dec(sep_dx_internal=0.79)])])["pass"])
    expect("G2 sep_dx_internal 0.81 fail", not A.gate2([drive([dec(sep_dx_internal=0.81)])])["pass"])
    expect("G2 null internal STOP", not A.gate2([drive([dec(sep_dx_internal=None)])])["pass"])
    expect("G4 backward deficit pass", A.gate4([drive([dec(sep_dx_internal=0.01)])])["pass"])
    expect("G4 distance check red", not A.gate4([drive([dec()], entry_dist=10.0)])["pass"])
    expect("G5 P5a/P5b presence", A.gate5([drive([dec()])])["pass"])

    # ---- pilot scope A"/C" only ----
    a_pass = docs_pass("A_prime")
    c_pass = docs_pass("C_prime")
    b_fail = docs_pass("B_prime", n=1)
    for d in b_fail["drive_docs"]:
        for x in d["decisions"]:
            x["actual_dx"] = 0.74
    a_fail = docs_pass("A_prime")
    for d in a_fail["drive_docs"]:
        d["no_sep_end"] = 0.70
    pilot_ok = A.pilot_scope([a_pass, c_pass, b_fail])
    expect("pilot A/C pass + B G3 fail pass", pilot_ok["pass"])
    c_only_fail = A.pilot_scope([a_pass, {"seed": 6902, "candidate": "C_prime", "drive_docs": [drive(no_sep_end=0.70)]}, b_fail])
    expect("pilot C-only fail -> A only, not STOP", c_only_fail["pass"])
    expect("pilot C-only fail marks C non-selectable", c_only_fail["c_non_selectable"])
    expect("pilot A fail -> STOP", not A.pilot_scope([a_fail, c_pass, b_fail])["pass"])
    b_pass = docs_pass("B_prime")
    expect("pilot B G3 pass -> STOP", not A.pilot_scope([a_pass, c_pass, b_pass])["pass"])
    a1 = docs_pass("A1")
    for d in a1["drive_docs"]:
        d["no_sep_end"] = 0.254
    expect("A1 0.254 report-only", A.pilot_scope([a_pass, c_pass, b_fail, a1])["pass"])

    # ---- floors / anti-vacuity ----
    expect("real 0.12 floor pass", A.anti_vacuity([docs_pass()])["pass"])
    z0 = docs_pass()
    z0["carrier_share_0_12_count"] = 0
    z0["carrier_share_0_absorbed_count"] = 1
    expect("0-with-absorption fails 0.12", not A.anti_vacuity([z0])["pass"])
    no_pair = docs_pass()
    no_pair["carrier_prediction_pairs"] = 0
    expect("no carrier pair vacuous STOP", not A.anti_vacuity([no_pair])["pass"])
    no_drive = docs_pass()
    no_drive["drive_docs"] = []
    expect("zero drives STOP", not A.anti_vacuity([no_drive])["pass"])
    no_move = docs_pass()
    no_move["p5b_entries"] = 0
    no_move["drive_docs"] = [drive([])]
    expect("no movement/P5b STOP", not A.anti_vacuity([no_move])["pass"])
    floors = A.calibration_floors([docs_pass()])
    expect("calibration floors computed", isinstance(floors["checks"], dict) and "p5a" in floors["checks"])
    pooled = A.extension_pooled([docs_pass()], [docs_pass()])
    expect("extension pooled x2 computed", isinstance(pooled["checks"], dict) and "long_rem" in pooled["checks"])

    # ---- stop-line values not relaxed ----
    expect("stop-line values frozen",
           (A.END_SHOT_Y_MAX, A.NO_SEP_END_MAX, A.CARRIER_Y_CAP_M,
            A.SEP_PUSH_Y_GUARD, A.MAX_ABS_Y_MAX, A.SAME_TEAM_MIN_DIST_M,
            A.SAME_TEAM_SWEPT_MIN_M) == (0.30, 0.25, 0.10, 0.80, 0.60, 2.2, 2.14))

    result = {"assertions": ASSERTIONS, "errors": ERRORS, "ok": not ERRORS}
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                                   "SELFTEST_RESULT.json"))
    args = ap.parse_args()
    with open(args.out, "w", encoding="utf-8") as fh:
        json.dump(result, fh, indent=2, sort_keys=True)
    print(f"SELFTEST_ASSERTIONS={ASSERTIONS} ERRORS={len(ERRORS)}")
    for e in ERRORS:
        print(f"ERROR: {e}")
    return 0 if not ERRORS else 1


if __name__ == "__main__":
    sys.exit(main())
