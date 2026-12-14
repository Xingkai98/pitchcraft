# S7b preregistration v16.1 — bounded one-iteration M1 mechanism/gate/probe revision (C1a ShotSetup)
> **Status: DRAFT v16.1-r2 — NOT FROZEN.** R2 is the pre-freeze design revision responding to the
> three r1 confirmation reviews (all conditional REJECT). Companion files:
> `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata-r2.md` and
> `openspec/changes/p1-motion-integration/notes/s7b-v16.1-response-matrix.md`; the r1 errata
> `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata.md` (sha256
> `b31d8dd1…31c9`) remains a frozen companion record. No repo change, no seed run, no probe build. This is the
> design revision that resolves the three v16 freeze-readiness opinions and the r1 review
> blockers; it does not claim any candidate passes. v16.1 supersedes the v16 draft (sha256
> `a35730e68b8e37a037172b82856fbaa73dca4153d3aea11f553ec343f90679b2`, 900 lines) [P1] and is the
> single pre-declared M1 mechanism iteration after the v15.1 pilot STOP. It becomes the active
> S7b design contract only after the design-freeze gate in §7.1 closes.
>
> Labels: **[P1]** in-repo pointer / frozen bytes / recomputable from frozen bytes; **[P2]**
> external zero-context opinion or counterfactual not self-provable in this repo; **[P3]** v16.1
> setting/derivation proposed for freeze (including arithmetic from [P1] constants); **[P4]**
> filled only by v16.1 measurement. Every number in this document carries one of these labels or
> is an explicit arithmetic expression over labelled numbers. A [P2] number must be re-measured
> before it is used as a v16.1 gate reading. Provenance index: §13. **Provenance convention:**
> section numbers, task numbers, seed ids, commit ids, and file line pointers are pointers, not
> measurements; every measurement/threshold/constant/setting is labelled at its definition
> (tables carry a label column or an explicit caption) and indexed in §13. A number repeated in a
> later section without an inline label inherits the label of its definition cited there.

## 0. Bases, hashes, supersession, invalidation, v16→v16.1 map

### 0.1 Bases and evidence

| item | value | label |
|---|---|---|
| v16.1 records/design base | `684bc769207dafa16a3aca562a7b96b4357e8ff5` (`684bc76`), branch `p1-c1a/2026-12-05`, tree `2b8623ec1240203f156244790b3c034919f0168d`; the docs-only pilot-STOP errata commit | [P1] |
| v16 draft superseded | `/tmp/s7b-prereg-v16.md` (external pre-freeze draft; not a v16.1 freeze artifact), sha256 `a35730e6…b2`, 900 lines; changelog sha256 `8fc907dbc721c1789bb82257c24ba111c1d3205c5ba0cfab4f88a18681d48cae` | [P1] |
| pilot-STOP errata (authoritative for S1/G3 corrections) | `openspec/changes/p1-motion-integration/notes/s7b0c-pilot-stopped-errata.md`, sha256 `b02db4b898c7f8196a6f9a6ab8bc7a7ca8a5f8fe3fb331d3d10cbac59789a81f`, 219 lines | [P1] |
| v16 records base (history) | `cd374faa228cc150b9613d55ed5e0ba1cbdbbed7` (`cd374fa`), tree `bddf237adb223c2c19def96534357d88e9baf518`; contains the v15.1 STOP record/results, probe-freeze docs, tasks 6.38, and the v15.1 probe code | [P1] |
| v15.1 pilot STOP record commit / STOP note | `979c588fa9e16a453c067a636365d920334b56a8` (`979c588`); `notes/s7b0c-pilot-stopped.md` sha256 `9d19d5a846649df1863a2d24f8694dcb0b7160fe7bdb483b57acd64733836a88` | [P1] |
| production behavior / rollback | `a7775211d65ee4d904fc9ca3d043b4ac1006aa70` (`a777521`); S7b-0a shared segment Off default `5ee42eec20168e74824656b5945d3b89169bfcd9` (`5ee42ee`) | [P1] |
| v12 records/STOP base | `a12daec4b715d1097ea49b4499336ce745a0a945` (`a12daec`); v12 prereg annotated sha256 `84c00380d63597f286d21e57cc819ebffc9f2849c4e4a6912561eb171f0c570f`; v12 sign-off `11ce6aecc776c8e170c0a4806a8597490edea0ba951ddb571a9052d423ebc6bc`; v12 pre-errata historical bytes `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d` | [P1] |
| v12 historical probe/results tree | `openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/`; `MANIFEST.md` sha256 `c096356cd0aa5b8c2b462d9a63d8f94d6c8b7b2e22448ef01991fd8dd691126b`; `RESULTS_RECORD.md` sha256 `1e50d4700c2497f852213c67c1db4dec71401b80da0c100c9f97843ad0109c89`; `RESULTS_TREE_SHA256=da2fc37b59b8837f9293c50d26e685f1962272d49692f6da35bccef14a4ca491` (249 files under `results/`); `PROBE_TREE_SHA256=bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20` (162 files); 7201–7220 consumed evidence | [P1] |
| v16.1 r1 input prereg / errata / matrix | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r1.md` sha256 `5ffb9858c0b57b5199233ff45a08ec1c60cfaa52e2a3a1993faddde41800d8d0`, 1741 lines; `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata.md` sha256 `b31d8dd1c01e67b709c442c4cf5b87c782476060a9a30fe237557afc814f31c9`, 125 lines; pre-update response-matrix input bytes sha256 `87070b47ccceab1613b9bf47c4daef541875eae176f3dc57b547fda74b9bdf00`, 98 lines (historical; not archived; final matrix hash in §0.2) | [P1] |
| r1 confirmation reviews | `/tmp/v16.1-r1-review-mechanism.md` sha256 `fde143494c9bf2e9c7d6a3f22250e3698e4cee2c7b067629bdc1fa5981f6b2da`; `…-probe.md` sha256 `e6a455725265710c50f6a50d030ff8b760bdb55d6f968417cf39f6d93e9b0515`; `…-process.md` sha256 `d1b333ec7156717e8c8be1e644bd875fe24fda13d37c2fd891dcaab834246768`; all conditional REJECT | [P1] |
| v15.1 design / probe / freeze commits | `d16b867308be1d7e625576119983b7576b5f529a` (`d16b867`); `7c8c7ce72ccbc3a11bb8baf27c1be226c3b97acf` (`PROBE_COMMIT`); `c27f3c9c810b1c4ed9a2dd9d800b30c0dacbee88` (`FREEZE_COMMIT`); probe-freeze sign-off commit `78c5a4354d22aec6edfc45c166bfea593aaad67f` | [P1] |
| v15.1 prereg / changelog / signoff / freeze errata | `a6f936623e0529c83fa11745d0dd81905ac0e3dfed2512d9012e24bcf504abcb` (1100 lines) / `29e265e3c4ba967035706318e6436f271135c292c7302b67f7642df096912bf1` / `f8a3545db542a2924cf4e23d42c34f5cab39ba6adebacc56c9ccd889691de12a` / `e2874dd8402a1d440729c6f92cbe1ff9594cd16f79b0da4ec8378f4b6a87aae6` | [P1] |
| v15.1 probe-freeze / sign-off records | `notes/s7b0c-probe-freeze.md` sha256 `decd49ebc39db24b03ba222e3cdec09b868d02eea0febcb9632cae58a59cb19c`; `notes/s7b0c-probe-freeze-signoff.md` sha256 `97e9dc412c324bd0770ebea7f1aa09e1363e5207426c2901b11cde0707bd1328` | [P1] |
| v15.1 pilot evidence | `PILOT_DECISION.md` sha256 `de3c525c6d007e2dfb46bf17ac9081fd403e17a30e5fba5e1a6ed1d54d830ba8`; `analysis.json` sha256 `aeade4cfe06543004653196a2d4cf1a8ad4db1dcfd744cd0614077e9b0c5ea81`; `HASHES.txt` sha256 `5fa3369bc4aa904408ab867e86992a760dbee5848be973c74e2ac4b6ffc71039`; `RESULTS_TREE_SHA256=362a421f08bada736b8c504027d6ce163a8a55dea3725d86b4813b3cafee0553` (17 files, recipe §9) | [P1] |
| engine diffs | `git diff 5ee42ee a12daec -- engine/` empty; `git diff a12daec cd374fa -- engine/` adds probe-only `lib.rs`/`motion.rs`/`s7b0c_probe.rs`; `git diff cd374fa 684bc76 -- engine/` empty (errata is docs-only); production `ShotSetupMode::Off` identity preserved | [P1] |

`684bc76` is the design-freeze packet base. It contains the v15.1 pilot STOP records, the errata
(F1–F6 plus the coordinator's v16 decision), the probe-freeze documents, tasks 6.38, and the
v15.1 probe code. The v16.1 production behavior/rollback base remains `a777521`; the v16.1 probe
is fresh and must not patch, build, or rerun the v15.1 probe tree. `cd374fa` remains the v16
records base; its v15.1 probe tree is not a v16.1 gate implementation.

### 0.2 Supersession and byte preservation

v16.1 supersedes the **v16 draft only** as the active S7b design contract (v16 had already
superseded v15.1 as the contract; v15.1 remains the pilot-STOP evidence). These bytes are frozen
evidence and are **not rewritten** by v16.1:

| artifact | sha256 / value | label |
|---|---|---|
| v15.1 prereg (1100 lines) | `a6f93662…abcb` (full in §0.1) | [P1] |
| v15.1 changelog / sign-off / freeze errata | `29e265e3…12bf1` / `f8a3545d…12a` / `e2874dd8…aae6` (full in §0.1) | [P1] |
| pilot-STOP errata | `b02db4b8…a81f` (full in §0.1) | [P1] |
| v15.1 probe-freeze / sign-off / STOP records | `decd49eb…b19c` / `97e9dc41…1328` / `9d19d5a8…6a88` (full in §0.1) | [P1] |
| v15.1 PILOT_DECISION / analysis / results tree | `de3c525c…30ba8` / `aeade4cf…5ea81` / `362a421f…0553` | [P1] |
| v12 prereg annotated | `84c00380…c570f` | [P1] |
| v12 sign-off | `11ce6aec…c6bc` | [P1] |
| v16.1 r1 errata (frozen companion) | `ERRATA_V16_SHA256=b31d8dd1…31c9` (full §0.1; canonical; pre-normalization in errata r2 §7) | [P1] |
| v16.1 r2 errata | `ERRATA_R2_V16_SHA256` recorded in the design-freeze packet after the final write; an artifact cannot contain its own stable hash | [P1 at freeze] |
| v16.1 response matrix | `RESPONSE_MATRIX_V16_SHA256=ed754952a7591335aa84316b4249b98926faab097ab2a841364c07ec86e69fc8` (canonical final bytes; pre-normalization value in errata r2 §7; pinned in this table and the design-freeze packet) | [P1] |

The design-freeze packet records `PREREG_V16_1_SHA256`, `CHANGELOG_V16_1_SHA256`,
`ERRATA_V16_SHA256`, `ERRATA_R2_V16_SHA256`, and `RESPONSE_MATRIX_V16_SHA256` together. The r2
errata is the last artifact written, so its own hash is recorded only in the packet/delivery
message, not in its bytes.

**Canonical paths and hashes (design-freeze preparation).** The active v16.1 files are placed under
`openspec/changes/p1-motion-integration/notes/`; the pre-normalization `/tmp` hashes and the
before→after hash map are preserved in
`openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-freeze-errata-r2.md` §7. Hash
values pinned in this document are the canonical after-normalization values; no gate, mechanism,
population, or physical-threshold content changed.

The v16.1 pointer goes into `tasks.md` 6.39 (design→probe→pilot→calibration→sign-off→baseline→
thresholds→selection→terminal→S7b-engine) and 6.40 (v16.1 STOP/fallback record), and into the new
v16.1 freeze record. **The v16 draft's allowance that “a v15.1 header pointer may point forward”
is removed:** no v15.1 or v12 file is modified, no frozen gate text is rewritten, and the v15.1
prereg/changelog/signoff/errata and v12 prereg remain byte-identical. v15.1 remains the STOP
evidence; v16.1 is the new active contract only after its own design freeze and probe freeze.

**Rollback consistency.** The v16.1 engine/probe rollback unit is `a777521` (default behavior) plus
`5ee42ee` (S7b-0a shared segment Off default) **everywhere**; `a12daec` is records/STOP provenance
only and is not a v16.1 rollback target. Any `a12daec` rollback wording in the v16 draft is
superseded.

**Per-stage results-tree hashes.** The v15.1 pilot recipe is carried and applied per stage:
`sha256(concat(sorted(relative_path + "\0" + sha256(file) + "\n")))`, paths relative to the stage
root, excluding `.git`, `target`, `node_modules`, including `HASHES.txt` and the stage decision
document. v16.1 records `PILOT_RESULTS_TREE_V16_SHA256`,
`CALIBRATION_RESULTS_TREE_V16_SHA256`, `SELECTION_RESULTS_TREE_V16_SHA256`, and
`TERMINAL_RESULTS_TREE_V16_SHA256`; `RESULTS_TREE_V16_SHA256` is the terminal-stage tree hash. The
v15.1 pilot tree recipe is verified at `362a421f…` (17 files) [P1].

### 0.3 Invalidated for v16.1 evidence

1. v15.1 pilot ids/seeds **6881–6883** and the **A″ arm** are consumed; they stay as STOP
   provenance, not a v16.1 pilot/candidate [P1].
2. v15.1 **speed-gated align (A2)** is invalidated as the primary mechanism; `&& speed>V_REVERSE`
   leaves low-speed misalignment unaligned (§2) [P1/P2].
3. v15.1 **K_i** `|offset|+max(0.10,v0y²/(2*A_BRAKE))+H_i` is invalidated; geometry/discrete/turn/
   tracking terms are re-derived (§4.2) [P2/P3].
4. v15.1 **absolute `max_abs_y<=0.60`** as the quality gate is invalidated as underived; 0.60 is a
   frozen v15.1 **[P3] setting** with no written derivation (errata F5), retained only as an
   explicit instrumentation/path-quality STOP on the actual and the carrier-only reference
   (§4.4). It is not a carried physical threshold.
5. v15.1 **per-seed pilot G3 STOP** is invalidated: 6882 p10=0.161443 at n=33 vs pooled
   p10=0.999587 at n=112 [P1]; v16.1 gates the pooled window, per-seed is report-only with a
   review condition (§4.5) [P1 errata F2].
6. v15.1 **predicted-only `pair_infeasible` STOP** is invalidated where the predicted closest
   approach never becomes an actual violation; v16.1 separates actual/predicted, uses raw
   `t*`/horizon and unique counting (§4.6) [P1 errata F1; P2 opinion].
7. v15.1 **pilot harness** is invalidated: the frozen test asserted inside the A″ seed loop and
   panicked at `engine/src/s7b0c_probe.rs:2330`, so C″/B″/A1/A2/A3-alone/forced did not run; the
   runner also skipped analysis on cargo failure [P1 errata F4]. v16.1 is collection-first (§5).
8. v15.1 **probe artifacts** are not a v16.1 gate implementation; v16.1 builds a fresh probe,
   analyzer, gates, self-test, manifest and harness with new ids/hashes; no probe-only rerun
   [P1/P3].
9. v15.1 **one mixed `sep_push_y` operator** is invalidated; v16.1 records carrier, teammate,
   other-player layers separately (§4.3) [P1 errata F6].
10. v16 defects now invalidated: the clamped `t_close` (future-predicted unreachable), the
    `pair_pre_m`/`pair_post_m`-as-actual conflation, the tautological `layer_residual_m`/1e-6
    materiality (a [P3] v16 setting), `C_TURN=0` while Phase C turns, the
    `max_abs_y_no_sep<=0.30` reference-validity gate, M1-cap as an “analysis over A16 raw”, the
    anti-damping M1-damp target, the six-arm count, and the missing owner scope/fallback artifact
    [P2 opinions].
11. The v16.1-r1 **no-S1 other-player reference and the 0.165 relative G8.5 STOP** are withdrawn
    (r2). With S1 inactive the production solver uses the default 0.5/0.5 separation, while actual
    S1 uses 0.12/0.88 plus the carrier cap/remainder; the actual-vs-reference difference therefore
    includes the share difference and the teammate layer, not just the carrier S1 layer, so 0.165
    cannot isolate it, and the shadow also required unresolved `target_mode`/Entry/solver-flag
    pinning [P1: `engine/src/motion.rs`, `engine/src/lib.rs`, `engine/src/s7b0c_probe.rs`;
    P2: r1 mechanism/probe reviews]. 0.165 is report-only; carrier+teammate-layer quality is G8.4
    (§4.3/§4.4).

### 0.4 Frozen from v15.1 (carried, with v16.1 corrections)

`a777521` default behavior/rollback; `5ee42ee` S7b-0a shared segment Off default; 22 identity
tests [P1: `notes/s7b0a-verification.md:11`]; `ShotSetupMode Off|Probe`;
`carrier_precision`/swept-light defaults; `--lib` probe; `rng_state_of` zero-RNG; raw/CSV per
seed; tree-hash/detached-manifest policy; G1 vector `D_brake`, no `K_REV`,
`D_turn=π*0.5/4=0.392699` [P1], heading bit-replay, last `u_post>=0`; G2
`sep_dx_internal`/`|·|<=0.80`/endpoint consistency; G3 thresholds median `[0.95,1.00]`,
p10>=0.90, p99<=1.052; G4 `backward_push_sum`/reference-entry deficit + distance; G5 P5a/P5b;
G6/G7; local invariants; G9 report-only; constants/`ENTRY_EPS`/`CAP_EPS`; candidate authority in
the motion layer; no override; fixed A→C order; B non-selectable; terminal 200 seeds / 11
metrics / fresh baseline / 3·SE / sensitivity / no 0.02 / no 600 fallback / 401–600 report-only /
path identity; no sync/archive, S6 claim, new L1/ratchet/benchmark/golden v16.1/`MODEL_VERSION`,
or `interpretation.js` change. The physical thresholds
`0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE` and the L1 bands are [P1 carried] and are not
relaxed; v16.1 changes only the pre-declared derivation/population/harness/arm items in §0.5.
`0.60` is **not** in this carried physical-threshold list: it is a frozen v15.1 **[P3]**
instrumentation/path-quality setting with no written derivation (errata F5), retained only as the
§4.4 instrumentation STOP on the actual and the carrier-only reference; §1.1 and §4.4 use the same
label. `0.165` is likewise not a gate in r2: it is a report-only relative diagnostic.

### 0.5 v16→v16.1 change map (bounded, one iteration)

Numbers in the resolution column are pointers to values defined and labelled in the cited
section; the section is their provenance. The map itself introduces no new measurement.

| # | v16 item | v16.1 resolution | section |
|---|---|---|---|
| 1 | provenance base `cd374fa`; errata uncited; forward-pointer allowance; mixed rollback `a12daec`/`a777521`; one results-tree hash | base `684bc76`; cite errata `b02db4b8…` for S1/G3; remove forward-pointer allowance; rollback `a777521`/`5ee42ee` everywhere; per-stage results-tree hashes | §0.1–0.2, §9 |
| 2 | owner fallback only invoked after failure | pre-design-freeze owner scope/fallback artifact + hash; unsigned => S7b STOPPED; protocol-only acceptance/rollback unit | §1.5, §7.1, §14.4 |
| 3 | 6.29 blocked by S6 only; incomplete window map | 6.29 blocked by S6 **and S7**; cite tasks 6.31 v4 sub-bullet; v5 401–420/401–440; complete consumed/fresh map | §1.3, §6.1 |
| 4 | predicted fields used as actual; tautological layer residual; absolute 0.60 hard quality | actual pair distances from integrated positions (substep-only); signed report-only layers with `carrier_y_layer_m=carrier_y_net_m`, unsigned aggregate for hard/joint, no 1e-6 materiality; 0.60 frozen v15.1 [P3] instrumentation/path-quality STOP on the actual and the carrier-only reference; 0.165 report-only; G8.4 carrier+total layers hard | §4.3, §4.4, §4.6 |
| 5 | M1-cap classified as an analysis; six arms; A1/A2 dropped; n<10 immediate STOP; median not a pilot gate | M1-cap seventh collected arm; explicit A1/A2→fixture mapping; fixed pilot seeds 6841–6843 (no adaptive continuation); n<10 after 6843 is an inconclusive STOP; median band is a pilot STOP condition | §3.3, §5.1, §4.5, §7.2 |
| 6 | no OC table; implied powered pass | OC table + owner-delegated sensitivity acceptance; never non-inferiority; 200 seeds/3·SE kept | §8, §14.4 |
| 7 | `t_close` clamped; predicted hard always in-horizon | raw `t*`; `d_pred` at `t*`; predicted hard only `0<=t*<=H_pair`; future-predicted report-only | §4.6 |
| 8 | Phase C turns while `C_TURN=0`; G8.5 reference validity 0.30 below legal kinematics | Phase C `turn_allowed=false`; derived `C_TRACK`; 0.30 report-only; G8.5 absolute 0.60 path-quality STOPs on the actual and the carrier-only reference; 0.165 relative reading report-only; G8.4 carrier+teammate layers hard | §3.2, §4.2, §4.4 |
| 9 | joint uses total `sep_push_y`; layers tautological | joint uses `|kin|+|carrier_y_aggregate_m|<=K_i+0.10`; total `|sep_push_y|<=0.80` hard; `carrier_y_layer_m=carrier_y_net_m` signed report-only closure | §4.3 |
| 10 | S1 unresolved conjunction `post<2.2 && residual>1e-6 && no infeasible` | predicted post distance authoritative; residual materiality report-only; combine with raw `t*` and actual distances | §4.6 |
| 11 | M1-damp anti-damping; M1-sweep narrow; hysteresis 0.02 underived | damping target `y_entry+clamp(0.25*(y-y_entry),±0.10)`; sweep widened, V_REVERSE branch dropped; `ALIGN_HYST=0` derived; chatter guard + pilot counters | §3.3, §3.2 |
| 12 | six-arm collection completeness; forced control uncounted | seven arms; six forced levels run **once per pilot** after the three seeds; `forced_levels_collected==6`; `T_forced` measured once; synthetic failure at gate evaluation; env cleared/refused; runner statuses for build/analyze/runtime | §4.5, §5.1–5.2, §7.2, §8 |
| 13 | freshness whitelist misses probe/run files; regex stops at 7299 | whitelist v16 probe source/run/seed files; regex covers 6801–7599; `HISTORICAL_CONSUMED` class for the v15.1 probe source/run/pilot results **and the v12 probe/results tree** plus the v15.1 probe-freeze/signoff docs; pin `PROBE_TREE`/`RESULTS_TREE` roots; `FREEZE_JSON_V16_SHA256` | §5.4, §6.2 |
| 14 | reference replay claim stale (already y_entry/align) | delete the stale claim; record carrier-only per-beat `ref_beat_y` (G8.2/G4/diagnostic) with M1 flags; no-S1 shadow reference removed (r2) | §4.1, §5.5 |
| 15 | B16/G3 wording conflicts; calibration STOP column omits G3/G8 | B16 pooled G3 direction is a gate; calibration STOP includes pooled G3/G8 | §4.5, §5.3, §7.1 |
| 16 | 1e-12 projection semantics vs `2.2-1e-9` counter | counter unchanged (`d_now<2.2-1e-9`); 1e-12 is an analyzer filter on recorded displacement, numeric not trigger | §4.6 |

### 0.6 r1→r2 change map (responds to the three r1 confirmation reviews)

R2 is a pre-freeze design revision only; no physical threshold and no candidate mechanism changes.
`0.60/0.80/0.10/0.165` keep their values; `0.165` is demoted from a STOP to a report threshold.

| # | r1 item | r2 resolution | section |
|---|---|---|---|
| R1 | G8.5 no-S1 other-player reference and relative STOP `max_abs_y<=max_abs_y_no_s1+0.165`; shadow replay; `ref_no_s1_beat_y`/`max_abs_y_no_s1`/`max_beatwise_diff_m`/`ref_no_s1_replay_ok` | **withdrawn**: the no-S1 shadow cannot isolate the carrier S1 layer within 0.165 (S1-off uses the default 0.5/0.5 separation vs actual 0.12/0.88 + cap/remainder, so the difference includes the share difference and teammate layer); remove the shadow, its fields, and every relative STOP. Keep carrier-only `ref_beat_y` (M1 flags) for G8.2/G4/diagnostic. G8.5 hard: `max_abs_y<=0.60`, `max_abs_y_no_sep<=0.60`; `max_abs_y_no_sep<=0.30` diagnostic; `max_abs_y-max_abs_y_no_sep`/0.165 report-only. G8.4 carries carrier+teammate quality (`carrier_y_aggregate_m<=0.10`, total `|sep_push_y|<=0.80`, carrier-layer joint, all hard). Forced other-player fixture keeps 22 players + actual S1, records other-player layer >=0.20 and total <=0.80, asserts `max_abs_y<=0.60`, reports old relative >0.165, no relative STOP/no no-S1 reference | §3.5, §4.1, §4.3, §4.4, §4.8, §5.3, §5.5, §7.1–7.2, §10, §12, §13 |
| R2 | NF2 freshness whitelist missed the v12 historical probe/results tree | add the v12 prefix (MANIFEST/RESULTS_RECORD/run/harness/results) to `HISTORICAL_CONSUMED`/`DEFINITION_PATHS_V16`, hash-frozen; cite `RESULTS_TREE_SHA256=da2fc37b…ca491`; 7201–7220 there is consumed; add the v15.1 probe-freeze/signoff docs; independent scan still requires 0 fresh uses in 6801–7500 | §0.1, §6.2, §7.1, §9, §13 |
| R3 | forced-control schedule contradiction | six vy0 levels run **once per pilot**, after the three seeds; each seed runs the seven arms only; `raw_files==21`, `forced_levels_collected==6`, `T_forced` once; per-seed would change counts/paths/runtime and is not chosen | §4.5, §5.1–5.2, §6.3, §7.1–7.2, §8 |
| R4 | runner status precedence when cargo fails but analysis succeeds | `analysis_status=cargo_failed` (equivalently `analyze_ok_cargo_failed`); `failure_preserved=true`; gate evaluation forbidden; `ok` means the whole stage passed (`cargo_exit=0` and build/analyze success and complete raw) | §5.2 |
| R5 | errata/matrix hashes not pinned; minor pointer/wording | pin `ERRATA_V16_SHA256=89d84b6d…b598`; add `ERRATA_R2_V16_SHA256` (freeze packet records it) and `RESPONSE_MATRIX_V16_SHA256` to §0.2/§7.1/§9 and the freeze artifact; fix the response-matrix M4 line pointer; state the K fixture display omits `+KIN_EPS`; use “pre-agreed/design-freeze-signed”, not “pre-signed” | §0.1–0.2, §4.2, §7.1, §9, §14.1–14.2, §15 |

## 1. Invariants, scope, one-iteration cap, S6 dependency

### 1.1 No threshold relaxation

Carried physical thresholds [P1 carried; exact list §0.4]: G1 nominal-relative `-0.05`, vector
`D_brake`, no `K_REV`, heading
bit-replay, last `u_post>=0`; G2 `|sep_dx_internal|<=0.80`; G3 median `[0.95,1.00]`, p10>=0.90,
p99<=1.052; G4 `backward_push_sum`/reference-entry deficit + distance; G5 P5a/P5b; G8 §4; local
2.2 m endpoint, 2.14 m 0.5 s swept, `proj=0`, `sep_inf=0`, `min>-1e-9`; terminal 3·SE and the L1
bands. The v16.1 K_i, G8.5 absolute path-quality bounds, G8.4 layers, G3 pooled
population/entry-exhaustion predicate, S1 pair semantics, M1 phase law and harness are pre-declared
derivation/population/instrumentation fixes, not relaxations. No
`0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE` value is loosened, and no L1 band changes. `0.60` is
**not** a carried physical threshold: it is a frozen v15.1 **[P3]** setting with no written
derivation (errata F5), used only as an explicit instrumentation/path-quality STOP on the actual
and the carrier-only reference (§4.4); `0.165` is a report-only relative diagnostic, not a STOP.
This list and §0.4 are aligned. If an
opinion rejects a derivation, STOP/re-derive; do not substitute a looser number.

### 1.2 No override, no candidate switch, no probe-only rerun

No position/velocity override, mask, coordinate restore, or heading teleport. All mechanism laws
are target selection, solver desired-speed/turn law, or predictive velocity-correction share. A
test-only write to carrier position/heading, `reported_y != raw_actual_end_y`, or `vy:=0` after
integration is STOP. No candidate switch/waiver/post-hoc mask: fixed A16→C16; both pass ⇒ A16;
B16 never selectable; probe/instrumentation failure is STOP, not a silent C16 upgrade. No
probe-only rerun: any post-seed change to mechanism/gate/population/threshold/window/candidate/
analyzer/probe path/hash ⇒ new version + new ids + full rerun; v16.1 is the one pre-declared
mechanism revision, not a license for v16.2. No S7a-only descope.

### 1.3 S6 save-caught exclusion, dependency, and owner authorization

S6 remains STOPPED and is the current bottleneck. v16.1 has no S6 claim, no sync/archive, no new
L1/ratchet/benchmark/golden v16.1/`MODEL_VERSION`, and no `interpretation.js` change. The errata
§2.4 states that **S7b is a 6.29 co-requisite**, so 6.29 is blocked by **S6 and S7**, not by S6
alone [P1]. The tasks 6.31 v4 sub-bullet (2026-12-13) says “S6 保持 STOPPED；先推进 S7 非 save
依赖部分” [P1: `tasks.md` 6.31 v4 sub-bullet]; tasks 6.30/6.31 also retain “S6/S7 冻结” language
for S6, which v16.1 does not lift. Proceeding on the S7b line while S6 is STOPPED is an
**owner-signed scope item** in the §14.4 artifact; without that signature S7b remains STOPPED.
Out of scope:

| excluded | reason |
|---|---|
| `save_x`, `save_y`, `save_t`, `P_end`, `epoch`, `first-anchor` | S6 save-caught fields; S6 STOPPED |
| viewer changes | S7b-engine only; S7b-viewer after engine |
| S8a / S8b / S9b / 6.29 | S8a blocked by S6; S8b/S9b by S6+6.29; 6.29 blocked by S6 **and S7** [P1: errata §2.4] |
| S7a-only descope; parking S7b for S6 | forbidden; owner scope sign-off required; S6 remains the bottleneck, but v16.1 proceeds on the S7b line |

A v16.1 pass does not unblock S8a/S8b/S9b/6.29; S6 must be resolved separately. A v16.1 failure
does not authorize S6 work inside this line; the fallback is S7b-protocol-only, not an S6 claim.
“S6/S7 冻结” in tasks 6.30/6.31 is not read as a v16.1 probe/pilot authorization: the owner
artifact is the authorization, and it explicitly preserves the S6 freeze.

### 1.4 One mechanism iteration, no post-seed tuning, pre-agreed fallback

**One-iteration cap.** v16.1 is the single mechanism iteration after the v15.1 pilot STOP. M1,
M1-K, M1-s0, M1-cap, M1-gate, M1-damp, M1-C and M1-sweep are one M1 family, not eight mechanisms;
M1-damp/M1-C/M1-cap are attribution/exploratory arms, M1-sweep is a probe-stage diagnostic, and
none is selectable or substitutable for A16.

**No post-seed tuning.** After the first pilot seed, no alignment threshold, hysteresis, K_i,
allowance, pool, pair horizon, arm, drive cap, or window may change; such a change is a new
version. The pilot's fixed seed set (6841–6843, §7.2) is pre-declared and is not tuning.

**Pre-agreed fallback.** If A16 fails any hard gate, the run STOPs. The coordinator may execute
**S7b-protocol-only** only under the signed §14.4 owner artifact: deliver the S7b
protocol/continuous-time ShotSetup/`shot_expiry_flush`/expiry tail/P29/p16 behavior re-anchor and
re-anchor work without claiming the separation mechanism passes; keep `ShotSetupMode::Off` as the
production default; document the mechanism STOP as future work; use the two-commit
`a777521`/`5ee42ee` rollback unit. The fallback is not a mechanism pass and does not run
selection/terminal candidates. Forbidden: S7a-only descope, parking S7b for S6, silent C16
upgrade, waiver, a second mechanism iteration under the v16.1 banner.

### 1.5 Owner scope/fallback pre-agreement (before design freeze)

Before design freeze the owner/coordinator-delegated sign-off
`notes/s7b-v16-owner-scope-fallback.md` must exist and be hashed as
`OWNER_SCOPE_FALLBACK_V16_SHA256`; its full proposed text is §14.4. It authorizes: one M1
iteration; the S7b-protocol-only fallback and its acceptance criteria; proceeding on S7b while S6
is STOPPED (tasks 6.31 v4); the 200-seed/3·SE sensitivity loss [P1: v12 §11.2]; and the
no-S7a-only-descope / no-S6-work boundaries. **Unsigned or absent/default ⇒ S7b remains STOPPED: no probe freeze, no
pilot seed, no calibration.** A signed artifact that omits any of these items is not a valid
v16.1 authorization.

## 2. v15.1 pilot STOP evidence and corrected semantics

### 2.1 A″ pilot readings (frozen v15.1 run, 6881–6883)

All readings and the v15.1 threshold column are [P1] from the frozen
`notes/probes/s7b0-v15-results/pilot/` records at `cd374fa` and v15.1 §4.2/§7.2, corrected where
the errata `b02db4b8…` supersedes the STOP note's S1/G3 wording.

| check | reading | v15.1 threshold | result |
|---|---|---|---|
| G8.1 end shot-y | max 0.090875 | <=0.30 | PASS |
| G8.2 no-sep end | max 0.084867 | <=0.25 | PASS |
| G8.3 kin | **13 decisions fail**, worst excess +0.158017; max \|kin\| 0.451721 | any >K_i | **STOP** |
| G8.4 carrier aggregate | max 0.055754 | <=0.10 | PASS |
| G8.4 total sep guard | max 0.216416 | <=0.80 | PASS |
| G8.4 joint | **7 decisions fail** | 0 | **STOP** (v15.1 operator) |
| G8.5 max_abs_y | **0.752993**, 3 drives >0.60 | <=0.60 | **STOP** |
| G8.6 | endpoint margin 0.400000; swept 2.339958; proj 0; sep_inf 0 | pass | PASS |
| G3 6882/pooled | **p10=0.161443** at n=33; pooled n=112 p10=0.999587 p99=1.000 | p10>=0.90 | per-seed STOP (v15.1); pooled pass; errata: per-seed artifact [P1] |
| S1 | **16 pair_infeasible rows** = 14 decision rows = 13 unique; 14 rows/12 unique predicted `pair_post_m<2.2`; 2 clip-only; 602 pairs; 61 clipped all paired | no infeasible | **STOP** (v15.1 predicted-only operator) |
| floors | per-seed + aggregate | pass | PASS |
| integrity/runtime | zero-RNG 396/0; 2.85 s/candidate-seed | <=108 | PASS |
| G1/G2/G5/G4 | report-only | — | G1/G2/G5 PASS; G4 FAIL (10: exhausted/distance/index) |

Per-seed: 19/17/20 drives, 105/87/96 movement decisions, P5b 6/7/6 [P1]. All 13 G8.3 failures are
on `decision_idx=1`; 7/13 have speed<=0.5 m/s and `align_active=false`; the other 6 have
speed>0.5 m/s and `align_active=true` but still exceed K_i [P1]. The failing G8.5 drives are all
`pass_caught`:

| seed | max_abs_y | no_sep_end | max_sep_push_y | carrier_y_aggregate_m | no-sep ref max | label |
|---|---:|---:|---:|---:|---:|---|
| 6881 | 0.679343 | -0.001373 | 0.053806 | 0.042729 | 0.733 | [P1]/[P1 errata F5] |
| 6882 | 0.752993 | +0.001417 | 0.216416 | 0.013113 | 0.108 | [P1]/[P1 errata F5] |
| 6883 | 0.688427 | -0.084867 | 0.069827 | 0.055754 | 0.541 | [P1]/[P1 errata F5] |

Drive indices in this document are **0-based `drive_docs` indices**: “6882 drive 7” means
`drive_docs[7]` (`t_start=1693.5`) and “drive 2” means `drive_docs[2]` (`t_start=820`) [P1:
frozen pilot raw]. The “no-sep ref max” column is the v15.1 carrier-only reference; v16.1-r2 keeps
the carrier-only per-beat reference for G8.2/G4/diagnostic and makes G8.5 an absolute 0.60
path-quality check on the actual and that reference (§4.1/§4.4) [P4]. The r1 no-S1 shadow and its
relative STOP are withdrawn (§0.3 item 11).

### 2.2 Errata corrections (authoritative for S1/G3)

The errata file `notes/s7b0c-pilot-stopped-errata.md` (sha256 `b02db4b8…`) supersedes the STOP
note's S1/G3 wording without rewriting any frozen bytes [P1]:

- **S1.** 16 `pair_infeasible` rows = 13 unique `(seed,a,b)` predicted pairs; 14 rows / 12
  unique have predicted `pair_post_m<2.2`; the other 2 rows (6881 `pair_id=41`, post 2.254663;
  `pair_id=49`, post 2.576674) are clip/projection-only. `pair_pre_m`/`pair_post_m` are predicted
  closest-approach distances, not actual distances; `t_eff=required_correction_m/v_req_mps`
  recomputes to 2.496–55.856 s [P1 recomputable]. Actual endpoint min margin is 0.400000, 0.5 s
  swept min is 2.339958, projections 0; there was no actual/swept violation. The old phrases “16
  real hard pairs” and “material unabsorbed residual” are withdrawn. These rows support the
  v15.1 STOP under the v15.1 predicted-only operator; under the v16.1 corrected semantics they
  are future-predicted/paired-clip records (§4.6), and the v16.1 pilot's S1 STOP uses the
  corrected rule. All counts in this bullet are [P1 errata F1].
- **G3.** 6882 per-seed p10=0.161443 at n=33 is an n=33 percentile artifact from one pass_caught
  drive (drive 7, decisions 2–7); the v15.1 §4.4 gate of record is the aggregate pooled n=112
  p10=0.999587. Per-seed G3 is report-only; the analyzer lacked the entry/exhaustion exclusion
  and is a v16.1 fix (§4.5). A″'s run-level STOP is independently supported by G8.3 (13), G8.4
  joint (7), G8.5 (3 drives >0.60), and S1 (16 latch rows), not by G3 [P1 errata F2].
- **All-arms.** The frozen test asserted inside the A″/C″ loop at `s7b0c_probe.rs:2330`; C″/B″/
  A1/A2/A3-alone and the forced lateral fixture did not run; the runner exited before
  `build_raw.py`/`analyze_s7b0c.py`. The STOP is valid for A″ but is not a decision-grade
  mechanism attribution [P1 errata F4].

### 2.3 Diagnosis and v16.1 consequence

| # | finding | label | v16.1 consequence |
|---|---|---|---|
| a | 13/13 G8.3 failures at decision 1; 7/13 at speed<=0.5 with align off; speed-independent two-phase align removes all 13 in counterfactual | [P2] | M1 two-phase align, Phase C no turn (§3.2) |
| b | K_i braking geometry is wrong: `|v0y|*v/(2*A_BRAKE)`, not `v0y²/(2A)`; discrete and tracking terms missing | [P2] | K_i re-derivation (§4.2) |
| c | G8.5 mixed: 6881 intrinsic A3 path 0.733, 6882 separation-dominated 0.108 ref/0.753 actual, 6883 mixed; 0.60 underived | [P2]; [P1 errata F5] | absolute 0.60 path-quality STOPs on the actual and the carrier-only reference; 0.165 relative reading report-only; carrier+teammate quality via G8.4 (§4.3/§4.4) |
| d | 16 rows = 13 unique; 14/12 predicted hard; actual geometry clean; `t_eff` 2.5–55.9 s | [P1 recomputable] | actual/predicted/horizon semantics (§4.6) |
| e | G3 per-seed 6882 p10=0.161 is n=33 artifact; pooled 0.9996 | [P1 errata F2] | pooled G3, per-seed report + review (§4.5) |
| f | pilot panicked inside the A″ loop; all-arms violated; runner skipped analysis | [P1 errata F4] | collection-first seven-arm harness (§5) |
| g | G8.4 total 0.216 vs carrier aggregate 0.013 mixes operators | [P2]; [P1 errata F6] | carrier-layer joint + signed report-only layers (§4.3) |
| h | Phase C still turns while `C_TURN=0`; legal near-target/high-speed states exceed the v16 K | [P2] | Phase C `turn_allowed=false` + derived `C_TRACK` (§4.2) |
| i | `max_abs_y_no_sep<=0.30` is below legal M1 kinematics (v0y=2.2 traverse 0.378; pilot 6882 drive 2 dec 1 v0y=1.926785, v=2.0977, traverse 0.315770) | [P2]; [P1 recomputable] | 0.30 report-only; 0.60 path-quality instrumentation on the actual and the carrier-only reference (§4.4) |

## 3. Mechanism candidate matrix (new ids)

### 3.1 Shared definitions and constants

For a drive created at real pre-state `p0`, heading `h`, direction `dir=±1`:

```
goal_x=105 if dir>0 else 0;  dist_i=dir*(goal_x-p_i.x);  rem_i=max(dist_i-target_dist,0)
y_entry=p0.y                 # captured once at drive creation, after entry-zeroing
```

Constants [P1: `engine/src/lib.rs`, `engine/src/motion.rs`]: `STEP=2.5`,
`FAR_WAYPOINT_M=8.0`, `CARRIER_SPEED_MS=5.0`, `DECISION_DT=0.5`, `SIM_DT=0.1`,
`SHOT_DRIVE_MAX_TICKS=16`, `A_MAX=8.0`, `A_BRAKE=6.4`, `A_LAT=6.5`, `V_REVERSE=0.5`,
`MAX_TURN_RATE=4.0`, `V_MAX=9.5`, `V_EPS=1e-3`, `A0=6.4`, `S0=9.8`,
`SAME_TEAM_MIN_DIST_M=2.2`, `SAME_TEAM_SWEPT_MIN_M=2.14`, `SWEPT_LIGHT_SHARE=0.12`,
`ARRIVE_RADIUS_M=1.0`, `PRECISION_ARRIVE_RADIUS_M=0.25`, `ENTRY_TOL=0.25`.

v16.1 settings [P3]: `ALIGN_THRESH=0.15 rad`; **`ALIGN_HYST=0`** (derivation §3.2);
`V_ALIGN_TURN_MAX=V_EPS=1e-3 m/s` (all heading changes stop before turning);
`OMEGA_ALIGN=MAX_TURN_RATE=4.0 rad/s`; `CARRIER_Y_CAP_M=0.10` per decision (only canonical
carrier-y unit; 0.02 m/substep is derived); `DRIVE_CARRIER_Y_CAP_M=0.30` (M1-cap only);
`KIN_EPS=1e-9`; `CAP_EPS=1e-6` only for cap speed; `PROJECTION_EPS_M=1e-12`;
`MATERIAL_PAIR_RESIDUAL_M=1e-6` (report-only materiality; not a STOP conjunct);
`C_DISC=A_LAT*SIM_DT²=0.065`; `Y_SEP_ALLOW_M=0.165=0.10+0.065` (report-only relative diagnostic,
not a STOP);
`C_TRACK=min(V_MAX, speed_cap, sqrt(2*A_BRAKE*max(rem,0)))*DECISION_DT*sin(ALIGN_THRESH)`;
`C_TURN=0` (pinned by `turn_phase_speed_max<=V_EPS`, not assumed). `MATERIAL_LAYER_RESIDUAL_M` is
**dropped** (§4.3). No mechanism law writes carrier position, velocity, or heading after
integration.

### 3.2 M1 — two-phase align, speed-independent, all turns at `speed<=V_EPS`, plus y-lock

**Target.** `target_y=y_entry` on every movement decision (A1/A3 y-lock). `target_x` is the
candidate x-law (§3.4). The y target is never `p_i.y`; it does not re-anchor after a separation
push. `y_entry` is captured once at drive creation after entry-zeroing.

**Per-substep law.** With state `(p,v,h)`, `speed=norm(v)`, and
`theta_err=wrap(atan2(y_entry-p.y, target_x-p.x)-h)`:

```
ALIGNING = |theta_err| > ALIGN_THRESH          # no hysteresis (ALIGN_HYST=0, derivation below)
Phase A (brake, ALIGNING && speed > V_EPS):
    v_des = 0                                  # regardless of speed: speed-independent
    turn_allowed = false                       # brake straight; heading is held
    accel_cmd = clamp(-speed, -A_BRAKE*SIM_DT, 0)
Phase B (turn in place, ALIGNING && speed <= V_EPS):
    v_des = 0
    turn_allowed = true
    heading += clamp(theta_err, ±OMEGA_ALIGN*SIM_DT)   # rate limit, not a heading write
Phase C (travel, !ALIGNING):
    v_des = min(sqrt(2*A_BRAKE*(d-r)), mode.speed_cap(), V_MAX)
    turn_allowed = false                       # NO turn while translating (M1 core)
    accel/brake via A0/A_BRAKE and the normal motion budget; no write
```

**Speed-law symbols.** In Phase C, `d=dist(p,(target_x,target_y))` is the Euclidean distance to
the selected target point (not the downfield `rem_i`), and `r` is the arrive radius of the
candidate: `r=PRECISION_ARRIVE_RADIUS_M=0.25` for the precision candidates (A16/C16/B16,
`precision=true`) and `r=ARRIVE_RADIUS_M=1.0` otherwise; `max(d-r,0)` is used. The `C_TRACK`
term in §4.2 uses the downfield `rem_i`, not this `d`; see the rem/d y-drift derivation there.

**Required properties.**
1. `v_des=0` whenever `|theta_err|>ALIGN_THRESH`, **regardless of speed**. The v15.1 condition
   `&& speed>V_REVERSE` is deleted; this is the M1 core.
2. Acceleration is zero until aligned; braking is allowed/preferred; no accelerate-while-turning.
3. Heading changes **only** in Phase B, at `speed<=V_EPS`; Phase A and Phase C hold the heading.
   Therefore `turn_phase_speed_max<=V_EPS` and `C_TURN=0` are enforced by construction and gated
   in §4.2; a turn at `speed>V_EPS` is a red mutation.
4. No position/velocity/heading write. Heading changes only through
   `clamp(theta_err,±OMEGA_ALIGN*SIM_DT)` in Phase B; velocity only through `accel_cmd` and the
   motion budget; position only through integration/boundary resolution. `vel=(0,0)`,
   `heading=target_heading`, `pos=target`, or any post-integration y clamp are red mutations.
5. Record `phase∈{A,B,C}`, `align_active` (A or B), `align_threshold`, `align_hysteresis=0`,
   `align_transitions`, `turn_phase_speed_max`, `time_to_align_s`, `v_des`, `speed_start`,
   `theta_err`. `align_transitions<=4` per decision is an integrity check; >4 is
   STOP/investigate. Add pilot counters `align_only_decisions`, `drive_ticks_used`,
   `drive_decisions`, `entries_per_drive`, `time_to_align_s`, `entry_delay_s`.
6. If `d<=r` (arrival), `v_des=0`; no align requirement. If the drive is exhausted, normal
   exhaustion; no new mechanism.

**`ALIGN_HYST=0` derivation [P3].** The per-substep rotation of the target direction in Phase C is
bounded by `v*SIM_DT/d`; near the target (`rem=0.5`, `v<=sqrt(2*A_BRAKE*0.5)=2.529822`,
`d=0.5`) it is up to `2.529822*0.1/0.5=0.505964 rad/substep`, far larger than any 0.02 rad
deadband. A 0.02 rad hysteresis therefore cannot prevent re-entry chatter, and any positive
hysteresis would allow Phase C misalignment up to `ALIGN_THRESH+ALIGN_HYST`, requiring
`C_TRACK=sin(ALIGN_THRESH+ALIGN_HYST)` in K_i and weakening the gate by
`5.0*0.5*(sin(0.17)-sin(0.15))=0.049361 m` per 0.02 rad for no derivable benefit. The pre-declared
value is therefore **0**, the unique value consistent with the `sin(ALIGN_THRESH)` C_TRACK
bound; chatter is controlled by the explicit `align_transitions<=4` guard, and the pilot measures
time-to-align and floor impact. The v16 `0.02` setting is withdrawn as underived.

**Per-substep-turn cross-check [P3 arithmetic].** The alternative derivation
`ALIGN_HYST=omega_max*SIM_DT` gives `min(4.0,6.5/5.0)*0.1=0.13 rad` at 5 m/s (and the Phase B
quantum is `OMEGA_ALIGN*SIM_DT=0.4 rad`). A 0.13 rad hysteresis would require
`C_TRACK=5.0*0.5*sin(0.15+0.13)=0.690889 m`, raising the v0y=0.65 fixture K from 0.471603 to
0.788897 (+67.3 %) and the near-target K from 0.481660 to 0.642200, for no measured anti-chatter
benefit; a 0.4 rad hysteresis would require `C_TRACK=5.0*0.5*sin(0.55)=1.306718 m`, which is
unacceptable for a per-decision attribution bound. The per-substep-turn derivation is therefore
evaluated and rejected; `ALIGN_HYST=0` is the pre-declared value, and the chatter guard measures
the residual risk.

**Expected stop-turn-go cost [P3 arithmetic].** Braking from 5 m/s at 6.4 m/s² is 0.78125 s;
turning π at 4 rad/s is 0.785398 s; total 1.566648 s ≈3.133 decisions of 0.5 s, about 19.6 % of
an 8 s (16-tick) drive. This is reported as `align_cost_projection_s` and is a known floor risk,
not a waiver (§12.1).

### 3.3 M1-family ids and roles

Definitions in this table are [P3] settings/ids; constants they use are [P1] (§3.1).

| ID | class | definition | role | selectable |
|---|---|---|---|---|
| **A16** | candidate | A′ x-law `rem` + M1 + S1 0.12/0.88 | primary | yes, first |
| **C16** | candidate | C1 x-law `min(rem,8.0)`, precision=true + M1 + S1 | second | yes, second |
| **B16** | negative control | B′ x-law `min(rem,2.5)`, precision=true + M1 + S1 | G3 direction gate | no |
| **M1** | mechanism | two-phase align + y-lock, all turns at `speed<=V_EPS` | base | via A16/C16 |
| **M1-K/M1-gate** | gate readings | M1 raw scored with re-derived K_i; absolute max_abs path checks + pooled G3 + pair semantics (0.165 report-only) | gate | no |
| **M1-s0** | attribution | M1 + separation on, default 0.5/0.5, no 0.12 carrier share (A3-alone) | isolate S1 | no |
| **M1-cap** | **seventh collected arm** | M1 + drive-level carrier cap 0.30 m on cumulative net carrier y; after exhaustion, carrier requests go to the teammate with opposite sign | attribution | no |
| **M1-damp** | exploratory arm | M1 + bounded y damping in target selection, `target_y_eff=y_entry+clamp(0.25*(y-y_entry),-0.10,+0.10)` | explore oscillation | no |
| **M1-C** | control arm | v15.1 speed-gated align + turn-while-moving + `y_entry` target | isolate M1 | no |
| **M1-sweep** | probe diagnostic | `ALIGN_THRESH∈{0.10,0.15,0.20}` × `ALIGN_HYST∈{0,0.05,0.10}`; the `V_REVERSE` branch is **dropped** | sensitivity | no |

The **seven pilot arms** are A16, C16, B16, M1-s0, M1-C, M1-damp, M1-cap, plus the forced lateral
disturbance control. M1-K/M1-gate are analyses over the same raw, not extra stage seeds. M1-sweep
is a probe-stage diagnostic only; it cannot use stage seeds or change the frozen
`ALIGN_THRESH=0.15`/`ALIGN_HYST=0` setting. M1-cap changes behavior (reroute), so it is a
collected arm, not an analysis over A16 raw; it cannot be selected or substituted for A16
(V16.1-D4). M1-damp is a target-selection law, not a write; report `damp_offset_m`/`damp_clipped`;
not selectable. M1-C records `C_TURN_recorded` for attribution only and is not scored under the M1
K/C_TURN=0 gate (it is the legacy turn-while-moving mechanism and would fail by construction).

### 3.4 Composites

| ID | x-law | mechanism | separation | precision | selectable |
|---|---|---|---|---|---|
| **A16** | A′: `rem` | M1 | S1 0.12/0.88 | true | yes (first) |
| **C16** | C1: `min(rem,8.0)` | M1 | S1 0.12/0.88 | true | yes (second) |
| **B16** | B′: `min(rem,2.5)` | M1 | S1 0.12/0.88 | true | no (negative) |

A16/C16 differ only in x-law. B16 isolates the G3 failure direction (v12 B′ median 0.741
[P1: v12 §8.9]) and must fail the pooled G3 band; if it passes, STOP/investigate. No final-settle
pseudo-variant; the A′ x-law already targets the shot spot at small `rem`.

### 3.5 Attribution, A1/A2 mapping, forced controls

**Errata all-arms mapping.** The errata F4 mandate is satisfied explicitly:

| errata arm (F4) | v16.1 realization | collected |
|---|---|---|
| A″ | A16 | yes (pilot stage arm) |
| C″ | C16 | yes (pilot stage arm) |
| B″ | B16 | yes (pilot stage arm) |
| A1 (y-lock only, no align) | `M1-A1-only` probe self-test + forced-control fixture | fixture only |
| A2 (v15.1 speed-gated align, current-y) | `M1-A2-only` probe self-test + forced-control fixture; M1-C is the stage-arm legacy-align/turn-while-moving control with `y_entry` | fixture + M1-C arm |
| A3-alone | M1-s0 (separation 0.5/0.5, no S1) | yes (pilot stage arm) |
| forced lateral disturbance | forced control, six vy0 levels | yes (`forced_levels_collected==6`) |
| — | M1-damp, M1-cap | extra exploratory arms |

The A1/A2 fixtures are run in the probe self-test and the forced control, not as stage seed arms;
the coordinator signs this mapping in the errata all-arms mapping (design-freeze artifact). A1
has no align, so its expected no-sep excursion is report-only; A2 has no y-lock, so its target is
the current y; neither can STOP the run.

**Forced sustained lateral disturbance [P3 fixture; thresholds [P1] §4].** A test-only fixture
injects `vy0∈{0.2,0.3,0.4,0.65,0.70,0.75} m/s` and sustains it over >=3 decisions
(constructed pre-state /
repeated pair pushes; no candidate parameter change). Each level asserts `|kin_dy|<=K_i`,
`turn_phase_speed_max<=V_EPS` (M1), `v_des=0` while misaligned, and no write. Record
`align_active`, carrier pairs, `carrier_y_aggregate_m`, `prediction_clipped`, `absorb_ok`,
`end_shot_y`, `no_sep_end`, `other_player_y_m`, `max_abs_y`, `max_abs_y_no_sep`,
`max_abs_y_minus_no_sep`. STOP if end
shot-y >0.30, no-sep >0.25, `|kin|>K_i`, actual pair <2.2, or pair predicted hard under §4.6.
The six levels run once per pilot as the pilot's forced collection (§5.1); probe self-test or
synthetic runs are not the pilot forced collection and do not count toward
`forced_levels_collected`. This is not a seed window.

**Forced other-player contact fixture [P3 fixture; M2 regression].** A separate test-only fixture
keeps all 22 players present and moving and runs the **actual S1 configuration**; it constructs a
same-team contact that legally pushes the carrier laterally by a construction target >=0.20 m over
>=3 decisions via the layer-2/Gauss-Seidel/projection coupling that the pilot's `other_player_y_m`
closure captures, not the carrier's own S1 share. There is **no no-S1 reference and no relative
STOP**. All fixture states are constructed pre-states frozen in
`GATE_SELFTEST_V16_SHA256`; no candidate parameter changes. Assert:
(i) the signed closure `other_player_y_m` is nonzero and the fixture's recorded other-player push
is >=0.20 m;
(ii) the total `|sep_push_y|<=0.80`, the carrier aggregate `<=0.10`, and the carrier-layer joint
`|kin_dy|+|carrier_y_aggregate_m|<=K_i+0.10` (the hard G8.4 layer checks) hold on every fixture
decision;
(iii) the actual `max_abs_y<=0.60` and the carrier-only `max_abs_y_no_sep<=0.60` path-quality
checks hold, with `max_abs_y_no_sep<=0.30` report-only — otherwise the fixture itself is invalid;
(iv) it records `max_abs_y - max_abs_y_no_sep` and reports that the old carrier-only relative
reading would exceed 0.165 (the M2 false-STOP demonstration). Reading (iv) is report-only: it
cannot STOP the fixture or the run, and its absence/value does not change any gate.
The fixture state/parameters are frozen in `GATE_SELFTEST_V16_SHA256` at probe freeze; it runs in
the probe self-test/pilot, not as a seed window and not as one of the six forced lateral levels. A
fixture that adds a no-S1 reference, turns the 0.165 difference into a STOP, drops other players,
runs S1 inactive, or feeds total `sep_push_y` to the carrier gate is red.

**Positive controls/mutations (before the first v16.1 candidate seed):**
1. M1 align/speed-independence: heading 0.5 rad @3 m/s brakes with `v_des=0`, turns only after
   `speed<=V_EPS`; heading 2.5 rad @0.3 m/s does not accelerate; `vel=0`/`heading=target` and a
   `speed>V_REVERSE`-gate mutation are red.
2. M1 y-lock: forced +0.4 m y push; next target y is `y_entry`; current-y mutation red.
3. M1 no-turn-while-moving: Phase C at 5 m/s with a target-direction error must hold heading; a
   turn at speed>V_EPS (`turn_phase_speed_max>V_EPS`) is red; `C_TURN=0` is valid only when this
   passes.
4. S1 share/aggregate: forced carrier pair; applied 0.12/0; 0.5 mutation red;
   `fallback_0_5=false`; cross-pair/substep carrier y >0.10 m red.
5. S1 remainder signs: capped carrier remainder to teammate with opposite sign; teammate clip
   projected onto `u_c` and reassigned within cap; forced carrier y=0/teammate y=-2.3 asserts
   signs, `pre_min_m`/`post_min_m>=2.2`, swept>=2.14, net-applied aggregate.
6. Forced lateral disturbance: §3.5 fixture; end shot-y >0.30 red.
7. Pass-caught hook: segment-mode drive records `origin=pass_caught`; deleting the hook red.
8. Decomposition: start 10.0, nominal 10.1, actual 10.15 ⇒ `kin=+0.1`, `sep=+0.05`,
   `r1=+0.15`; v12 bug (`sep=+0.15`, `kin=0`) red.
9. G8.5/pair/unique: actual 0.59 passes / 0.61 fails the 0.60 path-quality STOP; carrier-only
   reference 0.59 passes / 0.61 fails; no_sep 0.10 is diagnostic only; the 0.165 relative reading
   has no pass/fail; missing per-beat carrier-only `ref_beat_y` red; a no-S1 shadow or a relative
   `max_abs_y<=max_abs_y_no_sep+0.165` STOP is red;
   the forced other-player fixture records other-player push >=0.20, passes the G8.4 layers and
   the 0.60 path checks, and reports actual-vs-carrier-only >0.165; predicted `<2.2` at `t*>H_pair`
   report-only, same inside horizon unresolved STOP; 16 rows to 13 unique must report all counts;
   a row-count STOP mutation is red.
10. Layer operator: carrier aggregate 0.09 passes / 0.11 fails; total `sep_push_y` 0.79 passes /
    0.81 fails; a fixture with aggregate 0.013113, signed net 0.001992, other -0.203799, and
    total -0.216416 must not trigger the carrier gate; substituting total for carrier in the
    joint/carrier checks, or using the unsigned aggregate as the signed layer (other -0.214920),
    is red.
11. Non-accumulation: >=3 consecutive decisions with a 0.10 m carrier push; each decision must
    hold `carrier_y_aggregate_m<=0.10`, `|sep_push_y|<=0.80`, and the carrier-layer joint, and the
    path `max_abs_y<=0.60`; record the cumulative excursion and
    `max_abs_y - max_abs_y_no_sep` (0.165 report threshold). A 0.5+ **per-decision** layer is red;
    feeding a cumulative reading to the per-decision 0.10 carrier gate is red; the 0.165 relative
    reading is report-only and cannot STOP.

## 4. Gate re-derivation

### 4.1 Decomposition and reference replay (fixed)

For every movement decision on the real pre-state:

```
nominal_end_y_i = carrier-only nominal end y
                  (same target, precision, M1 align/y_entry; 5x0.1 s; no other players)
kin_dy_i        = nominal_end_y_i - start_y_i
sep_push_y_i    = raw_actual_end_y_i - nominal_end_y_i
sep_push_y_pre_i= post_projection_projected_y_i - nominal_end_y_i
r1_total_i      = raw_actual_end_y_i - start_y_i = kin_dy_i + sep_push_y_i
```

`nominal_end_y` is from `shot_setup_carrier_only_nominal_end` **with M1 align/y_entry flags**, not
the current default flags. Missing/non-finite ⇒ STOP. Drive level:

```
y_entry          = carrier y at drive creation (after entry-zeroing)
end_shot_y       = last raw_actual_end_y - y_entry
no_sep_end       = carrier-only reference replay end y - y_entry  (same M1 law, no separation)
max_abs_y        = max_i |raw_actual_end_y_i - y_entry|   (0.5 s emitted beats)
max_abs_y_no_sep = max_i |ref_beat_y_i - y_entry|         (carrier-only; same 0.5 s beats)
max_abs_y_minus_no_sep = max_abs_y - max_abs_y_no_sep     (report-only; 0.165 report threshold)
max_abs_y_substep= diagnostic only (0.1 s)
kin_sum/sep_sum  = sum_i kin_dy_i / sum_i sep_push_y_i    (report)
```

**Carrier-only reference (retained; the only reference).** The existing `reference_drive` is the
carrier-only, no-separation replay. At `684bc76` it already uses `y_entry` and `cand.align()`
(`engine/src/s7b0c_probe.rs:1318-1362`) [P1], but it records only `end_y` (`RefDrive` has no
per-beat y). It is **not** “current y and no align”. v16.1-r2 must record `ref_beat_y` at the same
0.5 s emitted beats with the M1 align/y_entry flags, and use it for `max_abs_y_no_sep`,
`no_sep_end`, and G4. A missing per-beat reference, a default-flag reference, or a current-y
reference is a probe failure/STOP. This carrier-only reference is the G8.2/G4 reference, the
G8.5 `max_abs_y_no_sep` path-quality reading (hard `<=0.60`; `<=0.30` diagnostic), and a
report-only relative reading (`max_abs_y - max_abs_y_no_sep`); it is **not** a relative gate
baseline and has no 0.165 STOP.

**Withdrawn no-S1 other-player reference (r1 M2 fix removed in r2).** The r1 design proposed a
shadow replay with S1 carrier corrections off (`ref_no_s1_beat_y`, `max_abs_y_no_s1`,
`max_beatwise_diff_m`, `ref_no_s1_replay_ok`) and the relative gate
`max_abs_y<=max_abs_y_no_s1+0.165`. R2 removes it for a verifiable isolation failure:

- With S1 inactive the production solver routes carrier-involving pairs through the **default
  0.5/0.5** separation (`s7b0c_s1_should_handle` false), while the actual S1 path applies
  0.12/0.88 plus the 0.10 carrier cap and remainder. The actual-vs-reference residual therefore
  contains the share difference (≈0.38 of the pair correction; [P3] arithmetic: 0.5−0.12=0.38)
  and the teammate layer, not only
  the actual carrier's capped 0.10 authority plus C_DISC. The 0.165 allowance cannot bound it:
  a legal other-player contact can false-STOP the relative gate, and in the other direction the
  gate can be vacuous [P2: r1 mechanism review].
- The r1 shadow also required unresolved replay pinning (`target_mode`/`MotionState.mode`
  synchronization, Entry zeroing not integrated, `extra_iters=6`/`wall_tangent_fix`/
  `probe_carrier`/`carrier_precision` flags, `rem_ref`) that the r1 text did not fix, so it was
  not uniquely implementable [P2: r1 mechanism/probe reviews].
- R2 resolves the blocker by removing the relative STOP and shadow, not by relaxing a threshold:
  path quality remains hard at 0.60 on the actual and the carrier-only reference; the
  carrier+teammate separation quality is the hard G8.4 layer gate (§4.3); the 0.165 value and
  `max_abs_y - max_abs_y_no_sep` are report-only diagnostics. The forced other-player fixture
  (§3.5) demonstrates the withdrawn false-STOP with all 22 players and the actual S1 config.
  A re-introduced no-S1 shadow or relative STOP is red.

The v16 probe therefore needs only the carrier-only per-beat reference; no 22-player shadow,
`target_mode` mirror, or S1-inactive re-integration is implemented.

### 4.2 G8.3 K_i re-derivation (braking geometry + discrete + tracking)

For every movement decision with `has_end`:

```
offset_i    = y_start_i - y_entry
v_i         = hypot(v0x_i, v0y_i)          # total speed, not |v0y|
C_DISC      = A_LAT * SIM_DT^2 = 6.5*0.01 = 0.065 m
C_TRACK     = v_cap * DECISION_DT * sin(ALIGN_THRESH)
v_cap       = min(V_MAX, mode.speed_cap(), sqrt(2*A_BRAKE*max(rem_i,0)))
C_TURN      = 0 under M1                   # all heading changes at speed<=V_EPS
K_i         = |offset_i| + |v0y_i|*v_i/(2*A_BRAKE) + C_TRACK + C_DISC + C_TURN + KIN_EPS
|kin_dy_i| <= K_i
```

**Derivation [P3].** A movement decision is a sequence of Phase A/B/C substeps.
(i) Phase A: heading is held; speed decays at `A_BRAKE`; the lateral displacement until stop is
`|v0y|*t_stop/2` with `t_stop=v/A_BRAKE`, i.e. `|v0y|*v/(2*A_BRAKE)`; a decision ending before
the stop has a smaller displacement. This is the per-decision traverse bound and replaces the
v15.1 `v0y²/(2*A_BRAKE)` minimum-stopping-distance error.
(ii) Phase B: turning in place at `speed<=V_EPS` changes no position except `<=V_EPS*DECISION_DT
=5e-4 m`, inside C_DISC.
(iii) Phase C: heading is held (no turn while translating); the target direction is within
`ALIGN_THRESH` of the heading; the lateral (relative to the target line) drift over one decision
is at most `v_cap*DECISION_DT*sin(ALIGN_THRESH)`; the along-line y change is the y-lock
correction, bounded by `|offset_i|`. If the decision starts with `speed>v_cap` it brakes, which is
already bounded by the Phase A traverse term; a decision may contain both a C segment and an A
segment, so the two terms are additive (conservative). `v_cap` uses the decision-start `rem_i` and
`mode.speed_cap()`; the carrier mode is Hold, so `speed_cap=5.0` m/s [P1], and
`sqrt(2*A_BRAKE*rem)=V_MAX` at `rem=V_MAX²/(2*A_BRAKE)=9.5²/12.8=7.050781 m` [P3 arithmetic].
`C_TRACK` deliberately uses `rem_i` (the downfield remaining distance), not the full target
distance `d_i=hypot(rem_i,offset_i)`; the lateral target-line correction is the `|offset_i|`
term, so at `rem=0` `C_TRACK=0` is correct: there is no downfield travel target, and the motion
toward `y_entry` is bounded by `|offset_i|` plus the traverse term. `v_cap` is the pre-declared
C_TRACK speed envelope, not a re-specification of the Phase C motion law.

**rem/d upper-bound check (item 13).** `v_cap` keeps `rem_i`; it is not replaced by
`d_i=hypot(rem_i,offset_i)`. This is an upper bound, not an underbound, for large `|offset|`/small
`rem`: with target-line angle `alpha` and `cos(alpha)=rem_i/d_i`, the Phase C perpendicular
(misalignment) displacement over one decision has y component at most
`v*sin(ALIGN_THRESH)*|cos(alpha)|`; using the Phase C controlled speed
`v<=sqrt(2*A_BRAKE*d_i)` (an above-`v_cap` decision start is already bounded by the Phase A
traverse term) gives `v*|cos(alpha)|<=sqrt(2*A_BRAKE*rem_i)`, so the y component is at most
`sqrt(2*A_BRAKE*rem_i)*DECISION_DT*sin(ALIGN_THRESH)`, exactly the `rem`-based `C_TRACK`. The
along-line y motion is the `|offset_i|` term. The mechanism review found no concrete
large-`|offset|`/small-`rem` underbound, so `d_i` is not substituted and the fixtures below are
unchanged. A silent `rem`→`d` substitution in `v_cap` is red; if a future derivation rejects this
bound, STOP/re-derive rather than swapping the field.

(iv) `|offset_i|` covers returning to absolute `y_entry`; the target_y is absolute and is
re-anchored each decision, so the offset does not accumulate across decisions.
(v) `C_DISC=A_LAT*SIM_DT²=0.065 m` is the one-substep discrete position error at the lateral cap;
the Phase B residual 5e-4 m is inside it. `C_TURN=0` is enforced by `turn_phase_speed_max<=V_EPS`
(a gate, §4.2 fixtures), not assumed. No `H_i` term: Phase C misalignment is bounded by
`ALIGN_THRESH` and Phase A holds the heading; `H_i_diag` is report-only for M1-C. No `A_MAX`
denominator, no `max(0.10,…)` floor, no cumulative R1 substitution, no C_TURN while turning.

**K_i fixture states (pinned [P3] arithmetic; no implied state).** Every fixture's full
`(v0x,v0y,v,offset,rem,theta_err)` is pinned below; `v=hypot(v0x,v0y)` and `K` is the exact
oracle from the formula above. `rem=10.0` unless stated. `theta_err` is the report-only heading
error; the K oracle depends only on `|v0y|`, `v`, `offset`, `rem`, and the constants. The
arithmetic rows are constructed pre-states (the velocity need not be along the heading, as in the
forced fixture); their pinned `theta_err` and pass `kin` are oracle inputs, not reachability
claims. The near-target/high-speed rows use velocity along heading with
`h=atan2(-offset,rem)-theta_err`, so their `v0x`/`v0y` are exact and dynamically consistent with
the reported `theta_err`. The signed `v0y` follows this `offset_i=y_start-y_entry` convention;
K uses `|v0y|`, so the sign is a pinned fixture convention (the mechanism-opinion magnitudes
0.326744791 and 0.477945949 match; K is sign-invariant). **Display convention:** the K oracle
values in this table omit the `+KIN_EPS=1e-9` term shown in the formula; the exact oracle is the
displayed value `+1e-9` (e.g. `0.916720331184` is `0.916720332184` with KIN_EPS). Every fixture
margin is >0.01, so no pass/fail changes; a gate that depends on the 1e-9 term is a red
mutation.

| fixture | v0x | v0y | v | offset | rem | theta_err | K oracle |
|---|---:|---:|---:|---:|---:|---:|---:|
| v0y=2.2 / offset=0.1 | 0.0 | 2.2 | 2.2 | 0.1 | 10.0 | 0.0 | 0.916720331184 |
| A_LAT swap, same state | 0.0 | 2.2 | 2.2 | 0.1 | 10.0 | 0.0 | 0.916720331184 (A_LAT-mutation oracle 0.910903023492) |
| v0x=1.732051 row | 1.732051 | 1.0 | 2.000000167 | 0.0 | 10.0 | 0.0 | 0.594845344204 |
| v0y=0.65 | 0.0 | 0.65 | 0.65 | 0.0 | 10.0 | 0.0 | 0.471603143684 |
| v0y=0.75 | 0.0 | 0.75 | 0.75 | 0.0 | 10.0 | 0.0 | 0.482540643684 |
| C_DISC omission, v0y=2.2/offset=0.1 | 0.0 | 2.2 | 2.2 | 0.1 | 10.0 | 0.0 | 0.916720331184 (C_DISC-omitted 0.851720331184) |
| turn zero | 1.732050807569 | 1.0 | 2.0 | 0.0 | 10.0 | π | 0.594845331184 |
| zero-speed/high-theta | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | π | 0.065 |
| near-target | 4.989312361572114 | -0.326744791333684 | 5.0 | 0.1 | 0.5 | -0.132 | 0.481660631274 |
| high-speed far | 9.487969628403047 | 0.477945949351341 | 9.5 | 0.2 | 2.0 | -0.15 | 0.993320840468 |
| v=9.5, v0y=1.0 | 9.447221813845593 | 1.0 | 9.5 | 0.0 | 2.0 | 0.0 | 1.180782831184 |
| v0x=5.0, v0y=0.1 | 5.0 | 0.1 | 5.000999900010 | 0.0 | 2.0 | 0.0 | 0.477665642903 |
| joint, v0y=0.65 | 0.0 | 0.65 | 0.65 | 0.0 | 10.0 | 0.0 | K+0.10=0.571603143684 |

`C_TRACK` is computed from [P1] constants + `ALIGN_THRESH=0.15` [P3]. The pilot's maximum start
speed is 5.087920 m/s [P1 recomputable], a
small cap overshoot; the traverse term uses the actual speed, so the additive bound remains
valid.

| fixture | correct K | pass | mutation ⇒ red |
|---|---:|---:|---|
| v0y=2.2, v=2.2, offset=0.1 | 0.916720331184 | kin=0.900 | C_TRACK omitted K=0.543125; A_MAX denom K=0.841095; offset omitted K=0.816720 |
| A_LAT swap, same state | 0.910903023492 | kin=0.913 (between 0.910903 and 0.916720) | A_BRAKE K=0.916720 passes 0.913; A_LAT K=0.910903 fails |
| v0x=1.732051, v0y=1.0, v=2.000000167, offset=0 | 0.594845344204 | kin=0.550 | v0y-only K=0.516720331184 fails 0.550 |
| v0y=0.65, offset=0, theta=0 | 0.471603143684 | kin=0.450 | C_TRACK omitted K=0.098008 fails |
| v0y=0.75, offset=0, theta=0 | 0.482540643684 | kin=0.460 | C_TRACK omitted K=0.108945 fails |
| C_DISC omission on v0y=2.2, offset=0.1 | 0.916720331184 | kin=0.900 pass with C_DISC | C_DISC-omitted K=0.851720331184 fails 0.900 |
| turn zero: v=2.0, v0y=1.0, theta=π | 0.594845331184 | `turn_phase_speed_max<=V_EPS`, kin=0 | turn at 1.0 m/s red |
| zero-speed/high-theta: v=0, theta=π, rem=0, offset=0 | 0.065 | kin=0 | C_TRACK should be 0 at rem=0; fabricated kin=0.07 red; turn at speed>V_EPS red |
| near-target: rem=0.5, offset=0.1, v=5, theta_err=-0.132 | 0.481660631274 | kin=0.410 (opinion counterfactual [P2]) | C_TRACK omitted K=0.292635 fails; Phase C turn at 5 m/s red |
| high-speed far: rem=2.0, offset=0.2, v=9.5, theta_err=-0.15 | 0.993320840468 | kin=0.476 (opinion counterfactual [P2]) | a Phase C turn (`turn_phase_speed_max>V_EPS`) red |
| v=9.5, v0y=1.0, rem=2.0, offset=0 | 1.180782831184 | kin=1.000 | fabricated kin=1.200 red |
| v0x=5.0, v0y=0.1, rem=2.0, offset=0 | 0.477665642903 | kin=0.450 | v0y-only K=0.439376581184 fails 0.450 |
| joint, v0y=0.65, offset=0, rem=10 | K+0.10=0.571603 | kin=0.45+carrier 0.09=0.54 | fabricated sum 0.59 with carrier 0.09 fails |

The v15.1 A2/H fixtures (0.16161/0.35) are historical and do not score v16.1. A silent A_LAT,
A_MAX, `v0y²`, offset, C_DISC, or C_TRACK substitution is red. If a fixture needs a forced `kin`
above K, that is a mechanism STOP, not a waiver. The near-target/high-speed fixtures pin the
mechanism-opinion counterexamples (v16's Phase C turn false-fails); the zero-speed/high-theta
fixture pins the C_DISC floor.

### 4.3 G8.4 hard carrier+total separation quality and per-layer attribution

Settings `[P3]`; the 0.10 carrier cap, the 0.80 total guard, and the 0.80 arithmetic are [P1]
carried (§1.1). **G8.4 is the hard carrier+teammate separation-quality gate** (the r2 replacement
for the withdrawn G8.5 relative STOP). The checks use different operators and are not collapsed
into one `sep_push_y`:

```
carrier hard:        carrier_y_aggregate_m <= 0.10 + KIN_EPS
                     # S1 net-applied carrier-y authority, not total sep_push_y
total hard:          |sep_push_y_i| <= 0.80 + KIN_EPS
                     # total separation component raw_actual_end - nominal; physical guard
joint hard:          |kin_dy_i| + |carrier_y_aggregate_m| <= K_i + 0.10 + KIN_EPS
                     # carrier-layer joint, NOT total sep_push_y
```

`EPS_SEP_Y=0.80=2*A_MAX*SIM_DT²*5` [P1 arithmetic] is the hard total-separation guard; the
carrier aggregate and the joint are the carrier-quality readings. The joint check uses the
carrier-attributable layer; when G8.3 and the carrier hard cap both read correctly it is implied
by them, so it is a **recorded-field consistency gate**: it catches a total/carrier conflation or
a mixed-operator analyzer mutation (the v15.1 G8.4 defect), not an independent dynamical bound.
All three must hold, and a legal other-player contact is covered by the total layer rather than by
a relative G8.5 allowance.

**Per-layer attribution (signed, report-only).** Per decision:

```
carrier_y_layer_m  = carrier_y_net_m                    (signed net applied S1 carrier-y)
teammate_y_layer_m = sum_pairs teammate_delta_m.y       (signed recorded teammate correction)
other_player_y_m   = sep_push_y_i - carrier_y_layer_m - teammate_y_layer_m
                     # signed unattributed / other-player component; reported, no materiality gate
```

`carrier_y_aggregate_m` is the **unsigned** S1 net-applied magnitude
(`aggregate_m += |net_m|` after Gauss-Seidel, `engine/src/motion.rs:749`) and is the hard/joint
reading; it is **not** a signed layer and is never used in the closure. The signed layer is
`carrier_y_net_m` (`engine/src/s7b0c_probe.rs:1267-1268`). `other_player_y_m` includes
re-budget/Gauss-Seidel coupling and non-separation teammate interaction. The v16
`layer_residual_m` and `MATERIAL_LAYER_RESIDUAL_M=1e-6` are **dropped**: `other_player_y_m` is
defined as the closure term, so a separately defined residual is identically zero and its 1e-6
check is vacuous. Layers are signed and report-only; each layer is recorded in its native field
sign with a `layer_sign_convention` record that names `carrier_y_layer_m=carrier_y_net_m` and
`carrier_y_aggregate_m=unsigned`, and a missing/non-finite layer field is a schema STOP, but no
layer materiality gate exists and no gate may use the closure term. The pilot 6882 drive 7
decision 1 (0-based `drive_docs[7]`, `t_start=1693.5`) is the motivating example [P1 recomputable
from pair records; errata F6]: total `sep_push_y=-0.216415866`, carrier aggregate magnitude
0.013112626 (`carrier_y_net_m=0.001992111`), teammate sum -0.014608817; the signed closure is
`other_player_y_m = -0.216415866 - 0.001992111 - (-0.014608817) = -0.203799160`. The
carrier-attributable signed layer is 0.001992 (the aggregate 0.013113 is the unsigned hard
reading), the other-player/re-budget component is -0.203799, and the total is -0.216416. The
carrier-layer joint uses the aggregate field, so the 0.216 total must not be fed to the 0.10
carrier gate. The 6881 drive (total 0.053806, max_abs 0.679343) is the second example. Fixtures:
carrier aggregate 0.09 passes / 0.11 fails; total `sep_push_y` 0.79 passes / 0.81 fails; the
aggregate 0.013113 / signed net 0.001992 / other -0.203799 / total -0.216416 fixture passes the
carrier gate; a fixture that applies the 0.10 cap to total sep, feeds total sep to the joint,
uses the unsigned aggregate as the signed layer (which would report other -0.214920), or omits
`layer_sign_convention` is red. `sep_push_y` null/missing ⇒ STOP; `sep_push_y_pre` must be
recorded; the natural-contact floor uses the pre-exemption nonzero vector.

### 4.4 G8.5 max_abs_y — hard absolute path-quality STOPs; relative reading report-only

Settings are [P3]; 0.60 is a frozen v15.1 **[P3] setting** with no written derivation (errata
F5), and the 0.30/0.25 values are [P1] carried G8.2/G8.1. `max_abs_y<=0.60` is not a derived
quality threshold and is not a carried physical threshold (§0.4/§1.1). v16.1-r2 uses:

```
hard path quality:  max_abs_y <= 0.60 + KIN_EPS          # actual path
                    max_abs_y_no_sep <= 0.60 + KIN_EPS   # carrier-only reference path
diagnostic:         max_abs_y_no_sep <= 0.30             # report-only
                    max_abs_y_minus_no_sep               # report-only; 0.165 report threshold
                    max_abs_y_substep                    # report-only (0.1 s)
```

**No relative STOP exists.** The r1 `max_abs_y<=max_abs_y_no_s1+0.165` gate and the no-S1 shadow
are withdrawn (§4.1): they do not isolate the carrier layer within 0.165, so the relative STOP
was a [P3] gate that could false-STOP legal other-player contacts. The 0.60 checks are **hard
instrumentation/path-quality STOPs** on the actual and the carrier-only reference at 0.5 s
emitted beats. No physical derivation of 0.60 is claimed: it is the frozen v15.1 [P3] setting
(v15.1 §13 labels it [P3]; errata F5 records no written derivation), retained only because (i)
the errata F5 requires either a derivation or an explicit demotion; (ii) if the actual or the
reference exceeds 0.60, the drive is outside the regime where the path comparison/attribution is
interpretable, so the run STOPs for attribution rather than scoring a pass; and (iii) it bounds
the actual and reference paths so neither can excuse an unbounded excursion. It is not a
mechanism-quality reading: the carrier+teammate separation quality is the hard G8.4 gate
(§4.3: carrier aggregate `<=0.10`, total `|sep_push_y|<=0.80`, carrier-layer joint), and the
signed layers remain report-only. The old `max_abs_y_no_sep<=0.30` reference-validity gate is
**removed** because it is below legal M1 kinematics: v0y=2.2 gives a traverse of 0.378125; pilot
6882 drive 2 decision 1 (0-based `drive_docs[2]`, `t_start=820`) has v0y=1.926785, v=2.0977,
traverse 0.315770 >0.30 [P1 recomputable]. 0.30 is retained only as a diagnostic on the
carrier-only reference.

**0.165 is a report threshold, not a STOP [P3].** The `0.165=0.10+0.065` arithmetic (one
decision's carrier authority plus one discrete position error) remains documented, but with the
no-S1 reference withdrawn there is no pre-declared reference population whose actual-vs-reference
difference it can bound, so it cannot be a gate. It is recorded as
`max_abs_y_minus_no_sep = max_abs_y - max_abs_y_no_sep` (report-only): the forced other-player
fixture (§3.5) reports that the old carrier-only relative reading would exceed 0.165 (the M2
false-STOP demonstration), and the forced multi-decision push records the reading for
non-accumulation attribution. Neither reading can STOP the run, and no gate may consume it.

Fixtures: actual 0.59 passes / 0.61 fails; carrier-only reference 0.59 passes / 0.61 fails;
`max_abs_y_no_sep=0.10` is diagnostic and does not set any bound; the 0.165 relative reading has
no pass/fail. A missing/NaN `ref_beat_y`, a default-flag/current-y reference, a 0.1 s
substitution, a re-introduced no-S1 shadow, a relative `max_abs_y_no_sep+0.165` STOP, or an
analyzer that omits the 0.60 actual/reference checks is red; calling 0.60 a mechanism-quality
pass is red. The pilot's 0.679343/0.752993/0.688427 actual values and the 0.733 carrier-only
no-sep reference [P1 errata F5] exceed 0.60 and would instrumentation-STOP if reproduced; the
0.108/0.541 carrier-only references do not. The relative reading is [P4]/report-only; a
reproduced actual or reference 0.60 failure is an instrumentation/path-quality STOP.

### 4.5 G3 population — candidate-level pooled per stage, exact entry/exhaustion predicate

**Band unchanged.** `G3_BAND=CARRIER_SPEED_MS²/(2*A_BRAKE)+4*SIM_DT*CARRIER_SPEED_MS+ENTRY_TOL
=1.953125+2.0+0.25=4.203125 m` [P1 arithmetic].

**Population.** The G3 gate of record is **candidate-level pooled over the stage's eligible
decisions**, not per seed. Pilot pools 6841–6843; calibration pools **6801–6840 only**; the 6880
sentinel is excluded from every G3 pool (it has no percentile); selection pools 6901–6940, plus
6941–6980 only under the extension rule and then the two selection strata are pooled ×2. Per-seed
median/p10/p99/n are report-only.

**Exclusions (exact, 1-based):**
1. Exclude the drive's **first movement decision** (the first `movement` decision in the drive).
2. Exclude `rem <= G3_BAND + 1e-12`.
3. Exclude cap decisions: if the drive has a first `cap_reached` decision, exclude every movement
   decision with `decision_idx <= first_cap_idx` (1-based); never-cap drives keep decisions after
   the first movement decision.
4. Exclude high-start decisions with `|dir*v0x| > CARRIER_SPEED_MS + CAP_EPS` (5.0+1e-6).
5. **Entry/exhaustion (exact 1-based predicate):** entry needs no separate exclusion: the entry
   decision is either a non-movement decision (outside the movement population) or the drive's
   first movement decision, which exclusion 1 already removes. For an **exhausted** drive
   (`exhausted==true`), additionally exclude the **last movement decision**, i.e.
   `decision_idx == entry_decision_index - 1`. `entry_decision_index` is 1-based and equals
   (# movement decisions)+1 [P1: `engine/src/s7b0c_probe.rs`
   `s7b0c_entry_decision_index_is_one_based`]. Do **not** exclude the whole exhausted drive; a
   non-exhausted drive keeps its last movement decision. A missing/0 `entry_decision_index` on an
   exhausted drive is STOP evidence.
6. A missing/non-finite `rem`/`planned_dx`/`entry_decision_index` is STOP evidence, not a silent
   filter.

**Pilot raw check of the predicate [P1 recomputable].** Applying exclusions 1–4 to the frozen
pilot raw gives pooled n=112, p10=0.999587; adding exclusion 5 (last movement decision of
exhausted drives) gives n=107, p10=0.999551 (5 decisions removed: 6881:1, 6882:1, 6883:3).
Excluding whole exhausted
drives would give n=53, p10=0.856 and is explicitly rejected (it would STOP on a population
defect, not a mechanism reading). The analyzer's current `_g3_eligible` has no entry/exhaustion
predicate despite its comment (`analyze_s7b0c.py:469-489`) [P1]; v16.1 adds the exact predicate
above and a self-test.

**Thresholds.** Median `[0.95,1.00]`, p10>=0.90, p99<=1.052, pooled n>=10 per candidate. The
median band is a **pilot STOP condition**, not a report line. The pilot runs the fixed seeds
6841–6843, each with all seven arms; the six forced lateral levels run **once per pilot** after
the three seeds (no per-seed forced repetition, no adaptive continuation). If pooled n<10 after
6843, the pilot is inconclusive ⇒ STOP/new design. No fourth pilot seed. `g3_ratio` uses the
frozen analyzer formula `planned_dx/STEP`; C16's C1 law is re-measured, never borrowed from the
C′ proxy.

**B16 direction gate.** B16's pooled G3 must fail the band in the expected direction (median<0.95
or p10<0.90). The analyzer asserts this direction at pilot and selection; if B16 passes the band,
STOP/investigate. B16 is never selectable. B16's G8/S1/population failures are report-only; the
G3 direction is the only B16 gate.

**Per-seed reporting and review condition.** Per-seed median/p10/p99/n are report-only; no
per-seed 0.90/1.052 gate. To reduce pooled masking, if any A16/C16 seed with eligible n>=10 has
median<0.80, `PILOT_DECISION_V16_SHA256` must include a seed-level attribution and the coordinator
must explicitly accept it before calibration; unexplained ⇒ STOP/new version. This is a
pre-declared review condition, not a per-seed gate, and 0.80 is wide compared with the v12 B′
known-bad median 0.741 and the 0.95 gate [P1: v12 §8.9].

**1e-12 / 1e-6.** `PROJECTION_EPS_M=1e-12`: a recorded projection displacement counts as a
trigger only if it exceeds 1e-12; a displacement <=1e-12 is `projection_epsilon` numeric, not a
trigger. `MATERIAL_PAIR_RESIDUAL_M=1e-6`: a pair residual above 1e-6 is labelled material for
reporting; at or below it is `pair_residual_numeric`. The materiality label is **not** a conjunct
of `unresolved` (§4.6). A mutation using exact-zero tolerance is red. `MATERIAL_LAYER_RESIDUAL_M`
does not exist in v16.1.

### 4.6 S1 pair semantics — actual vs predicted, raw horizon, unique counting

For each pair record at a substep, with integrated positions/velocities:

```
rel_p = p_b - p_a; rel_v = v_b - v_a
t_raw = 0 if |rel_v|^2 <= 1e-18 else -(rel_p·rel_v)/(rel_v·rel_v)   # unclamped
d_pred_closest = |rel_p + rel_v*t_raw|                              # eventual closest approach
H_pair  = decision_end_t - substep_t          # remaining decision horizon, <= DECISION_DT
d_pred_in_horizon = |rel_p + rel_v*clamp(t_raw, 0, H_pair)|
pair_d_actual_min_m = min over the decision's substeps of dist(p_a, p_b)   # integrated positions
pair_actual_hard    = pair_d_actual_min_m < SAME_TEAM_MIN_DIST_M - 1e-9
pair_predicted_hard = (0 <= t_raw <= H_pair)
                      && (d_pred_in_horizon < SAME_TEAM_MIN_DIST_M - 1e-9)
                      && pair_unresolved
pair_future_predicted = (t_raw > H_pair)
                        && (d_pred_closest < SAME_TEAM_MIN_DIST_M - 1e-9)   # report-only
```

**Actual.** `pair_d_actual_min_m` is the minimum over the decision's **integrated substeps**
(0.1 s substeps, substep-only), not from `pair_pre_m`/`pair_post_m` and not a 0.5 s swept
reading; those v15.1 fields are predicted closest approaches (`closest_approach_sq`,
`engine/src/motion.rs:1104,1207,3644`) [P1]. The 0.5 s swept minimum is the separate G8.6
`min_swept_separation_m` reading (§4.7), not part of `pair_d_actual_min_m`. `pair_pre_m`,
`pair_post_m`, `pair_d_close_pred_m`, and `pair_t_close_raw_s` are renamed/kept as predicted fields
and are never used for `pair_actual_hard`. The new `pair_d_actual_min_m` is the actual STOP
reading.

**Unresolved.** `pair_unresolved` means the predicted post-correction closest approach
`pair_post_pred_m` (recomputed after all Gauss-Seidel/re-budget, within the horizon) is `<2.2`;
`clip_remainder_residual_m` materiality is report-only and is **not** a conjunct. A predicted
collision resolved by re-budget (`pair_post_pred_m>=2.2`) is not a STOP even if the residual is
tiny; a predicted collision left unresolved is a STOP even if the residual is <=1e-6.

**STOP rule.** A unique pair STOPs only if (1) `pair_actual_hard`; or (2) `pair_predicted_hard`
inside `0<=t_raw<=H_pair` and unresolved; or (3) a `prediction_clipped`/cap-clipped event is
unpaired (no `pair_id` + projected/absorbed remainder or `pair_infeasible` record), or a
wrong-sign/unrecorded remainder is found. `pair_future_predicted` (`t_raw>H_pair`) is report-only
even if `d_pred_closest<2.2`. This corrects the v15.1 16 rows: their predicted closest approaches
are at `t_eff=2.496–55.856 s` [P1 recomputable], far beyond any `H_pair<=0.5 s`; actual endpoint
min margin was 0.400 and swept min 2.339958, projections 0. A clamped `t_close` that makes
`t_raw>H_pair` unreachable is a red analyzer mutation (the v16 defect).

**Unique counting.** Record `pair_rows` (all substep rows), `pair_decision_rows` (unique
drive+decision+unordered pair), and `unique_pairs` (unique drive+unordered pair). Floors and STOP
counts use `unique_pairs`; report all three. The pilot's 16 rows = 14 decision rows = 13 unique
pairs; 14 rows/12 unique predicted-hard + 2 clip-only [P1 errata F1]. A row-count STOP or a
duplicate-pair STOP is a gate defect and must be fixed before seeding.

**U_c / remainder.** Keep the v15.1 sign rules: capped carrier remainder to teammate with opposite
sign; teammate clip remainder projected onto `u_c`; record `clip_remainder_projected_m`,
`clip_remainder_residual_m`, `clip_remainder_sign`, `teammate_y_remainder_sign`, `absorbed_m`.
`u_c.y=0`/`u_c.y<0` fixtures remain. Projection caps do not set false `cap_violation`; a
displacement <=1e-12 is numeric, not a trigger. `projection_triggers` uses the unchanged
production counter (`d_now < 2.2 - 1e-9`, `engine/src/motion.rs:3783`) [P1]; `PROJECTION_EPS_M=1e-12`
is an analyzer filter on recorded displacements, not a change to the counter. A mutation that
loosens the counter to 1e-12 or filters counted events above 1e-12 is red.

### 4.7 G8.1, G8.2, G8.6, carried gates

- **G8.1** `|end_shot_y|<=0.30` per completed drive; 0.29 passes, 0.31 fails [P1 carried].
- **G8.2** `|no_sep_end|<=0.25`; 0.24 passes, 0.26 fails; v12 no-sep maxima 0.700/0.749 retained
  known-red [P1]; A2/A3 counterfactuals 0.000/0.012 [P2]. The no-sep reference uses the per-beat
  M1 replay (§4.1).
- **G8.6** `projection_triggers==0` (unchanged counter), `constraint_infeasible_count==0`,
  `min_separation_margin_m>-1e-9`, `min_endpoint_separation_margin_m>=-1e-9` (endpoint>=2.2),
  `min_swept_separation_m>=2.14` on 0.5 s emitted beats, `sep_inf=0`. Substep min is diagnostic;
  a 0.1 s substitution is red.
- **G1/G2/G4/G5/G6/G7/G9** carry unchanged. Pilot G1/G2/G4/G5 report-only; calibration
  diagnostics; selection hard. v12 calibration G1 last-`u_post` 1/7 and G4 15/9 are
  selection-stage STOP risks, not waived. Any fresh fail at selection is STOP.

### 4.8 Gate self-test / mutation matrix

| fixture | pass | mutation ⇒ red |
|---|---|---|
| G8.1/G8.2 | 0.29 / 0.24 | 0.31 / 0.26; cumulative R1; v12 current-y; replay omitted; missing per-beat reference |
| G8.3 | v0y=2.2/offset 0.1 kin=0.900; total-speed kin=0.550; forced 0.65/0.75; near-target rem=0.5 kin=0.410; zero-speed theta=π kin=0 | C_TRACK omitted; A_MAX denom; A_LAT denom window; `v0y²`; offset omitted; C_DISC omitted; Phase C turn; turn above V_EPS |
| G8.4 | carrier 0.09; total 0.79; carrier-layer joint 0.54<=0.571603; 6882 aggregate 0.013113/net 0.001992/other -0.203799/total -0.216416 | carrier 0.11; total 0.81; joint total-layer substitution; carrier gate fed total; null accepted; aggregate used as signed layer; layer field/sign convention missing |
| G8.5/G8.6 | actual 0.59 and carrier-only reference 0.59 pass the 0.60 path checks; no_sep 0.10 diagnostic only; 0.165 reading no pass/fail; forced other-player fixture records other-player push >=0.20 m, passes the G8.4 layers and the 0.60 path checks, and reports old relative >0.165; 2.2/2.14/proj=0/sep_inf=0/min>-1e-9; forced >=3-decision 0.10 push holds per-decision layer<=0.10, total<=0.80, path<=0.60 | actual or carrier-only reference 0.61; missing per-beat no-sep; no-S1 shadow; relative 0.165 STOP; 0.1 s substitution; 0.5 per-decision push; cumulative reading fed to the 0.10 carrier gate; endpoint dropped; proj counter change; negative margin; 0.60 called mechanism quality |
| G3 | pooled n>=10, median/p10/p99 in band; B16 fails direction; 6880 excluded; exhausted last-movement exclusion n=107 | per-seed STOP; whole-drive exhausted exclusion; 6880 in pool; align hard exclusion; C16 proxy substituted; B16 direction skipped |
| S1 | actual 2.6; predicted future 1.5 at t*>H report-only; predicted 2.0 at t*=0.3 unresolved STOP; predicted-post 2.3 resolved pass; unique 13 | clamped t_close; pair_pre_m as actual; predicted-in-horizon hidden; row-count STOP; unpaired clipped; wrong-sign; residual-1e-6 conjunction |
| decomposition | +0.1/+0.05 | v12 `sep=actual-start`, `kin=0`; r1 substituted |
| C1 | precision=true, 0.25 | precision=false 1.0 m; C′ precision=false selected |

## 5. Probe and pilot harness — collection-first, seven arms

### 5.1 No asserts inside the arm loop; seven arms + forced control

The v15.1 test asserted inside the A″ seed loop and panicked at `s7b0c_probe.rs:2330`, so the
remaining arms never ran [P1 errata F4]. The v16.1 pilot is collection-first:

```
for seed in [6841, 6842, 6843]:             # fixed; no adaptive continuation
    for arm in [A16, C16, B16, M1-s0, M1-C, M1-damp, M1-cap]:
        run_arm; write raw/<arm>/seed-<seed>.json; write summary/<arm>/seed-<seed>.json
    # no gate assert in this loop
# per-arm aggregate after the seed loop (arm is in scope here)
for arm in [A16, C16, B16, M1-s0, M1-C, M1-damp, M1-cap]:
    write summary/<arm>/aggregate.json
run_forced_control()                        # six vy0 levels, ONCE per pilot, after the three seeds
for level in forced_levels:
    write forced/<level>/raw.json; write forced/<level>/status.json
# after all collection: build_raw, analyze, evaluate gates, write PILOT_DECISION
```

**Forced schedule (r2 fix).** The six forced vy0 levels are a single per-pilot collection after
the three seeds; they are **not** run once per seed. Counts are `raw_files==21` (7 arms × 3 fixed
seeds), `forced_levels_collected==6`, and `T_forced` is measured once (§8). If a future design
chose per-seed forced runs, it would change the paths/counts (`forced/<seed>/<level>`),
`forced_levels_collected` to 18, and `T_total` to `423c+3*T_forced+T_base`; that option is not
chosen.

A per-arm `catch_unwind(AssertUnwindSafe(...))` records `arm_panic` and continues; a panic in one
arm must not abort the others. If an arm panics, the final test fails after collection and the
arm is not gate-evaluated. **Collection completeness is tested before any gate assert:**
`arms_collected==7`, `raw_files==21` (7 arms × 3 fixed seeds), and
`forced_levels_collected==6` for the six vy0 levels
`{0.2,0.3,0.4,0.65,0.70,0.75}`, with per-level forced raw/status. Missing/partial => STOP/new
version, not a mechanism STOP. **Test-the-test:** `S7B0C_TEST_INJECT_A16_FAIL=1` is read only by
the **gate-evaluation** function after collection; the test uses synthetic seven-arm +
six-level forced collection records, asserts all seven arms plus all six forced levels are
present, then expects the injected A16 gate failure. The env var is cleared/refused during stage
runs: `run_stage.sh` refuses to start if any `S7B0C_TEST_INJECT_*` is set
(`analysis_status=refused_env`), and the stage runner clears it before cargo. **All seven arms +
all six forced levels are collected even if one arm fails;** no arm may be skipped because
another failed. M1-K/M1-gate are analyses over the same raw; M1-sweep is probe-only.

### 5.2 Runner analyzes captured raw on cargo nonzero while preserving failure

`run_stage.sh` must:
1. run `cargo test` with `set -o pipefail`, clean-tree/HEAD/tree guards, and a frozen
   seed-window/count/candidate/arm check;
2. capture stdout/stderr and all `S7B0C_RAW` lines even when cargo exits nonzero;
3. invoke `build_raw.py` and `analyze_s7b0c.py` over the captured raw, writing `analysis.json`
   with `cargo_exit`, `build_raw_exit`, `analyze_exit`, `raw_status`, `raw_count`,
   `arm_count`, `forced_count`, `forced_levels_collected`, `analysis_status`, and
   `failure_preserved=true`; `forced_count` counts the six vy0 levels and
   `forced_levels_collected` must be 6;
4. preserve the failure: final exit is nonzero if cargo, build, or analysis fails; `tee`/pipe
   cannot mask it;
5. always write `status.json` with `analysis_status∈{ok, no_raw, build_raw_failed,
   analyze_parse_failed, analyze_runtime_failed, cargo_failed, refused_env}`; if no raw is
   captured, `analysis_status=no_raw` and STOP, do not fabricate analysis; only `ok` permits gate
   evaluation.
6. **Status precedence (r2 fix).** `ok` means the **whole stage passed**: `cargo_exit==0`,
   `build_raw_exit==0`, `analyze_exit==0`, and complete raw. If `cargo_exit!=0` while raw capture,
   `build_raw.py`, and `analyze_s7b0c.py` all succeed, the status is `cargo_failed`
   (equivalently `analyze_ok_cargo_failed`); `failure_preserved=true`, the final exit is nonzero,
   and **gate evaluation is forbidden**. Analysis success never overrides a cargo failure; a
   runner that reports `ok`, or evaluates gates, after a nonzero cargo exit is a red mutation.

The v15.1 runner skipped the analyzer on cargo failure [P1]; v16.1 analyzes the captured raw and
still fails. The offline A″ analysis is a fallback, not the runner's behavior.

### 5.3 Candidate G3 assertions and per-seed/per-drive/per-pair schema

**G3 assertions.** G3 is asserted for A16/C16 on the candidate-level pooled stage window, and for
B16 as the **pooled G3 direction gate** (B16 must fail the band; its G8/S1/population failures are
report-only). Per-seed G3 is recorded and report-only with the §4.5 review condition.
M1-s0/M1-C/M1-damp/M1-cap are report-only; M1-s0 has no S1 (S1 checks N/A). The v16 wording “G3
is asserted only for A16/C16” is withdrawn because it conflicts with the B16 direction gate.

Per-seed schema: header (`PROBE_COMMIT`, `PROBE_TREE`, `MANIFEST`, seed, arm, stage),
drive/movement/entry counts, gates, G3 pooled/per-seed, S1 counts (`pair_rows`,
`pair_decision_rows`, `unique_pairs`, `actual_hard`, `predicted_hard_in_horizon`,
`future_predicted`, `trigger_only`, `pair_post_pred_m`), floors, integrity, runtime, arm/forced
collection flags (`arms_collected`, `raw_files`, `forced_levels_collected`). Per-drive: `origin`,
`y_entry`, `end_shot_y`, `no_sep_end`, `max_abs_y`,
`max_abs_y_no_sep`, `max_abs_y_minus_no_sep` (report-only), `max_abs_y_substep`,
`max_kin_dy`,
`max_sep_push_y_total`, `carrier_y_aggregate_m`, `drive_carrier_y_aggregate_m` (M1-cap),
`drive_cap_clipped`, `drive_carrier_y_remaining_m`, `drive_cap_reroute_count`,
`carrier_y_layer_m`, `teammate_y_layer_m`, `other_player_y_m`, `layer_sign_convention`,
`natural_contacts`, `predictive_pairs`, `carrier_prediction_pairs`, `unique_pairs`,
`pair_infeasible_actual`, `pair_infeasible_predicted`, reference per-beat fields
(`ref_beat_y` carrier-only for G8.2/G4/G8.5-`max_abs_y_no_sep`/diagnostic;
`ref_end_y`, `ref_entry_index`, `ref_entry_dist`, `ref_exhausted`, `entry_delay_s`).
Per-decision: v15.1
fields plus `phase`, `align_active`, `align_threshold`, `align_hysteresis`, `align_transitions`,
`turn_phase_speed_max`, `time_to_align_s`, `v_des`, `speed_start`, `v0x`/`v0y`, `K_i`, `C_TRACK`,
`kin_pass`, `joint_pass`, `sep_push_y_total`, layer fields,
`pair_rows`/`pair_decision_rows`/`unique_pairs`,
`actual_hard`/`predicted_hard`/`future_predicted`, `t_raw`, `H_pair`, `projection_epsilon_count`.
Per-pair: v15.1 fields plus `pair_t_close_raw_s`, `pair_horizon_s`, `pair_d_close_pred_m`,
`pair_d_pred_in_horizon_m`, `pair_d_actual_min_m`, `pair_post_pred_m`, `pair_within_horizon`,
`pair_unresolved`, `pair_actual_hard`, `pair_predicted_hard`, `pair_future_predicted`,
`pair_decision_key`, `pair_unique_key`, `material_residual`, `projection_epsilon`, with
`pair_d_actual_min_m` substep-only. The 0.5 s swept reading is `min_swept_separation_m` (G8.6),
not a per-pair actual field. Raw JSON
authoritative; 17 significant digits or shortest round-trip; null for non-finite.

### 5.4 Results tree, roots, and clean worktree

Each stage runs in a fresh worktree at the signed v16.1 `FREEZE_COMMIT`/`PROBE_COMMIT` (the probe
commit is clean; the allowed diff to the freeze commit is the detached manifest/FREEZE/freeze
record only, so the probe code tree is the frozen `PROBE_TREE`). `PROBE_TREE_V16` roots are
`engine/` plus `notes/probes/s7b0-v16/`; it excludes results. `RESULTS_TREE_V16` root is
`notes/probes/s7b0-v16-results/`; each stage has its own subtree (`pilot/`, `calibration/`,
`selection/`, `terminal/`) and hash (§0.2, §9). Results (`raw/`, `csv/`, logs, `analysis.json`,
`status.json`, `PILOT_DECISION`/`CALIBRATION_REPORT`/stage decision/sign-off) are moved out or
committed as a separate results record; `PROBE_TREE` never includes results. `PROBE_TREE_V16_SHA256`
uses the sorted recipe; per-seed headers cite the probe commit/tree/manifest. Main tree
`/root/code/pitchcraft` must remain untouched; no push unless the coordinator requests it.

### 5.5 Instrumentation, zero-RNG, reference replay

- `rng_state_of` zero-RNG checks per seed; violations 0; record `zero_rng_checks`.
- Pass-caught hook: segment-mode `tick_inner` creation calls
  `s7b0b_probe::on_drive_start(st,t,target,already_in_range,"pass_caught")` before
  `enter_shot_window`, under the same `#[cfg(all(test))] if active()` guard; no RNG; exactly once.
  The source guard scans every `start_shot_setup(` call site in `engine/src/lib.rs` and asserts
  each production ShotSetup creation has exactly one adjacent hook; it must not hardcode line
  numbers.
- Class guard: constructed segment-mode pass-caught drive records `origin=pass_caught`; natural
  calibration `pass_caught=0` ⇒ STOP.
- `reported_y != raw_actual_end_y`, `coordinate_restore_detected`, `missing_nominal`, a missing
  per-beat reference, or an unrecorded `sep_dx_internal` ⇒ STOP.
- Carrier-only reference replay: per-beat `ref_beat_y` at 0.5 s emitted beats with M1
  align/y_entry flags for G8.2/G4/G8.5-`max_abs_y_no_sep`/diagnostic; missing/wrong flags ⇒ STOP.
- **No no-S1 shadow (r2).** The v16 probe needs only the carrier-only per-beat reference: no
  22-player shadow, no `target_mode` mirror, no S1-inactive re-integration, no
  `ref_no_s1_beat_y`/`max_abs_y_no_s1`/`max_beatwise_diff_m`/`ref_no_s1_replay_ok`. The forced
  other-player fixture runs on the actual probe path with the actual S1 configuration; it is not
  a shadow. Implementing a no-S1 shadow or a relative 0.165 STOP is a red mutation.
- Probe implementation impact (no production path change; test-only guard): extend
  `reference_drive`/`RefDrive` to record `ref_beat_y` once per emitted Drive beat with the M1
  flags; `fill_decision_end`/the drive summary computes `max_abs_y_no_sep`,
  `max_abs_y_minus_no_sep`, and `max_abs_y_substep`. The analyzer, schema, summary and
  `GATE_SELFTEST` gain the forced other-player fixture (actual S1, all 22 players, recorded
  layers) and the carrier-only per-beat reference unit test; they do not gain a no-S1 shadow.
  The forced control's six levels and the fixture are inside the measured `T_forced`; no shadow
  cost term exists.

## 6. Windows, freshness, floors

### 6.1 Windows and complete consumed/fresh map

Window ids are [P3] v16.1 settings unless marked [P1] (historical consumed/reserved windows).

| purpose | seeds | count | use | label |
|---|---|---|---|---|
| v16.1 pilot | **6841–6843** | 3 fixed | seven arms per seed; six forced levels once per pilot; no adaptive continuation | [P3] |
| calibration main | **6801–6840** | 40 | A16/C16; separation-mechanism sign-off | [P3] |
| calibration sentinel | **6880** | 1 | pass-caught/class-presence; excluded from G3 pools; separate stratum | [P3] |
| selection | **6901–6940** | 40 | A16, C16, B16; hard gates | [P3] |
| extension | **6941–6980** | 40 | only on per-window floor; rerun/pool 6901–6980 | [P3] |
| terminal | **7001–7200** | 200 | selected candidate only | [P3] |
| official L1 | **401–600** | 200 | report-only; not selection/terminal/blind | [P1 carried] |
| v15.1 pilot consumed | **6881–6883** | — | invalidated; no v16.1 use | [P1] |
| unused v16.1 gaps | **6844–6879, 6884–6900, 6981–7000** | — | unused | [P3] |
| v12/v16.1 reserved | **7201–7500** | — | no v16.1 use; v12 7201–7220 consumed, 7221–7500 not run | [P1: tasks 6.34; v12 §7.2] |

6841–6843 were explicitly unused in v15.1 [P1: v15.1 §6.1]; the draft spot-check found no seed
use (only the decimal `64.6842` in a P38 fixture), but the authoritative fresh scan is §6.2. 6880
was reserved but never run (the v15.1 pilot STOP prevented calibration), so it is available as the
v16.1 sentinel subject to the fresh scan. 6881–6883 are consumed. 401–600 is official L1 with v5
consumed 401–420/401–440 and is **not** a blind window [P1: v12 §7.2].

**Complete occupied-window map [P1: v12 §7.2, v15.1 §6.1, plus v16.1 windows].** 1–160 /
1–80 / 1–40 / 1–8 / 42 tuning/fast probes/S3C/adjacent; 201–320 and 321–440 L1 holdout/blind;
401–600 official L1 (v5 401–420/401–440); 601–800/801–1000/1001–1200/1601–1800 official A
windows; 1201–1237 frozen anchors; 1238–1400 used (p19); 1401–1600 S4 confirmation;
1801–2600 S4.1R; 2601–4000 S5b.2/S4.1G; 4001–4200 BUG-0001 scan (contaminated); 4201–5000 F2
v2/v3; 5001–5400 reserved 6.29; 5401–5800 S6/6.30; 5801–6000 reserved 6.31; 6001–6400 S6
calibration/confirmation; 6401–6800 S6 kept clean; 6801–7200 v16.1 windows as above;
7201–7500 v12 reserved (7201–7220 consumed; 7221–7500 not run; no v16.1 use). Any v16.1 claim
over a window outside 6801–7200 is report-only and cannot be a gate.

### 6.2 Freshness scan (v16.1, full repo)

New scan: tracked + untracked including `.scratch/notes/`; exclude `.git`, `target`,
`node_modules`; id regex **`(?:68\d\d|69\d\d|7[0-5]\d\d)`** with token boundaries (covers
6801–7599, including the reserved 7201–7500/7301–7500); classify `DEFINITION`, `USE`,
`SOURCE_RANGE`, `DECIMAL_FALSE_POSITIVE`.

- **Whitelist / `DEFINITION_PATHS_V16`:** v16.1 prereg/changelog/signoff/freeze record/owner
  artifact; the v16.1 r1/r2 errata and response matrix; v15.1 prereg/changelog/signoff/freeze
  errata; pilot-STOP errata; v15.1/v12 STOP records; v12 prereg/signoff/changelog; v15.1 probe
  manifest/seed lists/FREEZE and the v15.1 probe-freeze/sign-off docs
  (`notes/s7b0c-probe-freeze.md` sha256 `decd49eb…b19c`;
  `notes/s7b0c-probe-freeze-signoff.md` sha256 `97e9dc41…1328`); **the v16.1
  probe source, run scripts, seed lists, manifest, schema and freeze JSON**; tasks 6.34–6.40;
  v16.1 design matrices. These define windows/ids and are `DEFINITION`, not `USE`. The design-
  freeze whitelist covers design docs; the probe-freeze whitelist is regenerated from the probe
  manifest so every v16.1 probe source/run/seed file is covered and hashed in
  `DEFINITION_PATHS_V16_SHA256`.
- **`HISTORICAL_CONSUMED` class (NF2).** The full-repo scan will hit the historical v15.1/v12
  probe source and the frozen v15.1 pilot and v12 calibration evidence. These paths are
  classified `HISTORICAL_CONSUMED`, a path-and-hash-frozen subclass of `DEFINITION`, not fresh
  `USE`:
  1. `engine/src/s7b0c_probe.rs` (v15.1 probe source; the v16.1 probe is a fresh file/tree);
  2. `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/run/*` (v15.1 run scripts,
     seed lists, manifest, FREEZE, controls);
  3. `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15-results/pilot/*` (v15.1 pilot
     raw/CSV/PILOT_DECISION/analysis/HASHES);
  4. **the v12 probe/results tree** `openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/`
     (`MANIFEST.md` sha256 `c096356c…126b`; `RESULTS_RECORD.md` sha256 `1e50d470…09c89`;
     `run/*`, `harness/*`, `results/*`, and the prefix files `base-identity-reproduction.md`/
     `CALIBRATION_STOP_ERRATA.md` — the whole prefix is hash-frozen). It pins
     `RESULTS_TREE_SHA256=da2fc37b59b8837f9293c50d26e685f1962272d49692f6da35bccef14a4ca491`
     (249 files under `results/`, sorted `relative_path \0 sha256(file) \n`) and
     `PROBE_TREE_SHA256=bc2f1ead…2d20` (162 files, `PROBE_COMMIT=eaa3474…`).
  The shorter `notes/probes/s7b0-v15/…`/`s7b0-v12/…` forms in this prereg are relative to the
  OpenSpec change root. The class is enumerated and hashed in
  `HISTORICAL_CONSUMED_V16_SHA256` and included in `DEFINITION_PATHS_V16_SHA256`. The
  `6881–6883` and `7201–7220` ids in those files are consumed evidence, not v16.1 uses; the
  v12 tree contains 7201–7220 evidence (82 files with explicit `"seed": 720x` fields and 248
  files with 7201–7220 tokens under `results/`, plus `run/seed_lists.json` and `MANIFEST.md`),
  and 7201–7220 is consumed there; the v16.1 probe source/run/seed files remain separately
  `DEFINITION` under the v16 probe root. The class is path-based: a new/unlisted file, or a
  changed hash under a listed path, is not historical and a seed id in it is `USE`.
- **Negative controls:** decimal false positives such as `64.6842`; source line ranges (current
  `engine/src/lib.rs` call sites and `.scratch/notes` source ranges); a range immediately
  preceded by `:`/`/` in a source-path line is `SOURCE_RANGE`, not `USE`; a genuine
  `seed:`/`seeds`/`start`/`w` range is `USE`. A fresh `seed: 6842` added to a new file (even one
  named historical) is `USE`.
- **Freeze and hash:** `SCAN_SCRIPT_V16_SHA256`, `DEFINITION_PATHS_V16_SHA256`,
  `HISTORICAL_CONSUMED_V16_SHA256`, `NEGATIVE_CONTROLS_V16_SHA256`, `FRESHNESS_V16_SHA256`,
  `INDEPENDENT_SCAN_V16_SHA256`, and the probe-freeze `FREEZE_JSON_V16_SHA256`.
- **Independent scan:** a second implementation/operator (`git grep`/ripgrep with a different
  regex) must independently confirm **0 fresh seed uses in 6801–7500**, after excluding the
  frozen `HISTORICAL_CONSUMED` class and the v16.1 `DEFINITION` files; both results and the
  sign-off are hashed. A fresh use, a hash mismatch in the historical class, or a `USE` under a
  v16.1 definition path ⇒ STOP/new windows; no fallback to 401–600.
- The scan runs at design freeze and probe freeze; a stale scan is not authority.

### 6.3 Floors

Floor counts are [P3] v16.1 population settings unless marked carried; the per-seed movement/
P5b and 40-seed class floors are [P1] v15.1 §5.3 carried.

**Per-seed (STOP, not extension-fixable):** >=1 drive; and either >=1 movement decision or >=1
immediate entry. “Immediate entry” means **P5b** (`entry && !exhausted && no movement decision`);
non-P5b immediate/already-in-range entries do not satisfy the floor and are reported separately.
A single seed failing this => STOP. **Pilot aggregate (3 fixed seeds):** >=1 pass_caught, open_play,
natural contact (pre-share !=0), real applied 0.12 share, carrier-involving prediction pair,
six-level forced lateral fixture, movement/P5b per seed, and **all seven arms + six forced
levels collected** (`arms_collected==7`, `forced_levels_collected==6`). Natural `align_active`
may be 0; the forced A2/M1-C
control satisfies the align-active presence check; natural align_active is report-only. A zero
class other than natural align_active => STOP.

**Calibration/selection 40-seed floors:** >=20 P5a, >=20 P5b, >=20 transient, >=20 steady, >=20
reachable, >=20 natural contacts, >=2 cap drives, >=2 first-decision transient, >=20 open_play,
>=20 pass_caught, >=5 long_rem (start_rem>20 m; v12 10 % share report-only). Calibration has no
extension: any floor failure => STOP/new version. Extension 6941–6980 is selection only; a
selection per-window failure may extend once, and after extension the floors are pooled ×2 (40
P5a, 40 P5b, 40 transient, 40 steady, 40 reachable, 40 natural contacts, 4 cap, 4 first-transient,
40 open_play, 40 pass_caught, 10 long_rem); the two strata are also reported separately.

**Real 0.12 floor:** >=1 real applied 0.12 share on a natural carrier pair per calibration window;
a 0-with-absorption result is `carrier_share_0_absorbed` and does not satisfy the floor; only
0-with-absorption => STOP. **Rare classes:** natural zero-crossing/high-lateral reversal are
report-only when the forced gate-1 fixture passes; if the forced fixture fails => STOP. Natural
counts are reported per candidate and combined, not a hard absence floor. **6880 sentinel:**
per-seed floors only; class presence/P5a/P5b report; no percentile; excluded from G3.

## 7. Staged freeze, stage gates, pilot STOP thresholds, outcome matrix

### 7.1 Design freeze and probe freeze are separate

| stage | content | artifact/hash | STOP |
|---|---|---|---|
| **design freeze** | v16.1 prereg/changelog + r1/r2 errata + response matrix + 3 freeze-readiness opinions + coordinator sign-off + owner scope/fallback sign-off + design seed/candidate/arm matrices + freshness | `V16_FREEZE_COMMIT`, `PREREG_V16_1_SHA256`, `CHANGELOG_V16_1_SHA256`, `ERRATA_V16_SHA256`, `ERRATA_R2_V16_SHA256`, `RESPONSE_MATRIX_V16_SHA256`, `OPINIONS_V16_SHA256`, `SIGNOFF_V16_SHA256`, `OWNER_SCOPE_FALLBACK_V16_SHA256`, `FRESHNESS_V16_SHA256`, `SCAN_SCRIPT_V16_SHA256`, `DEFINITION_PATHS_V16_SHA256`, `HISTORICAL_CONSUMED_V16_SHA256`, `NEGATIVE_CONTROLS_V16_SHA256`, `INDEPENDENT_SCAN_V16_SHA256` | missing opinion/owner scope/fallback/freshness/errata/matrix => STOP; no probe freeze/pilot |
| **probe freeze** | fresh v16.1 probe + analyzer/gates/self-test/manifest/seed lists/candidates + seven-arm collection-first harness + carrier-only per-beat reference + identity | clean `PROBE_COMMIT`, `PROBE_TREE_V16_SHA256`, `MANIFEST_V16_SHA256`, `ANALYZER_V16_SHA256=GATES_V16_SHA256`, `GATE_SELFTEST_V16_SHA256`, `SEEDS_V16_SHA256`, `CANDIDATES_V16_SHA256`, `PATH_IDENTITY_V16_SHA256`, `RUNTIME_BUDGET_V16_SHA256`, `DEFAULT_BUILD_STREAM_V16_SHA256`, `SCHEMA_V16_SHA256`, `RUN_STAGE_V16_SHA256`, `FREEZE_JSON_V16_SHA256` | identity/default stream/zero-RNG/source guard/hash/test-the-test/carrier-only per-beat reference/forced other-player fail => STOP; rollback `a777521`/`5ee42ee` |
| **pilot** | 6841–6843 fixed (all three), seven arms each; six forced levels once per pilot | `PILOT_DECISION_V16_SHA256`, `PILOT_RESULTS_TREE_V16_SHA256` | A16 mechanism/G3/G8 fail => STOP after attribution; C16-only fail => C16 non-selectable; B16 not G3 fail => STOP; incomplete collection/forced/7 arms/six levels => STOP/new version |
| **calibration** | 6801–6840 + 6880 sentinel, A16/C16 | `CALIBRATION_REPORT_V16_SHA256`, `CALIBRATION_RESULTS_TREE_V16_SHA256`, `SEPARATION_MECHANISM_DECISION_V16_SHA256` | floor/vacuity/instrumentation/pooled G3/G8 hard fail => STOP; no extension |
| **separation sign-off** | coordinator signs applied 0.12/aggregate/clip/positive control/layers/non-accumulation | signed decision + `SEPARATION_SIGNOFF_V16_SHA256` | not signed / real 0.12 absent / pair infeasible => STOP; no selection |
| **terminal baseline** | default behavior on 7001–7200; per-seed counts; fresh SE | `BASELINE_V16_SHA256`, `SE_THRESHOLD_TABLE_V16_SHA256` | baseline/SE/freshness fail => STOP |
| **threshold sign-off** | signs 3·SE table + owner-delegated sensitivity acceptance | signed table + `THRESHOLD_SIGNOFF_V16_SHA256` | not signed / SE>1.25× proxy => STOP |
| **selection** | 6901–6940 (+6941–6980 only on floor); A16→C16; B16 | `RESULTS_COMMIT_SELECTION_V16`, `SELECTION_RESULTS_TREE_V16_SHA256` | probe/gate/floor fail => STOP; no silent C16 |
| **terminal** | 7001–7200, selected only, same shared path; 11 metrics | `RESULTS_COMMIT_TERMINAL_V16`, `TERMINAL_RESULTS_TREE_V16_SHA256`, `RESULTS_TREE_V16_SHA256` | fail => STOP; no switch/waiver |
| **S7b-engine** | only after terminal pass; mechanism + re-anchor; two-commit rollback unit | production commits | any v5 stop-line/terminal fail => STOP; rollback `a777521`/`5ee42ee` |
| **protocol-only fallback** | only under signed §14.4 artifact after a v16.1 STOP; protocol/continuous-time ShotSetup/`shot_expiry_flush`/expiry tail/P29/p16/re-anchor; `Off` default | protocol record + hashes | mechanism pass claim / selection/terminal claim => invalid; rollback `a777521`/`5ee42ee` |

Design freeze does not include calibration/sign-off/baseline/thresholds. **Pilot seeds 6841–6843
are allowed only after both freezes; selection/terminal candidate seeds are forbidden before the
pilot, calibration, separation sign-off, terminal baseline, and threshold sign-off complete.**
No probe-only rerun. The v15.1 probe tree is not a v16.1 probe. The owner artifact is a design-
freeze prerequisite (§1.5); unsigned/default => S7b remains STOPPED.

### 7.2 Pilot STOP thresholds and fixed seeds

Pilot order: run all seven arms A16, C16, B16, M1-s0, M1-C, M1-damp, M1-cap and the forced lateral
disturbance (six levels once per pilot, after the seeds) **regardless of early failures**; then
evaluate. If A16 fails, STOP after recording
attribution; M1-s0/M1-C/M1-damp/M1-cap tell whether S1, the legacy align, damping, or the drive
cap is the cause. If only C16 fails, C16 becomes non-selectable and A16 proceeds (pre-declared).
If B16 does not fail the pooled G3 direction => STOP/investigate. **Pilot STOP scope:** the STOP
rows apply **only to A16/C16**. B16 is the G3-direction gate; its G8/S1/population failures are
report-only. M1-s0/M1-C/M1-damp/M1-cap are ablations/controls and report-only; M1-s0 has no S1
(S1 N/A); the forced control is a fixture, not a candidate.

Thresholds in this table are [P1] carried physical thresholds unless marked [P3] (pooled G3
population, collection counts); the relative 0.165 reading is report-only, not a threshold. The
derived readings are §4/§7.1.

| check | pilot STOP threshold |
|---|---|
| end / no-sep | any `|end_shot_y|>0.30` or `|no_sep_end|>0.25` |
| kin / separation (A16/C16) | any `|kin_dy_i|>K_i`; carrier aggregate `>0.10+eps`; total `|sep_push_y_i|>0.80`; carrier-layer joint fail |
| max_abs_y | actual `>0.60` or carrier-only reference `>0.60` instrumentation/path-quality STOP; `max_abs_y_no_sep<=0.30` and `max_abs_y - max_abs_y_no_sep`/0.165 are report-only; no relative STOP |
| G3 | pooled median outside `[0.95,1.00]`, p10<0.90, or p99>1.052; pooled n<10 after the three fixed seeds 6841–6843 => inconclusive STOP/new design |
| G8 | any G8 hard fail for A16/C16 |
| S1 (A16/C16) | actual pair `<2.2`; predicted pair `<2.2` at `0<=t_raw<=H_pair` unresolved; real 0.12 absent; wrong-sign/unrecorded remainder; unpaired `prediction_clipped`/cap-clip; net aggregate >0.10 |
| populations | pass_caught<1, open_play<1, natural contact<1, carrier prediction pair<1; natural align_active may be 0 if forced A2/M1-C passes |
| collection/integrity | `arms_collected!=7`, `raw_files!=21`, `forced_levels_collected!=6`, any arm/forced level missing/partial, forced levels run more than once; zero-RNG, shared-call/beat/entry-zeroing, `reported_y!=raw`, missing per-beat carrier-only reference, hash mismatch; test-the-test not emitting all arms/levels |
| runtime | projected terminal >6 h or pilot >108 s/candidate-seed |

Phase rule: pilot report-only for carried G1/G2/G4/G5; calibration diagnostics; selection hard. A
pilot G1/G2/G4/G5 failure is recorded/attributed but does not itself STOP; it must be resolved
before selection. **Fixed seeds:** run 6841, 6842, and 6843 unconditionally, each with all seven
arms; the six forced levels run **once per pilot after the three seeds** (not per seed), before
any gate evaluation; there is no adaptive continuation, no early stop for a good margin, and no
fourth seed. `raw_files==21`, `forced_levels_collected==6`, `T_forced` measured once. Pooled gates
and STOP are evaluated after all collection. If pooled n<10 after 6843, the pilot is
inconclusive => STOP/new design; the median band is a STOP condition, not report-only. Exact
seeds/decision freeze in `PILOT_DECISION_V16_SHA256` before calibration.

### 7.3 Candidate outcome matrix (pre-declared)

| A16 | C16 | B16 | outcome |
|---|---|---|---|
| pass | pass | G3 direction fail | **A16** (fixed order) |
| fail | any | any | **STOP** run-level (A16 is primary even if C16 would pass); fallback after owner sign-off; no second mechanism iteration |
| pass | fail | G3 direction fail | **A16 only** (C16 non-selection is pre-declared, not run-level STOP) |
| pass | pass/fail | not G3 direction fail | STOP/investigate (B16 broken; C16 non-selection does not rescue it) |

B16 must fail the pooled G3 band; never selectable. No post-selection switch. M1-cap/M1-damp/
M1-C cannot be substituted into this matrix.

### 7.4 One-iteration cap, fallback, and S6

If v16.1 fails any hard gate, the run STOPs and the coordinator records attribution. The
pre-agreed fallback is **S7b-protocol-only** under the signed §14.4 owner artifact (§1.4): not a
mechanism pass, not a candidate selection, not an S6 claim. No v16.2 mechanism iteration; a
future mechanism is a new prereg/version with new ids and owner decision. S6 remains the
bottleneck; v16.1 neither solves nor unblocks S6. A v16.1 STOP is recorded in tasks 6.40; the
fallback record states the claims it does and does not make.

## 8. Runtime, power, OC table, threshold formula

v15.1 pilot measured 2.85 s/candidate-seed [P1: 3 A″ candidate-seeds in 8.56 s]; v12 calibration
measured 2.62 s/candidate-seed [P1: 104.91 s off / 104.44 s ON for 20 seeds × 2 candidates]. v16.1
counts seven arms:
- pilot: 3 fixed seeds × 7 arms = 21, plus six forced levels once (`T_forced`, measured);
- calibration 41×2=82; selection 40×3=120; terminal 200.

`T_pilot=21c+T_forced`; `T_total=T_pilot+82c+120c+200c+T_base=423c+T_forced+T_base`. At c=2.85 s:
`423*2.85=1205.55 s`; `T_base=986.08 s` [P1: `logs/baseline_l1_401_600.log`]; `423c+T_base=2191.63 s
≈36.53 min` **excludes the measured `T_forced`**; the total is `2191.63 s + T_forced`. A 3×
mechanism cost (c=8.55 s) projects `423*8.55+986.08=4602.73 s ≈76.71 min` **excluding the forced
cost**; the conservative 3× projection adds `3*T_forced`, i.e. `4602.73 s + 3*T_forced` (<2 h
subject to measured `T_forced`), and terminal `200*8.55=1710 s ≈28.5 min` (<1 h) has no forced
term. `T_forced` is filled only by the pilot measurement [P4], not assumed, and is frozen in
`RUNTIME_BUDGET_V16_SHA256`. Timeboxes: `T_pilot_timebox=21c+T_forced`,
`T_total_timebox=T_pilot+T_cal+T_sel+T_term+T_base` (the timebox already carries `T_forced` through
`T_pilot`). Pilot freezes the actual formula/timebox;
terminal >6 h projected or any stage over timebox => STOP/coordinator; no truncation. The six
forced levels (once per pilot) are inside the measured `T_forced`; the carrier-only per-beat
reference is inside `c`; there is no shadow cost term.

**Power.** Terminal 200 seeds, selected only. Fresh baseline 7001–7200; 3·SE via 2000 bootstrap
replicates, two independent 200-seed samples, 11 metrics, `sum(num)/sum(den)`, seed `20261214`
[P1: v12 §11.2]. At a 3·SE threshold, power at the signed threshold is ≈50 %; MDE80≈3.84·SE
[P1: v12 §11.2]. **Pass = “failure to reject” the null at the signed threshold; it is not
non-inferiority and must never be described as non-inferiority or “no degradation”.** The
per-metric provisional thresholds are the v12 §11.2 table (`0.020…0.107`; minimum 0.020 arc)
[P1]; the fresh baseline recomputes `threshold_i=max(0.020, ceil_to_0.001(3*SE_i))`. No 600
fallback, no 0.02 run. Fresh SE >1.25× proxy or <10 non-zero denominator seeds => STOP; no
recomputed table inside v16.1.

**Operating-characteristics table (one-sided, threshold=3·SE) [P3 normal approximation from the
[P1] 3·SE rule].** Let `k` be the true degradation in SE units; pass probability is `Φ(3-k)`.

| true degradation | pass probability | rejection power (1−pass) | meaning | label |
|---|---:|---:|---|---|
| 0 (null) | 0.998650 per metric | 0.001350 per metric | false-failure 0.001350 per metric; family-wise null false-failure **0.024** | [P3] arithmetic / [P1: v12 §11.2 bootstrap] |
| 1·SE | 0.977250 | 0.022750 | low sensitivity to small degradation | [P3] |
| 2·SE | 0.841345 | 0.158655 | | [P3] |
| 3·SE (signed threshold) | 0.500000 | 0.500000 | false-pass at true=threshold is 50 % | [P3] |
| 3.84·SE (MDE80) | 0.200454 | 0.799546 | 80 % rejection of a 3.84·SE true effect | [P3] |
| >3.84·SE | <0.20 | >0.80 | higher degradation is more likely to fail the gate | [P3] |

The **family-wise null false-failure 0.024 is the v12 §11.2 bootstrap value** [P1: v12 §11.2],
not the independent-metric normal product. For reference only, 11 independent normal metrics at
per-metric 0.001350 would give `1-(1-0.001350)^11 ≈ 0.01475`; that independent approximation is a
diagnostic, not the gate's family-wise rate. The table's 0.024 label and the §14.4 acceptance use
the bootstrap value.

The owner-delegated sensitivity acceptance is signed at design freeze in the §14.4 artifact (not
only at the later threshold sign-off): 200 seeds/3·SE, ≈50 % power at the threshold, 80 % power
only at 3.84·SE for high-variance metrics (roughly 325 seeds would be needed for 80 % at the
threshold), family-wise null false-failure 0.024, no non-inferiority claim, no 600 fallback. If
the owner requires powered non-inferiority, the run does not proceed under this terminal; the
options are a new prereg with a larger terminal or the protocol-only fallback.

## 9. Evidence, commits, hashes

Per candidate × seed: `raw/<candidate>/seed-<seed>.json` and
`csv/<candidate>/seed-<seed>-{decisions,drives,pairs}.csv`; raw authoritative; 17 significant
digits or shortest round-trip; null for non-finite; per-seed headers cite probe commit/tree/
manifest. Required hashes: `V16_FREEZE_COMMIT`, clean `PROBE_COMMIT`,
`PILOT_DECISION_V16_SHA256`, `PILOT_RESULTS_TREE_V16_SHA256`,
`CALIBRATION_REPORT_V16_SHA256`, `CALIBRATION_RESULTS_TREE_V16_SHA256`,
`SEPARATION_MECHANISM_DECISION_V16_SHA256`, `SEPARATION_SIGNOFF_V16_SHA256`,
`BASELINE_V16_SHA256`, `SE_THRESHOLD_TABLE_V16_SHA256`, `THRESHOLD_SIGNOFF_V16_SHA256`,
`PREREG_V16_1_SHA256`, `CHANGELOG_V16_1_SHA256`, `ERRATA_V16_SHA256` (the r1 errata,
`b31d8dd1…31c9`, canonical), `ERRATA_R2_V16_SHA256` (recorded in the design-freeze packet after the final
write), `RESPONSE_MATRIX_V16_SHA256` (final response-matrix bytes; pinned in §0.2), `OPINIONS_V16_SHA256`, `SIGNOFF_V16_SHA256`,
`OWNER_SCOPE_FALLBACK_V16_SHA256`, `FRESHNESS_V16_SHA256`, `SCAN_SCRIPT_V16_SHA256`,
`DEFINITION_PATHS_V16_SHA256`, `HISTORICAL_CONSUMED_V16_SHA256`, `NEGATIVE_CONTROLS_V16_SHA256`,
`INDEPENDENT_SCAN_V16_SHA256`,
`PATH_IDENTITY_V16_SHA256`, `PROBE_TREE_V16_SHA256` (detached), `MANIFEST_V16_SHA256`
(separate), `FREEZE_JSON_V16_SHA256`, `RESULTS_TREE_V16_SHA256`,
`SELECTION_RESULTS_TREE_V16_SHA256`, `TERMINAL_RESULTS_TREE_V16_SHA256`,
`ANALYZER_V16_SHA256=GATES_V16_SHA256`, `GATE_SELFTEST_V16_SHA256`, `SEEDS_V16_SHA256`,
`CANDIDATES_V16_SHA256`, `RUNTIME_BUDGET_V16_SHA256`, `DEFAULT_BUILD_STREAM_V16_SHA256`,
`SCHEMA_V16_SHA256`, `RUN_STAGE_V16_SHA256`. Historical evidence hashes cited by the freshness
class: `V12_RESULTS_TREE_SHA256=da2fc37b…ca491`, `V12_MANIFEST_SHA256=c096356c…126b`,
`V12_RESULTS_RECORD_SHA256=1e50d470…09c89`; `V15_PROBE_FREEZE_SHA256=decd49eb…b19c`,
`V15_PROBE_SIGNOFF_SHA256=97e9dc41…1328`. Tree serialization: sorted
`relative_path \0 sha256(file) \n`; exclude `.git`, `target`, `node_modules`; include
`HASHES.txt`. No `PRODUCTION_PREFIX_SHA256`/`INJECTION_SHA256`.

## 10. Stop-lines

Numeric thresholds in this section are the labelled values defined in §1.1/§4/§7; the stop-line
repeats them as pointers and introduces no new measurement.

1. Any post-seed change to mechanism/gate/population/threshold/window/candidate/arm/analyzer/
   probe path/hash => new version + new ids + full rerun. No override/mask/coordinate restore/
   velocity zeroing/heading teleport; `reported_y != raw_actual_end_y` is STOP.
2. No candidate passes all hard gates => STOP; no S7b-engine/viewer work. No candidate switch
   after selection, no waiver, no silent C16 upgrade.
3. A gate not derivable from frozen physics, or ambiguous after opinions (M1 phase law, K_i
   geometry/tracking, G8.5 absolute path checks, G8.4 layers, G3 pooling, pair semantics) =>
   STOP; do not seed. The v16.1 choices are pre-declared, not re-opened.
4. Zero-RNG violation, tree/manifest/analyzer/gate/hash mismatch, missing raw/CSV,
   `nominal_end_y`/`sep_push_y`/`sep_dx_internal`, missing per-beat carrier-only
   reference, or missing terminal evidence => STOP.
5. Local `proj>1e-12`, `sep_inf>0`, `min<=-1e-9`, endpoint<2.2, 0.5 s `min_swept<2.14` => STOP;
   no 0.1 s substitution. B16 passes the pooled G3 band or fails in the wrong direction =>
   STOP/investigate.
6. 401–600 used for selection/terminal/tuning or called blind; v5/v12 masked, carrier-only, or
   aggregate-only data as v16.1 evidence; terminal metric outside signed threshold, L3/absolute
   fail, zero-test guard, <200 seeds, stale baseline, or 0.02 without sign-off => STOP; no
   switch/waiver.
7. Per-seed floor failure, or per-window floor absent after the 6941–6980 pooled rule => STOP;
   pooled G3 n<10 after 6843 => inconclusive STOP/new design.
8. Default-suite red outside expected golden/pins, or production behavior change outside the
   S7b-0a refactor/S7b-0b probe scope => STOP. S7b-0a identity failure, v16.1 probe/mechanism/
   instrumentation failure, `PATH_IDENTITY` mismatch, pass-caught hook missing/duplicated, source
   guard red/hardcoded lines, or natural `pass_caught=0` => STOP.
9. S1 real 0.12 absent, no natural trigger, 0.5 fallback observed, actual pair `<2.2`, predicted
   pair `<2.2` at `0<=t_raw<=H_pair` unresolved, wrong-sign/unrecorded clip/remainder,
   `prediction_clipped` without recorded absorption, net aggregate >0.10+eps, or positive control
   red => STOP. Future-predicted pairs remain report-only; a clamped `t_close` that hides them is
   a gate defect => STOP.
10. C16 precision=false, end shot-y 0.30 substituted by cumulative R1, a G8.5 relative
    `max_abs_y<=max_abs_y_no_sep+0.165` STOP or a no-S1 shadow used (r2 forbids both), the
    absolute 0.60 actual/carrier-only-reference path checks omitted,
    `carrier_y_aggregate_m>0.10+eps`, total `sep_push_y>0.80`,
    carrier-layer joint fail, or G3 thresholds changed from 0.90/1.052 => STOP.
11. Pilot A16 fails any §7.2 threshold, a fourth pilot seed is run, fewer than seven arms or fewer
    than six forced levels are collected, or runtime >6 h terminal/over a stage timebox; S6 work
    started, S7a-only descope, sync/archive claim, S6 save-caught field touched, or a stage seed
    run before its required prior stages => STOP/new version or coordinator.
12. A second mechanism iteration under the v16.1 banner, a post-pilot M1 parameter change,
    S7b-protocol-only fallback without the signed §14.4 owner artifact or described as a
    mechanism pass, per-seed G3 used as a gate, predicted-only pair used as a STOP, actual `<2.2`
    hidden as predicted, `H_i`/`C_TURN`/`C_DISC`/`C_TRACK` silently changed, the G8.4
    carrier+total layers substituted by absolute 0.60, or M1-damp/M1-cap/M1-C substituted for
    A16 => STOP.
13. `OWNER_SCOPE_FALLBACK_V16_SHA256` missing/unsigned/default => S7b remains STOPPED; the
    v16.1 design freeze, probe freeze, and pilot do not start.
14. A G8.5 relative `max_abs_y_no_sep+0.165` STOP or a no-S1 shadow used (r2 forbids both), a
    G8.5 reference-validity gate `max_abs_y_no_sep<=0.30` used as a STOP, a layer residual
    1e-6 materiality gate used, a `carrier_y_layer_m` closure that uses the unsigned
    `carrier_y_aggregate_m` instead of signed `carrier_y_net_m`, a gate that uses the closure
    term, or a `C_TURN=0` claim while any turn occurs at `speed>V_EPS` => STOP.

## 11. Frozen from v15.1, invalidated, new

### 11.1 Frozen from v15.1 (carried, with v16.1 corrections)

`a777521` default behavior/rollback; `5ee42ee` S7b-0a shared segment Off default; 22 identity
tests; `ShotSetupMode Off|Probe`; `carrier_precision`/swept-light defaults; `--lib` probe;
`rng_state_of` zero-RNG; raw/CSV per seed; tree-hash/detached-manifest policy; G1 vector
`D_brake`, no `K_REV`, `D_turn=0.392699`, heading replay, last `u_post>=0`; G2
`sep_dx_internal`/`|·|<=0.80`/endpoint consistency; G3 thresholds (0.90/1.052) with band
4.203125; G4 `backward_push_sum`/reference-entry deficit + distance; G5 P5a/P5b; G6/G7; local
invariants; G9 report-only; constants/`ENTRY_EPS`/`CAP_EPS`; candidate authority in the motion
layer; no override; fixed A→C order; B non-selectable; terminal 200 seeds/11 metrics/fresh
baseline/3·SE/sensitivity/no 0.02/no 600/401–600 report-only/path identity; no sync/archive, S6
claim, new L1/ratchet/benchmark/golden v16.1/`MODEL_VERSION`, or `interpretation.js` change. v16.1
corrections: M1 Phase C no-turn/all-turns-at-V_EPS; C_TRACK; G8.5 absolute 0.60 path-quality
bounds on the actual and the carrier-only reference, with 0.165 and
`max_abs_y - max_abs_y_no_sep` report-only; G8.4 carrier+teammate hard layers
(carrier aggregate/total/joint) + signed `carrier_y_net_m` layer/unsigned aggregate; G3 pooled
with exact entry/exhaustion predicate and 6880 excluded; S1 raw
`t*`/actual/predicted/unresolved; fixed 6841–6843 seven-arm collection-first harness with the six
forced levels once per pilot; owner scope/fallback artifact; per-stage results-tree hashes.
v12/v15.1 bytes remain unchanged.

### 11.2 Invalidated for v16.1

§0.3, plus v15.1 speed-gated A2 as the primary mechanism; v15.1 K_i
`v0y²/(2*A_BRAKE)`+`max(0.10,…)`+H_i; v15.1 absolute `max_abs_y=0.60` as the quality gate; v15.1
per-seed pilot G3 STOP; v15.1 predicted-only pair STOP; v15.1 16-row/13-unique STOP counting;
v15.1 single mixed `sep_push_y`; v15.1 pilot assert-in-loop/partial arms; v15.1 runner
no-analysis-on-cargo-failure; v15.1 probe artifacts as the v16.1 gate implementation; v15.1
pilot/A″ ids/seeds 6881–6883; v12 windows 7201–7220 and probe-line errata as v16.1 evidence; the
v16 clamped `t_close`, predicted-fields-as-actual, `layer_residual`/1e-6 materiality, Phase C
turn/`C_TURN=0`, 0.30 reference validity, M1-cap analysis-only, anti-damping M1-damp, six-arm
count, the missing owner artifact, **and the v16.1-r1 no-S1 other-player shadow / relative G8.5
STOP** (withdrawn in r2; §0.3 item 11). The v15.1 pilot STOP remains authoritative provenance; it
is not erased.

### 11.3 New in v16.1 (to be frozen)

M1 two-phase align with Phase C `turn_allowed=false` and all turns at `speed<=V_EPS`; A16/C16/B16;
M1-K/M1-s0/M1-cap/M1-gate/M1-damp/M1-C/M1-sweep; seven collected arms, six forced levels once per
pilot; K_i `|offset|+|v0y|*v/(2*A_BRAKE)+C_TRACK+C_DISC+C_TURN` with
`C_TRACK=v_cap*DECISION_DT*sin(ALIGN_THRESH)`; G8.5 absolute 0.60 path-quality STOPs on the
actual and carrier-only reference with the 0.165 relative reading report-only (no no-S1 shadow);
G8.4 carrier+teammate hard layers/signed `carrier_y_net_m` layer/unsigned aggregate; G3
candidate-level pooled/exact entry-exhaustion/6880 excluded/1e-12/1e-6; S1
actual/predicted/raw `t*`/horizon/unresolved/unique counting; fixed 6841–6843 seven-arm
collection-first harness/test-the-test/runner status precedence; fresh full-repo scan/sign-off
with `HISTORICAL_CONSUMED` **including the v12 probe/results tree and the v15.1 probe-freeze/
sign-off docs**; `V16_*` and `ERRATA/RESPONSE_MATRIX` ids and per-stage hashes; staged
design/probe/pilot/calibration/sign-off/baseline/thresholds/selection/terminal/S7b-engine/
protocol-only; one-iteration cap and owner-signed fallback; S6 bottleneck scope; OC table and
owner-delegated sensitivity acceptance; owner scope/fallback artifact.

## 12. Known STOP risks (top risks; no waiver)

1. **M1 may be too slow.** Stop-turn-go from 5 m/s costs ≈1.567 s ≈3.13 decisions for π
   [P3 arithmetic]; per-seed or 40-seed floors may fail. That is a mechanism/floor STOP, not a
   threshold waiver. Pilot reports `time_to_align_s`, `align_only_decisions`, `drive_ticks_used`,
   `drive_decisions`, `entries_per_drive`, and `align_cost_projection_s`.
2. **M1 may not remove all 13 G8.3 failures in the engine.** The “removes all 13” result is an
   external replica [P2]; any `|kin|>K_i` in the engine is STOP.
3. **K_i may be challenged as too loose.** C_TRACK is additive and conservative; the
   near-target/high-speed fixtures and the 0.25/0.30 no-sep readings plus the 0.60 path bounds
   delimit the pass region. If an opinion rejects the C_TRACK derivation, STOP/re-derive; a silent
   A_LAT/A_MAX/`v0y²`/C_TRACK swap is red.
4. **G8.5 absolute path bounds may STOP a legal M1 path.** The pilot actual
   0.679343/0.752993/0.688427 and the 0.733 carrier-only reference exceed 0.60; if reproduced,
   the run STOPs for attribution. This is an instrumentation/path-quality STOP, not a
   mechanism-quality claim. The 0.165 relative reading is report-only and can neither excuse nor
   STOP. Separation quality is G8.4: a legal other-player contact that breaks the carrier
   `0.10`/total `0.80`/joint is a true G8.4 failure. The forced other-player fixture demonstrates
   the withdrawn relative false-STOP; the forced multi-decision push tests the per-decision
   layers and the path bound. If the pilot actual still exceeds 0.60, STOP/redesign.
5. **S1 predicted-pair semantics may hide a real collision.** Actual `<2.2` remains a STOP;
   predicted `<2.2` inside the horizon unresolved is a STOP; only future-predicted rows are
   report-only. Any hidden actual violation is STOP.
6. **G3 pooling may mask a bad seed.** Per-seed is report-only by design; a pathological seed may
   still pass the pooled gate. The per-seed raw/report and the ≥3·SE-wide per-seed median review
   condition (0.80) are the mitigation; a per-seed 0.90 gate is a new version.
7. **Collection-first harness may still abort.** A panic outside the per-arm catch, a missing raw
   line/forced level, a runner that skips analysis on cargo failure, or a runner that reports
   `ok`/evaluates gates after a nonzero cargo exit is STOP/new version.
8. **Freshness may find 6841–6843 used.** The draft spot-check is not authority; any real use =>
   STOP/new windows; no 401–600 fallback.
9. **Runtime, one-iteration cap, fallback, S6.** Seven arms + stages may exceed the timebox;
   terminal >6 h projected => STOP. If v16.1 fails, the fallback is protocol-only under the
   signed owner artifact; there is no second mechanism iteration. S6 remains the bottleneck;
   v16.1 does not unblock save-caught/S8/S9/6.29.
10. **Power/probe/layers.** Terminal 200 seeds at 3·SE has ≈50 % power at the threshold; pass is
    failure to reject, not powered non-inferiority; no 600 fallback; family-wise 0.024 is the v12
    §11.2 bootstrap value, and the independent-normal 0.01475 is diagnostic. Reusing/patched v15.1
    probe code or a stale manifest is STOP. Layer attribution is non-additive; the other-player
    term is a report-only closure, not a materiality gate, and the closure uses signed
    `carrier_y_net_m`, not the unsigned aggregate; no gate uses the closure.
11. **Hysteresis/chatter.** `ALIGN_HYST=0` is derived from the C_TRACK envelope, not a claim that
    chatter cannot occur; `align_transitions<=4` is an integrity STOP, and a chatter-driven floor
    failure is a mechanism STOP. A 0.02/0.05/0.10 hysteresis would require
    `sin(ALIGN_THRESH+HYST)` in C_TRACK and is not authorized.
12. **Owner/scope.** An unsigned/default owner artifact leaves S7b STOPPED. Proceeding on S7b
    while S6 is STOPPED without the signed artifact is a stop-line; it is not implied by tasks
    6.31 v4.

## 13. Number provenance

| number / fact | label | source / derivation |
|---|---|---|
| `684bc76`/tree `2b8623ec…`; v16.1 base; errata `b02db4b8…`; v16 draft `a35730e6…` | [P1] | `git rev-parse`/sha256 at `684bc76` |
| `cd374fa` tree `bddf237…`; engine diffs; v15.1/v12 doc and probe hashes; pilot tree `362a421f…`; v12 `RESULTS_TREE_SHA256=da2fc37b…ca491` (249 files), `MANIFEST_SHA256=c096356c…126b`, `RESULTS_RECORD_SHA256=1e50d470…09c89`, `PROBE_TREE_SHA256=bc2f1ead…2d20` (162 files) | [P1] | `git rev-parse`/`git diff`; sha256; §0.1/§6.2 |
| v12 tree 7201–7220 evidence: 82 files with explicit `"seed": 720x`, 248 files with 7201–7220 tokens under `results/`, plus `run/seed_lists.json`/`MANIFEST.md`; consumed, not fresh | [P1 recomputable] | `grep -r` over the v12 prefix at `684bc76`; §6.2 |
| `ERRATA_V16_SHA256=b31d8dd1…31c9`; `RESPONSE_MATRIX_V16_SHA256=ed754952…9fc8`; `ERRATA_R2_V16_SHA256` freeze-packet record; r1 prereg `5ffb9858…d8d0` (canonical; pre-normalization values in errata r2 §7) | [P1] | sha256; §0.1–0.2/§9 |
| v15.1 pilot 6881–6883 readings (G8.1/G8.2/G8.3/G8.4/G8.5/G8.6/G3/S1/floors/integrity/runtime) | [P1] | `PILOT_DECISION.md`, `analysis.json`, raw at `cd374fa`; errata F1–F6 |
| 13 G8.3 failures all decision 1; 7/13 speed<=0.5; 3/7/3 joint; worst excess 0.158017; max kin 0.451721 | [P1 recomputable] | raw `v0x`/`v0y`/`kin_dy`/`K_i` |
| 6882 drive 2 dec 1 v0y=1.926785, v=2.0977, traverse 0.315770 >0.30; 0-based `drive_docs[2]`, `t_start=820` | [P1 recomputable] | raw decision record; §2.1 index convention |
| 6882 drive 7 dec 1 (0-based `drive_docs[7]`, `t_start=1693.5`) sep -0.216416 / agg 0.013113 / net 0.001992 / teammate sum -0.014609 / other -0.203799 (signed closure via `carrier_y_net_m`; aggregate 0.013113 is unsigned) | [P1 recomputable] | raw decision + pair records; errata F6 |
| S1 16 rows = 14 decision rows = 13 unique; 14 rows/12 unique predicted `post<2.2`; 2 clip-only; 602 pairs; 61 clipped all paired; actual endpoint 0.400, swept 2.339958, proj 0 | [P1] | errata F1; raw pair records |
| `t_eff` 2.496–55.856 s | [P1 recomputable] | `required_correction_m/v_req_mps` in raw pair records; mechanism opinion |
| G3 6881 n=41 p10=0.999903; 6882 n=33 p10=0.161443; 6883 n=38 p10=0.999822; pooled n=112 p10=0.999587; with last-movement exclusion n=107 p10=0.999551 | [P1] | `analysis.json`, raw decisions; errata F2 |
| no-sep reference maxima 0.733/0.108/0.541; actual 0.679343/0.752993/0.688427 | [P1 errata F5] | independent counterfactual recomputation in the errata, not a frozen pilot artifact |
| opinions (a) 13/13; (b) K_i geometry; (c) 0.733/0.108/0.541; (d) predicted semantics; (e) n=33 artifact; (g) 0.216 vs 0.013; (h) Phase C counterexamples; (i) 0.30 false-invalid | [P2] 本仓内不可自证 | three external zero-context opinions, coordinator synthesis |
| `D_turn=0.392699`; `G3_BAND=4.203125`; `EPS_SEP_Y=0.80=2*8*0.01*5`; `2.2²/(2*6.4)=0.378125`; `2.2²/(2*6.5)=0.372307692308`; `C_DISC=6.5*0.01=0.065`; `Y_SEP_ALLOW=0.165` (report-only relative diagnostic); `C_TRACK=5.0*0.5*sin(0.15)=0.373595331184`; K fixtures 0.916720331184/0.910903023492/0.594845344204/0.471603143684/0.482540643684/0.851720331184/0.481660631274/0.993320840468/1.180782831184/0.477665642903/0.065, plus the turn-zero K 0.594845331184 (`v0x=√3, v0y=1, v=2, theta=π`, not 0.594845344204 which belongs to the `v0x=1.732051, v=2.000000167` row); displayed K omits `+KIN_EPS`, margins >0.01 | [P3] | arithmetic from [P1] constants; §3/§4 |
| `0.60` | frozen v15.1 **[P3] setting** (no written derivation); errata F5 | v15.1 §13 labels it [P3]; instrumentation/path-quality STOP on the actual and carrier-only reference only, not a physical threshold and not a mechanism-quality gate |
| near-target fixture `v0x=4.989312361572114`, `v0y=-0.326744791333684`, `v=5`, `offset=0.1`, `rem=0.5`, `theta_err=-0.132`, K=0.481660631274; high-speed far `v0x=9.487969628403047`, `v0y=0.477945949351341`, `v=9.5`, `offset=0.2`, `rem=2.0`, `theta_err=-0.15`, K=0.993320840468 | [P3] arithmetic | velocity along heading with `h=atan2(-offset,rem)-theta_err`; §4.2 fixture-state table |
| carrier-only reference `ref_beat_y`/`max_abs_y_no_sep`/`max_abs_y_minus_no_sep` (report-only), `T_forced`, forced other-player fixture readings, G8.4 layer readings | [P4] | filled only by v16.1 probe/pilot measurement; no no-S1 shadow |
| `ALIGN_HYST=0`; `ALIGN_THRESH=0.15`; `OMEGA_ALIGN=4.0`; `V_ALIGN_TURN_MAX=V_EPS`; `DRIVE_CARRIER_Y_CAP=0.30`; `MATERIAL_PAIR_RESIDUAL=1e-6` (report-only); `PROJECTION_EPS=1e-12` | [P3] | proposed settings/derivations; §3/§4 |
| windows 6841–6843/6801–6840/6880/6901–6940/6941–6980/7001–7200; 7201–7500 reserved; 401–600 L1 | [P3] | v15.1 §6.1 plus new pilot; freshness scan authority |
| timebox `423c+T_forced+T_base`; 2.85 s/c; 986.08 s base; 200 seeds; 3·SE; MDE80 3.84·SE; ≈50 % power; threshold min 0.020; OC probabilities 0.998650/0.977250/0.841345/0.500000/0.200454; family-wise 0.024 = v12 §11.2 bootstrap; independent-normal 0.01475 = diagnostic | [P1] / [P3] | v15.1 §8, v12 §11.2; `logs/baseline_l1_401_600.log`; normal approximation from the 3·SE rule; §8 |
| v16.1 raw/gate/hash/pilot/calibration/selection/terminal values | [P4] | filled only after freeze/measurement |

## 14. DoD, freeze durability, opinions, scope, owner artifact

### 14.1 Design-freeze DoD (design artifacts only)

1. Three new zero-context freeze-readiness opinions confirm or reject the **already-resolved**
   V16.1-D1…V16.1-D5 choices below; a REJECT is a STOP/re-derive (new version), not an open
   alternative left in this draft. M1 phase law, K_i/C_TRACK, G8.5 absolute path checks, G8.4
   layers, G3 pooling/predicates, S1 pair semantics, seven-arm collection-first harness, owner
   artifact, and power acceptance are fixed by §14.3. The v16 and r1 opinions are historical, not
   a substitute.
2. v16.1 prereg/changelog/errata/r2-errata/response-matrix committed and hashed:
   `PREREG_V16_1_SHA256`, `CHANGELOG_V16_1_SHA256`, `ERRATA_V16_SHA256`,
   `ERRATA_R2_V16_SHA256` (freeze-packet record), `RESPONSE_MATRIX_V16_SHA256`. **Do not modify
   v15.1 or v12 bytes:** the v16.1 pointer goes into `tasks.md` 6.39/6.40 and the new v16.1
   freeze record; v15.1 `a6f93662…`/`29e265e3…`/`f8a3545d…`/`e2874dd8…` and v12 `84c00380…` are
   preserved. The forward-pointer allowance is not present.
3. Tasks: 6.38 stays history; add 6.39 (design → probe → pilot 6841–6843 seven arms per seed +
   six forced levels once → calibration 6801–6840+6880 → separation sign-off → baseline
   7001–7200 → thresholds →
   selection 6901–6940 → terminal 7001–7200 → S7b-engine; one-iteration cap; owner-signed
   protocol-only fallback), unchecked; add 6.40 (v16.1 STOP/fallback record), unchecked.
4. Owner artifact `notes/s7b-v16-owner-scope-fallback.md` + `OWNER_SCOPE_FALLBACK_V16_SHA256`
   signed; unsigned/default => S7b STOPPED (§14.4).
5. Freshness scan + whitelist + `HISTORICAL_CONSUMED` class + negative controls + independent
   scan hashed/signed; 6841–6843 and 6880 confirmed fresh; 6801–7200 and 7201–7500 scanned. The
   `HISTORICAL_CONSUMED` class includes the v12 probe/results tree
   (`RESULTS_TREE_SHA256=da2fc37b…ca491`) and the v15.1 probe-freeze/sign-off docs; 7201–7220
   there is consumed. Design-side matrices, scope sign-off, iteration/fallback sign-off,
   power/sensitivity acceptance, and v15.1/v12 STOP provenance committed. No v16.1 seed has run;
   design freeze excludes probe freeze/calibration/sign-off/baseline/thresholds. **The owner
   artifact signature, tasks 6.39/6.40 entries, and both freshness scans are design-freeze actions
   (freeze-prep), not open design choices; they do not re-open V16.1-D1…D5.**

### 14.2 Probe-freeze DoD and stage gates

Fresh v16.1 probe from the production behavior base `a777521`/`5ee42ee` (not a patch of v15.1);
clean `PROBE_COMMIT`; `PROBE_TREE_V16_SHA256`; `MANIFEST_V16_SHA256`; `FREEZE_JSON_V16_SHA256`;
analyzer/gates/self-test/manifest/seed lists/candidate hashes: `ANALYZER_V16_SHA256`,
`GATES_V16_SHA256`, `GATE_SELFTEST_V16_SHA256`, `SEEDS_V16_SHA256`, `CANDIDATES_V16_SHA256`,
`RUNTIME_BUDGET_V16_SHA256`, `DEFAULT_BUILD_STREAM_V16_SHA256`, `PATH_IDENTITY_V16_SHA256`,
`SCHEMA_V16_SHA256`, `RUN_STAGE_V16_SHA256`. S7b-0a identity/default stream re-verified on
`a777521`/`5ee42ee`; zero-RNG; pass-caught source guard without hardcoded lines; `PATH_IDENTITY`
test/hash; seven-arm collection-first test-the-test with `forced_levels_collected==6`; the
carrier-only per-beat reference test (M1 align/y_entry flags, `ref_beat_y`) and the forced
other-player contact fixture (actual S1, all 22 players, recorded layers, no shadow); runner
status-precedence test (`cargo_failed` forbids gate evaluation); projection 1e-12-vs-counter
test. No pilot seed before this freeze. The freeze packet also records
`ERRATA_R2_V16_SHA256` and `RESPONSE_MATRIX_V16_SHA256`. Design freeze
(`V16_FREEZE_COMMIT`) → probe freeze (clean `PROBE_COMMIT`) → pilot
(`PILOT_DECISION_V16_SHA256`) → calibration (`CALIBRATION_REPORT_V16_SHA256`) → separation
sign-off → terminal baseline (`BASELINE_V16_SHA256`) → threshold sign-off
(`SE_THRESHOLD_TABLE_V16_SHA256`) → selection → terminal. **Pilot 6841–6843 only after both
freezes; selection/terminal candidates only after pilot, calibration, separation sign-off,
baseline and threshold sign-off.** Any other post-seed change is a new version/ids/full rerun.
This file is a draft; it is not frozen.

### 14.3 Owner scope sign-off and resolved decisions

**Owner scope summary (full artifact text §14.4):** no S7a-only descope; S6 save-caught excluded
(`save_x/save_y/save_t/P_end/epoch/first-anchor`); S7b-engine only, no viewer; S8a blocked by S6;
S8b/S9b by S6+6.29; 6.29 blocked by S6 **and S7** (errata §2.4); no sync/archive; no S6 claim; one
mechanism iteration; S7b-protocol-only fallback with the signed owner artifact; S6 remains the
bottleneck; proceeding on S7b while S6 STOPPED is authorized only by the signed artifact (tasks
6.31 v4). The v16.1 design-freeze packet is based on `684bc76`; the v16.1 probe is fresh from
`a777521`/`5ee42ee`.

**Resolved decisions (no open pre-freeze decision remains).**

- **V16.1-D1 (M1).** **RESOLVED:** speed-independent `v_des=0` for
  `|theta_err|>ALIGN_THRESH`; Phase A brakes straight (`turn_allowed=false`); Phase B turns in
  place at `speed<=V_EPS`, `OMEGA_ALIGN=4.0`; **Phase C `turn_allowed=false`** (no turn while
  translating); `ALIGN_HYST=0` derived; accelerate only aligned; no write; chatter guard;
  `turn_phase_speed_max<=V_EPS`; M1-C records `C_TURN_recorded`. Turning at `V_REVERSE` with a
  nonzero `C_TURN` is rejected because it would weaken K_i by roughly
  `V_REVERSE*DECISION_DT` plus turn-induced displacement (≈0.25–0.37 m) [P2]; no such variant is
  run.
- **V16.1-D2 (K_i).** **RESOLVED:**
  `K_i=|offset|+|v0y|*v/(2*A_BRAKE)+C_TRACK+C_DISC+C_TURN`, `v=hypot(v0x,v0y)`,
  `C_TRACK=v_cap*DECISION_DT*sin(ALIGN_THRESH)`, `v_cap=min(V_MAX,speed_cap,
  sqrt(2*A_BRAKE*max(rem,0)))`, `C_DISC=0.065`, `C_TURN=0` pinned by
  `turn_phase_speed_max<=V_EPS`; no H_i/0.10 floor/A_MAX denominator. Fixtures in §4.2 include the
  Phase C counterexamples.
- **V16.1-D3 (G8.5).** **RESOLVED (r2):** no relative gate and no no-S1 reference. Hard
  instrumentation/path-quality STOPs `max_abs_y<=0.60` and `max_abs_y_no_sep<=0.60` on the actual
  and the carrier-only reference; `max_abs_y_no_sep<=0.30` diagnostic only;
  `max_abs_y - max_abs_y_no_sep` and 0.165 report-only. Carrier-only per-beat `ref_beat_y`
  (G8.2/G4/G8.5-no_sep/diagnostic) with M1 flags. Separation quality is G8.4: carrier aggregate
  `<=0.10`, total `|sep_push_y|<=0.80`, carrier-layer joint, all hard; layers signed/report-only.
  The 0.30 reference validity is rejected as below legal M1 kinematics. Forced multi-decision
  push checks per-decision layers and the path bound; the forced other-player contact fixture
  keeps 22 players + actual S1, records other-player push >=0.20, asserts the G8.4 layers and the
  0.60 path checks, and reports the old relative >0.165 with no STOP. The r1 no-S1 shadow is
  withdrawn because it cannot isolate the carrier layer within 0.165 (§4.1).
- **V16.1-D4 (S1/pair/layers/M1-cap).** **RESOLVED:** actual `<2.2` OR predicted `<2.2` at
  `0<=t_raw<=H_pair` unresolved; future-predicted report-only; unique counts;
  `PROJECTION_EPS=1e-12` analyzer filter (counter unchanged); `MATERIAL_PAIR_RESIDUAL=1e-6`
  report-only, not an unresolved conjunct; signed report-only layers with
  `carrier_y_layer_m=carrier_y_net_m` and unsigned `carrier_y_aggregate_m` for hard/joint, the
  other-player closure, no layer materiality, and no gate on the closure; joint uses carrier
  `carrier_y_aggregate_m`; total `|sep_push_y|<=0.80` hard; M1-cap is the seventh collected arm with
  `DRIVE_CARRIER_Y_CAP=0.30`, report-only.
- **V16.1-D5 (G3/process/pilot/power).** **RESOLVED:** pooled G3 per stage, 6880 excluded,
  exact entry/exhaustion predicate, per-seed report-only + 0.80 wide review, median band and
  n>=10 as gates, fixed seeds 6841–6843 (n<10 after 6843 inconclusive STOP); seven-arm
  collection-first pilot with six-level forced completeness, test-the-test at gate evaluation,
  runner statuses; one-iteration cap;
  owner-signed protocol-only fallback; 200 seeds/3·SE with OC table and owner-delegated
  sensitivity acceptance; never non-inferiority.

### 14.4 Proposed owner scope/fallback artifact text

The coordinator will place this text at `notes/s7b-v16-owner-scope-fallback.md` and fill
`OWNER_SCOPE_FALLBACK_V16_SHA256` at design freeze. Unsigned/default => S7b remains STOPPED.

```
# S7b v16 owner scope + fallback + sensitivity sign-off (owner/coordinator-delegated)

Status: SIGNED / UNSIGNED (default = UNSIGNED). Base: 684bc76. Design:
openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r2.md.
Signature: ____________________  Date: __________  SHA256: ____________________

1. Scope. The owner authorizes the bounded v16.1 one-iteration M1 mechanism revision on the S7b
   line: M1 two-phase align (all turns at speed<=V_EPS), K_i/C_TRACK re-derivation, G8.5 absolute
   0.60 path-quality STOPs on the actual and the carrier-only reference with the 0.165 relative
   reading report-only, G8.4 carrier+teammate hard layers (carrier aggregate/total/joint) and
   signed `carrier_y_net_m` layer/unsigned aggregate, G3 pooled with exact entry/exhaustion, S1
   actual/predicted/raw t*/horizon, fixed 6841–6843 seven-arm collection-first pilot + six-level
   forced control **once per pilot**, new windows/ids, and the staged order. No S7a-only
   descope. No viewer work. No sync/archive. No S6 claim.
2. S6 boundary. S6 remains STOPPED; S6 save-caught fields (save_x/save_y/save_t/P_end/epoch/
   first-anchor) are out of scope. S8a is blocked by S6; S8b/S9b by S6+6.29; 6.29 is blocked by
   S6 and S7 (errata §2.4). Proceeding on S7b while S6 is STOPPED is authorized by this signed
   artifact, consistent with the tasks 6.31 v4 sub-bullet (S6 保持 STOPPED；先推进 S7 非 save
   依赖部分); it does not lift the S6 freeze or unblock S8/S9/6.29. No parking S7b for S6.
3. One iteration. Exactly one M1 mechanism iteration; no v16.2; no post-seed tuning; M1-damp,
   M1-C, M1-cap, M1-sweep are non-selectable; A16→C16 fixed order; B16 non-selectable.
4. Fallback. If A16/v16.1 fails any hard gate, the run STOPs. The owner pre-agrees (this artifact
   is design-freeze-signed) the S7b-protocol-only fallback: deliver the S7b protocol /
   continuous-time ShotSetup /
   shot_expiry_flush / expiry tail / P29/p16 behavior re-anchor; keep ShotSetupMode::Off as the
   production default; use the two-commit rollback unit a777521/5ee42ee; document the mechanism
   STOP as future work. Protocol-only acceptance: S7b-0a identity/default-stream and protocol
   tests green; no mechanism-pass, selection, terminal, non-inferiority, or S6/S8/S9/6.29 claim;
   the STOP and its attribution are recorded in tasks 6.40 and the stage decision record. The
   fallback is not a mechanism pass. If this artifact is unsigned/default, the fallback is not
   authorized and S7b remains STOPPED.
5. Power/sensitivity. The owner accepts the 200-seed terminal at a 3·SE threshold
   (threshold_i=max(0.020, ceil_to_0.001(3*SE_i))), with ≈50 % power at the signed threshold,
   80 % power only at ≈3.84·SE (roughly 325 seeds would be needed for 80 % at the threshold on
   high-variance metrics), and family-wise null false-failure 0.024, which is the v12 §11.2
   bootstrap value (the independent-normal 11-metric approximation ≈0.01475 is diagnostic only).
   Pass = failure to reject,
   never non-inferiority or “no degradation”. No 600-seed fallback, no 0.02 run. The coordinator
   is delegated to sign the fresh 3·SE threshold table and sensitivity loss before selection. If
   the owner requires powered non-inferiority, this terminal is not used; options are a new
   prereg with a larger terminal or the protocol-only fallback.
6. Default. Unsigned, absent, or default => S7b remains STOPPED: no design freeze, no probe
   freeze, no pilot seed, no calibration.
```

**Signed artifact (design-freeze consistency note).** The coordinator-signed artifact at
`notes/s7b-v16-owner-scope-fallback.md` (sha256 `OWNER_SCOPE_FALLBACK_V16_SHA256=245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f`)
supersedes the proposed text above. The differences are: (i) **status** — the signed artifact is
`SIGNED` by the owner-delegated coordinator (session code-40, 2026-12-14), not `SIGNED /
UNSIGNED` with blank placeholders; (ii) **authority** — it adds the delegation paragraph (the
user's 2026-12-14 standing instruction after independent opinions; no claim of personal user
review; revocation returns the artifact to unsigned/default) that the proposed text omits; and
(iii) **power provenance** — it abbreviates the family-wise 0.024 provenance to “v12 §11.2
bootstrap; the 11-metric independent normal approximation is ≈0.0147 and is diagnostic only”
(the proposed text spells `≈0.01475`) and uses the canonical Design path. Beyond those formal
differences, the signed item 1 retains the r1 gate wording (“G8.5 relative gate with 0.60
instrumentation guards … carrier-layer joint/signed report-only layers”); the r2 errata §3
records the r2 gate-reference resolution (relative STOP withdrawn, absolute 0.60 + hard
carrier/total/joint G8.4 layers), which is within the signed one-iteration scope and changes no
physical threshold or candidate mechanism. This is a consistency note, not a design change.

### 14.5 Freeze durability and residual risks

The v16.1 design is durable only with the §14.4 signature and the §6.2 fresh scans at both
freezes. The residual risks in §12 are pre-declared and are not waivers. The v15.1/v12 bytes, the
pilot results tree, and the errata stay frozen; the v16 draft and the r1 no-S1 reference are
superseded but retained as history. No v16.2 is authorized under this banner. No open design
decision remains: the owner artifact signature, tasks 6.39/6.40, and the design/probe freshness
scans are freeze-prep actions declared as gates, not design choices; the carrier-only reference,
G8.4 layer, and `T_forced` readings are [P4] measurements, not open choices.

## 15. Final note

v16.1-r2 is a **draft**: no v16.1 pilot/calibration/selection/terminal seed has run and no pass is
claimed. It is a bounded, one-iteration response to the v15.1 pilot STOP, the three v16
freeze-readiness opinions, and the three r1 confirmation reviews: M1 two-phase align with no turn
while translating and a derived C_TRACK K_i, hard absolute 0.60 path-quality STOPs on the actual
and the carrier-only reference with the 0.165 relative reading report-only (the r1 no-S1 shadow
and relative STOP are withdrawn), carrier+teammate hard G8.4 layers and signed
`carrier_y_net_m` report-only layers, pooled G3 with exact entry/exhaustion and 6880 excluded,
raw-`t*` actual/predicted S1 semantics with unique counting, a fixed 6841–6843 seven-arm
collection-first pilot with the six-level forced control once per pilot and runner status
precedence, a design-freeze-signed owner scope/fallback, the v12 historical freshness whitelist,
pinned errata/matrix hashes, and an OC/sensitivity acceptance that never claims non-inferiority.
It preserves the v15.1/v12 bytes, the no-override/no-mask invariants, the carried physics/gates,
the physical thresholds `0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE`, and the terminal power
contract. If a hard gate or stop-line fires, the run STOPs; the v15.1 STOP and the opinions cannot
be waived into a pass. S6 remains the bottleneck.
