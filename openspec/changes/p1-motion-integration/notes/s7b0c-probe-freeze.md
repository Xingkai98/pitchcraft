# S7b-0c v15.1 probe freeze record（2026-12-14; review-BLOCK revision）

- **Branch/worktree**: `s7b-0c/2026-12-14` @ `/root/code/pitchcraft-s7b0c`
  (isolated worktree; main tree untouched; no push).
- **Design freeze**: `V13_FREEZE_COMMIT=d16b867`; v15.1 bytes unchanged
  (`a6f93662…`); sign-off `f8a3545d…`; process errata
  `notes/s7b-prereg-v15.1-freeze-errata.md` (`e2874dd8…`).
- **Probe freeze**: clean `V13_PROBE_COMMIT` = **`7c8c7ce`**
  (`7c8c7ce72ccbc3a11bb8baf27c1be226c3b97acf`).
- **PROBE_TREE_SHA256** =
  `391ac6ae174028e00f608755c1163ff17e966be652cca56f4852d32ac1e7a14b`
  (167 files at `PROBE_COMMIT`; detached manifest; excludes MANIFEST.md /
  FREEZE.json / PROBE_TREE_SHA256.txt).
- **MANIFEST**: `notes/probes/s7b0-v15/MANIFEST.md`, `MANIFEST_SHA256` =
  **`07cc89a5c8cfbb3f11c1bdafe5eedc59a7ea9dda694d71cd22b859c543306c38`**
  (detached; not inside `PROBE_TREE_SHA256`).
- **FREEZE_JSON_SHA256** = **`2635ca8f4670829126ee80ff35cfc1409f3f5c8565a19ed561658b9becf20673`**
  (`run/FREEZE.json`; its `manifest` field equals `MANIFEST_SHA256`).
- **FREEZE_COMMIT** = the commit containing this record, the manifest, and
  `run/FREEZE.json` only, immediately after `PROBE_COMMIT`; no seed ran
  between them.

## Frozen hashes

| hash | value |
|---|---|
| `ANALYZER_SHA256` = `GATES_SHA256` | `752e78ffe7a3e313fdd96010930f6c46ebc04de4b2fa2e2955bcc02ae0941a1f` |
| `GATE_SELFTEST_SHA256` | `bd1c786443b3fdab1d8791d3bb174c7117384dbd3cdf2b40b9848d5fbe443f6e` |
| `SELFTEST_RESULT_SHA256` | `36d9a544edc7f20c0aafb04b91b0815a552e7490493aa271d778ab4b682ae426` |
| `SEEDS_SHA256` | `4689de7b71e58c59701efebc74cd4e26984043f5b785b02ac24e2677c261b531` |
| `CANDIDATES_SHA256` | `a6ae3a6c32ae8b0ebdde78a754a9f6ac40e077c7fcbbabfd418e1bfc771d133f` |
| `FRESHNESS_V15_SHA256` | `c9047abe928e380137410d3c14c46562ba02a4b8db1e8a2683f94eef59d6b2cf` |
| `SCAN_SCRIPT_SHA256` | `860800035119dda47c371a6b23598a2c65284ec3b675d4973bc694c360d8898b` |
| `DEFINITION_PATHS_SHA256` | `50ccecc9924958eaa1152a67254a98917b67e4c2e9a7033e0cd0a834a12c2761` |
| `NEGATIVE_CONTROLS_SHA256` | `650f4bb197c71823e5ad50a6ee175670cbd17a5d87ff082a3037075c2b9d0198` |
| `INDEPENDENT_SCAN_SHA256` | `eece4d285c0f3bfc0cb2c86de3a0d68676dd870c9edab4696b31794cdf839620` |
| `PATH_IDENTITY_SHA256` | `1ceffe92453eb44b510d6432f29aed5ff2cb9d2cc5c4003adcd25b349437c2c1` |
| `RUNTIME_BUDGET_SHA256` | `25e43b1abb6d3e5073c910322e201bcedfcc64e92296523714864e6fae815a9d` |
| `DEFAULT_BUILD_STREAM_SHA256` | `ca4d886ceca7998b8a0f1b149e0c3580e30c5f79bf1a81b916f4148e83512837` |
| `IDENTITY_EVIDENCE_SHA256` | `08e1fcff353fc9d565db9fef06d587636c9c791e8a01f40a09f1720c86a7d8d8` |
| `SCHEMA_SHA256` | `40c766a581c56fe30761949598ad8d506302cb4c624866d278357f0f67257801` |
| `BUILD_RAW_SHA256` | `6931195b7117f3c53bce1766e9e2ae422d070ddcdddfa981790e985d2306527f` |
| `RUN_STAGE_SHA256` | `9903295d680d7056415681b501b43a9e8803baef091b3d4864c17e22cf60e99a` |
| `PROBE_HOOK_SHA256` | `6fa97f5525b4b8c37f333387f0399d72c63a27017a1272378e23423d25bca256` |
| `MOTION_PROBE_SHA256` | `979ac7a803fdb38baa1a65a436d69767e768148a4cd36a5a799af27a582e9a90` |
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
- **Probe self-test/mutations**: 26/26 Rust tests pass; Python gate self-test
  133 assertions / 0 errors. G3 proxy exact; P5b/S1/Window/G8.6/floors/stage
  tests green.
- **Production**: `cargo check --lib` PASS; stripped-source hash unchanged
  (`9f7c0753…`); `ShotSetupMode::Off` default; no production default-on change.
- **Freshness**: main `FILES_SCANNED=2400`, `HITS_USE=0`,
  `HITS_DEFINITION=112`, `HITS_SOURCE_RANGE=12`; independent `FILES_SCANNED=2401`,
  `INDEPENDENT_USE=0`; positive controls 6/6, negatives absent.
- **Zero seeds**: no pilot 6881–6883, calibration 6801–6840/6880, selection
  6901–6940, extension 6941–6980, or terminal 7001–7200 seed ran. No push; main
  tree `/root/code/pitchcraft` untouched.

## Third review-block fixes

- S1 sign gate uses `pre_share_vec_m[1]` (raw carrier-y request), not the
  composite `carrier_y_requested_m`; seed3-pair83 (pre_share_y=-0.00352,
  composite=+0.0001405, correct sign +1) is clean. Merge preserves coherent
  cap/clip remainder signs when a later iteration has a zero remainder.
- Window end shot-y uses the last `segment_ran` Window endpoint; a later
  shot-clear record (segment_ran=false) cannot fall back to the movement
  endpoint. Hold 34.5 -> shot clear is 0.5 > 0.30 red.
- B″ is G3-only in pilot/selection/extension; its G8/S1/population/floors are
  report-only. Synthetic B fixtures cover pilot and selection scopes.
- Window records carry S1 carrier aggregate/pair_infeasible/0.12 counters and
  pairs; G8.4/S1/window floors include Window evidence; Window hold S1 fixture.

## Fourth review-block fix

- Clip remainder is present only for a true lost correction (same requested
  direction, smaller applied magnitude). Over-application is not projected and
  writes sign 0 / present=false; merge cannot overwrite coherent signs.
- Canonical sign baseline is raw `pre_share_vec_m[1]` everywhere (pair record,
  Rust tests, analyzer); `carrier_y_requested_m` is accounting only.
- Over-application fixtures: seed3 pair82/89, seed2 pair61 clean; material
  wrong-sign lost remainder red; projection without present red; merge tests.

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
  after the final `FRESHNESS_SCAN.txt` at `PROBE_COMMIT` (32 files), includes
  the v15.1 freeze errata (which is in `PROBE_COMMIT`), and excludes the
  detached manifest/FREEZE/freeze record that can only exist at `FREEZE_COMMIT`.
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

## Fifth freeze correction (round 5: DEFINITION_PATHS scan hash)

- `run/DEFINITION_PATHS.json` was regenerated after the final
  `run/FRESHNESS_SCAN.txt`. The only changed entry is
  `run/FRESHNESS_SCAN.txt`: `a1751830…` (stale) -> `c9047abe…` (final bytes);
  the other 31 entries are unchanged. All 32 entries match the bytes at
  `PROBE_COMMIT`; `DEFINITION_PATHS_SHA256 = 50ccecc9…`.
- This is a hash-chain correction only: no code, mechanism, gate, threshold,
  population, window, or candidate changed. No stage seed ran before or after
  this re-freeze; no push.

## Residual risk (recorded; not a gate change)

- The short self-test fixtures at seeds 1/3 contain a real predicted hard
  carrier-pair infeasibility (`pair_post_m < 2.2 m`); the analyzer correctly
  returns an S1 STOP for those fixtures. They are self-test inputs, not stage
  seeds. If the same hard infeasibility recurs in pilot, it is a mechanism STOP
  for A″/C″ (do not weaken or reclassify).
