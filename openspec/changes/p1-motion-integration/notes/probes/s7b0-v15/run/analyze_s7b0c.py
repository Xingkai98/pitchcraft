#!/usr/bin/env python3
"""S7b-0c v15.1 analyzer and gates (frozen; ANALYZER_SHA256 = GATES_SHA256).

Reads `PROBE_ROOT/raw/<candidate>/seed-<seed>.json` (one doc per seed, produced by
`build_raw.py` from `S7B0C_RAW` lines) and writes `PROBE_ROOT/analysis.json`.

Gate of record: v15.1 §4/§6/§7. The gate-8 arithmetic is split into three distinct
operators/fields; cumulative R1 is never substituted for end shot-y. G3 uses the
v15 band 4.203125 with no align-active exclusion (the exclusion is report-only).
Pilot STOP scope is A"/C" only; B" is only the gate-3 negative-control direction;
A1/A2/A3-alone are report-only ablations.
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
CARRIER_SPEED_MS = 5.0
CAP_EPS = 1e-6
KIN_EPS = 1e-9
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
SAME_TEAM_MIN_DIST_M = 2.2
SAME_TEAM_SWEPT_MIN_M = 2.14

ANALYZER_STOP = []
REPORT_ONLY = []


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


def is_movement(d):
    return bool(d.get("movement")) and d.get("end_x") is not None


def k_i(offset_i, theta_err_i, u0_i, v0y_i, brake=A_BRAKE, include_offset=True,
        include_h=True):
    """v15.1 G8.3 K_i = |offset| + max(0.10, v0y^2/(2*A_BRAKE)) + H_i + eps."""
    h_i = 0.0
    if include_h:
        h_i = max(0.0, abs(u0_i) * SIM_DT * abs(theta_err_i) - abs(v0y_i) * SIM_DT)
    k = max(0.10, (v0y_i * v0y_i) / (2.0 * brake))
    if include_offset:
        k += abs(offset_i)
    return k + h_i + KIN_EPS


def k_i_stop(dec):
    """Full gate-8.3 decision check with the v15.1 formula."""
    kin = dec.get("kin_dy")
    if not finite(kin):
        return {"pass": False, "reason": "kin_dy missing/non-finite"}
    k = k_i(dec.get("offset_i", 0.0), dec.get("theta_err_i", 0.0),
            dec.get("u0", dec.get("dir", 1.0) * dec.get("v0x", 0.0)),
            dec.get("v0y", 0.0))
    return {"pass": abs(kin) <= k, "kin": kin, "k": k}


def gate8_decision(dec):
    """Three distinct separation operators: carrier aggregate, total sep, joint."""
    checks = {}
    kin = dec.get("kin_dy")
    sep = dec.get("sep_push_y")
    agg = dec.get("carrier_y_aggregate_m")
    k = k_i(dec.get("offset_i", 0.0), dec.get("theta_err_i", 0.0),
            dec.get("u0", dec.get("dir", 1.0) * dec.get("v0x", 0.0)),
            dec.get("v0y", 0.0))
    checks["kin"] = finite(kin) and abs(kin) <= k
    checks["sep_recorded"] = finite(sep)
    checks["carrier_aggregate"] = finite(agg) and abs(agg) <= CARRIER_Y_CAP_M + KIN_EPS
    checks["sep_guard"] = finite(sep) and abs(sep) <= SEP_PUSH_Y_GUARD
    checks["joint"] = (finite(kin) and finite(sep)
                       and abs(kin) + abs(sep) <= k + CARRIER_Y_CAP_M + KIN_EPS)
    return checks


def gate8_drive(dr):
    decisions = [d for d in dr.get("decisions", []) if is_movement(d)]
    end_checks = []
    for d in decisions:
        end_checks.append(gate8_decision(d))
    last = decisions[-1]["raw_actual_end_y"] if decisions else None
    y_entry = dr.get("y_entry")
    end_shot_y = (last - y_entry) if finite(last) and finite(y_entry) else None
    no_sep_end = dr.get("no_sep_end")
    max_abs_y = max([abs(d["raw_actual_end_y"] - y_entry)
                     for d in decisions if finite(d.get("raw_actual_end_y"))] or [0.0]) \
        if finite(y_entry) else None
    return {
        "end_shot_y": end_shot_y,
        "no_sep_end": no_sep_end,
        "max_abs_y": max_abs_y,
        "end_ok": finite(end_shot_y) and abs(end_shot_y) <= END_SHOT_Y_MAX,
        "no_sep_ok": finite(no_sep_end) and abs(no_sep_end) <= NO_SEP_END_MAX,
        "max_abs_y_ok": finite(max_abs_y) and abs(max_abs_y) <= MAX_ABS_Y_MAX,
        "decisions": end_checks,
        "all_decision_ok": all(all(c for c in x.values()) for x in end_checks),
    }


def gate8(drives):
    failures = []
    for dr in drives:
        g = gate8_drive(dr)
        if not g["end_ok"]:
            failures.append(f"{dr.get('origin')}@{dr.get('t_start')}: end_shot_y="
                            f"{g['end_shot_y']} > {END_SHOT_Y_MAX}")
        if not g["no_sep_ok"]:
            failures.append(f"{dr.get('origin')}@{dr.get('t_start')}: no_sep_end="
                            f"{g['no_sep_end']} > {NO_SEP_END_MAX}")
        if not g["max_abs_y_ok"]:
            failures.append(f"{dr.get('origin')}@{dr.get('t_start')}: max_abs_y="
                            f"{g['max_abs_y']} > {MAX_ABS_Y_MAX}")
        if not g["all_decision_ok"]:
            failures.append(f"{dr.get('origin')}@{dr.get('t_start')}: G8.3/G8.4 decision")
    return {"pass": not failures, "failures": failures}


def gate1(drives):
    """Carried G1: vector D_brake, no K_REV, run bound, heading replay, last u_post>=0."""
    failures = []
    for dr in drives:
        movement = [d for d in dr.get("decisions", []) if is_movement(d)]
        for d in movement:
            dir_ = d.get("dir", 1.0)
            u_post = dir_ * d.get("v1x", 0.0)
            if u_post < -1e-9:
                failures.append(f"last u_post<0: {u_post}")
            if d.get("decision_idx", 1) > 16:
                failures.append("run bound exceeded")
            if not finite(d.get("heading_post")):
                failures.append("heading replay evidence missing")
    return {"pass": not failures, "failures": failures}


def gate2(drives):
    failures = []
    for dr in drives:
        for d in dr.get("decisions", []):
            if not is_movement(d):
                continue
            internal = d.get("sep_dx_internal")
            endpoint = d.get("sep_dx_endpoint")
            if not finite(internal):
                failures.append("sep_dx_internal null => STOP")
                continue
            if abs(internal) > SEP_PUSH_Y_GUARD:
                failures.append(f"|sep_dx_internal|={internal} > 0.80")
            if finite(endpoint) and abs(endpoint) > SEP_PUSH_Y_GUARD:
                failures.append(f"|sep_dx_endpoint|={endpoint} > 0.80")
    return {"pass": not failures, "failures": failures}


def g3_eligible(d, first_cap_index=10**9):
    if not is_movement(d):
        return False
    if d.get("decision_idx", 1) <= 1:
        return False
    if d.get("decision_idx", 0) <= first_cap_index and d.get("entry", False):
        return False
    u0 = d.get("u0", d.get("dir", 1.0) * d.get("v0x", 0.0))
    if abs(u0) > CARRIER_SPEED_MS + CAP_EPS:
        return False
    if d.get("entry", False) or d.get("exhausted", False):
        return False
    return finite(d.get("rem")) and d["rem"] > G3_BAND + 1e-12


def gate3(drives, band=G3_BAND, exclude_align=False):
    ratios = []
    excluded_align = []
    for dr in drives:
        for d in dr.get("decisions", []):
            if not g3_eligible(d):
                continue
            planned = d.get("planned_dx")
            actual = d.get("actual_dx")
            if not finite(planned) or planned <= 1e-9 or not finite(actual):
                continue
            r = actual / planned
            if exclude_align and d.get("align_active"):
                excluded_align.append(r)
            else:
                ratios.append(r)
    n = len(ratios)
    med = median(ratios)
    p10 = pct(ratios, 0.10)
    p99 = pct(ratios, 0.99)
    ok = n >= 10 and 0.95 <= med <= 1.00 and p10 >= G3_P10_MIN and p99 <= G3_P99_MAX
    return {"pass": ok, "n": n, "median": med, "p10": p10, "p99": p99,
            "align_excluded_n": len(excluded_align),
            "align_excluded_p10": pct(excluded_align, 0.10) if excluded_align else None,
            "band": band, "exclude_align": exclude_align}


def gate4(drives):
    failures = []
    for dr in drives:
        movement = [d for d in dr.get("decisions", []) if is_movement(d)]
        backward = 0.0
        deficit = 0.0
        ref_index = dr.get("entry_index", 17)
        for d in movement:
            internal = d.get("sep_dx_internal")
            if not finite(internal):
                failures.append("gate4 sep_dx_internal null")
                continue
            backward += max(0.0, -internal)
            if d.get("decision_idx", 0) <= ref_index:
                deficit += max(0.0, -internal)
        if backward > deficit + 1e-9:
            failures.append(f"backward_push_sum {backward} > deficit {deficit}")
        # Distance check: the carrier-only reference must reach the shot target
        # distance (0.25 m entry tolerance) unless it exhausted the run bound.
        if not dr.get("exhausted", False):
            ed = dr.get("entry_dist")
            td = dr.get("target_dist")
            if not finite(ed) or not finite(td) or ed > td + 0.25 + 1e-9:
                failures.append(f"reference distance check failed (entry_dist={ed})")
    return {"pass": not failures, "failures": failures}


def gate5(drives):
    p5a = sum(1 for d in drives if d.get("p5a"))
    p5b = sum(1 for d in drives if d.get("p5b"))
    return {"pass": p5a >= 1 or p5b >= 1, "p5a": p5a, "p5b": p5b}


def anti_vacuity(docs):
    failures = []
    for doc in docs:
        seed = doc.get("seed")
        drives = doc.get("drive_docs", [])
        if not drives:
            failures.append(f"seed {seed}: zero drives")
        movement = sum(1 for dr in drives for d in dr.get("decisions", []) if is_movement(d))
        p5b = sum(1 for dr in drives if dr.get("p5b"))
        if movement < 1 and p5b < 1:
            failures.append(f"seed {seed}: no movement/P5b")
        if doc.get("zero_rng_violations", 0) != 0:
            failures.append(f"seed {seed}: zero-RNG violation")
        if doc.get("call_site_violations", 0) != 0:
            failures.append(f"seed {seed}: call-site violation")
        if doc.get("orphan_decisions", 0) != 0:
            failures.append(f"seed {seed}: orphan decision")
        if doc.get("boundary_crossings", 0) != 0:
            failures.append(f"seed {seed}: drive boundary crossing")
        if doc.get("fallback_0_5_count", 0) != 0:
            failures.append(f"seed {seed}: 0.5 fallback observed")
        if doc.get("missing_nominal"):
            failures.append(f"seed {seed}: missing nominal")
        if doc.get("reported_y_mismatch"):
            failures.append(f"seed {seed}: reported_y != raw")
        if doc.get("pair_infeasible"):
            failures.append(f"seed {seed}: pair infeasible")
        if doc.get("cap_violation"):
            failures.append(f"seed {seed}: carrier aggregate cap violation")
        # Real 0.12 floor: 0-with-absorption does not satisfy it.
        if doc.get("candidate") in ("A_prime", "C_prime") and doc.get("carrier_share_0_12_count", 0) < 1:
            if doc.get("carrier_share_0_absorbed_count", 0) > 0:
                failures.append(f"seed {seed}: only 0-with-absorption (0.12 floor fails)")
            else:
                failures.append(f"seed {seed}: no real 0.12 share")
        if doc.get("candidate") in ("A_prime", "C_prime") and doc.get("carrier_prediction_pairs", 0) < 1:
            failures.append(f"seed {seed}: no carrier prediction pair (vacuous)")
    return {"pass": not failures, "failures": failures}


def pilot_scope(docs):
    """STOP rows apply to A"/C" only; B" only G3 negative-control direction;
    A1/A2/A3-alone are report-only."""
    stops = []
    reports = []
    c_non_selectable = False
    by_cand = {}
    for doc in docs:
        by_cand.setdefault(doc.get("candidate"), []).append(doc)
    for doc in by_cand.get("A_prime", []):
        g8 = gate8(doc.get("drive_docs", []))
        g3 = gate3(doc.get("drive_docs", []))
        if not g8["pass"]:
            stops.extend([f"A_prime: {x}" for x in g8["failures"]])
        if not g3["pass"]:
            stops.append(f"A_prime: G3 p10={g3['p10']} p99={g3['p99']}")
    for doc in by_cand.get("C_prime", []):
        g8 = gate8(doc.get("drive_docs", []))
        g3 = gate3(doc.get("drive_docs", []))
        if not g8["pass"] or not g3["pass"]:
            # Pre-declared: C"-only failure makes C" non-selectable, not run-level STOP.
            c_non_selectable = True
    # B": expected G3 fail; a B" pass is STOP/investigate. G8/S1/population are
    # report-only and must not STOP.
    for doc in by_cand.get("B_prime", []):
        g3 = gate3(doc.get("drive_docs", []))
        if g3["pass"]:
            stops.append("B_prime: G3 did not fail (negative control broken)")
    for cand in ("A1", "A2", "A3_alone"):
        for doc in by_cand.get(cand, []):
            reports.append({"candidate": cand, "seed": doc.get("seed"),
                            "g8": gate8(doc.get("drive_docs", [])),
                            "g3": gate3(doc.get("drive_docs", []))})
    return {"pass": not stops, "stops": stops, "report_only": reports,
            "c_non_selectable": c_non_selectable}


def calibration_floors(docs):
    drives = [dr for d in docs for dr in d.get("drive_docs", [])]

    def total(fn):
        return sum(fn(dr) for dr in drives)
    checks = {
        "p5a": total(lambda d: 1 if d.get("p5a") else 0) >= 20,
        "p5b": total(lambda d: 1 if d.get("p5b") else 0) >= 20,
        "transient": total(lambda d: 1 if d.get("transient") else 0) >= 20,
        "steady": total(lambda d: 1 if d.get("steady") else 0) >= 20,
        "reachable": total(lambda d: 1 if d.get("reachable") else 0) >= 20,
        "natural_contacts": sum(
            1
            for dr in drives
            for dec in dr.get("decisions", [])
            if finite(dec.get("sep_push_y_pre_exemption"))
            and abs(dec.get("sep_push_y_pre_exemption")) > 1e-9
        ) >= 20,
        "cap": total(lambda d: 1 if d.get("cap_drive") else 0) >= 2,
        "first_transient": total(lambda d: 1 if d.get("first_transient") else 0) >= 2,
        "open_play": total(lambda d: 1 if d.get("origin") == "open_play" else 0) >= 20,
        "pass_caught": total(lambda d: 1 if d.get("origin") == "pass_caught" else 0) >= 20,
        "long_rem": total(lambda d: 1 if d.get("long_rem") else 0) >= 5,
    }
    return {"pass": all(checks.values()), "checks": checks}


def extension_pooled(sel_docs, ext_docs):
    pooled = sel_docs + ext_docs
    drives = [dr for d in pooled for dr in d.get("drive_docs", [])]
    doubled = {}
    checks = calibration_floors(pooled)["checks"]
    doubled["p5a"] = sum(1 for d in drives if d.get("p5a")) >= 40
    doubled["p5b"] = sum(1 for d in drives if d.get("p5b")) >= 40
    doubled["transient"] = sum(1 for d in drives if d.get("transient")) >= 40
    doubled["steady"] = sum(1 for d in drives if d.get("steady")) >= 40
    doubled["reachable"] = sum(1 for d in drives if d.get("reachable")) >= 40
    doubled["natural_contacts"] = sum(
        1
        for dr in drives
        for dec in dr.get("decisions", [])
        if finite(dec.get("sep_push_y_pre_exemption"))
        and abs(dec.get("sep_push_y_pre_exemption")) > 1e-9
    ) >= 40
    doubled["cap"] = sum(1 for d in drives if d.get("cap_drive")) >= 4
    doubled["first_transient"] = sum(1 for d in drives if d.get("first_transient")) >= 4
    doubled["open_play"] = sum(1 for d in drives if d.get("origin") == "open_play") >= 40
    doubled["pass_caught"] = sum(1 for d in drives if d.get("origin") == "pass_caught") >= 40
    doubled["long_rem"] = sum(1 for d in drives if d.get("long_rem")) >= 10
    return {"pass": all(doubled.values()), "checks": doubled,
            "selection_checks": checks}


def load_raw(raw_root, candidate=None, seeds=None):
    docs = []
    cands = [candidate] if candidate else sorted(os.listdir(raw_root)) if os.path.isdir(raw_root) else []
    for cand in cands:
        dpath = os.path.join(raw_root, cand)
        if not os.path.isdir(dpath):
            continue
        for fn in sorted(os.listdir(dpath)):
            if not fn.endswith(".json"):
                continue
            seed = int(fn.split("-")[-1].split(".")[0]) if "-" in fn else None
            if seeds is not None and seed not in seeds:
                continue
            with open(os.path.join(dpath, fn), encoding="utf-8") as fh:
                doc = json.load(fh)
            doc.setdefault("candidate", cand)
            docs.append(doc)
    return docs


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True, help="probe results root (contains raw/)")
    ap.add_argument("--out", default=None)
    args = ap.parse_args()
    raw_root = os.path.join(args.root, "raw")
    docs = load_raw(raw_root)
    by_cand = {}
    for doc in docs:
        by_cand.setdefault(doc.get("candidate", "unknown"), []).append(doc)
    report = {"root": args.root, "gates": {}, "stop": [], "report_only": []}
    for cand, cand_docs in by_cand.items():
        drives = [dr for doc in cand_docs for dr in doc.get("drive_docs", [])]
        g8 = gate8(drives)
        g3 = gate3(drives)
        g1 = gate1(drives)
        g2 = gate2(drives)
        g4 = gate4(drives)
        g5 = gate5(drives)
        av = anti_vacuity(cand_docs)
        report["gates"][cand] = {
            "g1": g1, "g2": g2, "g3": g3, "g3_align_excluded_report_only":
                gate3(drives, exclude_align=True),
            "g4": g4, "g5": g5, "g8": g8, "anti_vacuity": av,
            "calibration_floors": calibration_floors(cand_docs),
        }
        if cand in ("A_prime", "C_prime"):
            for name, gate in (("G1", g1), ("G2", g2), ("G3", g3), ("G4", g4),
                               ("G5", g5), ("G8", g8), ("anti_vacuity", av)):
                if not gate["pass"]:
                    report["stop"].append(f"{cand}: {name}")
        elif cand == "B_prime":
            if g3["pass"]:
                report["stop"].append("B_prime: G3 did not fail (negative control)")
        else:
            report["report_only"].append(cand)
    report["pilot_scope"] = pilot_scope(docs)
    if not report["pilot_scope"]["pass"]:
        report["stop"].extend(report["pilot_scope"]["stops"])
    out = args.out or os.path.join(args.root, "analysis.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=2, sort_keys=True, allow_nan=True)
    print(f"ANALYSIS_STOP={len(report['stop'])} out={out}")
    return 0 if not report["stop"] else 1


if __name__ == "__main__":
    sys.exit(main())
