# S7b preregistration v12 — C1a continuous ShotSetup, final consistency revision

> **ERRATA (2026-12-14, header-only freeze status; gate/process text unchanged).** The
> "DRAFT v12 — NOT FROZEN" line immediately below is stale. The coordinator sign-off
> `notes/s7b-prereg-v12-signoff.md` (sha256
> `11ce6aecc776c8e170c0a4806a8597490edea0ba951ddb571a9052d423ebc6bc`) freezes v12 at
> the **pre-errata** sha256
> `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d`; the sign-off, not
> this header, is the freeze authority. This annotation adds no gate text. The annotated
> file's sha256 and the S7b-0b STOP/v13 record are in `notes/s7b0b-stopped.md`.
>
> **Status: DRAFT v12 — NOT FROZEN; final consistency revision.** It supersedes v11.
> v11 process was **FREEZE-READY** and probe was **PROBE-READY**; v11 gate physics had one
> must-fix (gate-1 steady nominal-relative) plus two small items (fixture enforcement method,
> §15 pointer). v12 changes **only those three gate-physics/doc items**; process/probe structure
> is unchanged, so only the gate-physics lens re-reviews them. No repo change, no long test run,
> no v12 seed. Do not cite this file as frozen until the durability gate in §22 closes.
>
> Engine/probe branch base/rollback: **`a7775211d65ee4d904fc9ca3d043b4ac1006aa70`**.
> Records/prereg/opinions base: **`494eedc`**. v5 prereg: `notes/s7b-prereg.md` at `a8751f3`
> (sha256 `8f92467b…7493a2e5`); at `494eedc` its header is FROZEN (hash `8d720afc…b371c2a2`;
> gate text untouched). S7b-0 artifacts are read at **`494eedc`**, not `1be2c3f`:
> `s7b0-report.md` sha256 `c4197a1e…5b00769` (includes §0 ERRATA), `s7b0-MANIFEST.md`
> `39c4a7b9…be9dda`, `s7b0-analysis-addendum.md` `61d959a4…ba190a9`,
> `s7b0-stopped.md` `ce53951c…8a6aa8`. At `1be2c3f` the report hash is
> `f7c86237…41431f02` (pre-errata); **do not** cite `1be2c3f` for errata content. Engine base
> and artifact base are different by design: `a777521` = engine behavior, `494eedc` = records.
>
> v11 draft superseded: `/tmp/s7b-prereg-v11.md` sha256
> `da0b547d48c06c793a501986fad360c116a95f7fab1f2a938ccc1c037bf794a7`, 1173 lines;
> its changelog `1cb78200…da31506a`. The v11 gate-physics re-review is [P2] external; v12
> addresses its one must-fix and two small items below.
>
> Labels: **[P1]** in-repo pointer/recomputable; **[P2]** not self-provable in this repo;
> **[P3]** v12 engineering setting proposed for freeze; **[P4]** filled by v12 measurement.

## 1. What changed from v11 and why

The coordinator's v12 ruling is accepted. v11 process is FREEZE-READY and v11 probe is
PROBE-READY; v12 changes only the gate-1 steady rule, the zero-separation fixture's enforcement
method, and the §15 pointer. Process/probe structures are unchanged, so only the gate-physics
lens re-reviews these three items.

1. **Gate 1 steady rule (must-fix):** now nominal-relative
   `actual_dx_attack - sep_dx_internal >= -0.05`, matching the transient rule's
   nominal-relative basis and avoiding legitimate-separation false fails. v12 does **not** keep
   the raw stricter rule; if a future revision does, it must be declared an intentional stricter
   control and carry the self-test below.
2. **Zero-separation/target-shrink fixture (must-fix):** `prioritized_budget_delta` only shrinks
   when the separation correction `s` is nonzero, so a pure “zero separation + shrink” fixture is
   unsatisfiable. v12 mandates one of two enforceable methods:
   (a) a direct synthetic unit test of `prioritized_budget_delta` with nonzero `s` that shrinks
   the target response, plus a 5-substep segment fixture; or (b) constructed opposing pair
   pushes whose **net separation endpoint is zero** but per-pair `s` is nonzero and triggers the
   shrink. Assert `sep_dx_internal == actual_dx - planned_dx` and `abs(sep_dx_internal) <= EPS`;
   deleting the reallocation field is red.
3. **Pointer fix:** the doc reference is **§15 stop-line 6** (v11 has no such subsection);
   content is otherwise correct.
4. **Unchanged:** gate-2 two-sided budget, gate-4 backward-push tolerance, all process/probe
   structures, O1-D4 0.5-share wording.

## 2. Three-step plan and STOP/rollback per step

| stage | content | commit/output | STOP/rollback |
|---|---|---|---|
| **S7b-0a build/review** | behavior-preserving refactor: shared production segment function with `shot_setup_mode` Off/Probe, `carrier_precision`, `swept_light`, main/emit/anchor/ball/entry-zeroing contract; Off default; identity + enabled-path tests | independent commit on a new branch `s7b-v12/2026-12-14` from `a777521`; reviewed | any identity test fails => STOP; rollback to `a777521`; do not start S7b-0b |
| **initial freeze** | prereg/changelog/opinions + initial sign-off + freshness scan + S7b-0a identity/review evidence + clean `PROBE_TREE_SHA256` + manifest/seed lists/self-test + decision rules/seed lists | initial freeze commit/hash | any missing/identity/freshness failure => STOP; no calibration seed |
| **S7b-0b calibration** | `--lib` calibration 7201–7220 on A′/C′; protection decision; uses the **initial PROBE_COMMIT** (code/harness/analyzer/gates/seed-list) | initial `PROBE_COMMIT`; `PROTECTION_DECISION` | instrumentation/probe failure, class floor, hash mismatch => STOP; no silent C′; rollback to S7b-0a |
| **protection sign-off** | coordinator signs protection mode + calibration evidence; legacy swept-light implementation/positive control must be present/hashed before any selection seed. Only if the implementation is not in the initial commit is a **new carve-out PROBE_COMMIT created after calibration** (calibration re-run; pre-carve-out run provenance only) | signed decision + hash; optional new commit hash | not signed / implementation absent without carve-out => STOP; no selection |
| **terminal baseline** | a777521 per-seed counts on 7301–7500; SE/threshold table from fresh baseline | baseline + `SE_THRESHOLD_TABLE` | baseline/SE failure, freshness hit => STOP; no fallback |
| **threshold sign-off** | coordinator signs 3·SE table + S7-prereg §4.3(7) revision and sensitivity loss (0.099/0.100/0.107) | signed table + hash | not signed / fresh SE>1.25× proxy => STOP |
| **selection** | 7221–7260 (extension 7261–7300 only on per-window floor); A′/C′/B′; fixed order; both pass => A′ | `RESULTS_COMMIT` (selection) | probe/instrumentation/floor failure => STOP; no silent C′ |
| **terminal candidate** | 7301–7500, selected candidate only, same shared path; 11 metrics | final `RESULTS_COMMIT` | fail => STOP; no switch/waiver |
| **S7b-engine** | only after terminal pass; mechanism + re-anchor as v5 §0.2/§5 | two-commit rollback unit | any v5 stop-line/terminal failure => STOP; atomic rollback to `a777521` |

Initial freeze does **not** include protection sign-off, the fresh terminal baseline, or the
threshold sign-off; those are their own stage gates. S7b-0a is **not** the S7b-engine mechanism
implementation. It changes no default behavior and does not implement the candidate policy; it
only creates the shared call shape the probe and mechanism will use. **No candidate-selection
seed** runs before the initial freeze, S7b-0a identity, calibration, protection sign-off,
terminal baseline, and threshold sign-off.

## 3. Invariants

- Base/rollback `a7775211d65ee4d904fc9ca3d043b4ac1006aa70`; no old/dirty tree.
- **No unauthorized threshold/band/cap relaxation**; the signed 3·SE terminal table is the only
  authorized v12 revision. No S6 claim; no sync/archive; no new L1/ratchet/benchmark/golden
  v12/`MODEL_VERSION`; no `interpretation.js` change.
- No candidate switch, no waiver, no post-hoc mask, no coordinate restore, no heading teleport.
- Any change after the first candidate-facing seed (gate, population, threshold, seed window,
  candidate parameter, analyzer, probe path, hash) => new version + new IDs + full rerun,
  except the staged carve-outs in §15.1.
- S7b-0a default build must be behavior-identical to `a777521`; S7b-0b must be a probe, not a
  mechanism; S7b-engine must not start before the v12 selection+terminal pass.

## 4. S7b-0a — behavior-preserving refactor (must be first)

### 4.1 Shared production segment function and explicit mode

Introduce an explicit ShotSetup execution mode, e.g. `shot_setup_mode: Off | Probe`
(`continuous_shot_setup`), stored in `MatchState`/test config, **Off by default**:

- **Off:** the `a777521` legacy ShotSetup scheduler arm is used unchanged; the shared function
  is not behavior-active. This is the production reference for identity #2a.
- **Probe:** the shared continuous segment is the sole ShotSetup call site; it runs the
  candidate policy with `carrier_precision` and `swept_light`.
- The mode resolves the C′ `carrier_precision=false` ambiguity: precision=false alone cannot
  distinguish “Probe with C′” from “Off”; the mode is explicit and is recorded in every raw
  record. Identity #2b (Probe, C′ precision=false) must **differ** from Off in the expected
  candidate way; it is a positive-differentiation test, not an equality test.

Refactor the continuous-segment call into one shared function, e.g.
`integrate_continuous_segment_ex(st, events, s, dt, kind, suppress_beat, shot_setup_mode,
carrier_precision, swept_light)`:

- `carrier_precision: bool` default **false**; only the carrier slot consumes it. Existing
  callers pass false. It must be false for every non-ShotSetup kind and for mode Off.
- `swept_light: bool` default **false**; when false the solver is bit-identical to `a777521`;
  when true the legacy 12 %/0.5 carrier swept-share applies (§8.7).
- The refactor lifts the ShotSetup main/emit/anchor/ball/entry-zeroing contract into the shared
  segment shape, Off/Probe. No production behavior changes unless Probe is set.
- The scheduler ShotSetup arm becomes a single dispatch: mode Off calls the old arm; mode Probe
  calls the shared function **once** and returns. The old arm's `anchor_pending=false` and
  `emit_segment(..., None)` must not also run in Probe, and legacy `emit_shot_window_beat` must
  not fire. The shared function owns anchor consumption, `last_emit`, `motion_valid`, ball,
  main/movers, the single beat (`dt=Some(segment_dt)`), and entry zeroing. A call-site guard
  asserts one ShotSetup segment call and one beat per segment (no double emit).
- The refactor must not add RNG, alter decision order, alter target planning, or change the
  default event stream. The shared function is the **same call site** S7b-engine will promote;
  no parallel probe-only segment path.

### 4.2 Identity tests (all must pass before S7b-0b)

For every case, compare Off/shared path vs the `a777521` production path bit-for-bit:
`motion` arrays, `pos/pos_m`, `ball_pos/ball_m/ball_motion`, `targets/target_action/target_mode`,
`pending_beat` (main/ball/movers), `main` fields, `dt`, `anchor_pending`,
`open_play_main_anchor_pending`, `last_emit`, `motion_valid`, **all `IntegrationReport` fields
and accessors**, event JSON (non-beat and beat), and `rng_state_of` before/after.

Required fixtures/checks:

1. **Non-ShotSetup kinds** (OpenPlay/Highlight/Loose/DeadBall/RestartPrep): shared/Off vs
   production bit-identical on each kind, including a moving OpenPlay and a separation-active
   segment.
2. **ShotSetup production reference:** (a) mode Off shared vs legacy production bit-identical,
   including the scheduler ShotSetup arm, anchor consumption, `pending_beat`, `dt`, and
   `motion_valid`; (b) mode Probe with **C′ precision=false** is **not** identical to Off and
   shows the expected candidate path (positive differentiation).
3. **No-ShotSetup seed:** full event stream equal to `a777521` on a constructed seed with zero
   ShotSetup; default build.
4. **Default build event stream:** 8 S3C seeds + seed42/300 s + seed401 full stream equal to
   `a777521` (event JSON/stream hash; RNG sequence; counts).
5. **Forced close-pair fixture:** all-active same-team pair at <2.2 m, Off default; positions,
   separation counters, `IntegrationReport`, and min margin equal.
6. **All-active steady fixture:** all 22 active, steady target, Off; per-substep states/report
   equal.
7. **Ball restore fixture:** `(ball_pos, ball_m, ball_motion)` before/pre-write/restore exact;
   no leak into snapshot; Off equal.
8. **Entry-zeroing fixture:** non-terminal entry zeroes active velocities once; commit/tackle/
   foul entries do not; Off equal to `a777521`.
9. **P5b zero-movement fixture:** `ShotSetup` created already in range; no movement decision;
   entry decision 1; Off equal.
10. **Source/report identity:** `engine/src/motion.rs` default path unchanged or proven
    bit-identical; `engine/src/lib.rs` default-build source differs only by refactor hunks; no
    probe hook in the default build. If `IntegrationReport` gains cfg(test) accessors or
    instrumentation, the stripped source hash includes `motion.rs`; the exact marker-strip
    script and its hash are recorded.
11. **IntegrationReport accessor identity:** pre-projection predicted x/y, post-projection
    projected x/y, `min_swept_separation_m`, and `sep_dx` (axis/units/basis) equal the
    production/Off values when Off; no report field reorders existing behavior.
12. **Call-site guard:** exactly one shared ShotSetup call per segment, exactly one beat with
    `dt=Some(segment_dt)`, no legacy `emit_shot_window_beat`, no duplicate beat, no second
    `emit_segment` from the old arm.

If any identity fails: **STOP**, rollback S7b-0a, no S7b-0b. A green `cargo test` is necessary
but not sufficient.

### 4.3 Enabled positive-path fixture (Probe must be executable, not just Off-identical)

With `shot_setup_mode=Probe` and a constructed drive, assert:

- exactly one ShotSetup movement beat with `dt=Some(segment_dt)`;
- exactly one movement decision and one pending beat; the legacy drive/window body is a no-op
  under Probe (no double movement/pending beat);
- `main` from pre-state to post-separation carrier; drive speed 5.0, window speed 0.0;
- `movers` from the production segment; ball = post-separation carrier (`ball_post`);
- `anchor_pending` consumed, `last_emit` updated, `motion_valid=true`;
- no legacy `emit_shot_window_beat`, no duplicate beat;
- entry emits a static main (speed 0) and all-active zeroing exactly once;
- commit/tackle/foul entries do **not** zero velocities;
- mutations must be red: drop main, `dt=None`, double emit, anchor not consumed, stale ball,
  zero twice, legacy emit.

### 4.4 Review and commit

S7b-0a is an independent commit with its own review (code review + identity + enabled-path
evidence). It is not folded into S7b-0b or S7b-engine. The review must confirm: Off default, no
RNG, no default event-stream change, no candidate policy, one ShotSetup call site, and that the
shared function is the only production path the mechanism will promote.

## 5. S7b-0b — probe on the refactored tree

### 5.1 Test target

- Probe/terminal tests are **`--lib`**: `cfg(test)` and `rng_state_of` are available.
  Names: `s7b0b_calibration_7201_7220`, `s7b0b_selection_7221_7260`,
  `s7b_terminal_7301_7500_paired_gate`.
- Commands:
  `cargo test --release --lib s7b0b_calibration_7201_7220 -- --ignored --exact --nocapture`,
  likewise selection/terminal. The external guard checks `running 1 test`/`1 passed` (or a
  nonzero test count) and the marker `S7B0B_ENGINE_ACTIVE candidate=<id>`; zero tests/zero
  marker => harness failure, not a pass.
- Terminal gate uses test-only injection in the `--lib` build; no Cargo feature is used. Hash
  `Cargo.toml` anyway. If a feature is later chosen, `Cargo.toml` hash and feature set are
  frozen in the manifest.
- **Terminal and selection use the same shared segment/candidate injection path.** A
  path-identity test asserts the terminal test calls the same `shot_setup_mode=Probe` shared
  function with the same candidate/target/precision/swept_light arguments as selection; only
  the seed window and candidate ID differ. Terminal command/marker and the identity test are
  frozen in the manifest before selection.
- No probe in `engine/tests/realism.rs`; no `--test realism` probe. The terminal gate may remain
  a `--lib` test with the seed window as an argument; it must not run in the default suite.

### 5.2 Probe path (production, all players)

For each movement decision, the probe runs the S7b-0a shared production segment:

0. **Injection point (pinned):** the Probe branch is at the top of `advance_shot_setup` (or the
   equivalent test-only Probe dispatch). Under Probe, the legacy drive/window body is a
   **no-op**; there is no legacy `emit_shot_window_beat`, no second movement, and no second
   pending beat. The enabled fixture asserts exactly one movement decision and one pending beat,
   not merely the absence of the legacy beat.
1. Save `(ball_pos, ball_m, ball_motion)`.
2. Drive ball pre-write `planned_step_end_m = p + a_hat*min(rem,2.5)` (x-only, clamped); window
   pre-write = carrier current point [P1: v5 §3.4].
3. `plan_mover_targets(st, rng, t, &[carrier])` (zero RNG; carrier skipped by the planner).
4. Restore the ball tuple exactly; record `ball_restore_ok`.
5. Set `st.targets[carrier]=Some(Target{pos_m:candidate_target})`,
   `target_mode[carrier]=Hold` (cap 5.0); `carrier_precision` = candidate precision;
   `swept_light` = protection mode (§9); `shot_setup_mode=Probe`.
6. Call the shared segment function for 5×`SIM_DT=0.1` substeps with **all active players**,
   `extra_iters=6`, `wall_tangent_fix=true`, production segment-end state/mover commit. Not a
   carrier-only integration and not a legacy `beat_movers_main` commit. Post-segment ball must
   equal the post-separation carrier; assert it.
7. Record raw pre/post position/velocity/heading, `IntegrationReport` all fields/accessors, raw
   post-separation y, pre-projection predicted y, post-projection projected y; no test-only
   write to carrier position/heading after integration. Freeze `R1_total =
   raw_actual_end_y - start_y`; `sep_push_y = raw_actual_end_y - nominal_end_y`;
   pre-projection values are used only for the split.
8. Emit the ShotSetup main shape (from pre-state to post-separation carrier); anchor first
   segment even at zero displacement; moving main speed 5.0, window main speed 0.0,
   `touch_freq=1.5`.
9. `drive_ticks_left -= 1`; zero RNG in steps 1–8; record `rng_before/after`.

Entry phase: distance predicate first; non-terminal entry zeroes active velocities once; entry
main is static at the carrier current point, speed 0; no legacy `emit_shot_window_beat`. Record
entry/window `rng_state_of` before/after separately from the movement decision.

### 5.3 Zero-RNG evidence

Per drive decision, `rng_state_of(rng)` before/after steps 1–8 bit-equal [P1: `lib.rs:4661`];
entry decision and first window segment also record before/after (no candidate RNG, no legacy
emit). Per-seed raw JSON stores all values and `zero_rng_ok`; aggregate `zero_rng_checks>0`,
`zero_rng_violations==0`. Source scan: no `next_u64`/`next_f64` in candidate/probe/refactor
modules. A mutation inserting `rng.next_u64()` in planning/integration/commit/entry must make
the zero-RNG gate red (§13).

## 6. Candidates A′ / C′ / B′

| ID | selectable | target x (m, x-only) | precision | ENTRY_TOL | expected |
|---|---|---|---|---|---|
| **A′** | yes | `clamp(p.x + dir*(dist-target_dist),0,105)` | true (0.25 m) | 0.25 m | final shot point |
| **C′** | yes | `clamp(p.x + dir*min(dist-target_dist,8.0),0,105)` | false (1.0 m) | 1.0 m | 8 m waypoint |
| **B′** | **no** (negative control) | `clamp(p.x + dir*min(rem,2.5),0,105)` | true (0.25 m) | 0.25 m | must fail gate 3 at ss≈0.74 |

- `rem=max(dist_to_goal_m-target_dist,0)`; `dir=±1`; target y = current y; no y write; no (b)
  override; carrier authority only in the motion layer.
- Fixed order **A′→C′**. B′ is non-selectable and does not occupy a selection slot.
- Constants: `STEP=2.5`, `FAR_WAYPOINT_M=8.0`, `CARRIER_SPEED_MS=5.0`, `DECISION_DT=0.5`,
  `SIM_DT=0.1`, `SHOT_DRIVE_MAX_TICKS=16`, `A_MAX=8.0`, `A_BRAKE=6.4`, `V_REVERSE=0.5`,
  `MAX_TURN_RATE=4.0`, `V_MAX=9.5`, `SAME_TEAM_MIN_DIST_M=2.2`, `SAME_TEAM_SWEPT_MIN_M=2.14`,
  `SWEPT_LIGHT_SHARE=0.12` [P1: `lib.rs`, `motion.rs`].
- Any parameter change after any seed => new candidate ID + full rerun. ASCII IDs only.

## 7. Seed windows, freshness, class frequency

### 7.1 Windows (v12)

| purpose | seeds | count | use |
|---|---|---|---|
| calibration screening (protection decision) | **7201–7220** | 20 | A′/C′ only; max-operator screen; no selection |
| selection | **7221–7260** | 40 | A′, C′, B′; hard gates |
| pre-registered anti-vacuity extension | **7261–7300** | 40 | only if a per-window floor fails; rerun 7221–7300 |
| terminal paired gate | **7301–7500** | 200 | **selected candidate only**; fresh window |
| official L1 | **401–600** | 200 | report-only; not selection/terminal; not a blind window |

- 401–600: v5 used 401–420/401–440; v12 does not claim it is blind. It remains official L1
  report-only. The terminal gate is 7301–7500.
- 7301–7500 is unavailable for any other purpose. If the freshness scan/sign-off fails, STOP;
  no fallback to 401–600.
- Calibration 20 seeds is a max-operator screen, not a powered estimate: it asks “does any
  decision exceed the protection threshold?” The 379d9ca class-frequency table (§7.3) shows
  ~250 natural gate-8 contact decisions and ~200 reversal decisions per 20 seeds; if a window
  has <10 contacts, STOP/report; no silent extension for calibration.

### 7.2 Complete occupied-window table

| window | status / use | source |
|---|---|---|
| 1–160, 1–80/1–40, 1–8, 42 | tuning/fast probes/S3C/adjacent | `s3b-contact-calibration.md:52`; `preregistered-metrics.md:267`; `s7-prereg.md` |
| 201–320 / 321–440 | L1 holdout / blind engine seeds | `f2-calibration-status.md:37`; `phase0-closeout.md:279` |
| 401–600 | official L1; S7b-0 401–420/401–440 | `f2-calibration-status.md:36`; S7b-0 artifacts |
| 601–800, 801–1000, 1001–1200, 1601–1800 | official A windows | `s7a-verification.md:152-156` |
| 1201–1237 | frozen 24 anchors (public regression) | `preregistered-metrics.md:16,270` |
| 1238–1400 | **used** (p19); not available | `openspec/changes/p19-carrier-press-and-pressure-gate/GRILL.md:294`; `openspec/changes/p19-carrier-press-and-pressure-gate/notes/probes/sweep-*.out.txt` (`w=1201`) |
| 1401–1600 | S4 final confirmation | `s4-prereg.md:62,110` |
| 1801–2600 | S4.1R confirm/stage-2 | `s4.1R-*` |
| 2601–4000 | S5b.2 scan / S4.1G stage 2 | `s5b2-verification.md:227`; `s4.1G-stage2-3201-4000-prereg.md` |
| 4001–4200 | BUG-0001 scan (contaminated) | `f2-calibration-status.md:43` |
| 4201–5000 | F2 v2/v3 holdouts/confirmations | `f2-calibration-status.md:38-41` |
| 5001–5400 | reserved 6.29 | `f2-calibration-status.md:50` |
| 5401–5800 | S6 probe/6.30 | `s6-save-stopped.md:8,42,61` |
| 5801–6000 | reserved 6.31 (new pre-registration) | `tasks.md:185` (6.31) |
| 6001–6400 | S6 calibration/confirmation | `s6-save-stopped.md:89,92,95` |
| 6401–6800 | S6 kept clean | `s6-save-stopped.md:125,146` |
| 6801–7200 | unclaimed; not used by v12 | this table |
| 7201–7300 / 7301–7500 | v12 calibration/selection/extension / v12 terminal | this draft |

### 7.3 Seed-context freshness scan (repo-wide) and class frequency

Frozen scan script `run/seed_context_scan.sh` (hash in manifest) covers **tracked and untracked**
files, including `.scratch/notes/`, with `seed <id>` / `<id> seed` / window ranges in
7201–7500, token boundaries, excludes `node_modules`, `.git`, `target`. It records every hit
with file:line; incidental decimals/coordinate IDs are rejected by the seed-context regex.
**Positive controls:** synthetic files placed **outside the scan tree** (or in an explicitly
excluded control path) cover `seed=7301`, JSON `"seeds":[7301,...]`, `start=7301`, `w=7301`,
and range forms `7301–7500`/`7301-7500`; the scan reports each `CONTROL_*_FOUND=true` separately
from the actual 0-hit result, so controls cannot be confused with real hits. Current draft scan:
**0 seed-context hits** for 7201–7300 and 7301–7500; empty output hash `e3b0c442…b855` (pending
final freeze run). Coordinator must re-run, verify all control flags and the 0-hit result, and
sign `FRESHNESS_SCAN.txt` + `FRESHNESS_SHA256`; if any hit is a seed use, STOP. The scan also
checks `.scratch/notes` because untracked study notes are not in `git grep`.

Class frequency from the v5 all-active `379d9ca` 401–420 data (20 seeds; P1; provenance only,
not v12 gate readings):

| class / 20 seeds | A | C | B | per-seed min (A/C/B) | expected 40 (A/C/B) |
|---|---:|---:|---:|---|---|
| drives | 459 | 427 | 465 | 12/14/17 | ~918/854/930 |
| reachable (old R16) | 427 | 380 | 432 | 10/12/16 | ~854/760/864 |
| OpenPlay-started | 359 | 299 | 360 | 8/8/13 | ~718/598/720 |
| pass-caught-started | 100 | 128 | 105 | 0/3/2 | ~200/256/210 |
| immediate P5b | 194 | 163 | 188 | 3/3/4 | ~388/326/376 |
| movement drives P5a | 265 | 264 | 277 | 6/6/8 | ~530/528/554 |
| movement decisions | 2114 | 2374 | 2501 | 46/54/77 | ~4228/4748/5002 |
| first-decision transient | 119 | 135 | 123 | 1/3/2 | ~238/270/246 |
| zero-crossing drives | 6 | 11 | 1 | 0/0/0 | ~12/22/~2 |
| reversal decisions | 201 | 215 | 196 | 2/4/2 | ~402/430/392 |
| high-lateral reversal (`|vy|>=1`) | 21 | 29 | 17 | 0/0/0 | ~42/58/34 |
| reversal runs | 125 | 146 | 124 | 1/3/2 | ~250/292/248 |
| last-approach decisions | 270 | 259 | 276 | 7/6/7 | ~540/518/552 |
| cap-reaching drives | 181 | 206 | 1 | 4/4/0 | ~362/412/~2 |
| natural gate-8 contacts (pre-exemption `sep_push_y` nonzero) | 266 | 253 | 226 | 0/4/2 | ~532/506/452 |

Reading: 40 selection seeds should comfortably exceed the per-window floors in §14 for A/C;
B′ is expected never-cap (cap floor must use a forced fixture, report-only). Per-seed minima show
that a rare class can be absent in a single seed (A gate-8 contact min 0); hence rare-class
floors are **per window**, not per seed. A per-seed floor failure (e.g., zero drives) is STOP,
not extension-fixable.

## 8. Gate physics v12 (final)

All values are pre-seed. Gates 1–8 are hard; no correction is report-only. `ENTRY_EPS=1e-9`
for all entry-distance comparisons; `CAP_EPS=1e-6` only for cap speed. The separation
instrumentation is split into **two fields** (attack-projected x, metres, signed, per decision):

- **`sep_dx_endpoint = actual_dx - planned_dx`** — consistency target/diagnostic only; **never a
  gate** (using it as a gate is tautological).
- **`sep_dx_internal = predicted_precommit_x - planned_end_x`** — the **full pre-commit
  all-player target-response endpoint x minus the carrier-only nominal endpoint x**, recorded
  **before state commit**. `predicted_precommit_x` includes target-response reallocation/shrink
  and its propagation across later substeps; `planned_end_x` is the carrier-only nominal
  endpoint. `separation_push_dx` and `reallocation_dx`/`shrink_dx` are **decomposition/report
  fields only**, not the definition and not merely the immediate shrink.

`EPS_SEP_X=0.80 m` (`2*A_MAX*SIM_DT²*5`) is the **two-sided per-decision physical budget** used
by gate 2(a), not a missing-instrumentation fallback. `sep_dx_internal=null` => **STOP** for
gates 1 and 2; the measured all-active max is 0.738 m [P2], so 0.40 is invalid.

### 8.1 Gate 1 — vector braking, no K cap, heading replay hard, heading-rate report-only

- **Steady rule (nominal-relative):** a movement decision not in a transient run requires
  `actual_dx_attack - sep_dx_internal >= -0.05 m`. This matches the transient rule's
  nominal-relative basis and avoids legitimate-separation false fails. The raw stricter rule
  `actual_dx_attack >= -0.05` is **not** used in v12; any future raw rule must be explicitly
  declared an intentional stricter control and carry the self-test below.
- **Transient decision:** `u_start <= 0` **or** `u_start > 0 && u_post < 0` (zero-crossing).
  `u_start/u_post` are attack-projected x velocities from the real pre/post state. The transient
  run starts at the **first movement decision** when `u_start<=0`, or at the zero-crossing
  decision when the drive starts forward. No first-acceleration exclusion; no heading-error
  exemption.
- **Turn distance:** `D_turn = V_REVERSE*π/MAX_TURN_RATE = 0.5*3.14159265/4 = 0.392699 m`
  (π, not π/2).
- **Braking distance (vector):** braking acts along the total velocity vector, so the x
  displacement during braking is `|u|*|v|/(2*A_BRAKE)`, where `u` is the attack-projected x
  velocity and `v=hypot(vx,vy)` is total speed. This can exceed `|u|²/(2A_BRAKE)` when lateral
  speed is nonzero. Write the frozen gate as
  `D_brake = max_s(|u_s|*|v_s|)/(2*A_BRAKE)` over start/post/instrumented states.
- **Internal separation term:** `sep_dx_internal_i` instrumented as defined in §8. **If
  `sep_dx_internal=null`, STOP** (probe failure); there is no 0.40/0.80 substitution here.
  `D_rev_i = max_s(|u_s||v_s|)/(2*A_BRAKE) + D_turn`.
- **Per decision:** transient `actual_dx_attack - sep_dx_internal_i >= -D_rev_i`
  (equivalently `actual_dx >= -D_rev_i + sep_dx_internal_i`); steady
  `actual_dx_attack - sep_dx_internal_i >= -0.05`. This uses the internal component, not
  `sep_dx_endpoint`; it is not tautological. The negative side of `sep_dx_internal` is **capped
  by gate 2(a)'s two-sided budget**, so a negative internal cannot become an unbounded
  allowance.
- **Self-test (steady basis):** with `sep_dx_internal=-0.10` and `actual_dx=-0.08`,
  `actual_dx - sep_dx_internal = 0.02 >= -0.05` => **green** under the nominal-relative rule
  (v12). If a future raw stricter rule were used, the same fixture would be **red**; the choice
  must be declared explicitly.
- **Run bound:** for each maximal transient run,
  `sum(actual_dx_attack - sep_dx_internal_i) >= -sum_i D_rev_i` (per-decision sum, not `s_0`).
- **No `K_REV`:** the static `K_REV=5` is **deleted**. The run is bounded by the per-decision
  bound, the run sum, and the last-`u_post>=0` rule; run length is reported, not capped.
- **Last movement decision:** for every non-immediate drive, the last movement decision must
  have `u_post >= 0`; entry is not allowed to end a drive with still-negative velocity.
- **Heading checks:** **bit-identical replay** of the pre/post state is the hard check. Require
  `heading_start == atan2(vel_start.y, vel_start.x)` and
  `heading_post == atan2(vel_post.y, vel_post.x)` when speed > `V_EPS`. A heading not derived
  from velocity, or a test-only heading write, is STOP. The per-decision heading **rate**
  (`rad/s`) is **report-only**, not a gate; report it with units.
- **Anti-vacuity:** the selection window must contain ≥1 first-decision transient
  (`u_start<=0` at decision 1), ≥1 zero-crossing transient (`u_start>0 && u_post<0`), and ≥1
  **high-lateral-speed reversal** decision (`|vy|>=1.0 m/s` while transient), plus ≥10 transient
  decisions and ≥10 steady decisions. Class-frequency provenance: A/C/B high-lateral reversals
  21/29/17 over 20 seeds (§7.3). If a class is absent, extend 7261–7300 and rerun the whole
  window; if still absent, STOP. Report run lengths, `D_brake` components, `D_rev`, run sums,
  entry-u, heading rates (report), and exact pre/post velocity/heading.

### 8.2 Gate 2 — internal separation budget + endpoint consistency (no endpoint gate)

- `planned_end_m` = carrier-only nominal end (real pre-state, candidate target/precision,
  Hold, five 0.1 s substeps through the frozen `step_motion`/`integrate_substeps_masked_ex`
  contract with only the carrier active, zero RNG). `planned_dx=dot(planned_end_m-p,a_hat)`.
- **Primary (a) two-sided physical separation budget, all movement decisions including
  last-approach:** `abs(sep_dx_internal) <= EPS_SEP_X` (equivalently
  `-0.80 <= sep_dx_internal <= 0.80`; 0.80 m or the `A_MAX`-derived budget). The budget is
  **per-decision and two-sided**; a large negative internal is not allowed to pass as a
  one-sided upper bound.
- **Primary (b) consistency:** `abs((actual_dx - planned_dx) - sep_dx_internal) <= 1e-6`.
  `sep_dx_endpoint = actual_dx-planned_dx` is the consistency target/diagnostic, **not** a gate;
  using it as a gate is tautological and forbidden.
- **`sep_dx_internal=null` => STOP** (gate 1 and gate 2). There is no 0.80 missing-instrumentation
  fallback; 0.80 is the budget in (a), not a substitute for the accessor.
- **Solver fixture (mandatory, enforceable method):** `prioritized_budget_delta` only shrinks
  the target response when the separation correction `s` is **nonzero**. A “zero separation
  with shrink” fixture with no `s` is unsatisfiable and must not be used. One of these methods
  is required:
  - **(a) direct synthetic unit test:** call `prioritized_budget_delta(target_part, s, budget)`
    with nonzero `s` and assert the target-response shrink/reallocation; then feed the resulting
    target deficit into an **early substep** of a 5-substep segment fixture (test-only) and
    assert propagation.
  - **(b) opposing pair pushes:** construct two same-team pair pushes with nonzero per-pair `s`
    in opposite directions so the **net separation endpoint is zero** but the shrink triggers;
    run the full 5 substeps.
  In both methods assert `sep_dx_internal == actual_dx - planned_dx` **and**
  `abs(sep_dx_internal) <= EPS_SEP_X`; a mutation deleting the reallocation field (internal =
  separation push only) must be red. A second fixture with real separation must satisfy both
  primary checks.
- **Last-approach:** same checks; no exclusion. The v8/v9 conditional band is deleted; any band
  is report-only and explicitly derived from `V²/(2*A_BRAKE)=1.953 m` + `STEP+EPS`, never looser
  than v6.
- No `+0.05`; no separate last-approach waiver.
- Report `sep_dx_internal`, `separation_push_dx`, `reallocation_dx`/`shrink_dx`,
  `sep_dx_endpoint`, and the two primary check results. The v7 raw `actual-planned` maxima
  1.372/1.801 remain diagnostic only; G2 is **ND** in the recomputation table.

### 8.3 Gate 3 — clean nominal-relative progress, recomputed with v12 operator

- **Measure:** `ss_clean = pred_dx_attack / (CARRIER_SPEED_MS*DECISION_DT)`, where `pred_dx` is
  the pre-separation nominal predicted displacement. Separation pushes are excluded from the
  numerator and recorded separately (`sep_dx`, `sep_push_y`).
- **Population (pre-seed):**
  1. exclude the drive's first movement decision (acceleration);
  2. exclude last-approach/braking decisions with `rem <= 2*ARRIVE_RADIUS_M+ENTRY_TOL`;
  3. if the drive reaches the cap, exclude decisions with `decision_idx <= first_cap_index`
     (v5 errata first-cap definition); never-cap drives keep decisions after the first movement
     decision;
  4. exclude decisions entering with attack-projected start speed `>CARRIER_SPEED_MS+CAP_EPS`
     (non-steady entrance; report the exclusion count);
  5. exclude entry/exhaustion decisions.
- **Sample floor:** ≥10 clean samples per candidate, else `probe_failure`.
- **Thresholds:** median ∈ [0.95,1.00], p10 ≥0.90, p99 ≤
  `1.02 + A_MAX*SIM_DT²/(CARRIER_SPEED_MS*DECISION_DT) = 1.052`. This is not a waiver; it is the
  one-substep nominal discretization bound. **Recomputed with the v12 operator** (§8.9) the
  A/C p99 are 1.047/1.041 and p10 0.911/0.947, inside 1.052. **Thin-margin STOP risk:** p10
  margins are only 0.011/0.047 above 0.90 and p99 margins 0.005/0.011 below 1.052; any fresh
  p10 <0.90 or p99 >1.052 is **STOP/re-derive**, not a relaxation. Do not silently loosen.
- Percentile convention: sorted ascending, linear interpolation at `(n-1)p`; median=p50.
- B′ must fail gate 3 measurably (379d9ca clean median 0.741). If B′ passes, STOP/investigate.
- Report `n`, median, p10, p99, cap-reaching count, first-cap index basis (1-based), high-start
  exclusions, and separation pushes.

### 8.4 Gate 4 — drive-specific `R_drive`; cumulative entry tolerance; unified epsilon

- `R16` is report-only. `R_drive` reference simulation: actual drive pre-state after
  anchor/entry-zeroing, candidate target/precision/ENTRY_TOL, 16 decisions, distance predicate
  **first** with `ENTRY_EPS=1e-9`, carrier-only nominal (same frozen contract), no heading
  teleport, no synthetic zero velocity.
- Actual classification: `entry_by_distance` first predicate true; `entry_by_ticks` when
  `drive_ticks_left==0` and the predicate is false; `exhausted = entry_by_ticks`;
  `unreachable = reference_exhausted`.
- Hard rule for `unreachable==false`: `!exhausted` and
  `actual_entry_index <= reference_entry_index + ENTRY_INDEX_TOL`.
- **`sep_dx_drive` definition (report):** `Σ_i sep_dx_internal_i` over the drive's movement
  decisions, **not** the endpoint net. Also report
  `forward_push_sum = Σ_i max(0, sep_dx_internal_i)`, `net_drive = Σ_i sep_dx_internal_i`, and
  the net/forward split separately.
- **Primary tolerance:** `backward_push_sum = Σ_i max(0, -sep_dx_internal_i)`; alternatively
  `deficit_at_reference_entry = Σ_{i <= reference_entry_index} max(0, -sep_dx_internal_i)`.
  `ENTRY_INDEX_TOL = ceil(backward_push_sum/(CARRIER_SPEED_MS*DECISION_DT))` (or the
  reference-entry deficit variant) under the CARRIER_SPEED recovery assumption. **Do not use
  net `backward_drive`** for the tolerance.
- **Distance check:** `entry_dist_actual - entry_dist_reference <= backward_push_sum +
  ENTRY_EPS` (or `deficit_at_reference_entry + ENTRY_EPS`). The distance check is primary when
  actual entry speed < `CARRIER_SPEED_MS`; otherwise the index tolerance applies.
- **Fallback only if `sep_dx_drive`/internal is unavailable:**
  `ENTRY_INDEX_TOL = ceil(min(16, reference_entry_index)*EPS_SEP_X/(CARRIER_SPEED_MS*
  DECISION_DT))`; fixed 6 (`16*0.80/2.5`) is not primary. The single-decision +1 is deleted;
  late entry beyond the tolerance is a fail, not report-only.
- Unreachable drives are excluded from gate 5 and reported separately. R16 report-only.
- Use the **same** `ENTRY_EPS=1e-9` in reference and actual; `CAP_EPS=1e-6` only for cap speed.
- Report reference entry index/dist/ticks, actual entry index/dist, `entry_u`, `sep_dx_drive`,
  `forward_push_sum`, `net_drive`, `backward_push_sum`, `deficit_at_reference_entry`, and the
  tolerance derivation.

### 8.5 Gate 5 — two frozen entry populations with floors

- **P5a** (non-exhaustion, ≥1 movement decision): 100 % `entry_dist ∈
  [target_dist-STEP, target_dist+ENTRY_TOL+ENTRY_EPS]`, `STEP=2.5`; no `+0.05`.
- **P5b** (immediate, zero movement decisions): own criterion
  `entry_dist <= target_dist+ENTRY_TOL+ENTRY_EPS` and `!exhausted`; report the
  `target_dist-entry_dist` distribution (min/p50/p95/max). Do not apply the P5a lower bound.
- Exhaustion entries are excluded from both, reported separately.
- **Floors:** ≥10 P5a and ≥10 P5b entries per candidate window. If a floor fails, extend
  7261–7300 and rerun the whole window; if still failing, STOP. A P5b zero-movement fixture is
  mandatory in the self-test.

### 8.6 Gate 6 / gate 7

- Gate 6 F_M/F_R fixture identity is a reference-simulator preflight self-test, not a candidate
  gate; recompute expected entries before the first calibration seed; record and freeze; do
  not mix with natural seeds.
- Gate 7 distance predicate first in reference, actual, and exhaustion; ticks-before-distance
  mutation must be red.

### 8.7 Gate 8 — frozen R1 operator; legacy swept-light exemption; positive control

**Frozen operators (do not interchange):**

- `R1_total = raw_actual_end_y - start_y` (**hard gate**; per decision 0.10 m, cumulative/end
  0.30 m). `kinematic shot-point drift is NOT report-only`; it is inside R1 total.
- `sep_push_y = raw_actual_end_y - nominal_end_y` (post-exemption separation component,
  reported and used for diagnostics).
- **`sep_push_y_pre_exemption`** (or `sweep_correction_pre_share`): the same separation
  component computed **before** applying the 0.12/0.5 share. The natural-contact/vacuity floor
  is defined on this pre-share vector; the post-exemption `sep_push_y` is not a substitute.
- `kin_dy = nominal_end_y - start_y` (kinematic component, reported).
- `pre_projection_predicted_y` and `post_projection_projected_y` are used **only** for the
  split; they are never substituted for `raw_actual_end_y` in R1.
- A post-hoc coordinate restore, a test-only y/heading write, or
  `reported_y != raw_actual_end_y` sets `coordinate_restore_detected=true` => STOP.

**Legacy swept-light exemption (only if protection is ON):** implement the actual legacy
semantics in the continuous 10 Hz solver, **not** “skip the prediction layer”:

- `swept_light[carrier]=true` gives the carrier `SWEPT_LIGHT_SHARE=0.12` of the swept lateral
  correction; the teammate absorbs 0.88. If 0.12 fails to reach the swept target, fall back to
  the 0.5/0.5 share (the legacy two-share loop).
- **Endpoint separation still applies** at `SAME_TEAM_MIN_DIST_M=2.2 m`.
- **Swept invariant:** `min_swept_separation_m >= SAME_TEAM_SWEPT_MIN_M=2.14 m` measured over
  the **legacy 0.5 s emitted-beat interval** (decision start→end linear interpolation, the
  same interval the viewer/beat sees), not the 0.1 s substep endpoints. The 0.1 s substep
  minimum is **diagnostic only** and cannot substitute for the 0.5 s interval gate. Report both
  and the worst pair.
- Movable/frozen/wall cases and `A_MAX*dt²` budget interaction must be handled exactly as the
  legacy `sweep_pair_lateral` two-share loop; a wall-immovable carrier does not absorb a share.
- No coordinate restore, no velocity zeroing, no y overwrite. Record per decision
  `swept_light=on/off`, `share=0.12/0.5`, the pre-share vector, and the applied correction.
- **Implementation/hash staging:** either include the swept-light true path + positive control
  in the initial `PROBE_COMMIT` before the first calibration seed (preferred), or use the
  stop-line 1 carve-out: a **new PROBE_COMMIT** after calibration and before any selection seed,
  with calibration re-run on that commit. No candidate-selection seed before the new commit is
  hashed/reviewed. If neither, `PROTECTION=on` cannot be certified; protection must be OFF or
  the run STOPs.

**Exemption-ON positive control (mandatory, both operators):** a forced fixture with initial
`vy=0` and `kin<=0.30 m` isolates the separation component. Without exemption R1 total exceeds
the relevant threshold; with exemption: R1 total per decision ≤0.10 m **and** cumulative/end
≤0.30 m, endpoint min ≥2.2 m, swept 0.5 s interval min ≥2.14 m, and
`sep_push_y_pre_exemption` is **nonzero** (the separation gate is not vacuous). A fixture where
exemption ON yields a zero pre-share vector, misses either the per-decision 0.10 or
cumulative/end 0.30 operator, or fails endpoint/swept => STOP.

**0.5 fallback / R1 0.10 rule:** “overall R1 total” is defined as the **cumulative/end R1 total
(0.30)**, not the per-decision 0.10. The control must observe ≥1 decision using the 0.5 share.
Only the **synthetic control's 0.5 observation** is allowed to exceed the per-decision 0.10
bound (the control is for mechanism observability); the control's cumulative/end R1 total must
still be ≤0.30 after the exemption. In **candidate runs**, every decision — including a
0.5-share decision — is hard-gated at per-decision 0.10 **and** cumulative/end 0.30. If the 0.5
fallback cannot bring the fixture/candidate within cumulative/end 0.30 (and, for candidates,
per-decision 0.10), STOP/redesign. Under protection ON, the selection window must observe ≥1
decision with the 0.12 share and ≥1 with 0.5 if the fallback triggers; both recorded.

**Protection decision (pre-selection, §9):** if calibration max per-decision R1 total >0.10 or
cumulative/end >0.30 for A′/C′, turn protection ON; else OFF. **Post-exemption STOP is on R1
total**, not `sep_push`; `sep_push` remains a reported component and natural-contact criterion.
If the 0.12/0.5 share cannot restore R1 total plus endpoint 2.2/0.5 s swept 2.14 invariants,
**STOP/redesign**; skipping the 0.5 fallback or the R1/swept gate is forbidden.

### 8.8 Gate 9

20/40-seed shot distance/angle report-only; not selection/terminal 11 metrics; future gating
requires a new power analysis.

### 8.9 Recomputation from v5 all-active `379d9ca` (provisional, not a pass)

The first-seed all-active data at `379d9ca` (401–420; A/C/B logs hashed
`bda28416…/e4a98591…/f0d31948…`) is recomputed under v12 definitions. Rows are **policy-
equivalent A′/C′/B′** from v5 A/C/B; v5 IDs are invalid and are not reused. Fields not present
(`u_post` schema, heading_post, `sep_dx_internal` accessor, R_drive reference, raw_actual
post-integration y) are marked **ND** and are S7b-0b deliverables. These are **not** v12 gate
readings and do **not** cite the invalidated carrier-only masked pass.

| gate / reading | A′ | C′ | B′ (control) |
|---|---|---|---|
| drives / movement decisions | 459 / 2114 | 427 / 2374 | 465 / 2501 |
| G1 steady fails / transient fails | 0 / 0 | 0 / 0 | 0 / 0 |
| G1 run-sum fails / last-u_post<0 | 0 / 6 | 0 / 11 | 0 / 1 |
| G1 heading bit-replay | ND | ND | ND |
| G2 `sep_dx_internal = predicted_precommit_x - planned_end_x` / endpoint diagnostic | **ND** | **ND** | **ND** |
| G2 raw `actual-planned` max (diagnostic only) | 1.372 | 0 | 1.801 |
| G3 clean n / median / p10 / p99 | 1022 / 1.000 / 0.911 / 1.047 | 1216 / 1.000 / 0.947 / 1.041 | 1967 / **0.741** / 0.697 / 0.882 |
| G4 corrected old-R16 reachable-exhausted | 7 | 2 | 27 |
| G4 v12 R_drive / `backward_push_sum` or reference-entry deficit | ND | ND | ND |
| G5a P5a pass / checked | **227/265** | **220/264** | **216/277** |
| G5b P5b pass / checked | 194/194 | 163/163 | 188/188 |
| G8 R1_total (`raw_actual_end_y-start_y`) | **ND** | **ND** | **ND** |
| G8 `sep_push_pre_exemption` natural contacts (nonzero) | 266 | 253 | 226 |
| G8 pre-projection `pred_y` lateral max (diagnostic only) | 2.031 | 1.961 | 0.794 |

Reading: on the available v12 readings A′/C′ still fail **G1 last-u_post** (6/11) and **G5a**
(227/265, 220/264). G2, G4 R_drive, and G8 R1 are ND and must be re-measured in S7b-0b. G3
passes the clean thresholds on this data (A/C p99 1.047/1.041 ≤1.052; p10 0.911/0.947; median
1.000). **Gate-3 thin margins are a STOP risk:** p10 0.911/0.947 vs 0.90 and p99 1.047/1.041 vs
1.052 leave little headroom; any fresh p10<0.90 or p99>1.052 is STOP, not a relaxation. The old
G8 2.031/1.961 maxima were the **pre-projection predicted_y** operator, not
`R1_total=raw_actual_end_y-start_y`; the 379d9ca legacy commit wrote an x-only actual y, so
R1_total is ND. `sep_push` contacts are nonzero (266/253/226), but under PROTECTION=ON the
natural-contact floor must use the pre-share vector (§8.7). **v12 does not select a candidate
from this table.** The fresh probe must re-measure every ND/failing row; if the fresh probe still
fails G1 last-u_post or G5a, STOP — do not infer feasibility from this baseline. This table is
a risk baseline, not a selection and not evidence that mechanism A is infeasible. B′ shows the
expected gate-3 failure direction (0.741).

## 9. Calibration and protection (pre-selection, no PROXY)

- Stage: **S7b-0b calibration**, 7201–7220, A′/C′ only, production all-player path, no mask,
  no PROXY. The v5 `PROXY==B` calibration and the 1.448185/4.167817 vs 1.374/3.94 labels are
  invalid. This is the first candidate-facing seed stage; it runs only after initial freeze +
  S7b-0a identity.
- Operators: R1 total lateral per decision/cumulative/end, `sep_push_y`, `kin_dy`, `sep_dx`,
  `IntegrationReport` (proj/sep_inf/min/min_swept), entry zeroing, RNG.
- Frozen decision order:
  1. If either A′/C′ has `proj>0`, `sep_inf>0`, or `min<=-1e-9`, turn protection ON (legacy
     swept-light) and re-run calibration; if still failing, STOP.
  2. Else if either A′/C′ has max per-decision R1 total lateral >0.10 or cumulative/end >0.30,
     turn protection ON and re-run calibration.
  3. Else `PROTECTION=off`.
  4. Freeze `PROTECTION` (mode, thresholds, calibration raw hashes, analyzer hash, decision
     hash) **before any selection seed**. No post-seed protection change.
- If protection is ON and **post-exemption R1_total** still exceeds 0.10/0.30 => STOP;
  `sep_push` is reported, not the STOP operator here.
- The legacy swept-light implementation and its positive control must be present/hashed either
  in the initial `PROBE_COMMIT` **before the first calibration seed** (preferred) or, if the
  calibration decision requires it, in a **new PROBE_COMMIT after calibration and before any
  selection seed** (stop-line 1 carve-out); calibration is re-run on that commit. If deferred to
  S7b-engine, `PROTECTION=on` cannot be certified; protection must be OFF or the run STOPs. No
  candidate-selection seed before the implementation/positive-control commit is hashed/reviewed.
- Stop-line 1 carve-out: the pre-registered protection decision and its calibration run are
  allowed before selection; they are not a “post-seed gate change”. The staged terminal
  baseline/threshold generation is also pre-registered and allowed after calibration. Any other
  change after a calibration seed => new version/IDs/full rerun.

## 10. Selection

- Run A′, C′ on 7221–7260 with frozen `PROTECTION`; run B′ as negative control.
- Evaluate all hard gates, local separation invariants, zero-RNG, per-window anti-vacuity, and
  evidence completeness.
- **Fixed order A′→C′. Both pass ⇒ A′ is selected regardless of diagnostics** (no p95, no
  entry-offset tie-break, no paired delta, no gate-margin ranking). If A′ fails any hard gate,
  evaluate C′; if C′ passes, select C′; if both fail => STOP.
- **Probe/instrumentation failure ⇒ STOP**, not “silently upgrade C′”: a missing seed, hash
  mismatch, class floor, zero-RNG failure, or missing ND field is a probe failure. It is not
  evidence that C′ is better.
- B′ must fail gate 3 measurably; never selectable.
- Diagnostics (entry offsets, shot distance/angle, sep_push/kin split, paired metrics) are
  report-only and do not drive selection.

## 11. Terminal 7301–7500 paired gate and pre-seed power

### 11.1 Window and baseline

- Stage order: **terminal baseline 7301–7500 → threshold sign-off → selection 7221–7260 →
  terminal candidate 7301–7500**. Terminal window 200 seeds, selected candidate only. 401–600
  remains official L1 report-only; no blind claim.
- Freshness: repo-wide seed-context scan (tracked + `.scratch/notes` + untracked, positive
  control) + coordinator sign-off (§7.3); if unavailable => STOP, no fallback.
- Baseline: `a777521` per-seed counts on 7301–7500, test-only counts print, known-red expected
  nonzero exit; parse only `S7B0_SEED_COUNTS`; per-seed counts; `sum(num)/sum(den)`; hash.
  Generate and freeze the baseline **before selection seeds** (the terminal window 7301–7500 is
  disjoint and reserved); the threshold table is frozen from it before any candidate selection
  run.
- **Terminal path:** same S7b-0a shared segment/candidate injection and `shot_setup_mode=Probe`
  as selection; `--lib`; test-only injection; a path-identity test proves the terminal and
  selection calls share the same function/arguments (only seed window/candidate differ). Terminal
  command/marker are frozen in the manifest before selection.
- 11 metrics: box/arc/far × goal/saved/off (9) + `box_shot_share` + `inside_goal_share_rect`
  (L3). Known-red 7 paired-only; non-known-red 3 absolute+paired; L3 `[0.80,0.91]`+paired; no
  waiver. The specific absolute bands are copied verbatim from `notes/l1-bands.md` at the base
  into the manifest before the first calibration seed.
- The coordinator's sign-off explicitly records the new revision of S7-prereg §4.3(7) and the
  sensitivity loss at the 0.099/0.100/0.107-magnitude thresholds (§11.3).

### 11.2 Null/power analysis (pre-seed; proxy = a777521 401–600 counts)

Method: 2000 bootstrap replicates, each drawing **two independent** 200-seed samples with
replacement from the 200 per-seed baseline rows, recomputing the 11 aggregate metrics with
`sum(num)/sum(den)`. This is a **conservative two-sample null** (a paired candidate is
correlated, so the true paired SE is smaller); it is deliberately conservative. Fixed seed
`20261214`. This is a **proxy** for 7301–7500; the fresh baseline must re-estimate SE before the
terminal run.

| metric | base (401–600) | SE(Δ) 200 seeds | null P(›0.02) | 3·SE threshold |
|---|---:|---:|---:|---:|
| box goal | 0.06726 | 0.00778 | 0.011 | 0.024 |
| box saved | 0.48683 | 0.01496 | 0.188 | 0.045 |
| box off | 0.44591 | 0.01527 | 0.188 | 0.046 |
| arc goal | 0.01830 | 0.00477 | 0.000 | 0.020 |
| arc saved | 0.31332 | 0.01719 | 0.249 | 0.052 |
| arc off | 0.66837 | 0.01697 | 0.238 | 0.051 |
| far goal | 0.01316 | 0.01096 | 0.064 | 0.033 |
| far saved | 0.13596 | 0.03290 | 0.524 | 0.099 |
| far off | 0.85088 | 0.03322 | 0.542 | 0.100 |
| box shot share | 0.57151 | 0.01280 | 0.119 | 0.039 |
| L3 inside-goal share | 0.82533 | 0.03553 | 0.576 | 0.107 |

**0.02 is below 2 SE for 9 of 11 metrics**; it is below 1 SE only for far saved (SE 0.03290),
far off (0.03322), and L3 (0.03553). Family-wise null false-failure: **P(any |Δ|>0.02) =
0.924**; with the 3·SE threshold table **P(any) = 0.024**. A 0.02 hard gate at 200 seeds is
therefore not defensible; the coordinator signs the 3·SE table instead. A 0.02 run is not
authorized because it would fail ~92 % of true-null runs.

**MDE/sensitivity (conservative two-sample null, 200 seeds):** at a **3·SE threshold**, 80 %
power requires a true effect of ≈**3.84·SE** (`3·SE + 0.84·SE`), not 2.8·SE. With true effect
equal to the signed 3·SE threshold, power is
≈50 %. This is the sensitivity loss the coordinator explicitly signs.

| metric | signed threshold | MDE80 at 3·SE threshold (3.84·SE) | power at true=threshold |
|---|---:|---:|---:|
| box goal | 0.024 | 0.030 | ~0.50 |
| box saved | 0.045 | 0.057 | ~0.50 |
| box off | 0.046 | 0.059 | ~0.50 |
| arc goal | 0.020 | 0.018 | ~0.50 |
| arc saved | 0.052 | 0.066 | ~0.50 |
| arc off | 0.051 | 0.065 | ~0.50 |
| far goal | 0.033 | 0.042 | ~0.50 |
| far saved | 0.099 | 0.126 | ~0.50 |
| far off | 0.100 | 0.128 | ~0.50 |
| box shot share | 0.039 | 0.049 | ~0.50 |
| L3 inside-goal share | 0.107 | 0.136 | ~0.50 |

A true effect must be about 3.84·SE to be detected with 80 % power at the signed 3·SE
threshold; at the threshold itself the power is about 50 %. For the high-variance metrics this
would need roughly 325 seeds for 80 % power, which is why the sensitivity loss at
0.099/0.100/0.107 is explicit and signed. A 600-seed fallback is **not** used.

### 11.3 Frozen threshold rule and coordinator sign-off

- **Rule:** for each of the 11 metrics, `threshold_i = max(0.02, ceil_to_0.001(3·SE_i))`, where
  `SE_i` is re-estimated from the fresh 7301–7500 baseline with the same method. The provisional
  401–600 table above is the expected table; the final table is computed from the fresh baseline
  and frozen **before any selection seed**.
- If the fresh `SE_i` is >1.25× the proxy `SE_i` for any metric, or a metric has <10 non-zero
  denominator seeds, **STOP**; the same rule applies in §21.3. No fallback to a 600-seed window
  (it would require a new freshness scan and is not pre-registered here).
- Coordinator must sign the final 3·SE threshold table and the `FRESHNESS_SCAN` before any
  selection seed. The sign-off explicitly records the new revision of S7-prereg §4.3(7) and the
  sensitivity loss at 0.099/0.100/0.107 (≈50 % power at the signed threshold; 80 % power needs
  ≈3.84·SE, i.e. roughly 325 seeds for the high-variance metrics). A 0.02 run is **not
  authorized**; no silent 0.02 run.
- At least 200 seeds and 11 metrics must be parsed; zero-test guard; marker; no waiver.

## 12. Evidence schema, commits, and hashes

### 12.1 Per-seed raw JSON/CSV (authoritative)

Every candidate × seed: `raw/<candidate>/seed-<seed>.json` and
`csv/<candidate>/seed-<seed>-{decisions,drives}.csv`; aggregate per window/candidate; raw JSON
is never replaced by aggregate. Floats are stored at 17 significant digits or shortest
round-trip; candidate IDs ASCII (`A'`, `C'`, `B'` preferred ASCII `A_prime` etc. in filenames).

Per-decision minimum fields: seed, drive_id, decision_idx, t, phase, origin, already_in_range,
target_dist, target_x, start/end position, v_start/v_post (`vel_post`), u_start/u_post, heading
start/post and units, heading_rate, rem, planned_step_end, planned_end, planned_dx,
**predicted_precommit_x**, pred/pre-
projection x/y, post-projection projected x/y, raw_actual_end x/y, reported_y, sep_push_y,
**sep_push_y_pre_exemption**, **sweep_correction_pre_share**, kin_dy, **sep_dx_internal**,
**sep_dx_endpoint**, **separation_push_dx**, **reallocation_dx/shrink_dx**, actual_dx/dy,
speed, cap_reached, first_cap_index_basis, phase/index bases, entry_by_distance/ticks,
entry_zeroing, exhausted, R1 total lateral, proj_triggers, sep_infeasible, min_margin,
min_swept_separation_m (0.5 s interval), min_swept_substep_m (diagnostic), **ball_post** (and
ball before/pre-write/restore), main/beat dt, RNG before/after, zero_rng_ok, full
`IntegrationReport` accessor set (`projection_triggers`, `constraint_infeasible_count`,
`min_separation_margin_m`, `min_wall_separation_margin_m`, predictive/projection counters,
`prediction_corrections`, `projection_corrections`, `max_prediction_bias_mps`,
`max_projection_correction_m`, `boundary_infeasible_count`, `prediction_extra_rounds`,
`prediction_clipped`, `prediction_line_directions`), gate classes.

Per-drive minimum: drive id, seed, origin, start_t, target_dist, start_rem, start velocities,
R16 report, R_drive reference entry index/dist/ticks, reachable/unreachable, actual entry
index/dist/u, exhausted, entry class, cumulative/end R1 total lateral, cumulative/end sep_push,
cumulative/end `sep_push_y_pre_exemption`, `sep_dx_drive` (signed internal sum, report),
`forward_push_sum`, `net_drive`, `backward_push_sum`, `deficit_at_reference_entry`, kin,
0.5 s-interval `min_swept_separation_m` + substep diagnostic, max decision lateral, complete,
gate4/5/8 classes, ball restore/ball_post, protection mode.

### 12.2 Commits and hashes (separate)

- `PROBE_COMMIT`: **initial** S7b-0a + S7b-0b code/harness/analyzer/gates/seed-list; frozen at
  initial freeze; calibration uses this commit; clean tree. A **new carve-out PROBE_COMMIT** is
  created only after calibration if protection ON and the swept-light implementation is absent
  from the initial commit (calibration re-run; pre-carve-out run provenance only).
  `RESULTS_COMMIT`: raw/log/CSV/report/baseline results; separate from probe code.
- `BASE_SHA=a777521…` (engine/probe branch); `RECORDS_BASE=494eedc…` (prereg/opinions/errata).
  `PREREG_V12_SHA256`, `CHANGELOG_V12_SHA256`, `OPINIONS_SHA256`, `SIGNOFF_SHA256`,
  `ERRATA_SHA256`, `FRESHNESS_SHA256`.
- `DEFAULT_BUILD_STREAM_SHA256`: event stream hashes of the default build on the S7b-0a identity
  seeds, equal to `a777521`; this is the behavior identity, **not** a source prefix hash.
- `STRIPPED_SOURCE_SHA256` (supplementary): a frozen script removes **only the S7b-0a/b-added**
  `#[cfg(all(test))]` probe/hook blocks from `engine/src/lib.rs` and the S7b-0a/b-added cfg(test)
  instrumentation in `engine/src/motion.rs`; **pre-existing `#[cfg(all(test))]` items are
  preserved** and listed in the manifest. Script hash + output hash. The primary behavior
  identity is `DEFAULT_BUILD_STREAM_SHA256`; stripped source is supplementary, not the identity
  gate. `PRODUCTION_PREFIX_SHA256` is retired because the probe hook makes a raw prefix
  unprovable.
- `PROBE_HOOK_SHA256`: probe hook/test-only module; `INJECTION_SHA256` is **deleted** (no
  injection patch). `CARGO_TOML_SHA256` recorded even though no feature is used.
- **Tree hashes split (manifest treatment chosen: detached):**
  - `PROBE_TREE_SHA256` = `sha256` over concatenated sorted lines
    `relative_path \0 sha256(file) \n` for the PROBE_COMMIT paths under `engine/` and
    `notes/probes/s7b0-v12/`, **excluding `MANIFEST.md`** (detached manifest); pre-seed
    code/harness/analyzer/gates/seed-list only.
  - `MANIFEST_SHA256` = separate hash of the detached `MANIFEST.md` (hashes the manifest but is
    not inside `PROBE_TREE_SHA256`).
  - `RESULTS_TREE_SHA256` = same serialization over the RESULTS_COMMIT raw/log/CSV/report files,
    post-seed. Exclude `.git`, `target/`, `node_modules/`.
  - **Raw staging:** raw files are written to a staging directory, hashed into
    `RESULTS_TREE_SHA256`, then moved/committed; per-seed headers cite `PROBE_TREE_SHA256` and
    `MANIFEST_SHA256` (not `RESULTS_TREE_SHA256`) so the header is stable before results exist.
- `PROTECTION_DECISION_SHA256`: JSON with mode, thresholds, calibration raw hashes, analyzer
  hash, decision time; frozen before selection.
- `BASELINE_SHA256`: 7301–7500 per-seed counts + counts-print patch hash + command + UTC.
- `GATE_SELFTEST_SHA256`, `ANALYZER_SHA256`, `GATES_SHA256`, `SEEDS_SHA256`,
  `CANDIDATES_SHA256`, `RUNTIME_BUDGET_SHA256`.
- **Index bases frozen:** `phase` = segment-start post-decision `in_window`; `entry_index` =
  1-based count of distance/ticks predicate checks; `first_cap_index` = 1-based decision index
  of the first `cap_reached` decision; `decision_idx` 1-based; `drive_id` per seed. `post-
  segment ball = post-separation carrier`; `entry/window` zero-RNG checks separate from movement.
- No `new_beats`/`old_beats` or other undefined count terms are used; all counts are per-seed
  raw/CSV fields with the bases above.
- Base ambiguity fix: engine/probe branch `a777521`; records/prereg/opinions `494eedc`;
  `1be2c3f` only pre-errata provenance. Every artifact hash cites the commit it was read from.

## 13. Pre-seed self-test / mutation matrix

Synthetic JSON + forced fixtures; run before the first calibration seed; result hash in
manifest. Every mutation
must be red; a green mutation means the gate is vacuous => STOP.

| gate | passing fixture | mutation => must be red |
|---|---|---|
| G1 steady | nominal-relative `sep_dx_internal=-0.10`, `actual_dx=-0.08` => diff 0.02 green; `u>=0` | diff `-0.06` red; raw `actual_dx>=-0.05` rule (intentional stricter, must be declared) turns the green fixture red; first-decision exclusion/zero-crossing missed |
| G1 transient | `u_start<=0`, vector `D_brake`, run sum using `actual_dx - sep_dx_internal` | `|u|²` instead of `max_s(|u_s||v_s|)`; K cap reintroduced; π/2 turn; `s0` run bound; per-decision below `-D_rev`; heading not atan2; last u_post<0; high-lateral class absent; `sep_dx_internal=null` accepted via 0.40/0.80 or endpoint diff (must STOP) |
| G2 | `abs(sep_dx_internal)<=0.80` + `sep_dx_internal == actual-planned`; method (a) direct `prioritized_budget_delta` nonzero-s unit + 5-substep, or (b) opposing pair pushes net-zero separation with nonzero per-pair s | `sep_dx_internal` omits propagation/reallocation; pure zero-separation/no-s fixture used (unsatisfiable); `sep_dx_internal=null` accepted via 0.80 primary; one-sided `<=0.80`; `sep_dx_endpoint` used as gate; `+0.05`; last-approach excluded; raw 1.372/1.801 claimed pass |
| G2 last | last-approach at nominal bound | global 2.90 band; V²/(2A_BRAKE) not 1.953; +0.05; separate band looser than v6 |
| G3 clean | clean sample; first/last/cap/high-start excluded; p99=1.051 | include first; include braking; drop first-cap wrongly; include high-start; p99=1.053; separation push included; n=9 |
| G4 | ref entry 3, actual 4, same eps; `backward_push_sum`/reference-entry deficit primary; distance check when speed differs | actual 10; ref reachable + exhausted; ticks-before-distance; entry eps 1e-6; net `backward_drive` used for tolerance; fixed 6 prioritized; endpoint net or single-decision +1; CARRIER_SPEED recovery assumed without distance check |
| G5a/P5b | P5a band; immediate entry | immediate branded P5a; exhaustion included; <10 floor; P5b lower bound applied |
| G6/G7 | F_M/F_R; distance-first | fixture mismatch; ticks-first |
| G8 R1 | `R1_total=raw_actual_end_y-start_y` 0.09/0.29 | 0.11/0.31; `sep_push` substituted for R1; kinematic drift report-only; post-hoc y restore; `reported_y!=raw`; pre-projection substituted |
| G8 sweep | 12 % share, endpoint 2.2, 0.5 s-interval swept 2.14, pre-share vector≠0; positive control vy=0/kin<=0.30 and 0.5 observed | skip prediction layer; 0.12→0/1; endpoint dropped; 0.1 s substep substituted for 0.5 s swept interval; post-exemption sep_push substituted for pre-share; fallback 0.5 missing; 0.5 observation forced to satisfy 0.10 (control itself) instead of overall R1; positive control uses nonzero vy; only one of 0.10/0.30 asserted |
| zero RNG | before==after (movement + entry/window) | `rng.next_u64()` inserted in planning/integration/commit/entry |
| enabled path | exactly one movement/pending beat dt=Some, main pre→post, anchor consumed, ball_post=post-carrier, motion_valid; legacy body no-op | double movement/pending beat; drop main; dt=None; double emit; anchor not consumed; stale ball; zero twice; legacy emit |
| trees | PROBE_TREE/RESULTS_TREE match | dirty tree; analyzer changed after hash; PRODUCTION_PREFIX used; per-seed header uses RESULTS_TREE |
| terminal | 200 seeds, 11 metrics, fresh baseline, same path | zero tests; <200; 0.02 without sign-off; stale 401–600 baseline; terminal path differs from selection; waiver |

## 14. Anti-vacuity floors (per-seed vs per-window)

- **Per-seed floors (STOP if failed; extension cannot fix a single seed):**
  ≥1 drive; and either ≥1 movement decision or ≥1 immediate entry.
- **Per-window floors (extend 7261–7300 once and rerun the whole window; if still failed, STOP):**
  ≥10 P5a entries, ≥10 P5b entries, ≥10 transient decisions, ≥10 steady decisions, ≥10
  reachable drives, ≥10 natural gate-8 contacts defined as **pre-exemption nonzero
  `sep_push_y_pre_exemption` / `sweep_correction_pre_share`** (not post-exemption `sep_push_y`,
  not R1 total), ≥1 cap-reaching drive for A′/C′ (B′ forced fixture report-only), ≥1
  first-decision transient, ≥1 zero-crossing transient, ≥1 high-lateral-speed reversal
  (`|vy|>=1.0` while transient), ≥1 OpenPlay and ≥1 pass-caught drive, ≥10 % drives with
  start_rem>20 m.
- A rare class absent in a single seed is allowed if the per-window floor is met; a per-seed
  floor failure is STOP, not extension-fixable. The 379d9ca table (§7.3) shows A gate-8 contact
  min 0 in one seed while the window total is 266, which is why gate-8 is window-level.
- Gate 8 under protection ON: the window must contain ≥1 decision with the 0.12 share and, if
  the fallback triggers, ≥1 with 0.5; `min_swept_separation_m` over the **0.5 s emitted-beat
  interval** must be measured; the pre-share contact vector must be nonzero (natural contact).
  If exemption ON makes gate 8 vacuous, STOP. The positive control must assert both per-decision
  0.10 and cumulative/end 0.30 R1 operators with initial `vy=0`/`kin<=0.30`; the 0.5-share
  observation is not itself required to satisfy per-decision 0.10, but the control's “overall
  R1 total” (cumulative/end 0.30) must; candidate runs keep every decision at 0.10/0.30.


## 15. Stop-lines

1. Any post-seed change to gate/population/threshold/window/candidate/analyzer/probe path/hash
   => new version + new IDs + full rerun. Carve-outs: (a) the pre-registered protection
   decision/calibration before selection; (b) a new `PROBE_COMMIT` after calibration and before
   any selection seed carrying the swept-light implementation + positive control, with
   calibration re-run on that commit; (c) the pre-registered terminal baseline 7301–7500 and
   signed 3·SE table before selection, each with its own hash. These are stage outputs, not
   “other changes”. Any other change => new version.
2. No candidate passes all hard gates => STOP; no S7b-engine/viewer work.
3. No candidate switch after selection; no fallback; no waiver.
4. Any post-hoc mask/coordinate restore/velocity zeroing to fake a gate/heading teleport =>
   STOP; `coordinate_restore_detected` or `reported_y!=raw_actual_end_y` is STOP.
5. A gate that cannot be derived from frozen physics, or whose formula remains ambiguous after
   the opinions (gate-1 vector `D_brake`, gate-3 p99, gate-4 cumulative tolerance), => STOP; do
   not seed.
6. Zero-RNG violation, `PROBE_TREE`/`MANIFEST`/`RESULTS_TREE`/analyzer/gate/hash mismatch,
   missing per-seed raw/CSV, missing ND field, `sep_dx_internal=null` at gate 1, or missing
   terminal evidence => STOP.
7. Local separation `proj>0`, `sep_inf>0`, `min<=-1e-9`, or 0.5 s-interval `min_swept<2.14`
   after the allowed exemption => STOP.
8. B′ passes gate 3 or fails in the wrong direction => STOP/investigate.
9. 401–600 used for selection/terminal/tuning, or called a blind window => STOP.
10. v5 S7b-0 carrier-only masked pass or aggregate-only data used as v12 gate evidence => STOP.
    The v5 STOP does not prove mechanism infeasibility.
11. Concurrent errata changes a used finding before freeze => update changelog/opinions; no
    freeze on stale artifacts.
12. Terminal paired metric outside its signed threshold, L3/absolute fail, zero-test guard,
    <200 seeds, stale baseline, or 0.02 without sign-off => STOP; no switch/waiver.
13. Per-seed floor failure, or per-window floor absent after 7261–7300 => STOP.
14. Default-suite red outside expected golden/pins, or production behavior change outside the
    S7b-0a refactor/S7b-0b probe scope => STOP.
15. S7b-0a identity failure, or S7b-0b instrumentation/probe failure => STOP; no silent C′
    upgrade.
16. Terminal path differs from the selection shared segment/candidate injection, or the
    path-identity test fails => STOP.
17. Protection ON without a legacy swept-light implementation + positive control that is
    either in the initial PROBE_COMMIT (before calibration) or in a new PROBE_COMMIT after
    calibration and before selection (stop-line 1 carve-out, calibration re-run) => STOP.

## 16. Frozen from v5 / retained physical populations / invalidated

### 16.1 Frozen from v5 (carried forward)

Base/rollback `a777521`; S7b-engine mechanism contract §3.1–§3.9 except the v12 probe-path
clarifications; candidate target/precision/ENTRY_TOL physics as A′/C′/B′; `planned_step_end_m`/
`planned_end_m` split; constants; known-red 7 paired-only; non-known-red 3 absolute+paired; L3
`[0.80,0.91]`+paired; no waiver; no candidate switch; no S6 claim; no sync/archive; no new
L1/ratchet/benchmark/golden v12/`MODEL_VERSION`; A-window proj=0/sep_inf=0/min>-1e-9/cap
3/0/0/0/0; L2 `n_legacy_beats==0`; p16/P29; viewer strict dt/wiring/`?v=`; long-gate budgets;
decision-only in-situ RNG reference + prefix gate; expiry tail OD-1=A; segment-start phase;
v5 OD-3/OD-4/OD-5.

### 16.2 Retained physical population insights (re-frozen a priori in v12)

The v5 addendum's **post-seed application** is invalid, but its physical insights are retained
and re-derived as **pre-seed v12 definitions**:

- gate 3 braking/last-approach exclusion (v12 §8.3);
- gate 5 immediate-entry split into P5b (v12 §8.5);
- gate 4 `ticks==0 && !entry_by_distance` (v12 §8.4);
- gate 1 velocity-based reversal bound (v12 §8.1);
- gate 2 last-approach handling (v12 §8.2).

This resolves the v6 contradiction: the physical populations are not invalidated; only their
retroactive, post-seed application is.

### 16.3 Invalidated for v12 evidence

1. v7 draft/its gates; v6 draft; v5 S7b-0 strict execution and executed gate table.
2. Post-seed **application** of addendum A2/A3/A4, the mask, PROXY calibration, and the
   carrier-only measurement path; v5 IDs A/B/C; 401–420/401–440 selection; 20-seed paired
   values; p95 selection; missing terminal test.
3. v5 calibration numbers 1.448185/4.167817 vs 1.374/3.94; the “predicted operator” label.
4. Any inference that the v5 STOP proves mechanism infeasibility.
5. v5 known-red readings as an `a777521` baseline; use a fresh baseline.
6. v5 gate-1 heading-error exemption, gate-2 +0.05, gate-5 +0.05, gate-8 mask, R16 hard
   reachability, v5 M/R candidate gates.
7. Aggregate-only raw JSON as per-seed evidence; `s7b0_401_600_paired_selection_gate` as a
   selection gate; 401–600 as a blind window.
8. `1be2c3f` as the errata artifact base; `PRODUCTION_PREFIX_SHA256` as an unprovable raw
   prefix; `INJECTION_SHA256` as a patch hash.
9. v7 gate-4 single-decision +1; v7 `EPS_SEP_X=0.80` as the primary gate-2 bound; v7 `K_REV=5`;
   v7 pre-projection `pred_y` used as R1; v7 split-only gate 8; v7 600-seed fallback; v7
   `RUN_TREE_SHA256` conflating pre-seed code and post-seed results.
10. v8 gate-1 0.40 fallback; v8 `sep_dx` as separation push only; v8 gate-4 fixed 6 primary;
    v8 gate-8 0.1 s substep `min_swept` and post-exemption natural contact; v8 initial-freeze
    bundling of protection/baseline/threshold; v8 2.8·SE MDE / one-SE power text; v8 positive
    control inside the scan tree.
11. v9/v10 `sep_dx_internal` as separation push + immediate shrink only; v9/v10 one-sided
    `sep_dx_internal <= EPS`; v9/v10 gate-4 net `backward_drive` tolerance.

## 17. Runtime budget (including 200-seed terminal)

- S7b-0a identity: 8 S3C full streams + seed42/300 s + seed401; existing long-test budget;
  measure before run; identity is a gate, not a timebox waiver.
- S7b-0b pilot: one calibration/selection seed to measure all-player segment cost; then
  calibration 20 + selection 40 + B′ 40; budget from the pilot, with a hard timebox set in the
  manifest. No gate changes if the budget is exceeded; STOP/report.
- Terminal baseline 7301–7500: ~986 s for 200 seeds measured for 401–600 at `a777521`
  [P1: `logs/baseline_l1_401_600.log`]; budget ~17 min plus parse.
- Terminal candidate 7301–7500: 200 seeds on the all-player path; pilot one seed and extrapolate.
  If projected >6 h, STOP/coordinator before the terminal run; no truncation of seeds.
- Staged order budget: initial freeze + S7b-0a identity; calibration 20; terminal baseline 200
  (~17 min); threshold sign-off; selection 40 + B′ 40; terminal candidate 200. No
  candidate-selection seed before the earlier stages.
- Total v12 expected: under one working day of machine time if the pilot is ~1–2 min/seed; hours
  if slower. No long test is run in this draft.

## 18. Residual risks

1. **All-active separation / gate 8 (highest):** 379d9ca shows large pre-projection lateral and
   negative margins; R1 is ND because the legacy commit wrote x-only actual y. The legacy
   swept-light exemption may not restore R1 total + endpoint/swept invariants. If not, STOP; no
   coordinate restore.
2. **S7b-0a identity/mode:** any bit mismatch or Off/Probe call-site ambiguity blocks the probe.
   Identity is the first gate, not a formality.
3. **Gate 1/3 derivation:** gate-1 vector `D_brake`/no K/run-bound and gate-3 p99=1.052 may be
   challenged; if rejected, STOP/re-derive before seeds.
4. **Power/sign-off:** 0.02 at 200 seeds is indefensible; if the coordinator does not sign the
   3·SE table, the terminal gate cannot run.
5. **Freshness:** 7301–7500 may have an undiscovered seed use; scan/sign-off failure => STOP, no
   fallback.
6. **Runtime:** all-player 200-seed terminal may exceed 6h; budget/STOP, no truncation.
7. **Fixed-order selection:** both pass => A′ regardless of diagnostics; declared, V12-D1.
8. **Concurrent errata:** any new correction before freeze requires changelog/opinion rerun.

## 19. Number provenance

| number | label | source |
|---|---|---|
| `A_BRAKE=6.4`, `V_REVERSE=0.5`, `MAX_TURN_RATE=4.0`, `A_MAX=8.0`, `V_MAX=9.5`, `SIM_DT=0.1`, `DECISION_DT=0.5`, `CARRIER_SPEED_MS=5.0`, `SHOT_DRIVE_MAX_TICKS=16`, `ARRIVE_RADIUS_M=1.0`, `PRECISION=0.25`, `SAME_TEAM_MIN_DIST_M=2.2`, `SAME_TEAM_SWEPT_MIN_M=2.14`, `SWEPT_LIGHT_SHARE=0.12` | [P1] | `motion.rs`, `lib.rs` constants |
| `D_turn=0.392699`, `D_brake=max_s(|u_s||v_s|)/(2A_BRAKE)`, no `K_REV`, `EPS_SEP_X=0.80` two-sided gate-2 budget, `sep_dx_internal = predicted_precommit_x - planned_end_x` vs `sep_dx_endpoint` diagnostic, `backward_push_sum`/reference-entry deficit primary, `p99=1.052`, `V²/(2A_BRAKE)=1.953` | [P3] | v12 derivations from [P1]; all-active max 0.738 [P2] |
| v5 prereg `8d720afc…`; S7b-0 report `c4197a1e…`, manifest `39c4a7b9…`, addendum `61d959a4…`, STOP note `ce53951c…` | [P1] | `494eedc`; pre-errata `1be2c3f` report `f7c86237…` |
| 379d9ca A/C/B log hashes `bda28416…/e4a98591…/f0d31948…`; class-frequency table | [P1] | `git show 379d9ca:...logs/...` |
| 379d9ca v12-recomputation table | [P1 provisional] | derived in this draft from the logs; ND cells are S7b-0b |
| Null/power: 92.4 % family-wise at 0.02; 2.4 % at 3·SE; 0.02 below 2SE for 9/11, below 1SE only far saved/far off/L3; MDE80 at 3SE = 3.84·SE | [P1 recomputable] | 2000-bootstrap on `baseline/s7a_401_600_counts.json`, seed `20261214` |
| baseline 401–600 runtime `986.08s`; S7b-0 20-seed A `52.48s` | [P1] | `logs/baseline_l1_401_600.log`, `logs/candidate_A_401_420.log` |
| v12 raw/CSV/gate/hash values | [P4] | filled after freeze/measurement |

## 20. DoD (v12 S7b-0)

1. Gate-physics lens re-review returns; V12-D2…V12-D4 resolved or revised/re-opinioned; no
   unresolved gate formula. Process/probe lenses carry v11 PASS (structure unchanged).
2. S7b-0a committed, reviewed, identity tests all green; default build event stream equals
   `a777521`; no default behavior change.
3. Initial freeze committed/hashed before calibration; PROBE/RESULTS commits separate;
   PROBE_TREE/MANIFEST/analyzer/gate/self-test/seed-list/freshness/opinions hashes recorded.
   Protection, fresh baseline, and threshold table are separate stage-gate hashes, not initial
   freeze.
4. Calibration 7201–7220 with A′/C′, no PROXY, protection signed; no candidate-selection seed
   before the staged prerequisites.
5. Selection 7221–7260 (+extension 7261–7300 only on per-window floor) on A′/C′/B′; per-seed
   raw/CSV; all hard gates; B′ fails gate 3; floors met.
6. Fixed-order selection; both pass => A′; probe/instrumentation failure => STOP; no silent C′.
7. Terminal 7301–7500 only for the selected candidate; fresh baseline; signed threshold table;
   11 metrics; L3/known-red rules; no waiver; 401–600 report-only; terminal uses the same
   shared segment/candidate injection as selection (path-identity test).
8. Evidence under `notes/probes/s7b0-v12/`; `/tmp` not evidence; v5 masked/carrier-only pass not
   cited; no claim that the v5 STOP proves infeasibility.
9. If selected and terminal pass: hand off to S7b-engine with the v12 manifest, S7b-0a identity,
   production path, and frozen probe→mechanism mapping; mechanism/re-anchor/viewer remain v5
   §0.2/§5.

## 21. Independent opinions and open decisions (V12-D1…V12-D5)

### 21.1 Opinions (gate-physics lens, zero-context re-review)

v11 process is FREEZE-READY and v11 probe is PROBE-READY. v12 changes only gate physics plus
the named docs; unless this file changes process/probe structure (it does not), **only the
gate-physics lens needs re-review**. The gate-physics opinion reads v12, v5, the S7b-0
errata/STOP note, the 379d9ca logs, and this changelog; it tries to falsify, no edits; returns
ACCEPT/REJECT + reasons. Lenses:

- **O1 — gate physics (re-review):** G1 vector `D_brake`/no K/`actual-sep_internal`; G2
  `sep_dx_internal = predicted_precommit_x - planned_end_x`, two-sided `abs<=0.80`, endpoint
  consistency only; G3 high-start/p99=1.052/first-cap; G4 `backward_push_sum`/reference-entry
  deficit + distance check; G8 raw-actual R1 + 12 %/0.5 sweep + positive control.
- **O2 — probe fidelity/evidence:** v11 PROBE-READY, carried; not re-run (v12 does not change
  probe structure).
- **O3 — process/selection/power:** v11 FREEZE-READY, carried; not re-run (v12 does not change
  process structure).

### 21.2 Open decisions

- **V12-D1 (selection):** fixed A′→C′; both pass => A′ regardless of diagnostics; confirm no
  hidden C′ upgrade on probe failure.
- **V12-D2 (gate 1):** confirm `D_turn=π` (0.393), `D_brake=max_s(|u_s||v_s|)/(2A)`, `K_REV`
  deleted, zero-crossing/first-decision transient, run bound `sum(actual_dx-sep_dx_internal)`,
  heading bit-replay hard/report-only rate, last u_post>=0, high-lateral reversal floor,
  `sep_dx_internal=null` STOP (no 0.40/0.80/endpoint substitution).
- **V12-D3 (gates 2/3/4):** confirm `sep_dx_internal = predicted_precommit_x - planned_end_x`
  vs `sep_dx_endpoint` (diagnostic); gate 2 (a) `abs(internal)<=0.80`, (b) endpoint ==
  internal+1e-6; zero-separation/early-substep/full-5 fixture; gate 3 high-start/p99=1.052/
  first-cap; gate 4 `backward_push_sum`/reference-entry deficit + distance check / dynamic
  fallback, not net `backward_drive`.
- **V12-D4 (gate 8/sweep):** confirm `R1_total=raw_actual_end_y-start_y` 0.10/0.30; legacy
  12 %/0.5 share; endpoint 2.2 + 0.5 s-interval swept 2.14 + min_swept; pre-share contact;
  positive control vy=0/kin<=0.30, both 0.10/0.30 operators; “overall R1 total” = cumulative/end
  0.30; only the synthetic 0.5 observation may exceed per-decision 0.10, candidate runs keep
  every decision 0.10/0.30; post-exemption STOP on R1 total; no coordinate restore/skip.
- **V12-D5 (power/windows):** confirm 7301–7500 fresh terminal, 200-seed 3·SE threshold table +
  coordinator sign-off of the S7-prereg §4.3(7) revision/sensitivity loss; fresh SE>1.25× proxy
  STOP; no 600-seed fallback; no fallback to 401–600; no 0.02 run.

### 21.3 Items that cannot be solved inside v12 (STOP/redesign)

- If the fresh 7301–7500 baseline SE exceeds the proxy by >1.25× => STOP; do not run the
  terminal gate and do not sign a recomputed table inside v12 (a new prereg is required).
- If S7b-0a identity fails or the legacy swept-light continuous implementation cannot preserve
  endpoint/swept invariants => STOP/redesign; do not reintroduce a mask.
- If gate-1/3/4 formulas are rejected by the opinions and no dimensionally consistent
  re-derivation is agreed => STOP; do not seed.
- If 7301–7500 freshness scan finds a seed use => STOP; no fallback to 401–600.
- If the all-player 200-seed terminal pilot projects >6 h => STOP/coordinator; no seed
  truncation.

## 22. Freeze durability and staged ordering

### 22.1 Initial freeze (no protection/baseline/threshold yet)

At initial freeze, in the repo (not just `/tmp`):

1. Commit v12 as `openspec/changes/p1-motion-integration/notes/s7b-prereg-v12.md`; hash.
2. Update the v5 prereg **header only** with a pointer to v12 + the errata/STOP note; v5 gate
   text untouched.
3. Add/update tasks **6.33** (v5 STOP/errata pointer) and **6.34** (v12 S7b-0a → S7b-0b
   calibration → protection → terminal baseline → thresholds → selection → terminal candidate →
   S7b-engine; v12 path), not checked until verified.
4. Store the **gate-physics re-review** and initial coordinator sign-off under
   `notes/probes/s7b0-v12/opinions/` and `notes/s7b-v12-signoff.md`; hash them. Process/probe
   v11 PASS is carried; no re-review unless v12 changed their structure (it did not).
5. Store the **freshness scan** output/hash (including every control flag), S7b-0a
   identity/review evidence, clean `PROBE_TREE_SHA256`, detached `MANIFEST_SHA256`, seed lists,
   gate self-test, and the frozen decision rules/seed lists. The **initial PROBE_COMMIT** freezes
   S7b-0a+0b code/harness/analyzer/gates/seed-list; calibration uses this initial commit.
   `PROTECTION_DECISION` is a separate calibration-stage artifact, not an initial-freeze hash.
6. No protection sign-off, no fresh 7301–7500 baseline, and no threshold sign-off are part of
   initial freeze; they are stage gates below.

**Initial freeze = 1–6.** No calibration seed runs before it.

### 22.2 Stage gates (in order)

1. **Calibration:** seeds 7201–7220; uses the **initial PROBE_COMMIT**; `PROTECTION_DECISION`.
   Only if protection ON and the swept-light implementation/positive control is not in the
   initial commit is a **new carve-out PROBE_COMMIT created after calibration**. In that case the
   **pre-carve-out calibration run is provenance only**; the protection decision uses **only the
   re-run** on the new PROBE_COMMIT. Both commits are hashed/reviewed; no candidate-selection
   seed before the new commit.
2. **Protection sign-off:** coordinator signs protection mode + the re-run calibration evidence;
   no candidate-selection seed before it. This is not part of initial freeze.
3. **Terminal baseline:** a777521 per-seed counts on 7301–7500; fresh SE; stop on SE>1.25×
   proxy or freshness failure. This is not part of initial freeze.
4. **Threshold sign-off:** coordinator signs the final 3·SE table + S7-prereg §4.3(7) revision
   and sensitivity loss; no 0.02 run, no 600 fallback. This is not part of initial freeze.
5. **Selection:** seeds 7221–7260 (extension only on per-window floor); fixed A′→C′.
6. **Terminal candidate:** 7301–7500, selected candidate only, same shared path.

**No candidate-selection seed** runs before initial freeze, S7b-0a identity, calibration,
protection sign-off, terminal baseline, and threshold sign-off. Any change after a
candidate-selection seed is a new version/IDs/full rerun. If any item is missing, STOP.

**This file is a draft. It is not frozen and must not be cited as frozen.**
