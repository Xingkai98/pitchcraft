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
  `08e6a2e2f388b48d14ed060ba0078b02d644a6f7` (`08e6a2e`; clean tree).
- `PROBE_TREE_SHA256` =
  `6035a948663929b76349cc907d618f60f70ad6fd0d3f13e50cf71b820893d38a`
  over 167 files: sorted `relative_path \0 sha256(file) \n` at `PROBE_COMMIT`
  under `engine/` and `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/`,
  excluding `MANIFEST.md`, `FREEZE.json`, and `PROBE_TREE_SHA256.txt`;
  reproducible with `run/probe_tree_hash.py --root . --commit 08e6a2e…`.
- `MANIFEST_SHA256` = **separate**, recorded in
  `notes/s7b0c-probe-freeze.md` (detached manifest).
- `FREEZE_COMMIT` = the commit containing this manifest, `FREEZE.json`, the
  freeze record, and the v15.1 freeze errata (immediately after `PROBE_COMMIT`;
  no seed ran between them).

## Design / prereg hashes

| item | sha256 |
|---|---|
| `notes/s7b-prereg-v15.1.md` (`PREREG_V15_SHA256`; bytes unchanged) | `a6f936623e0529c83fa11745d0dd81905ac0e3dfed2512d9012e24bcf504abcb` |
| `notes/s7b-prereg-v15.1-changelog.md` (`CHANGELOG_V15_SHA256`) | `29e265e3c4ba967035706318e6436f271135c292c7302b67f7642df096912bf1` |
| `notes/s7b-prereg-v15.1-signoff.md` (`SIGNOFF_V15_SHA256`) | `f8a3545db542a2924cf4e23d42c34f5cab39ba6adebacc56c9ccd889691de12a` |

## Frozen artifacts (all at `PROBE_COMMIT`; paths under
`openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/`)

| artifact | sha256 |
|---|---|
| `run/seed_lists.json` (`SEEDS_SHA256`) | `4689de7b71e58c59701efebc74cd4e26984043f5b785b02ac24e2677c261b531` |
| `run/candidates.json` (`CANDIDATES_SHA256`) | `a6ae3a6c32ae8b0ebdde78a754a9f6ac40e077c7fcbbabfd418e1bfc771d133f` |
| `run/schema.json` (`SCHEMA_SHA256`) | `3a700fa3a7f8cbdeb1855a69c6d1e8dee5f4dec299b1b90c26f855a12c63f70d` |
| `run/analyze_s7b0c.py` (`ANALYZER_SHA256` = `GATES_SHA256`) | `6db64cf523e8afc535a782d2eddaf16535e42cc0feeb415934521c0c2ac41068` |
| `run/selftest_s7b0c.py` (`GATE_SELFTEST_SHA256`) | `68206664f38d86e187109b3a1b7473841e455adee8d22abaa2fe238136174254` |
| `run/SELFTEST_RESULT.json` (`SELFTEST_RESULT_SHA256`) | `d9c028c84e0b53db306d485ca5242b3c8435cf3d7b53a1935cb00e003c2b2457` |
| `run/build_raw.py` (`BUILD_RAW_SHA256`) | `6931195b7117f3c53bce1766e9e2ae422d070ddcdddfa981790e985d2306527f` |
| `run/run_stage.sh` (`RUN_STAGE_SHA256`) | `45a495ff6829deb32064ce320c98f82ea4e19f2351365d983b110ebed00b8d09` |
| `run/seed_context_scan.py` (`SCAN_SCRIPT_SHA256`) | `860800035119dda47c371a6b23598a2c65284ec3b675d4973bc694c360d8898b` |
| `run/DEFINITION_PATHS.json` (`DEFINITION_PATHS_SHA256`) | `766a271339c7da366a5e12745a53a4b5d73f36eccf792929249331c8cbcea5c5` |
| `run/NEGATIVE_CONTROLS.json` (`NEGATIVE_CONTROLS_SHA256`) | `650f4bb197c71823e5ad50a6ee175670cbd17a5d87ff082a3037075c2b9d0198` |
| `run/FRESHNESS_SCAN.txt` (`FRESHNESS_V15_SHA256`) | `54541544104f675b07d932c6c455b7b600e1b094943e6ae60a1c0a9fee9139d0` |
| `run/INDEPENDENT_SCAN.txt` (`INDEPENDENT_SCAN_SHA256`) | `cf7a053a39a3fa8663e01feb12ef6667d9d32dfffaa5b4bb0484fd0f0096c8e8` |
| `run/PATH_IDENTITY.json` (`PATH_IDENTITY_SHA256`) | `1ceffe92453eb44b510d6432f29aed5ff2cb9d2cc5c4003adcd25b349437c2c1` |
| `run/runtime_budget.json` (`RUNTIME_BUDGET_SHA256`) | `4cecc74c0b051bc1c33b27f95d9c7671bca50639f8739f51c8ad52421ea103a1` |
| `run/default_build_stream.json` (`DEFAULT_BUILD_STREAM_SHA256`) | `ca4d886ceca7998b8a0f1b149e0c3580e30c5f79bf1a81b916f4148e83512837` |
| `run/IDENTITY_EVIDENCE.txt` (`IDENTITY_EVIDENCE_SHA256`) | `b806fbd4696e73e788c164ba6552c2f8609b82e3a86a945014bf5c96bcd5095d` |

## Engine / hook hashes (at `PROBE_COMMIT`)

| item | sha256 |
|---|---|
| `engine/src/s7b0c_probe.rs` (`PROBE_HOOK_SHA256`) | `e5554b7c9dac8d0cd376213275d521a09771bc14770fa01eb812e318261fee79` |
| `engine/src/motion.rs` (`MOTION_PROBE_SHA256`) | `d5e4d83659e21f4f87dc1a6cc08e3d92ab1f5f69a63e56658d068ce1f8bd473f` |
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
  `FILES_SCANNED=2399`, `HITS_USE=0`, `HITS_DEFINITION=111`,
  `HITS_SOURCE_RANGE=12`, `CONTROLS_OK=true`, `FRESHNESS_OK=true`.
- Independent: `run/independent_scan.sh` (grep -P, second implementation):
  `FILES_SCANNED=2400`, `INDEPENDENT_USE=0`, `INDEPENDENT_OK=true`.
- Positive controls 6/6 found; negative controls (decimal/long-id/coordinate/
  other-window) absent; source-range controls classify `SOURCE_RANGE`, not `USE`.

## Pre-seed self-test / identity

- Python gate self-test: **101 assertions, 0 errors** (`SELFTEST_RESULT.json`),
  including exact v12 proxy recomputation and real gate calls.
- Rust probe self-test/mutations: **19 passed, 0 failed**; 5 stage tests ignored.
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
