# S7b-0c v16.1a probe-freeze MANIFEST (detached; v16.1a reissue; v16.1 r2 5.4/6.2/7.1/9/14.2)

- Date: 2026-12-14 (Asia/Shanghai; storage UTC 2026-12-14).
- Branch/worktree: `s7b0c-v16a-freeze` @ `/root/code/pitchcraft-s7b0c-v16a-freeze`
  (fresh worktree at `PROBE_COMMIT3`; main `/root/code/pitchcraft` untouched; local
  commits only, no push).
- Design freeze: `V16_FREEZE_COMMIT=371ea989c0b01445b086bfbdb08348685daf3a04`
  (`371ea98`); canonical r2 prereg
  `23a2dcdac29abe6cabf699770941ba5a23cd18388dd03492391c66235e40e886`, errata r2
  `f169d9f5a09820bf25eaff1edab41966598d71e7cde9693a4f0f755e95fcf99d`.
- **Supersedes `bad345d`/`7064b68`.** The accepted v16.1 packet at
  `7064b68` was accepted at the time, but the subsequent pilot invocation aborted
  before any seed simulation: `stage_for()` recognized the pilot only as the exact
  tuple `(6841, 6843)` while the frozen pilot harness calls
  `run_window(arm, seed..=seed, dur)` per seed, so all 21 stage runs panicked at the
  stage assertion before any match/RNG/raw. The abort determination is
  `notes/s7b-v16.1a-harness-errata.md`
  (sha256 `f7ce94690325935308d09c593c83ec8f7a4a664d99c17a193f8a5c4132487a34`) and
  the owner-delegated addendum `notes/s7b-v16.1a-owner-addendum.md`
  (sha256 `b8146df2b24dc66ec40992ef2e329b7f6eabc1d806bb5c4ea1f9470b0252bcb7`).
  The aborted attempt is an **aborted-attempt results record, not a design USE**:
  archive `notes/probes/s7b0-v16-results-archive/pilot-6841-6843-attempt-1/`
  (12 files + `HASHES.txt`;
  `ABORT_RESULTS_TREE_SHA256=50e1ee9992fb9ecae72d42867a853e4db71fc4396ac887559cdb2db343eac824`).
  It produced zero seed raw, zero seed outcomes, `raw_count=0`,
  `gate_allowed=false`; its six forced fixtures are incident evidence only and are
  not reused as pilot data. 6841, 6842, 6843 remain the pilot window and are not
  consumed. The archive is outside this worktree and is not whitelisted in
  `DEFINITION_PATHS`.
- **v16.1a is a harness-correction reissue within the same one M1 mechanism
  iteration.** It is not v16.2, not a second mechanism iteration, and does not
  reopen any design decision. The owner fallback is not triggered: no gate was
  evaluated in the abort, so no hard-gate failure occurred.
- Implementation: `21d3522` (fresh v16.1 probe), `6074ae1` (four probe-review
  must-fixes), `d632630` (test-only env-mutex serialization), `bad345d` (runner
  freeze-commit acceptance), **`2de6da9` (`PROBE_COMMIT3`; v16.1a stage mapping
  fix)**.
- Probe implementation review: first artifact `/tmp/v16.1-probe-review.md`
  sha256 `8931fc9e396ba363508f454c89c6d3badb0d194e746a0691f0d888b7d28f5f5d`
  (REJECT at `21d3522`); re-review at `6074ae1` **ACCEPT** (coordinator delivery,
  external [P2]). `d632630` is test-only after that ACCEPT.
- `2de6da9` changes exactly one probe-tree file and nothing else:
  `engine/src/s7b0c_probe_v16.rs`
  `0695368b575e3744df0778b1e35eaef8a27999b839b8d64208dbebbb242c6698`
  -> `6e718b6bd0600fd666ca846f17ee4cb18bbfbcdadcbad55581aef53efadd614f`
  (+31/-1). `stage_for` adds `(6841,6841) | (6842,6842) | (6843,6843)` to the
  pilot arm, and a non-ignored regression test
  `s7b0c_v16_stage_mapping_covers_pilot_singletons` covers the three singleton
  pilot ranges plus negative controls `(6844)`, `(6879)`, `(6881)`, `(6884)`,
  `(6981)`, `(7000)` => `unknown`. No other engine, analyzer, gates, self-test,
  seed, candidate, schema, runtime, default-stream, zero-RNG, PATH_IDENTITY, or
  runner change.

## PROBE_COMMIT3 / probe tree

- `PROBE_COMMIT3` = `2de6da9b57c3684926e10cf10e2af1106df4d3d6` (`2de6da9`; parent
  `bad345d`; clean tree).
- `PROBE_TREE_V16_SHA256` =
  `00ffadbec1150a52af8fcd906d6b95c914cd1e16665169097c5ebabc09291b1b` over **181 files**: sorted
  `relative_path \0 sha256(blob) \n` at `2de6da9` under `engine/` and
  `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/`, excluding
  `MANIFEST.md`/`MANIFEST_V16.md`, `FREEZE.json`/`FREEZE_V16.json`,
  `PROBE_TREE_SHA256.txt`, stage `results/` trees, `.git`, `target`,
  `node_modules`, `__pycache__`. Reproduce with
  `python3 openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/probe_tree_hash_v16.py --root . --commit 2de6da9b57c3684926e10cf10e2af1106df4d3d6`.
- `MANIFEST_V16_SHA256` is separate: the sha256 of this detached manifest, recorded
  in `run/FREEZE_V16.json` and in `notes/s7b-probe-v16-freeze-signoff.md` (a file
  cannot contain its own stable hash). The manifest is excluded from
  `PROBE_TREE_V16_SHA256`.
- `FREEZE_COMMIT3A` = the local commit containing this manifest,
  `run/FREEZE_V16.json`, the v16.1a signoff, and the three freshness files;
  exactly one commit after `PROBE_COMMIT3`; no seed ran between them. It is the
  single signed freeze commit the stage runner accepts.

## Frozen hashes

| variable | sha256 |
|---|---|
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
| `V15_PROBE_SHA256` (byte-identical) | `6fa97f5525b4b8c37f333387f0399d72c63a27017a1272378e23423d25bca256` |
| `DEFINITION_PATHS_V16_SHA256` (v16.1a packet) | `0c837e75ccebed5fe749912a251e7a6e2d50ce14993f85faf236578773c0d2ef` |
| `FRESHNESS_V16_SHA256` (v16.1a) | `7c012e6777d736f6a021846d7aceda991c14027120c9f8a659dd636efdc40c1a` |
| `INDEPENDENT_SCAN_V16_SHA256` (v16.1a) | `5b0c8d7e32421da6e8f9fe889bd44957a8fc250c0eba0347b55a609086ba2a81` |
| `SCAN_SCRIPT_V16_SHA256` (unchanged; no rule change) | `f6f68b2cd28298ab5528efe899071e4d9763795d634509a15b445c4af26fdcd7` |
| `HISTORICAL_CONSUMED_V16_SHA256` | `d5dcd839df90b3e046e02e0c25cabbc042eb6df8df114d874442f4160b5ca914` |
| `NEGATIVE_CONTROLS_V16_SHA256` | `0d1e3a11d5380a674153b0be698bef086cb3da6278e1491fd7a5fab5d7add0f5` |

All unchanged evidence hashes were recomputed at `2de6da9` and compared to the
superseded packet values; the only changed probe-tree file is
`engine/src/s7b0c_probe_v16.rs` (`PROBE_HOOK_SHA256`), as intended. The abort
archive is aborted-attempt results evidence outside this worktree and is not a
definition.

## Probe-freeze freshness

- The v16.1 r2 6.2 scan was rerun at the v16.1a probe freeze against the
  regenerated `notes/probes/s7b0-v16-freeze/DEFINITION_PATHS_V16.json`. All 181
  probe-tree files are pinned with their `2de6da9` hashes (including the new probe
  source); the v16 probe directory and detached manifest are `DEFINITION`; the
  v15.1/v12 paths remain `HISTORICAL_CONSUMED`. The aborted-attempt archive and
  the stage results root are **not** whitelisted: the definition prefix is the
  probe directory with a trailing slash, so neither the archive nor a results tree
  is a definition.
- The frozen `seed_context_scan.py` (sha256 `f6f68b2c…`) statically labels its
  header "design freeze"; the recorded output is the v16.1a probe-freeze
  invocation (`SCAN_ROOT=/root/code/pitchcraft-s7b0c-v16a-freeze`,
  `2471` files at the final packet). No scan rule changed.
- Primary scan `7c012e6777d736f6a021846d7aceda991c14027120c9f8a659dd636efdc40c1a`: `HITS_USE=0`, `USE_6801_7500=0`,
  `HISTORICAL_VERIFY_OK=true`, `DEFINITION_HASHES_OK=true`
  (204 hashed entries).
- Independent scan `5b0c8d7e32421da6e8f9fe889bd44957a8fc250c0eba0347b55a609086ba2a81`: `INDEPENDENT_USE=0`,
  `INDEPENDENT_OK=true`, 0 fresh uses in the stop window.
- Both scans were rerun at `FREEZE_COMMIT3A`; the outputs are byte-identical to
  the recorded hashes. No real use; no STOP.

## Probe tree file manifest (181 files at `PROBE_COMMIT3`)

Sorted `relative_path \0 sha256(blob) \n` recipe; the aggregate is
`PROBE_TREE_V16_SHA256=00ffadbec1150a52af8fcd906d6b95c914cd1e16665169097c5ebabc09291b1b`.

| relative path | sha256(git blob at PROBE_COMMIT3) |
|---|---|
| `engine/Cargo.lock` | `8981fd7dcf8f15f1c7b7ddd0621218a157dc49783fcc58d4d7e8d442d4464379` |
| `engine/Cargo.toml` | `52f0d68f7289c1f25a6004af1629d2061e20bd84febe43f3c8dd41b3adf1c6da` |
| `engine/src/lib.rs` | `1c11f4ced4c4720218631242801f92f896605d7e99ba9407b500960795d9e8ec` |
| `engine/src/motion.rs` | `2b6667f177d4ceb300d87707191543fd7e60971cca6e537a397cdf705e56ce47` |
| `engine/src/observation.rs` | `843bf580d86a2506f94013982473821f98e70df9854438c244b0a458898593b4` |
| `engine/src/rng.rs` | `2cf61403bc576cfc7b3d42f1b30a98c7ff04222d9a3beedeae2081f3859cd104` |
| `engine/src/s7b0c_probe.rs` | `6fa97f5525b4b8c37f333387f0399d72c63a27017a1272378e23423d25bca256` |
| `engine/src/s7b0c_probe_v16.rs` | `6e718b6bd0600fd666ca846f17ee4cb18bbfbcdadcbad55581aef53efadd614f` |
| `engine/src/wasm.rs` | `0dfb8c57186ace1c02a86c75a0c0f75021046b9efe570504f75340c1a51d41e5` |
| `engine/tests/golden-v10/seed-1.json` | `c0188d53a177b5b3af9d31f8a796115523b5b9496057765a414c5a9395df0351` |
| `engine/tests/golden-v10/seed-10.json` | `e687e1569165df2cad155b029c795a7814d517ac7ed2ac6ef08733b7dd83a4c7` |
| `engine/tests/golden-v10/seed-2.json` | `0d03bf5802cec3fff43afa57e65b1037d769b720e5707eb0eae35a076e397ef0` |
| `engine/tests/golden-v10/seed-3.json` | `8e20b46ba19b53b841f262a4c2c6ee65a9e081c8afd4908cef95bf50df023352` |
| `engine/tests/golden-v10/seed-4.json` | `4a597cf437924a4b6169ec4e457143ab1aafa8eacc2394c1b0e830916cb015b8` |
| `engine/tests/golden-v10/seed-5.json` | `b8fd4dffdbf7c71c82034f3c4b6aed004eccd42326f69af32c6a23fa4d4b5d2b` |
| `engine/tests/golden-v10/seed-6.json` | `c227c1a5426bdb5e4869ae3e5d7360c8c82dd7c1459460664cdbcc1603f45419` |
| `engine/tests/golden-v10/seed-7.json` | `14d4724d03bef7bd1455f319db0e03353428ef6cff865f40060fa01f50e58e39` |
| `engine/tests/golden-v10/seed-8.json` | `85ad21f57cf53972bdec985c907309936f11644782080f61a211b364801a43d6` |
| `engine/tests/golden-v10/seed-9.json` | `ced8d5ba3643d8802daffc6e1dc3c8ff897ffb931910f01364602bd3f399dc31` |
| `engine/tests/golden-v11/seed-1.json` | `3a2f4a17b63dff8c28856798b01ad058283dd5d39554c86811cb781b02953038` |
| `engine/tests/golden-v11/seed-10.json` | `47ac22812a4e9a91e574f302f74dd198d11736fafce5cb570f8b30610f2b6241` |
| `engine/tests/golden-v11/seed-2.json` | `5232c90025e5d358637f7154acead9fe09a678fa1f1748b420f9256f6a0343d4` |
| `engine/tests/golden-v11/seed-3.json` | `f1b95ff19f100d77923c6a4b7b571ee698eecbdc4c9089c14098171283cea3e8` |
| `engine/tests/golden-v11/seed-4.json` | `3c3d42ed37fddba59255bae93b6246d75251b1add1cc65f98205d563dc942857` |
| `engine/tests/golden-v11/seed-5.json` | `edd82e8979ef8ce12698483ec9c701550c85b402d84c0918e0b09b103ddc456f` |
| `engine/tests/golden-v11/seed-6.json` | `a1d41d2bc74acbfebc299c2c9a6d48a536dcc34dc0a7729a9a51a576dc8590a8` |
| `engine/tests/golden-v11/seed-7.json` | `d4659ac14c0b217e0de2afecb040459bfce5722d7b96fec7f66488d9dbec55db` |
| `engine/tests/golden-v11/seed-8.json` | `de87ece26b78dab5e143f9a19acc6216c6d38a2921f3be16b82b5eaa14cda289` |
| `engine/tests/golden-v11/seed-9.json` | `a31595e14c9f80261a1ff23ee638740c538a7a4ad672c29983d6d218cba14c35` |
| `engine/tests/golden-v2/seed-1.json` | `a47fead8aaa026d2d273bb3846b0db7bf99496581ea40b4965e3515202c3067c` |
| `engine/tests/golden-v2/seed-10.json` | `87ca76a58ba2af1bac1450a512bf5fc06e0472d7b3efdbcd3579f50ba0a6af46` |
| `engine/tests/golden-v2/seed-2.json` | `fcc0f13049589c7aae8646fd6a4baf5c31d3a56f68fb0d683a0a5a4a68b5c94f` |
| `engine/tests/golden-v2/seed-3.json` | `ab1cc84dfa437d144205137988c0e7d7c47cb97bfcd5b0179d0b1a3c463674ac` |
| `engine/tests/golden-v2/seed-4.json` | `c1de4cf3aae75e1c60ed7f3c5e3d3a662ee2ea789d224b08ae2b0e16c95740af` |
| `engine/tests/golden-v2/seed-5.json` | `671da5a4be2de2b565d6016d796ee1be3b03990fd719000f61d1cde7d3b0f368` |
| `engine/tests/golden-v2/seed-6.json` | `eb6ae8bf1563e93ba272e053015730dff0241a9e96ed80930721d53b9ed8ac87` |
| `engine/tests/golden-v2/seed-7.json` | `28a7bd8c82e41a62696614c038f53b5135ba940d5ebd825bc51d2e595285e32e` |
| `engine/tests/golden-v2/seed-8.json` | `7d9263cbfe1023557ba82979663e18b58ede017d6c504e2d5cdb5c601cf61bf0` |
| `engine/tests/golden-v2/seed-9.json` | `09395b346810e7d917678ae1394477f3d060d16f9f28e89127dc08d60ca76279` |
| `engine/tests/golden-v3/seed-1.json` | `a4d540db610c94a9a1dab449c2bba71c071d8fe1f337d5e177625af2611f5b95` |
| `engine/tests/golden-v3/seed-10.json` | `67f81ab7b24c5bf404c1820e729c7f9918db39a0d82ff716e91471a837d9ba1e` |
| `engine/tests/golden-v3/seed-2.json` | `d84c3d4e777173012d1ca54392a22b344c3d038e1c9d8a7e89bf83af5cc2f5d9` |
| `engine/tests/golden-v3/seed-3.json` | `ed28d53880fa32490dce43c921f692514920369a1d89ab28392b982b761015dd` |
| `engine/tests/golden-v3/seed-4.json` | `ae6e49caa8864af67e649793d47933ef325ae3aa22d733e875fbaab7faa4da43` |
| `engine/tests/golden-v3/seed-5.json` | `b0b39a7c396a39191fd4ce90c4584553ab0fea996260ac44de214c1b88a69b48` |
| `engine/tests/golden-v3/seed-6.json` | `38994c0d1d5d5ec5ca22d29f2c31496529f64275673a5760a2d7b682a63bda70` |
| `engine/tests/golden-v3/seed-7.json` | `06d7da0e284cabb0ef5f3af831e82c24066460def3d433ffd260c284740e6449` |
| `engine/tests/golden-v3/seed-8.json` | `7463e1bcfd3c4832026975db050450d55336074b5461e950907801aa1846fabd` |
| `engine/tests/golden-v3/seed-9.json` | `0520119b74884eaaaabb0e6177be8b76c3a8f2b5d9cb99bc127f18ac81c55385` |
| `engine/tests/golden-v4/seed-1.json` | `51464dc54cc01f158d13f44914fac39b3fac509133499183d41c41e548144007` |
| `engine/tests/golden-v4/seed-10.json` | `fd73441f6772027be399ebf489df3416ffbf01573887c8c9b3f29938620fe08c` |
| `engine/tests/golden-v4/seed-2.json` | `4cc370bc86d171fc2f7cc0620ab2ead6f2ac11f46b830c1802afc0233d5d4712` |
| `engine/tests/golden-v4/seed-3.json` | `bfc749b6c6c31684e6d1a5898e4718556ea2403b1d006feb30b0ef3327d28540` |
| `engine/tests/golden-v4/seed-4.json` | `47469c7ec60de1b7d88f3013a3445ab6a12c39884e8279c434752f4e6b54b131` |
| `engine/tests/golden-v4/seed-5.json` | `d00856f1a1bfc01dbc4ed1e00e6a5f1e3470a53203aa4a3653cd087a4892b8dd` |
| `engine/tests/golden-v4/seed-6.json` | `463ffe185b65fe1e50a32ba70cf1a8cba789dc29c9dd867fdac2ab13b12a7d98` |
| `engine/tests/golden-v4/seed-7.json` | `fd0c41ed5c234e32a5d5833110f824d37970b902ef3a1032d7855967609dbe5a` |
| `engine/tests/golden-v4/seed-8.json` | `9f2c10be1f1106a52386cc1bc7d3f4b5b627c8795ccd16f3005e8976b68675e0` |
| `engine/tests/golden-v4/seed-9.json` | `e049cbbdea6759a2cafc2c270d0843202f3c48fd21c9b8bdaec2fb533b47a716` |
| `engine/tests/golden-v5/seed-1.json` | `ba7d23ebdaeec78e9ee62067cdf0dfc97e921c511a67ad9f64fbd486d13cec74` |
| `engine/tests/golden-v5/seed-10.json` | `13337348568fd41def64443a2530a0866f84425387982c9e32e12d69da4bbe99` |
| `engine/tests/golden-v5/seed-2.json` | `c2917a857916a8516c606da1ac6622d22b4c5bc96d2dccaa2c0ec5c9a4f041a8` |
| `engine/tests/golden-v5/seed-3.json` | `919bc05a7c79abcd341058b93044ef8c956ec7c6a664f2e1e9e09999ee229d40` |
| `engine/tests/golden-v5/seed-4.json` | `bb6bbeff0e36410fe73d088609e483b626d926107f6c3d89b77303bab775d699` |
| `engine/tests/golden-v5/seed-5.json` | `db8920e5af41cc1558d04e73459ea840582e15247498e9e88d78c984941b92f8` |
| `engine/tests/golden-v5/seed-6.json` | `508cf5e7165bc682dc4a4f7d0cb86c57c9cf83ab72be62cb7809e87969ee089a` |
| `engine/tests/golden-v5/seed-7.json` | `f2aac6fcc2df9ba33c23b9f54e1de4f8beada48d0bd168b9045809523297f7f9` |
| `engine/tests/golden-v5/seed-8.json` | `c8d2e5f5658a3da339721db29475333ff2b8cda3a0bf7a168351b219d72d4841` |
| `engine/tests/golden-v5/seed-9.json` | `11a660202d93cd1e0331d61628f270d17a5b315752859f99e0764bec1bf7ee15` |
| `engine/tests/golden-v6/seed-1.json` | `5a4e2f73fc3925e51545b0609ddce5d005db0f34a9e2f325983a85c1914844b1` |
| `engine/tests/golden-v6/seed-10.json` | `fcc6d7892c89564b1228c5b8986b825aad12581233e55cf257d633a564af277c` |
| `engine/tests/golden-v6/seed-2.json` | `1469dd9032fa0a1f4afcf9b6499a4c550e0c1724748b7193699384927f81f8e3` |
| `engine/tests/golden-v6/seed-3.json` | `32488647b639112d4a845fb64b14af63852e2d7d1cc39f8c55925ab8819bd6ff` |
| `engine/tests/golden-v6/seed-4.json` | `0f9ffc1efaa76a402563caafea6dd2eefe59c4e485aa8b80ca7346f91534a77a` |
| `engine/tests/golden-v6/seed-5.json` | `2459486df2906dfe1e8325aca2e2414fa3fe2fd815f911d7daa1f6983bbbee36` |
| `engine/tests/golden-v6/seed-6.json` | `00ea813f456289366d3f2f881d4438773afc742b6b642bd93f83ee1ede9bbef9` |
| `engine/tests/golden-v6/seed-7.json` | `8c137fd943bcf166660560ee52e86bee0ff9469d6c0936e10bc3bf94f15685cb` |
| `engine/tests/golden-v6/seed-8.json` | `bbf346d08edefaf23b879918a0216615a490a663aa9c6552e07cd28e5469d3e0` |
| `engine/tests/golden-v6/seed-9.json` | `0020599a58c8c9b04da0844b07d9d5a3400bd8aef838087065e5b8aee733d324` |
| `engine/tests/golden-v7/seed-1.json` | `95f110015a51c8f81469056c0021976ae5d63edf98ce34913345cf3b5808864e` |
| `engine/tests/golden-v7/seed-10.json` | `c5a0cc6163e4d9b6b2408d25e25ad196200b3d63ce23c0f218a38834882f2a38` |
| `engine/tests/golden-v7/seed-2.json` | `5ddeaa17c7afff989900ca7bbdd97171c7702a7a52f7ed81220bf789be4939b7` |
| `engine/tests/golden-v7/seed-3.json` | `9da373166b7d33fbf022664e1d02de10d0f0507a2f5287da04b1f7cffe7c7d38` |
| `engine/tests/golden-v7/seed-4.json` | `9c30124e24a4f33d493cfea0ae08ad4e87a3c150e708a7e6a06d6a919460c865` |
| `engine/tests/golden-v7/seed-5.json` | `4c59f7ddf2ae08f2ec4df75dad3e417c5679b516955f847da8ed94f5b4a70979` |
| `engine/tests/golden-v7/seed-6.json` | `b171323fb5060866340fedc67221d0b75cc27f3e8d82333e7d4d4942d655f4f6` |
| `engine/tests/golden-v7/seed-7.json` | `d7cb32abc97c454f46821603424da43aa8b3a692fd58a1fef0b0f122b69a8215` |
| `engine/tests/golden-v7/seed-8.json` | `889a501fd70f48bbeb7f6053484e7ea9333ee3e6972c2c93857251a7fa73d038` |
| `engine/tests/golden-v7/seed-9.json` | `79d7cd494dc2ccca293973a426fd8e8262fb1f734a27c932a5c95623fa99979f` |
| `engine/tests/golden-v8/seed-1.json` | `e18a2b10ad6d042e89d07b6873d51e942ed856c9b56363f551d7bf6eab0eb44d` |
| `engine/tests/golden-v8/seed-10.json` | `0e77bad88c2d5a5396aee703c48493c54ab2eb0290848a56b6c8374ca00cbcb6` |
| `engine/tests/golden-v8/seed-2.json` | `03cb1648411826c9fa38c7d76c6815d0d1b7af51aaf434dc293b49ecdb3f171c` |
| `engine/tests/golden-v8/seed-3.json` | `fbdbee263b63edb4dcdaa8a2d164e3518450e6d6b47f0fba79dad45929d55729` |
| `engine/tests/golden-v8/seed-4.json` | `ef591e98e902762873e6cbd97b79a5d4b849de5e941329fff960d4d128983b06` |
| `engine/tests/golden-v8/seed-5.json` | `b39bc6615bbe518e3d700f70728522351e9f6c6beeb44df18c8e954fcf8e4ece` |
| `engine/tests/golden-v8/seed-6.json` | `dbee301921e8a25ddd2881c2cb8aa32526adec78f4e3f6d2f9cc3a4015ebe2d7` |
| `engine/tests/golden-v8/seed-7.json` | `0cf641ab6336b5acd783875ffd46a77eeac7c675e66dc4473e875d377be1dda8` |
| `engine/tests/golden-v8/seed-8.json` | `af0cbbb83c1906f4b577cf6eecff1ea60c975bd204a09f5afb6678750930aafe` |
| `engine/tests/golden-v8/seed-9.json` | `aefc20e5deee8d39545746c5b36b0e4d8641b49f34ad122ece7c140d75f3c08d` |
| `engine/tests/golden-v9/seed-1.json` | `0b35d7f944608e75bce46918924a195bda67be3d27d70738fbcf02e67bb673d6` |
| `engine/tests/golden-v9/seed-10.json` | `2c4bc8a6f224237aade84630a3ff4816bce3642f1aa4315432ce8e7f166f4121` |
| `engine/tests/golden-v9/seed-2.json` | `5be1fe7ae9822b8ff22d0f09b1eb5460aa385009215533743ae8a0b4af569182` |
| `engine/tests/golden-v9/seed-3.json` | `10ff77e0b982ca2afe15f6d5c374bc5128a74e4a0af75ae388e880b2c4fc8dc7` |
| `engine/tests/golden-v9/seed-4.json` | `9f40765a0f17f9e1d73686d7d8cdfebb564ef8c2ca45c472f77e54498b7322f5` |
| `engine/tests/golden-v9/seed-5.json` | `73178ebf5b3a59f0d8bcdeffd7f89c88260afe8f688a51a28239c27acb9c1989` |
| `engine/tests/golden-v9/seed-6.json` | `35240e09824cb45e3358872516d59f9fbdd94c3bf65834b963fc3d82f2a81032` |
| `engine/tests/golden-v9/seed-7.json` | `3b4fb97cdd025db745c9cbd31ecc58cee0b89c625e95f092b861cbedf0a3eb75` |
| `engine/tests/golden-v9/seed-8.json` | `0e67495eaf7c5ebb27ba59fbfa2a8e6168e97dd9e55ed0e4c1df7a4e777ae5b4` |
| `engine/tests/golden-v9/seed-9.json` | `8b09b51d4ab83d1957e94c75bb7eb069e720536b90809c1a7a3dd92ed95905cc` |
| `engine/tests/golden/seed-1.json` | `b26a99e417f79b20cba3d2c28a970540bed0ee13be523107fd4b05bb0438fc06` |
| `engine/tests/golden/seed-10.json` | `a9acc12cd26ad779069001799152000bcd1fbdbb9e3733c61ec7cd662078bf4d` |
| `engine/tests/golden/seed-2.json` | `8ea12ed251dd5502ae06d687b39139ab0b8a5fd1fbc6fbdbd6ea9ec7d6b50228` |
| `engine/tests/golden/seed-3.json` | `12cd81a0eca9b9eb52844daa1d2a05772479126eca249279a2b555118a098165` |
| `engine/tests/golden/seed-4.json` | `b8c6333b05f249c33d9cbbbce0a814c8b7fd3674d5e0f8f8ef1c2d2067ae4563` |
| `engine/tests/golden/seed-5.json` | `f199d6a319755ab5a53947dcf72fa07087a8a2543b6f217f1f0955ef8ffb4f6a` |
| `engine/tests/golden/seed-6.json` | `2eb5c9727272ad284b9ee94862f87428cc5d93c7a88f9e3126854c4ded2a9260` |
| `engine/tests/golden/seed-7.json` | `3b73c449d082ea5d60f9a8da517c0071c9858b215a0cdae4ef3f146a834f97c9` |
| `engine/tests/golden/seed-8.json` | `d2dd508684a10a19b8e64ba618b28b1c38d9a272fa77727665cdb994cfd7a117` |
| `engine/tests/golden/seed-9.json` | `7734de291911ff8aeeb23d6f3875401b47a5bd414b80172b77a0a2a7050197ff` |
| `engine/tests/p124/intent.rs` | `9b65b7cfad672f629cadf3d2a1f4fe13626e8cc0f5348a6188fb3a03b4351548` |
| `engine/tests/p124/phasegate.rs` | `92d4bb43b1902c3deb850631e5d4101cee9cfd84b2f34504b2581561b41c6ba5` |
| `engine/tests/p124/pool.rs` | `581709c6bbd982b13b4b56d854fda82d952702810ca49c72e1dea2d1db050023` |
| `engine/tests/p124/probe.rs` | `c5fc7e6d960c9faed36dc82d1615b7a843a80406d5de6499aeb5b389046654b4` |
| `engine/tests/p124/purify.rs` | `816dbd7acb4409c2427381307ea7f9a68fc721e0904c204629ce0e4b74b9dc37` |
| `engine/tests/p124/report.rs` | `d5a79c7343dabb3a74a46e55e7bd130593c7d3ca322d61e15fc5eb899b198c3a` |
| `engine/tests/p124_intent_observations.rs` | `ac1e1ed509fc4382fdcaede226ea7e8007a2a3737df874c702629d5a8a5b6010` |
| `engine/tests/p15_behavior_observation.rs` | `8c32198b4c262d7379a3316a8ed34e8ba1261336b30c27fdafaa43c60eca511f` |
| `engine/tests/p16/caliber.rs` | `fa6da3d9b7bcbe36cd5010b242f43492b6eddba1589f6a15d3b960692735613d` |
| `engine/tests/p16/features.rs` | `7907895a681c1c2d092495655d3c20d0b5baa995e8def76feb88caf46acb873e` |
| `engine/tests/p16/gate.rs` | `4aab34dd46f39d410a00869e0b1ab5cc161efe451dbb964f2e6c7c67f469ad7c` |
| `engine/tests/p16/reference.rs` | `3541c49d9474f32d04f107e86e0d1ee75d20e2c70f7a317c499bc0ab73e1c916` |
| `engine/tests/p16/report.rs` | `1223706896b901048563babae78b9f1dcf8d92cb51653648329085ecb51263cf` |
| `engine/tests/p16/shape.rs` | `67815d4d7d731890e1e043c63e4fc3740ae8e1caa9b166d2f7e6595db784c3c1` |
| `engine/tests/p16_spatial_features.rs` | `89b831f109af4ca0d12e09d90569471f8c028cf7da6864226b79b0370c41fc22` |
| `engine/tests/p17a/anomalies.rs` | `5294023a3ee4b055d8f02d45ebab57a113fb0dba0f1500250052f9ff55742ef2` |
| `engine/tests/p17a/metrics.rs` | `45509607e75ced6330e964145aaba1967ad250bf08b18365f921a8e25d7ad5b7` |
| `engine/tests/p17a/model.rs` | `3c840831be1439194feeed054aa40148f4ed18a9334484a4a43c2fa437f7126e` |
| `engine/tests/p17a/motifs.rs` | `c94250d70dd2cf4daf66598be5ae2f9864d486e0d3b49cc3c5c3dabeec4c3e15` |
| `engine/tests/p17a/report.rs` | `59c7aed38958cfffad272d3435f367cdd0f45cf1f245e18c1b89fc55fabc25e4` |
| `engine/tests/p17a_behavior_chain_baseline.rs` | `cec802ea1eaa04ee7b51b43bce1cee02f9f86d2097d925943c18b696b55861cc` |
| `engine/tests/p17b/episode.rs` | `3878b2028b72b92af21bd59f99c3d03f9c6de4f28f9bec68b62c9790d8da7a9d` |
| `engine/tests/p17b/evidence.rs` | `6fe2409fd02993ada705f59b7b872e12bf576ffaf03db43323f9accb8e187093` |
| `engine/tests/p17b/reasons.rs` | `fb74033dd772a34009bd4b8c2e1e8b277ba3933c5ac3eb287cadce0506a73733` |
| `engine/tests/p17b/report.rs` | `e1b4622dd20b0d5da61164b01fb292171158d802c0a441e57392d9b949fef5ba` |
| `engine/tests/p17b_diagnosis_report.rs` | `04990c072781e78c9e4ab8f564c1d3491eaa8975ea11aff149c21e5b3bda0f92` |
| `engine/tests/p18/gates.rs` | `ea71aed51f51a212e0194bfeeff64087ded511c9885f5f903a57215b7a11fbb6` |
| `engine/tests/p18_behavior_gates.rs` | `118039c43e4672ef0f270e806a793f51464c8b48deff3934dd8ce2d381c61de8` |
| `engine/tests/realism.rs` | `7a5cf973f3df1d24ad86998f1042bca39c784488b06243ec5f27d6aa38a669e1` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/MANIFEST.sha256` | `19c5cc925baa59f953aebe14867e6a41a6488c104af72a5c915fdf2d3f702d68` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/MANIFEST_R2.sha256` | `e1e046c1ace5067c89d7f9a0855fc7b37394284298a7c6bc99e0d9d9622fcded` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/r2-closure-mechanism.md` | `b8b61979c76e5bad00cf834ec9323c02030f5e45c5893b58245e6ac57df14b79` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/r2-closure-probe.md` | `de28fb7abc85d61d3f5d7d35d6eba182fdab3a3709b1879e19bdb48caad64142` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/r2-closure-process.md` | `7110d4cbb81ff77d087383a28a2c162c2b7f98876dadabf83ef8b5e6b465f41b` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16-opinion-mechanism.md` | `5584ec1a8ef3ed2768644bffa662054704a3681a2d9b8927b221cc0713cf0c3f` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16-opinion-probe.md` | `285ccfacb8e1683ad3b5493062311461bf3a108cb98e5e6cb66b5c76c9f98541` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16-opinion-process.md` | `88b1f036515c800589704f46d31f07d8f3c0d438aac7e83887d1743611369798` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16.1-review-mechanism.md` | `04bffcfc226ccc95d05fb3cfd5b5f6f8f9ca5e5ee3ec62380dca95b79f9b1d7e` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16.1-review-probe.md` | `a239fab503d9e7d61c76c79603e796e43dffea8da083b89ff35d58674dda607e` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16.1-review-process.md` | `4b13ba19ec47593cfc994ff10f9994130d233eb03a2fba97cb6e101ae6ae182a` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/CONTROLS.json` | `b919c666d80d7a5424259c6c1289bd48f4cae0d825ee1b67becc4a9019bae590` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/DEFINITION_PATHS.json` | `8b76973acb83262397662e94effca390786460db9ce9919576a1760827c0c78e` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/FRESHNESS_SCAN.txt` | `67ddae50c02bdaf168f35d4e58c01b1017e9ad4d1972166b847faf2c4c32e551` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/HISTORICAL_CONSUMED.json` | `d5dcd839df90b3e046e02e0c25cabbc042eb6df8df114d874442f4160b5ca914` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/IDENTITY_EVIDENCE.txt` | `34a01135e8bc1f57d23508cc3d49d0e0075dcfe5d865e52c54fa7d0e1c6e6c7e` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/INDEPENDENT_SCAN.txt` | `9db876ed83e6fb3dcd12ae8f72bfdf757152df6015752aeec3cdadba216074c0` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/NEGATIVE_CONTROLS.json` | `0d1e3a11d5380a674153b0be698bef086cb3da6278e1491fd7a5fab5d7add0f5` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/PATH_IDENTITY_V16.json` | `d6695b515095dc4dfaa0662b898767cba484bcc724541deae2361b1bc5e11a3e` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/SELFTEST_RESULT.json` | `a023dd14f51f6c009dd411739f4a50e7cfab7fe510a48f2c31733f0f50c29efe` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/ZERO_RNG_V16.json` | `6ff85f1aec319015f45ac43f9dacfb851f98455027b8a62569d4001d6ce6c18e` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/analyze_s7b0c_v16.py` | `3fbedc82b56f898d5281736b55f6ae49d261a292daab163863cf7b826290345f` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/build_raw_v16.py` | `35674390094ed704870e7f4807dfbfbe0579d673bddf791b68f01cc133dddefd` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/candidates_v16.json` | `8a46aefab1b60f062d92d52c9abe35209bf1bc30072dedaf125cbf392ff035e4` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/default_build_stream_v16.json` | `23b276295924e0eabb0716282a52ea14794eeedf77f39299bb5f41b65c78172a` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/independent_scan.sh` | `f8baab3f9393ace5521d441e7ecd26b8b39b100e24c16cc19c54de2af8a8157c` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/probe_tree_hash_v16.py` | `c3883686e46e330345c805a1a97321143c226122dbb7a263f3561ace5b912ddd` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/run_stage_v16.sh` | `80104dca11212fa77d14561499bb3f53a3d6b5c3945d2ae2a085f912e486dff3` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/runtime_budget_v16.json` | `96f1fa2c6eb1ec491d63d52db1ca680712f9cf524093747d7ccce741a3c02137` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/schema_v16.json` | `0dcfb22069e22c860cc3b7037d40ffbf839b965c91043ea4bc504a4fc1dc6055` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/seed_context_scan.py` | `f6f68b2cd28298ab5528efe899071e4d9763795d634509a15b445c4af26fdcd7` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/seed_lists_v16.json` | `2b4edcf76b7182fa90adf30cef5d321f2306b097c2acdf4dca5cfa470f912c6f` |
| `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/selftest_s7b0c_v16.py` | `f83d48e60578e9e24c2d6e7d803dbf5f2f0c3740bc1aad94cd080879e47e3e2a` |

## Design/prereg hashes (unchanged)

| item | sha256 |
|---|---|
| `PREREG_V16_1_SHA256` | `23a2dcdac29abe6cabf699770941ba5a23cd18388dd03492391c66235e40e886` |
| `ERRATA_R2_V16_SHA256` | `f169d9f5a09820bf25eaff1edab41966598d71e7cde9693a4f0f755e95fcf99d` |
| `RESPONSE_MATRIX_V16_SHA256` | `ed754952a7591335aa84316b4249b98926faab097ab2a841364c07ec86e69fc8` |
| design `SIGNOFF_V16_SHA256` | `0f541c3fd72c913bb84df8f65e6bb820dbbda32945e277323118a395ec5a0ad1` |

## Notes

- No v16.1a pilot/calibration/selection/extension/terminal/stage seed has run;
  no results tree exists. The aborted `7064b68` attempt produced zero seed raw and
  zero seed outcomes; 6841, 6842, 6843 remain the pilot window and are not
  consumed.
- The pre-pilot full-lib gate at records commit `09254ef` is **stale for this
  tree**: it was signed and green on `bad345d`/`7064b68`, whose engine source is
  byte-identical to `d632630`. `2de6da9` changes
  `engine/src/s7b0c_probe_v16.rs`, so a fresh full default lib gate on the
  corrected tree is required; it is running/unconfirmed at freeze time. The pilot
  remains locked until that gate is green and this signoff is accepted.
- No production behavior change outside the test-only probe scope; the v15.1 probe
  is byte-identical; v15.1/v12 frozen bytes are unchanged.
- The fixed runner accepts exactly one freeze commit after `PROBE_COMMIT3` with
  only the six packet paths, recomputes the probe tree at HEAD, checks the
  manifest/FREEZE signature boundary, excludes only the
  `notes/probes/s7b0-v16-results` root from the clean-tree guard, and uses
  `python3 -B` for the importlib status step.
