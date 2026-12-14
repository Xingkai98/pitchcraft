#!/usr/bin/env python3
"""v16.1 analyzer/gate self-test (GATE_SELFTEST_V16 candidate).

Runs fixture/mutation assertions against `analyze_s7b0c_v16.py`. Writes
`SELFTEST_RESULT.json` (assertions/errors/ok) next to itself when `--out` is set.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location(
    "analyze_s7b0c_v16", os.path.join(HERE, "analyze_s7b0c_v16.py")
)
A = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(A)

ASSERTIONS = 0
ERRORS = []


def expect(name, cond):
    global ASSERTIONS
    ASSERTIONS += 1
    if not cond:
        ERRORS.append(name)


def close(a, b, eps=1e-9):
    return isinstance(a, (int, float)) and math.isfinite(float(a)) and abs(float(a) - b) <= eps


def good_decision(**kw):
    d = {
        "t": 1.0,
        "decision_idx": 2,
        "movement": True,
        "has_end": True,
        "rem": 10.0,
        "dir": 1.0,
        "v0x": 5.0,
        "v0y": 0.0,
        "offset_i": 0.0,
        "kin_dy": 0.0,
        "sep_push_y": 0.0,
        "sep_push_y_pre_exemption": 0.0,
        "carrier_y_aggregate_m": 0.0,
        "carrier_y_layer_m": 0.0,
        "carrier_y_net_m": 0.0,
        "teammate_y_layer_m": 0.0,
        "other_player_y_m": 0.0,
        "endpoint_min_margin": 0.4,
        "min_swept": 2.34,
        "min_separation_margin_m": 0.0,
        "projection_triggers": 0,
        "constraint_infeasible_count": 0,
        "sep_dx_internal_recorded": True,
        "sep_dx_internal": 0.0,
        "align_transitions": 0,
        "turn_phase_speed_max": 0.0,
        "align_hysteresis": 0.0,
        "raw_actual_end_y": 34.0,
        "ref_beat_y": 34.0,
        "pairs": [],
    }
    d.update(kw)
    return d


def good_pair(**kw):
    p = {
        "pair_id": 0,
        "substep": 0,
        "a": 0,
        "b": 1,
        "pair_t_close_raw_s": 0.2,
        "pair_horizon_s": 0.5,
        "pair_d_close_pred_m": 2.6,
        "pair_d_pred_in_horizon_m": 2.6,
        "pair_d_actual_min_m": 2.6,
        "pair_post_pred_m": 2.6,
        "pair_within_horizon": True,
        "pair_unresolved": False,
        "pair_actual_hard": False,
        "pair_predicted_hard": False,
        "pair_future_predicted": False,
        "pair_infeasible": False,
        "prediction_clipped": False,
        "clip_remainder_projected_m": 0.0,
        "clip_remainder_residual_m": 0.0,
        "absorbed_m": 0.0,
        "carrier_share": 0.12,
        "carrier_delta_m": [0.0, 0.001],
        "pre_share_vec_m": [0.0, -0.02],
        "cap_clipped": False,
        "clip_remainder_present": False,
    }
    p.update(kw)
    return p


def good_drive(**kw):
    d = {
        "origin": "open_play",
        "candidate": "A16",
        "ref_m1_flags": True,
        "y_entry": 34.0,
        "complete": True,
        "entry": True,
        "exhausted": False,
        "entry_decision_index": 3,
        "no_sep_end": 0.0,
        "layer_sign_convention": A.LAYER_SIGN_CONVENTION,
        "ref_beat_y": [34.0, 34.0],
        "decisions": [good_decision()],
        "window_docs": [],
    }
    d.update(kw)
    return d


def main() -> int:
    # ---- G8.3 K_i / C_TRACK fixtures (full r1 §4.2 table) ----
    sc = A.CARRIER_SPEED_MS
    close_cases = [
        (0.0, 2.2, 2.2, 0.1, 10.0, 0.916720331184),
        (1.732051, 1.0, 2.000000167, 0.0, 10.0, 0.594845344204),
        (0.0, 0.65, 0.65, 0.0, 10.0, 0.471603143684),
        (0.0, 0.75, 0.75, 0.0, 10.0, 0.482540643684),
        (1.732050807569, 1.0, 2.0, 0.0, 10.0, 0.594845331184),
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.065),
        (9.447221813845593, 1.0, 9.5, 0.0, 2.0, 1.180782831184),
        (5.0, 0.1, 5.000999900010, 0.0, 2.0, 0.477665642903),
        (4.989312361572114, -0.326744791333684, 5.0, 0.1, 0.5, 0.481660631274),
        (9.487969628403047, 0.477945949351341, 9.5, 0.2, 2.0, 0.993320840468),
    ]
    for v0x, v0y, v, offset, rem, want in close_cases:
        expect(f"K table v=({v0x},{v0y})", close(A.k_i_v16(offset, v0y, v, rem), want, 1e-9))
    expect("C_TRACK value", close(A.c_track(10.0, sc), 0.373595331184, 1e-12))
    expect("C_TRACK rem=0", close(A.c_track(0.0, sc), 0.0, 1e-15))
    expect("v_cap cap 5", close(A.v_cap(7.050781, sc), 5.0, 1e-12))
    expect("C_DISC 0.065", close(A.C_DISC, 0.065, 1e-15))
    expect("C_TURN 0", A.C_TURN == 0.0)
    expect("ALIGN_HYST 0", A.ALIGN_HYST == 0.0)
    k_lat = 0.1 + 2.2 * 2.2 / (2.0 * A.A_LAT) + A.c_track(10.0) + A.C_DISC
    expect("A_LAT swap differs", abs(k_lat - 0.910903023492) < 1e-9
           and k_lat < A.k_i_v16(0.1, 2.2, 2.2, 10.0))
    k_amax = 0.1 + 2.2 * 2.2 / (2.0 * 8.0) + A.c_track(10.0) + A.C_DISC
    expect("A_MAX swap differs", abs(k_amax - 0.841095331184) < 1e-9)
    expect("v0y^2 swap differs", abs((0.1 + 2.2 * 2.2 / (2.0 * 6.4) + A.c_track(10.0) + A.C_DISC)
                                     - A.k_i_v16(0.1, 2.2, 2.2, 10.0)) < 1e-12)

    # ---- G8.1/G8.2/G8.4/G8.5/G8.6 fixtures and mutations ----
    good = good_drive()
    g = A.gate8_drive(good)
    expect("G8 good drive passes", g["pass"])
    for value, ok in [(0.29, True), (0.31, False)]:
        d = good_drive(decisions=[good_decision(raw_actual_end_y=34.0 + value)])
        expect(f"G8.1 end {value}", A.gate8_drive(d)["pass"] is ok)
    for value, ok in [(0.24, True), (0.26, False)]:
        d = good_drive(no_sep_end=value)
        expect(f"G8.2 no-sep {value}", A.gate8_drive(d)["pass"] is ok)
    for value, ok in [(0.59, True), (0.61, False)]:
        # Path excursion at an intermediate beat; the final end shot stays 0.
        d = good_drive(decisions=[
            good_decision(raw_actual_end_y=34.0 + value, ref_beat_y=34.0),
            good_decision(decision_idx=3, raw_actual_end_y=34.0, ref_beat_y=34.0),
        ])
        expect(f"G8.5 actual {value}", A.gate8_drive(d)["pass"] is ok)
    for value, ok in [(0.59, True), (0.61, False)]:
        d = good_drive(decisions=[
            good_decision(raw_actual_end_y=34.0, ref_beat_y=34.0 + value),
            good_decision(decision_idx=3, raw_actual_end_y=34.0, ref_beat_y=34.0),
        ])
        expect(f"G8.5 reference {value}", A.gate8_drive(d)["pass"] is ok)
    d = good_drive(decisions=[good_decision(ref_beat_y=34.10)])
    expect("G8.5 no_sep 0.10 diagnostic only", A.gate8_drive(d)["pass"])
    # Relative 0.20 >0.165 is report-only, never a STOP.
    d = good_drive(decisions=[good_decision(raw_actual_end_y=34.20, ref_beat_y=34.0)])
    g = A.gate8_drive(d)
    expect("G8.5 relative report-only pass", g["pass"])
    expect("G8.5 relative reported >0.165", g["relative_over_0165_report_only"] is True)
    # Missing per-beat reference is red.
    d = good_drive(decisions=[good_decision(ref_beat_y=None)])
    expect("G8.5 missing ref red", not A.gate8_drive(d)["pass"])
    # 0.1 s substitution is not a G8.5 0.5 s gate; the driver uses emitted beats.
    expect("G8.5 uses emitted beat fields", "max_abs_y" in A.gate8_drive(good))
    # G8.4 three operators.
    d = good_drive(decisions=[good_decision(carrier_y_aggregate_m=0.09, sep_push_y=0.79)])
    expect("G8.4 carrier 0.09/total 0.79 pass", A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(carrier_y_aggregate_m=0.11)])
    expect("G8.4 carrier 0.11 red", not A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(sep_push_y=0.81)])
    expect("G8.4 total 0.81 red", not A.gate8_drive(d)["pass"])
    # Joint uses carrier aggregate, not total: 0.45+0.09 <= K+0.10 passes.
    k = A.k_i_v16(0.0, 0.0, 5.0, 10.0)
    d = good_drive(decisions=[good_decision(kin_dy=0.35, carrier_y_aggregate_m=0.09,
                                            sep_push_y=0.81, K_i=k)])
    g = A.gate8_drive(d)
    expect("G8.4 joint carrier-layer pass while total guard red", not g["pass"]
           and any("sep_guard" in f for f in g["fails"])
           and not any("joint" in f for f in g["fails"]))
    expect("G8.4 joint bound", A.joint_ok(0.45, 0.09, A.k_i_v16(0.0, 0.65, 0.65, 10.0)))
    expect("G8.4 joint fail", not A.joint_ok(0.50, 0.09, A.k_i_v16(0.0, 0.65, 0.65, 10.0)))
    # G8.6 local invariants.
    d = good_drive(decisions=[good_decision(projection_triggers=1)])
    expect("G8.6 projection red", not A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(constraint_infeasible_count=1)])
    expect("G8.6 sep_inf red", not A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(endpoint_min_margin=-0.1)])
    expect("G8.6 endpoint red", not A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(min_swept=2.13)])
    expect("G8.6 swept red", not A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(min_separation_margin_m=-0.1)])
    expect("G8.6 min margin red", not A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(sep_dx_internal_recorded=False)])
    expect("G8.6 sep_dx missing red", not A.gate8_drive(d)["pass"])
    # M1 integrity.
    d = good_drive(decisions=[good_decision(align_transitions=5)])
    expect("M1 align transitions red", not A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(turn_phase_speed_max=1.0)])
    expect("M1 turn speed red", not A.gate8_drive(d)["pass"])
    d = good_drive(decisions=[good_decision(align_hysteresis=0.02)])
    expect("M1 ALIGN_HYST mutation red", not A.gate8_drive(d)["pass"])

    # ---- G3 exact predicate and pool ----
    mov = [
        {"decision_idx": 1, "movement": True, "has_end": True, "rem": 25.0},
        {"decision_idx": 2, "movement": True, "has_end": True, "rem": 4.15},
        {"decision_idx": 3, "movement": True, "has_end": True, "rem": 4.25},
    ]
    dr = {"exhausted": False, "entry_decision_index": 4}
    expect("G3 first movement excluded", not A.g3_eligible(mov, 0, mov[0], dr))
    expect("G3 rem 4.15 excluded", not A.g3_eligible(mov, 1, mov[1], dr))
    expect("G3 rem 4.25 included", A.g3_eligible(mov, 2, mov[2], dr))
    mov4 = [
        {"decision_idx": 1, "movement": True, "has_end": True, "rem": 25.0},
        {"decision_idx": 2, "movement": True, "has_end": True, "rem": 25.0},
        {"decision_idx": 3, "movement": True, "has_end": True, "rem": 25.0},
        {"decision_idx": 4, "movement": True, "has_end": True, "rem": 25.0},
    ]
    # Only the last movement decision is excluded on an exhausted drive; the
    # whole-drive exclusion is rejected.
    expect("G3 exhausted non-last decision stays",
           A.g3_eligible(mov4, 1, mov4[1], {"exhausted": True, "entry_decision_index": 4}))
    expect("G3 exhausted last movement excluded",
           not A.g3_eligible(mov4, 3, {"decision_idx": 4, "rem": 25.0},
                             {"exhausted": True, "entry_decision_index": 5}))
    expect("G3 pooled pass", A.gate3([1.0] * 10)["pass"])
    expect("G3 pooled n<10 stop", not A.gate3([1.0] * 9)["pass"])
    expect("B16 direction fail", A.b16_direction_fail([0.741] * 10))
    expect("B16 direction not fail", not A.b16_direction_fail([1.0] * 10))
    expect("per-seed review condition wide", A.G3_PER_SEED_REVIEW_MEDIAN == 0.80)

    # ---- S1 actual/predicted/horizon/unique ----
    expect("S1 actual 2.6 pass", not A.pair_stop(good_pair()))
    expect("S1 actual 2.1 stop", A.pair_stop(good_pair(pair_d_actual_min_m=2.1)))
    expect("S1 future predicted report-only",
           not A.pair_stop(good_pair(pair_t_close_raw_s=2.0, pair_horizon_s=0.5,
                                     pair_d_close_pred_m=1.5, pair_future_predicted=True)))
    expect("S1 predicted in-horizon unresolved stop",
           A.pair_stop(good_pair(pair_t_close_raw_s=0.3, pair_horizon_s=0.5,
                                 pair_d_pred_in_horizon_m=2.0, pair_post_pred_m=2.0,
                                 pair_unresolved=True)))
    expect("S1 predicted-post 2.3 resolved pass",
           not A.pair_stop(good_pair(pair_t_close_raw_s=0.3, pair_horizon_s=0.5,
                                     pair_d_pred_in_horizon_m=2.0, pair_post_pred_m=2.3,
                                     pair_unresolved=False)))
    # The rectified semantics: a future-predicted pair with post<2.2 but t*>H is
    # report-only; raw pair_infeasible alone is pairing evidence, not a STOP.
    expect("S1 future predicted post<2.2 report-only",
           not A.pair_stop(good_pair(pair_t_close_raw_s=2.0, pair_horizon_s=0.5,
                                     pair_d_close_pred_m=1.5,
                                     pair_d_pred_in_horizon_m=2.6,
                                     pair_post_pred_m=2.0, pair_unresolved=True,
                                     pair_future_predicted=True)))
    expect("S1 raw pair_infeasible alone not a STOP",
           not A.pair_stop(good_pair(pair_infeasible=True)))
    expect("S1 clamped t_close mutation red",
           A.pair_stop(good_pair(pair_t_close_raw_s=0.0, pair_horizon_s=0.5,
                                 pair_d_pred_in_horizon_m=2.0, pair_post_pred_m=2.0,
                                 pair_unresolved=True)))
    expect("S1 pair_pre_m is not the actual STOP reading",
           not A.pair_stop(good_pair(pair_pre_m=1.5, pair_post_m=1.5)))
    # Unique counts: 16 rows = 14 decision rows = 13 unique (errata F1).
    def drive_with_rows(rows):
        dec = good_decision(pairs=rows)
        return good_drive(decisions=[dec])
    s1 = A.s1_gate([drive_with_rows([])])
    expect("S1 empty base passes", s1["pass"])
    # Projection 1e-12 filter: numeric <=1e-12 is not a trigger; >1e-12 is.
    p_small = good_pair(clip_remainder_projected_m=1e-13, absorbed_m=1e-13,
                        prediction_clipped=True)
    expect("projection epsilon numeric", not A._pair_projection_trigger(p_small))
    expect("projection epsilon pair does not STOP", not A.pair_stop(p_small))
    p_big = good_pair(clip_remainder_projected_m=1e-11, prediction_clipped=True)
    expect("projection above epsilon is trigger", A._pair_projection_trigger(p_big))
    expect("projection trigger with recorded remainder passes", not A.pair_stop(p_big))
    p_unpaired = good_pair(prediction_clipped=True, absorbed_m=None,
                           clip_remainder_projected_m=None,
                           clip_remainder_residual_m=None)
    expect("unpaired prediction_clipped STOP", A.pair_stop(p_unpaired))
    # Unique counting: 5 rows = 4 decision rows = 3 unique pairs.
    d1 = good_decision(decision_idx=2, pairs=[
        good_pair(a=0, b=1), good_pair(a=0, b=1, substep=1), good_pair(a=0, b=2)])
    d2 = good_decision(decision_idx=3, pairs=[good_pair(a=0, b=1), good_pair(a=1, b=2)])
    s1u = A.s1_gate([good_drive(decisions=[d1, d2])])
    expect("S1 pair rows 5", s1u["pair_rows"] == 5)
    expect("S1 decision rows 4", s1u["pair_decision_rows"] == 4)
    expect("S1 unique pairs 3", s1u["unique_pairs"] == 3)
    expect("PROJECTION_EPS 1e-12", A.PROJECTION_EPS_M == 1e-12)
    expect("MATERIAL_PAIR_RESIDUAL 1e-6 report-only", A.MATERIAL_PAIR_RESIDUAL_M == 1e-6)

    # ---- Incomplete drives still carry the 0.60/0.25 path checks ----
    d_inc = good_drive(
        complete=False,
        no_sep_end=0.40,
        decisions=[good_decision(raw_actual_end_y=34.90, ref_beat_y=34.90)],
    )
    g_inc = A.gate8_drive(d_inc)
    expect("incomplete drive max_abs 0.90 red", not g_inc["pass"])
    expect("incomplete drive no_sep 0.40 red",
           any("no_sep" in f for f in g_inc["fails"]))
    expect("incomplete drive ref path 0.90 red",
           any("ref_path" in f for f in g_inc["fails"]))

    # ---- Window S1 pairs are gated (pass and red fixtures) ----
    win_good = {
        "t": 35.0, "class": "hold", "cleared": False, "segment_ran": True,
        "zero_rng_ok": True, "min_margin": 0.01, "min_swept": 2.20,
        "projection_triggers": 0, "constraint_infeasible_count": 0,
        "endpoint_min_margin": 0.0, "carrier_end_y": 34.05,
        "carrier_y_aggregate_m": 0.09, "carrier_y_net_m": 0.0,
        "carrier_share_0_12_count": 1, "carrier_share_0_absorbed_count": 0,
        "carrier_prediction_pairs": 1, "pair_infeasible": False,
        "cap_violation": False, "fallback_0_5_count": 0,
        "pairs": [good_pair(pair_decision_key="0:window0:0-1",
                            pair_unique_key="0:0-1")],
    }
    d_win = good_drive(decisions=[], window_docs=[win_good])
    expect("window good pair passes G8", A.gate8_drive(d_win)["pass"])
    expect("window good pair passes S1", A.s1_gate([d_win])["pass"])
    win_bad = dict(win_good)
    win_bad["pairs"] = [good_pair(pair_actual_hard=True,
                                  pair_d_actual_min_m=2.1,
                                  pair_predicted_hard=True,
                                  pair_within_horizon=True,
                                  pair_t_close_raw_s=0.2,
                                  pair_horizon_s=0.5,
                                  pair_d_pred_in_horizon_m=2.0,
                                  pair_post_pred_m=2.0,
                                  pair_unresolved=True,
                                  pair_decision_key="0:window0:0-1",
                                  pair_unique_key="0:0-1")]
    d_win_bad = good_drive(decisions=[], window_docs=[win_bad])
    expect("window actual-hard pair red", not A.gate8_drive(d_win_bad)["pass"])
    expect("window predicted-hard pair red", not A.s1_gate([d_win_bad])["pass"])
    # Window pairs count into pair_rows/decision rows/unique pairs and merge with
    # decision pairs by the drive-scoped unique key.
    win_bad2 = dict(win_good)
    win_bad2["pairs"] = [good_pair(a=0, b=1, pair_decision_key="0:window0:0-1",
                                   pair_unique_key="0:0-1")]
    dec_pair = good_decision(decision_idx=2, pairs=[
        good_pair(a=0, b=1, pair_decision_key="0:2:0-1", pair_unique_key="0:0-1")])
    d_mix = good_drive(decisions=[dec_pair], window_docs=[win_bad2])
    s_mix = A.s1_gate([d_mix])
    expect("window+decision pair rows count", s_mix["pair_rows"] == 2)
    expect("window+decision unique merge", s_mix["unique_pairs"] == 1)
    expect("window+decision decision rows count", s_mix["pair_decision_rows"] == 2)

    # ---- Non-accumulation: >=3 consecutive 0.10 m per-decision carrier pushes ----
    accum = []
    for i in range(3):
        accum.append(good_decision(decision_idx=2 + i,
                                   carrier_y_aggregate_m=0.10,
                                   carrier_y_layer_m=0.0,
                                   carrier_y_net_m=0.0,
                                   sep_push_y=0.10,
                                   raw_actual_end_y=34.10,
                                   ref_beat_y=34.0))
    g_accum = A.gate8_drive(good_drive(decisions=accum))
    expect("non-accumulation 3x0.10 per-decision layers pass", g_accum["pass"])
    # A 0.5 per-decision push is red; a cumulative 0.30 fed to the per-decision
    # 0.10 gate is red; the cumulative reading is not the gate input.
    bad = good_decision(carrier_y_aggregate_m=0.50)
    expect("per-decision 0.5 carrier push red", not A.gate8_drive(
        good_drive(decisions=[bad]))["pass"])
    cumulative = good_decision(carrier_y_aggregate_m=0.30)
    expect("cumulative reading fed to 0.10 carrier gate red",
           not A.gate8_drive(good_drive(decisions=[cumulative]))["pass"])
    rel = A.gate8_drive(good_drive(decisions=[good_decision(
        raw_actual_end_y=34.20, ref_beat_y=34.0)]))
    expect("0.165 relative reading cannot STOP", rel["pass"])

    # ---- Layer closure / decomposition ----
    dec = good_decision(sep_push_y=-0.216415866, carrier_y_layer_m=0.001992111,
                        carrier_y_net_m=0.001992111,
                        teammate_y_layer_m=-0.014608817,
                        carrier_y_aggregate_m=0.013112626)
    other, lf = A.layer_closure(dec)
    expect("layer closure other -0.203799", close(other, -0.203799160, 1e-9))
    expect("layer closure fields fine", not lf)
    dec_wrong = good_decision(sep_push_y=-0.216415866, carrier_y_layer_m=0.013112626,
                              carrier_y_net_m=0.001992111,
                              teammate_y_layer_m=-0.014608817)
    wrong, wlf = A.layer_closure(dec_wrong)
    expect("unsigned aggregate as signed layer differs", close(wrong, -0.214920, 1e-6))
    expect("unsigned aggregate as signed layer is red", bool(wlf))
    # Carrier gate must not be fed the total.
    expect("carrier gate 0.013 passes", abs(0.013112626) <= A.CARRIER_Y_CAP_M + A.KIN_EPS)
    expect("carrier gate total -0.216 fails", abs(-0.216415866) > A.CARRIER_Y_CAP_M + A.KIN_EPS)
    # Decomposition + v12 bug.
    start, nominal, actual = 10.0, 10.1, 10.15
    kin, sep, r1 = nominal - start, actual - nominal, actual - start
    expect("decomposition kin+sep", close(kin, 0.1) and close(sep, 0.05) and close(r1, 0.15))
    expect("v12 decomposition red", abs((actual - start) - sep) > 1e-12)

    # ---- Collection-first / test-the-test / runner statuses ----
    docs = []
    for cand in A.ARM_IDS:
        for seed in (6841, 6842, 6843):
            docs.append({
                "candidate": cand,
                "seed": seed,
                "drive_docs": [good_drive()],
                "zero_rng_violations": 0,
                "call_site_violations": 0,
                "orphan_decisions": 0,
                "boundary_crossings": 0,
                "fallback_0_5_count": 0,
                "missing_nominal": False,
                "missing_ref_beat": False,
                "reported_y_mismatch": False,
                "pair_infeasible": False,
                "cap_violation": False,
            })
    forced = [{"level": v, "pass": True, "turn_phase_speed_max": 0.0,
               "actual_hard": False, "predicted_hard": False} for v in A.FORCED_LEVELS]
    other_doc = {"kind": "other_player", "other_player_y_m": 0.203799,
                 "total_sep_push_y": 0.216416, "carrier_y_layer_m": 0.001992,
                 "teammate_y_layer_m": -0.014609,
                 "max_abs_y_minus_no_sep": 0.171, "max_abs_y": 0.5,
                 "max_abs_y_no_sep": 0.329, "layers_ok": True,
                 "path_ok": True, "actual_hard": False}
    expect("collection 7/21/6", A.collection_check(docs, forced)["ok"])
    fl = A.stage_floors([{"candidate": "A16", "drive_docs": [good_drive()]}] * 20, 1)
    expect("stage floors computes", fl.get("n_docs") == 20 and "fails" in fl)
    c16bad = [{"candidate": "A16", "seed": 6841, "drive_docs": [good_drive()]},
              {"candidate": "C16", "seed": 6841, "drive_docs": []}]
    pa = A.pilot_floors(c16bad, "A16")
    expect("C16 per-seed failure not in A16 STOP floors",
           not any("C16" in x for x in pa["fails"]))
    pc = A.pilot_floors(c16bad, "C16")
    expect("C16 non-select floors report C16 failure",
           any("C16" in x for x in pc["fails"]))
    expect("collection incomplete", not A.collection_check(docs[:-1], forced)["ok"])
    fr = A.forced_report(forced, other_doc)
    expect("forced report passes", fr["pass"])
    expect("other-player layer >=0.20", fr["other_player"]["other_layer_ge_020"])
    expect("other-player relative >0.165 report-only",
           fr["other_player"]["old_relative_gt_0165_report_only"])
    expect("other-player no relative STOP", fr["other_player"]["no_relative_stop"])
    expect("no no-S1 reference", fr["other_player"]["no_no_s1_reference"])
    os.environ["S7B0C_TEST_INJECT_A16_FAIL"] = "1"
    rep = A.analyze_docs(docs, forced, other_doc)
    del os.environ["S7B0C_TEST_INJECT_A16_FAIL"]
    expect("injection read only at gate evaluation",
           "pilot:A16:injected_gate_failure" in rep["stop"])
    expect("collection ok in injected run", rep["collection"]["pilot"]["ok"])
    expect("no no-S1 shadow in analysis", rep["no_no_s1_shadow"] is True)
    expect("relative STOP absent in analysis", rep["relative_stop_absent"] is True)
    rep_clean = A.analyze_docs(docs, forced, other_doc)
    expect("injection absent clean run", "pilot:A16:injected_gate_failure" not in rep_clean["stop"])
    # Runner statuses.
    ok = A.runner_status(0, 0, 0, 21)
    expect("runner ok", ok["analysis_status"] == "ok" and ok["gate_allowed"])
    cargo = A.runner_status(101, 0, 0, 21)
    expect("runner cargo_failed precedence",
           cargo["analysis_status"] == "cargo_failed" and not cargo["gate_allowed"]
           and cargo["failure_preserved"])
    expect("runner no_raw", A.runner_status(0, 0, 0, 0)["analysis_status"] == "no_raw")
    expect("runner build fail", A.runner_status(0, 1, 0, 21)["analysis_status"]
           == "build_raw_failed")
    expect("runner analyze fail", A.runner_status(0, 0, 1, 21)["analysis_status"]
           == "analyze_parse_failed")
    expect("runner runtime fail", A.runner_status(0, 0, 0, 21, analyze_runtime_failed=True)
           ["analysis_status"] == "analyze_runtime_failed")
    expect("runner refused env", A.runner_status(0, 0, 0, 21, env_refused=True)
           ["analysis_status"] == "refused_env")
    # Forced other-player with <0.20 push is a fixture failure.
    bad_other = dict(other_doc)
    bad_other["other_player_y_m"] = 0.10
    expect("other-player push <0.20 red", not A.forced_report(forced, bad_other)["pass"])
    # No no-S1 shadow / relative STOP source guard.
    src = open(os.path.join(HERE, "analyze_s7b0c_v16.py"), encoding="utf-8").read()
    for banned in ("ref_no_s1_beat_y", "max_abs_y_no_s1", "max_beatwise_diff_m",
                   "ref_no_s1_replay_ok", "max_abs_y_no_sep + 0.165"):
        expect(f"banned no-S1/relative token absent: {banned}", banned not in src)

    schema = json.load(open(os.path.join(HERE, "schema_v16.json"), encoding="utf-8"))
    per_seed = set(schema["raw"]["per_seed"])
    for key in ("stage", "pair_rows", "pair_decision_rows", "trigger_only",
                "pair_post_pred_m", "window_pair_rows"):
        expect(f"schema per_seed has {key}", key in per_seed)
    expect("schema per_pair has window keys",
           "pair_decision_key" in schema["raw"]["per_pair"]
           and "pair_unique_key" in schema["raw"]["per_pair"])
    src = open(os.path.join(HERE, "analyze_s7b0c_v16.py"), encoding="utf-8").read()
    expect("window pairs gated in analyzer", "for wp in w.get(\"pairs\"" in src)

    result = {"assertions": ASSERTIONS, "errors": ERRORS, "ok": not ERRORS}
    out = os.path.join(HERE, "SELFTEST_RESULT.json")
    if "--out" in sys.argv:
        with open(out, "w", encoding="utf-8") as fh:
            json.dump(result, fh, indent=2, sort_keys=True)
    print(json.dumps(result, sort_keys=True))
    return 0 if not ERRORS else 1


if __name__ == "__main__":
    sys.exit(main())
