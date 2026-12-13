# S7b-0c v15.1 probe freeze record（2026-12-14; review-BLOCK revision）

- **Branch/worktree**: `s7b-0c/2026-12-14` @ `/root/code/pitchcraft-s7b0c`
  (isolated worktree; main tree untouched; no push).
- **Design freeze**: `V13_FREEZE_COMMIT=d16b867`; v15.1 bytes unchanged
  (`a6f93662…`); sign-off `f8a3545d…`; process errata
  `notes/s7b-prereg-v15.1-freeze-errata.md` (`e2874dd8…`).
- **Probe freeze**: clean `V13_PROBE_COMMIT` = **`ad96dc5`**
  (`ad96dc5cf97028c8a65b8a9e199d92bd2a90413f`).
- **PROBE_TREE_SHA256** =
  `f7705faa76915dc29c2f1decf6aca60612b022462adaa73acb24d459394356ed`
  (167 files at `PROBE_COMMIT`; detached manifest; excludes MANIFEST.md /
  FREEZE.json / PROBE_TREE_SHA256.txt).
- **MANIFEST**: `notes/probes/s7b0-v15/MANIFEST.md`, `MANIFEST_SHA256` =
  **`599de579c2e22822a6e1bf29bf7efde7002e985b1e1d015a9b2340ad2cfd659e`**
  (detached; not inside `PROBE_TREE_SHA256`).
- **FREEZE_JSON_SHA256** = **`c416319b4cf0e6b411c02553837ef9fd75eba463ed1be43b54f9f16a9a587e4e`**
  (`run/FREEZE.json`; its `manifest` field equals `MANIFEST_SHA256`).
- **FREEZE_COMMIT** = the commit containing this record, the manifest,
  `run/FREEZE.json`, and the v15.1 freeze errata, immediately after
  `PROBE_COMMIT`; no seed ran between them.

## Frozen hashes

| hash | value |
|---|---|
| `ANALYZER_SHA256` = `GATES_SHA256` | `2915aa83ad7e1abbe114233da2ec58facacabee3c0b7c8866ec39508b6e23ce5` |
| `GATE_SELFTEST_SHA256` | `46706332c7c565a58bda0c7650203d7de8ef0ddc391204bb14ecdc8672aa2ded` |
| `SELFTEST_RESULT_SHA256` | `625d804e4bf56b9fa4a6a4edbd92d1bb1a9c96fcb842abb6c2835c968d86410b` |
| `SEEDS_SHA256` | `4689de7b71e58c59701efebc74cd4e26984043f5b785b02ac24e2677c261b531` |
| `CANDIDATES_SHA256` | `a6ae3a6c32ae8b0ebdde78a754a9f6ac40e077c7fcbbabfd418e1bfc771d133f` |
| `FRESHNESS_V15_SHA256` | `5b281b1b5c47422058441c0aac5c321c63593a3b761a2553ff604ea539b44d0b` |
| `SCAN_SCRIPT_SHA256` | `860800035119dda47c371a6b23598a2c65284ec3b675d4973bc694c360d8898b` |
| `DEFINITION_PATHS_SHA256` | `9f9a1636df30a8a2e938a676784d14a006d8a2a3a4b7d78b919b8e702332df03` |
| `NEGATIVE_CONTROLS_SHA256` | `650f4bb197c71823e5ad50a6ee175670cbd17a5d87ff082a3037075c2b9d0198` |
| `INDEPENDENT_SCAN_SHA256` | `dfc0a26a6c9176a6025b1826bfe1559f7413774b5f13c664d50a8f1630c5ff91` |
| `PATH_IDENTITY_SHA256` | `1ceffe92453eb44b510d6432f29aed5ff2cb9d2cc5c4003adcd25b349437c2c1` |
| `RUNTIME_BUDGET_SHA256` | `25e43b1abb6d3e5073c910322e201bcedfcc64e92296523714864e6fae815a9d` |
| `DEFAULT_BUILD_STREAM_SHA256` | `ca4d886ceca7998b8a0f1b149e0c3580e30c5f79bf1a81b916f4148e83512837` |
| `IDENTITY_EVIDENCE_SHA256` | `04f24f9fc2ea16233715a49545afd00856846f053f5753428921ba5dd307fc2d` |
| `SCHEMA_SHA256` | `a2098c1c9f78804ab5700e8108eed2f34d28ddc20c28f863b9ba037ebc485f8c` |
| `BUILD_RAW_SHA256` | `6931195b7117f3c53bce1766e9e2ae422d070ddcdddfa981790e985d2306527f` |
| `RUN_STAGE_SHA256` | `9903295d680d7056415681b501b43a9e8803baef091b3d4864c17e22cf60e99a` |
| `PROBE_HOOK_SHA256` | `980b19753cda6e07a4dd2cc303ff9555f13c11b41895b6d30011c2afd6d7bbdb` |
| `MOTION_PROBE_SHA256` | `33d6be216c1c6334825b32452e68532bf303f9c32b1dffe8c4a9e2aae8b80f27` |
| `LIB_PROBE_SHA256` | `8a7fd78926a2b8d646aa46d7ecd2ef95f153ec2a48c6fe0c6785edf1aef27bc2` |

## Review-BLOCK resolution

- **G3**: analyzer and Rust summary use `planned_dx/2.5`; cap exclusion uses
  `cap_reached`/first-cap plus first-movement, high-start, exhaustion. v12 raw
  proxy is exact: A′ n=147 p10=1.000 p99=1.000; C′ n=210 p10=0.973668
  p99=1.000. B″ ratio 0.741 fails G3 in selftest.
- **P5b**: `!movement && entry && !exhausted`; zero-movement end shot-y=0, gate
  pass; G8 end gates only completed drives. Rust/analyzer consistent for null
  endpoints.
- **S1**: signed vector projection on `u_c` (no division by `u_c.y`); u_c.y=0
  safe; carrier cap on net applied correction (no per-iteration summing);
  projection caps do not set false `cap_violation`; `pair_post_m` vs
  `pair_trigger_m` recorded; infeasible only on hard/material unabsorbed
  residual. u_c.y<0/u_c.y=0/multi-substep fixtures; analyzer reads
  `prediction_clipped`/absorption/`pair_infeasible` and implements stop-line 18.
- **Window**: legacy hold/expiry beat suppression wired; Window phase emits one
  shared beat, no legacy emit/merge (direct suppression + Window tests).
- **G8.6**: endpoint >=2.2, 0.5 s swept >=2.14, proj=0, sep_inf=0, min
  margin >-1e-9; schema fields added; selftest uses real `gate8_decision` with
  endpoint/swept/projection/infeasible violations red.
- **Floors/stage**: calibration floors STOP (all-false synthetic exits nonzero);
  Rust floors 11/11; v12 `u_start<=0` transient/steady/first-transient classes;
  0.12/carrier-pair are window aggregates; 6880 separate; extension pooled ×2;
  pilot report-only G1/G2/G4/G5, calibration diagnostics, selection hard.
- **G1/G2/G4/G5**: vector D_brake, no K_REV, transient run sum, heading
  bit-replay, last-only `u_post>=0`; G2 internal==actual-planned and
  recorded=false null/STOP; G4/G5 full bands/floors.
- **Hash/header/runner**: DEFINITION_PATHS regenerated; raw per-seed header cites
  PROBE_COMMIT/TREE/MANIFEST; `run_stage.sh` has pipefail, clean-tree/HEAD/tree
  guards, frozen seed-window/count/candidate checks; tee cannot mask failure.

## Verification result

- **Default Off identity**: 22/22 `s7b0a_*` tests pass; default event stream
  equals `a777521` on 8 S3C seeds (5400 s) + seed42/300 s + seed401/5400 s.
- **Probe self-test/mutations**: 24/24 Rust tests pass; Python gate self-test
  119 assertions / 0 errors. G3 proxy exact; P5b/S1/Window/G8.6/floors/stage
  tests green.
- **Production**: `cargo check --lib` PASS; stripped-source hash unchanged
  (`9f7c0753…`); `ShotSetupMode::Off` default; no production default-on change.
- **Freshness**: main `FILES_SCANNED=2400`, `HITS_USE=0`,
  `HITS_DEFINITION=111`, `HITS_SOURCE_RANGE=12`; independent `FILES_SCANNED=2401`,
  `INDEPENDENT_USE=0`; positive controls 6/6, negatives absent.
- **Zero seeds**: no pilot 6881–6883, calibration 6801–6840/6880, selection
  6901–6940, extension 6941–6980, or terminal 7001–7200 seed ran. No push; main
  tree `/root/code/pitchcraft` untouched.

## Evidence dispositions (F3/F4/results; no frozen hashes changed)

- **F3 `OPINIONS_V15_SHA256` — formal [P2] waiver.** The three lens outputs are
  external session artifacts [P2]; the coordinator sign-off
  (`f8a3545d…`) records their verdicts (mechanism/gate v15.1, process v15) and
  there is no in-repo bytes artifact to hash. The manifest records
  `OPINIONS_V15_SHA256 = WAIVED_P2`; no fabricated hash is used.
- **Results workflow.** Each stage runs in a fresh worktree at the signed
  `FREEZE_COMMIT` (one commit after `PROBE_COMMIT`; the allowed diff is only the
  detached manifest/FREEZE/freeze record, so the probe code tree is the frozen
  `PROBE_TREE`). Results (`raw/`, `csv/`, logs, `analysis.json`) are moved out of
  the probe tree or committed as a separate results record; `PROBE_TREE` never
  includes results.
- **F4 timings/runtime provenance.** `c=2.62 s/candidate-seed` is [P1] from
  `notes/probes/s7b0-v12/CALIBRATION_STOP_ERRATA.md:34-35` (104.91 s off /
  104.44 s on, 20 seeds x 2 candidates); `T_base=986.08 s` is [P1] from
  `notes/probes/s7b0/logs/baseline_l1_401_600.log`; timebox/6 h and no-600
  fallback are [P3] v15.1 §8. No unlabeled baseline is used.
- **DEFINITION_PATHS scan status.** `run/DEFINITION_PATHS.json` was regenerated
  at `PROBE_COMMIT` (32 files), includes the v15.1 freeze errata (which is in
  `PROBE_COMMIT`), and excludes the detached manifest/FREEZE/freeze record that
  can only exist at `FREEZE_COMMIT`.
- **Runner MANIFEST recomputation.** `run_stage.sh` recomputes
  `sha256(MANIFEST.md)` and compares it to `FREEZE.json.manifest`, computes
  `sha256(FREEZE.json)` and compares it to this record's `FREEZE_JSON_SHA256`,
  and rejects any HEAD other than the single freeze-record commit after
  `PROBE_COMMIT` or any unexpected changed path.
- **Terminal selected-only.** Selection runs the fixed order A″→C″ and terminal
  runs only the candidate selected by that order (B″ never selectable); the
  stage runner accepts only the selected candidate for terminal.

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
