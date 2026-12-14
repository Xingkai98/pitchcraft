#!/usr/bin/env python3
"""S7b-0c v16.1 analyzer and gate implementation (fresh; probe-freeze pending).

Reads `PROBE_ROOT/raw/<candidate>/seed-<seed>.json` produced by `build_raw_v16.py`
from `S7B0C_V16_RAW` lines, plus `forced/` records, and writes `analysis.json`.

v16.1 gate pins (prereg r2 §4):
- G8.1 |end_shot_y| <= 0.30; G8.2 |no_sep_end| <= 0.25.
- G8.3 K_i = |offset| + |v0y|*v/(2*A_BRAKE) + C_TRACK + C_DISC + C_TURN;
  C_TRACK = v_cap*DECISION_DT*sin(ALIGN_THRESH), v_cap=min(V_MAX,speed_cap,sqrt(2*A_BRAKE*rem));
  C_DISC=0.065, C_TURN=0, KIN_EPS added at comparison.
- G8.4 carrier aggregate <=0.10 (unsigned), total |sep_push_y|<=0.80, carrier-layer joint
  |kin|+|carrier_y_aggregate_m| <= K_i+0.10. Signed layers are report-only.
- G8.5 hard absolute path checks on the actual and the carrier-only per-beat reference
  (both <=0.60); max_abs_y_no_sep<=0.30 diagnostic; max_abs_y-max_abs_y_no_sep/0.165
  report-only. No relative STOP and no no-S1 shadow exists.
- G8.6 projection_triggers==0 (production counter unchanged), constraint_infeasible==0,
  min margin > -1e-9, endpoint >=2.2, 0.5 s swept >=2.14, sep_inf=0.
- G3 pooled per stage with the exact 1-based entry/exhaustion predicate; 6880 excluded.
- S1 actual pair distance from integrated substeps (`pair_d_actual_min_m`); predicted
  hard only 0<=t_raw<=H_pair and unresolved; future-predicted report-only; unique counts.
  PROJECTION_EPS_M=1e-12 filters recorded displacements only; the counter is unchanged.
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
ALIGN_HYST = 0.0
CARRIER_Y_CAP_M = 0.10
CARRIER_SHARE = 0.12
DRIVE_CARRIER_Y_CAP_M = 0.30
END_SHOT_Y_MAX = 0.30
NO_SEP_END_MAX = 0.25
SEP_PUSH_Y_GUARD = 0.80
MAX_ABS_Y_MAX = 0.60
MAX_ABS_Y_NO_SEP_DIAG = 0.30
Y_SEP_ALLOW_M = 0.165
G3_BAND = 4.203125
G3_P10_MIN = 0.90
G3_P99_MAX = 1.052
G3_MEDIAN_LO = 0.95
G3_MEDIAN_HI = 1.00
G3_PER_SEED_REVIEW_MEDIAN = 0.80
PROJECTION_EPS_M = 1e-12
MATERIAL_PAIR_RESIDUAL_M = 1e-6
SAME_TEAM_MIN_DIST_M = 2.2
SAME_TEAM_SWEPT_MIN_M = 2.14
C_DISC = A_LAT * SIM_DT * SIM_DT
C_TURN = 0.0
D_TURN = math.pi * 0.5 / 4.0  # 0.392699 (G1 carried)
ENTRY_TOL = 0.25

V16_STAGE_RANGES = (
    ("pilot", 6841, 6843),
    ("calibration", 6801, 6840),
    ("sentinel", 6880, 6880),
    ("selection", 6901, 6940),
    ("extension", 6941, 6980),
    ("terminal", 7001, 7200),
)
ARM_IDS = ("A16", "C16", "B16", "M1_s0", "M1_C", "M1_damp", "M1_cap")
PILOT_ARM_COUNT = 7
PILOT_RAW_FILES = 21
FORCED_LEVELS = (0.2, 0.3, 0.4, 0.65, 0.70, 0.75)
LAYER_SIGN_CONVENTION = (
    "carrier_y_layer_m=carrier_y_net_m;carrier_y_aggregate_m=unsigned;"
    "other=sep_push_y-carrier-teammate"
)


def runner_status(cargo_exit, build_raw_exit, analyze_exit, raw_count, env_refused=False,
                  analyze_runtime_failed=False):
    """Runner status precedence (prereg §5.2).

    `ok` means the WHOLE stage passed. Analysis success never overrides a cargo
    failure; gate evaluation is allowed only for `ok`.
    """
    if env_refused:
        return {"analysis_status": "refused_env", "failure_preserved": False,
                "gate_allowed": False, "exit": 2}
    if raw_count == 0:
        return {"analysis_status": "no_raw", "failure_preserved": True,
                "gate_allowed": False, "exit": 4}
    if build_raw_exit != 0:
        return {"analysis_status": "build_raw_failed", "failure_preserved": True,
                "gate_allowed": False, "exit": 4}
    if analyze_runtime_failed:
        return {"analysis_status": "analyze_runtime_failed", "failure_preserved": True,
                "gate_allowed": False, "exit": 4}
    if analyze_exit != 0:
        return {"analysis_status": "analyze_parse_failed", "failure_preserved": True,
                "gate_allowed": False, "exit": 4}
    if cargo_exit != 0:
        # Complete raw + successful analysis still preserves the cargo failure and
        # forbids gate evaluation.
        return {"analysis_status": "cargo_failed", "failure_preserved": True,
                "gate_allowed": False, "exit": 4}
    return {"analysis_status": "ok", "failure_preserved": True,
            "gate_allowed": True, "exit": 0}


def stage_of(seed):
    for name, lo, hi in V16_STAGE_RANGES:
        if lo <= int(seed) <= hi:
            return name
    return "other"


def finite(v):
    return isinstance(v, (int, float)) and math.isfinite(float(v))


def fnum(d, key, default=0.0):
    """Numeric field or `default` for null/missing (STOP evidence is separate)."""
    v = d.get(key)
    return float(v) if finite(v) else default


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


def v_cap(rem, speed_cap=CARRIER_SPEED_MS):
    return min(9.5, speed_cap, math.sqrt(2.0 * A_BRAKE * max(rem, 0.0)))


def c_track(rem, speed_cap=CARRIER_SPEED_MS):
    return v_cap(rem, speed_cap) * DECISION_DT * math.sin(ALIGN_THRESH)


def k_i_v16(offset_i, v0y_i, v_i, rem_i, speed_cap=CARRIER_SPEED_MS):
    return (
        abs(offset_i)
        + abs(v0y_i) * v_i / (2.0 * A_BRAKE)
        + c_track(rem_i, speed_cap)
        + C_DISC
        + C_TURN
    )


def joint_ok(kin_dy, carrier_y_aggregate_m, k_i):
    return abs(kin_dy) + abs(carrier_y_aggregate_m) <= k_i + CARRIER_Y_CAP_M + KIN_EPS


def movement(dr):
    return [d for d in dr.get("decisions", []) if d.get("movement")]


def movement_with_end(dr):
    return [d for d in movement(dr) if d.get("has_end") is True]


def _first_cap_index(mov):
    caps = [d.get("decision_idx") for d in mov if d.get("cap_reached")]
    return min(caps) if caps else None


def g3_eligible(mov, idx0, dec, dr):
    """Exact v16.1 §4.5 predicate (1-based exclusion semantics)."""
    if idx0 == 0:
        return False
    if not finite(dec.get("rem")) or dec["rem"] <= G3_BAND + 1e-12:
        return False
    first_cap = _first_cap_index(mov)
    if first_cap is not None and dec.get("decision_idx", 0) <= first_cap:
        return False
    u0 = dec.get("dir", 1.0) * dec.get("v0x", 0.0)
    if abs(u0) > CARRIER_SPEED_MS + CAP_EPS:
        return False
    if dr.get("exhausted"):
        entry_idx = dr.get("entry_decision_index", 0)
        if entry_idx and dec.get("decision_idx") == entry_idx - 1:
            return False
    return True


def gate3_ratios(drives):
    vals = []
    for dr in drives:
        mov = movement_with_end(dr)
        for i, d in enumerate(mov):
            if not g3_eligible(mov, i, d, dr):
                continue
            if finite(d.get("planned_dx")):
                vals.append(d["planned_dx"] / (CARRIER_SPEED_MS * DECISION_DT))
    return vals


def gate3_population_fails(drives):
    """§4.5 exclusions 6: missing/non-finite population fields are STOP evidence."""
    fails = []
    for dr in drives:
        mov = movement(dr)
        if dr.get("exhausted") and not dr.get("entry_decision_index"):
            fails.append("G3 exhausted drive missing entry_decision_index")
        for d in mov:
            if not finite(d.get("rem")):
                fails.append("G3 missing/non-finite rem")
            if not finite(d.get("planned_dx")):
                fails.append("G3 missing/non-finite planned_dx")
    return fails


def gate3(vals):
    n = len(vals)
    med = median(vals)
    p10 = pct(vals, 0.10)
    p99 = pct(vals, 0.99)
    ok = (
        n >= 10
        and G3_MEDIAN_LO <= med <= G3_MEDIAN_HI
        and p10 >= G3_P10_MIN
        and p99 <= G3_P99_MAX
    )
    return {"pass": ok, "n": n, "median": med, "p10": p10, "p99": p99}


def b16_direction_fail(vals):
    if len(vals) < 10:
        return False  # n<10 is inconclusive, handled as a separate STOP.
    return median(vals) < G3_MEDIAN_LO or pct(vals, 0.10) < G3_P10_MIN


def _pair_projection_trigger(p):
    """Analyzer 1e-12 filter on recorded projection displacement.

    The production counter (`projection_triggers`) is unchanged; a recorded
    displacement <=1e-12 is numeric (`projection_epsilon`), not a trigger.
    """
    vals = [
        p.get("clip_remainder_projected_m"),
        p.get("absorbed_m"),
    ]
    return any(finite(v) and abs(v) > PROJECTION_EPS_M for v in vals)


def pair_stop(p):
    """v16.1 §4.6 unique-pair STOP predicate (actual/predicted/unresolved)."""
    fails = []
    actual = p.get("pair_d_actual_min_m")
    if not finite(actual):
        fails.append("S1 actual pair distance missing")
    elif actual < SAME_TEAM_MIN_DIST_M - 1e-9:
        fails.append(f"S1 actual pair {actual} <2.2")
    t_raw = p.get("pair_t_close_raw_s")
    h = p.get("pair_horizon_s")
    if not finite(t_raw) or not finite(h):
        fails.append("S1 raw t*/horizon missing")
    else:
        within = 0.0 <= t_raw <= h
        d_horizon = p.get("pair_d_pred_in_horizon_m")
        post = p.get("pair_post_pred_m")
        unresolved = finite(post) and post < SAME_TEAM_MIN_DIST_M - 1e-9
        predicted_hard = within and finite(d_horizon) and d_horizon < SAME_TEAM_MIN_DIST_M - 1e-9 and unresolved
        if predicted_hard:
            fails.append("S1 predicted in-horizon unresolved <2.2")
        if p.get("pair_future_predicted") and not (t_raw > h):
            fails.append("S1 future-predicted misclassified")
    # `pair_infeasible` is pairing evidence, never a STOP by itself (§4.6).
    if p.get("prediction_clipped"):
        recorded = [
            p.get("absorbed_m"),
            p.get("clip_remainder_projected_m"),
            p.get("clip_remainder_residual_m"),
        ]
        has_record = any(
            finite(v) and abs(v) > 0.0 for v in recorded
        )
        trigger = _pair_projection_trigger(p)
        numeric = any(finite(v) for v in recorded) and not trigger
        if p.get("pair_infeasible"):
            pass  # recorded absorption/pairing path
        elif has_record:
            pass
        elif trigger:
            fails.append("S1 unpaired prediction_clipped")
        elif not numeric:
            fails.append("S1 unpaired prediction_clipped")
        # else: a recorded displacement <=1e-12 is projection_epsilon numeric,
        # not a trigger; the production counter is unchanged.
    return fails


def pair_evidence_fails(p):
    """§4.6 pair STOPs plus remainder sign evidence (decisions and windows)."""
    fails = list(pair_stop(p))
    psv = p.get("pre_share_vec_m")
    raw_req_y = psv[1] if isinstance(psv, list) and len(psv) == 2 else None
    if finite(raw_req_y) and abs(raw_req_y) > 1e-9:
        want = -1.0 if raw_req_y > 0 else 1.0
        if p.get("cap_clipped"):
            sign = p.get("teammate_y_remainder_sign")
            if not finite(sign) or sign != want:
                fails.append("S1 teammate remainder sign not opposite raw carrier request")
        if p.get("clip_remainder_present"):
            sign = p.get("clip_remainder_sign")
            if not finite(sign) or sign != want:
                fails.append("S1 clip remainder sign not opposite raw carrier request")
    return fails


def pair_counts(p):
    """Unordered (a,b) and the raw decision/unique keys for counting."""
    lo, hi = sorted((p.get("a"), p.get("b")))
    uk = p.get("pair_unique_key") or f"{lo}-{hi}"
    dk = p.get("pair_decision_key") or uk
    return lo, hi, dk, uk


def layer_closure(dec):
    """Signed report-only closure: carrier layer is carrier_y_net_m, not the unsigned agg."""
    carrier = dec.get("carrier_y_layer_m")
    teammate = dec.get("teammate_y_layer_m")
    total = dec.get("sep_push_y")
    if not (finite(carrier) and finite(teammate) and finite(total)):
        return float("nan"), ["layer fields missing"]
    fails = []
    # The signed carrier layer must be carrier_y_net_m, never the unsigned
    # aggregate; this catches the aggregate-as-signed-layer mutation.
    net = dec.get("carrier_y_net_m")
    if not finite(net) or abs(carrier - net) > 1e-12:
        fails.append("carrier_y_layer_m != carrier_y_net_m")
    return total - carrier - teammate, fails


def gate8_decision(dec):
    checks = {}
    fails = []
    carrier_agg = dec.get("carrier_y_aggregate_m")
    kin = dec.get("kin_dy")
    sep = dec.get("sep_push_y")
    # The K_i oracle is recomputed from the pinned state, not trusted from raw.
    state_ok = all(
        finite(dec.get(key))
        for key in ("offset_i", "v0x", "v0y", "rem", "kin_dy", "carrier_y_aggregate_m")
    )
    if state_ok:
        k = k_i_v16(
            dec["offset_i"],
            dec["v0y"],
            math.hypot(dec["v0x"], dec["v0y"]),
            dec["rem"],
        )
    else:
        k = float("nan")
    checks["state_fields"] = state_ok
    checks["kin"] = state_ok and finite(kin) and abs(kin) <= k + KIN_EPS
    checks["carrier_aggregate"] = finite(carrier_agg) and abs(carrier_agg) <= CARRIER_Y_CAP_M + KIN_EPS
    checks["sep_guard"] = finite(sep) and abs(sep) <= SEP_PUSH_Y_GUARD + KIN_EPS
    checks["joint"] = (
        finite(kin) and finite(carrier_agg) and joint_ok(kin, carrier_agg, k)
    )
    checks["endpoint"] = finite(dec.get("endpoint_min_margin")) and dec["endpoint_min_margin"] >= -1e-9
    checks["swept_0_5"] = finite(dec.get("min_swept")) and dec["min_swept"] >= SAME_TEAM_SWEPT_MIN_M - 1e-9
    checks["projection"] = dec.get("projection_triggers") == 0
    checks["sep_infeasible"] = dec.get("constraint_infeasible_count") == 0
    checks["min_margin"] = finite(dec.get("min_separation_margin_m")) and dec["min_separation_margin_m"] > -1e-9
    checks["sep_dx_recorded"] = dec.get("sep_dx_internal_recorded") is True
    checks["sep_push_pre_recorded"] = finite(dec.get("sep_push_y_pre_exemption"))
    checks["has_end"] = dec.get("has_end") is True
    # M1 integrity counters.
    checks["align_transitions"] = (
        finite(dec.get("align_transitions")) and dec["align_transitions"] <= 4
    )
    checks["turn_phase_speed"] = (
        finite(dec.get("turn_phase_speed_max"))
        and dec["turn_phase_speed_max"] <= V_EPS + KIN_EPS
    )
    checks["align_hysteresis"] = (
        finite(dec.get("align_hysteresis"))
        and dec["align_hysteresis"] == ALIGN_HYST
    )
    for name, ok in checks.items():
        if not ok:
            fails.append(f"G8 decision {dec.get('decision_idx')}: {name}")
    # Signed report-only layers: every movement decision must record all three
    # finite layer fields; no gate may consume the closure term.
    _, lf = layer_closure(dec)
    fails.extend(lf)
    # S1 per-pair actual/predicted/unique evidence.
    pairs = dec.get("pairs", []) or []
    for p in pairs:
        fails.extend(pair_stop(p))
    return {"checks": checks, "fails": fails, "k_i": k}


def gate8_drive(dr):
    fails = []
    mov = movement_with_end(dr)
    y_entry = dr.get("y_entry")
    complete = bool(dr.get("complete", True))
    # Per-beat carrier-only reference: required for every movement decision.
    ref_beats = [d.get("ref_beat_y") for d in mov]
    if mov and any(not finite(v) for v in ref_beats):
        fails.append("G8.5 missing per-beat carrier-only ref_beat_y")
    end_shot_y = None
    max_abs_y = 0.0
    max_abs_y_no_sep = 0.0
    if mov and finite(y_entry):
        last = mov[-1].get("raw_actual_end_y")
        end_shot_y = (last - y_entry) if finite(last) else None
        max_abs_y = max(
            (abs(d["raw_actual_end_y"] - y_entry)
             for d in mov if finite(d.get("raw_actual_end_y"))),
            default=0.0,
        )
        max_abs_y_no_sep = max(
            (abs(d["ref_beat_y"] - y_entry)
             for d in mov if finite(d.get("ref_beat_y"))),
            default=0.0,
        )
    else:
        # P5b: no movement endpoint; entry y == y_entry by definition.
        end_shot_y = 0.0 if complete else None
    no_sep_end = dr.get("no_sep_end")
    if dr.get("layer_sign_convention") != LAYER_SIGN_CONVENTION:
        fails.append("G8.4 missing/incorrect layer_sign_convention")
    if dr.get("candidate") in ("A16", "C16") and dr.get("ref_m1_flags") is not True:
        fails.append("G8.5 default/current-y reference (ref_m1_flags!=true)")
    # Window endpoint evidence (hold/expiry/shared Window segment).
    win_fails = []
    win_max_abs = 0.0
    win_end_y = None
    for w in dr.get("window_docs", []) or []:
        if not w.get("segment_ran", False):
            continue
        if w.get("projection_triggers") != 0:
            win_fails.append("Window G8.6 projection_triggers")
        if w.get("constraint_infeasible_count") != 0:
            win_fails.append("Window G8.6 constraint_infeasible_count")
        if not finite(w.get("endpoint_min_margin")) or w["endpoint_min_margin"] < -1e-9:
            win_fails.append("Window G8.6 endpoint<2.2")
        if not finite(w.get("min_swept")) or w["min_swept"] < SAME_TEAM_SWEPT_MIN_M - 1e-9:
            win_fails.append("Window G8.6 swept<2.14")
        if not finite(w.get("min_margin")) or w["min_margin"] <= -1e-9:
            win_fails.append("Window G8.6 min margin")
        agg = w.get("carrier_y_aggregate_m")
        if not finite(agg) or abs(agg) > CARRIER_Y_CAP_M + KIN_EPS:
            win_fails.append("Window G8.4 carrier aggregate")
        for wp in w.get("pairs", []) or []:
            win_fails.extend(pair_evidence_fails(wp))
        if finite(w.get("carrier_end_y")) and finite(y_entry):
            win_max_abs = max(win_max_abs, abs(w["carrier_end_y"] - y_entry))
            win_end_y = w["carrier_end_y"]
    if dr.get("window_docs"):
        # Window endpoints feed the 0.5 s path reading, not the G8.1 end-shot-y
        # definition (last raw_actual_end_y, r2 §4.1).
        max_abs_y = max(max_abs_y, win_max_abs)
    rel = max_abs_y - max_abs_y_no_sep
    checks = {
        # G8.1 end shot-y is a completed-drive check. G8.2 no-sep and the
        # G8.4/G8.5 path-quality checks apply to every drive's recorded beats,
        # including incomplete drives (§4.4/§7.2 have no completion exemption).
        "end_ok": (not complete)
        or (finite(end_shot_y) and abs(end_shot_y) <= END_SHOT_Y_MAX + KIN_EPS),
        "no_sep_ok": finite(no_sep_end)
        and abs(no_sep_end) <= NO_SEP_END_MAX + KIN_EPS,
        "actual_path_ok": max_abs_y <= MAX_ABS_Y_MAX + KIN_EPS,
        "ref_path_ok": max_abs_y_no_sep <= MAX_ABS_Y_MAX + KIN_EPS,
    }
    for name, ok in checks.items():
        if not ok:
            fails.append(f"G8.{name}")
    if mov:
        for d in mov:
            fails.extend(gate8_decision(d)["fails"])
    fails.extend(win_fails)
    return {
        "pass": not fails,
        "fails": fails,
        "end_shot_y": end_shot_y,
        "no_sep_end": no_sep_end,
        "max_abs_y": max_abs_y,
        "max_abs_y_no_sep": max_abs_y_no_sep,
        "max_abs_y_minus_no_sep_report_only": rel,
        "max_abs_y_no_sep_le_030_diagnostic": max_abs_y_no_sep <= MAX_ABS_Y_NO_SEP_DIAG + KIN_EPS,
        "relative_over_0165_report_only": rel > Y_SEP_ALLOW_M,
        "window_fails": win_fails,
    }


def gate8(drives):
    fails = []
    drives_report = []
    for dr in drives:
        g = gate8_drive(dr)
        drives_report.append(g)
        fails.extend(g["fails"])
    return {"pass": not fails, "fails": fails, "drives": drives_report}


def s1_gate(drives):
    fails = []
    real_share = 0
    carrier_pairs = 0
    fallback = 0
    pair_rows = 0
    decision_keys = set()
    unique_keys = set()
    actual_hard = set()
    predicted_hard = set()
    future = set()
    for drive_idx, dr in enumerate(drives):
        fallback += int(dr.get("fallback_0_5_count", 0))
        for dec in movement(dr):
            if dec.get("cap_violation"):
                fails.append("S1 carrier aggregate cap violation")
            if not finite(dec.get("sep_push_y")):
                fails.append("S1 sep_push_y missing")
            _, lf = layer_closure(dec)
            fails.extend(lf)
            for p in dec.get("pairs", []) or []:
                pair_rows += 1
                carrier_pairs += 1
                lo, hi, dk, uk = pair_counts(p)
                decision_keys.add(p.get("pair_decision_key")
                                  or (drive_idx, dec.get("decision_idx"), lo, hi))
                unique_keys.add(p.get("pair_unique_key") or (drive_idx, lo, hi))
                if p.get("pair_actual_hard"):
                    actual_hard.add(p.get("pair_unique_key") or (drive_idx, lo, hi))
                if p.get("pair_predicted_hard"):
                    predicted_hard.add(p.get("pair_unique_key") or (drive_idx, lo, hi))
                if p.get("pair_future_predicted"):
                    future.add(p.get("pair_unique_key") or (drive_idx, lo, hi))
                if finite(p.get("carrier_share")) and abs(p["carrier_share"] - CARRIER_SHARE) < 1e-12:
                    if abs(p.get("carrier_delta_m", [0, 0])[1]) > 1e-12:
                        real_share += 1
                elif finite(p.get("carrier_share")) and abs(p["carrier_share"] - 0.5) < 1e-12:
                    fails.append("S1 0.5 share observed")
                fails.extend(pair_evidence_fails(p))
        for w in dr.get("window_docs", []) or []:
            if not w.get("segment_ran", False):
                continue
            fallback += int(w.get("fallback_0_5_count", 0))
            agg = w.get("carrier_y_aggregate_m")
            if not finite(agg) or abs(agg) > CARRIER_Y_CAP_M + KIN_EPS:
                fails.append("S1 Window carrier aggregate cap violation")
            wpairs = w.get("pairs", []) or []
            for p in wpairs:
                pair_rows += 1
                carrier_pairs += 1
                lo, hi, _, uk = pair_counts(p)
                uk = p.get("pair_unique_key") or (drive_idx, "window", lo, hi)
                decision_keys.add(p.get("pair_decision_key")
                                  or (drive_idx, "window", w.get("t"), lo, hi))
                unique_keys.add(uk)
                if p.get("pair_actual_hard"):
                    actual_hard.add(uk)
                if p.get("pair_predicted_hard"):
                    predicted_hard.add(uk)
                if p.get("pair_future_predicted"):
                    future.add(uk)
                if finite(p.get("carrier_share")) and abs(p["carrier_share"] - CARRIER_SHARE) < 1e-12:
                    if abs(p.get("carrier_delta_m", [0, 0])[1]) > 1e-12:
                        real_share += 1
                elif finite(p.get("carrier_share")) and abs(p["carrier_share"] - 0.5) < 1e-12:
                    fails.append("S1 Window 0.5 share observed")
                fails.extend(pair_evidence_fails(p))
            if not wpairs:
                real_share += int(w.get("carrier_share_0_12_count", 0))
                carrier_pairs += int(w.get("carrier_prediction_pairs", 0))
    if fallback > 0:
        fails.append("S1 0.5 fallback observed")
    return {
        "pass": not fails,
        "fails": fails,
        "real_share": real_share,
        "carrier_pairs": carrier_pairs,
        "fallback_0_5": fallback,
        "pair_rows": pair_rows,
        "pair_decision_rows": len(decision_keys),
        "unique_pairs": len(unique_keys),
        "actual_hard_pairs": len(actual_hard),
        "predicted_hard_pairs": len(predicted_hard),
        "future_predicted_pairs": len(future),
    }


def anti_vacuity(docs):
    fails = []
    for doc in docs:
        seed = doc.get("seed")
        drives = doc.get("drive_docs", [])
        if not drives:
            fails.append(f"seed {seed}: zero drives")
        mov = [d for dr in drives for d in movement(dr)]
        p5b = sum(1 for dr in drives if dr.get("p5b"))
        if len(mov) < 1 and p5b < 1:
            fails.append(f"seed {seed}: no movement/P5b")
        if any(not d.get("has_end") for d in mov):
            fails.append(f"seed {seed}: movement decision missing endpoint")
        for key in ("zero_rng_violations", "call_site_violations", "orphan_decisions", "boundary_crossings"):
            if doc.get(key, 0) != 0:
                fails.append(f"seed {seed}: {key}")
        if doc.get("fallback_0_5_count", 0) != 0:
            fails.append(f"seed {seed}: 0.5 fallback")
        if doc.get("missing_nominal"):
            fails.append(f"seed {seed}: missing nominal")
        if doc.get("missing_ref_beat"):
            fails.append(f"seed {seed}: missing per-beat carrier-only reference")
        if doc.get("reported_y_mismatch"):
            fails.append(f"seed {seed}: reported_y != raw")
        if doc.get("coordinate_restore_detected"):
            fails.append(f"seed {seed}: coordinate_restore_detected")
        if doc.get("pair_infeasible"):
            fails.append(f"seed {seed}: pair infeasible")
        if doc.get("cap_violation"):
            fails.append(f"seed {seed}: carrier aggregate cap violation")
    return {"pass": not fails, "fails": fails}


def collection_check(docs, forced_docs):
    """Collection completeness is checked before any gate assert."""
    arms = {d.get("candidate") for d in docs}
    return {
        "arms_collected": len(arms),
        "raw_files": len(docs),
        "forced_levels_collected": len(forced_docs),
        "ok": len(arms) == PILOT_ARM_COUNT
        and len(docs) == PILOT_RAW_FILES
        and len(forced_docs) == len(FORCED_LEVELS),
        "arms": sorted(a for a in arms if a),
    }


def forced_report(forced_docs, other_doc=None):
    fails = []
    levels = sorted(float(d.get("level")) for d in forced_docs)
    if levels != sorted(FORCED_LEVELS):
        fails.append(f"forced levels {levels} != {list(FORCED_LEVELS)}")
    for d in forced_docs:
        if not d.get("pass", False):
            fails.append(f"forced level {d.get('level')} failed")
        if float(d.get("turn_phase_speed_max", 0.0)) > V_EPS + KIN_EPS:
            fails.append(f"forced level {d.get('level')} turn speed >V_EPS")
        if d.get("actual_hard") or d.get("predicted_hard"):
            fails.append(f"forced level {d.get('level')} pair hard")
    report = {"pass": not fails, "fails": fails, "levels": levels}
    if other_doc:
        other = float(other_doc.get("other_player_y_m", 0.0))
        total = float(other_doc.get("total_sep_push_y", 0.0))
        rel = float(other_doc.get("max_abs_y_minus_no_sep", 0.0))
        report["other_player"] = {
            "other_player_y_m": other,
            "total_sep_push_y": total,
            "carrier_y_layer_m": other_doc.get("carrier_y_layer_m"),
            "teammate_y_layer_m": other_doc.get("teammate_y_layer_m"),
            "max_abs_y_minus_no_sep_report_only": rel,
            "old_relative_gt_0165_report_only": rel > Y_SEP_ALLOW_M,
            "other_layer_ge_020": abs(other) >= 0.20,
            "total_le_080": abs(total) <= SEP_PUSH_Y_GUARD + KIN_EPS,
            "no_no_s1_reference": True,
            "no_relative_stop": True,
        }
        if abs(other) < 0.20:
            report["fails"].append("forced other-player |push| <0.20")
        if abs(total) > SEP_PUSH_Y_GUARD + KIN_EPS:
            report["fails"].append("forced other-player total sep >0.80")
        if other_doc.get("layers_ok") is not True:
            report["fails"].append("forced other-player G8.4 layers")
        if other_doc.get("path_ok") is not True:
            report["fails"].append("forced other-player 0.60 path checks")
        if other_doc.get("actual_hard") is True:
            report["fails"].append("forced other-player actual pair <2.2")
        if report["fails"]:
            report["pass"] = False
    return report


def classify_transient(dr):
    mov = movement(dr)
    transient = set()
    runs = []
    run = None
    for d in mov:
        u0 = fnum(d, "dir", 1.0) * fnum(d, "v0x")
        u1 = fnum(d, "dir", 1.0) * fnum(d, "v1x")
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


def angle_eq(a, b, eps=1e-9):
    if not finite(a) or not finite(b):
        return False
    d = math.atan2(math.sin(a - b), math.cos(a - b))
    return abs(d) <= eps


def check_heading(d):
    fails = []
    for tag in ("start", "post"):
        vx = d.get("v0x" if tag == "start" else "v1x")
        vy = d.get("v0y" if tag == "start" else "v1y")
        h = d.get(f"heading_{tag}")
        if not finite(vx) or not finite(vy) or not finite(h):
            fails.append(f"heading_{tag}_missing")
            continue
        if math.hypot(vx, vy) > V_EPS and not angle_eq(h, math.atan2(vy, vx)):
            fails.append(f"heading_{tag}_not_atan2")
    return fails


def gate1(drives):
    """Carried G1 (report-only in pilot, diagnostics in calibration, hard at selection)."""
    out = {"fails": [], "stop": False, "transient": 0, "steady": 0,
           "first_decision_transient": 0, "zero_crossing": 0, "high_lateral": 0,
           "run_sum_fails": 0, "last_u_post_fails": 0, "heading_fails": 0, "null_sep": 0}
    for dr in drives:
        runs, tr = classify_transient(dr)
        tr_ids = {id(d) for d in tr}
        mov = movement(dr)
        out["transient"] += len(tr)
        out["steady"] += len(mov) - len(tr)
        if mov and fnum(dr, "dir", fnum(mov[0], "dir", 1.0)) * fnum(mov[0], "v0x") <= 0.0:
            out["first_decision_transient"] += 1
        for d in mov:
            if d.get("has_end") is not True:
                out["fails"].append("G1 movement decision missing endpoint")
                continue
            u0 = fnum(d, "dir", 1.0) * fnum(d, "v0x")
            u1 = fnum(d, "dir", 1.0) * fnum(d, "v1x")
            if u0 > 0.0 and u1 < 0.0:
                out["zero_crossing"] += 1
            if d.get("sep_dx_internal_recorded") is not True:
                out["null_sep"] += 1
                continue
            sep = d.get("sep_dx_internal")
            actual = fnum(d, "actual_dx")
            if not finite(sep):
                out["null_sep"] += 1
                continue
            diff = actual - sep
            sp0 = math.hypot(fnum(d, "v0x"), fnum(d, "v0y"))
            sp1 = math.hypot(fnum(d, "v1x"), fnum(d, "v1y"))
            d_brake = max(abs(u0) * sp0, abs(u1) * sp1) / (2.0 * A_BRAKE)
            d_rev = d_brake + D_TURN
            if id(d) in tr_ids:
                if diff < -d_rev:
                    out["fails"].append(f"G1 transient {dr.get('origin')}@{d.get('t')}")
                if abs(fnum(d, "v1y")) >= 1.0:
                    out["high_lateral"] += 1
            elif diff < -0.05:
                out["fails"].append(f"G1 steady {dr.get('origin')}@{d.get('t')}")
            hf = check_heading(d)
            if hf:
                out["heading_fails"] += 1
                out["fails"].extend(f"G1 {x}" for x in hf)
            if d.get("k_rev_used") is True:
                out["fails"].append("G1 K_REV used")
        for run in runs:
            total = 0.0
            bound = 0.0
            for d in run:
                total += fnum(d, "actual_dx") - fnum(d, "sep_dx_internal")
                u0 = fnum(d, "dir", 1.0) * fnum(d, "v0x")
                u1 = fnum(d, "dir", 1.0) * fnum(d, "v1x")
                sp0 = math.hypot(fnum(d, "v0x"), fnum(d, "v0y"))
                sp1 = math.hypot(fnum(d, "v1x"), fnum(d, "v1y"))
                bound += max(abs(u0) * sp0, abs(u1) * sp1) / (2.0 * A_BRAKE) + D_TURN
            if total < -bound:
                out["run_sum_fails"] += 1
                out["fails"].append(f"G1 run_sum {dr.get('origin')}")
        if mov:
            last = mov[-1]
            if fnum(last, "dir", 1.0) * fnum(last, "v1x") < 0.0:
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
            if d.get("has_end") is not True:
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
        backward = fnum(dr, "backward_push_sum")
        rounds = int(math.ceil(backward / (CARRIER_SPEED_MS * DECISION_DT))) if backward > 0 else 0
        if dr.get("exhausted"):
            out["fails"].append("G4 exhausted")
            continue
        entry_idx = dr.get("entry_decision_index", 0)
        ref_idx = dr.get("ref_entry_index", 0)
        if entry_idx > ref_idx + rounds:
            out["fails"].append("G4 index")
        if abs(fnum(dr, "entry_u")) < CARRIER_SPEED_MS:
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
        if not dr.get("entry") or dr.get("exhausted"):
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


def pilot_floors(docs, stop_candidate="A16"):
    """Pilot aggregate/per-seed floors (§6.3).

    Population floors count A16+C16 drives. Candidate-specific S1/pair failures
    are STOP-bearing only for `stop_candidate`; C16 failures are pre-declared
    non-selection, not a run-level STOP.
    """
    ac = [d for d in docs if d.get("candidate") in ("A16", "C16")]
    drives = [dr for d in ac for dr in d.get("drive_docs", [])]
    fails = []
    for doc in ac:
        if doc.get("candidate") != stop_candidate:
            continue  # C16-only per-seed failure is non-selection, not STOP
        if len(doc.get("drive_docs", [])) < 1:
            fails.append(f"{doc.get('candidate')}:seed{doc.get('seed')}:zero_drives")
        mov = sum(1 for dr in doc.get("drive_docs", []) for d in movement(dr))
        p5b = sum(1 for dr in doc.get("drive_docs", []) if dr.get("p5b"))
        if mov < 1 and p5b < 1:
            fails.append(f"{doc.get('candidate')}:seed{doc.get('seed')}:no_movement_or_p5b")
    if not any(dr.get("origin") == "pass_caught" for dr in drives):
        fails.append("pilot:pass_caught_floor")
    if not any(dr.get("origin") == "open_play" for dr in drives):
        fails.append("pilot:open_play_floor")
    contacts = sum(
        1
        for dr in drives
        for dec in movement(dr)
        if finite(dec.get("sep_push_y_pre_exemption"))
        and abs(dec["sep_push_y_pre_exemption"]) > 1e-9
    )
    if contacts < 1:
        fails.append("pilot:natural_contact_floor")
    stop_drives = [
        dr for d in ac if d.get("candidate") == stop_candidate
        for dr in d.get("drive_docs", [])
    ]
    s1 = s1_gate(stop_drives)
    if s1["real_share"] < 1:
        fails.append("pilot:real_0_12_floor")
    if s1["carrier_pairs"] < 1:
        fails.append("pilot:carrier_pair_floor")
    fails.extend(s1["fails"])
    return {"pass": not fails, "fails": fails, "natural_contacts": contacts,
            "real_share": s1["real_share"], "carrier_pairs": s1["carrier_pairs"],
            "stop_candidate": stop_candidate}


def stage_floors(docs, mult=1):
    """§6.3 40-seed floors; `mult=2` is the selection+extension pooled rule."""
    drives = [dr for d in docs for dr in d.get("drive_docs", [])]
    if not drives:
        return {"pass": False, "fails": ["no drives"], "n_docs": len(docs)}
    def count(pred):
        return sum(1 for dr in drives if pred(dr))
    transient = sum(len(classify_transient(dr)[1]) for dr in drives)
    steady = sum(len(movement(dr)) - len(classify_transient(dr)[1]) for dr in drives)
    contacts = sum(
        1
        for dr in drives
        for dec in movement(dr)
        if finite(dec.get("sep_push_y_pre_exemption"))
        and abs(dec["sep_push_y_pre_exemption"]) > 1e-9
    )
    s1 = s1_gate(drives)
    checks = {
        f"p5a>={20*mult}": count(lambda d: bool(d.get("p5a"))) >= 20 * mult,
        f"p5b>={20*mult}": count(lambda d: bool(d.get("p5b"))) >= 20 * mult,
        f"transient>={20*mult}": transient >= 20 * mult,
        f"steady>={20*mult}": steady >= 20 * mult,
        f"reachable>={20*mult}": count(lambda d: bool(d.get("reachable"))) >= 20 * mult,
        f"natural_contacts>={20*mult}": contacts >= 20 * mult,
        f"cap>={2*mult}": count(lambda d: bool(d.get("cap_drive"))) >= 2 * mult,
        f"first_transient>={2*mult}": count(lambda d: bool(d.get("first_transient"))) >= 2 * mult,
        f"open_play>={20*mult}": count(lambda d: d.get("origin") == "open_play") >= 20 * mult,
        f"pass_caught>={20*mult}": count(lambda d: d.get("origin") == "pass_caught") >= 20 * mult,
        f"long_rem>={5*mult}": count(lambda d: bool(d.get("long_rem"))) >= 5 * mult,
        "real_0_12>=1": s1["real_share"] >= 1,
    }
    fails = [k for k, ok in checks.items() if not ok]
    fails.extend(s1["fails"])
    return {"pass": not fails, "fails": fails, "checks": checks,
            "n_docs": len(docs), "mult": mult}


def candidate_gates(drives):
    vals = gate3_ratios(drives)
    g3_pop_fails = gate3_population_fails(drives)
    g3 = gate3(vals)
    if g3_pop_fails:
        g3 = dict(g3)
        g3["pass"] = False
        g3["population_fails"] = g3_pop_fails
    return {
        "g1_report": gate1(drives),
        "g2_report": gate2(drives),
        "g3": g3,
        "g4_report": gate4(drives),
        "g5_report": gate5(drives, "report"),
        "g8": gate8(drives),
        "s1": s1_gate(drives),
    }


def analyze_docs(docs, forced_docs, other_doc=None):
    by_stage = {}
    for doc in docs:
        by_stage.setdefault(stage_of(doc.get("seed")), []).append(doc)
    report = {
        "schema": "v16.1",
        "gates": {},
        "stop": [],
        "report_only": [],
        "strata": {},
        "collection": {},
        "forced": {"pass": True, "not_applicable": True},
        "layer_sign_convention": LAYER_SIGN_CONVENTION,
        "no_no_s1_shadow": True,
        "relative_stop_absent": True,
    }
    if "pilot" in by_stage:
        report["forced"] = forced_report(forced_docs, other_doc)
    if "pilot" in by_stage:
        pilot_docs = by_stage["pilot"]
        coll = collection_check(pilot_docs, forced_docs)
        report["collection"]["pilot"] = coll
        if not coll["ok"]:
            report["stop"].append("pilot:collection_incomplete")
        if not report["forced"]["pass"]:
            report["stop"].extend(f"pilot:{x}" for x in report["forced"]["fails"])
        by_cand = {}
        for doc in pilot_docs:
            by_cand.setdefault(doc.get("candidate"), []).append(doc)
        for cand in ARM_IDS:
            cand_docs = by_cand.get(cand, [])
            if not cand_docs:
                continue
            drives = [dr for d in cand_docs for dr in d.get("drive_docs", [])]
            gates = candidate_gates(drives)
            report["gates"].setdefault("pilot", {})[cand] = {
                "g1_report_only": gates["g1_report"],
                "g2_report_only": gates["g2_report"],
                "g3": gates["g3"],
                "g3_per_seed_report_only": {},
                "g4_report_only": gates["g4_report"],
                "g5_report_only": gates["g5_report"],
                "g8": gates["g8"],
                "s1": gates["s1"],
                "anti_vacuity": anti_vacuity(cand_docs),
            }
            # Per-seed G3 is report-only with the 0.80 wide review condition.
            for d in cand_docs:
                per = gate3(gate3_ratios(d.get("drive_docs", [])))
                report["gates"]["pilot"][cand]["g3_per_seed_report_only"][d.get("seed")] = per
                if (
                    cand in ("A16", "C16")
                    and per["n"] >= 10
                    and finite(per["median"])
                    and per["median"] < G3_PER_SEED_REVIEW_MEDIAN
                ):
                    report["report_only"].append(
                        f"pilot:{cand}:seed{d.get('seed')}:per_seed_median<{G3_PER_SEED_REVIEW_MEDIAN}_requires_attribution"
                    )
            if cand == "A16":
                if not gates["g8"]["pass"]:
                    report["stop"].extend(f"pilot:{cand}:{x}" for x in gates["g8"]["fails"])
                if not gates["g3"]["pass"]:
                    report["stop"].append(
                        f"pilot:{cand}:G3 pooled n={gates['g3']['n']} p10={gates['g3']['p10']}"
                    )
                if not gates["s1"]["pass"]:
                    report["stop"].extend(f"pilot:{cand}:{x}" for x in gates["s1"]["fails"])
            elif cand == "C16":
                # C16-only failure => C16 non-selectable; A16 proceeds (not a
                # run-level STOP, r2 §7.3).
                if not (gates["g8"]["pass"] and gates["g3"]["pass"] and gates["s1"]["pass"]):
                    report["c_non_selectable"] = True
                    report["report_only"].append(
                        {"candidate": "C16", "role": "non_selectable"}
                    )
            elif cand == "B16":
                bvals = gate3_ratios(drives)
                if len(bvals) < 10:
                    report["stop"].append("pilot:B16:inconclusive n<10")
                elif not b16_direction_fail(bvals):
                    report["stop"].append("pilot:B16:did not fail G3 direction")
            else:
                report["report_only"].append({"candidate": cand, "role": "attribution/control"})
            if cand in ("A16", "C16"):
                av = anti_vacuity(cand_docs)
                if not av["pass"]:
                    if cand == "A16":
                        report["stop"].extend(f"pilot:{cand}:{x}" for x in av["fails"])
                    else:
                        report["c_non_selectable"] = True
                        report["report_only"].append(
                            {"candidate": "C16", "role": "non_selectable_anti_vacuity"}
                        )
        floors = pilot_floors(pilot_docs, "A16")
        c16_floors = pilot_floors(pilot_docs, "C16")
        report["pilot_floors"] = floors
        report["pilot_floors_c16_report_only"] = c16_floors
        report["stop"].extend(floors["fails"])
        if not c16_floors["pass"]:
            report["c_non_selectable"] = True
        injected = os.environ.get("S7B0C_TEST_INJECT_A16_FAIL") == "1"
        report["test_the_test_injected"] = injected
        if injected:
            # Read only after collection, at gate evaluation.
            report["stop"].append("pilot:A16:injected_gate_failure")
    for stage, stage_docs in by_stage.items():
        if stage == "pilot":
            continue
        report["strata"][stage] = len(stage_docs)
        by_cand = {}
        for doc in stage_docs:
            by_cand.setdefault(doc.get("candidate"), []).append(doc)
        if stage == "sentinel":
            for doc in stage_docs:
                av = anti_vacuity([doc])
                report["gates"].setdefault(stage, {})[doc.get("candidate")] = {
                    "anti_vacuity": av,
                }
                if not av["pass"]:
                    if doc.get("candidate") == "C16":
                        report["c_non_selectable"] = True
                    else:
                        report["stop"].append(
                            f"sentinel:{doc.get('candidate')}:anti_vacuity"
                        )
            continue
        for cand, cand_docs in by_cand.items():
            drives = [dr for d in cand_docs for dr in d.get("drive_docs", [])]
            gates = candidate_gates(drives)
            report["gates"].setdefault(stage, {})[cand] = {
                "g1_report": gates["g1_report"],
                "g2_report": gates["g2_report"],
                "g3": gates["g3"],
                "g4_report": gates["g4_report"],
                "g5_report": gates["g5_report"],
                "g8": gates["g8"],
                "s1": gates["s1"],
                "anti_vacuity": anti_vacuity(cand_docs),
            }
            def stage_stop(msg):
                # C16-only failure is pre-declared non-selection at every stage;
                # A16 (and B16's own direction gate) carry the run-level STOP.
                if cand == "C16":
                    report["c_non_selectable"] = True
                else:
                    report["stop"].append(msg)

            if stage in ("calibration", "selection") and cand in ("A16", "C16"):
                floors = stage_floors(cand_docs, 1)
                report["gates"][stage][cand]["floors"] = floors
                if not floors["pass"]:
                    for x in floors["fails"]:
                        stage_stop(f"{stage}:{cand}:floor:{x}")
            if stage == "extension" and cand in ("A16", "C16"):
                sel = [d for d in by_stage.get("selection", [])
                       if d.get("candidate") == cand]
                if not sel:
                    stage_stop(f"extension:{cand}:missing selection stratum (pooled x2)")
                else:
                    pooled_docs = sel + cand_docs
                    pooled = stage_floors(pooled_docs, 2)
                    report["gates"][stage][cand]["pooled_floors_x2"] = pooled
                    if not pooled["pass"]:
                        for x in pooled["fails"]:
                            stage_stop(f"extension:{cand}:pooled_floor:{x}")
                    # §4.5: extension G3 is pooled over 6901-6980, not gated
                    # per stratum.
                    pooled_ratios = gate3_ratios(
                        [dr for d in pooled_docs for dr in d.get("drive_docs", [])]
                    )
                    pooled_g3 = gate3(pooled_ratios)
                    report["gates"][stage][cand]["g3_pooled_x2"] = pooled_g3
                    if not pooled_g3["pass"]:
                        stage_stop(f"extension:{cand}:G3_pooled_x2")
            if cand == "B16":
                # G3 direction gate at pilot and selection (extension included).
                if stage in ("selection", "extension"):
                    bvals = gate3_ratios(drives)
                    if len(bvals) < 10:
                        report["stop"].append(f"{stage}:B16:inconclusive n<10")
                    elif not b16_direction_fail(bvals):
                        report["stop"].append(f"{stage}:B16:did not fail G3 direction")
                continue  # Never selectable.
            if not gates["g3"]["pass"]:
                stage_stop(f"{stage}:{cand}:G3")
            if not gates["g8"]["pass"]:
                for x in gates["g8"]["fails"]:
                    stage_stop(f"{stage}:{cand}:{x}")
            if not gates["s1"]["pass"]:
                for x in gates["s1"]["fails"]:
                    stage_stop(f"{stage}:{cand}:{x}")
            # Phase rule: pilot report-only; calibration diagnostics; selection/
            # extension/terminal hard for the carried G1/G2/G4/G5.
            if stage in ("selection", "extension", "terminal"):
                for name in ("g1_report", "g2_report", "g4_report", "g5_report"):
                    if not gates[name]["pass"]:
                        stage_stop(f"{stage}:{cand}:{name}")
            if not anti_vacuity(cand_docs)["pass"]:
                stage_stop(f"{stage}:{cand}:anti_vacuity")
    return report


def load_docs(raw_root, forced_root):
    docs = []
    cands = [c for c in sorted(os.listdir(raw_root)) if os.path.isdir(os.path.join(raw_root, c))] \
        if os.path.isdir(raw_root) else []
    for cand in cands:
        dpath = os.path.join(raw_root, cand)
        for fn in sorted(os.listdir(dpath)):
            if not fn.endswith(".json"):
                continue
            with open(os.path.join(dpath, fn), encoding="utf-8") as fh:
                doc = json.load(fh)
            doc.setdefault("candidate", cand)
            docs.append(doc)
    forced_docs = []
    other_doc = None
    if os.path.isdir(forced_root):
        for fn in sorted(os.listdir(forced_root)):
            if not fn.endswith(".json"):
                continue
            with open(os.path.join(forced_root, fn), encoding="utf-8") as fh:
                doc = json.load(fh)
            if "level" in doc:
                forced_docs.append(doc)
            elif doc.get("kind") == "other_player":
                other_doc = doc
    return docs, forced_docs, other_doc


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True, help="stage results root (contains raw/ forced/)")
    ap.add_argument("--out", default=None)
    args = ap.parse_args()
    docs, forced_docs, other_doc = load_docs(
        os.path.join(args.root, "raw"), os.path.join(args.root, "forced")
    )
    report = analyze_docs(docs, forced_docs, other_doc)
    report["root"] = args.root
    out = args.out or os.path.join(args.root, "analysis.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=2, sort_keys=True, allow_nan=True)
    print(f"ANALYSIS_STOP={len(report['stop'])} out={out}")
    # Analysis completion is the runner status concern; gate stops are evaluated by
    # the stage decision, not encoded as an analyzer parse failure.
    return 0


if __name__ == "__main__":
    sys.exit(main())
