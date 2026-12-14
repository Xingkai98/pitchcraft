#!/usr/bin/env python3
"""S7b-0c v15.1 gate self-test / mutation matrix (frozen; GATE_SELFTEST_SHA256).

Every check calls the real analyzer gate function (no literal pass/fail stubs).
Includes the v12 proxy recomputation with the v15.1 G3 operator
(`planned_dx / 2.5`) and its exact frozen readings.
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


def mkdec(**kw):
    v0x = kw.get("v0x", 5.0)
    v0y = kw.get("v0y", 0.65)
    v1x = kw.get("v1x", 5.0)
    v1y = kw.get("v1y", 0.0)
    d = {
        "t": 0.5,
        "decision_idx": 2,
        "movement": True,
        "has_end": True,
        "target_dist": 3.0,
        "target_x": 60.0,
        "target_y": 34.0,
        "y_entry": 34.0,
        "carrier_share": 0.12,
        "teammate_share": 0.88,
        "start_x": 50.0,
        "start_y": 34.0,
        "v0x": v0x,
        "v0y": v0y,
        "v1x": v1x,
        "v1y": v1y,
        "heading_start": math.atan2(v0y, v0x) if math.hypot(v0x, v0y) > 1e-9 else 0.0,
        "heading_post": math.atan2(v1y, v1x) if math.hypot(v1x, v1y) > 1e-9 else 0.0,
        "rem": 25.0,
        "dir": 1.0,
        "align_active": False,
        "cap_start": False,
        "cap_reached": False,
        "planned_step_end_x": 52.5,
        "planned_step_end_y": 34.0,
        "end_x": 52.5,
        "end_y": 34.05,
        "raw_actual_end_y": 34.05,
        "reported_y": 34.05,
        "actual_dx": 2.5,
        "planned_dx": 2.5,
        "planned_end_x": 52.5,
        "planned_end_y": 34.0,
        "nominal_end_y": 34.0,
        "kin_dy": 0.0,
        "sep_push_y": 0.05,
        "sep_push_y_pre_exemption": 0.02,
        "r1_total": 0.05,
        "offset_i": 0.0,
        "theta_err_i": 0.0,
        "H_i": 0.0,
        "K_i": 0.10,
        "kin_pass": True,
        "joint_pass": True,
        "carrier_y_aggregate_m": 0.05,
        "carrier_y_net_m": 0.01,
        "carrier_y_residual_m": 0.04,
        "carrier_y_requested_m": 0.02,
        "carrier_y_capped_m": 0.02,
        "max_abs_y_substep": 0.02,
        "sep_dx_internal": 0.0,
        "sep_dx_internal_recorded": True,
        "sep_dx_endpoint": 0.0,
        "projection_triggers": 0,
        "constraint_infeasible_count": 0,
        "min_separation_margin_m": 0.01,
        "k_rev_used": False,
        "min_swept": 2.20,
        "min_swept_substep": 2.20,
        "endpoint_min_margin_m": 0.0,
        "swept_carrier_delta_y": 0.0,
        "predictive_pairs": 1,
        "carrier_prediction_pairs": 1,
        "carrier_share_0_12_count": 1,
        "carrier_share_0_absorbed_count": 0,
        "fallback_0_5_count": 0,
        "pair_infeasible": False,
        "cap_violation": False,
        "missing_nominal": False,
        "reported_y_mismatch": False,
        "pairs": [],
    }
    d.update(kw)
    # keep heading fixtures honest unless explicitly overridden
    if "heading_start" not in kw and math.hypot(d["v0x"], d["v0y"]) > 1e-9:
        d["heading_start"] = math.atan2(d["v0y"], d["v0x"])
    if "heading_post" not in kw and math.hypot(d["v1x"], d["v1y"]) > 1e-9:
        d["heading_post"] = math.atan2(d["v1y"], d["v1x"])
    return d


def good_pairs():
    return [{
        "pair_id": 0, "substep": 0, "a": 0, "b": 1,
        "carrier_is_a": True, "required_correction_m": 0.05,
        "v_req_mps": 0.5, "pre_share_vec_m": [0.0, -0.25],
        "carrier_share": 0.12, "teammate_share": 0.88,
        "carrier_delta_m": [0.0, 0.01], "teammate_delta_m": [0.0, 0.04],
        "carrier_y_requested_m": 0.02, "carrier_y_capped_m": 0.02,
        "carrier_y_net_m": 0.01, "carrier_y_residual_m": 0.01,
        "teammate_y_remainder_sign": -1.0, "absorbed_m": 0.01,
        "prediction_clipped": False, "clip_remainder_projected_m": 0.0,
        "clip_remainder_residual_m": 0.0, "clip_remainder_sign": 0.0,
        "clip_remainder_present": False,
        "cap_clipped": False, "budget_clipped": False,
        "projection_capped": False, "pair_infeasible": False,
        "wall_a": False, "wall_b": False, "pair_pre_m": 2.55,
        "pair_post_m": 2.60, "pair_trigger_m": 2.6, "pair_below_trigger": False,
        "pre_min_m": 2.55, "post_min_m": 2.60, "swept_min_m": 2.55,
        "triggered": True,
    }]


def drive(decisions=None, **kw):
    decisions = list(decisions) if decisions is not None else [
        mkdec(decision_idx=i + 2) for i in range(12)
    ]
    mov = [d for d in decisions if d.get("movement")]
    d = {
        "origin": "open_play",
        "t_start": 0.5,
        "y_entry": 34.0,
        "target_dist": 3.0,
        "entry_index": 2,
        "entry_dist": 2.5,
        "entry_ticks_left": 0,
        "entry": True,
        "exhausted": False,
        "entry_decision_index": len(mov) + 1,
        "entry_u": 5.0,
        "entry_by_distance": True,
        "entry_by_ticks": False,
        "backward_push_sum": 0.0,
        "deficit_at_reference_entry": 0.0,
        "ref_entry_index": 13,
        "ref_entry_dist": 2.5,
        "unreachable": False,
        "exhausted_entry": False,
        "p5a": bool(mov),
        "p5b": not mov,
        "transient": True,
        "steady": False,
        "reachable": True,
        "first_transient": True,
        "long_rem": True,
        "cap_drive": False,
        "complete": True,
        "no_sep_end": 0.01,
        "max_abs_y": 0.05,
        "max_abs_y_substep": 0.02,
        "max_kin_dy": 0.0,
        "max_sep_push_y": 0.05,
        "carrier_y_aggregate_m": 0.05,
        "natural_contacts": 1,
        "predictive_pairs": 1,
        "carrier_prediction_pairs": 1,
        "carrier_share_0_12_count": 1,
        "carrier_share_0_absorbed_count": 0,
        "fallback_0_5_count": 0,
        "endpoint_min_margin": 0.0,
        "swept_min": 2.20,
        "decisions": decisions,
    }
    d.update(kw)
    return d


def doc(cand="A_prime", seed=6901, drives=None, **kw):
    d = {
        "seed": seed,
        "candidate": cand,
        "drive_docs": drives if drives is not None else [drive()],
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
    }
    d.update(kw)
    return d


def p5a_drive(seed_idx=0, with_pairs=True):
    decs = []
    for i in range(12):
        transient = i < 2
        d = mkdec(
            decision_idx=i + 2,
            v0x=(-0.1 if transient else 5.0),
            v1x=0.1,
            cap_reached=(i == 0),
        )
        if with_pairs:
            d["pairs"] = good_pairs()
        decs.append(d)
    return drive(decs, cap_drive=True, origin="open_play")


def p5b_drive():
    return drive([], entry_dist=3.1, target_dist=3.0, p5a=False, p5b=True,
                 origin="pass_caught")


def window_docs(cand="A_prime", base_seed=6901, n=40):
    docs = []
    for i in range(n):
        if i % 2 == 0:
            docs.append(doc(cand, base_seed + i, [p5a_drive(i)]))
        else:
            docs.append(doc(cand, base_seed + i, [p5b_drive()]))
    return docs


def main() -> int:
    # ---- G3 operator and v12 proxy (gate of record) ----
    expect("G3 band 4.203125", A.G3_BAND == 4.203125)
    expect("G3 rem 4.15 excluded", not A._g3_eligible(mkdec(rem=4.15), drive([mkdec(rem=4.15), mkdec(rem=4.15)])))
    dr425 = drive([mkdec(decision_idx=2), mkdec(decision_idx=3, rem=4.25)])
    expect("G3 rem 4.25 included", A._g3_eligible(dr425["decisions"][1], dr425))
    capdr = drive([
        mkdec(decision_idx=2),
        mkdec(decision_idx=3, cap_reached=True),
        mkdec(decision_idx=4, rem=25.0),
    ])
    expect("G3 cap exclusion first_cap", not A._g3_eligible(capdr["decisions"][1], capdr))
    expect("G3 after cap included", A._g3_eligible(capdr["decisions"][2], capdr))
    proxy_dr = drive([mkdec(decision_idx=i + 2, rem=25.0) for i in range(12)])
    g3_pass = A.gate3([proxy_dr])
    expect("G3 planned/2.5 operator pass", g3_pass["pass"] and g3_pass["n"] == 11
           and abs(g3_pass["median"] - 1.0) < 1e-12)
    b_dr = drive([mkdec(decision_idx=i + 2, rem=25.0, planned_dx=1.8525) for i in range(12)])
    b3 = A.gate3([b_dr])
    expect("G3 B'' 0.741 fails", not b3["pass"] and abs(b3["p10"] - 0.741) < 1e-12)
    raw_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                           "..", "..", "s7b0-v12", "results", "calibration_off", "raw")
    raw_dir = os.path.normpath(raw_dir)
    if os.path.isdir(raw_dir):
        a_proxy = A.gate3_v12_raw(raw_dir, "A_prime")
        c_proxy = A.gate3_v12_raw(raw_dir, "C_prime")
        expect("v12 proxy A' n=147", a_proxy["n"] == A.PROXY_GATE_OF_RECORD["A_prime"]["n"])
        expect("v12 proxy A' p10=1.000", abs(a_proxy["p10"] - 1.0) < 1e-12)
        expect("v12 proxy A' p99=1.000", abs(a_proxy["p99"] - 1.0) < 1e-12)
        expect("v12 proxy C' n=210", c_proxy["n"] == A.PROXY_GATE_OF_RECORD["C_prime"]["n"])
        expect("v12 proxy C' p10=0.973668", abs(c_proxy["p10"] - 0.973668) < 1e-6)
        expect("v12 proxy C' p99=1.000", abs(c_proxy["p99"] - 1.0) < 1e-12)
    else:
        expect("v12 raw proxy source present", False)
    exhausted_dr = drive([mkdec(decision_idx=i + 2, rem=25.0) for i in range(12)],
                         exhausted=True)
    expect("G3 exhausted drive not removed",
           A.gate3([exhausted_dr])["n"] == 11)
    expect("G3 thresholds unchanged", (A.G3_P10_MIN, A.G3_P99_MAX) == (0.90, 1.052))
    align_dr = drive([mkdec(decision_idx=i + 2, rem=25.0, align_active=True) for i in range(12)])
    expect("G3 align exclusion report-only",
           A.gate3([align_dr], exclude_align=True)["align_excluded_n"] == 11)

    # ---- G8.1/G8.2/G8.5 ----
    expect("G8.1 0.29 pass", A.gate8_drive(drive([mkdec(raw_actual_end_y=34.29)]))["end_ok"])
    expect("G8.1 0.31 fail", not A.gate8_drive(drive([mkdec(raw_actual_end_y=34.31)]))["end_ok"])
    expect("G8.1 cumulative R1 not substituted",
           A.gate8_drive(drive([mkdec(raw_actual_end_y=34.29, r1_total=0.31)]))["end_ok"])
    expect("G8.1 r1 masking raw fail",
           not A.gate8_drive(drive([mkdec(raw_actual_end_y=34.31, r1_total=0.29)]))["end_ok"])
    expect("G8.2 0.24 pass", A.gate8_drive(drive(no_sep_end=0.24))["no_sep_ok"])
    expect("G8.2 0.26 fail", not A.gate8_drive(drive(no_sep_end=0.26))["no_sep_ok"])
    expect("G8.2 replay omitted fail", not A.gate8_drive(drive(no_sep_end=None))["no_sep_ok"])
    expect("G8.5 0.59 pass",
           A.gate8_drive(drive([mkdec(raw_actual_end_y=34.59)]))["max_abs_y_ok"])
    expect("G8.5 0.61 fail",
           not A.gate8_drive(drive([mkdec(raw_actual_end_y=34.61)]))["max_abs_y_ok"])
    expect("G8.5 substep not substitute",
           not A.gate8_drive(drive([mkdec(raw_actual_end_y=34.61, max_abs_y_substep=0.1)]))["max_abs_y_ok"])
    incomplete = drive([mkdec(raw_actual_end_y=34.9)], complete=False)
    expect("G8 end gates completed-drive only",
           A.gate8_drive(incomplete)["end_ok"] and A.gate8_drive(incomplete)["max_abs_y_ok"])

    # ---- P5b: no movement endpoint must not STOP ----
    p5b = drive([], entry=True, exhausted=False, complete=True, p5a=False, p5b=True,
                entry_dist=3.1)
    p5b_g8 = A.gate8_drive(p5b)
    expect("P5b recognized", p5b_g8["p5b"])
    expect("P5b end shot-y 0 pass", p5b_g8["end_ok"] and abs(p5b_g8["end_shot_y"]) < 1e-12)
    expect("P5b gate8 pass", A.gate8([p5b])["pass"])
    expect("P5b gate5 counted", A.gate5([p5b], "selection")["p5b_checked"] == 1)
    expect("P5b upper band red", not A.gate5([drive([], entry_dist=3.5, target_dist=3.0,
                                                     p5a=False, p5b=True)], "selection")["pass"])
    good_win = {"t": 1.0, "class": "hold", "cleared": False, "segment_ran": True,
                "projection_triggers": 0, "constraint_infeasible_count": 0,
                "endpoint_min_margin": 0.0, "min_swept": 2.20,
                "min_margin": 0.01, "carrier_end_y": 34.05,
                "carrier_y_aggregate_m": 0.05, "pair_infeasible": False}
    gw = A.gate8_drive(drive([], entry=True, p5a=False, p5b=True,
                             window_docs=[good_win]))
    expect("Window hold G8.6 pass", gw["all_decision_ok"] and gw["end_ok"])
    expect("Window hold end shot-y uses Window endpoint",
           abs(gw["end_shot_y"] - 0.05) < 1e-12)
    bad_win_proj = dict(good_win, projection_triggers=1)
    expect("Window projection red",
           not A.gate8_drive(drive([], window_docs=[bad_win_proj]))["all_decision_ok"])
    bad_win_ep = dict(good_win, endpoint_min_margin=-0.1)
    expect("Window endpoint<2.2 red",
           not A.gate8_drive(drive([], window_docs=[bad_win_ep]))["all_decision_ok"])
    bad_win_y = dict(good_win, carrier_end_y=35.0)
    expect("Window carrier y drift red",
           not A.gate8_drive(drive([], window_docs=[bad_win_y]))["max_abs_y_ok"])
    # hold -> shot clear: the cleared record has no endpoint; the last segment_ran
    # Window endpoint (34.5) is the emitted end, so 0.5 > 0.30 must be red.
    hold45 = dict(good_win, carrier_end_y=34.5)
    cleared = {**good_win, "class": "shot", "cleared": True,
               "segment_ran": False, "carrier_end_y": 0.0,
               "projection_triggers": 0, "endpoint_min_margin": 0.0,
               "min_swept": 0.0, "min_margin": 0.0}
    hs = A.gate8_drive(drive([], window_docs=[hold45, cleared]))
    expect("Window hold->shot clear end-y red",
           abs(hs["end_shot_y"] - 0.5) < 1e-12 and not hs["end_ok"])
    # Window S1 evidence feeds G8.4/S1: aggregate 0.11 and pair_infeasible red.
    win_s1_bad = dict(good_win, carrier_y_aggregate_m=0.11,
                      pair_infeasible=True, carrier_prediction_pairs=1,
                      carrier_share_0_12_count=1,
                      pairs=[dict(good_pairs()[0], pair_infeasible=True)])
    expect("Window carrier aggregate red",
           not A.gate8_drive(drive([], window_docs=[win_s1_bad]))["all_decision_ok"])
    expect("Window S1 infeasible red",
           not A.window_aggregates([doc("A_prime", 6881, [drive([], window_docs=[win_s1_bad])])])["pass"])

    # ---- G8.3 K_i / joint ----
    for offset, want in ((0.0, 0.378125), (0.1, 0.478125),
                         (0.3, 0.678125), (0.5, 0.878125)):
        expect(f"K_i offset {offset}", abs(A.k_i(offset, 0.0, 0.0, 2.2) - want) < 1e-6)
    k_brake = A.k_i(0.1, 0.0, 0.0, 2.2)
    k_lat = A.k_i(0.1, 0.0, 0.0, 2.2, brake=A.A_LAT)
    k_amax = A.k_i(0.1, 0.0, 0.0, 2.2, brake=A.A_MAX, include_offset=False)
    expect("K_i kin 0.475 pass A_BRAKE", 0.475 <= k_brake)
    expect("K_i A_LAT 0.4723077 red", 0.475 > k_lat and abs(k_lat - 0.4723077) < 1e-6)
    expect("K_i A_MAX 0.3025 red", 0.475 > k_amax and abs(k_amax - 0.3025) < 1e-6)
    expect("K_i offset omitted red", 0.475 > A.k_i(0.1, 0.0, 0.0, 2.2, include_offset=False))
    v0y = -3.0 * math.sin(0.5)
    u0 = 3.0 * math.cos(0.5)
    k_a2 = A.k_i(0.0, 0.5, u0, v0y)
    expect("K_i A2 0.16161", abs(k_a2 - 0.16161) < 1e-4)
    expect("K_i A2 0.160 pass", 0.160 <= k_a2)
    expect("K_i A2 0.164 red", 0.164 > k_a2)
    expect("K_i H fixture 0.35", abs(A.k_i(0.0, 0.5, 5.0, 0.0) - 0.35) < 2e-9)
    expect("K_i H omitted 0.10 red", 0.30 > A.k_i(0.0, 0.5, 5.0, 0.0, include_h=False))
    expect("K_i forced 0.65 floor", abs(A.k_i(0.0, 0.0, 0.0, 0.65) - 0.10) < 2e-9)
    expect("K_i forced 0.75 floor", abs(A.k_i(0.0, 0.0, 0.0, 0.75) - 0.10) < 2e-9)
    expect("joint 0.190 pass real", A.joint_ok(0.110, 0.080, 0.10))
    expect("joint 0.240 fail real", not A.joint_ok(0.150, 0.090, 0.10))

    # ---- G8.4 three fields ----
    expect("carrier agg 0.09 pass", A.gate8_decision(mkdec(carrier_y_aggregate_m=0.09))["carrier_aggregate"])
    expect("carrier agg 0.11 red", not A.gate8_decision(mkdec(carrier_y_aggregate_m=0.11))["carrier_aggregate"])
    expect("total sep 0.79 pass", A.gate8_decision(mkdec(sep_push_y=0.79, kin_dy=0.0))["sep_guard"])
    expect("total sep 0.81 red", not A.gate8_decision(mkdec(sep_push_y=0.81, kin_dy=0.0))["sep_guard"])
    expect("null sep red", not A.gate8_decision(mkdec(sep_push_y=None))["sep_recorded"])
    expect("fields conflated red",
           not A.gate8_decision(mkdec(carrier_y_aggregate_m=0.09, sep_push_y=0.81, kin_dy=0.0))["sep_guard"])

    # ---- G8.6 local invariants via real gate8_decision ----
    good = A.gate8_decision(mkdec())
    expect("G8.6 good pass", all(good.values()))
    expect("G8.6 endpoint red",
           not A.gate8_decision(mkdec(endpoint_min_margin_m=-1e-6))["endpoint"])
    expect("G8.6 swept red",
           not A.gate8_decision(mkdec(min_swept=2.13))["swept_0_5"])
    expect("G8.6 projection red",
           not A.gate8_decision(mkdec(projection_triggers=1))["projection"])
    expect("G8.6 sep infeasible red",
           not A.gate8_decision(mkdec(constraint_infeasible_count=1))["sep_infeasible"])
    expect("G8.6 min margin red",
           not A.gate8_decision(mkdec(min_separation_margin_m=-1e-6))["min_margin"])
    expect("G8.6 null internal red",
           not A.gate8_decision(mkdec(sep_dx_internal_recorded=False))["sep_dx_recorded"])
    sd = mkdec(sep_dx_internal_recorded=False, sep_dx_internal=None)
    expect("G2 recorded=false STOP", A.gate2([drive([sd])])["stop"])
    expect("G2 internal 0.79 pass", A.gate2([drive([mkdec(sep_dx_internal=0.0, sep_dx_endpoint=0.0)])])["pass"])
    expect("G2 internal 0.81 red", not A.gate2([drive([mkdec(sep_dx_internal=0.81, sep_dx_endpoint=0.81)])])["pass"])
    expect("G2 consistency red", not A.gate2([drive([mkdec(sep_dx_internal=0.1, sep_dx_endpoint=0.1)])])["pass"])
    no_end = mkdec(has_end=False)
    no_end_doc = doc("A_prime", 6901, [drive([mkdec(decision_idx=2), no_end])])
    expect("movement && !has_end anti-vacuity STOP",
           not A.anti_vacuity([no_end_doc])["pass"]
           and A.anti_vacuity([no_end_doc])["fails"])
    expect("movement && !has_end not filtered",
           len(A.movement(no_end_doc["drive_docs"][0])) == 2)

    # ---- G1 ----
    expect("G1 clean pass", A.gate1([drive()])["pass"])
    last_bad = drive([mkdec(decision_idx=2, v1x=-1.0)])
    expect("G1 last u_post only", not A.gate1([last_bad])["pass"])
    middle_bad = drive([mkdec(decision_idx=2, v1x=-1.0), mkdec(decision_idx=3, v1x=5.0)])
    expect("G1 middle transient allowed", A.gate1([middle_bad])["pass"])
    expect("G1 heading bit replay red",
           not A.gate1([drive([mkdec(heading_post=1.0)])])["pass"])
    expect("G1 K_REV red", not A.gate1([drive([mkdec(k_rev_used=True)])])["pass"])
    low_speed = mkdec(v0x=6.17e-4, v0y=0.0, v1x=6.17e-4, v1y=0.0,
                      heading_start=0.4, heading_post=0.4)
    expect("G1 low-speed heading not forced",
           A.gate1([drive([low_speed])])["pass"])
    expect("G1 low-speed selection no false STOP",
           not A.analyze_docs(window_docs("A_prime", 6901, 40)
                              + [doc("A_prime", 6901, [drive([low_speed])])])["stop"])
    run_bad = mkdec(v0x=-1.0, v1x=0.1, actual_dx=-10.0, sep_dx_internal=0.0)
    g1_run = A.gate1([drive([run_bad])])
    expect("G1 transient run-sum red", g1_run["run_sum_fails"] >= 1 and not g1_run["pass"])

    # ---- G4/G5 ----
    expect("G4 clean pass", A.gate4([drive()])["pass"])
    five = [mkdec(decision_idx=i + 2, rem=25.0) for i in range(5)]
    expect("G4 1-based entry index (n_mov=5 => 6)",
           A.gate4([drive(five, entry_decision_index=6, ref_entry_index=6)])["pass"])
    expect("G4 exhausted red", not A.gate4([drive(exhausted=True)])["pass"])
    expect("G4 index red", not A.gate4([drive(entry_decision_index=10, ref_entry_index=2,
                                              backward_push_sum=0.0)])["pass"])
    expect("G4 distance red", not A.gate4([drive(entry_dist=3.0, ref_entry_dist=2.0,
                                                 entry_u=1.0)])["pass"])
    expect("G5a band pass", A.gate5([drive(entry_dist=2.5, target_dist=3.0)], "pilot")["pass"])
    expect("G5a band red", not A.gate5([drive(entry_dist=0.1, target_dist=3.0)], "selection")["pass"])

    # ---- S1 gate ----
    s1_good = drive([mkdec(pairs=good_pairs())])
    expect("S1 good pass", A.window_aggregates([doc("A_prime", 6881, [s1_good])])["pass"]
           and A.s1_gate([s1_good])["pass"])
    bad_pair = good_pairs()
    bad_pair[0]["pair_infeasible"] = True
    expect("S1 pair infeasible red",
           not A.s1_gate([drive([mkdec(pairs=bad_pair)])])["pass"])
    half_pair = good_pairs()
    half_pair[0]["carrier_share"] = 0.5
    expect("S1 0.5 share red",
           not A.s1_gate([drive([mkdec(pairs=half_pair)])])["pass"])
    clipped_unpaired = good_pairs()
    clipped_unpaired[0]["prediction_clipped"] = True
    for k in ("absorbed_m", "clip_remainder_projected_m", "clip_remainder_residual_m"):
        clipped_unpaired[0][k] = 0.0
    expect("S1 unpaired clip red",
           not A.s1_gate([drive([mkdec(pairs=clipped_unpaired)])])["pass"])
    clipped_absorbed = good_pairs()
    clipped_absorbed[0]["prediction_clipped"] = True
    clipped_absorbed[0]["absorbed_m"] = 0.01
    expect("S1 paired clip pass",
           A.s1_gate([drive([mkdec(pairs=clipped_absorbed)])])["pass"])
    cap_pair = good_pairs()
    cap_pair[0].update({"cap_clipped": True, "carrier_y_requested_m": 0.02,
                        "pre_share_vec_m": [0.0, -0.02],
                        "teammate_y_remainder_sign": 1.0})
    expect("S1 remainder sign correct pass",
           A.s1_gate([drive([mkdec(pairs=cap_pair, carrier_y_aggregate_m=0.02)])])["pass"])
    cap_bad = good_pairs()
    cap_bad[0].update({"cap_clipped": True, "carrier_y_requested_m": 0.02,
                       "pre_share_vec_m": [0.0, -0.02],
                       "teammate_y_remainder_sign": -1.0})
    expect("S1 remainder sign wrong red",
           not A.s1_gate([drive([mkdec(pairs=cap_bad, carrier_y_aggregate_m=0.02)])])["pass"])
    clip_bad = good_pairs()
    clip_bad[0].update({"carrier_y_requested_m": 0.02,
                        "pre_share_vec_m": [0.0, -0.02],
                        "clip_remainder_projected_m": 0.01,
                        "clip_remainder_sign": -1.0,
                        "clip_remainder_present": True})
    expect("S1 clip remainder sign wrong red",
           not A.s1_gate([drive([mkdec(pairs=clip_bad)])])["pass"])
    # Regression: seed 3 pair 83. Raw carrier request is negative; the composite
    # carrier_y_requested_m (includes u_c projection) is positive. Sign must use
    # the raw pre-share request, so a correct +1 remainder is not a false STOP.
    pair83 = good_pairs()
    pair83[0].update({
        "pre_share_vec_m": [0.0, -0.00352],
        "carrier_y_requested_m": 0.0001405,
        "cap_clipped": True,
        "prediction_clipped": True,
        "teammate_y_remainder_sign": 1.0,
        "absorbed_m": 0.001,
    })
    expect("S1 seed3-pair83 raw-request sign pass",
           A.s1_gate([drive([mkdec(pairs=pair83)])])["pass"])
    pair83_bad = [dict(pair83[0])]
    pair83_bad[0]["teammate_y_remainder_sign"] = -1.0
    expect("S1 seed3-pair83 wrong sign red",
           not A.s1_gate([drive([mkdec(pairs=pair83_bad)])])["pass"])
    # Over-application is not a clipped remainder: seed3 pair82/89, seed2 pair61.
    for pre_y, post in ((-0.1145, 2.86), (-0.087, 2.70), (-0.032, 2.62)):
        over = good_pairs()
        over[0].update({
            "pre_share_vec_m": [0.0, pre_y],
            "carrier_y_requested_m": 0.0001,
            "clip_remainder_sign": 0.0,
            "clip_remainder_projected_m": 0.0,
            "clip_remainder_residual_m": 0.0,
            "clip_remainder_present": False,
            "pair_post_m": post,
            "pair_trigger_m": 2.6,
            "pair_below_trigger": False,
            "pair_infeasible": False,
            "prediction_clipped": True,
            "absorbed_m": 0.01,
        })
        expect(f"S1 over-application clean pass pre_y={pre_y}",
               A.s1_gate([drive([mkdec(pairs=over)])])["pass"])
    # Bug-like over-application record (old sign/projection) must be ignored when
    # clip_remainder_present is false.
    over_old = good_pairs()
    over_old[0].update({
        "pre_share_vec_m": [0.0, -0.1145],
        "clip_remainder_sign": -1.0,
        "clip_remainder_projected_m": -0.0236,
        "clip_remainder_residual_m": 0.0,
        "clip_remainder_present": False,
        "pair_post_m": 2.86,
    })
    expect("S1 projection without clip_remainder_present red",
           not A.s1_gate([drive([mkdec(pairs=over_old)])])["pass"])
    # Material truly-lost remainder with wrong sign is red.
    lost_bad = good_pairs()
    lost_bad[0].update({
        "pre_share_vec_m": [0.0, -0.1145],
        "clip_remainder_sign": -1.0,
        "clip_remainder_projected_m": -0.0236,
        "clip_remainder_residual_m": 0.01,
        "clip_remainder_present": True,
    })
    expect("S1 material lost remainder wrong sign red",
           not A.s1_gate([drive([mkdec(pairs=lost_bad)])])["pass"])
    # Merge regression: cap_clipped with a zero sign from a later iteration and a
    # nonzero coherent sign from the iteration that produced the remainder.
    cap_zero = good_pairs()
    cap_zero[0].update({"cap_clipped": True, "prediction_clipped": True,
                        "pre_share_vec_m": [0.0, 0.02],
                        "teammate_y_remainder_sign": 0.0})
    expect("S1 cap sign zero after merge red",
           not A.s1_gate([drive([mkdec(pairs=cap_zero)])])["pass"])

    # ---- C1 precision ----
    expect("C1 precision true 0.25", A.c1_precision_ok("A_prime") and A.c1_precision_ok("C_prime"))
    expect("C1 precision false mutation red", not A.c1_precision_false_mutation("C_prime"))

    # ---- floors / extension pooled ----
    docs40 = window_docs("A_prime", 6901, 40)
    expect("selection floors pass synthetic", A.calibration_floors(docs40)["pass"])
    empty_docs = [doc("A_prime", 6901, [drive(decisions=[], p5a=False, p5b=False)])]
    expect("all-false floors STOP", not A.calibration_floors(empty_docs)["pass"])
    expect("extension pooled x2 pass",
           A.extension_pooled(docs40, window_docs("A_prime", 6941, 40))["pass"])
    expect("extension pooled x2 false STOP", not A.extension_pooled([], docs40)["pass"])
    ext_only_rep = A.analyze_docs(window_docs("A_prime", 6941, 40))
    expect("extension requires selection stratum",
           any("missing selection stratum" in x for x in ext_only_rep["stop"]))
    both_rep = A.analyze_docs(docs40 + window_docs("A_prime", 6941, 40))
    expect("selection+extension pooled no STOP",
           not any("extension" in x and "floors" in x for x in both_rep["stop"]))
    stage_floors = A.stage_stop_decision("selection", {"floors": {"pass": False}})
    expect("selection floors STOP", "selection:floors" in stage_floors)
    cal_g1 = A.stage_stop_decision("calibration", {"g1": {"pass": False}, "g3": {"pass": True},
                                                  "g8": {"pass": True}})
    expect("calibration G1 diagnostics-only", not any("g1" in x for x in cal_g1))
    sel_g1 = A.stage_stop_decision("selection", {"g1": {"pass": False}, "g3": {"pass": True},
                                                "g8": {"pass": True}})
    expect("selection G1 hard", any("g1" in x for x in sel_g1))

    # ---- stage scope: pilot report-only vs STOP, sentinel separation ----
    pilot_docs = []
    for seed, cand in ((6881, "A_prime"), (6882, "C_prime")):
        pilot_docs.append(doc(cand, seed, [p5a_drive(seed)], origin="open_play"))
    b_fail_dec = [mkdec(decision_idx=i + 2, rem=25.0, planned_dx=1.8525) for i in range(12)]
    pilot_docs.append(doc("B_prime", 6883, [drive(b_fail_dec)]))
    ps = A.pilot_scope(pilot_docs)
    expect("pilot A/C pass + B G3 fail", ps["pass"])
    g1_bad = [mkdec(decision_idx=i + 2) for i in range(11)]
    g1_bad.append(mkdec(decision_idx=13, v1x=-1.0, v1y=0.0))
    pilot_g1_fail = [doc("A_prime", 6881, [drive(g1_bad)]),
                     doc("C_prime", 6882, [drive()]),
                     doc("B_prime", 6883, [drive(b_fail_dec)])]
    expect("pilot G1 report-only", A.pilot_scope(pilot_g1_fail)["pass"])
    bad_pilot_pair = good_pairs()
    bad_pilot_pair[0]["pair_infeasible"] = True
    pilot_s1_docs = [doc("A_prime", 6881, [drive([mkdec(pairs=bad_pilot_pair)])]),
                     doc("C_prime", 6882, [drive()]),
                     doc("B_prime", 6883, [drive(b_fail_dec)])]
    pilot_s1_rep = A.analyze_docs(pilot_s1_docs)
    expect("pilot S1 pair_infeasible STOP",
           any("S1" in x for x in pilot_s1_rep["stop"]))
    expect("pilot_floors includes S1 fails for A/C",
           not A.pilot_floors(pilot_s1_docs)["pass"])
    # B" S1/G8/population failures are report-only in pilot.
    pilot_b_bad = [doc("A_prime", 6881, [p5a_drive(), p5b_drive()]),
                   doc("C_prime", 6882, [p5a_drive(), p5b_drive()]),
                   doc("B_prime", 6883, [drive(
                       [dict(d, pairs=([] if i != 0 else [dict(good_pairs()[0], pair_infeasible=True)]))
                        for i, d in enumerate(b_fail_dec)],
                       no_sep_end=0.9)])]
    expect("pilot B S1/G8 report-only",
           A.pilot_floors(pilot_b_bad)["pass"]
           and not any("S1" in x or "B_prime" in x for x in A.analyze_docs(pilot_b_bad)["stop"]))
    # Selection B: only G3 direction gates; other reds are report-only.
    sel_b_bad = [doc("A_prime", 6901, [p5a_drive()]),
                 doc("B_prime", 6902, [drive([mkdec(pairs=[dict(good_pairs()[0], pair_infeasible=True)])],
                                             no_sep_end=0.9)])]
    expect("selection B G3-fail no S1/G8 STOP",
           not any("B_prime" in x for x in A.analyze_docs(sel_b_bad)["stop"]))
    sel_b_pass = [doc("A_prime", 6901, [p5a_drive()]),
                  doc("B_prime", 6902, [drive()])]
    expect("selection B G3-pass STOP",
           any("B_prime:G3 did not fail" in x for x in A.analyze_docs(sel_b_pass)["stop"]))
    pilot_c_fail = A.pilot_scope([doc("A_prime", 6881, [p5a_drive()]),
                                  doc("C_prime", 6882, [drive(no_sep_end=0.9)]),
                                  doc("B_prime", 6883, [drive(b_fail_dec)])])
    expect("pilot C-only fail non-selectable", pilot_c_fail["pass"] and pilot_c_fail["c_non_selectable"])
    pilot_b_pass = A.pilot_scope([doc("A_prime", 6881, [p5a_drive()]),
                                  doc("C_prime", 6882, [drive()]),
                                  doc("B_prime", 6883, [drive()])])
    expect("pilot B G3 pass STOP", not pilot_b_pass["pass"])
    cal40 = window_docs("A_prime", 6801, 40)
    sentinel = doc("A_prime", 6880, [p5a_drive()])
    rep = A.analyze_docs(cal40 + [sentinel])
    expect("sentinel separate stratum", rep["strata"].get("sentinel") == 1)
    expect("sentinel not pooled into calibration floors",
           "floors" not in rep["gates"]["sentinel"]["A_prime"])
    expect("calibration main no STOP synthetic", not rep["stop"])
    bad_sel = A.analyze_docs([doc("A_prime", 6901, [drive(decisions=[], p5a=False, p5b=False)])])
    expect("selection floors STOP in analyze_docs",
           any("floors" in x for x in bad_sel["stop"]))
    pilot_report = A.analyze_docs(pilot_docs + [doc("A1", 6883, [p5a_drive()])])
    expect("pilot analyze no G1 STOP", not any(":g1" in x for x in pilot_report["stop"]))

    # ---- stop-line constants ----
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
