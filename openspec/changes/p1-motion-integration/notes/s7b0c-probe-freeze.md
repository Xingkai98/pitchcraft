# S7b-0c v15.1 probe freeze record（2026-12-14; review-BLOCK revision）

- **Branch/worktree**: `s7b-0c/2026-12-14` @ `/root/code/pitchcraft-s7b0c`
  (isolated worktree; main tree untouched; no push).
- **Design freeze**: `V13_FREEZE_COMMIT=d16b867`; v15.1 bytes unchanged
  (`a6f93662…`); sign-off `f8a3545d…`; process errata
  `notes/s7b-prereg-v15.1-freeze-errata.md` (`e2874dd8…`).
- **Probe freeze**: clean `V13_PROBE_COMMIT` = **`08e6a2e`**
  (`08e6a2e2f388b48d14ed060ba0078b02d644a6f7`).
- **PROBE_TREE_SHA256** =
  `6035a948663929b76349cc907d618f60f70ad6fd0d3f13e50cf71b820893d38a`
  (167 files at `PROBE_COMMIT`; detached manifest; excludes MANIFEST.md /
  FREEZE.json / PROBE_TREE_SHA256.txt).
- **MANIFEST**: `notes/probes/s7b0-v15/MANIFEST.md`, `MANIFEST_SHA256` =
  **`5b2ac5a70c0d4cea1eb8d823ca4356592c512459e8c8ab22cb1819474d5cf9c1`**
  (detached; not inside `PROBE_TREE_SHA256`).
- **FREEZE_COMMIT** = the commit containing this record, the manifest,
  `run/FREEZE.json`, and the v15.1 freeze errata, immediately after
  `PROBE_COMMIT`; no seed ran between them.

## Frozen hashes

| hash | value |
|---|---|
| `ANALYZER_SHA256` = `GATES_SHA256` | `6db64cf523e8afc535a782d2eddaf16535e42cc0feeb415934521c0c2ac41068` |
| `GATE_SELFTEST_SHA256` | `68206664f38d86e187109b3a1b7473841e455adee8d22abaa2fe238136174254` |
| `SELFTEST_RESULT_SHA256` | `d9c028c84e0b53db306d485ca5242b3c8435cf3d7b53a1935cb00e003c2b2457` |
| `SEEDS_SHA256` | `4689de7b71e58c59701efebc74cd4e26984043f5b785b02ac24e2677c261b531` |
| `CANDIDATES_SHA256` | `a6ae3a6c32ae8b0ebdde78a754a9f6ac40e077c7fcbbabfd418e1bfc771d133f` |
| `FRESHNESS_V15_SHA256` | `54541544104f675b07d932c6c455b7b600e1b094943e6ae60a1c0a9fee9139d0` |
| `SCAN_SCRIPT_SHA256` | `860800035119dda47c371a6b23598a2c65284ec3b675d4973bc694c360d8898b` |
| `DEFINITION_PATHS_SHA256` | `766a271339c7da366a5e12745a53a4b5d73f36eccf792929249331c8cbcea5c5` |
| `NEGATIVE_CONTROLS_SHA256` | `650f4bb197c71823e5ad50a6ee175670cbd17a5d87ff082a3037075c2b9d0198` |
| `INDEPENDENT_SCAN_SHA256` | `cf7a053a39a3fa8663e01feb12ef6667d9d32dfffaa5b4bb0484fd0f0096c8e8` |
| `PATH_IDENTITY_SHA256` | `1ceffe92453eb44b510d6432f29aed5ff2cb9d2cc5c4003adcd25b349437c2c1` |
| `RUNTIME_BUDGET_SHA256` | `4cecc74c0b051bc1c33b27f95d9c7671bca50639f8739f51c8ad52421ea103a1` |
| `DEFAULT_BUILD_STREAM_SHA256` | `ca4d886ceca7998b8a0f1b149e0c3580e30c5f79bf1a81b916f4148e83512837` |
| `IDENTITY_EVIDENCE_SHA256` | `b806fbd4696e73e788c164ba6552c2f8609b82e3a86a945014bf5c96bcd5095d` |
| `SCHEMA_SHA256` | `3a700fa3a7f8cbdeb1855a69c6d1e8dee5f4dec299b1b90c26f855a12c63f70d` |
| `BUILD_RAW_SHA256` | `6931195b7117f3c53bce1766e9e2ae422d070ddcdddfa981790e985d2306527f` |
| `RUN_STAGE_SHA256` | `45a495ff6829deb32064ce320c98f82ea4e19f2351365d983b110ebed00b8d09` |
| `PROBE_HOOK_SHA256` | `e5554b7c9dac8d0cd376213275d521a09771bc14770fa01eb812e318261fee79` |
| `MOTION_PROBE_SHA256` | `d5e4d83659e21f4f87dc1a6cc08e3d92ab1f5f69a63e56658d068ce1f8bd473f` |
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
- **Probe self-test/mutations**: 19/19 Rust tests pass; Python gate self-test
  101 assertions / 0 errors. G3 proxy exact; P5b/S1/Window/G8.6/floors/stage
  tests green.
- **Production**: `cargo check --lib` PASS; stripped-source hash unchanged
  (`9f7c0753…`); `ShotSetupMode::Off` default; no production default-on change.
- **Freshness**: main `FILES_SCANNED=2399`, `HITS_USE=0`,
  `HITS_DEFINITION=111`, `HITS_SOURCE_RANGE=12`; independent `FILES_SCANNED=2400`,
  `INDEPENDENT_USE=0`; positive controls 6/6, negatives absent.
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
