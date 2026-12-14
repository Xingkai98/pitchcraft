# S7b v16.1 design freeze 签收（2026-12-14）

- **Status: DESIGN FREEZE ONLY.** No v16.1 seed has run; no cargo/build/wasm was
  run for this packet; no probe freeze, pilot, calibration, selection, or
  terminal has started. Probe freeze/calibration remain locked.
- **Base**: `/root/code/pitchcraft`, branch `p1-c1a/2026-12-05`, HEAD
  `684bc769207dafa16a3aca562a7b96b4357e8ff5` (`684bc76`), tree
  `2b8623ec1240203f156244790b3c034919f0168d`; `git status --porcelain` empty at
  start. Docs-only local commit; no push. Engine/viewer code, v15.1 bytes, and
  v12 bytes are unchanged.
- **Owner authority**: `notes/s7b-v16-owner-scope-fallback.md` is signed by the
  owner-delegated coordinator (session code-40, 2026-12-14) under the user's
  2026-12-14 standing instruction (independent opinions first, coordinator
  decides). Unsigned/absent/default ⇒ S7b remains STOPPED. The signature does
  not claim the user personally reviewed the text.
- **V16_FREEZE_COMMIT**: `________________________________________` (placeholder;
  filled by the local docs commit that contains this signoff).

## Canonical hashes (after path normalization)

| variable | canonical path | sha256 |
|---|---|---|
| `PREREG_V16_1_SHA256` | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r2.md` | `23a2dcdac29abe6cabf699770941ba5a23cd18388dd03492391c66235e40e886` |
| `CHANGELOG_V16_1_SHA256` | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-changelog.md` | `e4c26b0bb04e6cc3c811ee232eb850bf71f56747fa3d2d37f9dd79b429573a0b` |
| `ERRATA_V16_SHA256` (r1) | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata.md` | `b31d8dd1c01e67b709c442c4cf5b87c782476060a9a30fe237557afc814f31c9` |
| `ERRATA_R2_V16_SHA256` | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata-r2.md` | `f169d9f5a09820bf25eaff1edab41966598d71e7cde9693a4f0f755e95fcf99d` |
| `RESPONSE_MATRIX_V16_SHA256` | `openspec/changes/p1-motion-integration/notes/s7b-v16.1-response-matrix.md` | `ed754952a7591335aa84316b4249b98926faab097ab2a841364c07ec86e69fc8` |
| `OPINIONS_V16_SHA256` | `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/MANIFEST.sha256` (sorted manifest: repo-relative path + `\0` + sha256 + newline) | `19c5cc925baa59f953aebe14867e6a41a6488c104af72a5c915fdf2d3f702d68` |
| `OWNER_SCOPE_FALLBACK_V16_SHA256` | `openspec/changes/p1-motion-integration/notes/s7b-v16-owner-scope-fallback.md` | `245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f` |
| `SIGNOFF_V16_SHA256` | this file | recorded in the freeze commit message/delivery (a file cannot contain its own stable hash) |
| `SCAN_SCRIPT_V16_SHA256` | `notes/probes/s7b0-v16/run/seed_context_scan.py` | `f6f68b2cd28298ab5528efe899071e4d9763795d634509a15b445c4af26fdcd7` |
| independent scan script (extra) | `notes/probes/s7b0-v16/run/independent_scan.sh` | `f8baab3f9393ace5521d441e7ecd26b8b39b100e24c16cc19c54de2af8a8157c` |
| `DEFINITION_PATHS_V16_SHA256` | `notes/probes/s7b0-v16/run/DEFINITION_PATHS.json` | `8b76973acb83262397662e94effca390786460db9ce9919576a1760827c0c78e` |
| `HISTORICAL_CONSUMED_V16_SHA256` | `notes/probes/s7b0-v16/run/HISTORICAL_CONSUMED.json` | `d5dcd839df90b3e046e02e0c25cabbc042eb6df8df114d874442f4160b5ca914` |
| `NEGATIVE_CONTROLS_V16_SHA256` | `notes/probes/s7b0-v16/run/NEGATIVE_CONTROLS.json` | `0d1e3a11d5380a674153b0be698bef086cb3da6278e1491fd7a5fab5d7add0f5` |
| `FRESHNESS_V16_SHA256` | `notes/probes/s7b0-v16/run/FRESHNESS_SCAN.txt` | `67ddae50c02bdaf168f35d4e58c01b1017e9ad4d1972166b847faf2c4c32e551` |
| `INDEPENDENT_SCAN_V16_SHA256` | `notes/probes/s7b0-v16/run/INDEPENDENT_SCAN.txt` | `9db876ed83e6fb3dcd12ae8f72bfdf757152df6015752aeec3cdadba216074c0` |
| baseline input (extra) | `notes/s7b-prereg-v16.1.md` | `c66aa9f456b8b7f9fb7766f6b7ad19e0d24441ae746e08eeb90c5cbb07302ee6` |
| r1 prereg (extra) | `notes/s7b-prereg-v16.1-r1.md` | `5ffb9858c0b57b5199233ff45a08ec1c60cfaa52e2a3a1993faddde41800d8d0` |

The pre-normalization `/tmp` hashes and the before→after map are preserved in
`notes/s7b-prereg-v16.1-freeze-errata-r2.md` §7. The canonical docs' hashes above
are the values the design-freeze packet records; no physical threshold, gate,
population, window, candidate, arm, analyzer, or probe definition changed.

## Review verdicts

| review round | input | verdict | sha256 |
|---|---|---|---|
| v16 opinions (process) | v16 draft `a35730e6…` | **NOT FREEZE-READY** | `88b1f036515c800589704f46d31f07d8f3c0d438aac7e83887d1743611369798` |
| v16 opinions (probe/pilot) | v16 draft | **NOT FREEZE-READY** | `285ccfacb8e1683ad3b5493062311461bf3a108cb98e5e6cb66b5c76c9f98541` |
| v16 opinions (mechanism/gates) | v16 draft | **NOT FREEZE-READY** | `5584ec1a8ef3ed2768644bffa662054704a3681a2d9b8927b221cc0713cf0c3f` |
| v16.1 baseline reviews (process) | v16.1 `e374cf02…` | **ACCEPT for design freeze** | `4b13ba19ec47593cfc994ff10f9994130d233eb03a2fba97cb6e101ae6ae182a` |
| v16.1 baseline reviews (probe) | v16.1 | **REJECT (conditional)** | `a239fab503d9e7d61c76c79603e796e43dffea8da083b89ff35d58674dda607e` |
| v16.1 baseline reviews (mechanism) | v16.1 | **REJECT** | `04bffcfc226ccc95d05fb3cfd5b5f6f8f9ca5e5ee3ec62380dca95b79f9b1d7e` |
| r1 confirmation (process) | r1 `cf5ff25c…` | **REJECT (conditional)** | `d1b333ec7156717e8c8be1e644bd875fe24fda13d37c2fd891dcaab834246768` |
| r1 confirmation (probe) | r1 | **REJECT (conditional)** | `e6a455725265710c50f6a50d030ff8b760bdb55d6f968417cf39f6d93e9b0515` |
| r1 confirmation (mechanism) | r1 | **REJECT (blocker M2)** | `fde143494c9bf2e9c7d6a3f22250e3698e4cee2c7b067629bdc1fa5981f6b2da` |
| r2 closure (process) | r2 `0154d6db…` | **ACCEPT** | `7110d4cbb81ff77d087383a28a2c162c2b7f98876dadabf83ef8b5e6b465f41b` |
| r2 closure (probe) | r2 | **ACCEPT** | `de28fb7abc85d61d3f5d7d35d6eba182fdab3a3709b1879e19bdb48caad64142` |
| r2 closure (mechanism) | r2 | **ACCEPT** | `b8b61979c76e5bad00cf834ec9323c02030f5e45c5893b58245e6ac57df14b79` |

All three r2 closure confirmations are **ACCEPT**, so the design-freeze gate for
the r2 design is satisfied. The six archived opinion/review files (three v16
opinions plus three v16.1 reviews) are byte-identical at
`notes/probes/s7b0-v16/opinions/` and hashed in
`OPINIONS_V16_SHA256`; the r1/r2 review bytes are external zero-context
artifacts cited by hash (the v15.1 [P2] precedent). The r2 closures' two
non-blocking wording notes (forced self-test vs pilot collection; fixture
assertion (ii) joint; `≈0.38` [P3]) are applied in the canonical r2 and
recorded as non-gate errata in errata r2 §7.

## Freshness

- `FRESHNESS_OK=true`; `INDEPENDENT_OK=true`; `HITS_USE=0`; `USE_6801_7200=0`;
  `USE_6801_7500=0`; `HISTORICAL_VERIFY_OK=true`.
- Historical trees recomputed at `684bc76`: v12 results tree
  `da2fc37b…ca491` (249 files), v12 whole prefix `9ebf11e7…faee2` (270 files),
  v15 run tree `5cf3fbaa…be58f` (21 files), v15 pilot results tree
  `362a421f…0553` (17 files), and the v12 probe tree at `PROBE_COMMIT=eaa3474`
  `bc2f1ead…2d20` (162 files). v12 `MANIFEST.md` `c096356c…126b` and
  `RESULTS_RECORD.md` `1e50d470…09c89`.
- Consumed evidence: v15.1 pilot 6881–6883 and v12 calibration 7201–7220
  (82 files with explicit `"seed": 720x` fields and 248 files with 7201–7220
  tokens under `results/`; 256 prefix token files). These are historical, not
  fresh v16.1 uses. 7221–7500 reserved/not run. 401–600 is report-only official
  L1; v5 401–420/401–440 consumed; it is not a blind window and not a fallback.
- No STOP: both the primary and independent scans find zero real uses in
  6801–7500. The primary scan's report-only 401–600 class is non-gating.

## Scope and locks

- **Design-freeze artifacts**: canonical r2 prereg, changelog, r1/r2 errata,
  response matrix, owner scope/fallback artifact, opinions archive, tasks 6.39
  and 6.40, freshness scans, and this signoff.
- **Not frozen/not started**: probe freeze (fresh v16.1 probe, analyzer/gates/
  self-test/manifest/seed lists/candidates), pilot 6841–6843, calibration
  6801–6840 + sentinel 6880, selection 6901–6940/6941–6980, terminal
  7001–7200, S7b-engine, S7b-viewer. Pilot seeds are allowed only after both
  design and probe freezes; selection/terminal only after pilot, calibration,
  separation sign-off, terminal baseline, and threshold sign-off.
- **Tasks**: 6.38 remains unchecked; 6.39 and 6.40 are present and unchecked
  (design freeze packet only; downstream not started).
- **S6/6.29**: S6 remains STOPPED. 6.29 is blocked by **S6 and S7** (errata
  §2.4). The signed owner artifact authorizes S7b non-save work while S6 is
  STOPPED; it does not lift the S6 freeze or unblock S8/S9/6.29. No S7a-only
  descope. No sync/archive claim.
- **No threshold/mechanism change**: `0.30/0.25/0.10/0.80/2.2/2.14/0.90/
  1.052/3·SE` and the L1 bands are unchanged; `0.60/0.80/0.10/0.165` retain
  their r2 values and roles, with `0.165` report-only and the no-S1 relative
  STOP withdrawn. No candidate mechanism, arm, K_i law, or physical threshold
  changed. v15.1/v12 frozen bytes and the pilot results tree are untouched.
- **Non-gate errata**: canonicalization (before→after hashes), the §3.5 forced
  self-test vs pilot-collection wording, the §3.5 assertion (ii) carrier-layer
  joint, and the §4.1 `≈0.38` [P3] label are recorded in errata r2 §7. They are
  consistency fixes, not gate changes.

Signed: coordinator (session code-40), 2026-12-14, under the signed
owner-delegated authority. This signoff is effective for the design freeze
only; the in-file DRAFT headers do not authorize a probe freeze, pilot seed,
calibration, or any v16.1 pass claim.
