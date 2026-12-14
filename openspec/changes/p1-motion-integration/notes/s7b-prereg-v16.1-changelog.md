# S7b prereg v16 → v16.1 changelog (freeze-readiness revision of the bounded M1 iteration; DRAFT)

> Status: **DRAFT v16.1 — NOT FROZEN.** Companion to `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1.md`.
> Prereg: 1504 lines, sha256
> `c66aa9f456b8b7f9fb7766f6b7ad19e0d24441ae746e08eeb90c5cbb07302ee6` [P1]; the pre-normalization
> `/tmp` bytes `e374cf02…7bb0` are preserved in errata r2 §7.
> No repo edit, no probe build, no cargo test, no seed run. v16.1 supersedes the v16 draft
> (`/tmp/s7b-prereg-v16.md`, sha256
> `a35730e68b8e37a037172b82856fbaa73dca4153d3aea11f553ec343f90679b2`, 900 lines) [P1].
> It is the single pre-declared M1 mechanism iteration after the v15.1 pilot STOP; it does not
> claim a pass.

## 1. Base and supersession

| item | value | label |
|---|---|---|
| v16.1 design/records base | `684bc769207dafa16a3aca562a7b96b4357e8ff5` (`684bc76`), tree `2b8623ec1240203f156244790b3c034919f0168d`; docs-only pilot-STOP errata commit | [P1] |
| pilot-STOP errata (authoritative for S1/G3) | `openspec/changes/p1-motion-integration/notes/s7b0c-pilot-stopped-errata.md`, sha256 `b02db4b898c7f8196a6f9a6ab8bc7a7ca8a5f8fe3fb331d3d10cbac59789a81f`, 219 lines | [P1] |
| v16 draft superseded | `/tmp/s7b-prereg-v16.md` sha256 `a35730e6…b2`, 900 lines; companion changelog sha256 `8fc907dbc721c1789bb82257c24ba111c1d3205c5ba0cfab4f88a18681d48cae` | [P1] |
| v16 records base (history) | `cd374fa` tree `bddf237…`; contains the v15.1 STOP record/results, probe-freeze docs, tasks 6.38, and the v15.1 probe code | [P1] |
| production behavior / rollback | `a777521` / `5ee42ee` (used consistently; `a12daec` is records/STOP provenance only) | [P1] |
| v15.1 design / probe / freeze | `d16b867` / `7c8c7ce` / `c27f3c9`; probe sign-off `78c5a43` | [P1] |
| v15.1 frozen bytes | prereg `a6f93662…` (1100 lines); changelog `29e265e3…`; signoff `f8a3545d…`; freeze errata `e2874dd8…` | [P1] |
| v15.1 pilot evidence | `PILOT_DECISION` `de3c525c…`; `analysis.json` `aeade4cf…`; results tree `362a421f…` (17 files) | [P1] |
| v12 bytes | annotated prereg `84c00380…`; signoff `11ce6a…`; pre-errata historical `4134826a…` | [P1] |

v16.1 supersedes the **v16 draft only** as the active S7b design contract (v16 had already
superseded v15.1; v15.1 remains the pilot-STOP evidence). The v15.1/v12 frozen bytes are not
rewritten. The v16 draft's “a v15.1 header pointer may point
forward” allowance is removed; the v16.1 pointer goes into `tasks.md` 6.39/6.40 and the new
v16.1 freeze record only. The v16.1 engine/probe rollback unit is `a777521`/`5ee42ee`
everywhere; the v16 draft's `a12daec`/`5ee42ee` rollback wording in §7.1 is superseded.

## 2. Why v16.1 exists (three v16 opinions: NOT FREEZE-READY)

Three independent freeze-readiness opinions (process, probe/pilot, mechanism/gates) returned
**NOT FREEZE-READY** on the v16 draft, with six must-fixes each [P2, external opinions]. Their
validated readings and corrections (v16 draft sha `a35730e6…`, repo `684bc76`) are:

- **Process:** provenance incomplete (errata uncited; forward-pointer allowance contradicts byte
  preservation; mixed rollback base); predicted fields used as actual and a tautological layer
  residual; fallback not pre-agreed (no owner artifact/default); 6.29 dependency and consumed
  windows incomplete; M1-cap behavior misclassified, A1/A2 mapping missing, adaptive G3 n<10
  contradiction; no operating-characteristics/power table.
- **Probe/pilot:** `t_close` clamped (future-predicted unreachable); actual pair distance reuses
  predicted fields; G3 calibration pool includes 6880 and entry/exhaustion is undefined; M1-cap is
  behavioral but not collected; forced control missing from completeness; layer residual
  tautological. Residual risks: stale reference-drive claim, freshness whitelist/regex gaps,
  PROBE_TREE/RESULTS_TREE roots, runner statuses, 1e-12-vs-`2.2-1e-9`, B16/G3 wording,
  calibration STOP column, G3 pooling mask.
- **Mechanism/gates:** `C_TURN=0` false while Phase C turns; `max_abs_y_no_sep<=0.30` below legal
  M1 kinematics; G8.4 joint uses total `sep_push_y`; S1 unresolved conjunction unsafe; M1-cap
  arm accounting, M1-damp anti-damping, M1-sweep narrow; hysteresis/chatter underived.

The mechanism opinion's replica (read-only, [P2]) found M1 promising: it passes all 13 pilot G8.3
failures and shows no false K failures across the 288 recorded pilot movement decisions, but the
v16 gates would false-STOP legal near-target/high-speed Phase C states. The fixes below are
gate/arm/probe fixes, not a new mechanism iteration.

## 3. The v16→v16.1 changes

### 3.1 Provenance, supersession, owner scope

| # | v16 item | v16.1 change |
|---|---|---|
| 1 | records base `cd374fa`; errata uncited; forward-pointer allowance; mixed rollback `a12daec`/`a777521`; only a terminal results-tree hash | base `684bc76`; cite pilot-STOP errata `b02db4b8…` for S1/G3; remove the forward-pointer allowance; rollback `a777521`/`5ee42ee` everywhere; per-stage `PILOT/CALIBRATION/SELECTION/TERMINAL_RESULTS_TREE_V16_SHA256` plus `RESULTS_TREE_V16_SHA256` |
| 2 | fallback only invoked after failure | pre-design-freeze owner artifact `notes/s7b-v16-owner-scope-fallback.md` + `OWNER_SCOPE_FALLBACK_V16_SHA256`; unsigned/default ⇒ S7b STOPPED; protocol-only acceptance criteria and `a777521`/`5ee42ee` rollback unit; tasks 6.39/6.40 |
| 3 | 6.29 blocked by S6 only; incomplete map | 6.29 blocked by S6 **and S7** (errata §2.4); cite tasks 6.31 v4 sub-bullet; v5 consumed 401–420/401–440; complete consumed/fresh map; owner-signed “proceed on S7b while S6 STOPPED” |
| 4 | no OC table; implied powered pass | OC table (pass probability at 0/1/2/3/3.84·SE; family-wise null 0.024); owner-delegated sensitivity acceptance at design freeze; never non-inferiority; 200 seeds/3·SE kept; no 600 fallback |

### 3.2 Mechanism and K_i (D1/D2)

| # | v16 item | v16.1 change |
|---|---|---|
| 5 | Phase C turns while `C_TURN=0` | Phase C `turn_allowed=false`; all heading changes only in Phase B at `speed<=V_EPS`; `turn_phase_speed_max<=V_EPS` is a gate; `C_TURN=0` is now enforced, not assumed |
| 6 | K_i lacks the aligned-travel term | `K_i=|offset|+|v0y|*v/(2*A_BRAKE)+C_TRACK+C_DISC+C_TURN`, `C_TRACK=v_cap*DECISION_DT*sin(ALIGN_THRESH)`, `v_cap=min(V_MAX,speed_cap,sqrt(2*A_BRAKE*max(rem,0)))`, `C_DISC=0.065`; additive, derived; fixtures include near-target rem=0.5, high-speed rem=2.0, v=9.5/v0y=1, v0x=5/v0y=0.1, zero-speed/high-theta; C_TRACK-omitted/Phase-C-turn mutations red |
| 7 | `ALIGN_HYST=0.02` underived/too small | `ALIGN_HYST=0` derived from the C_TRACK envelope (per-substep target-direction rotation near the target up to 0.505964 rad; 0.02 cannot prevent re-entry; any positive hysteresis would require `sin(ALIGN_THRESH+HYST)` and weaken K); chatter guard `align_transitions<=4`; pilot counters `time_to_align_s`, `align_only_decisions`, `drive_ticks_used`, `drive_decisions`, `entries_per_drive`, `align_cost_projection_s` |
| 8 | M1-damp anti-damping; M1-sweep narrow | damping target `y_entry+clamp(0.25*(y-y_entry),-0.10,+0.10)` (toward current y, not away); sweep grid `ALIGN_THRESH∈{0.10,0.15,0.20}` × `ALIGN_HYST∈{0,0.05,0.10}`; V_REVERSE branch dropped (no turn-while-moving; any such variant would need a nonzero C_TURN) |
| 9 | M1-cap classified as an analysis; six arms | M1-cap is the seventh collected pilot arm with `DRIVE_CARRIER_Y_CAP_M=0.30` and reroute; schema `drive_carrier_y_aggregate_m`, `drive_cap_clipped`, `drive_carrier_y_remaining_m`, `drive_cap_reroute_count`; not selectable/substitutable; seven arms A16/C16/B16/M1-s0/M1-C/M1-damp/M1-cap + forced |
| 10 | A1/A2 dropped from the all-arms mandate | explicit mapping: A″→A16, C″→C16, B″→B16, A3-alone→M1-s0, A1→`M1-A1-only` fixture, A2→`M1-A2-only` fixture + M1-C stage arm, forced→forced control; coordinator signs the mapping |

### 3.3 Gates (D3/D4)

| # | v16 item | v16.1 change |
|---|---|---|
| 11 | `max_abs_y_no_sep<=0.30` reference validity | 0.30 report-only diagnostic; quality gate `max_abs_y<=max_abs_y_no_sep+0.165`; hard instrumentation STOPs `max_abs_y<=0.60` and `max_abs_y_no_sep<=0.60`; forced ≥3-decision 0.10 m push non-accumulation test; 0.60 is explicitly instrumentation, not quality; beat-wise difference report-only |
| 12 | G8.4 joint uses total `sep_push_y` | joint `|kin|+|carrier_y_aggregate_m|<=K_i+0.10` (carrier layer); total `|sep_push_y|<=0.80` instrumentation; layers signed/report-only (`carrier_y_layer_m`, `teammate_y_layer_m`, `other_player_y_m`); `layer_residual_m`/`MATERIAL_LAYER_RESIDUAL_M=1e-6` dropped as tautological; carrier gate fed total is red |
| 13 | S1 `t_close` clamped; predicted fields as actual; unresolved conjunction | raw unclamped `t_raw`; `d_pred_closest` and `d_pred_in_horizon`; predicted hard only `0<=t_raw<=H_pair`; future-predicted report-only; `pair_d_actual_min_m` from integrated positions for `pair_actual_hard`; predicted fields separated; `pair_post_pred_m<2.2` authoritative for unresolved; residual materiality report-only; unique `pair_rows`/`pair_decision_rows`/`unique_pairs` |
| 14 | G3 calibration pool +6880; entry/exhaustion undefined; n<10 immediate STOP; median not a pilot gate | calibration pool 6801–6840 only; 6880 excluded (sentinel); exact 1-based predicate: entry needs no separate exclusion (first movement/non-movement), exhaustion excludes the last movement decision of an `exhausted` drive (`decision_idx==entry_decision_index-1`), not the whole drive; pilot raw n=112→107/p10=0.999551 [P1]; n<10 triggers 6842/6843, after 6843 inconclusive STOP/new design; median `[0.95,1.00]` is a pilot STOP/continuation condition; per-seed report-only + wide median<0.80 review |
| 15 | B16/G3 wording conflicts; calibration STOP column omits G3/G8 | B16 pooled G3 direction is a gate (must fail; its G8/S1/population report-only); calibration STOP includes pooled G3/G8 hard fail |
| 16 | 1e-12 projection vs `2.2-1e-9` counter | production counter unchanged (`d_now<2.2-1e-9`); `PROJECTION_EPS_M=1e-12` is an analyzer filter on recorded displacement (numeric, not trigger); counter change/filter-above-1e-12 mutations red |

### 3.4 Harness, freshness, results

| # | v16 item | v16.1 change |
|---|---|---|
| 17 | six-arm completeness; forced uncounted; synthetic failure location/env | seven arms + forced; `arms_collected==7`, `raw_files==7*seeds_run`, `forced_collected==1`; synthetic A16 failure injected at gate evaluation; env var cleared/refused during stage runs (`refused_env`); runner always writes `status.json` with `analysis_status∈{ok,no_raw,build_raw_failed,analyze_parse_failed,analyze_runtime_failed,cargo_failed,refused_env}` and `failure_preserved` |
| 18 | stale reference claim; per-beat reference missing | delete the “current y/no align” claim; `reference_drive` already uses `y_entry`/`cand.align()` at `684bc76` but records only `end_y`; v16.1 records `ref_beat_y` at 0.5 s beats with M1 flags; missing/wrong-flag reference STOP |
| 19 | freshness whitelist/regex gaps; roots unpinned | whitelist includes v16 probe source/run/seed/manifest files; regex `(?:68\d\d|69\d\d|7[0-5]\d\d)` covers 6801–7599; `PROBE_TREE` roots `engine/`+`notes/probes/s7b0-v16/`; `RESULTS_TREE` root `notes/probes/s7b0-v16-results/`; `FREEZE_JSON_V16_SHA256`; both-freeze scans |
| 20 | runtime formula for six arms | `T_pilot=21c+T_forced`, `T_total=423c+T_base`; at c=2.85 s: 2191.63 s ≈36.53 min; 3× cost ≈76.71 min (<2 h), terminal ≈28.5 min (<1 h) |

## 4. Mechanism/gate choices recorded

- **V16.1-D1 (M1):** speed-independent `v_des=0`; Phase A brakes straight; Phase B turns in place
  at `speed<=V_EPS`; **Phase C `turn_allowed=false`**; `ALIGN_THRESH=0.15`; `ALIGN_HYST=0`;
  `OMEGA_ALIGN=4.0`; accelerate only aligned; no write; chatter guard; M1-C records
  `C_TURN_recorded`. The `V_REVERSE`+nonzero-`C_TURN` alternative is rejected (it would weaken K
  by roughly `V_REVERSE*DECISION_DT` plus turn displacement, ≈0.25–0.37 m [P2]).
- **V16.1-D2 (K_i):** additive C_TRACK as above; `C_TURN=0` enforced by
  `turn_phase_speed_max<=V_EPS`; no H_i/0.10/A_MAX. Fixture K values: 0.916720331184,
  0.910903023492, 0.594845344204, 0.471603143684, 0.482540643684, 0.851720331184,
  0.481660631274, 0.993320840468, 1.180782831184, 0.477665642903, 0.065 [P3 arithmetic].
- **V16.1-D3 (G8.5):** relative gate + 0.165; 0.60 instrumentation STOPs on actual and reference;
  0.30 diagnostic; per-beat reference; non-accumulation forced push. The 0.30 reference validity
  is rejected (v0y=2.2 traverse 0.378125; pilot 6882 drive 2 decision 1 traverse 0.315770
  [P1 recomputable]).
- **V16.1-D4 (S1/layers/M1-cap):** actual/predicted/raw-`t*`/horizon/unresolved/unique; 1e-12
  analyzer filter; 1e-6 report-only; signed report-only layers; carrier-layer joint; M1-cap
  seventh arm with 0.30 report-only.
- **V16.1-D5 (G3/process/pilot/power):** pooled G3 per stage, 6880 excluded, exact
  entry/exhaustion, per-seed report + wide review, median/n gates, n<10 adaptive, seven-arm
  collection-first, test-the-test at gate evaluation, runner statuses, one-iteration cap,
  owner-signed protocol-only fallback, 200/3·SE with OC table, never non-inferiority.

## 5. What is carried unchanged

The production/rollback bases `a777521`/`5ee42ee`; 22 identity tests; `ShotSetupMode Off|Probe`;
carrier_precision/swept-light defaults; `--lib` probe; zero-RNG; raw/CSV per seed; tree-hash/
detached-manifest policy; G1 vector `D_brake`, no `K_REV`, `D_turn=0.392699`, heading bit-replay,
last `u_post>=0`; G2 `sep_dx_internal`/0.80/endpoint consistency; G3 thresholds 0.90/1.052 with
band 4.203125; G4; G5 P5a/P5b; G6/G7; G8.1/G8.2/G8.6; G9 report-only; constants; candidate
authority in the motion layer; no override/mask; fixed A16→C16 order; B16 non-selectable; terminal
200 seeds/11 metrics/fresh baseline/3·SE/sensitivity/no 0.02/no 600/401–600 report-only/path
identity; no sync/archive, S6 claim, new L1/ratchet/benchmark/golden v16.1/`MODEL_VERSION`, or
`interpretation.js` change. Physical thresholds `0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE` and
the L1 bands are not relaxed.

## 6. Invalidated from v16

The clamped `t_close`; `pair_pre_m`/`pair_post_m` as actual; `pair_actual_min` using predicted
fields; the tautological `layer_residual_m`/1e-6 materiality; the total-`sep_push_y` joint;
`C_TURN=0` while Phase C turns; the `max_abs_y_no_sep<=0.30` reference-validity STOP; the 0.02
hysteresis; M1-cap as an analysis over A16 raw; the anti-damping M1-damp target; the six-arm
count/all-arms mapping; the n<10 immediate inconclusive STOP and the non-gate median; the
`a12daec` rollback wording; the forward-pointer allowance; the missing owner artifact; the
predicted-only S1 STOP and predicted-fields-as-actual (carried forward from v15.1 as invalid);
the v16 prediction that all predicted rows are in-horizon. The v15.1 pilot STOP remains
authoritative provenance; the v15.1/v12 bytes are untouched.

## 7. Open decisions

**None.** V16.1-D1…V16.1-D5 are resolved in §14.3 of the prereg with the pre-declared choices
above. The design is freeze-ready subject only to the pre-declared design-freeze actions: three
fresh opinions, the owner scope/fallback signature (`OWNER_SCOPE_FALLBACK_V16_SHA256`), and the
freshness scans. Unsigned/default ⇒ S7b remains STOPPED. There is no post-pilot decision left
open: a post-seed change is a new version + new ids + full rerun; no v16.2.

## 8. Verification performed for this draft (read-only)

- Recomputed the base hashes at `684bc76`: v15.1 prereg `a6f93662…`, changelog `29e265e3…`,
  signoff `f8a3545d…`, freeze errata `e2874dd8…`; errata `b02db4b8…` (219 lines); v15.1
  freeze/signoff `decd49eb…`/`97e9dc41…`; pilot STOP `9d19d5a8…`; `PILOT_DECISION`
  `de3c525c…`; `analysis.json` `aeade4cf…`; `HASHES.txt` `5fa3369b…`; v12 annotated prereg
  `84c00380…`; v12 signoff `11ce6a…`.
- Recomputed the v15.1 pilot `RESULTS_TREE_SHA256=362a421f…` from 17 files with the sorted
  `relative_path\0sha256(file)\n` recipe.
- Confirmed `git diff 5ee42ee a12daec -- engine/` is empty; `git diff a12daec cd374fa -- engine/`
  adds probe-only `lib.rs`/`motion.rs`/`s7b0c_probe.rs`; `git diff cd374fa 684bc76 -- engine/`
  is empty; production `Off` identity preserved.
- Independently recomputed from the frozen pilot raw: 13 G8.3 failures all at `decision_idx=1`,
  7 low-speed/align-off, worst excess 0.158017, max |kin| 0.451721; 7 joint failures; 3 G8.5
  drives 0.679343/0.752993/0.688427; S1 16 rows = 14 decision rows = 13 unique, 14/12 predicted
  `post<2.2`, 2 clip-only, 602 pair records, 61 clipped all paired; G3 per-seed 41/33/38 and
  pooled n=112 p10=0.999587; last-movement exclusion n=107 p10=0.999551; 6882 drive 2 decision 1
  v0y=1.926785/v=2.0977/traverse 0.315770; 6882 drive 7 decision 1 sep -0.216416/agg 0.013113/
  net 0.001992/teammate -0.014609/other ≈-0.214920; pilot max start speed 5.087920.
- Recomputed the K fixtures and C_TRACK/C_DISC arithmetic from the frozen constants; verified
  the K table values and the 0.049361 hysteresis penalty; verified 423c runtime arithmetic
  (2191.63 s at 2.85 s/c) and the OC normal-approximation probabilities.
- Draft spot-check for 6841–6843/6880 (not the authoritative scan): no seed use found; the
  authoritative fresh scan at design/probe freeze is §6.2 of the prereg.
- No repo edit, no cargo test, no probe build, no seed run. Deliverables:
  `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1.md` (1504 lines, sha256
  `c66aa9f4…2ee6`), this changelog, and
  `openspec/changes/p1-motion-integration/notes/s7b-v16.1-response-matrix.md`. v16.1 is **not
  frozen**.
