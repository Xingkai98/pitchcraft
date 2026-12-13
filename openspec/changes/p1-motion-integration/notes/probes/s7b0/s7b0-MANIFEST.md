# S7b-0 manifest（frozen before first seed, 2026-12-14）

> Authority: `notes/s7b-prereg.md` v5（frozen base）§2/§2.3/§2.5/§2.6/§2.7 and
> `notes/s7b-prereg-changelog.md`. This manifest **freezes implementation residuals**; it does
> not change any prereg threshold, gate, seed set, window, or selection rule. A forced change
> means STOP-and-report, not a silent edit.
>
> Base: `S7A_FINAL_SHA = a7775211d65ee4d904fc9ca3d043b4ac1006aa70`（engine byte-identical to
> pinned prereg commit a8751f3）. Branch `s7b/2026-12-14`, worktree
> `/root/code/pitchcraft-s7b`. Probe-run tree is a scratch patched tree (§R4); the committed
> probe tree keeps `engine/src/lib.rs` byte-identical to a777521.
>
> Labels: [P1] in-repo pointer; [P2] not self-provable in this repo; [P3] frozen S7b-0
> engineering setting (this manifest); [P4] filled after measurement.

## R1 — Per-decision lateral-push aggregation and 0.10/0.30 ON/OFF mapping

Probe segment = one 0.5 s drive decision window (`DECISION_DT`), integrated as five 0.1 s
`SIM_DT` substeps. Carrier target is x-only, so the **nominal endpoint y** is the decision-start
carrier y. The primary operator is the **decision-end signed delta**:

- `predicted_pos` = carrier `pos_m` after `motion::integrate_substeps_masked_ex` (0.5 s, all
  non-sent-off active, carrier precision per candidate, `extra_iters=6`,
  `wall_tangent_fix=true`), **before** any calibration mask.
- `per_decision_lateral_signed = predicted_pos.y - nominal_y`（nominal_y = decision-start y）.
- Per-decision gate quantity = `|per_decision_lateral_signed|`.
- **Substep diagnostics (report-only, not the gate):** `substep_max_abs_y =
  max_t |predicted_y_t - nominal_y|` over the five 0.1 s substeps, and
  `substep_sum_abs_dy = Σ_t |predicted_y_t - predicted_y_{t-1}|` with
  `predicted_y_0 = nominal_y`.
- `cumulative_lateral = Σ_dec |per_decision_lateral_signed|` over the drive.
- `end_of_drive_drift = |predicted_pos.y at the entry decision (or last completed decision if
  the drive is incomplete) - drive-start y|`.
- **0.10/0.30 mapping (frozen):** Mask ON iff, on the calibration proxy run (§R2), any decision
  has `|per_decision_lateral_signed| > 0.10 m` **or** any drive has
  `max(cumulative_lateral, end_of_drive_drift) > 0.30 m`. Equality is inside the gate. ON ⇒ all
  candidates rerun with the mask; OFF ⇒ accept the loss, no later mask. In candidate phase the
  same thresholds are gate 8: any over-threshold decision/drive ⇒ STOP/reopen, not post-hoc mask.

Mask semantics (frozen): mask ON restores the carrier decision-end y and y-velocity to the
x-only nominal (`y := decision-start y`, `vy := 0`) after integration; this mirrors the legacy
`swept_light` carrier exemption [P1: `lib.rs` `commit_beat_positions_ex` comment]. OFF uses the
integrated position unchanged.

## R2 — Calibration proxy labeling

The calibration candidate is **`PROXY`**, explicitly a **fixed 2.5 m-step / precision=true
proxy, not literal legacy writes**:

- target = `planned_step_end_m = p + dir*min(rem, 2.5)`（clamp）; `precision[carrier]=true`;
  entry tolerance 0.25 m (A/B value, so the proxy drive can enter; this is not a gate change);
- no mask;
- full `plan_mover_targets` packing + carrier 0.5 s continuous integration with all-player
  separation/prediction (same `integrate_substeps_masked_ex` contract);
- it is **not** the legacy instantaneous 2.5 m position write: velocity evolves across
  decisions and separation acts through the integrator, not a single beat jump.

The proxy is measurement-only: it does not select a candidate and does not enter the terminal
gate.

## R3 — Baseline generation on a777521

- Scratch worktree at `a777521`, clean except a **test-only print patch** to
  `engine/tests/realism.rs` that adds `S7B0_SEED_COUNTS ...` lines (no assertion/RNG/simulation
  change). Patch: `notes/probes/s7b0/baseline/counts_print.patch`.
- Command: `cargo test --release --test realism l1_shot_result_distributions -- --ignored
  --nocapture`. It is **known-red**: expected nonzero exit; parse only the `S7B0_SEED_COUNTS`
  lines; do not treat assertion failure as probe failure and do not change its assertions.
- Stored per-seed fields (zero-denominator seeds included): `seed`, `n_box`,
  `n_box_goal/saved/off`, `n_arc_goal/saved/off`, `n_far_goal/saved/off`, `regular =
  n_box+n_arc+n_far`, `n_arc`, `n_far`, `n_goal_in_rect`, `goals = n_goal_home+n_goal_away`.
- Header file: `notes/probes/s7b0/baseline/s7a_401_600_counts.json` records base SHA, probe
  commit SHA, seed list 401–600, command, patch hash, UTC generation time, host/profile.
- Aggregation is **sum(num)/sum(den)**; never sum/equal 9-dp ratios.

## R4 — Deterministic A/C prototype injection

- Production `engine/src/lib.rs` in the committed probe tree must stay byte-identical to
  a777521. Candidate behavior is injected only by
  `notes/probes/s7b0/injection/s7b0_candidate.patch`, applied with `git apply` to the scratch
  probe worktree for runs, then reverted (`git checkout -- engine/src/lib.rs`).
- The patch adds `#[path]` modules from `notes/probes/s7b0/harness/` (`s7b0_inject` for all
  builds of the patched tree; `s7b0_probe` under `#[cfg(all(test))]`) and one env-gated branch
  at the start of `advance_shot_setup`'s drive phase. It consumes no RNG in the drive phase.
- Selection: `S7B0_CANDIDATE=A|C|B|PROXY`, `S7B0_MASK=on|off`. Unset = untouched baseline path.
  The engine prints `S7B0_ENGINE_ACTIVE candidate=... mask=...` once per process; the external
  harness requires this marker (anti-vacuity: a clean tree cannot produce it).
- Run-tree hash (`git diff` sha256) and probe commit SHA are recorded in the report/logs.
- No committed production mechanism/re-anchor change is made in S7b-0.

## Frozen candidates and fixtures

- `STEP=2.5 m`, `FAR_WAYPOINT_M=8.0 m`, `CARRIER_SPEED_MS=5.0`, `DECISION_DT=0.5`,
  `SIM_DT=0.1`, `extra_iters=6`, `wall_tangent_fix=true`, `MotionMode::Hold`（cap 5.0）.
- A: target x = `clamp(p.x + dir*(dist-target_dist),0,105)`, y=p.y; precision=true;
  `ENTRY_TOL=0.25`.
- C: target x = `clamp(p.x + dir*min(dist-target_dist,8.0),0,105)`, y=p.y; precision=false;
  `ENTRY_TOL=1.0`.
- B (negative control, non-selectable): target x = `clamp(p.x + dir*min(rem,2.5),0,105)`;
  precision=true; `ENTRY_TOL=0.25`.
- `rem = max(dist_to_goal_m - target_dist, 0)`; `dist_to_goal_m` is x-depth only.
- Entry is tested **before** movement: `dist <= target_dist + ENTRY_TOL + 1e-9 || ticks_left
  == 0`; entry decision index = 1-based count of these tests (immediate entry = 0).
- Fixture M: `v0=(4,0)`, 7 m from goal, target_dist=3 m ⇒ expected entry A/C=3, B=4.
  Fixture R: `v0=(0,0)` same geometry ⇒ A/B/C=4. Recomputed by
  `s7b0_probe::s7b0_fixture_entry_identity`; mismatch = probe failure before candidates.
- `R16(v0)` is frozen as the carrier-only x displacement after 16 decision windows (8.0 s) with
  a far target, actual start velocity, `MotionMode::Hold`, precision=false (boundary-clamped).

## Gates / selection / terminal gate (unchanged from prereg)

- Seeds: calibration + candidate = 401–420 (20); terminal paired gate = 401–600 (200).
- Gate 1: exclude each drive's first acceleration decision; other movement decisions require
  `actual_dx >= -0.05 m`, or heading error >30° recorded as turn-in-place (heading/displacement
  evidence); boundary clamp recorded separately. `actual_dx < -0.05` non-turn-in-place: last
  approach (`rem <= 2*ARRIVE_RADIUS_M + ENTRY_TOL`) report-only, others red; any
  `actual_dx < -0.25` red even on the last approach.
- Gate 2: `actual_dx_decision <= |planned_step_end_m.x - p.x| + 0.05`.
- Gate 3: `ss = actual_dx/(5.0*dt)`; population always excludes the first 0.5 s; cap-reaching
  drives exclude pre-cap decisions; never-cap drives use decisions after 0.5 s. ≥10 ss samples
  per candidate; median ∈ [0.95,1.00], p10 ≥ 0.90, p99 ≤ 1.02. **Percentile convention
  (frozen before seeds): linear interpolation on the sorted sample at position `(n-1)*p`;
  median = p50.**
- Gate 4: hard `reachable && exhausted==0` applied as: a drive with `start_rem <= R16(v0)`
  must not exhaust; only drives with `start_rem > R16(v0)` may exhaust (and are then excluded
  from gate 5). Report `rem ∈ [30,34]` share.
- Gate 5: non-exhaustion entries 100 % in
  `[target_dist - 2.5, target_dist + ENTRY_TOL + 0.05]`; exhaustion entries not applicable.
- Gate 6: fixture M/R identity above; two fixtures never mixed.
- Gate 7: distance predicate first; exhaustion only when distance predicate false.
- Gate 8: R1 lateral operator; over threshold in candidate phase ⇒ STOP/reopen.
- Gate 9: 20-seed shot distance/angle report-only vs S7a; not in selection or terminal gate.
- Selection: fixed A→C; hard mechanics gates first; then lower **p95 of
  `entry_dist - target_dist`** over non-exhaustion entries per candidate (20 seeds); exact tie
  (≤1e-9) ⇒ A priority. Raw `entry_dist` report-only. 20-seed paired metrics report-only.
  B must fail gate 3 measurably (`ss≈0.74`) and is never selectable.
- Terminal gate (selected candidate only): `engine/tests/realism.rs`
  `s7b0_401_600_paired_selection_gate`, `#[ignore]`, `-- --ignored --exact --nocapture`, external
  zero-test guard (`running 1 test` / `1 passed` or nonzero test count), plus the
  `S7B0_ENGINE_ACTIVE` marker guard. 11 metrics from per-seed counts, paired `|Δ|<=0.02`;
  known-red 7 paired-only; non-known-red 3 absolute+paired; L3 absolute `[0.80,0.91]` +
  paired; no waiver. Failure ⇒ STOP, no candidate switch.
- Anti-vacuity per seed: ≥1 drive sequence, ≥5 drive decisions, ≥10 % drives `rem>20 m`,
  ≥1 OpenPlay-started, ≥1 pass_caught-not-in-range, ≥1 immediate entry. If unmet in 401–420,
  extend deterministically to 401–440 and rerun; never shrink gates or cross windows.

## Implementation lock

- Any candidate parameter/gate change after any seed run requires a new candidate ID and a full
  rerun; this manifest freezes the parameters above at first-seed time.
- The probe commit contains only `engine/tests/realism.rs` (gate test) and
  `notes/probes/s7b0/**`; no production mechanism/re-anchor change, no push.
