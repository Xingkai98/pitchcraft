# S7b v16.1a probe freeze 签收（`PROBE_COMMIT3=2de6da9`, 2026-12-14）

- **Status: v16.1a PROBE FREEZE ONLY.** No v16.1a seed has run. The earlier
  pilot invocation under `bad345d`/`7064b68` aborted **before any seed
  simulation** (zero seed raw, zero seed outcomes); that attempt is preserved as
  an aborted-attempt results record and is not reused. The probe code tree is
  frozen at `PROBE_COMMIT3`; the `FREEZE_COMMIT3A` diff is exactly the six
  freeze-packet paths (all additions). No push.
- **Supersedes `bad345d`/`7064b68`.** The `7064b68` packet was accepted at the
  time, but the first pilot invocation then failed in the harness, not in the
  mechanism. `stage_for()` recognized the pilot only as the exact tuple
  `(6841, 6843)`, while the frozen pilot harness calls
  `run_window(arm, seed..=seed, dur)` per seed, so the singleton ranges
  `(6841,6841)`, `(6842,6842)`, `(6843,6843)` returned `unknown` and the stage
  assertion fired before any match, RNG draw, raw, decision, drive, or pair
  record. The determination is the coordinator-signed
  `notes/s7b-v16.1a-harness-errata.md`
  (sha256 `f7ce94690325935308d09c593c83ec8f7a4a664d99c17a193f8a5c4132487a34`)
  and `notes/s7b-v16.1a-owner-addendum.md`
  (sha256 `b8146df2b24dc66ec40992ef2e329b7f6eabc1d806bb5c4ea1f9470b0252bcb7`),
  both in records commit `571e85e` (branch `s7b0c-v16-records`).
- **Abort classification.** The attempt is an **aborted-attempt results record,
  not a design USE**. Archive
  `notes/probes/s7b0-v16-results-archive/pilot-6841-6843-attempt-1/` (12 files
  plus `HASHES.txt`;
  `ABORT_RESULTS_TREE_SHA256=50e1ee9992fb9ecae72d42867a853e4db71fc4396ac887559cdb2db343eac824`).
  It records 21 stage-guard panics (3 seeds x 7 arms), `raw_count=0`,
  `arm_count=0`, `analysis_status=no_raw`, `cargo_exit=101`, `gate_allowed=false`,
  and no `S7B0C_V16_RAW` seed line. The six forced fixtures and the other-player
  fixture are seed-independent incident evidence only and are not reused as
  v16.1a pilot data. **6841, 6842, 6843 remain the pilot window and are not consumed**:
  the run produced zero seed outcomes, unlike the consumed v15.1 window 6881,
  6882, 6883. The archive is outside this worktree and is **not whitelisted** in
  `DEFINITION_PATHS`; it is hash-frozen results evidence.
- **v16.1a scope.** This is a harness-correction reissue within the same one M1
  mechanism iteration. It is not v16.2, not a second mechanism iteration, and
  does not reopen any design decision. The owner fallback is **not triggered**:
  the signed fallback applies only if A16/v16.1 fails a hard gate, and no gate
  was evaluated in the abort. A harness failure is not a mechanism STOP.
- **Worktree/branch**: `/root/code/pitchcraft-s7b0c-v16a-freeze`, branch
  `s7b0c-v16a-freeze`, created directly at `2de6da9`; `git status --porcelain`
  empty before the freeze commit; main checkout `/root/code/pitchcraft` and the
  other v16 worktrees untouched.
- **Design freeze**: `V16_FREEZE_COMMIT=371ea989c0b01445b086bfbdb08348685daf3a04`
  (`371ea98`); canonical r2 prereg
  `23a2dcdac29abe6cabf699770941ba5a23cd18388dd03492391c66235e40e886`; errata r2
  `f169d9f5a09820bf25eaff1edab41966598d71e7cde9693a4f0f755e95fcf99d`; response
  matrix `ed754952a7591335aa84316b4249b98926faab097ab2a841364c07ec86e69fc8`;
  design signoff `0f541c3fd72c913bb84df8f65e6bb820dbbda32945e277323118a395ec5a0ad1`.
- **Commits**: `21d3522` (fresh v16.1 probe), `6074ae1` (four probe-review
  must-fixes), `d632630` (test-only env-mutex serialization), `bad345d` (runner
  freeze-commit acceptance), **`PROBE_COMMIT3=2de6da9`** (v16.1a stage mapping
  fix). `2de6da9` parent is `bad345d`; no other change is in this worktree.
- **`FREEZE_COMMIT3A`** = the local commit containing `MANIFEST_V16.md`,
  `run/FREEZE_V16.json`, this signoff, and the three v16.1a freshness files;
  exactly one commit after `PROBE_COMMIT3`; no seed ran between them. The hash is
  self-referential for this file and is recorded in the commit message and the
  delivery report. The probe code tree at `FREEZE_COMMIT3A` recomputes to
  `PROBE_TREE_V16_SHA256=00ffadbec1150a52af8fcd906d6b95c914cd1e16665169097c5ebabc09291b1b`.

## v16.1a "new version + new ids" interpretation

The errata determination (§2.5) records the prereg r2 §1.2/§10.1
"new version + new ids" interpretation **before** this rerun:

- New version id `v16.1a`; new clean probe commit/tree
  (`2de6da9` / `00ffadbe…`, 181 files); new manifest, FREEZE, signoff,
  freshness, results ids and hashes.
- The analyzer/gates, gate self-test and result, seed lists, candidates, schema,
  runtime budget, default build stream, zero-RNG, and path-identity artifacts are
  **byte-identical** and keep their hashes.
- Candidate/arm ids and the pilot window (6841, 6842, 6843) are unchanged because
  no mechanism, candidate, population, or window changed and no seed outcome
  exists.

## PROBE_COMMIT3 and the exact mapping fix

`2de6da9` changes exactly one probe-tree file (+31/-1), no engine behavior
outside the test-only probe module:

| file | before (`bad345d`) | after (`2de6da9`) |
|---|---|---|
| `engine/src/s7b0c_probe_v16.rs` | `0695368b575e3744df0778b1e35eaef8a27999b839b8d64208dbebbb242c6698` | `6e718b6bd0600fd666ca846f17ee4cb18bbfbcdadcbad55581aef53efadd614f` |

- `stage_for` now maps `(6841,6843) | (6841,6841) | (6842,6842) | (6843,6843)`
  to `"pilot"`; every other stage mapping (calibration sentinel 6880, selection,
  extension, terminal) is unchanged.
- New **non-ignored** regression test
  `s7b0c_v16_stage_mapping_covers_pilot_singletons` covers the three singleton
  pilot ranges, the contiguous pilot window, the other stage ranges, and the
  negative controls `(6844)`, `(6879)`, `(6881)`, `(6884)`, `(6981)`, `(7000)`
  => `unknown`. It does not call `run_window` and does not simulate a seed.
- Targeted evidence (fix-agent record; red-before on the unmodified mapping
  failed on the singleton arms, then green after the mapping fix; **not re-run
  for this packet**, which runs no cargo): `cargo test --lib s7b0c_v16_` —
  **20 passed, 0 failed, 5 ignored** (the previous 19 plus the new test; static
  count at `2de6da9`: 25 `#[test]`, 5 `#[ignore]`). Python
  `selftest_s7b0c_v16.py` — **136 assertions, 0 errors**
  (`SELFTEST_RESULT.json` unchanged; it does not cover `stage_for`).
- No other change: no analyzer, gates, self-test, seed, candidate, schema,
  runtime, default-stream, zero-RNG, PATH_IDENTITY, or runner change.

## Frozen hashes

| variable | sha256 |
|---|---|
| `PROBE_TREE_V16_SHA256` (181 files at `PROBE_COMMIT3`) | `00ffadbec1150a52af8fcd906d6b95c914cd1e16665169097c5ebabc09291b1b` |
| `MANIFEST_V16_SHA256` (`MANIFEST_V16.md`) | `e812c7b14ee738e2a57229e19c3df5425899ba609002be17ed5aaf47b4705c12` |
| FREEZE_JSON_V16_SHA256 (`run/FREEZE_V16.json`) | `f71597ed9989ec643b2220aef6aafdb41c414f357ab36ebeec0868bb4a9bff4b` |
| `ANALYZER_V16_SHA256` = `GATES_V16_SHA256` | `3fbedc82b56f898d5281736b55f6ae49d261a292daab163863cf7b826290345f` |
| `GATE_SELFTEST_V16_SHA256` | `f83d48e60578e9e24c2d6e7d803dbf5f2f0c3740bc1aad94cd080879e47e3e2a` |
| `SELFTEST_RESULT_SHA256` | `a023dd14f51f6c009dd411739f4a50e7cfab7fe510a48f2c31733f0f50c29efe` |
| `SEEDS_V16_SHA256` | `2b4edcf76b7182fa90adf30cef5d321f2306b097c2acdf4dca5cfa470f912c6f` |
| `CANDIDATES_V16_SHA256` | `8a46aefab1b60f062d92d52c9abe35209bf1bc30072dedaf125cbf392ff035e4` |
| `PATH_IDENTITY_V16_SHA256` (unchanged) | `d6695b515095dc4dfaa0662b898767cba484bcc724541deae2361b1bc5e11a3e` |
| `RUNTIME_BUDGET_V16_SHA256` | `96f1fa2c6eb1ec491d63d52db1ca680712f9cf524093747d7ccce741a3c02137` |
| `DEFAULT_BUILD_STREAM_V16_SHA256` | `23b276295924e0eabb0716282a52ea14794eeedf77f39299bb5f41b65c78172a` |
| `SCHEMA_V16_SHA256` | `0dcfb22069e22c860cc3b7037d40ffbf839b965c91043ea4bc504a4fc1dc6055` |
| `RUN_STAGE_V16_SHA256` (unchanged) | `80104dca11212fa77d14561499bb3f53a3d6b5c3945d2ae2a085f912e486dff3` |
| `ZERO_RNG_V16_SHA256` | `6ff85f1aec319015f45ac43f9dacfb851f98455027b8a62569d4001d6ce6c18e` |
| `IDENTITY_EVIDENCE_SHA256` | `34a01135e8bc1f57d23508cc3d49d0e0075dcfe5d865e52c54fa7d0e1c6e6c7e` |
| `BUILD_RAW_V16_SHA256` | `35674390094ed704870e7f4807dfbfbe0579d673bddf791b68f01cc133dddefd` |
| `PROBE_HOOK_SHA256` (v16.1a) | `6e718b6bd0600fd666ca846f17ee4cb18bbfbcdadcbad55581aef53efadd614f` |
| `MOTION_SHA256` | `2b6667f177d4ceb300d87707191543fd7e60971cca6e537a397cdf705e56ce47` |
| `LIB_SHA256` | `1c11f4ced4c4720218631242801f92f896605d7e99ba9407b500960795d9e8ec` |
| `PROBE_TREE_HASH_SCRIPT_SHA256` | `c3883686e46e330345c805a1a97321143c226122dbb7a263f3561ace5b912ddd` |
| `V15_PROBE_SHA256` (byte-identical; not a v16.1 probe) | `6fa97f5525b4b8c37f333387f0399d72c63a27017a1272378e23423d25bca256` |
| `DEFINITION_PATHS_V16_SHA256` (v16.1a packet) | `0c837e75ccebed5fe749912a251e7a6e2d50ce14993f85faf236578773c0d2ef` |
| `FRESHNESS_V16_SHA256` (v16.1a) | `7c012e6777d736f6a021846d7aceda991c14027120c9f8a659dd636efdc40c1a` |
| `INDEPENDENT_SCAN_V16_SHA256` (v16.1a) | `5b0c8d7e32421da6e8f9fe889bd44957a8fc250c0eba0347b55a609086ba2a81` |
| `SCAN_SCRIPT_V16_SHA256` (unchanged; no rule change) | `f6f68b2cd28298ab5528efe899071e4d9763795d634509a15b445c4af26fdcd7` |
| `HISTORICAL_CONSUMED_V16_SHA256` | `d5dcd839df90b3e046e02e0c25cabbc042eb6df8df114d874442f4160b5ca914` |
| `NEGATIVE_CONTROLS_V16_SHA256` | `0d1e3a11d5380a674153b0be698bef086cb3da6278e1491fd7a5fab5d7add0f5` |
| `CONTROLS_V16_SHA256` | `b919c666d80d7a5424259c6c1289bd48f4cae0d825ee1b67becc4a9019bae590` |

All unchanged evidence hashes were recomputed at `2de6da9` and compared to the
superseded packet values; the only changed probe-tree file is
`engine/src/s7b0c_probe_v16.rs` (`PROBE_HOOK_SHA256`), as intended. The abort
archive hashes are results evidence, not probe definitions.

## Probe-tree manifest recipe

`PROBE_TREE_V16_SHA256` is `sha256(concat(sorted(relative_path + "\0" +
sha256(blob) + "\n")))` over the 181 files at `PROBE_COMMIT3` under `engine/` and
`openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/`, excluding
`MANIFEST.md`/`MANIFEST_V16.md`, `FREEZE.json`/`FREEZE_V16.json`,
`PROBE_TREE_SHA256.txt`, stage `results/` trees, `.git`, `target`, `node_modules`,
and `__pycache__`. Reproduce with
`python3 openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/probe_tree_hash_v16.py --root . --commit 2de6da9b57c3684926e10cf10e2af1106df4d3d6`.
`MANIFEST_V16.md` enumerates all 181 `relative_path`/`sha256` pairs (git blob
hashes at `2de6da9`) and is detached (it cannot contain its own hash). The same
recipe over the manifest's table reproduces `00ffadbe…`.

## Probe-freeze freshness

- The v16.1 r2 6.2 scan was rerun at the v16.1a probe freeze against the
  regenerated `notes/probes/s7b0-v16-freeze/DEFINITION_PATHS_V16.json`
  (sha256 `0c837e75ccebed5fe749912a251e7a6e2d50ce14993f85faf236578773c0d2ef`, `208` entries,
  `204` hash-pinned): all 181 probe-tree files are pinned
  with their `2de6da9` hashes (including the new probe source), the v16 probe
  directory and detached manifest are `DEFINITION`, and the v15.1 probe
  source/run/pilot results and the whole v12 prefix are `HISTORICAL_CONSUMED`.
  The definition prefixes use the probe directory with a trailing slash, so the
  stage results root
  `notes/probes/s7b0-v16-results/` and the aborted-attempt archive
  `notes/probes/s7b0-v16-results-archive/` are **not** definitions and are not
  silently whitelisted. The frozen `seed_context_scan.py`
  (sha256 `f6f68b2c…`) is unchanged; **no scan rule was changed**.
- Primary scan `7c012e6777d736f6a021846d7aceda991c14027120c9f8a659dd636efdc40c1a`: `FILES_SCANNED=2471`,
  `HITS_TOTAL=2809`, `HITS_DEFINITION=2797`,
  `HITS_HISTORICAL_CONSUMED=455`,
  `HITS_SOURCE_RANGE=12`, `HITS_DECIMAL_FALSE_POSITIVE=0`, **`HITS_USE=0`**,
  **`USE_6801_7500=0`**, `HISTORICAL_VERIFY_OK=true`,
  `DEFINITION_HASHES_OK=true`. The v12 results/prefix trees and the v15.1 run and
  pilot-results trees recompute to their frozen hashes (249/270/21/17 files). The
  frozen script statically labels its header "design freeze"; the recorded bytes
  are the v16.1a probe-freeze invocation
  (`SCAN_ROOT=/root/code/pitchcraft-s7b0c-v16a-freeze`).
- Independent scan `5b0c8d7e32421da6e8f9fe889bd44957a8fc250c0eba0347b55a609086ba2a81` (frozen
  `independent_scan.sh`, a different `git grep`/`grep -P` regex):
  `FILES_SCANNED=2465`,
  `RAW_SEED_CONTEXT_HITS=523`,
  `NON_DEFINITION_HITS=17`, **`INDEPENDENT_USE=0`**,
  **`INDEPENDENT_USE_6801_7500=0`**, `INDEPENDENT_OK=true`. Raw non-definition
  hits are 6 v16 probe-source stage-definition comments, 1 abort-archive path
  reference in this signoff (a source path containing the seed-window directory
  name), and 10 source-path line references; the frozen source-range/decimal rules
  remove them and the residual list is empty.
- Both scans were rerun at `FREEZE_COMMIT3A`; the outputs are byte-identical to
  the recorded hashes. No real use was found; **no STOP**.

## S7b-0a identity / default-stream / zero-RNG / pass-caught / PATH_IDENTITY /
## test-the-test / runner status

- **S7b-0a identity and default stream.** `IDENTITY_EVIDENCE.txt`
  (sha256 `34a01135…6c7e`) records `cargo test --lib s7b0a_`: 22 passed, 0 failed,
  0 ignored at the implementation commit, including
  `s7b0a_identity_default_build_event_stream_matches_a777521` and
  `s7b0a_stripped_source_hash_recorded`. `DEFAULT_BUILD_STREAM_V16_SHA256`
  (`23b27629…`) pins the default `ShotSetupMode::Off` identity to `a777521` plus
  the `5ee42ee` Off default; inherited stream hashes are seed42/300 s
  `bde5c2e7…` and seed401/5400 s `4cf14e3f…`. All v16.1 additions are inside
  `S7B0C_TEST_ONLY` spans and/or `#[cfg(all(test))]`; the v16.1a change is one
  test-only `stage_for` arm plus a non-ignored test.
- **Zero-RNG.** `ZERO_RNG_V16.json` (sha256 `6ff85f1a…`, unchanged) defines
  per-seed `zero_rng_checks`/`zero_rng_violations` and per-decision/entry/window
  `zero_rng_ok`; the probe injection, M1 phase law, S1 configuration, nominal
  reference replay, and per-beat reference consume no RNG. Violations must be 0
  (`STOP` otherwise). The v16.1a fix adds no RNG.
- **Pass-caught source guard.** `s7b0c_v16_source_guard_and_path_identity` scans
  every `start_shot_setup(` call site in `engine/src/lib.rs`, requires exactly one
  adjacent probe hook per production ShotSetup creation, and does not hardcode
  line numbers (unchanged; `engine/src/lib.rs` is unchanged).
- **PATH_IDENTITY.** `PATH_IDENTITY_V16.json`
  (sha256 `d6695b515095dc4dfaa0662b898767cba484bcc724541deae2361b1bc5e11a3e`,
  unchanged) records the single shared path `run_window ->
  match_events_with_probe -> scheduler_advance ShotSetup arm ->
  integrate_shot_setup_segment`, the same argument vector for all stages, one
  `match_events_with_probe` call in the stage path, no
  `integrate_shot_setup_segment` call in the probe module, the frozen stage
  windows (pilot 6841, 6842, 6843; calibration 6801 to 6840 and sentinel 6880;
  selection 6901 to 6940; extension 6941 to 6980; terminal 7001 to 7200), and the
  freeze-commit guard semantics.
- **Test-the-test / collection-first.**
  `s7b0c_v16_collection_first_test_the_test_and_env_refusal` verifies the seven
  arms and six forced levels are collected regardless of early failures,
  `arms_collected=7`, `raw_files=21`, `forced_levels_collected=6`, and that
  `S7B0C_TEST_INJECT_*` is refused. The v16.1a mapping test adds only the
  stage-mapping regression with negative controls; it does not simulate a seed.
- **Runner status precedence.** `RUN_STAGE_V16_SHA256` (`80104dca…`, unchanged) is
  the fixed runner: `set -o pipefail`, single-freeze-commit/HEAD guards,
  six-path diff, probe-tree recomputation at HEAD
  (`00ffadbe…`), manifest/FREEZE signature boundary, results-root-only
  clean-tree exclusion, `python3 -B` importlib status, `S7B0C_TEST_INJECT_*`
  refusal, raw-header commit/tree/manifest checks, `cargo_failed` forbidding gate
  evaluation, and the pilot runtime STOP above 108 s per candidate seed. The
  runner accepts exactly the six-path v16.1a freeze commit after `2de6da9`; the
  probe tree changes only because `engine/src/s7b0c_probe_v16.rs` changed.

## Pre-pilot gate: the `09254ef` gate is stale for this tree

- The signed pre-pilot gate in records commit `09254ef` is the release full-lib
  suite on the frozen tree:
  `cargo test --release --lib --no-fail-fast -- --test-threads=4`, log
  `notes/s7b-v16-prepilot-gate-release.log` sha256
  `44010c9642994841b27fd5114aa563a4545cc69e5be7165096a3856c6ca36411`, literal
  result `446 passed; 0 failed; 24 ignored; 0 filtered out`, `CARGO_EXIT=0`. It
  was signed for `FREEZE_COMMIT2=7064b68` / `PROBE_COMMIT2=bad345d`, whose engine
  source is byte-identical to `d632630`.
- It is **stale for `2de6da9`**: the v16.1a probe commit changes
  `engine/src/s7b0c_probe_v16.rs`
  (`0695368b…` -> `6e718b6b…`), so the previous gate does not cover this tree.
  A **fresh full-lib gate on the corrected tree** is required (release profile
  under the same coordinator profile waiver; no skip, no denominator change, no
  physical threshold/seed/window relaxation). It is running/unconfirmed at freeze
  time: `/tmp/v16.1a_prepilot_gate.log`, started `2026-12-14T15:48:06+08:00` at
  commit `2de6da9`. It is **not** claimed green here.
- **The pilot is locked.** Pilot seeds 6841, 6842, 6843 may run only after (a)
  this v16.1a signoff is accepted (independent review ACCEPT per the errata
  checklist) and (b) the fresh corrected-tree full-lib gate is green and its log
  is hashed. No physical threshold, seed, or window is relaxed.

## Locks and scope

- **No v16.1a stage seed has run**: no pilot/calibration/sentinel/selection/
  extension/terminal seed, no results tree, and no cargo run by this packet. The
  aborted `7064b68` attempt is zero-data and is not reused.
- **No physical threshold or mechanism change.** `0.30/0.25/0.10/0.80/2.2/2.14/
  0.90/1.052/3·SE`, `0.60/0.80/0.10`, and the report-only `0.165` retain their r2
  values and roles. No candidate, arm, `K_i` law, population, window, analyzer, or
  gate definition changed. The v15.1 probe is byte-identical (`6fa97f55…`);
  v15.1/v12 frozen bytes and the v15.1 pilot results tree are untouched.
- **No production behavior change** outside the `S7B0C_TEST_ONLY`/test-only probe
  scope; `ShotSetupMode::Off` remains the default. No push. S6 remains STOPPED;
  6.29 is blocked by S6 and S7. No sync/archive claim.
- The three freshness files are
  `notes/probes/s7b0-v16-freeze/DEFINITION_PATHS_V16.json`,
  `notes/probes/s7b0-v16-freeze/FRESHNESS_SCAN.txt`, and
  `notes/probes/s7b0-v16-freeze/INDEPENDENT_SCAN.txt`; they are outside the
  probe-tree roots and are not part of `PROBE_TREE_V16_SHA256`.

## Signed

v16.1a probe-freeze packet prepared by the prep session on 2026-12-14 under the
coordinator's instruction and the signed harness errata/addendum. Effective for
the pilot only after independent review acceptance of this packet and a green
fresh full-lib gate on the corrected `2de6da9` tree; the gate is running and not
confirmed at freeze time. This signoff does not authorize calibration, selection,
terminal, S7b-engine, or any v16.1a pass claim. **STOP/deviation: none.**
