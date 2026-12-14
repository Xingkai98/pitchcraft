# S7b v15.1 pilot decision — STOP (seeds 6881–6883, primary A″)

- Date: 2026-12-14 (storage UTC).
- Stage: frozen v15.1 **pilot** (prereg §7.1/§7.2/§7.3; seeds 6881–6883 only).
- Decision: **STOP (run-level)**. Primary candidate **A″** fails multiple pilot STOP rows;
  per §7.3 `A″ fail ⇒ STOP` even if another arm would pass.
- This record is evidence-only. No mechanism/gate/threshold/window/candidate/probe change;
  no calibration/selection/extension/terminal seed; no push; main tree untouched.

## 1. Frozen inputs

| item | value |
|---|---|
| `FREEZE_COMMIT` (pilot worktree HEAD) | `c27f3c9c810b1c4ed9a2dd9d800b30c0dacbee88` (`c27f3c9`) |
| `PROBE_COMMIT` | `7c8c7ce72ccbc3a11bb8baf27c1be226c3b97acf` (`7c8c7ce`) |
| `PROBE_TREE_SHA256` | `391ac6ae174028e00f608755c1163ff17e966be652cca56f4852d32ac1e7a14b` (167 files) |
| `MANIFEST_SHA256` | `07cc89a5c8cfbb3f11c1bdafe5eedc59a7ea9dda694d71cd22b859c543306c38` |
| `FREEZE_JSON_SHA256` | `2635ca8f4670829126ee80ff35cfc1409f3f5c8565a19ed561658b9becf20673` |
| `ANALYZER_SHA256` = `GATES_SHA256` | `752e78ffe7a3e313fdd96010930f6c46ebc04de4b2fa2e2955bcc02ae0941a1f` |
| `SEEDS_SHA256` | `4689de7b71e58c59701efebc74cd4e26984043f5b785b02ac24e2677c261b531` |
| `CANDIDATES_SHA256` | `a6ae3a6c32ae8b0ebdde78a754a9f6ac40e077c7fcbbabfd418e1bfc771d133f` |
| `RUN_STAGE_SHA256` | `9903295d680d7056415681b501b43a9e8803baef091b3d4864c17e22cf60e99a` |

Candidate IDs are exactly the frozen IDs in `run/candidates.json`: `A_prime` (A″),
`C_prime` (C″), `B_prime` (B″), `A1`, `A2`, `A3_alone`. No IDs were invented.

## 2. Execution

- Worktree: `/root/code/pitchcraft-s7b-pilot`, branch `s7b-pilot/2026-12-14`, HEAD
  `c27f3c9`; `git status --porcelain` empty before the run.
- Runner: `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/run/run_stage.sh pilot`
  (default `S7B0C_CANDIDATE=A_prime`). The frozen `s7b0c_pilot_6881_6883` test internally
  loops all six arms over seeds 6881–6883 (5400 s matches) and sets the probe header env.
- **Runner exit status: 101.** `cargo test --release --lib s7b0c_pilot_6881_6883 --
  --ignored --nocapture` reported `0 passed; 1 failed; ... finished in 8.56 s`, panicking at
  `src/s7b0c_probe.rs:2330` with `A"/C" pair infeasible => STOP`. The runner correctly did not
  mask the failure; `build_raw.py`/`analyze_s7b0c.py` were therefore not invoked by the runner.
- Raw `S7B0C_RAW` lines for all three A″ seeds were emitted before the assertion. They were
  extracted offline with the frozen `build_raw.py` into `raw/` (this record) and scored with the
  frozen `analyze_s7b0c.py` (`ANALYSIS_STOP=49`, exit 1) into `analysis.json`. This offline
  analysis is partial-arm (A″ only) and is supplementary to the runner's own assertions.
- Seeds actually run: **6881, 6882, 6883**, candidate **A_prime (A″) only**.
- **Not run: C″, B″, A1, A2, A3-alone.** The frozen test panics inside the A″ per-seed assertion
  loop before it reaches the remaining arms; there is no frozen continuation path. No patch,
  no rerun with different seeds/gates/candidates. See §6 residual R1.

## 3. A″ pilot gate table (v15.1 §7.2 pilot STOP scope)

| check | reading | pilot threshold | result |
|---|---|---|---|
| G8.1 end shot-y | max \|end_shot_y\| = 0.090875 (seed 6883) | ≤0.30 m | PASS |
| G8.2 no-separation end | max \|no_sep_end\| = 0.084867 (seed 6883) | ≤0.25 m | PASS |
| G8.3 per-decision kin | **13 decisions fail** \|kin_dy\|≤K_i (3/7/3 per seed); worst excess +0.158017 (seed 6882 pass_caught dec 1: kin 0.324645 vs K 0.166627); max \|kin\| 0.451721 | any \|kin\|>K_i ⇒ STOP | **STOP** |
| G8.4 carrier aggregate | max carrier_y_aggregate_m = 0.055754 | ≤0.10+eps | PASS |
| G8.4 total sep guard | max \|sep_push_y\| = 0.216416 | ≤0.80 | PASS |
| G8.4 joint bound | **7 decisions fail** \|kin\|+\|sep\|≤K_i+0.10 (3/3/1 per seed) | any fail ⇒ STOP | **STOP** |
| G8.5 max_abs_y (0.5 s beats) | **3 completed drives >0.60**: 0.679343 (6881), 0.752993 (6882), 0.688427 (6883); Rust per-decision counter 2/3/3 | ≤0.60 m | **STOP** |
| G8.6 local invariants | endpoint min margin 0.400000; 0.5 s swept min 2.339958; proj 0; sep_inf 0; sep_dx_internal recorded 100%; min margin 0.399938 | ≥2.2/≥2.14/=0/>-1e-9 | PASS |
| G3 (frozen `pilot_scope`, per seed doc) | seed 6882 n=33 median 0.999960 **p10 0.161443** p99 0.999991 | p10≥0.90, p99≤1.052 | **STOP** |
| G3 (pooled `gate3`, report-only context) | n=112 median 0.999960 p10 0.999587 p99 1.000; align-excluded n=110 p10 0.999625 (2 excluded) | p10≥0.90, p99≤1.052 | PASS (not substituted) |
| S1 | **16 pair_infeasible** pairs (9/3/4 per seed), e.g. post-pair distances 1.546, 0.657, 0.406, 0.165 m and material unabsorbed residuals; 602 real 0.12 shares / 602 carrier pairs; 61 `prediction_clipped` all paired; 0.5 share 0; fallback 0 | pair infeasible ⇒ STOP | **STOP** |
| per-seed floors | drives 19/17/20; movement decisions 105/87/96; P5b 6/7/6 | ≥1 drive and ≥1 movement/P5b | PASS |
| pilot aggregate floors | pass_caught 15; open_play 41; natural contacts 141; real 0.12 602; carrier pairs 602 | each ≥1 | PASS |
| integrity | zero-RNG checks 396 / violations 0; call-site 0; orphan 0; boundary 0; missing_nominal false; reported_y≠raw false; cap_violation false | 0 | PASS |
| runtime | test finished 8.56 s for 3 A″ candidate-seeds = 2.85 s/candidate-seed | ≤108 s/candidate-seed | PASS |
| G1/G2/G4/G5 (report-only in pilot) | G1 PASS; G2 PASS (288 checked); G4 **FAIL** (10: exhausted/distance/index); G5 PASS | report-only, not a pilot STOP | report-only |

## 4. A″ per-seed readings

| seed | drives | mov | max_end | max_nosep | max_abs_y | max_kin | kin_fail | joint_fail | pair_infeasible | max_sep | max_agg | G3 n/p10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 6881 | 19 | 105 | 0.027175 | 0.058279 | 0.679343 | 0.451721 | 3 | 3 | 9 | 0.130839 | 0.047062 | 41 / 0.999903 |
| 6882 | 17 | 87 | 0.081091 | 0.077856 | 0.752993 | 0.331916 | 7 | 3 | 3 | 0.216416 | 0.053663 | 33 / 0.161443 |
| 6883 | 20 | 96 | 0.090875 | 0.084867 | 0.688427 | 0.240913 | 3 | 1 | 4 | 0.152177 | 0.055754 | 38 / 0.999822 |

All 13 G8.3 kin failures are on `decision_idx=1` (first movement decision) of the affected
drives; all values are from the raw JSON and the frozen analyzer output in this record.

## 5. C″, B″, A1, A2, A3-alone

**No evidence: not run.** The frozen pilot test aborts at the A″ assertion before these arms,
so no C″/B″/ablation gate readings exist. The B″ G3 negative-control direction is unmeasured.
This is recorded as residual R1; it does not change the run-level STOP because A″ is primary
(§7.3) and A″ already fails.

## 6. STOP reason and residuals

**STOP reason (exact):** the first frozen assertion fired is `A"/C" pair infeasible => STOP`
(seed 6881 A″). Independently, A″ violates the same pilot scope on G8.3 (13 decisions),
G8.4 joint (7 decisions), G8.5 (3 completed drives, max 0.752993 >0.60), S1
(16 pair_infeasible pairs) and the frozen per-seed G3 p10 (seed 6882 0.161443 <0.90).
Per v15.1 §7.2/§7.3 and stop-line 20, an A″ failure is a run-level STOP.

Residuals (recorded, not waived):

- **R1 — frozen-runner arm ordering.** §7.2 says run all arms regardless of early failures,
  but the frozen test panics inside the A″ loop and has no continuation. Honouring §7.2 would
  require a post-freeze probe/test change (new version + new IDs + full rerun), which is
  forbidden here. No patch, no rerun, no seed/gate change.
- **R2 — G3 per-seed vs pooled.** The frozen `pilot_scope` evaluates `gate3` per seed document
  and STOPs on seed 6882 p10=0.161443; the pooled `gate3` over all A″ decisions passes
  (n=112, p10=0.999587). Both readings are recorded; the STOP does not depend on G3 alone.
- **R3 — carried G4.** G4 is report-only in pilot per §7.2; it failed (10 entries) and would
  need resolution before selection. Moot given the run-level STOP.
- **R4 — pre-declared residual risk reproduced.** The freeze record's residual risk warned that
  a real predicted hard carrier-pair infeasibility (seen in self-test seeds 1/3) recurring in
  pilot is an A″/C″ mechanism STOP. It recurred on all three pilot seeds; it is not weakened or
  reclassified.

No calibration 6801–6840/6880, selection 6901–6940, extension 6941–6980, or terminal
7001–7200 seed ran. No push. `/root/code/pitchcraft` remains at `78c5a43` and untouched; the
pilot worktree is clean at `c27f3c9` with `PROBE_TREE_SHA256` unchanged.

## 7. Evidence files

- `run.log` — runner log (header, cargo output, all three `S7B0C_RAW` lines, panic, failure).
- `runner-exit.txt` — command/exit summary.
- `analysis.json` — frozen analyzer over the extracted A″ raw (partial-arm; not the runner's
  own analysis, which was skipped because cargo failed).
- `raw/A_prime/seed-{6881,6882,6883}.json` — authoritative raw (17 sig digits / shortest
  round-trip; header cites PROBE_COMMIT/PROBE_TREE/MANIFEST).
- `csv/A_prime/seed-{6881,6882,6883}-{decisions,drives,pairs}.csv` — derived tables.
- `HASHES.txt` — sha256 of every file above, of the frozen input hashes, and
  `PILOT_DECISION_SHA256` = sha256(`PILOT_DECISION.md`).
