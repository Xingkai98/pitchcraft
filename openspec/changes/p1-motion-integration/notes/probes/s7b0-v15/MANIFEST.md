# S7b-0c v15.1 probe freeze MANIFEST (detached; v15.1 §7.1/§9/§14.2)

- Date: 2026-12-14 (Asia/Shanghai; storage UTC 2026-12-14).
- Design-freeze authority: `notes/s7b-prereg-v15.1.md`
  (sha256 `a6f936623e0529c83fa11745d0dd81905ac0e3dfed2512d9012e24bcf504abcb`),
  changelog `29e265e3…`, designer sign-off `f8a3545d…`.
  The in-file DRAFT header is superseded by the sign-off; see
  `notes/s7b-prereg-v15.1-freeze-errata.md`
  (sha256 `e2874dd8402a1d440729c6f92cbe1ff9594cd16f79b0da4ec8378f4b6a87aae6`).
  Design-freeze commit (`V13_FREEZE_COMMIT`): `d16b867`.
- Code/records base: `a12daec` (records) / `5ee42ee` (engine); engine behavior
  rollback base `a777521`; v12 frozen records `fcd1e88`. `main` `8dc5057` is not
  a v15 base (does not contain `a12daec`).
- This probe is **fresh v15**; it does not patch, merge, build, or rerun the
  invalidated v12/v13 probe (`notes/probes/s7b0-v12/harness/` is record-only).

## PROBE_COMMIT / tree hashes

- `PROBE_COMMIT` = `V13_PROBE_COMMIT` =
  `7c8c7ce72ccbc3a11bb8baf27c1be226c3b97acf` (`7c8c7ce`; clean tree).
- `PROBE_TREE_SHA256` =
  `391ac6ae174028e00f608755c1163ff17e966be652cca56f4852d32ac1e7a14b`
  over 167 files: sorted `relative_path \0 sha256(file) \n` at `PROBE_COMMIT`
  under `engine/` and `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/`,
  excluding `MANIFEST.md`, `FREEZE.json`, and `PROBE_TREE_SHA256.txt`;
  reproducible with `run/probe_tree_hash.py --root . --commit 7c8c7ce…`.
- `MANIFEST_SHA256` = **separate**, recorded in
  `notes/s7b0c-probe-freeze.md` (detached manifest).
- `FREEZE_COMMIT` = the commit containing this manifest, `FREEZE.json`, and the
  freeze record only (immediately after `PROBE_COMMIT`; no seed ran between
  them).

## Design / prereg hashes

| item | sha256 |
|---|---|
| `notes/s7b-prereg-v15.1.md` (`PREREG_V15_SHA256`; bytes unchanged) | `a6f936623e0529c83fa11745d0dd81905ac0e3dfed2512d9012e24bcf504abcb` |
| `notes/s7b-prereg-v15.1-changelog.md` (`CHANGELOG_V15_SHA256`) | `29e265e3c4ba967035706318e6436f271135c292c7302b67f7642df096912bf1` |
| `notes/s7b-prereg-v15.1-signoff.md` (`SIGNOFF_V15_SHA256`) | `f8a3545db542a2924cf4e23d42c34f5cab39ba6adebacc56c9ccd889691de12a` |
| `notes/s7b-prereg-v15.1-freeze-errata.md` (`ERRATA_SHA256`; DRAFT header superseded by sign-off) | `e2874dd8402a1d440729c6f92cbe1ff9594cd16f79b0da4ec8378f4b6a87aae6` |
| `OPINIONS_V15_SHA256` | **`WAIVED_P2`** — three lens outputs are external session artifacts [P2]; sign-off records verdicts and no in-repo hash exists. |

## Frozen artifacts (all at `PROBE_COMMIT`; paths under
`openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/`)

| artifact | sha256 |
|---|---|
| `run/seed_lists.json` (`SEEDS_SHA256`) | `4689de7b71e58c59701efebc74cd4e26984043f5b785b02ac24e2677c261b531` |
| `run/candidates.json` (`CANDIDATES_SHA256`) | `a6ae3a6c32ae8b0ebdde78a754a9f6ac40e077c7fcbbabfd418e1bfc771d133f` |
| `run/schema.json` (`SCHEMA_SHA256`) | `40c766a581c56fe30761949598ad8d506302cb4c624866d278357f0f67257801` |
| `run/analyze_s7b0c.py` (`ANALYZER_SHA256` = `GATES_SHA256`) | `752e78ffe7a3e313fdd96010930f6c46ebc04de4b2fa2e2955bcc02ae0941a1f` |
| `run/selftest_s7b0c.py` (`GATE_SELFTEST_SHA256`) | `bd1c786443b3fdab1d8791d3bb174c7117384dbd3cdf2b40b9848d5fbe443f6e` |
| `run/SELFTEST_RESULT.json` (`SELFTEST_RESULT_SHA256`) | `36d9a544edc7f20c0aafb04b91b0815a552e7490493aa271d778ab4b682ae426` |
| `run/build_raw.py` (`BUILD_RAW_SHA256`) | `6931195b7117f3c53bce1766e9e2ae422d070ddcdddfa981790e985d2306527f` |
| `run/run_stage.sh` (`RUN_STAGE_SHA256`) | `9903295d680d7056415681b501b43a9e8803baef091b3d4864c17e22cf60e99a` |
| `run/seed_context_scan.py` (`SCAN_SCRIPT_SHA256`) | `860800035119dda47c371a6b23598a2c65284ec3b675d4973bc694c360d8898b` |
| `run/DEFINITION_PATHS.json` (`DEFINITION_PATHS_SHA256`) | `50ccecc9924958eaa1152a67254a98917b67e4c2e9a7033e0cd0a834a12c2761` |
| `run/NEGATIVE_CONTROLS.json` (`NEGATIVE_CONTROLS_SHA256`) | `650f4bb197c71823e5ad50a6ee175670cbd17a5d87ff082a3037075c2b9d0198` |
| `run/FRESHNESS_SCAN.txt` (`FRESHNESS_V15_SHA256`) | `c9047abe928e380137410d3c14c46562ba02a4b8db1e8a2683f94eef59d6b2cf` |
| `run/INDEPENDENT_SCAN.txt` (`INDEPENDENT_SCAN_SHA256`) | `eece4d285c0f3bfc0cb2c86de3a0d68676dd870c9edab4696b31794cdf839620` |
| `run/PATH_IDENTITY.json` (`PATH_IDENTITY_SHA256`) | `1ceffe92453eb44b510d6432f29aed5ff2cb9d2cc5c4003adcd25b349437c2c1` |
| `run/runtime_budget.json` (`RUNTIME_BUDGET_SHA256`) | `25e43b1abb6d3e5073c910322e201bcedfcc64e92296523714864e6fae815a9d` |
| `run/default_build_stream.json` (`DEFAULT_BUILD_STREAM_SHA256`) | `ca4d886ceca7998b8a0f1b149e0c3580e30c5f79bf1a81b916f4148e83512837` |
| `run/IDENTITY_EVIDENCE.txt` (`IDENTITY_EVIDENCE_SHA256`) | `08e1fcff353fc9d565db9fef06d587636c9c791e8a01f40a09f1720c86a7d8d8` |

## Engine / hook hashes (at `PROBE_COMMIT`)

| item | sha256 |
|---|---|
| `engine/src/s7b0c_probe.rs` (`PROBE_HOOK_SHA256`) | `6fa97f5525b4b8c37f333387f0399d72c63a27017a1272378e23423d25bca256` |
| `engine/src/motion.rs` (`MOTION_PROBE_SHA256`) | `979ac7a803fdb38baa1a65a436d69767e768148a4cd36a5a799af27a582e9a90` |
| `engine/src/lib.rs` (`LIB_PROBE_SHA256`) | `8a7fd78926a2b8d646aa46d7ecd2ef95f153ec2a48c6fe0c6785edf1aef27bc2` |

All probe additions in `lib.rs`/`motion.rs` are inside `S7B0C_TEST_ONLY` marker
spans (or the existing `S7B0A_TEST_ONLY` span for the extra `MotionProbe`
field); the frozen marker-strip reproduces the S7b-0a stripped-source hash
`9f7c0753…`. Production `ShotSetupMode::Off` defaults and the event stream are
unchanged.

## v15.1 gate implementation pins (review BLOCK fixes)

- **G3 operator**: `planned_dx / (CARRIER_SPEED_MS*DECISION_DT)` = `planned_dx/2.5`
  with first-movement / first-cap (`cap_reached`) / high-start / exhaustion
  exclusions. v12 raw proxy recomputation (no align exclusion, band 4.203125):
  A′ n=147 median=1.000 p10=1.000 p99=1.000; C′ n=210 median=1.000
  p10=0.973668 p99=1.000. B″ negative control at ratio 0.741 fails G3.
- **P5b**: `!movement && entry && !exhausted`; no movement endpoint, so
  end shot-y=0 and no STOP. G8.1/G8.2/G8.5 end gates apply only to completed
  drives.
- **S1**: signed vector projection of the teammate clip remainder on `u_c`
  (no division by `u_c.y`; `u_c.y=0` is safe), carrier cap enforced on the
  net applied correction (not per-iteration sums), projection cap cannot set a
  false `cap_violation`, `pair_post_m` is compared with `pair_trigger_m` and
  recorded; `pair_infeasible` only on hard (<2.2 m) or material unabsorbed
  residual. u_c.y<0 / u_c.y=0 / multi-substep fixtures assert no false STOP.
- **Window**: `emit_shot_window_beat` is suppressed during the Probe window
  decision; hold/expiry cannot write a pending beat or merge with the shared
  beat. Direct suppression + Window shared-segment tests.
- **G8.6**: endpoint >=2.2, 0.5 s swept >=2.14, projection_triggers=0,
  constraint_infeasible_count=0, min margin >-1e-9; `sep_dx_internal_recorded`
  false is null/STOP. Real gate-function selftest fixtures.
- **Floors/stage**: calibration floors STOP; 11 Rust floor checks (P5a/P5b,
  transient/steady, reachable, contacts, cap, first-transient, open_play,
  pass_caught, long_rem); v12 transient classification (`u_start<=0`);
  0.12/carrier-pair floors are window aggregates, not per-seed; 6880 is its own
  sentinel stratum; extension pooled x2 enforced; pilot G1/G2/G4/G5 report-only,
  calibration diagnostics-only, selection hard.
- **G1/G2/G4/G5**: vector D_brake/transient run-sum/heading bit-replay/no-K_REV,
  last-movement-only `u_post>=0`; G2 `sep_dx_internal == actual_dx-planned_dx`
  consistency; G4 index/ticks/distance; G5 P5a/P5b bands and floors.
- **Evidence/runner**: raw per-seed header cites runtime PROBE_COMMIT/PROBE_TREE/
  MANIFEST; `run_stage.sh` has `set -o pipefail`, clean-tree/HEAD/tree guards,
  frozen seed-window/count/candidate checks, and cargo failure is not masked by
  `tee`.

## Second review-block fixes (round 2)

- G1 heading check uses engine `V_EPS=1e-3`; low-speed (<1e-3 m/s) heading
  differences are legal and do not STOP.
- G3 keeps exhausted-drive decisions in the population (v12 gate3_v12_raw
  semantics); only the entry/exhaustion decision itself is out of scope.
- G4 `entry_decision_index` is 1-based (`n_mov+1`); Rust/analyzer/selftest aligned.
- `movement && !has_end` is STOP evidence and stays in the movement population.
- Extension reruns 6901–6980 (selection+extension together) and must satisfy the
  pooled 80-seed floors; extension-alone analysis is rejected; strata reported
  separately.
- S1 `pair_infeasible` is per-pair (no inheritance across pairs/substeps);
  teammate/clip remainder signs are checked opposite the carrier request; pilot
  S1 failures STOP for A″/C″; unpaired `prediction_clipped` is STOP.
- Window records carry projection/sep-infeasible/endpoint/min-margin/carrier
  end-y and feed G8.5/G8.6 and end shot-y; Window projection/endpoint/carrier-y
  drift fixtures are red.
- Runner validates `sha256(MANIFEST.md)==FREEZE.json.manifest` and
  `sha256(FREEZE.json)==freeze-record FREEZE_JSON_SHA256`, and requires exactly
  one freeze-record commit after `PROBE_COMMIT` with only the manifest,
  FREEZE.json, and freeze record changed.
- Schema per_seed now records transient/steady/first-transient/cap/reachable/
  long-rem/zero-crossing/high-lateral plus missing-end/window-G8 counters;
  duplicate `entry_dist` removed from drive JSON.
- Evidence dispositions (detailed in the freeze record): F3 opinions hash is a
  formal [P2] waiver; stage results are produced in a fresh worktree and moved
  outside `PROBE_TREE` to a separate results record; runtime constants are
  labeled [P1] from in-repo logs; DEFINITION_PATHS scan status is recorded.

## Third review-block fixes (round 3)

- S1 sign gate uses the RAW carrier-y request `pre_share_vec_m[1]` (not the
  composite `carrier_y_requested_m`); seed3-pair83 no longer false-STOPs.
  The S1 merge preserves the coherent cap/clip remainder sign fields when a
  later iteration sees a zero remainder.
- Window end shot-y uses the last `segment_ran` Window endpoint, regardless of a
  later shot-clear record with no endpoint; hold 34.5 -> shot clear 0.5 > 0.30
  is red.
- B″ is G3-only in pilot/selection/extension; its G8/S1/population/floor items
  are report-only. Synthetic B fixtures cover pilot/selection scope.
- Window records carry S1 carrier aggregate, pair_infeasible, 0.12 counters and
  pairs; G8.4/S1/window floors include Window evidence; Window hold S1 fixture.

## Fourth review-block fix (round 4)

- Clip remainder is `present` only when the teammate applied its requested y
  direction with smaller magnitude (true lost correction). Gauss-Seidel
  over-application (applied beyond requested, including past zero) is not
  projected and writes `clip_remainder_sign=0`, `clip_remainder_present=false`.
- Merge accepts cap/clip remainder signs only from the iteration that produced
  them; over-application cannot overwrite coherent signs.
- Canonical sign baseline is the raw carrier request `pre_share_vec_m[1]`
  (pair record, Rust tests, analyzer). `carrier_y_requested_m` is accounting
  only, never a sign baseline.
- Fixtures: seed3 pair82/89 and seed2 pair61 over-application clean pass;
  projection without `clip_remainder_present` red; material wrong-sign lost
  remainder red; cap-merge and over-application merge tests.

## Seed windows (frozen; v15.1 §6.1/§7.1)

- Pilot: **6881–6883** (1–3 adaptive; A″/C″/B″ + A1/A2/A3-alone + forced controls).
- Calibration main: **6801–6840** (40; A″/C″); sentinel **6880** (1; separate stratum).
- Selection: **6901–6940** (40; A″→C″, B″ negative control).
- Extension: **6941–6980** (40; selection only; pooled ×2 floors with 6901–6940).
- Terminal: **7001–7200** (200; selected candidate only).
- Official L1 **401–600** report-only; v12 **7201–7500** invalidated/reserved;
  **6841–6879** and **6981–7000** unused.
- **No pilot/calibration/selection/extension/terminal seed ran before this freeze.**

## Freshness scan (v15.1 §6.2)

- Main: `run/seed_context_scan.py`; tracked+untracked incl. `.scratch/notes`;
  excludes `.git`, `target`, `node_modules`.
  `FILES_SCANNED=2400`, `HITS_USE=0`, `HITS_DEFINITION=112`,
  `HITS_SOURCE_RANGE=12`, `CONTROLS_OK=true`, `FRESHNESS_OK=true`.
- Independent: `run/independent_scan.sh` (grep -P, second implementation):
  `FILES_SCANNED=2401`, `INDEPENDENT_USE=0`, `INDEPENDENT_OK=true`.
- Positive controls 6/6 found; negative controls (decimal/long-id/coordinate/
  other-window) absent; source-range controls classify `SOURCE_RANGE`, not `USE`.

## Pre-seed self-test / identity

- Python gate self-test: **133 assertions, 0 errors** (`SELFTEST_RESULT.json`),
  including exact v12 proxy recomputation and real gate calls.
- Rust probe self-test/mutations: **26 passed, 0 failed**; 5 stage tests ignored.
- S7b-0a identity: **22/22 passed**; default Off stream equals `a777521` on
  8 S3C seeds + seed42/300 s + seed401/5400 s (`IDENTITY_EVIDENCE.txt`,
  `run/default_build_stream.json`).
- `cargo check --lib` PASS; source guard: all 4 production `start_shot_setup`
  call sites have exactly one adjacent `on_drive_start` hook; the 2 test-only
  fixtures (a12daec lines 32484/32491) are unhooked and manifest-listed.
- PATH_IDENTITY: all stages call `run_window` → the same
  `match_events_with_probe` → scheduler ShotSetup arm → shared
  `integrate_shot_setup_segment`; only seed window and candidate differ.

## Stage-gate status

- This is the **probe freeze**, not the pilot/calibration/sign-off/baseline/
  threshold/selection/terminal gate. Pilot 6881–6883 is allowed only after the
  coordinator signs this probe freeze; selection/terminal remain forbidden
  until pilot, calibration, separation sign-off, terminal baseline, and
  threshold sign-off complete. No probe-only rerun.

## Fifth freeze correction (round 5: DEFINITION_PATHS scan hash)

- `run/DEFINITION_PATHS.json` had a stale self-referential entry for
  `run/FRESHNESS_SCAN.txt` (`a1751830…`) from the pre-final scan. It was
  regenerated after the final `FRESHNESS_SCAN.txt` (`c9047abe…`); all 32
  entries now match the bytes at `PROBE_COMMIT`. The other 31 entries are
  unchanged (`DEFINITION_PATHS_SHA256 = 50ccecc9…`).
- No code, mechanism, gate, threshold, population, window, or candidate
  changed; no stage seed ran.

## Residual risk (recorded; not a gate change)

- The short self-test fixtures at seeds 1/3 contain a real predicted hard
  carrier-pair infeasibility (`pair_post_m < 2.2 m`); the analyzer correctly
  returns an S1 STOP for those fixtures. They are self-test inputs, not stage
  seeds. If the same hard infeasibility recurs in pilot, it is a mechanism STOP
  for A″/C″ (do not weaken or reclassify).
