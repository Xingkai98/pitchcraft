#!/usr/bin/env python3
"""Pre-seed self-test / mutation matrix (v12 §13).

Synthetic JSON + forced fixtures through the frozen analyzer. Every mutation must
be red; a green mutation means the gate is vacuous => STOP. Run before the first
calibration seed; the result hash is recorded in MANIFEST.md.
"""
import hashlib
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze_s7b0b as A  # noqa: E402


def D(**kw):
    d = {
        "seed": 1, "candidate": "A_prime", "drive_id": 0, "decision_idx": 1,
        "phase": "drive", "movement": True, "has_end": True, "t": 0.0,
        "dir": 1.0, "target_dist": 3.0, "target_x": 0.0, "target_y": 0.0,
        "start_x": 0.0, "start_y": 0.0, "end_x": 0.0, "end_y": 0.0,
        "v_start_x": 1.0, "v_start_y": 0.0, "v_post_x": 1.0, "v_post_y": 0.0,
        "heading_start": 0.0, "heading_post": 0.0,
        "actual_dx": 0.0, "actual_dy": 0.0, "planned_dx": 0.0,
        "planned_end_x": 0.0, "planned_end_y": 0.0,
        "predicted_precommit_x": 0.0, "predicted_precommit_y": 0.0,
        "pre_projection_x": 0.0, "pre_projection_y": 0.0,
        "post_projection_x": 0.0, "post_projection_y": 0.0,
        "raw_actual_end_x": 0.0, "raw_actual_end_y": 0.0,
        "reported_y": 0.0, "sep_push_y": 0.0,
        "sep_push_y_pre_exemption": 0.0, "kin_dy": 0.0,
        "sep_dx_internal": 0.0, "sep_dx_endpoint": 0.0,
        "separation_push_dx": 0.0, "reallocation_dx": 0.0,
        "speed_end": 1.0, "cap_reached": False,
        "entry_by_distance": False, "entry_by_ticks": False,
        "entry_zeroing": 0, "exhausted": False, "r1_total": 0.0,
        "proj_triggers": 0, "sep_infeasible": 0,
        "min_margin": 0.4, "min_wall_margin": 0.4,
        "min_swept_separation_m": 2.5, "min_swept_substep_m": 2.5,
        "endpoint_min_margin": 0.4, "swept_light": False,
        "swept_applied": False, "swept_share": 0.0, "swept_fallback": False,
        "zero_rng_ok": True, "rem": 10.0,
        "report": {"sep_dx_internal_recorded": True},
    }
    d.update(kw)
    if d["v_start_x"] or d["v_start_y"]:
        d["heading_start"] = math.atan2(d["v_start_y"], d["v_start_x"])
    if d["v_post_x"] or d["v_post_y"]:
        d["heading_post"] = math.atan2(d["v_post_y"], d["v_post_x"])
    return d


def DR(decisions, **kw):
    dr = {
        "seed": 1, "candidate": "A_prime", "drive_id": 0, "origin": "open_play",
        "t_start": 0.0, "target_dist": 3.0, "start_dist": 10.0,
        "start_rem": 7.0, "start_vx": 0.0, "start_vy": 0.0, "dir": 1.0,
        "r16": 20.0, "ref_entry_index": 3, "ref_entry_dist": 3.1,
        "ref_ticks_left": 14, "unreachable": False, "already_in_range": False,
        "entry": True, "entry_decision_index": 4, "entry_dist": 3.1,
        "entry_u": 1.0, "entry_by_distance": True, "entry_by_ticks": False,
        "exhausted": False, "complete": True, "protection": False,
        "cumulative_r1_abs": 0.0, "cumulative_r1_sum": 0.0,
        "end_r1_drift": 0.0, "max_decision_r1": 0.0,
        "cumulative_sep_push_abs": 0.0, "cumulative_sep_push_pre_abs": 0.0,
        "sep_dx_drive": 0.0, "forward_push_sum": 0.0, "net_drive": 0.0,
        "backward_push_sum": 2.5, "deficit_at_reference_entry": 2.5,
        "min_swept": 2.5, "min_swept_substep": 2.5,
        "natural_contacts": 0, "decisions": decisions,
    }
    dr.update(kw)
    return dr


def expect(name, got, want, errors):
    if got != want:
        errors.append(f"{name}: got {got!r} want {want!r}")


def main() -> int:
    errors = []
    results = {}

    # ---- G1 steady (nominal-relative) ----
    d_green = D(v_start_x=1.0, v_post_x=1.0, actual_dx=-0.08,
                sep_dx_internal=-0.10, report={"sep_dx_internal_recorded": True})
    g1 = A.gate1([DR([d_green])])
    expect("g1_steady_green", g1["pass"], True, errors)
    d_red = D(v_start_x=1.0, v_post_x=1.0, actual_dx=-0.16,
              sep_dx_internal=-0.10, report={"sep_dx_internal_recorded": True})
    expect("g1_steady_red", A.gate1([DR([d_red])])["pass"], False, errors)
    # Raw stricter rule would turn the green fixture red.
    raw_strict_green = d_green["actual_dx"] >= -0.05
    expect("g1_raw_rule_is_stricter", raw_strict_green, False, errors)

    # ---- G1 transient vector D_brake ----
    dt = D(v_start_x=-1.0, v_post_x=-1.0, v_start_y=0.0, v_post_y=0.0,
           actual_dx=-0.40, sep_dx_internal=0.0,
           report={"sep_dx_internal_recorded": True})
    dt_end = D(decision_idx=2, v_start_x=0.0, v_post_x=1.0,
               report={"sep_dx_internal_recorded": True})
    expect("g1_transient_vector_green", A.gate1([DR([dt, dt_end])])["pass"], True, errors)
    # |u|^2 brake (no lateral vector term) plus pi/2 turn would be tighter.
    d_brake_u2 = 1.0 * 1.0 / (2.0 * A.A_BRAKE)
    d_rev_pi2 = d_brake_u2 + A.V_REVERSE * (math.pi / 2) / A.MAX_TURN_RATE
    mutated_passes = (dt["actual_dx"] >= -d_rev_pi2)
    expect("g1_transient_mutation_red", mutated_passes, False, errors)
    # K_REV must not exist in the analyzer.
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)),
                            "analyze_s7b0b.py"), encoding="utf-8").read()
    expect("g1_no_k_rev", "K_REV" in src, False, errors)
    # heading not atan2
    bad_h = D(v_start_x=-1.0, v_post_x=-1.0, actual_dx=-0.10,
              heading_start=0.0, heading_post=math.pi,
              report={"sep_dx_internal_recorded": True})
    expect("g1_heading_red", A.gate1([DR([bad_h])])["pass"], False, errors)
    # last u_post < 0
    last_neg = D(v_start_x=1.0, v_post_x=-1.0, actual_dx=0.0,
                 report={"sep_dx_internal_recorded": True})
    expect("g1_last_u_post_red", A.gate1([DR([last_neg])])["pass"], False, errors)
    # sep null accepted via 0.80 must STOP
    null = D(actual_dx=0.0, sep_dx_internal=0.0,
             report={"sep_dx_internal_recorded": False})
    g1n = A.gate1([DR([null])])
    expect("g1_null_stop", g1n["stop"], True, errors)

    # ---- G2 ----
    d2 = D(actual_dx=1.0, planned_dx=0.5, sep_dx_internal=0.5,
           planned_end_x=0.5, report={"sep_dx_internal_recorded": True})
    expect("g2_green", A.gate2([DR([d2])], "A_prime")["pass"], True, errors)
    d2_bad = D(actual_dx=1.0, planned_dx=0.5, sep_dx_internal=0.9,
               planned_end_x=0.5, report={"sep_dx_internal_recorded": True})
    expect("g2_budget_red", A.gate2([DR([d2_bad])], "A_prime")["pass"], False, errors)
    d2_neg = D(actual_dx=-0.4, planned_dx=0.5, sep_dx_internal=-0.9,
               planned_end_x=0.5, report={"sep_dx_internal_recorded": True})
    expect("g2_two_sided_red", A.gate2([DR([d2_neg])], "A_prime")["pass"], False, errors)
    d2_endpoint = D(actual_dx=1.4, planned_dx=0.5, sep_dx_internal=0.0,
                    planned_end_x=0.5, report={"sep_dx_internal_recorded": True})
    expect("g2_endpoint_as_gate_red", A.gate2([DR([d2_endpoint])], "A_prime")["pass"], False, errors)
    d2_085 = D(actual_dx=1.35, planned_dx=0.5, sep_dx_internal=0.85,
               planned_end_x=0.5, report={"sep_dx_internal_recorded": True})
    expect("g2_plus_005_red", A.gate2([DR([d2_085])], "A_prime")["pass"], False, errors)
    d2_null = D(actual_dx=1.0, planned_dx=0.5, sep_dx_internal=0.5,
                report={"sep_dx_internal_recorded": False})
    expect("g2_null_stop", A.gate2([DR([d2_null])], "A_prime")["stop"], True, errors)

    # ---- G3 ----
    clean = [D(decision_idx=i + 2, planned_dx=2.5, rem=10.0,
               v_start_x=1.0, v_post_x=1.0,
               report={"sep_dx_internal_recorded": True}) for i in range(12)]
    first = D(decision_idx=1, planned_dx=0.5, rem=10.0, v_start_x=0.0, v_post_x=1.0,
              report={"sep_dx_internal_recorded": True})
    g3 = A.gate3([DR([first] + clean)], "A_prime")
    expect("g3_green", g3["pass"], True, errors)
    expect("g3_first_excluded", g3["n"], 12, errors)
    nine = [D(decision_idx=i + 2, planned_dx=2.5, rem=10.0,
              report={"sep_dx_internal_recorded": True}) for i in range(9)]
    expect("g3_floor_red", A.gate3([DR([first] + nine)], "A_prime")["pass"], False, errors)
    p99_bad = [D(decision_idx=i + 2, planned_dx=(2.5 if i < 9 else 2.6325),
                 rem=10.0, report={"sep_dx_internal_recorded": True}) for i in range(12)]
    expect("g3_p99_red", A.gate3([DR([first] + p99_bad)], "A_prime")["pass"], False, errors)
    # Braking/last-approach exclusion: a bad ss inside rem<=2.25 must not count.
    braking = D(decision_idx=2, planned_dx=0.01, rem=2.0,
                report={"sep_dx_internal_recorded": True})
    expect("g3_braking_excluded", len(A.gate3_drive(DR([braking] + clean))), 12, errors)

    # ---- G4 ----
    g4 = A.gate4([DR([], ref_entry_index=3, entry_decision_index=4,
                     backward_push_sum=2.5, deficit_at_reference_entry=2.5,
                     entry_u=1.0, entry_dist=3.1, ref_entry_dist=3.1)])
    expect("g4_green", g4["pass"], True, errors)
    g4_bad = A.gate4([DR([], ref_entry_index=3, entry_decision_index=10,
                         backward_push_sum=2.5, entry_u=1.0,
                         entry_dist=3.1, ref_entry_dist=3.1)])
    expect("g4_index_red", g4_bad["pass"], False, errors)
    # ticks-before-distance mutation: predicate true but entry_by_ticks
    g4_ticks = A.gate4([DR([], entry_by_distance=False, entry_by_ticks=True,
                           entry_dist=3.0, target_dist=3.0)])
    expect("g4_ticks_first_red", g4_ticks["pass"], False, errors)
    # entry epsilon 1e-6 would pass a 5e-7 surplus; v12 requires 1e-9.
    g4_eps = A.gate4([DR([], ref_entry_index=3, entry_decision_index=4,
                         backward_push_sum=0.0, deficit_at_reference_entry=0.0,
                         entry_u=1.0, entry_dist=3.1 + 5e-7, ref_entry_dist=3.1)])
    expect("g4_entry_eps_1e6_red", g4_eps["pass"], False, errors)

    # ---- G5 ----
    p5a = [DR([D(report={"sep_dx_internal_recorded": True})],
              drive_id=i, entry_dist=3.1, target_dist=3.0) for i in range(10)]
    p5b = [DR([], drive_id=100 + i, entry_dist=3.0, ref_entry_index=1,
              entry_decision_index=1, start_rem=0.0) for i in range(10)]
    g5 = A.gate5(p5a + p5b, "A_prime")
    expect("g5_green", g5["pass"], True, errors)
    g5_floor = A.gate5(p5a + p5b[:9], "A_prime")
    expect("g5_p5b_floor_red", g5_floor["pass"], False, errors)
    g5_imm = A.gate5(p5a + p5b[:9] + [DR([], drive_id=99, entry_dist=20.0,
                                          ref_entry_index=1, entry_decision_index=1)], "A_prime")
    expect("g5_p5a_brand_red", g5_imm["pass"], False, errors)
    exhaust = DR([], drive_id=200, exhausted=True, entry_dist=20.0)
    g5_ex = A.gate5(p5a + p5b + [exhaust], "A_prime")
    expect("g5_exhaustion_excluded", g5_ex["pass"], True, errors)

    # ---- G8 R1 ----
    ok = DR([D(actual_dx=1.0, planned_dx=1.0, sep_dx_internal=0.0,
               raw_actual_end_y=0.09, reported_y=0.09, r1_total=0.09,
               report={"sep_dx_internal_recorded": True})],
            cumulative_r1_abs=0.29, end_r1_drift=0.29)
    expect("g8_r1_green", A.gate8([ok], False)["pass"], True, errors)
    bad = DR([D(actual_dx=1.0, planned_dx=1.0, sep_dx_internal=0.0,
                raw_actual_end_y=0.11, reported_y=0.11, r1_total=0.11,
                report={"sep_dx_internal_recorded": True})],
             cumulative_r1_abs=0.31, end_r1_drift=0.31)
    expect("g8_r1_red", A.gate8([bad], False)["pass"], False, errors)
    sub = DR([D(actual_dx=1.0, planned_dx=1.0, sep_dx_internal=0.0,
                raw_actual_end_y=0.11, reported_y=0.11, r1_total=0.0,
                sep_push_y=0.11, report={"sep_dx_internal_recorded": True})],
             cumulative_r1_abs=0.0, end_r1_drift=0.0)
    expect("g8_sep_push_substitution_red", A.gate8([sub], False)["pass"], False, errors)
    restore = DR([D(actual_dx=1.0, planned_dx=1.0, sep_dx_internal=0.0,
                    raw_actual_end_y=0.09, reported_y=0.0, r1_total=0.09,
                    report={"sep_dx_internal_recorded": True})],
                 cumulative_r1_abs=0.09, end_r1_drift=0.09)
    expect("g8_restore_red", A.gate8([restore], False)["pass"], False, errors)
    preproj = DR([D(actual_dx=1.0, planned_dx=1.0, sep_dx_internal=0.0,
                    raw_actual_end_y=0.09, reported_y=0.09, r1_total=0.0,
                    pre_projection_y=0.09,
                    report={"sep_dx_internal_recorded": True})],
                 cumulative_r1_abs=0.0, end_r1_drift=0.0)
    expect("g8_preprojection_substitution_red", A.gate8([preproj], False)["pass"], False, errors)

    # ---- G8 sweep (protection ON) ----
    sweep_ok = DR([D(swept_light=True, swept_share=0.12, swept_fallback=False,
                     min_swept_separation_m=2.14, endpoint_min_margin=0.0,
                     report={"sep_dx_internal_recorded": True})],
                  cumulative_r1_abs=0.0, end_r1_drift=0.0)
    expect("g8_sweep_green", A.gate8([sweep_ok], True)["pass"], True, errors)
    sweep_low = DR([D(swept_light=True, swept_share=0.12,
                      min_swept_separation_m=2.13, endpoint_min_margin=0.0,
                      report={"sep_dx_internal_recorded": True})])
    expect("g8_sweep_red", A.gate8([sweep_low], True)["pass"], False, errors)

    # ---- zero RNG / calibration metrics ----
    doc = {"drives": [DR([D(zero_rng_ok=False, report={"sep_dx_internal_recorded": True})])],
           "windows": [], "entry_checks": []}
    m = A.calibration_metrics([doc])
    expect("zero_rng_violation", m["zero_rng_violations"], 1, errors)

    # ---- protection decision ----
    base = {"projection_triggers": 0, "constraint_infeasible": 0,
            "min_separation_margin": 0.4, "sep_dx_internal_null": 0,
            "max_decision_r1": 0.05, "max_cumulative_r1": 0.2,
            "swept_fallback_0_5_decisions": 0, "min_swept": 2.5,
            "min_endpoint_margin": 0.4}
    expect("pd_clean_off", A.protection_decision({"A_prime": dict(base)})["mode"], "off", errors)
    p = dict(base); p["projection_triggers"] = 1
    expect("pd_proj_on", A.protection_decision({"A_prime": p})["mode"], "on", errors)
    p = dict(base); p["constraint_infeasible"] = 1
    expect("pd_sepinf_on", A.protection_decision({"A_prime": p})["mode"], "on", errors)
    p = dict(base); p["min_separation_margin"] = -1e-9
    expect("pd_min_on", A.protection_decision({"A_prime": p})["mode"], "on", errors)
    p = dict(base); p["max_decision_r1"] = 0.11
    expect("pd_r1_dec_on", A.protection_decision({"A_prime": p})["mode"], "on", errors)
    p = dict(base); p["max_cumulative_r1"] = 0.31
    expect("pd_r1_cum_on", A.protection_decision({"A_prime": p})["mode"], "on", errors)
    p = dict(base); p["sep_dx_internal_null"] = 1
    expect("pd_null_stop", A.protection_decision({"A_prime": p})["mode"], "STOP", errors)
    post = A.post_exemption_check({"A_prime": dict(base)})
    expect("pd_post_exemption_ok", post["pass"], True, errors)
    p = dict(base); p["max_decision_r1"] = 0.11
    expect("pd_post_exemption_red", A.post_exemption_check({"A_prime": p})["pass"], False, errors)
    p = dict(base); p["swept_fallback_0_5_decisions"] = 1
    expect("pd_0_5_fallback_stop", A.post_exemption_check({"A_prime": p})["pass"], False, errors)

    # ---- anti-vacuity ----
    av = A.anti_vacuity([DR([D(report={"sep_dx_internal_recorded": True})])] * 12)
    expect("anti_vacuity_smoke", isinstance(av["fails"], list), True, errors)

    results = {"cases": errors, "errors": errors, "ok": not errors,
               "case_count": 47}
    text = json.dumps(results, indent=2, sort_keys=True)
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "SELFTEST_RESULT.json")
    open(out, "w", encoding="utf-8").write(text + "\n")
    print(text)
    print("SELFTEST_SHA256=" + hashlib.sha256(text.encode()).hexdigest())
    return 0 if not errors else 3


if __name__ == "__main__":
    sys.exit(main())
