# S7b v16.1 probe freeze 签收（reissued at `bad345d`, 2026-12-14）

- **Status: PROBE FREEZE ONLY (reissued).** No v16.1 seed has run for this packet:
  no pilot, calibration, selection, extension, terminal, or any stage seed; no
  results tree; no push. The probe code tree is frozen at `PROBE_COMMIT2`; the
  `FREEZE_COMMIT2` diff is exactly the six freeze-packet paths (all additions).
- **Supersedes the rejected packet `b67161c`** in
  `/root/code/pitchcraft-s7b0c-v16` (branch `s7b0c-v16/2026-12-14`). Reason: its
  frozen stage runner required `HEAD == PROBE_COMMIT` while also requiring
  `FREEZE_V16.json`, which exists only at the freeze commit; no git state satisfied
  both, so no stage could start. The independent probe-freeze packet review
  `/tmp/v16.1-probe-freeze-packet-review.md`
  (sha256 `3084980a6e658eac187fada815844ea7732e70ca33e915911d6c2dd3340f6b5a`)
  **REJECTed** that packet on exactly this blocker. No stage seed ran under
  `b67161c`, and no results tree was produced. The old packet is not reused or
  copied blindly: this packet was regenerated from `bad345d` with a new manifest,
  FREEZE JSON, signoff, definition set, and freshness scans.
- **Worktree/branch**: `/root/code/pitchcraft-s7b0c-v16b`, branch
  `s7b0c-v16/2026-12-14b`; created directly at `d632630`; `git status --porcelain`
  empty before the freeze commit; main checkout `/root/code/pitchcraft` untouched.
- **Design freeze**: `V16_FREEZE_COMMIT=371ea989c0b01445b086bfbdb08348685daf3a04`
  (`371ea98`); canonical r2 prereg
  `23a2dcdac29abe6cabf699770941ba5a23cd18388dd03492391c66235e40e886`; errata r2
  `f169d9f5a09820bf25eaff1edab41966598d71e7cde9693a4f0f755e95fcf99d`; response
  matrix `ed754952a7591335aa84316b4249b98926faab097ab2a841364c07ec86e69fc8`;
  design signoff `0f541c3fd72c913bb84df8f65e6bb820dbbda32945e277323118a395ec5a0ad1`.
- **Commits**: `074760c` (design-freeze record and owner addendum), `21d3522`
  (fresh v16.1 probe), `6074ae1` (four probe-review must-fixes), `d632630`
  (test-only env-mutex serialization), **`PROBE_COMMIT2=bad345d`** (runner
  freeze-commit acceptance fix). `bad345d` parent is `d632630`; the branch contains
  no other change.
- **`FREEZE_COMMIT2`** = the local commit containing `MANIFEST_V16.md`,
  `run/FREEZE_V16.json`, this signoff, and the three probe-freeze freshness files;
  exactly one commit after `PROBE_COMMIT2`, and no seed ran between them. The hash
  is self-referential for this file and is recorded in the commit message and the
  delivery report. The probe code tree at `FREEZE_COMMIT2` recomputes to the same
  `PROBE_TREE_V16_SHA256`.

## PROBE_COMMIT2 and the exact runner fix

`bad345d` changes exactly two probe-tree files (42 insertions, 5 deletions); no
engine, probe source, analyzer, gates, self-test, seed, candidate, or threshold
change:

| file | before (`d632630`) | after (`bad345d`) |
|---|---|---|
| `run/run_stage_v16.sh` | `4263a7d967fd61bb000975f79cb2b43a4dfe0af5099200e4457b74dc93c47309` | `80104dca11212fa77d14561499bb3f53a3d6b5c3945d2ae2a085f912e486dff3` |
| `run/PATH_IDENTITY_V16.json` | `b538d15fbb9256eaece70bc48f9bac206b1b5881070221976b0c1fd93166e06d` | `d6695b515095dc4dfaa0662b898767cba484bcc724541deae2361b1bc5e11a3e` |

The runner fix replaces the impossible `HEAD == PROBE_COMMIT` guard with the v15.1
freeze-commit acceptance pattern and closes the related gaps:

1. accept exactly one commit after `PROBE_COMMIT` (`git rev-list --count` = 1);
2. pin `git diff --name-only PROBE_COMMIT..HEAD` to exactly the six freeze-packet
   paths (sorted), refusing any other changed path;
3. recompute the probe tree at `HEAD` with `probe_tree_hash_v16.py --commit HEAD`
   and require equality with `FREEZE_V16.json.probe_tree` (the real
   no-unfrozen-probe-code guard);
4. check the detached-manifest signature boundary:
   `sha256(MANIFEST_V16.md) == FREEZE_V16.json.manifest` and
   `sha256(FREEZE_V16.json)` equals the 64-hex value recorded on the
   `FREEZE_JSON_V16_SHA256` line of this signoff;
5. clean-tree guard excludes exactly
   `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16-results` (the
   stage output root, outside `PROBE_TREE_V16`); anything else still refuses;
6. the importlib status step uses `python3 -I -B`, so importing the analyzer does
   not write `run/__pycache__` and cannot self-block a retry;
7. `PATH_IDENTITY_V16.json` documents the corrected guard semantics.

No physical threshold, mechanism, candidate, arm, population, window, `K_i` law,
analyzer, gate, or seed definition changed. `PROBE_TREE_V16_SHA256` changes only
because the runner and PATH_IDENTITY bytes are inside the frozen probe tree.

## Probe implementation review

- First probe review artifact `/tmp/v16.1-probe-review.md`
  sha256 `8931fc9e396ba363508f454c89c6d3badb0d194e746a0691f0d888b7d28f5f5d`:
  **REJECT** at `21d3522` (four must-fixes). Review prompt
  `/tmp/v16.1-probe-review-prompt.md`
  sha256 `9173841da5975a75b763894a179355faf44f3981341d8ad0208aac2f69f82943`.
- Re-review at `6074ae1`: **ACCEPT** (coordinator delivery, 2026-12-14, external
  [P2]; no standalone re-review file was delivered). `d632630` is the post-ACCEPT
  test-only serialization of the env-mutating selftests; `bad345d` changes only
  the runner/PATH_IDENTITY guard, not probe or gate behavior.
- The four must-fixes remain present in the frozen tree:
  `s7b0c_v16_s1_multiteration_finalize_recomputes_predicted`,
  `s7b0c_v16_window_rec_pair_gate_and_unique_keys`,
  `s7b0c_v16_incomplete_drive_path_checks`, the schema window/`pair_rows`/
  `pair_decision_rows`/`trigger_only`/`pair_post_pred_m` fields, drive-scoped unique
  keys, and the shared `ENV_MUTEX` serialization.

## Frozen hashes

| variable | sha256 |
|---|---|
| `PROBE_TREE_V16_SHA256` (181 files at `PROBE_COMMIT2`) | `42db5b707bb53bb7dcc17b51c32daaf27d574b3ce8f6c2b9ec0819eee95159dd` |
| `MANIFEST_V16_SHA256` (`MANIFEST_V16.md`) | `8037e7307bccb5f26f67a245b7fdd8af9a9a6532ccd624ac7d5292dc1e9847ff` |
| FREEZE_JSON_V16_SHA256 (`run/FREEZE_V16.json`) | `d4be8221e2852b6bc9cfe00d35753e7bc15d93e99fe08abc7fc26b3b4a581cde` |
| `ANALYZER_V16_SHA256` = `GATES_V16_SHA256` | `3fbedc82b56f898d5281736b55f6ae49d261a292daab163863cf7b826290345f` |
| `GATE_SELFTEST_V16_SHA256` | `f83d48e60578e9e24c2d6e7d803dbf5f2f0c3740bc1aad94cd080879e47e3e2a` |
| `SELFTEST_RESULT_SHA256` | `a023dd14f51f6c009dd411739f4a50e7cfab7fe510a48f2c31733f0f50c29efe` |
| `SEEDS_V16_SHA256` | `2b4edcf76b7182fa90adf30cef5d321f2306b097c2acdf4dca5cfa470f912c6f` |
| `CANDIDATES_V16_SHA256` | `8a46aefab1b60f062d92d52c9abe35209bf1bc30072dedaf125cbf392ff035e4` |
| `PATH_IDENTITY_V16_SHA256` (fixed) | `d6695b515095dc4dfaa0662b898767cba484bcc724541deae2361b1bc5e11a3e` |
| `RUNTIME_BUDGET_V16_SHA256` | `96f1fa2c6eb1ec491d63d52db1ca680712f9cf524093747d7ccce741a3c02137` |
| `DEFAULT_BUILD_STREAM_V16_SHA256` | `23b276295924e0eabb0716282a52ea14794eeedf77f39299bb5f41b65c78172a` |
| `SCHEMA_V16_SHA256` | `0dcfb22069e22c860cc3b7037d40ffbf839b965c91043ea4bc504a4fc1dc6055` |
| `RUN_STAGE_V16_SHA256` (fixed) | `80104dca11212fa77d14561499bb3f53a3d6b5c3945d2ae2a085f912e486dff3` |
| `ZERO_RNG_V16_SHA256` | `6ff85f1aec319015f45ac43f9dacfb851f98455027b8a62569d4001d6ce6c18e` |
| `IDENTITY_EVIDENCE_SHA256` | `34a01135e8bc1f57d23508cc3d49d0e0075dcfe5d865e52c54fa7d0e1c6e6c7e` |
| `BUILD_RAW_V16_SHA256` | `35674390094ed704870e7f4807dfbfbe0579d673bddf791b68f01cc133dddefd` |
| `PROBE_HOOK_SHA256` (`engine/src/s7b0c_probe_v16.rs`) | `0695368b575e3744df0778b1e35eaef8a27999b839b8d64208dbebbb242c6698` |
| `MOTION_SHA256` (`engine/src/motion.rs`) | `2b6667f177d4ceb300d87707191543fd7e60971cca6e537a397cdf705e56ce47` |
| `LIB_SHA256` (`engine/src/lib.rs`) | `1c11f4ced4c4720218631242801f92f896605d7e99ba9407b500960795d9e8ec` |
| `PROBE_TREE_HASH_SCRIPT_SHA256` | `c3883686e46e330345c805a1a97321143c226122dbb7a263f3561ace5b912ddd` |
| `V15_PROBE_SHA256` (byte-identical; not a v16.1 probe) | `6fa97f5525b4b8c37f333387f0399d72c63a27017a1272378e23423d25bca256` |
| `DEFINITION_PATHS_V16_SHA256` (reissued packet) | `1a89dce91803d00d7b2b4dfc96d5748f09e2ae2e31c027e6420fefe40289af28` |
| `FRESHNESS_V16_SHA256` (reissued probe freeze) | `36c6b49bf70bea90edd1348d63c144e07c0b64dc242f5c4045a940fb70cfe218` |
| `INDEPENDENT_SCAN_V16_SHA256` (reissued probe freeze) | `1c49a7e1157137ebf0ec3103333e8e3478290472b5282245a55243f8f546c094` |
| `SCAN_SCRIPT_V16_SHA256` | `f6f68b2cd28298ab5528efe899071e4d9763795d634509a15b445c4af26fdcd7` |
| `HISTORICAL_CONSUMED_V16_SHA256` | `d5dcd839df90b3e046e02e0c25cabbc042eb6df8df114d874442f4160b5ca914` |
| `NEGATIVE_CONTROLS_V16_SHA256` | `0d1e3a11d5380a674153b0be698bef086cb3da6278e1491fd7a5fab5d7add0f5` |
| `CONTROLS_V16_SHA256` | `b919c666d80d7a5424259c6c1289bd48f4cae0d825ee1b67becc4a9019bae590` |

**Reissue provenance.** Every evidence hash above was recomputed from the
`bad345d` git blobs, not copied from the superseded packet. The recomputation
matches the superseded packet's values for analyzer/gates, gate self-test and
result, seeds, candidates, runtime budget, default build stream, schema, zero-RNG,
identity evidence, build_raw, probe/motion/lib, the probe-tree hash script, the
scan scripts, controls, and the v15.1 probe. Only `RUN_STAGE_V16_SHA256` and
`PATH_IDENTITY_V16_SHA256` changed (the runner fix); the new probe tree aggregate
is `42db5b70…`.

## Probe-tree manifest recipe

`PROBE_TREE_V16_SHA256` is `sha256(concat(sorted(relative_path + "\0" +
sha256(blob) + "\n")))` over the 181 files at `PROBE_COMMIT2` under `engine/` and
`openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/`, excluding
`MANIFEST.md`/`MANIFEST_V16.md`, `FREEZE.json`/`FREEZE_V16.json`,
`PROBE_TREE_SHA256.txt`, stage `results/` trees, `.git`, `target`, `node_modules`,
and `__pycache__`. Reproduce with
`python3 openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/probe_tree_hash_v16.py --root . --commit bad345dc6103b7743e45dd9769ad04bbbefed05b`.
`MANIFEST_V16.md` enumerates all 181 `relative_path`/`sha256` pairs (git blob
hashes at `bad345d`) and is detached (it cannot contain its own hash). The same
recipe over the manifest's table reproduces `42db5b70…`.

## Runner-fix verification (sentinel guard tests; no stage seeds)

The fix was verified with `/tmp/v16b-guard-harness/guard_test.py`
(sha256 `19895c044df188f867c77da14de766e1837b939341b6ac2f22dac715a0866719`); its
log `/tmp/v16b-guard-harness.log`
(sha256 `db880ada30efe67b164e94c7e17365d632a7e27628add7d15e26e42f59c964f6`)
records **ALL GUARD TESTS PASSED (11/11)**. The harness copies the runner to a
temporary worktree and replaces the cargo invocation with an inert sentinel
(`WOULD_RUN_CARGO`), so no stage seed and no stage cargo run occurred:

- `a1` `HEAD=d632630` without `FREEZE_V16.json`: exit 3, no sentinel.
- `a2` `HEAD=d632630` with a `FREEZE_V16.json`: exit 3, no sentinel.
- `c-real` a real freeze commit (`HEAD=b67161c`, the superseded packet's freeze
  commit): exit 0, sentinel reached. This is the **one-real-freeze-commit
  acceptance** test.
- `c-sim` a simulated single freeze commit after `PROBE_COMMIT2=bad345d` with the
  six allowed paths: exit 0, sentinel reached; the simulated probe tree at
  `PROBE_COMMIT2` is `42db5b70…` over 181 files.
- `b` a dirty probe file: exit 3, no sentinel.
- an extra changed path in the freeze commit, a wrong `probe_tree`, a wrong
  manifest hash, a wrong FREEZE hash, and two commits after `PROBE_COMMIT`: all
  exit 3, no sentinel.
- `-B` pycache demo: without `-B` the import writes `__pycache__`; with `-B` it does
  not.

No stage seed, no pilot/calibration/selection/extension/terminal seed, and no
results tree were created. The runner's refusal precedence and status behavior are
unchanged.

## Frozen stage-runner semantics

A stage may start only from the single signed freeze commit: `HEAD` is exactly one
commit after `PROBE_COMMIT2`, the diff is exactly the six allowed freeze-packet
paths, the probe tree recomputed at `HEAD` equals `42db5b70…`, the manifest hash
equals `FREEZE_V16.json.manifest`, the FREEZE hash equals the
`FREEZE_JSON_V16_SHA256` line in this signoff, and the working tree is clean
except the `notes/probes/s7b0-v16-results` stage-output root. The importlib status
step runs with `-B`. Any later commit, extra path, probe-tree change, hash
mismatch, stray `S7B0C_TEST_INJECT_*`, or dirty file outside the results root
refuses with exit 3 (environment refusal exit 2); cargo failure is preserved and
forbids gate evaluation.

## Probe-freeze freshness

- The v16.1 r2 6.2 scan was rerun at the reissued probe freeze against the
  regenerated `notes/probes/s7b0-v16-freeze/DEFINITION_PATHS_V16.json`
  (sha256 `1a89dce91803d00d7b2b4dfc96d5748f09e2ae2e31c027e6420fefe40289af28`, `208` entries,
  `204` hash-pinned): every v16.1 probe source, run
  script, schema, seed list and candidate file (with its `bad345d` hash, including
  the fixed `run_stage_v16.sh` and `PATH_IDENTITY_V16.json`) and the detached
  manifest are `DEFINITION`; the v15.1 probe source/run/pilot results and the whole
  v12 prefix (`PROBE_TREE_SHA256=bc2f1ead…2d20`,
  `RESULTS_TREE_SHA256=da2fc37b…ca491`) are `HISTORICAL_CONSUMED`; negative
  controls pass.
- Primary scan `36c6b49bf70bea90edd1348d63c144e07c0b64dc242f5c4045a940fb70cfe218`: `FILES_SCANNED=2471`,
  `HITS_TOTAL=2807`, `HITS_DEFINITION=2795`,
  `HITS_HISTORICAL_CONSUMED=455`,
  `HITS_SOURCE_RANGE=12`, `HITS_DECIMAL_FALSE_POSITIVE=0`, **`HITS_USE=0`**,
  **`USE_6801_7500=0`**, `HISTORICAL_VERIFY_OK=true`,
  `DEFINITION_HASHES_OK=true`. The v12 results/prefix trees and the v15.1 run and
  pilot-results trees recompute to their frozen hashes (249/270/21/17 files).
  The frozen `seed_context_scan.py` statically labels its header "design freeze";
  the recorded bytes are the reissued probe-freeze invocation
  (`SCAN_ROOT=/root/code/pitchcraft-s7b0c-v16b`), not the design-freeze output.
- Independent scan `1c49a7e1157137ebf0ec3103333e8e3478290472b5282245a55243f8f546c094` (frozen
  `independent_scan.sh`, a different `git grep`/`grep -P` regex):
  `FILES_SCANNED=2465`,
  `RAW_SEED_CONTEXT_HITS=521`,
  `NON_DEFINITION_HITS=16`, **`INDEPENDENT_USE=0`**,
  **`INDEPENDENT_USE_6801_7500=0`**, `INDEPENDENT_OK=true`. The raw
  non-definition hits are the documented v16 probe-source stage-definition
  comments (r2 6.2 classifies the v16 probe source as `DEFINITION`) and
  source-path line references; the frozen source-range/decimal rules remove them
  and the residual list is empty.
- Both scans were rerun at `FREEZE_COMMIT2`; the outputs are byte-identical to the
  recorded hashes above, and the tree stays clean. No real use was found; **no
  STOP**.

## S7b-0a identity / default-stream / zero-RNG / pass-caught / PATH_IDENTITY /
## test-the-test / runner status

- **S7b-0a identity and default stream.** `IDENTITY_EVIDENCE.txt`
  (sha256 `34a01135…6c7e`) records `cargo test --lib s7b0a_`: 22 passed, 0 failed,
  0 ignored (189.76 s at the implementation commit), including
  `s7b0a_identity_default_build_event_stream_matches_a777521` and
  `s7b0a_stripped_source_hash_recorded`. `DEFAULT_BUILD_STREAM_V16_SHA256`
  (`23b27629…`) pins the default `ShotSetupMode::Off` identity to `a777521` plus
  the `5ee42ee` Off default; inherited stream hashes are seed42/300 s
  `bde5c2e7…` and seed401/5400 s `4cf14e3f…`. All v16.1 additions are inside
  `S7B0C_TEST_ONLY` spans and/or `#[cfg(all(test))]`.
- **Zero-RNG.** `ZERO_RNG_V16.json` (sha256 `6ff85f1a…`) defines per-seed
  `zero_rng_checks`/`zero_rng_violations` and per-decision/entry/window
  `zero_rng_ok`; `rng_state_of` is captured around every shared ShotSetup segment;
  probe injection, M1 phase law, S1 configuration, nominal reference replay, and
  the per-beat reference consume no RNG. Violations must be 0 (`STOP` otherwise).
- **Pass-caught source guard.** `s7b0c_v16_source_guard_and_path_identity` scans
  every `start_shot_setup(` call site in `engine/src/lib.rs`, requires exactly one
  adjacent probe hook per production ShotSetup creation, and does not hardcode
  line numbers. `s7b0c_v16_default_off_and_pass_caught_origin` covers the
  `pass_caught` origin and the default-Off path.
- **PATH_IDENTITY.** `PATH_IDENTITY_V16.json`
  (sha256 `d6695b515095dc4dfaa0662b898767cba484bcc724541deae2361b1bc5e11a3e`)
  records the single shared path `run_window -> match_events_with_probe ->
  scheduler_advance ShotSetup arm -> integrate_shot_setup_segment`, the same
  argument vector for all stages, one `match_events_with_probe` call in the stage
  path, no `integrate_shot_setup_segment` call in the probe module, the frozen
  stage windows (pilot seeds 6841, 6842, 6843; calibration seeds 6801 to 6840 and
  sentinel 6880; selection seeds 6901 to 6940; extension 6941 to 6980; terminal
  7001 to 7200), and the corrected freeze-commit guard text.
- **Test-the-test / collection-first.**
  `s7b0c_v16_collection_first_test_the_test_and_env_refusal` verifies the seven
  arms and six forced levels are collected regardless of early failures,
  `arms_collected=7`, `raw_files=21`, `forced_levels_collected=6`, and that
  `S7B0C_TEST_INJECT_*` is refused.
  `s7b0c_v16_forced_lateral_and_other_player_fixtures` covers the six forced
  lateral levels and the forced other-player fixture on the actual S1 path (no
  no-S1 shadow). `s7b0c_v16_reference_per_beat_and_mutation` covers the
  carrier-only per-beat reference (`ref_beat_y` with M1 align/y_entry flags) and
  the mutation red path.
- **Runner status precedence.** `RUN_STAGE_V16_SHA256` (`80104dca…`) is the fixed
  runner described above: `set -o pipefail`, single-freeze-commit/HEAD guards,
  six-path diff, probe-tree recomputation, manifest/FREEZE signature boundary,
  results-root-only clean-tree exclusion, `-B` importlib status,
  `S7B0C_TEST_INJECT_*` refusal, raw-header commit/tree/manifest checks,
  `cargo_failed` forbidding gate evaluation, and the pilot runtime STOP above
  108 s per candidate seed.
- **Targeted evidence at the frozen tree** (recorded in the
  `6074ae1`/`d632630`/`bad345d` messages and `SELFTEST_RESULT.json`; not re-run
  for this packet): `cargo test --lib s7b0c_v16_`: 19 passed, 0 failed, 5 ignored;
  `s7b0c_`: 45 passed, 0 failed, 10 ignored; `s7b0a_`: 22 passed, 0 failed;
  Python `selftest_s7b0c_v16.py`: 136 assertions, 0 errors.

## Locks and scope

- **No v16.1 stage seed has run**: no pilot, calibration, sentinel, selection,
  extension, terminal, or stage seed, and no results tree. The probe tree contains
  no results.
- **The pilot is locked.** Pilot seeds 6841, 6842, 6843 may run only after (a)
  this reissued probe-freeze signoff is accepted and (b) the pre-pilot full default
  `cargo test --lib` is green. That full suite is still running/unconfirmed at the
  time of this packet; it is a separate pre-pilot regression gate, not a
  probe-freeze definition-of-done item.
- **No physical threshold or mechanism change.** `0.30/0.25/0.10/0.80/2.2/2.14/
  0.90/1.052/3·SE`, `0.60/0.80/0.10`, and the report-only `0.165` retain their r2
  values and roles. No candidate, arm, `K_i` law, population, window, or
  analyzer/gate definition changed. The v15.1 probe is byte-identical
  (`6fa97f55…`); v15.1/v12 frozen bytes and the v15.1 pilot results tree are
  untouched.
- **No production behavior change** outside the `S7B0C_TEST_ONLY`/test-only probe
  scope; `ShotSetupMode::Off` remains the default. No push. S6 remains STOPPED;
  6.29 is blocked by S6 and S7. No sync/archive claim.
- The three freshness files are
  `notes/probes/s7b0-v16-freeze/DEFINITION_PATHS_V16.json`,
  `notes/probes/s7b0-v16-freeze/FRESHNESS_SCAN.txt`, and
  `notes/probes/s7b0-v16-freeze/INDEPENDENT_SCAN.txt`; they are outside the
  probe-tree roots and are not part of `PROBE_TREE_V16_SHA256`.

## Signed

Probe-freeze packet reissued by the v16.1 prep session on 2026-12-14 under the
coordinator's instruction. Effective for the pilot only after coordinator
acceptance of this reissued packet and a green pre-pilot full default
`cargo test --lib` run. This signoff does not authorize calibration, selection,
terminal, S7b-engine, or any v16.1 pass claim. **STOP/deviation: none.**
