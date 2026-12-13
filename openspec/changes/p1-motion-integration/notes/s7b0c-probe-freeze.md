# S7b-0c v15.1 probe freeze record（2026-12-14）

- **Branch/worktree**: `s7b-0c/2026-12-14` @ `/root/code/pitchcraft-s7b0c`
  (isolated worktree from `d16b867`; main tree untouched; no push).
- **Design freeze**: `V13_FREEZE_COMMIT=d16b867`（`notes/s7b-prereg-v15.1.md`
  sha256 `a6f93662…`，sign-off `f8a3545d…`）。
- **Probe freeze**: clean `V13_PROBE_COMMIT` = **`fc02918`**
  (`fc02918d4aff5f8f709a3b0d6cf1507654aacb66`).
- **PROBE_TREE_SHA256** =
  `22f7607278ae91e24a9b00cb931a95a7ee2ba255c5368357dec29c1b96296dd8`
  (167 files at `PROBE_COMMIT`; detached manifest policy).
- **MANIFEST**: `notes/probes/s7b0-v15/MANIFEST.md`, `MANIFEST_SHA256` =
  **`9aa2833ac7db07e7aa23e3b961735487d307262cbb8e1443975c8c391251d5eb`**
  (detached; not inside `PROBE_TREE_SHA256`).
- **FREEZE_COMMIT**: the commit containing this record + the manifest,
  immediately after `PROBE_COMMIT`; no seed ran between them.

## Frozen hashes

| hash | value |
|---|---|
| `ANALYZER_SHA256` = `GATES_SHA256` | `38d8545f62be9ee94a54a9db11f56fb3aee0f3c44cfc2c249f51197e7710dcfe` |
| `GATE_SELFTEST_SHA256` | `ba7169cffdcf03e09a7e463482b6c42f5977c74d7c485a89903c182394e1eab3` |
| `SEEDS_SHA256` | `4689de7b71e58c59701efebc74cd4e26984043f5b785b02ac24e2677c261b531` |
| `CANDIDATES_SHA256` | `a6ae3a6c32ae8b0ebdde78a754a9f6ac40e077c7fcbbabfd418e1bfc771d133f` |
| `FRESHNESS_V15_SHA256` | `a944c36c9c95f4ea1de082417351400985cff25ead68aa43e3836966f532079c` |
| `SCAN_SCRIPT_SHA256` | `30e8b408e94fc23f391ed5532621fbe98941c5277d1b2b976636f8810172158b` |
| `DEFINITION_PATHS_SHA256` | `6bda08b994ac0386dad6e6ffb2d999f545ea4da07c95218614fa407c1d1c536e` |
| `NEGATIVE_CONTROLS_SHA256` | `650f4bb197c71823e5ad50a6ee175670cbd17a5d87ff082a3037075c2b9d0198` |
| `PATH_IDENTITY_SHA256` | `da1bb6adbf1ad628571d882226ea2040ffb93f60f90d624a8cfccfae015b1ec1` |
| `RUNTIME_BUDGET_SHA256` | `4cecc74c0b051bc1c33b27f95d9c7671bca50639f8739f51c8ad52421ea103a1` |
| `DEFAULT_BUILD_STREAM_SHA256` | `ca4d886ceca7998b8a0f1b149e0c3580e30c5f79bf1a81b916f4148e83512837` |
| `IDENTITY_EVIDENCE_SHA256` | `eba9e6c41880fcad31806d501f891824b2539cc14e5fa51be4fd58232ce76a8c` |
| `PROBE_HOOK_SHA256` | `9e9bc1a03534af88497802fcf2f9b4432bbf647bc9c99ac3eb1c305b4b132d84` |
| `MOTION_PROBE_SHA256` | `9b21ddc8d9a31d0b9a95660b97a45778a758d54e48541efaaad6007d1d34f658` |
| `LIB_PROBE_SHA256` | `574863339f8bed5688bc945b57871e596e1e0588cdc3e639f2263c566fc20e26` |

## Verification result

- **Default Off identity**: 22/22 `s7b0a_*` tests pass; default build event
  stream equals `a777521` on 8 S3C seeds (5400 s) + seed42/300 s +
  seed401/5400 s (stream/RNG/count hashes in `IDENTITY_EVIDENCE.txt`).
- **Probe self-test/mutations**: 16/16 Rust tests pass; Python gate self-test
  82 assertions / 0 errors. Covers G8.1–G8.6, K_i fixtures/mutations, G3 band
  4.203125, decomposition, A1/A2/A3, S1 share/cap/remainder/aggregate, forced
  lateral disturbance, source guard, PATH_IDENTITY, default-Off no-op.
- **Production**: `cargo check --lib` PASS; stripped-source hash unchanged;
  `ShotSetupMode::Off` default; no production default-on change.
- **Freshness**: main scan `FILES_SCANNED=2397`, `HITS_USE=0`; independent scan
  `INDEPENDENT_USE=0`; positive controls 6/6, negative controls absent,
  source-range controls classified `SOURCE_RANGE`.
- **Zero seeds**: no pilot 6881–6883, calibration 6801–6840/6880, selection
  6901–6940, extension 6941–6980, or terminal 7001–7200 seed ran. No push; main
  tree `/root/code/pitchcraft` untouched.

## Next

1. Coordinator signs this probe freeze (`MANIFEST_SHA256` above).
2. Only then run pilot 6881–6883 (A″/C″/B″ + ablations + forced controls;
   pilot STOP scope A″/C″ only) → `PILOT_DECISION_SHA256`.
3. Calibration 6801–6840+6880 → separation sign-off → terminal baseline
   7001–7200 → 3·SE table → selection 6901–6940 → terminal 7001–7200.
   Selection/terminal remain forbidden before those gates; 7201–7500 reserved.

**STOP/deviation: none.** Any post-freeze change to mechanism/gate/population/
threshold/window/candidate/analyzer/probe path/hash ⇒ new version + new IDs +
full rerun (v15.1 §10 stop-line 1).
