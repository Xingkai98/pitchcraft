# S7b v16.1 pre-freeze errata (r2)

> Status: **ERRATA DRAFT r2 — NOT A FREEZE.** Companion to
> `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r2.md`.
> R2 is the pre-freeze design revision responding to the three r1 confirmation reviews
> (`/tmp/v16.1-r1-review-mechanism.md`, `…-probe.md`, `…-process.md`; all conditional REJECT).
> No repo edit, no cargo/build, no seed run. This errata does not rewrite the r1 errata
> (`openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata.md`, pre-normalization
> sha256 `89d84b6d…b598`; canonical hash in §7), which remains a frozen
> companion record. No physical threshold and no candidate mechanism changes; the only gate change
> is removing the r1 no-S1 reference and demoting the 0.165 relative G8.5 STOP to a report-only
> diagnostic. `/root/code/pitchcraft` remained at `684bc76` and clean.

## 0. Inputs, outputs, hashes

| item | value | label |
|---|---|---|
| input r1 prereg | `/tmp/s7b-prereg-v16.1-r1.md`, 1741 lines, sha256 `cf5ff25cf1ec11614f7d148541148323c7ba07dbaedcaccb2a1a5a2291c43c6e` | [P1] |
| input r1 errata (frozen companion; `ERRATA_V16_SHA256`) | `/tmp/s7b-prereg-v16.1-freeze-errata.md`, 125 lines, sha256 `89d84b6d9c8b2ddf2cde6b5724b33dd26d0230e2a0137c094a8ddd9a29bdb598` | [P1] |
| input r1 response matrix | `/tmp/s7b-v16.1-response-matrix.md` before update, 98 lines, sha256 `87070b47ccceab1613b9bf47c4daef541875eae176f3dc57b547fda74b9bdf00` | [P1] |
| input v16.1 baseline / changelog | `/tmp/s7b-prereg-v16.1.md`, 1504 lines, sha256 `e374cf02704a6cbf1995bc74708f5a6e6d8a7d79fd1c4c365cc9b4012bbe7bb0`; `/tmp/s7b-prereg-v16.1-changelog.md`, 183 lines, sha256 `9448b61264ec6ee36717c41d8d3abb1ee0f76b45d82dae3479af098fd4167249` | [P1] |
| r1 confirmation reviews | mechanism `fde143494c9bf2e9c7d6a3f22250e3698e4cee2c7b067629bdc1fa5981f6b2da`; probe `e6a455725265710c50f6a50d030ff8b760bdb55d6f968417cf39f6d93e9b0515`; process `d1b333ec7156717e8c8be1e644bd875fe24fda13d37c2fd891dcaab834246768` | [P1] |
| **output r2 prereg** | `/tmp/s7b-prereg-v16.1-r2.md`, 1850 lines, sha256 `0154d6db52818c99e7cf9ffb2d6472246e05189ec28c0f4a9e26368b30c25a14` | [P1] |
| **output response matrix** | `/tmp/s7b-v16.1-response-matrix.md`, 117 lines, sha256 `61f95f12d215df8b9e15735bafef6281d8da2d284b22a885e9668642268e7eac`; pinned in r2 §0.2 | [P1] |
| output r2 errata | this file; its own sha256 is reported in the delivery message and recorded as `ERRATA_R2_V16_SHA256` in the design-freeze packet (a file cannot contain its own stable hash) | [P1 at freeze] |
| repo base (read-only) | `/root/code/pitchcraft`, HEAD `684bc769207dafa16a3aca562a7b96b4357e8ff5`, tree `2b8623ec1240203f156244790b3c034919f0168d`; `git status --porcelain` empty | [P1] |
| v12 historical tree | `openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/`: `MANIFEST.md` sha256 `c096356cd0aa5b8c2b462d9a63d8f94d6c8b7b2e22448ef01991fd8dd691126b`; `RESULTS_RECORD.md` sha256 `1e50d4700c2497f852213c67c1db4dec71401b80da0c100c9f97843ad0109c89`; `RESULTS_TREE_SHA256=da2fc37b59b8837f9293c50d26e685f1962272d49692f6da35bccef14a4ca491` (249 files under `results/`); `PROBE_TREE_SHA256=bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20` (162 files) | [P1] |
| v15.1 probe-freeze / sign-off docs | `notes/s7b0c-probe-freeze.md` sha256 `decd49ebc39db24b03ba222e3cdec09b868d02eea0febcb9632cae58a59cb19c`; `notes/s7b0c-probe-freeze-signoff.md` sha256 `97e9dc412c324bd0770ebea7f1aa09e1363e5207426c2901b11cde0707bd1328` | [P1] |
| v15.1 / v12 frozen bytes | v15.1 prereg `a6f93662…`, changelog `29e265e3…`, signoff `f8a3545d…`, freeze errata `e2874dd8…`; v12 annotated prereg `84c00380…`; not modified | [P1] |

**Pre-normalization record.** The paths and hashes in this §0 identify the `/tmp` bytes used for
the r2 revision; they are preserved as the “before” values. The canonical repo-relative copies
and their after-normalization hashes are recorded in §7. The design-freeze packet records
`PREREG_V16_1_SHA256`, `CHANGELOG_V16_1_SHA256`,
`ERRATA_V16_SHA256`, `ERRATA_R2_V16_SHA256`, and `RESPONSE_MATRIX_V16_SHA256` together using
the §7 canonical values. The r2
prereg pins the final response-matrix bytes and the frozen r1 errata; this r2 errata pins the r2
prereg and the response matrix. The r2 errata's own hash is available only after its final write,
so it is recorded in the packet/delivery message, not in its bytes.

## 1. Scope statement

**No physical threshold changed.** `0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE` and the L1
bands are untouched. `0.60`, `0.80`, `0.10`, and `0.165` keep their values. `0.60` remains a
frozen v15.1 **[P3]** instrumentation/path-quality setting (no written derivation), now a hard
STOP on the actual and the carrier-only reference only. `0.165` keeps its value but is demoted
from a G8.5 STOP to a report-only diagnostic. `0.80` is labelled a hard G8.4 total layer; its
value and STOP role in the pilot table are unchanged from r1 (r1 already stopped on
`|sep_push_y|>0.80`; only the label is aligned with the hard-layer requirement).

**No candidate mechanism changed.** M1's phase law, A16/C16/B16 x-laws, S1 shares/caps, K_i,
C_TRACK, G3 population/thresholds, and all arm definitions are unchanged. The one substantive
change is the **G8.5 gate definition**: the r1 no-S1 other-player reference and the relative
`max_abs_y<=max_abs_y_no_s1+0.165` STOP are withdrawn because the no-S1 reference cannot isolate
the carrier S1 layer within 0.165; G8.4's hard carrier+total layers carry separation quality.
This is a gate-reference/instrumentation fix, not a mechanism or physical-threshold change.

**No frozen bytes rewritten.** No repo file was edited; no v15.1 or v12 file is rewritten; the r1
errata, r1 prereg, matrix input, and all frozen evidence remain byte-identical. No seed/probe run
was performed.

## 2. Item-by-item closure (r1 confirmation reviews → r2)

Line numbers are 1-based in `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r2.md` unless marked “r1”. “P1” evidence is a
re-read of bytes or a read-only recomputation.

| item | r1 review issue / r1 evidence | r2 resolution / lines | status |
|---|---|---|---|
| **M2 / G8.5 relative STOP** (blocker) | Mechanism review: with S1 inactive the solver uses the default 0.5/0.5 separation while actual S1 uses 0.12/0.88 + carrier cap/remainder; actual-vs-reference includes the share difference and teammate layer (pilot `other_player_y_m` ~0.203), so 0.165 cannot isolate the carrier 0.10 authority + C_DISC; the relative STOP can false-STOP legal other-player contacts or be vacuous | **Withdrawn.** Delete `ref_no_s1_beat_y`, `max_abs_y_no_s1`, `max_beatwise_diff_m`, `ref_no_s1_replay_ok`, the no-S1 shadow, and every relative STOP. Keep carrier-only `ref_beat_y` (M1 flags) for G8.2/G4/G8.5-`max_abs_y_no_sep`/diagnostic. G8.5 hard: `max_abs_y<=0.60`, `max_abs_y_no_sep<=0.60`; `max_abs_y_no_sep<=0.30` diagnostic; `max_abs_y-max_abs_y_no_sep`/0.165 report-only. G8.4 hard carrier+total layers. Forced other-player fixture: 22 players + actual S1, other-player layer >=0.20, total <=0.80, asserts `max_abs_y<=0.60`, reports old relative >0.165, no no-S1/no relative STOP. §0.3 item 11 L128–135; §4.1 L634–658; §4.3 L776–833; §4.4 L835–884; §3.5 L536–554; §4.8 L1024–1035; §5.3 L1118–1143; §5.5 L1168–1185; §7.2 L1350; §10 L1509–1532; §12 L1596–1605; §13 L1654 | **CLOSED** |
| **Shadow pinning** (mechanism secondary) | r1 §4.1/§5.5 said the shadow is advanced with the same `dt`/mask but did not pin `st.target_mode` mirroring, Entry non-integration, and solver flags (`extra_iters=6`, `wall_tangent_fix`, `probe_carrier`, `carrier_precision`, `rem_ref`) | **Moot:** the shadow is removed; the v16 probe implements only the carrier-only per-beat reference; `ref_beat_y` M1 flags are pinned. A re-introduced shadow/relative STOP is red. §4.1 L634–658; §5.5 L1168–1185 | **CLOSED** |
| **Fixture assertion (iv)** (mechanism secondary) | r1 §3.5 required the no-S1 reference to show the same other-player push, with no measurable definition/field | **Replaced:** the fixture runs the actual S1 config, records the other-player layer >=0.20 and total <=0.80, asserts the G8.4 layers and the 0.60 path checks, and reports (not asserts/gates) the old relative >0.165. No reference-side push field is needed. §3.5 L536–554 | **CLOSED** |
| **NF2 / v12 historical tree** (blocker) | Process/probe: the freshness whitelist omitted the tracked v12 probe/results tree, so the full-repo scan would classify 7201–7220 there as fresh `USE` and false-STOP; the v15.1 probe-freeze/sign-off docs were also not explicitly listed | Add the whole v12 prefix (`MANIFEST.md`, `RESULTS_RECORD.md`, `base-identity-reproduction.md`, `CALIBRATION_STOP_ERRATA.md`, `run/*`, `harness/*`, `results/*`) to `HISTORICAL_CONSUMED`/`DEFINITION_PATHS_V16`, hash-frozen; cite `RESULTS_TREE_SHA256=da2fc37b…ca491` (249 files) and `MANIFEST_SHA256=c096356c…126b`; state 7201–7220 there is consumed (82 explicit seed fields / 248 token files); add `notes/s7b0c-probe-freeze.md`/`-signoff.md`; the independent scan still requires 0 fresh uses in 6801–7500; new/unlisted/changed-hash = `USE`. §0.1 L37; §6.2 L1239–1271; §7.1 L1316; §9 L1463–1468; §13 L1643–1645 | **CLOSED** |
| **NF4 / forced schedule** (blocker) | Probe: §4.5/§7.2 said “for each” seed while §5.1/§8 count one `run_forced_control()`; the errata NF5 row and matrix repeated “each” | Six vy0 levels run **once per pilot**, after the three seeds; each seed runs the seven arms. `raw_files==21`, `forced_levels_collected==6`, `T_forced` once. Per-seed would require `forced/<seed>/<level>`, 18 levels, and `423c+3*T_forced+T_base`; not chosen. §4.5 L926–934; §5.1 L1058–1066; §6.3 L1287–1290; §7.1 L1318; §7.2 L1364–1369; §8 L1398 | **CLOSED** |
| **Runner status precedence** (minor) | Probe: with `cargo_exit!=0` but complete raw and successful analysis, it was undefined whether `analysis_status=ok` or `cargo_failed`, while only `ok` permits gates | `analysis_status=cargo_failed` (equivalently `analyze_ok_cargo_failed`); `failure_preserved=true`; final exit nonzero; gate evaluation forbidden. `ok` means the whole stage passed (`cargo_exit=0`, build/analyze success, complete raw). Analysis success never overrides cargo failure. §5.2 L1097–1105 | **CLOSED** |
| **Errata/matrix hash pinning** (minor) | Process: r1 header/§9 referenced the errata and matrix without hashes; the errata could not contain its own hash | `ERRATA_V16_SHA256=89d84b6d…b598` (frozen r1 errata); `ERRATA_R2_V16_SHA256` recorded in the design-freeze packet (this file); `RESPONSE_MATRIX_V16_SHA256=61f95f12…7eac` pinned in r2 §0.2/§7.1/§9 and the freeze artifact. §0.2 L65–73; §7.1 L1316; §9 L1460–1470; §14.1 L1674–1679; §14.2 L1711–1712 | **CLOSED** |
| **Matrix M4 pointer** (minor) | The r1 matrix cited `§13 L1558` for the turn-zero K; L1558 was the 0.60 row, turn-zero was L1557 | The r2 matrix cites r2 §4.2 L741/L762 and §13 L1655, where the turn-zero K `0.594845331184` is defined; no stale line pointer remains. `openspec/changes/p1-motion-integration/notes/s7b-v16.1-response-matrix.md` section E M4 | **CLOSED** |
| **K fixture `+KIN_EPS` display** (minor) | The fixture table displayed K without the `+KIN_EPS=1e-9` term in the formula, so e.g. `0.916720331184` versus formula `0.916720332184` could look inconsistent | Add the display convention: displayed K omits `+KIN_EPS`; the exact oracle adds 1e-9; every fixture margin is >0.01, so no pass/fail changes; a gate depending on the 1e-9 term is red. §4.2 L727–730; §13 L1655 | **CLOSED** |
| **“pre-signed” wording** (minor) | §15 said “pre-signed owner scope/fallback” while §1.5/§14.1/§14.4 correctly say the artifact is signed at design freeze and unsigned/default leaves S7b STOPPED | Reworded to “pre-agreed/design-freeze-signed”; the owner artifact text says the fallback is pre-agreed and this artifact is design-freeze-signed. §14.4 L1801; §15 L1845 | **CLOSED** |
| **Carried r1 fixes** | NF1/M1 layer sign/closure; M3 0.60 [P3]; M4 turn-zero K; M5 reference sentence; M6 index/r/fixture states; NF3 `T_forced` runtime; NF5 fixed seeds/one-iteration; PR1 0.024 provenance; PR2 substep-only `pair_d_actual_min_m`; PR3 owner/tasks freeze-prep; Errata #7/#13 | All retained in r2 with the same values/line meanings. Verified: `carrier_y_layer_m=carrier_y_net_m` and aggregate unsigned (§4.3 L802–821); turn-zero K 0.594845331184 (§4.2 L741); fixed 6841–6843 (§5.1 L1045); `T_total=423c+T_forced+T_base` (§8 L1401); 0.024 bootstrap/0.01475 diagnostic (§8 L1425–1432); substep-only (§4.6 L971–977); freeze-prep (§14.1 L1690–1696) | **CLOSED** |

## 3. Conflict resolutions

| conflict | sides | chosen resolution |
|---|---|---|
| G8.5 reference population | r1 no-S1 other-player shadow/relative gate vs absolute-only G8.5 + G8.4 hard layers | **Absolute-only G8.5 + hard G8.4.** The no-S1 shadow is withdrawn: S1-off uses default 0.5/0.5 vs actual 0.12/0.88 + cap/remainder, so actual-vs-reference includes the share difference and teammate layer, and the shadow also required unresolved replay pinning. Carrier-only `ref_beat_y` remains for G8.2/G4/G8.5-`max_abs_y_no_sep`/diagnostic. |
| 0.165 role | r1 relative STOP value vs report-only diagnostic | **Report-only.** With no reference population whose difference it bounds, 0.165 cannot be a gate. The forced other-player fixture reports the old carrier-only relative >0.165; the forced multi-decision push records the reading for attribution. |
| G8.4 total 0.80 label | r1 called the total `sep_push_y` guard “instrumentation” while the pilot STOP already stopped on `>0.80` | **Hard total layer.** The value and pilot STOP are unchanged; the label now matches the hard carrier+total separation-quality requirement. Carrier aggregate 0.10 and the carrier-layer joint remain hard. |
| Forced schedule | once per pilot (r2 §5.1/§8) vs per-seed (r1 §4.5/§7.2 wording) | **Once per pilot**, after the three seeds. Counts/paths/runtime remain `raw_files==21`, `forced_levels_collected==6`, `T_forced` once. |
| Shadow pinning | pin the shadow replay details vs remove the shadow | **Remove.** No shadow is implemented, so the unresolved `target_mode`/Entry/solver-flag pins are moot; the probe only extends the carrier-only per-beat reference. |
| 0.60 scope | r1 actual + both references vs r2 actual + carrier-only reference | **Actual + carrier-only reference.** The no-S1 reference is withdrawn, so its 0.60 check is removed with it; values and the remaining hard checks are unchanged. |

## 4. Verification performed (read-only)

- Recomputed the v12 historical results tree hash over `results/` at `684bc76`: 249 files,
  sorted `relative_path \0 sha256_hex(file) \n` ⇒
  `da2fc37b59b8837f9293c50d26e685f1962272d49692f6da35bccef14a4ca491`, exactly matching the v12
  `RESULTS_RECORD.md`; `MANIFEST.md` `c096356c…126b`, `RESULTS_RECORD.md` `1e50d470…09c89`,
  `PROBE_TREE_SHA256=bc2f1ead…2d20` (162 files). [P1 recomputable]
- Verified the v12 seed evidence: 82 files with explicit `"seed": 720x` and 248 files with
  7201–7220 tokens under `results/`; 256 files across the whole prefix; `run/seed_lists.json`
  contains 7201–7220 calibration and 7221–7500 reserved windows; no 7221–7500 run evidence is
  used. 7201–7220 is consumed, not fresh.
- Verified the v15.1 probe-freeze/sign-off docs exist and hash `decd49eb…b19c`/`97e9dc41…1328`;
  both define windows and contain seed ids, so they are in the whitelist.
- Verified `/root/code/pitchcraft` HEAD `684bc76`, tree `2b8623ec…`, `git status --porcelain`
  empty; no repo edit/cargo/seed. The v15.1/v12 frozen bytes are unchanged.
- Recomputed/verified r2 hashes and lines: prereg 1850 lines,
  `0154d6db52818c99e7cf9ffb2d6472246e05189ec28c0f4a9e26368b30c25a14`;
  matrix 117 lines, `61f95f12d215df8b9e15735bafef6281d8da2d284b22a885e9668642268e7eac`.
  The prereg pins the matrix hash; this errata pins the prereg and matrix hashes.
- Verified no-S1 removal is complete in the operational design: no `ref_no_s1_beat_y`,
  `max_abs_y_no_s1`, `max_beatwise_diff_m`, `ref_no_s1_replay_ok`, `s7b0c_s1_configure(false…)`,
  or relative STOP remains in the schema, pseudocode, pilot STOP table, §12 risk list, or owner
  text (only the withdrawal/history explanations remain). `ref_beat_y` is the only reference.
- Verified the forced schedule: pseudocode `run_forced_control()` once after the seed loop;
  `raw_files==21` (7 arms × 3 seeds); `forced_levels_collected==6`;
  `T_pilot=21c+T_forced`, `T_total=423c+T_forced+T_base`; per-seed is explicitly not chosen.
- Verified the runner precedence: `ok` requires `cargo_exit==0` and successful build/analyze and
  complete raw; `cargo_failed`/`analyze_ok_cargo_failed` forbids gate evaluation.
- Verified no physical threshold moved: `0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE` and L1
  bands unchanged; `0.60/0.80/0.10/0.165` values unchanged; `0.165` is report-only; `0.60` is a
  hard instrumentation/path-quality STOP on the actual and carrier-only reference; `0.80` is a
  hard G8.4 total layer. No candidate mechanism/arm/K_i changed.
- Verified the r1 fixes carried: M1 layer sign/closure `other=-0.203799160`; K fixtures and
  turn-zero `0.594845331184`; M6 fixture states/index/r; 0.60 [P3] provenance; fixed seeds
  6841–6843; `T_forced` runtime; PR1 0.024/0.01475 separation; PR2 substep-only; PR3
  freeze-prep.

## 5. Residual open items

**None design-side.** V16.1-D1…D5 remain resolved by r2 §14.3. The only outstanding items are
pre-declared freeze-preparation actions, not design choices:

1. Three fresh zero-context freeze-readiness opinions on the r2 design (design-freeze gate).
2. Signed `OWNER_SCOPE_FALLBACK_V16_SHA256` at `notes/s7b-v16-owner-scope-fallback.md`;
   unsigned/default leaves S7b STOPPED.
3. Tasks 6.39/6.40 entries (freeze-prep; not yet present at `684bc76`).
4. Design and probe freshness scans covering the v12 historical tree and the v15.1
   probe-freeze/sign-off docs, plus the independent 0-fresh-use scan (6801–7500).
5. The design-freeze packet records `PREREG_V16_1_SHA256=0154d6db…`,
   `ERRATA_V16_SHA256=89d84b6d…b598`, `ERRATA_R2_V16_SHA256` (this file, delivery message), and
   `RESPONSE_MATRIX_V16_SHA256=61f95f12…7eac`.

The carrier-only reference `ref_beat_y`/`max_abs_y_no_sep`/`max_abs_y_minus_no_sep` readings, the
G8.4 layer readings, the forced other-player fixture readings, and `T_forced` are **[P4]**
measurements to be filled by the probe/pilot; they are not open design choices and do not change
any threshold. There is no no-S1 shadow and no unresolved reference population.

## 6. Frozen-byte and threshold statement

No physical threshold was changed: `0.30`, `0.25`, `0.10`, `0.80`, `2.2`, `2.14`, `0.90`,
`1.052`, `3·SE` (and the L1 bands) are untouched. `0.60`, `0.80`, `0.10`, and `0.165` keep their
values; the only gate change is removing the r1 no-S1 reference and demoting the 0.165 relative
G8.5 STOP to report-only. The v15.1 prereg/changelog/signoff/freeze-errata and v12 annotated
prereg/historical bytes are not rewritten. No candidate mechanism, arm, or K_i law was changed.
G8.4's carrier aggregate/total/joint hard layers carry the separation quality. The r1 errata
remains frozen as a companion record; r2 is a new `/tmp` artifact and no repo file was edited.


## 7. Canonicalization and non-gate freeze-prep errata (design freeze)

This section is the after-normalization record. It changes no gate, mechanism, population,
threshold, window, candidate, arm, analyzer, or probe definition, and it preserves the “no
physical threshold changed” statement. The §0 before values are unchanged.

### 7.1 Canonical paths and after-normalization hashes

| artifact | canonical repo path | after sha256 |
|---|---|---|
| r2 prereg (`PREREG_V16_1_SHA256`) | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r2.md` | `23a2dcdac29abe6cabf699770941ba5a23cd18388dd03492391c66235e40e886` |
| r1 prereg | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r1.md` | `5ffb9858c0b57b5199233ff45a08ec1c60cfaa52e2a3a1993faddde41800d8d0` |
| r1 errata (`ERRATA_V16_SHA256`) | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata.md` | `b31d8dd1c01e67b709c442c4cf5b87c782476060a9a30fe237557afc814f31c9` |
| v16.1 baseline | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1.md` | `c66aa9f456b8b7f9fb7766f6b7ad19e0d24441ae746e08eeb90c5cbb07302ee6` |
| changelog (`CHANGELOG_V16_1_SHA256`) | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-changelog.md` | `e4c26b0bb04e6cc3c811ee232eb850bf71f56747fa3d2d37f9dd79b429573a0b` |
| response matrix (`RESPONSE_MATRIX_V16_SHA256`) | `openspec/changes/p1-motion-integration/notes/s7b-v16.1-response-matrix.md` | `ed754952a7591335aa84316b4249b98926faab097ab2a841364c07ec86e69fc8` |
| owner scope/fallback (`OWNER_SCOPE_FALLBACK_V16_SHA256`) | `openspec/changes/p1-motion-integration/notes/s7b-v16-owner-scope-fallback.md` | `245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f` |
| this errata (`ERRATA_R2_V16_SHA256`) | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata-r2.md` | recorded in the design-freeze signoff and packet after the final write |

The pre-normalization hashes in §0 (`e374cf02…7bb0`, `cf5ff25cf1ec…c6e`, `89d84b6d…b598`,
`9448b612…7249`, `61f95f12…7eac`, `0154d6db…c25a14`) remain the before values; the table above
is the canonical after set used by the design-freeze packet.

### 7.2 Non-gate wording fixes applied (probe/mechanism closure notes)

1. **§3.5 forced-lateral collection.** The fixture text now says the six levels run once per
   pilot as the pilot's forced collection and that probe self-test/synthetic runs are not the
   pilot forced collection and do not count toward `forced_levels_collected`. This removes the
   apparent conflict with the §7.2 “forced levels run more than once” pilot STOP noted by the r2
   probe closure. No schedule, count, or gate changed.
2. **§3.5 fixture assertion (ii).** The forced other-player fixture's hard-layer assertion now
   names the carrier-layer joint `|kin_dy|+|carrier_y_aggregate_m|<=K_i+0.10` alongside the total
   `|sep_push_y|<=0.80` and carrier aggregate `<=0.10` checks. The joint was already a hard G8.4
   pilot gate; this is a consistency fix, not a new gate.
3. **§4.1 `≈0.38` provenance.** The share-difference arithmetic `0.5−0.12=0.38` is labelled
   `[P3]` at its definition. It remains a non-gate explanation of why the withdrawn no-S1
   reference could not isolate the carrier layer; no value or gate changed.

The r2 probe and mechanism closures accepted the design subject to these non-blocking wording
notes; they are recorded here as non-gate errata. No physical threshold
(`0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE`, L1 bands) and no candidate mechanism changed;
`0.60`, `0.80`, `0.10`, and `0.165` retain their values and roles as stated in r2.
