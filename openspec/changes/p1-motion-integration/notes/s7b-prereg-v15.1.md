# S7b preregistration v15.1 — final K_i arithmetic/housekeeping correction (C1a ShotSetup)

> **Status: DRAFT v15.1 — NOT FROZEN.** This is the final correction of the v15 text; the
> document version is v15.1. v15 passed process review; gate and mechanism remain only the
> K_i arithmetic and housekeeping items in §0.7. **v15.1 remains DRAFT until the gate and
> mechanism lenses confirm those two items.** No repo change, no seed run. Do not cite as
> frozen until that confirmation and the design-freeze/probe-freeze gates in §7/§14 close.
>
> Labels: **[P1]** in-repo pointer/recomputable; **[P2]** not self-provable in this repo
> (external opinion/analysis); **[P3]** v15 engineering setting proposed for freeze; **[P4]**
> filled by v15.1 measurement. Every number below carries one of these labels or is arithmetic
> from [P1] constants; provenance table §13. A [P2] number is **本仓内不可自证** and must be
> re-measured before it is a gate reading.

## 0. Supersession, bases, hashes, invalidation, and the v13→v14→v15 change maps

### 0.1 Bases and evidence

| item | value | label |
|---|---|---|
| code/records base (a12daec tree; engine identical to 5ee42ee) | `a12daec4b715d1097ea49b4499336ce745a0a945` (`a12daec`) | [P1] |
| S7b-0a engine base | `5ee42eec20168e74824656b5945d3b89169bfcd9` (`5ee42ee`) | [P1] |
| engine behavior / rollback base | `a7775211d65ee4d904fc9ca3d043b4ac1006aa70` (`a777521`) | [P1] |
| v12 frozen records base | `fcd1e887962168a12c1046d508543f319c37f315` (`fcd1e88`) | [P1] |
| v12 STOP results / errata | `b4ba9d58d314b079d08318813ad5985011c2ef45` (`b4ba9d5`); probe-line errata `92df78e` | [P1] |
| `main` at the time of drafting | `8dc50572f13fa65cac84ef47010338f9502d1af1` (`8dc5057`) — **does not contain `a12daec`; not a v15 base** | [P1] |
| v12 prereg, pre-errata bytes | sha256 `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d` | [P1] |
| v12 prereg, header-annotated bytes | sha256 `84c00380d63597f286d21e57cc819ebffc9f2849c4e4a6912561eb171f0c570f`; sign-off `11ce6aecc776c8e170c0a4806a8597490edea0ba951ddb571a9052d423ebc6bc` | [P1] |
| v12 STOP record / errata / harness README at `a12daec` | `notes/s7b0b-stopped.md` `849dec13…`, `probes/s7b0-v12/CALIBRATION_STOP_ERRATA.md` `21c8b181…`, `probes/s7b0-v12/harness/README.md` `91c80fc2…` | [P1] |
| v12 `PROBE_COMMIT` / `FREEZE_COMMIT` / `RESULTS_COMMIT` | `eaa3474` / `bc40469` / `b4ba9d5` | [P1] |
| v12 `PROBE_TREE` / `MANIFEST` / `RESULTS_TREE` | `bc2f1ead…` / `c096356c…` / `da2fc37b…` (249 files) | [P1] |
| S7b-0a identity | 22/22 `s7b0a_*`; default stream `93646113…`; verification `9af13b15…` | [P1] |

`a12daec` is the record-only mainline tree that contains the v12 STOP results, STOP record,
errata, harness README, and tasks pointer; `git diff 5ee42ee a12daec -- engine/` is empty
(0 lines) [P1]. `main` `8dc5057` is a different merge and does not contain `a12daec`; do not
use `main` as the v15 base. The v12 prereg has two hashes: the pre-errata bytes
`4134826a…` are the frozen sign-off artifact; `84c00380…` is the header-annotated file. Both
must be recorded; neither authorizes v15 seeds.

### 0.2 Invalidated for v15 evidence

1. v12 active contract and v12 IDs/windows (A′/C′/B′; 7201–7220/7221–7300/7301–7500). They are
   reserved/invalidated as in v13; v12 STOP provenance is retained, not erased.
2. **v13 mechanism matrix items that the review rejected:** A4 and S3 are deleted (A4≡A3; S3 is
   a no-op at `rem<=2.5` because the x-law target is already the shot spot). S2 is deleted;
   **S1 is the only carrier-y authority**. The v13 A4/S3/S2 text is not carried.
3. **v13 K_i derivation** `max(0.10, v0y²/(2*A_MAX))` as the final allowance. `v0y²/(2*A_MAX)`
   is a minimum stopping distance, not an upper bound on kinematic dy; v15 uses the offset +
   `A_BRAKE` form in §4.2.
4. **v13 G3 band 4.703125**; v15 uses **4.203125** (§4.4). v13 proxy numbers for the old band
   are not v15 readings.
5. **v13 hardcoded hook line numbers** `9484/11846` (probe-tree lines). On `a12daec` the actual
   lines are `9451` (segment), `11795` (legacy), `32484/32491` (test-only) (§5.1). The v15
   source guard scans call sites and does not hardcode line numbers.
6. **v13 max_abs_y pilot-only** and the 0.80-vs-0.10 ambiguity. v15 makes `max_abs_y<=0.60`
   hard in calibration/selection/terminal and defines the carrier hard cap + instrumentation
   guard in §4.2.
7. **v13 staging** that conflated design freeze and probe freeze; v15 separates
   design-freeze and implementation/probe-freeze gates (§7).
8. v12 probe decomposition, `pass_caught=0`, legacy protection ON, and 0.5 fallback remain
   invalid as v13/v14/v15 evidence (§0.3).
9. **v14 text/formula items invalidated by the v14 reviews:** S1 remainder direction/sign and
   the generic "carrier x" reassignment; the m/decision↔velocity conversion ambiguity and
   per-iteration (rather than net-applied) aggregate; the shared `sep_push_y` field for
   carrier cap/0.80/joint; the unqualified 94 % additive/causal wording; A3-alone as a separate
   mechanism; G3 align-active exclusion as a hard population rule; K_i without the
   heading/x-speed term and the 0.164 A2 fixture without the `|kin|<=K_i` assertion; pilot
   STOP applied to B″/ablations; design-freeze DoD including probe artifacts; freshness
   whitelist/negative controls missing v12 line 326 and `.scratch/notes` source ranges; the
   undefined `PATH_IDENTITY`; the "6.29 blocked by S6+6.29" wording; and the ~402 timebox
   count without a pilot/ablation formula.
10. **v15 K_i forced/joint arithmetic** (it added the 0.10 floor to the stopping terms), the undefined
    `carrier_y_residual_m`/unpaired `prediction_clipped`, a v12-byte-rewriting header pointer,
    and incomplete stage hash lists. v15.1 corrects these only; no mechanism/structure change.

### 0.3 v12 STOP evidence (retained provenance)

Seeds 7201–7220, A′/C′, off + ON [P1: `results/calibration_off|on/analysis.json`,
`CALIBRATION_STOP_REPORT.md`, `CALIBRATION_STOP_ERRATA.md`]:

| reading | A′ off/ON | C′ off/ON |
|---|---:|---:|
| drives / movement / entries | 332 / 583 / 332 | 355 / 686 / 355 |
| max per-decision \|R1_total\| / cumulative (m) | 1.316411 / 1.971857 | 1.412741 / 4.732292 |
| natural contacts (pre-share ≠0) | 199 | 310 |
| min 0.5 s `min_swept` (m) | 2.351699 | 2.298570 |
| proj / sep_inf / min margin | 0 / 0 / +0.394715 | 0 / 0 / +0.386771 |
| zero-RNG checks / violations | 1205 / 0 | 1371 / 0 |
| applied shares / 0.12 / 0.5 | `[0.0]` / 0 / 0 | `[0.0]` / 0 / 0 |
| `pass_caught` | 0 | 0 |
| G1 last-`u_post` / G2 budget / G3 p10 / G4 distance / G8 off | 1 / 0 / 0.834952 / 15 / 40 | 7 / 3 / 0.836005 / 9 / 62 |

Runtime 104.91 s off / 104.44 s ON for 20 seeds × 2 candidates (2.62 s/candidate-seed)
[P1: test logs]; 5400 s is the cargo timeout. STOP reasons: (i) the segment-mode pass-caught
creation had no hook (`pass_caught=0`); (ii) protection ON left R1 at 1.316/1.972 (A′) and
1.413/4.732 (C′) with 0 applied shares; (iii) gate 8 was vacuous under ON. R1 decomposition
defects are documented in the errata and are fixed in §5.2.

### 0.4 Three opinions, v13 review, and v14 review

The three post-v12-STOP opinions [P2] agreed on mechanism+gate BOTH, probe hook+R1
instrumentation defects, and the v13 mechanism-first/gate-split path. The three v13 reviews
[P2] returned **NOT FREEZE-READY** and produced the 17 corrections in §0.5. The three v14
reviews [P2] then returned **specific items only, no mechanism redesign**, implemented in
§0.6. The v12 STOP does not prove mechanism infeasibility; it proves the v12 probe/gate
implementation was insufficient. The v13/v14 reviews do not prove the mechanism is infeasible
either; they found specification defects that v15 fixes before any seed.

### 0.5 v14 change map (coordinator items 1–17)

| # | v13 defect | v14 fix | section |
|---|---|---|---|
| 1 | A4/S3 redundant; too many variants | A1/A2/A3 only; delete S3/A4; A″=A3+selected separation; B″ control; C″=C1 x-law+precision=true | §3 |
| 2 | S1/S2 two carrier-y authorities; 0.02 m vs 0.2 m/s dual units | S1 only; one canonical unit (m/decision); insertion, re-budget, aggregate cap, residual records written | §3.3 |
| 3 | 0.88 share can clip teammate | clip remainder to carrier x, then y within cap; pair infeasible ⇒ STOP; records | §3.3/§5.3 |
| 4 | K_i used A_MAX and ignored target offset | `K_i=\|y_start-y_entry\|+max(0.10,v0y²/(2*A_BRAKE))+eps`; A_LAT added; fixtures | §3.1/§4.2 |
| 5 | pilot lacked A3-alone/forced lateral disturbance | A3-alone (sep on, 0.5/0.5); forced 0.2–0.4 m/s multi-decision; all ablations before STOP | §3.5/§7.2 |
| 6 | max_abs_y pilot-only; 0.80 vs 0.10 ambiguity | max_abs_y≤0.60 hard in cal/sel/terminal; carrier hard 0.10+eps; 0.80 instrumentation guard; joint bound | §4.2 |
| 7 | G3 band 4.703125 | band 4.203125 (4 full 0.1 s substeps); proxy 147/1.000, 210/0.9737; self-test 4.15/4.25; align-active exclusion | §4.4 |
| 8 | power language implied powered non-inferiority | pass=failure to reject; ~50 % power at 3·SE threshold; no 600 fallback | §8 |
| 9 | hook line numbers 9484/11846 | a12daec lines 9451/11795/32484/32491; fresh probe; source guard scans call sites | §5.1 |
| 10 | nominal/reference ignored A2 align/y_entry | flags passed to nominal and reference; missing/mismatch ⇒ STOP | §5.2 |
| 11 | freshness whitelist/negative controls incomplete | v13/v14 docs + a12daec STOP/tasks whitelist; source-range negative controls; freeze scan hashes; independent scan | §6.2 |
| 12 | staged freeze conflated | design freeze → probe freeze → pilot → calibration → signoff → baseline → thresholds → selection → terminal; new hashes | §7.1 |
| 13 | outcome matrix implicit | explicit A″/C″/B″ matrix; C″ non-selection pre-declared, not run-level STOP | §7.3 |
| 14 | floors dropped per-seed; 0.12 loophole | v12 per-seed floors restored; pilot aggregate; extension pooled ×2; real 0.12 required; rare classes report-only only with forced fixture | §6.3 |
| 15 | base/scope table incomplete | a12daec/5ee42ee/a777521/fcd1e88/8dc5057; both v12 hashes; S6 save-caught scope exclude; owner no-descope sign-off | §0.1/§1.3/§11 |
| 16 | proxy minimum misstated as 0.024 | minimum is 0.020 (arc goal); `threshold_i=max(0.02, ceil_to_0.001(3SE_i))` | §8 |
| 17 | v12 STOP provenance at risk | invalidated/frozen lists retained; v12 STOP hashes and reasons retained; 6 must-fix map in changelog | §11/changelog |

*§0.5 is the historical v14 map; where it differs from §0.6, §0.6 is authoritative.*

### 0.6 v14→v15 final text/formula corrections (review items 1–15)

| # | v14 residual item | v15 resolution | section |
|---|---|---|---|
| 1 | S1 remainder sign/direction implicit; "carrier x" too generic | capped carrier y remainder → teammate with **opposite sign**; teammate clip remainder → carrier along **carrier separation direction `u_c`**, not generic x; forced control asserts signs and pair distance | §3.3/§3.5 |
| 2 | m/decision↔velocity conversion and aggregate ambiguous | `delta_y*dt` position cap written; per-substep cap `0.02 m` ⇒ `0.2 m/s`; aggregate = **net applied** after Gauss-Seidel, not per-iteration requests | §3.3 |
| 3 | G8.4 reused one `sep_push_y` for three gates | separate fields: `carrier_y_aggregate_m` hard 0.10+eps; total `sep_push_y` for 0.80 guard + joint; joint fixture values given | §4.2 |
| 4 | 94 % written as additive/causal | 93.8 % is no-separation counterfactual; additive direct separation is 28.2 % (1.335/4.732) | §2 |
| 5 | A3-alone treated as separate variant | A3 and A3-alone merged; A3-alone retained only as the 0.5/0.5 control (no S1) | §3.2/§3.5 |
| 6 | G3 align-active exclusion was a hard population rule | exclusion is **report-only**; no-exclusion C′ proxy n=210 p10=0.9737 is gate of record; C″ re-measured | §4.4 |
| 7 | K_i fixture values not pinned | A_BRAKE 0.478125 vs A_LAT 0.4723 at v0y=2.2/offset=0.1; kin=0.475 narrow-window fixture makes swapped mutation red | §4.2/§4.3 |
| 8 | K_i lacked heading/x-speed term; A2 control not asserted | `H_i` heading/x-speed term; A2 heading 0.5@3 gives K_i≈0.1616, fixture kin 0.160 asserts `|kin|<=K_i`; v0y=2.017 fixture 0.164; forced disturbance vy0 0.65–0.75 | §4.2 |
| 9 | G3 align-active used y_entry proxy | actual solver flag `atan2(target_y-y,target_x-x)-heading`; proxy recompute; report-only; C″ re-measure | §4.4 |
| 10 | "Wait:" drafting artifact; phase rule mixed; immediate-entry/max_abs resolution unclear | removed; pilot report-only, calibration diagnostics, selection hard; immediate=P5b only; max_abs_y 0.5 s emitted-beat hard + substep diagnostic; natural align_active may be 0 (forced A2 satisfies) | §4.2/§6.3/§7.2 |
| 11 | design-freeze DoD included probe artifacts | design freeze = design artifacts only; analyzer/gates/self-test/manifest/`V13_PROBE_COMMIT` clean moved to probe-freeze DoD | §14.1/§14.2 |
| 12 | §7.1 seed wording loose | pilot 6881–6883 only after both freezes; selection/terminal forbidden before pilot/calibration/sign-off/baseline/thresholds | §7.1 |
| 13 | pilot STOP applied to B″/ablations | G8.1–G8.5/S1/populations STOP only A″/C″; B″ only G3 negative-control direction; ablations report-only; A1 0.254 expected; A3-alone no S1 | §7.2 |
| 14 | freshness whitelist/negative controls incomplete | add v12 line 326 + v12 signoff/changelog; add `.scratch/notes/.../review-round2.md:110` source range; freeze scan hashes; independent scan | §6.2 |
| 15 | outcome matrix/S6/path identity/extension/timebox gaps | add A″pass/C″fail/B″not-G3-fail row; S6/6.29 split; `PATH_IDENTITY_SHA256`; extension selection-only; timebox formula | §6.3/§7.3/§8/§10/§14.3 |

### 0.7 v15→v15.1 final corrections (gate/mechanism K_i + housekeeping)

| # | v15 residual item | v15.1 resolution | section |
|---|---|---|---|
| 1 | K_i forced/joint arithmetic wrong: it added the 0.10 floor to the forced stopping terms and inflated the joint boundary | `max(0.10,0.033008/0.043945)=0.10`; forced assert `|kin|<=0.10`; joint K=0.10, pass 0.110+0.080=0.190≤0.20, fail 0.150+0.090=0.240>0.20; v0y=2.2/A2/H fixtures unchanged (0.378125/0.16161/0.35) | §4.2/§4.3/§13 |
| 2 | `carrier_y_residual_m` and `prediction_clipped` pairing undefined | `carrier_y_residual_m = sep_push_y_i - carrier_y_net_m` (signed/absolute); every `prediction_clipped` pairs with `pair_id` + projected remainder/absorption or `pair_infeasible`; unpaired ⇒ STOP | §3.3/§5.3 |
| 3 | v12 header-pointer could rewrite v12 bytes | **Do not modify v12 prereg bytes**; v15.1 pointer goes into `notes/s7b0b-stopped.md` and `tasks.md`; preserve annotated hash `84c00380…`; v13 header may point to v15.1 | §14.1 |
| 4 | Stage hash lists incomplete; pilot heading/phasing wording | Add design-freeze `FRESHNESS_V15_SHA256`/`SCAN_SCRIPT_SHA256`/`DEFINITION_PATHS_SHA256`/`NEGATIVE_CONTROLS_SHA256`; probe-freeze `MANIFEST_SHA256`/`RUNTIME_BUDGET_SHA256`/`DEFAULT_BUILD_STREAM_SHA256`; §9 canonical; pilot heading fixed; "at selection" added; explicit freeze-order sentence in §14.2 | §3.5/§4.4/§7.1/§14.2 |

## 1. Invariants, scope, and S6 exclusion

### 1.1 No threshold relaxation

Carried physical thresholds: G1 nominal-relative `-0.05`, vector `D_brake`, no `K_REV`,
heading bit-replay, last `u_post>=0`; G2 `|sep_dx_internal|<=0.80`; G3 median `[0.95,1.00]`,
p10≥0.90, p99≤1.052 on the v15 band; G4 `backward_push_sum`/reference-entry deficit + distance
check; G5 P5a/P5b; G8 §4; local 2.2 m endpoint, 2.14 m 0.5 s swept, `proj=0`, `sep_inf=0`,
`min>-1e-9`. The v15 K_i offset+heading/x-speed+A_BRAKE form, G3 band, align-active
report-only rule, max_abs_y hard gate, and absolute floors are pre-declared
population/derivation fixes, not threshold changes;
if the opinions reject them, STOP/re-derive. No 0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE
value is loosened.

### 1.2 No override; no candidate switch; no probe-only rerun

- No position/velocity override, mask, coordinate restore, or heading teleport. All mechanism
  laws are target selection, solver desired-speed/turn law, or predictive velocity-correction
  share. A test-only write to carrier position/heading, `reported_y != raw_actual_end_y`, or
  `vy:=0` after integration is STOP.
- No candidate switch/waiver/post-hoc mask. Fixed A″→C″; both pass ⇒ A″; B″ never selectable.
  Probe/instrumentation failure is STOP, not a silent C″ upgrade.
- No probe-only rerun. Any post-seed change to mechanism/gate/population/threshold/window/
  candidate/analyzer/probe path/hash ⇒ new version + new IDs + full rerun. v15 is the new
  version after the v12 STOP and the v13 review.
- No S7a-only scope descope. The owner scope sign-off in §14.3 explicitly records that v15 is
  not narrowed to S7a and does not use an S7a-only descope to avoid the ShotSetup mechanism.

### 1.3 S6 save-caught scope exclusion (explicit)

S6 remains STOPPED. v15 has no S6 claim, no sync/archive, no new L1/ratchet/benchmark/golden
v15/`MODEL_VERSION`, no `interpretation.js` change. The following are **out of scope** and
must not be touched:

| excluded | reason |
|---|---|
| `save_x`, `save_y`, `save_t`, `P_end`, `epoch`, `first-anchor` | S6 save-caught fields; S6 STOPPED; not S7b |
| viewer changes | S7b-engine only; S7b-viewer remains after engine |
| S8a saved | blocked by S6 |
| S8b / S9b | blocked by S6 + 6.29 |
| 6.29 | blocked by S6 |
| S7a-only descope | forbidden; owner scope sign-off required |

S7b-engine starts only after the v15 terminal pass; it is mechanism + re-anchor, not viewer.

## 2. Mechanism diagnosis (unchanged physics; v15 wording)

**Closed-loop drift.** v12 target `target_y=p.y` every decision; separation changes y, the next
target y re-anchors, the push becomes permanent, and the loop chases the new y. C′ (8 m
waypoint, precision 1.0) has more lateral freedom and drifts more. Calibration signature:
`corr(r1,kin)=0.8655/0.8635`, `corr(|r1|,|kin|)=0.8634/0.8622` (A′/C′) [P1 recomputable from
raw + §4.2; external script `/tmp/s7b0b_analysis/sim.py` [P2]]. On the worst C′ drive, the
**no-separation counterfactual** ends at 0.295 m versus 4.732 m actual; 4.437 m (93.8 %) of the
end drift is absent when separation is removed. This is a counterfactual result, **not** an
additive or causal decomposition. The additive decomposition along the actual trajectory is
4.732 = 3.396 kinematic + 1.335 direct separation, so direct separation is 28.2 %
(1.335/4.732), not 94 % [P1 recomputable from `raw/C_prime/seed-7210.json` with §4.2].

**Kinematic necessity.** A fixed 0.10 m per-decision gate is physically impossible at
`|vy0|>sqrt(2*0.10*A_BRAKE)=sqrt(1.28)=1.1314 m/s` (A_BRAKE=6.4) or `sqrt(2*0.10*A_LAT)=
sqrt(1.30)=1.1402 m/s` (A_LAT=6.5). At `|vy0|=2.2`, the minimum lateral stopping distance is
`2.2²/(2*6.4)=0.378125 m` under A_BRAKE. v15 therefore uses the offset+heading/x-speed+A_BRAKE allowance in
§4.2, not a constant 0.10.

**Design principles.** (1) absolute `y_entry`; (2) align/brake-first before translating;
(3) carrier absorbs only the 0.12 predictive share, teammate 0.88/1.0, with a single carrier-y
authority; (4) no final-settle pseudo-variant (S3 deleted) — the x-law already targets the shot
spot at `rem<=2.5`; (5) no post-hoc repair; if the law cannot pass, STOP/redesign.

## 3. Mechanism candidate matrix (A1–A3, S1, C1) and composites

### 3.1 Shared definitions and constants

For a drive created at real pre-state `p0`, heading `h`, attack direction `dir=±1`:

```
goal_x=105 if dir>0 else 0;  dist_i=dir*(goal_x-p_i.x);  rem_i=max(dist_i-target_dist,0)
y_entry=p0.y                 # captured once at drive creation
```

Constants [P1: `engine/src/lib.rs`, `engine/src/motion.rs`]: `STEP=2.5`,
`FAR_WAYPOINT_M=8.0`, `CARRIER_SPEED_MS=5.0`, `DECISION_DT=0.5`, `SIM_DT=0.1`,
`SHOT_DRIVE_MAX_TICKS=16`, `A_MAX=8.0`, `A_BRAKE=6.4`, **`A_LAT=6.5`**, `V_REVERSE=0.5`,
`MAX_TURN_RATE=4.0`, `V_MAX=9.5`, `SAME_TEAM_MIN_DIST_M=2.2`,
`SAME_TEAM_SWEPT_MIN_M=2.14`, `SWEPT_LIGHT_SHARE=0.12`, `ARRIVE_RADIUS_M=1.0`.
v15.1 settings [P3]: `ALIGN_THRESH=0.15 rad`, `PRECISION_M=0.25`,
`CARRIER_Y_CAP_M=0.10` **per decision** (the only canonical carrier-y unit; 0.02 m/substep is
its derived per-substep value, not a second setting), `KIN_EPS=1e-9`, `CAP_EPS=1e-6` only for
cap speed. No A/S law writes carrier position, velocity, or heading after integration.

### 3.2 A-family — only A1, A2, A3

| ID | y target | align/brake-first | role |
|---|---|---|---|
| **A1** | `y_entry` all drive | off | y-lock reference |
| **A2** | `p_i.y` (current, v12) | on | align reference |
| **A3** | `y_entry` | on | primary aim |

**A1.** Store `y_entry` at drive creation; every movement decision sets
`target=(target_x,y_entry)`, `Hold`, cap 5.0. No position/velocity write. Reference/nominal
replay uses the same target.

**A2.** Test-only `carrier_align` flag (solver flags; applies only to `probe_carrier`). Per
0.1 s substep:

```
theta_err=wrap(atan2(target_y-y,target_x-x)-heading)
if carrier_align && |theta_err|>ALIGN_THRESH && speed>V_REVERSE: v_des=0
turn_allowed follows the existing rule (|theta|>pi/2 && speed>V_REVERSE => no turn)
omega=min(MAX_TURN_RATE,A_LAT/max(speed,V_REVERSE))
```

This brakes/turns in place; heading stays solver-derived. Writing `vel=(0,0)` or
`heading=target_heading` is forbidden and must be red.

**A3=A1+A2.** Primary aim. **A4 and S3 are deleted**: A4≡A3, and S3's `rem<=2.5` target equals
the A′ x-law target (the x-law already targets the shot spot), so S3 is a no-op. No
final-settle variant exists in v15. A3 and A3-alone are the **same mechanism**; A3-alone is
retained only as the **0.5/0.5 separation control** (A3 with the predictive layer at default
0.5/0.5 shares, no S1), not as a separate candidate. It is the attribution arm: if the
A3-alone control passes and A″ fails, S1 is the cause; if both fail, the aim law is the cause.

**Expected no-separation readings** (external counterfactual; ranking aid only) [P2:
`/tmp/s7b0b_analysis/counterfactual.py`]:

| variant | A′ max \|dec\|/Σ\|r1\|/end | C′ max \|dec\|/Σ\|r1\|/end |
|---|---|---|
| base v12 | 0.700 / 0.700 / 0.021 | 0.485 / 0.749 / 0.193 |
| A1 y-lock | 0.700 / 1.397 / 0.254 | 0.392 / 1.139 / 0.200 |
| A2 align | 0.164 / 0.164 / 0.000 | 0.087 / 0.087 / 0.000 |
| A3 y-lock+align | 0.164 / 0.328 / 0.012 | 0.087 / 0.153 / 0.010 |

The external scripts disagree in absolute detail (the same A′ extreme reads 0.700 m no-sep end
in `nosep_end.py`, 0.021 m in `counterfactual.py`); use only the direction. Align dominates;
**A1 alone can worsen cumulative drift** and is not selectable. The engine pilot measures.

### 3.3 S1 — the only carrier-y authority

**S1 predictive carrier share 0.12/0.** In `plan_predictive_separation` (motion.rs), current
pair shares are `(0.5,0.5)`. v15 adds a test-only `carrier_share` (default 0.5 for production
identity; Probe 0.12). For a pair `(a,b)`:

```
if a==carrier: (share_a,share_b)=(0.12,0.88)
else if b==carrier: (0.88,0.12)
else: (0.5,0.5)
wall/frozen overrides to (1,0)/(0,1) as today
```

**Canonical unit and velocity conversion.** The only carrier-y cap unit is **meters per
decision**: `CARRIER_Y_CAP_M=0.10`. The predictive solver applies a velocity correction
`delta_y` (m/s) and updates the predicted position by `delta_y*dt` (m); the per-substep
position cap is `0.10/5=0.02 m`, and the per-substep velocity cap is
`0.02/SIM_DT=0.2 m/s`. The cap is checked as a **position delta** (`delta_y*dt`), not a raw
velocity. `0.2 m/s` is derived and is not a second setting.

**Insertion point and re-budget.** The share is applied to the pair correction vector inside
`plan_predictive_separation`, **before** `prioritized_budget_delta(target_part,delta,A_MAX*dt)`.
The capped carrier vector and the teammate vector are both re-budgeted inside
`prioritized_budget_delta`; the cap is a requested-y reduction, not a post-budget position
write. Record `cap_clipped` separately from `budget_clipped`.

**Per-carrier aggregate (net applied, after Gauss-Seidel).** For each substep record
`net_applied_y = planned_vel_final.y - planned_vel_pre.y` (the **net** change after all
Gauss-Seidel iterations, not the sum of per-iteration requests), and convert to meters with
`*dt`. Across pairs and the 5 substeps:
`carrier_y_aggregate_m = Σ_substeps |net_applied_y*dt|`. The hard cap is
`carrier_y_aggregate_m <= 0.10 + KIN_EPS`. Record `carrier_y_net_m` (signed),
`carrier_y_aggregate_m`, and `carrier_y_residual_m`. Define
`carrier_y_residual_m = sep_push_y_i - carrier_y_net_m` (total separation component minus net
applied S1 correction; record signed and absolute). A `prediction_clipped` event must be
paired with a recorded `pair_id` and either `clip_remainder_projected_m`/`absorbed_y` or
`pair_infeasible`; an unpaired `prediction_clipped` is STOP. Summing per-iteration requests is
forbidden (double counting).

**Remainder signs and directions.** If the carrier's requested y is capped, the remainder
`r = requested_y - capped_y` is given to the teammate with the **opposite sign** (`-r`) along
the pair separation direction (the teammate's correction direction is opposite the carrier's).
If the teammate clips, its clipped remainder `r_t` is reassigned to the carrier **along the
carrier's separation direction `u_c`** (the pair normal / the direction the carrier is pushed
away from the teammate), not a generic x-axis; project `r_t` onto `u_c`, add the projected
component within the carrier aggregate cap, and record `clip_remainder_projected_m` and
`clip_remainder_residual_m`. If the pair still cannot meet the trigger, `pair_infeasible` ⇒
STOP. Record `teammate_y_remainder_sign`, `clip_remainder_sign`, `projected_m`, `residual_m`.

**Illustrative clip fixture [P3].** `v_req=1.4 m/s`, old 0.5/0.5 per-side 0.7 m/s; new
teammate 0.88×1.4=1.232 m/s; at a 0.8 m/s budget the teammate clips 0.432 m/s. The clipped
remainder is projected onto `u_c` and reassigned to the carrier within the aggregate cap; the
forced control asserts the sign, pair distance, and residual.

**No 0.5 fallback.** `fallback_0_5_observed` must be false; a 0→0.5 mutation is red. S2 is
deleted; there is no second carrier-y clamp/authority.

### 3.4 C1 precision rule

**C1 = C′ x-law with precision=true**: `target_x=clamp(p.x+dir*min(rem,8.0),0,105)`,
precision true, `ENTRY_TOL=0.25`. C′ precision=false (1.0 m) is invalid because its arrival
sphere permits 1.0 m y error, incompatible with end shot-y 0.30. If C″ fails, select A″ only;
do not revert to C′ precision=false. A C″ precision=false mutation must make the gate-8
fixture red.

### 3.5 Composites, pilot ablations, and forced controls

| ID | x-law | A | S | precision | selectable |
|---|---|---|---|---|---|
| **A″** | A′: `rem` | A3 | S1 | true | yes (first) |
| **C″** | C1: `min(rem,8.0)` | A3 | S1 | true | yes (second) |
| **B″** | B′: `min(rem,2.5)` | A3 | S1 | true | no (negative control) |

A″/C″ differ only in x-law; B″ isolates the gate-3 failure direction (v12 B′ median 0.741
[P1: v12 §8.9]). B″ must fail G3; if it passes, STOP/investigate.

**Pilot arms (A″/C″ gated; A1/A2/A3-alone report-only; B″ negative control):** A1; A2; **A3-alone 0.5/0.5 control**
(A3 with separation on, default 0.5/0.5 shares, no S1); A″; C″; B″. The A3-alone control is
the attribution arm: if it passes and A″ fails, S1 is the cause; if both fail, the aim law is
the cause.

**Forced sustained lateral velocity disturbance.** A test-only forced fixture injects
`vy0 ∈ {0.2,0.3,0.4,0.65,0.70,0.75} m/s` (the 0.65–0.75 band is mandatory) and sustains a
lateral disturbance over ≥3 decisions (constructed pre-state / repeated pair pushes; no
candidate parameter change). Each level asserts `|kin_dy_i| <= K_i` with the v15 K_i formula.
Record `align_active`, carrier-involving `prediction_pairs`,
`carrier_y_aggregate_m`, `prediction_clipped`, `absorb_ok`, `end_shot_y`, `no_sep_end`. STOP
if end shot-y >0.30, no-sep >0.25, `|kin|>K_i`, or pair infeasible. This fixture is run in the
pilot/self-test, not as a seed window.

**Positive controls/mutations (before first candidate seed):**
1. A2/align control: heading error 0.5 rad, speed 3 m/s ⇒ `v0y≈1.438276`,
   `K_i≈0.16161`; fixture `kin=0.160` must assert `|kin|<=K_i` (0.164 fails this K_i and is
   reported separately). Second fixture `v0y=2.017` gives `K_i≈0.3178`; `kin=0.164` must
   assert `|kin|<=K_i`. `vel=0`/`heading=target` red.
2. A1/A3: forced +0.4 m y push; next target y is `y_entry`; current-y mutation red.
3. S1 share: forced carrier pair; applied share 0.12/0 (or 0 with attribution); 0.5 mutation
   red; `fallback_0_5=false`.
4. S1 aggregate cap: cross-pair/substep accumulation; carrier y >0.10 m ⇒ red; residual/pair
   infeasible record red when fabricated.
5. S1 remainder signs/aggregate: capped carrier y remainder goes to the teammate with the
   **opposite sign**; teammate clip remainder is projected onto the **carrier separation
   direction `u_c`** (not generic x) and reassigned to the carrier within the aggregate cap;
   a forced control (carrier y=0, teammate y=−2.3) asserts correction signs, `pre_min_m`/
   `post_min_m≥2.2`, swept≥2.14, and the net-applied aggregate (not per-iteration requests).
   Unabsorbed remainder or any `prediction_clipped` without a recorded remainder/absorption
   ⇒ pair infeasible/STOP; mutation dropping or sign-flipping the remainder is red.
6. Forced lateral disturbance: §3.5 fixture; end shot-y >0.30 red.
7. Pass-caught hook: segment-mode drive records `origin=pass_caught`; deleting the hook red.
8. Decomposition: start 10.0, nominal 10.1, actual 10.15 ⇒ `kin=+0.1`, `sep=+0.05`,
   `r1=+0.15`; v12 bug (`sep=+0.15`, `kin=0`) red.

## 4. Gate 8 v15 split; G3 band; joint feasibility

### 4.1 Decomposition (fixed)

For every movement decision on the real pre-state:

```
nominal_end_y_i = carrier-only nominal end y
                  (same target, precision, A2 align, y_entry; 5x0.1 s; no other players)
kin_dy_i        = nominal_end_y_i - start_y_i
sep_push_y_i    = raw_actual_end_y_i - nominal_end_y_i
sep_push_y_pre_i= post_projection_projected_y_i - nominal_end_y_i
r1_total_i      = raw_actual_end_y_i - start_y_i = kin_dy_i + sep_push_y_i
```

`nominal_end_y` is from `shot_setup_carrier_only_nominal_end` **with the A2 align/y_entry
flags**, not the current default flags. Missing/non-finite ⇒ STOP. The `r1_total` consistency
check is retained diagnostic only. Drive level:

```
y_entry       = carrier y at drive creation (after entry-zeroing)
end_shot_y    = last raw_actual_end_y - y_entry
no_sep_end    = reference replay end y - y_entry   (same A3 law, no separation)
max_abs_y     = max_i |raw_actual_end_y_i - y_entry|
kin_sum/sep_sum = sum_i kin_dy_i / sum_i sep_push_y_i   (report)
```

The reference replay for `no_sep_end` and gate 4 must use **y_entry + A2 align**; the current
`reference_drive` uses current y and no align. A mismatch is a probe failure/STOP.

### 4.2 Gate 8 hard gates

**G8.1 End shot-y.** `|end_shot_y|<=0.30 m` per completed drive. Derivation [P3]: 0.25
precision + 0.05 discrete-integration margin. 0.29 passes, 0.31 fails.

**G8.2 No-separation end.** `|no_sep_end|<=0.25 m`. 0.24 passes, 0.26 fails. v12 no-sep
maxima 0.700/0.749 (re-anchoring); A2/A3 counterfactuals 0.000/0.012 [P2]. A fresh engine value
>0.25 ⇒ STOP/redesign.

**G8.3 Per-decision kinematic allowance (offset + heading/x-speed + A_BRAKE).** For every
movement decision:

```
offset_i    = y_start_i - y_entry
theta_err_i = wrap(atan2(target_y-y_start_i, target_x-x_start_i)-heading_start)
u0_i        = dir * v0x_i
H_i         = max(0, |u0_i|*SIM_DT*|theta_err_i| - |v0y_i|*SIM_DT)
K_i         = |offset_i| + max(0.10, v0y_i^2/(2*A_BRAKE)) + H_i + KIN_EPS
|kin_dy_i| <= K_i
```

Derivation [P3]: the nominal target is absolute `y_entry`, so a carrier starting `offset_i`
away can legitimately move that much. `v0y²/(2*A_BRAKE)` is the minimum lateral stopping
distance under the lateral/brake budget: `A_BRAKE=6.4` is the braking bound, `A_LAT=6.5` is
the turn/lateral cap, and `A_MAX=8.0` is the **total vector** budget, not the lateral stopping
bound. `H_i` is the conservative heading/x-speed term: it adds only when the first-order
lateral displacement implied by the heading error and x-speed exceeds the already-counted
`|v0y|*SIM_DT`; it is zero for a velocity-derived heading with small lateral speed. 0.10 is
the retained v12 per-decision floor.

**K_i fixtures (pinned).**
- v0y=2.2, theta=0, offsets {0,0.1,0.3,0.5} ⇒ K={0.378125, 0.478125, 0.678125, 0.878125}.
- v0y=2.2, offset=0.1, kin=0.475 ⇒ passes `K_A_BRAKE=0.478125`; an A_LAT-swapped
  `K_A_LAT=0.4723077` **fails** (hence swapped mutation red); A_MAX denominator
  `K=0.3025` fails; offset-omitted `K=0.378125` fails. This narrow window pins the formula.
- A2 control heading 0.5 rad @3 m/s: `v0y≈1.438276`, `u0=2.6327`, `H≈0`,
  `K_i≈0.16161`; fixture kin=0.160 must assert `|kin|<=K_i`; kin=0.164 fails this K_i
  (reported separately). Second fixture `v0y=2.017`, `K_i≈0.3178`; kin=0.164 must assert
  `|kin|<=K_i`.
- Heading/x-speed H fixture: `u0=5.0`, `theta_err=0.5`, `v0y=0`, `offset=0` ⇒
  `H=5.0*0.1*0.5=0.25`, `K_i=0.35`; fixture kin=0.30 must pass, while an H-omitted
  `K_i=0.10` must fail (mutation red). This pins the heading/x-speed term independently of
  the A2 fixture, where H happens to be 0.
- Forced lateral disturbance `vy0∈{0.2,0.3,0.4,0.65,0.70,0.75}`: each decision asserts
  `|kin|<=K_i`. At vy0=0.65/0.75, theta=0, offset=0:
  `K_i=max(0.10,0.033008/0.043945)=0.10`; the forced fixture must assert `|kin|<=0.10`
  (or use a recorded forced kin <=0.10).
A silent A_LAT or A_MAX substitution is red; if an A_LAT variant is chosen, it must be
declared as a separate setting, not silently swapped.

**G8.4 Separation fields: three distinct operators.** The three checks use **different
fields** and must not be collapsed into one `sep_push_y`:

```
carrier hard:      carrier_y_aggregate_m <= 0.10 + KIN_EPS
                   # S1 net-applied carrier-y authority (§3.3), not total sep_push_y
instrumentation:   |sep_push_y_i| <= 0.80
                   # total separation component raw_actual-end minus nominal; physical guard
joint per-decision:|kin_dy_i| + |sep_push_y_i| <= K_i + 0.10 + KIN_EPS
                   # uses total sep_push_y, not carrier_y_aggregate_m
```

`EPS_SEP_Y=0.80=2*A_MAX*SIM_DT²*5` is the **instrumentation guard**, not the carrier quality
gate. `carrier_y_aggregate_m` is the net applied S1 correction after Gauss-Seidel (§3.3), not
the total separation component. All three must hold. Fixtures:
- carrier aggregate 0.09 passes, 0.11 fails;
- total `sep_push_y` 0.79 passes, 0.81 fails;
- joint fixture: v0y=0.65, theta=0, offset=0 ⇒ `K_i=0.10`; kin=0.110, sep=0.080 ⇒
  0.190 `<=` K_i+0.10=0.20 **passes**; kin=0.150, sep=0.090 ⇒ 0.240 **fails**.
`sep_push_y` null/missing ⇒ STOP. `sep_push_y_pre` must be recorded; the natural-contact floor
uses the pre-exemption nonzero vector.

**G8.5 max_abs_y hard.** `max_abs_y<=0.60 m` is hard in **calibration, selection, and
terminal**, not pilot-only. Resolution is pinned: the hard `max_abs_y` uses the **0.5 s
emitted-beat decision endpoints** (`raw_actual_end_y_i`, the same resolution the viewer sees);
`max_abs_y_substep` at 0.1 s substeps is **report-only/diagnostic** and does not replace the
0.5 s gate. 0.59 passes, 0.61 fails. It catches oscillation that a final signed end shot-y
could hide; it is a joint bound with G8.3/G8.4, not a replacement.

**G8.6 Local separation invariants.** `projection_triggers==0`,
`constraint_infeasible_count==0`, `min_separation_margin_m>-1e-9`,
`min_endpoint_separation_margin_m>=-1e-9` (endpoint ≥2.2 m),
`min_swept_separation_m>=2.14 m` on the **0.5 s emitted-beat interval** (decision start→end
linear interpolation), not 0.1 s substeps. Substep min is diagnostic; 0.1 s substitution red.

### 4.3 Gate-8 self-test / mutation matrix

| fixture | pass | mutation ⇒ red |
|---|---|---|
| G8.1 | 0.29 | 0.31; cumulative R1 substituted; sign-cancel path |
| G8.2 | 0.24 | 0.26; v12 current-y reference; replay omitted |
| G8.3 | v0y=2.2, offset 0.1, kin=0.475, K_BRAKE=0.478125; A2 heading 0.5@3, K=0.16161, kin=0.160; H fixture u0=5,θ=0.5, K=0.35, kin=0.30 | A_MAX denom 0.3025; A_LAT denom 0.4723077; offset omitted 0.378125; kin=0.164 vs K=0.16161; H omitted K=0.10 |
| G8.4 | carrier agg 0.09; total sep 0.79; joint 0.110+0.080=0.190≤0.20 (K=0.10) | carrier agg 0.11; total sep 0.81; joint 0.150+0.090=0.240>0.20; fields conflated; null accepted |
| G8.5 | max_abs_y(0.5 s)=0.59; substep diagnostic separate | 0.61; pilot-only gate; 0.1 s substep substituted for the 0.5 s hard gate |
| G8.6 | 2.2/2.14/proj=0/sep_inf=0/min>-1e-9 | endpoint dropped; 0.1 s swept; proj>0; negative margin |
| decomposition | +0.1/+0.05 | v12 `sep=actual-start`, `kin=0`; r1 substituted |
| C1 | precision=true, 0.25 | precision=false 1.0 m; C′ precision=false selected |

### 4.4 G3 population: band 4.203125, align-active report-only, C″ re-measure

**v12 band known-red.** v12 band `2*ARRIVE_RADIUS_M+ENTRY_TOL` = 2.25 (A′)/3.0 (C′), p10
0.834952/0.836005 [P1: `analysis.json`]. Retained as known-red diagnostic.

**v15 band.** The decision has 5×0.1 s substeps, but the 5th substep is the last one before
the next decision/entry and is where braking/settling occurs; the expected translation is
**4 full 0.1 s substeps at cap speed**, not 5. Therefore:

```
G3_BAND = CARRIER_SPEED_MS²/(2*A_BRAKE) + 4*SIM_DT*CARRIER_SPEED_MS + ENTRY_TOL
        = 1.953125 + 2.0 + 0.25 = 4.203125 m
```

Exclude decisions with `rem<=G3_BAND`, in addition to v12 exclusions (first movement, cap
`decision_idx<=first_cap_index`, high-start `|u0|>5.0+CAP_EPS`, entry/exhaustion). Thresholds
remain median `[0.95,1.00]`, p10≥0.90, p99≤1.052, n≥10. Self-test: rem=4.15 excluded;
rem=4.25 included and counts; a mutation to 4.703125/2.25 must be red.

**Proxy recomputation (gate of record, no align exclusion).** v12 raw, deterministic; not a
v15 measurement [P1 recomputable from `planned_dx`/`rem` + formula]:
- A′ band 4.203125: n=**147**, median 1.000, p10=**1.000**, p99=1.000 (gate of record).
- C′ raw with the C″ band 4.203125: n=**210**, median 1.000, p10=**0.9737**, p99=1.000
  (gate of record proxy).
No align-active exclusion is applied to the gate of record. A prior 208/0.9762 illustration
used the v12 `target_y` and is not the v15 solver flag; it is withdrawn as a gate number.

**Align-active (report-only).** The actual solver flag is
`align_active = carrier_align && |wrap(atan2(target_y-y,target_x-x)-heading)| > ALIGN_THRESH
&& speed > V_REVERSE`, using the decision's **actual target_y** (for A3 this is `y_entry`),
not a `y_entry` proxy or the v12 current-y target. Record align_active per decision and report
the G3 with/without-exclusion numbers as **report-only**; do not use the exclusion to gate.
Natural align_active may be 0; the forced A2 control satisfies the align-active presence check.

**C″ law re-measurement.** The 0.9737 above is C′ raw under the C″ band; it is **not** a C″
measurement. The C1 precision=true law must be re-measured in the pilot/calibration. If C″
p10<0.90 or p99>1.052, STOP/re-derive; do not borrow the C′ proxy as a pass.

**Joint G3/G8.** Selection requires both G3-v15 (band 4.203125, no-exclusion gate of record) and
G8.1–G8.6. If either fails, STOP/re-derive; no candidate on one gate while the other is red.
G1 (vector braking/no K/heading replay/last u_post), G2, G4 (`backward_push_sum`/deficit +
distance), G5, G6, G7 carry unchanged. v12 calibration G1 last-`u_post` 1/7 and G4 distance
15/9 are selection-stage STOP risks, not waived; the A2 align law and mechanism-consistent
reference must remove them. Any fresh fail at selection is STOP.

## 5. Probe instrumentation fixes (fresh v15 probe)

### 5.1 Pass-caught hook at the a12daec lines; source guard without hardcoded lines

On `a12daec` the actual production call sites are:

| site | line | status |
|---|---:|---|
| segment-mode `tick_inner` shot-setup creation | **9451** | missing hook in v12; v15 adds it before `enter_shot_window` |
| legacy `!segment_mode` pass-caught | **11795** | hooked; must remain exactly one |
| test-only `start_shot_setup` fixtures | **32484 / 32491** | test-only; no hook required; manifest-listed |

The v12 STOP docs cite `9484/11846`, which are the probe-tree lines (S7b-0b test-only offsets),
not the `a12daec` clean-base lines. v15 records both for provenance but uses the `a12daec`
lines.

v15 **rewrites the probe fresh**; it does not patch or reuse the invalidated v12/v13 probe. The
v12 invalidated probe archive is `notes/probes/s7b0-v12/harness/` (README sha256 `91c80fc2…`);
the v13 probe draft is invalidated on review. Both are **record-only, not merged, not built,
not rerun**; the archive README says so. The v15 hook:

- after `start_shot_setup(st,target,already_in_range)` at the segment site and before
  `enter_shot_window`, call
  `s7b0b_probe::on_drive_start(st,t,target,already_in_range,"pass_caught")` under the same
  `#[cfg(all(test))] if active()` guard; no RNG; exactly once.
- source guard scans **every `start_shot_setup(` call site** in `engine/src/lib.rs` and asserts
  each production ShotSetup creation has exactly one adjacent hook; it must not hardcode
  `9451/9484/11795` line numbers. Deleting the pass-caught hook, duplicating it, or hooking a
  test-only fixture is red.
- class guard: constructed segment-mode pass-caught drive records `origin=pass_caught`; natural
  calibration `pass_caught=0` ⇒ STOP.

### 5.2 R1 decomposition and mechanism-consistent nominal/reference

`fill_decision_end` must record:

```
kin_dy = planned_end_y - start_y
sep_push_y = raw_actual_end_y - planned_end_y
r1_total = raw_actual_end_y - start_y
sep_push_y_pre_exemption = post_projection_y - planned_end_y
swept_carrier_delta_y = applied_delta.y
```

`planned_end_y` must come from `shot_setup_carrier_only_nominal_end` with the **A2 align and
y_entry flags**; the current call uses default flags (no align, current-y target). S3 is
deleted, so no S3 flag exists or is passed. Missing or non-finite `planned_end_y` ⇒ null ⇒
STOP. `reference_drive` currently uses current y and no align; v15 passes `y_entry` and the A2
align flag, returns `ref_end_y`, and uses the same A3 law for `no_sep_end` and gate 4. A
candidate/reference law mismatch ⇒ STOP. `end_shot_y` is
computed from `y_entry`, not the first decision start y.

### 5.3 Analyzer, S1 evidence, clip/remainder, strata

- **ON floor, no loophole:** require ≥1 **real applied 0.12 share** on a natural carrier pair
  per calibration window. A 0-with-absorption result is recorded separately as
  `carrier_share_0_absorbed` and **does not satisfy** the 0.12 floor. If only 0-with-absorption
  occurs, the 0.12 floor fails ⇒ STOP (report the separate result).
- **Natural trigger:** ≥1 carrier-involving `prediction_pairs` with a nonzero requested
  correction; zero ⇒ vacuous ⇒ STOP even if the forced control passes.
- **Per-pair records:** `pair_id`, ids, `carrier_is_a/b`, `required_correction_m`,
  `pre_share_vec`, `carrier_share`, `teammate_share`, `carrier_delta`, `teammate_delta`,
  `carrier_y_requested_m`, `carrier_y_capped_m`, `carrier_y_net_m`,
  `carrier_y_residual_m`, `teammate_y_remainder_sign`, `prediction_clipped`, `clip_remainder_projected_m`,
  `clip_remainder_residual_m`, `clip_remainder_sign`, `cap_clipped`, `budget_clipped`,
  `pair_infeasible`, `wall_a/b`, `frozen_a/b`, `pair_pre_m`, `pair_post_m`, `pre_min_m`,
  `post_min_m`, `swept_min_m`, `triggered`. The aggregate `carrier_y_aggregate_m` is the
  **net applied** correction after Gauss-Seidel (§3.3), not a sum of per-pair requests. This
  prevents a later pair overwriting an earlier share (v12 residual).
- **Strata:** calibration 6801–6840 and 6880 separate; selection 6901–6940 and extension
  6941–6980 separate; terminal 7001–7200 separate. Do not pool a singleton into a percentile.
- **Summary:** report `sum_abs_r1`, `end_shot_y`, `max_abs_y` (0.5 s emitted-beat),
  `max_abs_y_substep` (diagnostic), `no_sep_end`, `max_kin_dy`, `max_sep_push_y` (total),
  `carrier_y_net_m`, `carrier_y_aggregate_m`, `align_active` (actual solver flag),
  `carrier_prediction_pairs`, `prediction_clipped`, `absorb_ok` separately; do not conflate
  `Σ|r1|`, `carrier_y_aggregate_m`, and total `sep_push_y`. `natural_contacts` counts
  pre-exemption nonzero `sep_push_y_pre`.
- **No 0.5:** `swept_fallback_0_5_observed` report-only, must be false; true ⇒ STOP. Legacy
  `swept_light` is dormant and is not a v15 protection toggle.

## 6. Windows, freshness, IDs, floors

### 6.1 Windows

| purpose | seeds | count | use |
|---|---|---|---|
| gate-margin pilot | **6881–6883** | 1–3 adaptive | A″/C″/B″ + ablations + forced controls |
| calibration main | **6801–6840** | 40 | A″/C″; separation-mechanism sign-off |
| calibration sentinel | **6880** | 1 | pass-caught/class-presence; separate stratum |
| selection | **6901–6940** | 40 | A″, C″, B″; hard gates |
| extension | **6941–6980** | 40 | only on per-window floor; rerun 6901–6980 |
| terminal | **7001–7200** | 200 | selected candidate only |
| official L1 | **401–600** | 200 | report-only; not selection/terminal/blind |
| v12 windows | **7201–7500** | — | invalidated/reserved; no v15 use |

6801–7200 is unclaimed per v12 §7.2 [P1]. v15 uses 6801–6840, 6880, 6881–6883, 6901–6940,
6941–6980, 7001–7200; 6841–6879 and 6981–7000 stay unused. The freshness scan is authority;
any hit in 6801–7200 is STOP/new windows.

### 6.2 Freshness scan (v15)

New scan window 6801–7200, ID regex `(?:68\d\d|69\d\d|70\d\d|71\d\d|7200)`, token boundaries,
tracked+untracked incl. `.scratch/notes/`, exclude `.git`, `target`, `node_modules`.

- **Whitelist / `DEFINITION_PATHS`:** v13/v14/v15 prereg/changelog/signoff/manifest; v13/v14
  draft pointer notes; `notes/s7b0b-stopped.md`;
  `notes/probes/s7b0-v12/CALIBRATION_STOP_ERRATA.md`;
  `notes/probes/s7b0-v12/harness/README.md`; **`notes/s7b-prereg-v12.md` (line 326 defines
  6801–7200 as unclaimed)**; **`notes/s7b-prereg-v12-signoff.md` and
  `notes/s7b-prereg-v12-changelog.md`**; `tasks.md` 6.34/6.35; the v15 freeze record.
  These define the windows/IDs and are `DEFINITION`, not `USE`.
- **Source-line-range negative controls** (must not classify as seed uses):
  `engine/src/lib.rs:6873-6955`, `:9451`, `:11795`, `:32484-32491`; **`.scratch/notes/
  c1-ballpath-pass-2026-10-29/review-round2.md:110`** (contains source ranges `:7142-7149`,
  `:7135-7141`), and other `.scratch/notes` source-range lines. A range immediately preceded
  by `:`/`/` in a source-path line is `SOURCE_RANGE`, not `USE`; a genuine `seed:`/`seeds`/
  `start`/`w` range is `USE`.
- **Freeze and hash:** `SCAN_SCRIPT_SHA256`, `DEFINITION_PATHS_SHA256`,
  `NEGATIVE_CONTROLS_SHA256`; positive controls found separately. `FRESHNESS_V15_SHA256`
  covers the scan output and control flags.
- **Independent scan:** a second implementation/operator (e.g., `git grep`/ripgrep with a
  different regex) must independently confirm 0 real seed uses in 6801–7200; both results and
  the sign-off are hashed. If either scan finds a use ⇒ STOP; no fallback to 401–600.

### 6.3 Floors

**Per-seed floors (v12 restored; STOP, not extension-fixable):** ≥1 drive; and either ≥1
movement decision or ≥1 immediate entry. Per v12 §14, "immediate entry" means **P5b**
(`entry && !exhausted && no movement decision`). Non-P5b immediate/already-in-range entries do
not satisfy the movement-or-immediate floor and are reported separately. A single seed failing
this ⇒ STOP.

**Pilot aggregate floors (1–3 seeds):** ≥1 pass_caught, ≥1 open_play, ≥1 natural contact
(pre-share ≠0), ≥1 real applied 0.12 share, ≥1 carrier-involving prediction pair, ≥1 forced
lateral-disturbance fixture, ≥1 movement or P5b per seed. Natural `align_active` may be 0: the
forced A2 control satisfies the align-active presence floor, and natural align_active is
report-only. Aggregate across the pilot seeds; a zero class other than natural align_active ⇒
STOP.

**Calibration/selection 40-seed floors (v12 per-window plus v15):** ≥20 P5a, ≥20 P5b, ≥20
transient, ≥20 steady, ≥20 reachable, ≥20 natural contacts, ≥2 cap drives, ≥2 first-decision
transient, ≥20 open_play, ≥20 pass_caught, ≥5 long_rem (start_rem>20 m; v12 10 % share is
report-only and remains an open decision V15-D4). **Calibration has no extension: any
calibration floor failure ⇒ STOP/new version.** Extension 6941–6980 is **selection only**; a
selection per-window failure may extend once, and after extension the floors are pooled:

**Extension pooled rule (selection only, written):** the extension stratum 6941–6980 must,
together with 6901–6940, satisfy the 40-seed floors multiplied by 2 (i.e., 80-seed floors: 40
P5a, 40 P5b, 40 transient, 40 steady, 40 reachable, 40 natural contacts, 4 cap, 4
first-transient, 40 open_play, 40 pass_caught, 10 long_rem). The two 40-seed strata are also
reported separately. No unstated scaling. Calibration never uses 6941–6980.

**0.12 floor (no loophole):** ≥1 **real** applied 0.12 share; a 0-with-absorption result is
reported separately and cannot satisfy the floor. If no real 0.12 occurs ⇒ STOP/vacuity.

**Rare classes:** natural zero-crossing and high-lateral reversal are **report-only when the
forced gate-1 fixture passes** (the fixture must assert vector `D_brake`, heading bit-replay,
run bound, last `u_post>=0`, and the high-lateral class). If the forced fixture fails ⇒ STOP.
The natural counts are reported per candidate and combined; they are not a hard absence floor.

**6880 sentinel:** per-seed floors only; class presence/P5a/P5b report; no percentile.

## 7. Staged order, stage gates, pilot STOP thresholds, outcome matrix

### 7.1 Design freeze and probe freeze are separate

| stage | content | artifact/hash | STOP |
|---|---|---|---|
| **design freeze** | v15.1 prereg/changelog + 2–3 new opinions + coordinator initial sign-off + scope sign-off + design-side seed/candidate matrices + freshness | `V13_FREEZE_COMMIT` (v15.1 doc line; name retained), `PREREG_V15_SHA256`, `CHANGELOG_V15_SHA256`, `OPINIONS_V15_SHA256`, `SIGNOFF_V15_SHA256`, `FRESHNESS_V15_SHA256`, `SCAN_SCRIPT_SHA256`, `DEFINITION_PATHS_SHA256`, `NEGATIVE_CONTROLS_SHA256` | missing/opinion/scope/freshness failure ⇒ STOP; no probe freeze/pilot |
| **implementation/probe freeze** | fresh v15 probe + analyzer/gates/self-test/manifest/seed lists/candidate implementation + identity | clean `V13_PROBE_COMMIT`, `PROBE_TREE_SHA256`, `MANIFEST_SHA256`, `ANALYZER_SHA256`, `GATES_SHA256`, `GATE_SELFTEST_SHA256`, `RUNTIME_BUDGET_SHA256`, `DEFAULT_BUILD_STREAM_SHA256`, `PATH_IDENTITY_SHA256` | identity/default stream/zero-RNG/source guard/hash fail ⇒ STOP; rollback `a12daec`/`5ee42ee` |
| **pilot** | 6881–6883, A″/C″/B″ + all ablations/controls | `PILOT_DECISION_SHA256` | A″ mechanism/G3/G8 fail ⇒ STOP after attribution; C″-only fail ⇒ C″ non-selectable; B″ not G3 fail ⇒ STOP |
| **calibration** | 6801–6840 + 6880, A″/C″ | `CALIBRATION_REPORT_SHA256`, `SEPARATION_MECHANISM_DECISION_SHA256` | floor/vacuity/instrumentation fail ⇒ STOP; no extension |
| **separation sign-off** | coordinator signs applied 0.12/aggregate/clip/positive control | signed decision + hash | not signed / real 0.12 absent / pair infeasible ⇒ STOP; no selection |
| **terminal baseline** | default behavior on 7001–7200; per-seed counts; fresh SE | `BASELINE_SHA256`, `SE_THRESHOLD_TABLE_SHA256` | baseline/SE/freshness fail ⇒ STOP |
| **threshold sign-off** | signs 3·SE table + §4.3(7) revision + sensitivity loss | signed table + hash | not signed / SE>1.25× proxy ⇒ STOP |
| **selection** | 6901–6940 (+6941–6980 only on floor); A″→C″; B″ | `RESULTS_COMMIT` selection | probe/gate/floor fail ⇒ STOP; no silent C″ |
| **terminal** | 7001–7200, selected only, same shared path; 11 metrics | final `RESULTS_COMMIT` | fail ⇒ STOP; no switch/waiver |
| **S7b-engine** | only after terminal pass; mechanism + re-anchor; two-commit rollback unit | production commits | any v5 stop-line/terminal fail ⇒ STOP; rollback `a777521`/`5ee42ee` |

`V13_FREEZE_COMMIT` and `V13_PROBE_COMMIT` retain the V13 prefix because the v13 review line
uses those names; v15.1 is the document version and no v13/v14/v15/v15.1 seed ran. **§9 is the
canonical hash list; the stage cells above are summaries.** Design freeze does
not include calibration/sign-off/baseline/thresholds. **Pilot seeds 6881–6883 are allowed only
after both the design freeze and the probe freeze. Selection/terminal candidate seeds are
forbidden before the pilot, calibration, separation sign-off, terminal baseline, and threshold
sign-off complete.** No probe-only rerun.

### 7.2 Pilot STOP thresholds and attribution

Pilot order and rule: run **all** of A″, C″, B″, A1, A2, the A3-alone 0.5/0.5 control, and
the forced lateral disturbance **regardless of early failures**; then evaluate. If A″ fails,
STOP after recording attribution; the ablations tell whether S1 or A3 is the cause. If only C″
fails, C″ becomes non-selectable and A″ proceeds (pre-declared, not run-level STOP). If B″ does
not fail G3 ⇒ STOP/investigate.

**Pilot STOP scope (explicit).** The STOP rows below apply **only to A″ and C″**. B″ is used
only for the G3 negative-control direction; B″ G8/S1/population failures are report-only and
must not STOP. A1, A2, and the A3-alone 0.5/0.5 control are ablations and report-only; A3-alone
has no S1 (S1 checks are N/A); A1's expected no-sep 0.254>0.25 is a report-only observation and
must not STOP; B″'s expected G3 fail must not be mis-STOP.

| check | pilot STOP threshold |
|---|---|
| end shot-y | any `|end_shot_y|>0.30 m` |
| no-sep end | any `|no_sep_end|>0.25 m` |
| per-decision kin (A″/C″) | any `|kin_dy_i|>K_i` (offset+heading/x-speed+A_BRAKE) |
| separation (A″/C″) | carrier aggregate `>0.10+eps`; total `|sep_push_y_i|>0.80`; joint fail |
| max_abs_y | any `>0.60 m` on 0.5 s emitted-beat endpoints; substep diagnostic only |
| joint G3/G8 | G3 p10<0.90 or p99>1.052; G8 any hard fail for A″/C″ |
| S1 (A″/C″) | real 0.12 absent; pair infeasible; unrecorded/wrong-sign remainder; `prediction_clipped` without recorded absorption; net aggregate >0.10 |
| populations (A″/C″) | pass_caught<1, open_play<1, natural contact<1, carrier prediction pair<1; natural align_active may be 0 if forced A2 passes |
| integrity | zero-RNG, shared-call/beat/entry-zeroing, `reported_y!=raw`, hash mismatch |
| runtime | projected terminal >6 h or pilot >108 s/candidate-seed |

Phase rule: **pilot = report-only for carried G1/G2/G4/G5; calibration = diagnostics (not
selection hard gates); selection = hard.** A pilot G1/G2/G4/G5 failure is recorded and
attributed but does not by itself STOP the pilot; it must be resolved before selection. The
pilot STOP scope is mechanism/G3/G8 for A″/C″ only, as stated above.

Adaptive seeds: start 6881. If every margin is ≥2× its STOP distance (e.g., `|end|<=0.15`,
p10≥0.95) and floors pass, one seed suffices; otherwise run 6882 and if needed 6883. No fourth
seed. The exact seeds and decision freeze in `PILOT_DECISION_SHA256` before calibration.

### 7.3 Candidate outcome matrix (pre-declared)

| A″ | C″ | B″ | outcome |
|---|---|---|---|
| pass | pass | G3 fail | **A″** (fixed order) |
| fail | any | any | **STOP** (run-level; A″ is primary) |
| pass | fail | G3 fail | **A″ only** (C″ non-selection is pre-declared, not run-level STOP) |
| pass | pass | not G3 fail | STOP/investigate (negative control broken) |
| fail | pass | G3 fail | STOP (A″ failure is run-level even if C″ would pass) |
| pass | fail | not G3 fail | STOP/investigate (B″ negative control broken; C″ non-selection does not rescue it) |

B″ must fail G3; never selectable. No post-selection switch.

## 8. Runtime, power, threshold formula

**Runtime and timebox formula.** v12 calibration 104.91 s off / 104.44 s ON for 20 seeds × 2
candidates = 2.62 s/candidate-seed [P1: test logs]. v15 candidate-seed-equivalent counts:
- pilot: 3 seeds × (A″+C″+B″+A1+A2+A3/0.5 control = 6 arms) = 18, plus ~6 forced-control
  equivalents = 24;
- calibration 41×2=82;
- selection 40×3=120;
- terminal 200.
`T_pilot = 18c + T_forced` (the ~6 forced equivalents are measured, not assumed);
`T_total = T_pilot + 82c + 120c + 200c + T_base ≈ 426c + T_base`; at c=2.62 s this is 1116 s +
986 s baseline ≈2102 s ≈35 min [P1: `logs/baseline_l1_401_600.log`]. Timeboxes:
`T_pilot_timebox = 18c + T_forced`, `T_total_timebox = T_pilot + T_cal + T_sel + T_term +
T_base`. A 3× mechanism cost still projects <2 h probe + <1 h terminal. Pilot measures actual
cost and freezes the formula/timebox; terminal >6 h projected or any stage over its timebox ⇒
STOP/coordinator; no truncation.

**Power and interpretation.** Terminal 200 seeds, selected only. Fresh baseline on 7001–7200;
3·SE table via 2000 bootstrap replicates, two independent 200-seed samples, 11 metrics,
`sum(num)/sum(den)`, fixed seed `20261214` [P1: v12 §11.2]. At a 3·SE threshold, power at the
threshold is ≈50 %; MDE80 ≈3.84·SE. **Passing the terminal gate means “failure to reject” the
null at the signed 3·SE threshold; it is not a powered non-inferiority result.** The
sensitivity loss is explicit and signed. No 600-seed fallback, no 0.02 run.

**Threshold formula and proxy minimum.** `threshold_i=max(0.020, ceil_to_0.001(3*SE_i))`.
The proxy thresholds are `0.020…0.107`; the **minimum is 0.020 (arc goal), not 0.024 (box
goal)**. The 0.020 floor is a threshold floor, not a 0.02 effect gate. Fresh SE >1.25× proxy or
<10 non-zero denominator seeds for a metric ⇒ STOP; no recomputed table inside v15.

## 9. Evidence, commits, hashes

Per candidate × seed: `raw/<candidate>/seed-<seed>.json` and
`csv/<candidate>/seed-<seed>-{decisions,drives,pairs}.csv`; raw JSON authoritative; 17
significant digits or shortest round-trip; null for non-finite.

Per-decision: v12 fields plus `y_entry`, `target_y`, `nominal_end_y`, `kin_dy`, `offset_i`,
`theta_err_i`, `H_i`, `K_i`, `kin_pass`, `sep_push_y`, `sep_push_y_pre_exemption`,
`max_abs_y` (0.5 s)/`max_abs_y_substep`/`end_shot_y`/`no_sep_end` (drive-level),
`align_active` (actual solver flag), `align_threshold`, `carrier_share`, `teammate_share`,
`carrier_y_requested_m`, `carrier_y_capped_m`, `carrier_y_net_m`, `carrier_y_aggregate_m`,
`carrier_y_residual_m`, `teammate_y_remainder_sign`, `clip_remainder_projected_m`,
`clip_remainder_residual_m`, `clip_remainder_sign`, `pair_pre_m`, `pair_post_m`,
`cap_clipped`, `budget_clipped`, `pair_infeasible`, `swept_carrier_delta_y`, `r1_total`
diagnostic. Per-drive: `origin`, `y_entry`, `end_shot_y`, `no_sep_end`, `max_abs_y`,
`max_abs_y_substep`, `max_kin_dy`, `max_sep_push_y` (total), `carrier_y_aggregate_m`,
`natural_contacts`, `predictive_pairs`, `carrier_prediction_pairs`,
`carrier_share_0_12_count`, `carrier_share_0_absorbed_count`, `fallback_0_5_count` (0),
`endpoint_min`, `swept_min`, gate classes, reference entry index/dist/ticks/`ref_end_y`.
Per-pair: §5.3.

Hashes: `V13_FREEZE_COMMIT` (design freeze), clean `V13_PROBE_COMMIT` (probe freeze),
`PILOT_DECISION_SHA256`, `CALIBRATION_REPORT_SHA256`,
`SEPARATION_MECHANISM_DECISION_SHA256`, `BASELINE_SHA256`,
`SE_THRESHOLD_TABLE_SHA256`, `PREREG_V15_SHA256`, `CHANGELOG_V15_SHA256`,
`OPINIONS_V15_SHA256`, `SIGNOFF_V15_SHA256`, `FRESHNESS_V15_SHA256`,
`PATH_IDENTITY_SHA256`, `PROBE_TREE_SHA256` (detached), `MANIFEST_SHA256` (separate),
`RESULTS_TREE_SHA256`, `SCAN_SCRIPT_SHA256`, `DEFINITION_PATHS_SHA256`,
`NEGATIVE_CONTROLS_SHA256`, `ANALYZER_SHA256=GATES_SHA256`, `GATE_SELFTEST_SHA256`,
`SEEDS_SHA256`, `CANDIDATES_SHA256`, `RUNTIME_BUDGET_SHA256`,
`DEFAULT_BUILD_STREAM_SHA256`. Tree
serialization sorted `relative_path \0 sha256(file) \n`; exclude `.git`, `target`,
`node_modules`; per-seed headers cite the probe commit/tree/manifest, not the results tree.
No `PRODUCTION_PREFIX_SHA256`/`INJECTION_SHA256`.

## 10. Stop-lines

1. Any post-seed change to mechanism/gate/population/threshold/window/candidate/analyzer/probe
   path/hash ⇒ new version + new IDs + full rerun. Carve-outs: design freeze, probe freeze,
   `PILOT_DECISION`, calibration, separation sign-off, baseline, 3·SE table, each hashed before
   the next candidate-facing stage.
2. No candidate passes all hard gates ⇒ STOP; no S7b-engine/viewer work.
3. No candidate switch after selection; no fallback; no waiver.
4. Any post-hoc mask/coordinate restore/velocity zeroing/heading teleport ⇒ STOP;
   `coordinate_restore_detected` or `reported_y != raw_actual_end_y` is STOP.
5. A gate not derivable from frozen physics, or ambiguous after opinions (G8 split, K_i
   offset/heading-term/A_BRAKE, S1 cap/remainder/aggregate, G3 band/align report-only) ⇒
   STOP; do not seed.
6. Zero-RNG violation, tree/manifest/analyzer/gate/hash mismatch, missing raw/CSV or
   `nominal_end_y`/`sep_push_y`/`sep_dx_internal`, or missing terminal evidence ⇒ STOP.
7. Local `proj>0`, `sep_inf>0`, `min<=-1e-9`, endpoint<2.2, 0.5 s `min_swept<2.14` ⇒ STOP; no
   0.1 s substitution.
8. B″ passes G3 or fails in the wrong direction ⇒ STOP/investigate.
9. 401–600 used for selection/terminal/tuning, or called blind ⇒ STOP.
10. v5/v12 masked, carrier-only, or aggregate-only data as v15 gate evidence ⇒ STOP.
11. Concurrent errata changes a used finding before freeze ⇒ update changelog/opinions; no
    freeze on stale artifacts.
12. Terminal metric outside signed threshold, L3/absolute fail, zero-test guard, <200 seeds,
    stale baseline, or 0.02 without sign-off ⇒ STOP; no switch/waiver.
13. Per-seed floor failure, or per-window floor absent after 6941–6980 pooled rule ⇒ STOP.
14. Default-suite red outside expected golden/pins, or production behavior change outside the
    S7b-0a refactor/S7b-0b probe scope ⇒ STOP.
15. S7b-0a identity failure, or v15 probe/mechanism/instrumentation failure ⇒ STOP; no silent
    C″ upgrade.
16. `PATH_IDENTITY` artifact/hash: the selection and terminal tests must call the same shared
    segment/candidate injection with the same target/precision/share/align arguments; only the
    seed window and candidate differ. `PATH_IDENTITY_SHA256` freezes the call sites, argument
    vector, and the path-identity test. A mismatch or missing hash ⇒ STOP.
17. Pass-caught hook missing/duplicated, source guard red/hardcoded line numbers, or natural
    `pass_caught=0` ⇒ STOP.
18. S1 real 0.12 absent, no natural trigger, 0.5 fallback observed, pair infeasible,
    wrong-sign/unrecorded clip/remainder, `prediction_clipped` without recorded absorption,
    net aggregate >0.10+eps, or positive control red ⇒ STOP.
19. C″ precision=false, end shot-y 0.30 substituted by cumulative R1, max_abs_y>0.60,
    `carrier_y_aggregate_m>0.10+eps`, total `sep_push_y>0.80`, joint bound fail, or G3
    thresholds changed from 0.90/1.052 ⇒ STOP.
20. Pilot A″ fails any §7.2 threshold, or a fourth pilot seed is run ⇒ STOP/new version.
21. Runtime >6 h terminal or > stage timebox ⇒ STOP/coordinator; no truncation.
22. S6 work started, S7a-only descope, sync/archive claim, or S6 save-caught field touched ⇒
    STOP.
23. Pilot seed before both design/probe freezes, or selection/terminal candidate seed before
    pilot, calibration, separation sign-off, baseline, and threshold sign-off ⇒ STOP.

## 11. Frozen from v12, invalidated, new

### 11.1 Frozen from v12 (carried, with v15 corrections)

`a777521` default behavior/rollback; `5ee42ee` S7b-0a shared segment Off default; 22 identity
tests; `ShotSetupMode Off|Probe`; `carrier_precision`/swept-light defaults; `--lib` probe;
`rng_state_of` zero-RNG; raw/CSV per seed; tree-hash/detached-manifest policy; G1 vector
`D_brake`, no `K_REV`, `D_turn=π*0.5/4=0.392699 m`, heading replay, last `u_post>=0`; G2
`sep_dx_internal`/`|·|<=0.80`/endpoint consistency; G3 thresholds (0.90/1.052) with v15 band;
G4 `backward_push_sum`/reference-entry deficit + distance; G5 P5a/P5b; G6/G7; local
invariants; G9 report-only; constants/`ENTRY_EPS`/`CAP_EPS`; candidate authority in the motion
layer; no (b) override; fixed A→C order; B non-selectable; terminal 200 seeds/11 metrics/fresh
baseline/3·SE/sensitivity/no 0.02/no 600/401–600 report-only/path-identity; no sync/archive,
S6 claim, new L1/ratchet/benchmark/golden v15/`MODEL_VERSION`, or `interpretation.js` change.
v15 corrections to carried items: K_i offset + heading/x-speed + A_BRAKE; G3 band 4.203125
with align-active report-only; max_abs_y hard at 0.5 s resolution; S1 only; A4/S3/S2 deleted.

### 11.2 Invalidated for v15

§0.2, plus v13 A4/S3/S2, v13 K_i, v13 G3 band, v13 hook line numbers, v13 max_abs_y
pilot-only, v13 staging, v13 floors/loopholes, v13 threshold minimum wording. v12 cumulative
`Σ|R1|`/end drift hard gate, v12 decomposition, v12 `PROTECTION=on`, 0.5 fallback, v12
`long_rem_share` 10 % hard floor (report-only; V15-D4), v12 G3 band 2.25/3.0 hard population
(known-red), v12 IDs/precision=false C′. Also invalidated: v14 S1 remainder generic-x/sign
implicit, m/decision↔velocity ambiguity, per-iteration aggregate, shared `sep_push_y` field
for three gates, unqualified 94 % additive/causal wording, A3-alone as separate mechanism,
hard G3 align-active exclusion, K_i without heading/x-speed term, 0.164 A2 fixture without
`|kin|<=K_i`, pilot STOP applied to B″/ablations, design-freeze DoD including probe artifacts,
incomplete freshness whitelist/negative controls, undefined `PATH_IDENTITY`, "6.29 blocked by
S6+6.29", and the ~402 timebox. The v12 STOP does not prove mechanism infeasibility.

### 11.3 New in v15 (to be frozen)

A1/A2/A3 + S1 + C1; A″/C″/B″; G8 split with K_i offset+heading/x-speed+A_BRAKE, separate
`carrier_y_aggregate_m`/total `sep_push_y`/joint fields, 0.80 instrument guard, max_abs_y 0.60
hard at 0.5 s; G3 4.203125 with align-active report-only and C″ re-measure; fresh v15 probe +
source guard; S1 cap/remainder signs/aggregate; pass-caught hook 9451/11795/32484/32491;
decomposition/reference flags; freshness whitelist incl. v12 line 326 and `.scratch/notes`
source-range controls; design/probe freeze separation; pilot attribution/scope; outcome matrix;
per-seed floors/0.12 real floor/extension selection-only pooled ×2; base/evidence table;
threshold min 0.020; S6 scope exclusion; `PATH_IDENTITY_SHA256`; timebox formula; all v15
hashes.

## 12. Known STOP risks (no waiver)

1. Pass-caught hook fix may still miss the absolute floor; STOP/new version.
2. A1 y-lock alone worsens cumulative drift; A3 align is dominant; if the engine does not
   reproduce the align direction, STOP/redesign.
3. G3 band 4.203125 may be challenged as population gaming; it is derived from 4 full
   substeps + stopping distance and keeps 0.90/1.052; if rejected, STOP/re-derive. The
   no-exclusion C′ proxy 0.9737 is the gate of record; align-active exclusion is report-only;
   C″ precision=true must be re-measured, not borrowed from the C′ proxy.
4. G1 last-`u_post` 1/7, G4 distance 15/9, C″ G2 3 may persist; any fresh fail is STOP.
5. S1 may be vacuous (no real 0.12); the real-0.12 floor and forced control catch it.
6. S1 teammate clip/remainder sign/direction or the net-applied aggregate cap may make a pair
   infeasible; endpoint/swept fail or wrong-sign remainder ⇒ STOP/redesign; do not hide
   residual. K_i's heading/x-speed term may still be too tight on a large heading error; any
   `|kin|>K_i` is STOP, not a waiver.
7. C″ precision=true may still fail end shot-y 0.30 on the 8 m waypoint; if C″ fails, A″ only;
   if A″ also fails, STOP.
8. Terminal SE >1.25× proxy, freshness hit, or runtime >6 h ⇒ STOP.
9. No threshold relaxation; changing 0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE, or
   substituting cumulative R1, is STOP.

## 13. Number provenance

| number / fact | label | source / derivation |
|---|---|---|
| `a12daec`/`5ee42ee`/`a777521`/`fcd1e88`/`8dc5057`; engine diff 0 | [P1] | `git rev-parse`, `git diff 5ee42ee a12daec -- engine/` |
| v12 pre-errata `4134826a…`; annotated `84c00380…`; sign-off `11ce6a…` | [P1] | `notes/s7b0b-stopped.md`, `CALIBRATION_STOP_ERRATA.md` |
| v12 STOP record/errata/harness README hashes `849dec13…`/`21c8b181…`/`91c80fc2…` | [P1] | sha256 at `a12daec` |
| v12 calibration readings (R1, contacts, swept, floors, G1/G3/G4/G8, 0 shares) | [P1] | `results/calibration_off|on/analysis.json`, reports/raw at `b4ba9d5` |
| 12 % control `r1_on=-0.047915…`, `r1_off=-0.199646…`, pre_y `-0.389223…`, min_swept 2.14; 0.5 control `r1=1.820782…`, min_swept `1.311259…` | [P1] | `results/calibration_on/POSITIVE_CONTROL.log` |
| runtime 104.91 s off / 104.44 s ON; 2.62 s/candidate-seed | [P1] | test logs |
| A′ Σ\|r1\| 9.585, Σ\|kin\| 4.562, Σ\|sep\| 5.562; C′ 17.017/10.395/8.968; C′ 4.732=3.396+1.335 (direct sep 28.2 %); no-sep counterfactual 0.295 vs 4.732 (4.437/93.8 % absent) | [P1 recomputable] decomposition; [P2] no-sep counterfactual | raw JSON + §4.1; `/tmp/s7b0b_analysis/decompose.py`, `nosep_end.py`; the 93.8 % is counterfactual, not additive |
| A/S counterfactual table | [P2] 本仓内不可自证 | `/tmp/s7b0b_analysis/counterfactual.py`, `variants.py` |
| G3 band 4.203125; no-exclusion A′ n=147 p10=1.000; no-exclusion C′ n=210 p10=0.9737 (gate of record proxy); align-excluded C′ 208/0.9762 is report-only/withdrawn | [P1 recomputable] proxy | raw `planned_dx`/`rem` + §4.4 formula; C″ law re-measure required |
| G3 v12 band p10 0.834952/0.836005 | [P1] | `results/calibration_off/analysis.json` |
| constants `A_MAX=8.0`, `A_BRAKE=6.4`, `A_LAT=6.5`, `SIM_DT=0.1`, `DECISION_DT=0.5`, 5.0, 2.5, 8.0, 2.2, 2.14, 0.12 | [P1] | `engine/src/lib.rs`, `engine/src/motion.rs` |
| `D_turn=0.392699`, `p99=1.052`, `1.953125`, `2*A_MAX*SIM_DT²*5=0.80`; `K_i` formula with `H_i`; `2.2²/(2*6.4)=0.378125`, `2.2²/(2*6.5)=0.372308` (offset 0.1 ⇒ 0.478125/0.472308); A2 heading 0.5@3 `K_i=0.16161`; H fixture u0=5/θ=0.5 `K=0.35`; forced 0.65/0.75 `K=0.10/0.10`; joint K=0.10, pass 0.110+0.080=0.190, fail 0.150+0.090=0.240; `sqrt(2*0.10*A_BRAKE)=1.1314`, `sqrt(2*0.10*A_LAT)=1.1402` | [P3] | arithmetic from [P1] constants; §2/§4 |
| `0.30=0.25+0.05`; `0.10` carrier cap; `0.15 rad`; `4 full substeps`; `max_abs_y 0.60` at 0.5 s; timebox `426c+T_base` | [P3] | v15.1 settings/derivation; §8 |
| v12 3·SE table `0.020…0.107`; min 0.020 (arc goal), not 0.024; family-wise 0.924/0.024; MDE80 3.84·SE; ~325 seeds | [P1 recomputable] | v12 §11.2, 2000-bootstrap on 401–600 counts, seed `20261214` |
| baseline 401–600 runtime 986.08 s | [P1] | `logs/baseline_l1_401_600.log` |
| 6801–7200 unclaimed; 7201–7500 v12 windows | [P1] | v12 §7.2; v12 prereg line 326 |
| v15 raw/gate/hash/pilot/calibration/selection/terminal values | [P4] | filled after freeze/measurement |

## 14. DoD, freeze durability, opinions, scope

### 14.1 Design-freeze DoD (design artifacts only)

1. 2–3 new zero-context opinions return ACCEPT/REJECT; V15-D1…D5 confirmed/revised; the
   v15.1 K_i/forced/joint and carrier-residual items confirmed; no unresolved gate formula.
   v13/v14/v15 opinions are historical, not a substitute.
2. v15.1 prereg/changelog committed; hashes recorded. **Do not modify the v12 prereg bytes**:
   the v15.1 pointer goes into `notes/s7b0b-stopped.md` and `tasks.md`; the v12 annotated hash
   `84c00380…` is preserved. A v13 header pointer may be updated; no gate text rewritten.
3. Tasks: 6.34 stays history; add 6.35 (v15.1 path: design freeze → probe freeze → pilot
   6881–6883 → calibration 6801–6840+6880 → separation sign-off → baseline 7001–7200 →
   thresholds → selection 6901–6940 → terminal 7001–7200 → S7b-engine), unchecked until
   verified.
4. Freshness scan + whitelist + negative controls + independent scan hashed; signed.
5. **Design-side** seed/candidate matrices (windows, A″/C″/B″ IDs, A/S flags, pilot
   thresholds), scope sign-off, and the v12 STOP provenance committed. Analyzer/gates/
   self-test/manifest/`V13_PROBE_COMMIT` clean are **not** part of design freeze.
6. No v15 seed has run; design freeze excludes probe freeze/calibration/sign-off/baseline/
   thresholds.

### 14.2 Probe-freeze DoD and stage gates

**Probe-freeze DoD (after design freeze, before any pilot seed).**
1. Clean `V13_PROBE_COMMIT`; `PROBE_TREE_SHA256`; `MANIFEST_SHA256`; analyzer/gates/
   self-test/manifest/seed lists/candidate implementation hashes: `ANALYZER_SHA256`,
   `GATES_SHA256`, `GATE_SELFTEST_SHA256`, `SEEDS_SHA256`, `CANDIDATES_SHA256`,
   `RUNTIME_BUDGET_SHA256`, `DEFAULT_BUILD_STREAM_SHA256`, `PATH_IDENTITY_SHA256`.
2. S7b-0a identity/default stream re-verified on `a12daec`/`5ee42ee`; zero-RNG; pass-caught
   source guard; `PATH_IDENTITY` test/hash.
3. No pilot seed before this probe freeze.

Design freeze (`V13_FREEZE_COMMIT`) → probe freeze (clean `V13_PROBE_COMMIT`, analyzer/gates/
self-test) → pilot (`PILOT_DECISION_SHA256`) → calibration (`CALIBRATION_REPORT_SHA256`) →
separation sign-off → terminal baseline (`BASELINE_SHA256`) → threshold sign-off
(`SE_THRESHOLD_TABLE_SHA256`) → selection → terminal. `V13_FREEZE_COMMIT` and
`V13_PROBE_COMMIT` retain the V13 prefix for the v13 review line; v15.1 is the document
version. **Pilot seeds 6881–6883 are allowed only after both freezes; selection/terminal
candidate seeds are forbidden before the pilot, calibration, separation sign-off, terminal
baseline, and threshold sign-off complete.** Any other change after a pilot/calibration/
selection seed is a new version/IDs/full rerun. This file is a draft;
it is not frozen.

### 14.3 Owner scope sign-off and open decisions

**Owner scope sign-off (required before design freeze):** no S7a-only descope; S6 save-caught
excluded (`save_x/save_y/save_t/P_end/epoch/first-anchor`); S7b-engine only, no viewer;
**S8a saved blocked by S6; S8b/S9b blocked by S6+6.29; 6.29 blocked by S6**; no sync/archive;
no S6 claim.

No mechanism redesign remains; V14-D1/D2 are resolved by the v15 text and the three lenses
need only confirm their residual formula/process items.

Open decisions:
- **V15-D1 (S1 final formula):** S1 only; canonical m/decision cap converted via `delta_y*dt`;
  capped carrier-y remainder to teammate with opposite sign; teammate clip remainder along
  carrier separation direction `u_c`; net-applied aggregate after Gauss-Seidel; pair
  infeasible ⇒ STOP.
- **V15-D2 (gate 8/K_i):** K_i offset+heading/x-speed+A_BRAKE; A_BRAKE 0.478125 vs A_LAT
  0.472308 narrow-window fixture; A2 heading 0.5@3 `K_i=0.16161`; carrier_y_aggregate 0.10 /
  total sep 0.80 / joint field separation; max_abs_y 0.60 at 0.5 s.
- **V15-D3 (G3):** band 4.203125; no-exclusion C′ proxy 210/0.9737 is gate of record;
  align-active actual solver flag report-only; C″ precision=true re-measure; 0.90/1.052
  unchanged; v12 known-red.
- **V15-D4 (floors):** v12 per-seed restored; immediate=P5b; calibration no extension;
  extension selection-only pooled ×2; real 0.12 floor; long-rem absolute ≥5 vs 10 % share;
  rare-class report-only with forced gate-1 fixture.
- **V15-D5 (process/evidence/power):** design vs probe freeze DoD split; fresh v15 probe;
  freshness whitelist incl. v12 line 326 and `.scratch/notes` source ranges; independent scan;
  `PATH_IDENTITY_SHA256`; timebox formula; threshold min 0.020/pass=failure to reject/no 600;
  S6/6.29 split.

## 15. Final note

v15.1 is a **draft**: it has not run a pilot/calibration/selection/terminal seed and does not
claim the mechanism will pass. It fixes the v15 K_i forced/joint arithmetic and the
residual/housekeeping items while preserving the v15 mechanism/gate structure: one carrier-y
authority, net-applied aggregate, clip/remainder sign/direction, offset+heading/x-speed+
A_BRAKE K_i, A3-alone/forced-disturbance attribution, hard max_abs_y at 0.5 s, G3 4.203125
with align report-only, fresh probe/source guard, design/probe freezes, per-seed floors, and
threshold minimum 0.020. v15.1 remains DRAFT until the gate and mechanism lenses confirm
K_i/forced/joint and carrier residual. If any hard gate or stop-line fires, the run STOPs;
the v12 STOP and v13/v14/v15 reviews cannot be waived into a pass.
