# S7b-0c v15.1 probe freeze MANIFEST (detached; v15.1 §7.1/§9/§14.2)

- Date: 2026-12-14 (Asia/Shanghai; storage UTC 2026-12-14).
- Design-freeze authority: `notes/s7b-prereg-v15.1.md`
  (sha256 `a6f936623e0529c83fa11745d0dd81905ac0e3dfed2512d9012e24bcf504abcb`),
  changelog `29e265e3…`, designer sign-off `f8a3545d…`.
  Design-freeze commit (`V13_FREEZE_COMMIT`, name retained from the v13 review
  line): `d16b867` (S7b v15.1 design freeze + three-lens sign-off).
- Code/records base: `a12daec` (records) / `5ee42ee` (engine); engine behavior
  rollback base `a777521`; v12 frozen records `fcd1e88`. `main` `8dc5057` is not
  a v15 base (does not contain `a12daec`).
- This probe is **fresh v15**; it does not patch, merge, build, or rerun the
  invalidated v12/v13 probe (`notes/probes/s7b0-v12/harness/` is record-only).

## PROBE_COMMIT / tree hashes

- `PROBE_COMMIT` = `V13_PROBE_COMMIT` =
  `fc02918d4aff5f8f709a3b0d6cf1507654aacb66` (`fc02918`; clean tree).
- `PROBE_TREE_SHA256` =
  `22f7607278ae91e24a9b00cb931a95a7ee2ba255c5368357dec29c1b96296dd8`
  over 167 files: sorted `relative_path \0 sha256(file) \n` at `PROBE_COMMIT`
  under `engine/` and `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/`,
  excluding `MANIFEST.md` and `PROBE_TREE_SHA256.txt`; reproducible with
  `run/probe_tree_hash.py --root . --commit fc02918…`.
- `MANIFEST_SHA256` = **separate**, recorded in
  `notes/s7b0c-probe-freeze.md` (this manifest is detached and not inside
  `PROBE_TREE_SHA256`).
- `FREEZE_COMMIT` = the commit containing this manifest and the freeze record
  (immediately after `PROBE_COMMIT`; no seed ran between them).

## Design / prereg hashes

| item | sha256 |
|---|---|
| `notes/s7b-prereg-v15.1.md` (`PREREG_V15_SHA256`) | `a6f936623e0529c83fa11745d0dd81905ac0e3dfed2512d9012e24bcf504abcb` |
| `notes/s7b-prereg-v15.1-changelog.md` (`CHANGELOG_V15_SHA256`) | `29e265e3c4ba967035706318e6436f271135c292c7302b67f7642df096912bf1` |
| `notes/s7b-prereg-v15.1-signoff.md` (`SIGNOFF_V15_SHA256`) | `f8a3545db542a2924cf4e23d42c34f5cab39ba6adebacc56c9ccd889691de12a` |

## Frozen artifacts (all at `PROBE_COMMIT`; paths under
`openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/`)

| artifact | sha256 |
|---|---|
| `run/seed_lists.json` (`SEEDS_SHA256`) | `4689de7b71e58c59701efebc74cd4e26984043f5b785b02ac24e2677c261b531` |
| `run/candidates.json` (`CANDIDATES_SHA256`) | `a6ae3a6c32ae8b0ebdde78a754a9f6ac40e077c7fcbbabfd418e1bfc771d133f` |
| `run/schema.json` (`SCHEMA_SHA256`) | `43320e3fb6945da64429fdac0ed36022ebd78e951b95e4b6de3e75c71eb6eef5` |
| `run/analyze_s7b0c.py` (`ANALYZER_SHA256` = `GATES_SHA256`) | `38d8545f62be9ee94a54a9db11f56fb3aee0f3c44cfc2c249f51197e7710dcfe` |
| `run/selftest_s7b0c.py` (`GATE_SELFTEST_SHA256`) | `ba7169cffdcf03e09a7e463482b6c42f5977c74d7c485a89903c182394e1eab3` |
| `run/SELFTEST_RESULT.json` (`SELFTEST_RESULT_SHA256`) | `686dbf1605b91809f9801d8d06d12e5aff059cee2f492a456bf2d70af68ab01f` |
| `run/build_raw.py` | `710a18f4861ad2c7eb165d8c47c0c2a7068d79006b504bd1b0277f55c940d5af` (informational; raw JSON is authoritative) |
| `run/run_stage.sh` | `cc9b75f3457b39324a5e97263e75ea8950a56525a5d76c36ab591d43e32c82df` (informational) |
| `run/seed_context_scan.py` (`SCAN_SCRIPT_SHA256`) | `30e8b408e94fc23f391ed5532621fbe98941c5277d1b2b976636f8810172158b` |
| `run/DEFINITION_PATHS.json` (`DEFINITION_PATHS_SHA256`) | `6bda08b994ac0386dad6e6ffb2d999f545ea4da07c95218614fa407c1d1c536e` |
| `run/NEGATIVE_CONTROLS.json` (`NEGATIVE_CONTROLS_SHA256`) | `650f4bb197c71823e5ad50a6ee175670cbd17a5d87ff082a3037075c2b9d0198` |
| `run/FRESHNESS_SCAN.txt` (`FRESHNESS_V15_SHA256`) | `a944c36c9c95f4ea1de082417351400985cff25ead68aa43e3836966f532079c` |
| `run/INDEPENDENT_SCAN.txt` (`INDEPENDENT_SCAN_SHA256`) | `7300bb6d29db99a75722f196aedd52c9d198cf9ab90433a5713ac1dcf3c4651c` |
| `run/PATH_IDENTITY.json` (`PATH_IDENTITY_SHA256`) | `da1bb6adbf1ad628571d882226ea2040ffb93f60f90d624a8cfccfae015b1ec1` |
| `run/runtime_budget.json` (`RUNTIME_BUDGET_SHA256`) | `4cecc74c0b051bc1c33b27f95d9c7671bca50639f8739f51c8ad52421ea103a1` |
| `run/default_build_stream.json` (`DEFAULT_BUILD_STREAM_SHA256`) | `ca4d886ceca7998b8a0f1b149e0c3580e30c5f79bf1a81b916f4148e83512837` |
| `run/IDENTITY_EVIDENCE.txt` (`IDENTITY_EVIDENCE_SHA256`) | `eba9e6c41880fcad31806d501f891824b2539cc14e5fa51be4fd58232ce76a8c` |

## Engine / hook hashes (at `PROBE_COMMIT`)

| item | sha256 |
|---|---|
| `engine/src/s7b0c_probe.rs` (`PROBE_HOOK_SHA256`) | `9e9bc1a03534af88497802fcf2f9b4432bbf647bc9c99ac3eb1c305b4b132d84` |
| `engine/src/motion.rs` (`MOTION_PROBE_SHA256`) | `9b21ddc8d9a31d0b9a95660b97a45778a758d54e48541efaaad6007d1d34f658` |
| `engine/src/lib.rs` (`LIB_PROBE_SHA256`) | `574863339f8bed5688bc945b57871e596e1e0588cdc3e639f2263c566fc20e26` |

All probe additions in `lib.rs`/`motion.rs` are inside `S7B0C_TEST_ONLY` marker
spans (or the existing `S7B0A_TEST_ONLY` span for the extra `MotionProbe`
field); the frozen marker-strip reproduces the S7b-0a stripped-source hash
`9f7c0753…`. Production `ShotSetupMode::Off` defaults and the event stream are
unchanged.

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
  `FILES_SCANNED=2397`, `HITS_USE=0`, `HITS_DEFINITION=89`,
  `HITS_SOURCE_RANGE=12`, `CONTROLS_OK=true`, `FRESHNESS_OK=true`.
- Independent: `run/independent_scan.sh` (grep -P, second implementation):
  `FILES_SCANNED=2398`, `INDEPENDENT_USE=0`, `INDEPENDENT_OK=true`.
- Positive controls 6/6 found; negative controls (decimal/long-id/coordinate/
  other-window) absent; source-range controls classify `SOURCE_RANGE`, not `USE`.

## Pre-seed self-test / identity

- Python gate self-test: **82 assertions, 0 errors** (`SELFTEST_RESULT.json`).
- Rust probe self-test/mutations: **16 passed, 0 failed**; 5 stage tests ignored.
- S7b-0a identity: **22/22 passed**; default Off stream equals `a777521` on
  8 S3C seeds + seed42/300 s + seed401/5400 s (see `IDENTITY_EVIDENCE.txt` and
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
