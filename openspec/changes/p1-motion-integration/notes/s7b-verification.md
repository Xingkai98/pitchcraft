# S7b-protocol-only fallback — implementation and verification record (addendum 4 final tree; addendum 5 test-only re-scope)

Date: 2026-12-15. Base: `074760c` + fallback addendum-1 commit `aeb5408` (S7a intact).
Worktree: `/root/code/pitchcraft-s7b-protocol`; branch `s7b-protocol/2026-12-14`; committed locally; pushed to origin at user request for handoff (2026-12-15). Status: **not delivered — addendum 5 post-errata test-only re-scope; fresh
independent review pending**. The addendum-4 final-tree release record on code commit
`fce3de8` remains the production verification record. Its Stage-2 holdout 2001–2600 failure
(`notes/s7b-add4-holdout2001-stop.md`, historical STOP under addendum 4 §5.2) is reclassified
by signed addendum 5 as a historical Stage-2 acceptance/coverage-criterion failure (NOT MET),
not a physical safety failure; no Stage-2/mechanism-pass claim is made. Test-only commit
`fceceee` re-scoped only that historical assertion; the production prefix is byte-identical to
`fce3de8` and the stripped hash is unchanged; the post-errata source/strip/identity guards PASS (§12); the post-errata safety-only holdout rerun was interrupted at seed 2571/600 during the handoff stop (INCOMPLETE; no PASS claimed) and must be completed before delivery (§12). No threshold/seed/window/other-test/waiver change. This record claims no mechanism
pass, selection, terminal, non-inferiority, S6/S8/S9/6.29 progress, golden acceptance,
L1/benchmark change, or `MODEL_VERSION` change.

## 0. Controlling documents and STOP records

- Owner scope fallback artifact `notes/s7b-v16-owner-scope-fallback.md`
  (sha256 `245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f`).
- Owner addendum 1 `notes/s7b-protocol-owner-addendum.md`
  (sha256 `95d90e1d1d0a6e7a9bdf1284189de42ab6fc2a0df511869feb757efa48c09d52`).
- Coordinator addendum 2 `notes/s7b-protocol-owner-addendum-2.md`
  (sha256 `4aa867731755041fb663e391775f27cfa2f5e841ccc2dc499ff0d74724acc9e2`).
- Owner addendum 3 `notes/s7b-protocol-owner-addendum-3.md`
  (sha256 `3809602e87cd6e07b9f32522c29b7e05e17e971e362569f77dd63cc4c56cf889`).
- **Owner addendum 4** `notes/s7b-protocol-owner-addendum-4.md` (commit `ba460a7`, sha256
  `b9d2cbf65166ae51cbca74f6270dc6c5502e56267d5915a1c2f94e64dc05bb56`): Continuous
  ShotSetup entry/drive→window heading anchor, L2 seed 298, Phase-1/preview fixture coverage,
  NB1–NB3 cleanups, and final-tree verification profile.
- **Owner addendum 5** `notes/s7b-protocol-owner-addendum-5.md` (commit `2a45acb`, records
  commit `b1ab15a`, sha256
  `239c6c533897ca3a7b0aaafc8ff63d4a62bb629f237723f42bb2abf68ccfa7b3`): historical S4.1R
  Stage-2 holdout coverage re-scope (test-only), sign-offs, post-errata profile, review
  requirement. It does not edit the original STOP record, frozen prereg bytes, or addenda 1–4.
- STOP results-path errata `notes/s7b-v16.1a-pilot-stopped-errata.md` (sha256
  `b6c491bef4e2739680d0af54cda1dc658237ce0bc3b34b687aba484597398f93`): corrects the frozen
  STOP record's typo `notes/probes/s7b-v16-results/` → `notes/probes/s7b0-v16-results/`; STOP
  bytes (`090b7dac…`) unchanged.
- In-repo addendum-4 holdout STOP record `notes/s7b-add4-holdout2001-stop.md` (sha256
  `45c6364855ade2f2b3999fd7b21ed980ae6d74635d470636b29a026e7284a7f3`; historical Stage-2
  holdout 2001–2600 `predictive_accepted=0` hard-gate STOP, **not rewritten**). Under
  addendum 5 its disposition is superseded by the new errata
  `notes/s7b-add4-holdout2001-stop-errata.md` (sha256 `a78799be458b8e6f9cebe074dc2c518284aa03f6fd1bdaff979ed0a4e3991607`).
- In-repo L2 seed-298 STOP record `notes/s7b-l2-seed298-stop.md` (sha256
  `d6a7410959ed195e4abc2d484e131cb9b8cb6c561d406b4f2f9ecd0fe22ee4d4`; pre-fix failure,
  addendum-4 resolution, post-fix tests; final 300-seed L2 PASS; linked to overall status).
  External root-cause analysis `/tmp/s7b-l2-reds-analysis.md` and external debug logs are
  marked 本仓内不可自证.
- v16.1a pilot STOP docs (`s7b-v16.1a-pilot-stopped.md/-analysis.md/-analysis.json`) are the
  frozen records copied from records commit `92cfd3e`; not edited.

All boundaries remain: engine-only/no viewer; no S6/S8/S9/6.29; no new L1 baseline,
benchmark, or `MODEL_VERSION`; no golden acceptance; no physical threshold/seed/window/
constant change; no v16.1 stage seeds (`6841–6843` etc.) and no reuse of 3201–4000.

## 1. Production changes and test-only cleanups

### 1.1 Addendum 4 §1 Continuous ShotSetup heading anchor (production)

- Helper `anchor_continuous_shot_setup_headings` applies the exact OpenPlay handoff rule
  (for `!sent_off[id]`, `Some(tg)=targets[id]`, `|dx|+|dy| > 1e-12`:
  `heading = atan2(dy, dx)`).
- Called once in the `ShotSetupProtocol::Continuous` production branch inside
  `if shot_entering || drive_to_window`, after active velocity zeroing; not in the shared
  `integrate_shot_setup_segment_impl`, not in LegacyReference/Probe, no exits, no other
  production write. Entry zeroing/counters/`anchor_pending`/`motion_valid`/positions/ball/
  beat `from` unchanged; zero RNG.
- Required fixtures/guards: deterministic entry heading-anchor fixture (carrier/off-ball
  stale headings, sent-off/target-none/zero-displacement controls, zero RNG, single zeroing,
  anchor main emission, no reverse-lock trap), scheduler-driven entry fixture,
  seed-298 prefix/full gk regressions, Continuous-only source guard, legacy/probe identity.
- No constants, thresholds, seeds/windows, targets, precision, separation/solver,
  reverse-lock, `step_motion`, keeper, shot gating, schema, or RNG changes.

### 1.2 Addendum 4 §4 NB1–NB3 test-only cleanups

- **NB1** (`p31_liveness_stages_reachable_and_pulls_back`): dedicated test-only open-play
  opportunity counter increments only on active-opportunity (`action_opportunity.is_some()`)
  carrier-controlled open-play / non-transition ticks in `advance_action_opportunity`, samples
  pre-reset at `open_action_opportunity`, resets on meaningful action/non-open boundaries;
  excludes transition/non-open and `action_opportunity.is_none()` ticks. Bound 30 and
  thresholds 14/8s kept; diagnostic result:
  `[liveness constructed] 8-seed open-play-opportunity max=11 (old global diagnostic max=34;
  non-gate) opp_windows=20524 opp_ticks=52573 hits=[7529, 5454, 71]` (final-tree log
  `/tmp/s7b-logs/final_p31_liveness.log`, 21.18s, 1 passed/0 failed; pre-commit anchor log
  `add4_fast_checks.log`; 本仓内不可自证). `p31_meaningful_action_resets_counter` PASS
  (final lib default logs; `max_open=33 max_seen=50`).
- **NB2**: `motion::default_commit_amax_policy()` is `Enforce` in **all** builds; public
  wrapper does not silently opt out in tests. Explicit opt-out only via
  `test_legacy_reference_opt_out_policy()` / `integrate_substeps_masked_ex_flags_legacy_opt_out`
  at LegacyReference/Probe/test-reference call sites (`s7b0c_probe.rs` 7 direct calls,
  `shot_setup_carrier_only_nominal_end`, `probe_shot_setup_commit_policy` test helper).
  M1 fixture also checks the public wrapper defaults to Enforce bit-identically.
- **NB3**: source guards use documented `\n}\n` helper boundaries instead of fixed-size
  slices; textual limitations documented; M1 forwarding guard checks policy-aware call and
  `commit_policy` forwarding; Probe-only static `Entry` documented as test-only retained and
  rejected for Continuous.

### 1.3 Commit map and rollback unit

- `676a252` — `fix(s7b): anchor Continuous ShotSetup entry/drive-window headings (addendum 4 §1)`
  (production anchor helper + call, heading/seed298 fixtures, Continuous-only source guard;
  `engine/src/lib.rs` only; 283 insertions).
- `a2801d1` — `test(s7b): tighten p31 measure and explicit M1 opt-out guards (addendum 4 NB1-NB3)`
  (`engine/src/lib.rs`, `engine/src/motion.rs`, `engine/src/s7b0c_probe.rs`; no production
  behavior change beyond C1).
- `fce3de8` — `chore(s7b): re-anchor S3C/A/L2/fixtures/JSON after addendum 4 heading fix`
  (`engine/src/lib.rs`, `observation.rs`, `p15_behavior_observation.rs`, `realism.rs`,
  `c1a-slice-streams.json`; no production code change).
- `619a96a` — `docs(s7b): record addendum 4 final-tree verification and holdout 2001-2600 STOP`
  (addendum-4 verification/decision/STOP/L2 records, JSON and tasks; production code unchanged).
- `2a45acb` — `docs(s7b): sign fallback addendum 5 (historical Stage-2 coverage rescope + sign-offs)`
  (addendum-5 file only; records commit `b1ab15a`; sha256 `239c6c…`).
- `fceceee` — `test(s7b): re-scope historical Stage-2 holdout to safety/base-red regression (addendum 5)`
  (`engine/src/lib.rs` only, 32 insertions/13 deletions; diff entirely inside
  `#[cfg(test)] mod tests {`; removes only the hard `s.predictive_accepted > 0` assertion,
  updates the test doc comment, and adds the report-only derived deferred count to the SUMMARY
  coverage; production prefix sha256 `4b5f2747…` is byte-identical to `fce3de8`; stripped hash
  `cec27881…` unchanged).
- Post-errata docs commit (this record + §12, new STOP errata, decision/JSON/tasks updates,
  MF closure): hash reported in the final delivery report.
- Rollback units:
  - Revert `619a96a..post-errata-docs` (addendum-5 sign, test-only re-scope and docs) →
    `619a96a` (addendum-4 STOP record state; production code at `fce3de8`).
  - Revert `676a252..post-errata-docs` (the addendum-4 + addendum-5 increment) → `ba460a7`
    (fallback addendum-4 ruling docs; S7a intact).
  - Revert the entire fallback change unit (all fallback commits after `aeb5408`, including
    earlier protocol/M1–M5/re-anchor commits, addenda 4–5, test-only re-scope and docs) →
    base `aeb5408`/`074760c` with S7a intact.

`notes/s7b-prereg.md`, frozen prereg bytes (`s4.1R-stage2-base-red-holdout-prereg.md`), and
frozen legacy-reference constants are untouched.

## 2. Identity, re-anchored pins, source hash

### 2.1 LegacyReference identity (frozen, untouched)

`s7b_legacy_reference_identity_matches_a777521` PASS (release; 8 S3C + seed42/300 +
seed401/5400; 8 frozen decision-RNG SHAs unchanged). Logs:
`/tmp/s7b-logs/add4_legacy_identity.log` (pre-commit anchor check, 44.69s) and final-tree rerun
`/tmp/s7b-logs/final_s7b_legacy_reference_identity_matches_a777521.log` (PASS 1/0, 85.04s;
also PASS inside `/tmp/s7b-logs/final_lib_remaining2.log` at final code commit `fce3de8`).
The test asserts the independently frozen 8-seed legacy decision-RNG SHAs (`S3C_LEGACY_REF_RNG_SHA256`)
and legacy streams remain exact; no legacy-reference constant changed. Legacy-reference constants
`S3C_LEGACY_REF_STREAM_SHA256/COUNTS`, `S3C_LEGACY_REF_RNG_SHA256`,
`S7B0A_LEGACY_REF_SEED42/401_*` untouched. Post-errata guard rerun on test-only commit
`fceceee` PASS 1/0 in 40.45s (`/tmp/s7b-logs/post_errata_guards.log`; §12).

### 2.2 S3C 8-seed default-stream re-anchor (heading-fixed stream)

| seed | stream sha256 | events | beats | setup_dec | drive | window | entry_dec | exits s/t/f/e | tails | terminal_cut | tail_cut |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | `c0086587e0aa3d4608826a9f808afab6c6ba13e3d8d80d22668e4752c1578ba4` | 33801 | 32738 | 322 | 768 | 129 | 23 | 17/1/0/5 | 5 | 0 | 0 |
| 2 | `c085205de4f26382a1396eace601797f56f74c79b7683a77f0c62d9c5a71488b` | 33778 | 32731 | 219 | 480 | 117 | 20 | 16/0/0/4 | 4 | 0 | 0 |
| 3 | `9ac09094e5ab603fd9a80cd5fb092b31c728d4c3a5a1286be6c83a622bb70151` | 33803 | 32748 | 308 | 720 | 132 | 24 | 20/0/0/4 | 4 | 0 | 0 |
| 4 | `440adc1d387a37f4dead7b49feffee33511dbc909d39193d8f1d5fea548e6754` | 33809 | 32761 | 305 | 684 | 150 | 27 | 22/0/2/3 | 3 | 0 | 0 |
| 5 | `240be651a782359da09fa421fee7c420e83bfede24c53aac2fd16cbb3fe18ef3` | 33748 | 32719 | 318 | 720 | 156 | 26 | 21/0/0/5 | 5 | 0 | 0 |
| 6 | `15ee48a6a5b82c087cfc2f6e1319ef782eabdbe162c43bb272bddafef4d59408` | 33830 | 32750 | 212 | 480 | 102 | 18 | 15/0/0/3 | 3 | 0 | 0 |
| 7 | `040f5bad563b0aef7f8990331795e86c22235e9d08a0059f6e0e034c8e1e6273` | 33803 | 32762 | 266 | 618 | 117 | 21 | 18/0/0/3 | 3 | 0 | 0 |
| 8 | `70826d14f43418b92faec205a7414178fc63d632cb2834229cfb946906e1bd3e` | 33786 | 32745 | 307 | 738 | 120 | 21 | 18/1/0/2 | 2 | 0 | 0 |

All 8 satisfy `entry_decisions == entry_zeroings`, `drive+window == 3*alive -
terminal_cut`, `plan_calls == alive + expiry_tails`, `tail_segments == 3*tails -
tail_terminal_cut`, `non_d_entries=0`, `carrier_in_movers=0`, `setup_segments_invalid=0`.
Source log: `/tmp/s7b-logs/add4_pins.log` (本仓内不可自证); JSON
`notes/c1a-slice-streams.json` `s7b.seeds`.

### 2.3 seed42/300 and seed401/5400 default pins

- seed42/300: unchanged `bde5c2e744494821c2e4106d325ee5dc7aeb2bd4ecb5eff4b7e60c44fc3befba`
  `(1878,1816)`, RNG `3e40c77182c3ae7f712c05d8829c4e2653c47f815851f3cfe13cc5f6f3467980`
  (zero-ShotSetup-segment sample).
- seed401/5400: sha `b4e125816992fa857d1ad854de223e1648f9888b201ee8dc07de85dd3eedc170`
  `(33767,32708)`, RNG `5f9742cd1e7684a00b4b847268d7063069b999598a37f9d175f7dd4b1acbbbea`.

### 2.4 Stripped-source supplementary hash

Production stripped source (lib + NUL + motion) hash changed to
`cec27881a388da69f35ff89a47b667610701708a52a4c6f4b174148fdcd1a3d0` after addendum-4
production heading anchor, NB2 policy plumbing, and NB3 comment cleanup.
`s7b0a_stripped_source_hash_recorded` PASS (log
`/tmp/s7b-logs/final_s7b0a_stripped_source_hash_recorded.log`; PASS 1/0 in 0.03s; final
constant `cec27881a388da69f35ff89a47b667610701708a52a4c6f4b174148fdcd1a3d0`). Note this
constant is supplementary; behavior pins above are authoritative. Post-errata `fceceee` rerun
`s7b0a_stripped_source_hash_recorded` PASS 1/0 in 0.01s with the same constant; production
prefix sha256 `4b5f2747510cd8f6fddeb8495589bc0608057fe24b58757780c25702b5ebe764` is
byte-identical to `fce3de8` (`/tmp/s7b-logs/post_errata_guards.log`; §12).

## 3. Protocol / motion gates and source guards

- `s7b_continuous_entry_heading_anchor_fixture`, `s7b_continuous_entry_anchor_scheduler_fixture`,
  `s7b_continuous_seed298_prefix_regression`, `s7b_continuous_seed298_full_gk_regression`
  PASS (logs `/tmp/s7b-logs/add4_fast_checks.log` / final rerun logs).
- `s7b_m1_commit_infeasible_wall_cleared_false_policy_fixture`,
  `s7b_m1_commit_amax_policy_source_guards`,
  `s7b_m3_m4_protocol_conformance_source_guards`,
  `s4_1g_constructed_open_play_predictive_acceptance` PASS
  (`add4_fast_checks.log`; OpenPlay constructed: triggers=1 accepted=1
  accepted_by_state=[1,0,0,0,0,0] rng_changes=0 strategy=11).
- `substep_budget_never_exceeds_amax` fixture seeds changed to `[1,2,3,8,31]` after heading-fix
  stream re-anchor (same criterion: positive `boundary_infeasible_count`; 14975 substeps,
  max_dv=0.800000/max_dv_clean=0.800000, boundary_infeasible=10). **换样本，不换判据**.
- `all_production_beats_have_dt` / `beat_dt_matches_next_segment` /
  `production_emit_segment_never_none_in_segment_mode` / `s7b_shot_setup_carrier_never_in_movers` /
  `s7b_shot_setup_main_speed_by_phase` / `s7b_shot_setup_d_beats_match_boundary_snapshot` /
  `s7b_ball_input_matches_legacy_reference` / `s7b_commit_paths_are_zero_rng` /
  `s7b_decision_rng_matches_s7a_reference` / `s7b_prefix_and_divergence_attribution` /
  `s7b_shot_expiry_tail_lifecycle` /
  `s7b_shot_setup_entry_exit_anchor_and_motion_valid` / `state_key_mode_change_forces_anchor` /
  `p29_window_not_shot_on_arrival` / `p29_window_arrival_enters_window_without_shooting` /
  `p29_window_tackle_cancels_without_shot` / `p30_window_foul_cancels_without_shot`:
  **all PASS** on the final code commit `fce3de8` (release default split, plus the dedicated
final-tree logs noted here; no failures). Key readings: heading fixtures/seed298 regressions
PASS; M1 fixture/guards and M3/M4 source guards PASS; default stream pin PASS
(`seed42/300 sha bde5c2e7…`, `seed401/5400 sha b4e12581…`, RNG SHAs `3e40c771…`/
`5f9742cd…`); prefix/divergence attribution PASS (no pre-`t_first` drift); expiry tail/
terminal-cut/state-key/entry-exit/ball-input/commit-zero-RNG/decision-RNG/P29/P30 tests PASS;
`substep_budget_never_exceeds_amax` PASS (seeds1/2/3/8/31, max_dv=0.800000, boundary_infeasible
4/6); `s7b_shot_setup_carrier_never_in_movers`, `s7b_shot_setup_main_speed_by_phase`,
`s7b_shot_setup_d_beats_match_boundary_snapshot` PASS; P29 window four tests PASS (including
the 662s `p29_window_tackle_cancels_without_shot`). Final logs:
`/tmp/s7b-logs/final_lib_default.log`, `final_lib_remaining.log`, `final_lib_remaining2.log`,
`final_s7b_m1_commit_amax_policy_source_guards.log`,
`final_s7b_m3_m4_protocol_conformance_source_guards.log`,
`final_debug_changed_paths.log` (debug changed paths), `final_s7b_legacy_reference_identity_matches_a777521.log`,
`final_s7b0a_stripped_source_hash_recorded.log`.

## 4. A official windows, holdouts, and S4.1G

### 4.1 A official five-window hard gates (final tree)

All five 200-seed windows PASS on final code commit `fce3de8` (default split logs; pins/caps
asserted in tests; detailed readings from post-heading-fix first-pass logs
`/tmp/s7b-logs/add4_first_*.log`, 本仓内不可自证):

| window | hard gates | min margin (EXACT / bits) | below5cm | min wall | triggers/accepted/failed | digest (cap) |
|---|---|---|---|---|---|---|
| 401–600 | 0 proj / 0 sep_inf / min>0 | `1.55718217507769818e-1` `3fc3ee9315cb2c30` @599 pair(1,5) | 0/200 | +0.1557 @599 | 3 / 0 / 0 | `1414110ba32006777c7ddeb6c94fee1d45da4a2c1d2bf048d4521bde9fddbdef` (cap 3) |
| 601–800 | 0 / 0 / >0 | `4.80590790362631637e-2` `3fa89b3319792780` @661 pair(11,13) | 1/200 | +0.0481 @661 | 5 / 1 / 1 | `d11c7a4781231c9fdc38ad0440358e7810e134773963148dcf8498a86d112869` (cap 0→1 post-hoc) |
| 801–1000 | 0 / 0 / >0 | `7.72559690083869377e-2` `3fb3c70c144fd2e0` @985 pair(1,5) | 0/200 | +0.0773 @985 | 5 / 1 / 0 | `474cc866a2e3bb011281859950c6c6182823609cc694c0efe97eeafca7a63530` (cap 0→1 post-hoc) |
| 1001–1200 | 0 / 0 / >0 | `1.30234772911946184e-1` `3fc0ab88753ab9d0` @1054 pair(11,14) | 0/200 | +0.1726 @1106 | 1 / 0 / 0 | `ecd0cd68802f123e3bbb6701d5ac2e85f4abc026c8cf757c35745176cdbb009c` (cap re-registered 2→0) |
| 1601–1800 | 0 / 0 / >0 | `9.98096304240121412e-2` `3fb98d1fba7f3a00` @1753 pair(12,16) | 0/200 | +0.0998 @1753 | 3 / 1 / 0 | `756a7faf2a20bd6c8f450d2160bd0890f3646e829480cb359ab60c9a97b17810` (cap 0→1 post-hoc) |

The 1001–1200 cap was explicitly re-registered to 0 from the post-fix reading (not inheriting
the pre-heading `accepted=2`); 601/801/1601 caps 0→1 are explicit post-hoc registrations.

### 4.2 Holdouts

- **1801–2000 PASS**: `tests::s4_1r_actual_10hz_projection_zero_over_official_1801_2000`
  PASS 1/0 (1190.83s; log `/tmp/s7b-logs/final_holdout1801.log`; also ok in
  `final_lib_remaining2.log`): `predictive_triggers=1 predictive_accepted=1 predictive_failed=0
  min_margin_m=0.1395 min_margin_seed=1999`; seed 1996 (state4, first_t=first_accepted_t=3644.0,
  pair(1,5), margin −0.0873m, min +0.2961m, accepted_by_state[4]=1, proj=0/sep_inf=0);
  0/200 safety gates met.
- **2001–2600 historical FAIL, reclassified by addendum 5**: on `fce3de8` the test failed
  (`FAILED 0 passed / 1 failed`, 4386.80s; `/tmp/s7b-logs/final_holdout2001.log`; original
  STOP record `notes/s7b-add4-holdout2001-stop.md`, sha256 `45c63648…`). Summary
  `predictive_triggers=3 predictive_accepted=0 predictive_failed=0 min_margin_m=0.1086
  min_margin_seed=2244 accepted_seeds=[] base_red=[2047,2236]`; global safety and base-red
  greenness passed, and the only failing hard assertion was the historical Stage-2 criterion
  `s.predictive_accepted > 0`; all triggers were state-4 deferred next-window risks
  (2020/2365/2519), and pre-heading accepted seeds 2014/2301/2417 have `triggers=0` on the
  heading-fixed stream. Under addendum 4 §5.2 this was STOP. Addendum 5 §1–§4 reclassifies it
  as a historical Stage-2 acceptance/coverage-criterion failure (NOT MET), not a physical
  safety failure; test-only commit `fceceee` re-scopes this assertion (no production change;
  production prefix identical to `fce3de8`; stripped hash unchanged); the post-errata
  guards PASS and the safety-only holdout rerun (INCOMPLETE, interrupted at seed 2571/600) are in §12. No Stage-2/mechanism-pass claim; no
  confirmation rerun, tuning, or 2001–2600 reuse occurred.

## 5. Full 300-seed L2 and report-only keeper/deep-shot metrics

**PASS** — full 300-seed release `l2_cross_event_invariants` (seeds 1–300, including 299–300)
passed in the final release realism default run (log `/tmp/s7b-logs/final_realism_default.log`;
full realism binary finished 3119.44s). Report line:
`[l2 keeper report] seeds=300 gk_violations=0 bad_seeds=[] max_actual_keeper_dist_m=13.083000000 max_keeper_target_dist_m=12.554322000 shots_ball_line_ge_66_4475m=0`.
Per-seed gk violations: none (`bad_seeds=[]`); no L2 seed exclusion/threshold/clamp change.
`l2_all_beats_have_dt`, `l2_pass_fill_constant_matches_engine_tick`, and
`l2_sent_off_kickoff_seeds` (`[11,28,49,92]`) PASS; `gm_canary_seeds` is the expected golden red
(S8b). The pre-fix seed-298 failure is recorded in `notes/s7b-l2-seed298-stop.md`; post-fix
prefix/full seed-298 regressions PASS (`shots=24 max_keeper_goal_dist_m=8.9251` in full window).

- `l2_cross_event_invariants`: all 300 seeds (including 299–300), hard gates
  `score_mismatch/shot_target/beat_gap/beat_dt/legacy_beats/max_beat_gap/speed/gk_violations/
  t_out_of_range/sent_off/kickoff_self_pass`; per-seed gk violations reported; report-only
  max actual keeper distance from own goal line, max `keeper_line_dist_m(ball_line)` target
  distance, and count of shots with ball line ≥66.4475 m.
- `l2_all_beats_have_dt`, `l2_sent_off_kickoff_seeds` (post-fix seeds `[11,28,49,92]`),
  `gm_canary_seeds` expected red (golden S8b).

## 6. Phase-1 / preview coverage, scan record, and fixture re-anchors

### 6.1 Post-fix sample/criteria results (addendum 4 §3)

- **Phase-1 full-stream gate satisfied (no criterion errata needed)**: one full-stream
  OpenPlay accepted sample **seed 923** (A 801–1000: `first_t=first_accepted_t=2780.5`,
  state 0, pair (19,20), margin −0.135293m, min +0.247150742m, strategy 0,
  `accepted_by_state=[1,0,0,0,0,0]`, `proj=0/sep_inf=0/rng_changes=0`, digest
  `049145b993b1ae202606b7a65e43dd4729d7fd29209c222bc34aa68b42cc231d`) plus two
  full-stream RestartPrep accepted samples:
  - **seed 1569** (1401–1600: `first_t=first_accepted_t=3701.0`, state 4, pair (12,16),
    margin −0.231589m, min +0.123564682m, strategy 2,
    `accepted_by_state=[0,0,0,0,1,0]`, `proj=0/sep_inf=0/rng_changes=0`,
    model_checks=1/mismatches=0, digest
    `225c3cf64c7f1a948306c67d9e3d593031bb73426baa8a88885738c4495a942d`);
  - **seed 1996** (1801–2000: `first_t=first_accepted_t=3644.0`, state 4, pair (1,5),
    margin −0.087310m, min +0.296101728m, strategy 0,
    `accepted_by_state=[0,0,0,0,1,0]`, `proj=0/sep_inf=0/rng_changes=0`,
    model_checks=1/mismatches=0, digest
    `289c1fe6d51dda142a0d0b3ed58c33ef23e5fbe43ae02ee4335837ddfe14ec30`).
  A third RestartPrep accepted sample, seed 661 (A 601–800; `first_t=5069.0`,
  `first_accepted_t=5069.5`, failed=1, min +0.048059079m), was also found and is used as a
  model-fidelity sample; it was not selected for the two-sample phase1 composition because
  its first accepted decision differs from its first trigger. The existing constructed
  RestartPrep compensation is retained; constructed OpenPlay coverage was also added.
- **Preview fixture reselection (addendum 4 §3.4)**: seed 1113 at 1800s post-fix has
  `triggers=0` (log `/tmp/s7b-logs/add4_preview_1113_1800.log`). Same-criterion review of
  the allowed ranges (1800s preview scans 1–400 and 1001–1200; full 5400s scans 401–1800
  and 1801–3200) found no RestartPrep seed whose first risk trigger and acceptance both fall
  within 1800s. Reselected **seed 1569** under the same criterion (1.0s long-window
  RestartPrep preview sees negative-margin risk at a decision boundary and the same decision
  accepts a preregistered adjustment; production `proj=0/sep_inf=0/min>0/rng_changes=0`)
  at full-match fixture horizon 5400s (`first_t=first_accepted_t=3701.0`, state 4, margin
  −0.231589m, min +0.123564682m, strategy 2; the 1800s s41 short-window probe is diagnostic
  only and not the criterion). Horizon change is fixture-only and does not alter any
  preregistered window or relax a criterion. **Wording correction**: the old “hold
  adjustment” wording is removed; these are preregistered target adjustments, not a hold;
  seed 1113's pre-fix accepted strategy was 9 (`target=None`), while seed 1569 uses
  strategy 2. Test names retain the historical `seed684` label with comments updated.

### 6.2 Scan records (post-heading-fix, 5400s unless noted)

- **Official A full 5400s first pass** (5 windows concurrent, 200 seeds each, 02:52:26–04:10:10,
  logs `/tmp/s7b-logs/add4_first_*.log`, 本仓内不可自证): 401–600 (triggers=3,
  accepted=0, failed=0, min +0.155718217507769818m @599, digest
  `1414110ba32006777c7ddeb6c94fee1d45da4a2c1d2bf048d4521bde9fddbdef`); 601–800
  (triggers=5, accepted=1 seed661, failed=1, min +0.0480590790362631637m @661, below5cm 1/200,
  digest `d11c7a4781231c9fdc38ad0440358e7810e134773963148dcf8498a86d112869`);
  801–1000 (triggers=5, accepted=1 seed923, failed=0, min +0.0772559690083869377m @985,
  digest `474cc866a2e3bb011281859950c6c6182823609cc694c0efe97eeafca7a63530`);
  1001–1200 (triggers=1 seed1137 deferred, accepted=0, failed=0,
  min +0.130234772911946184m @1054, digest
  `ecd0cd68802f123e3bbb6701d5ac2e85f4abc026c8cf757c35745176cdbb009c`);
  1601–1800 (triggers=3, accepted=1 seed1798 state2 Loose, failed=0,
  min +0.0998096304240121412m @1753, digest
  `756a7faf2a20bd6c8f450d2160bd0890f3646e829480cb359ab60c9a97b17810`).
- **Consumed-range continuation scans** (5400s):
  - scan2 first pass started 04:13:21 over 1201–1400, 1401–1600, 2001–2200, 2201–2400,
    2401–2600, 2601–2800, 2801–3000, 3001–3200 and was stopped at the 30m21s background
    task limit without per-seed progress; logs `/tmp/s7b-logs/add4_scan2_*.log`. Observed
    lines: seed 2020 (state 4 deferred, model_checks=1) and seed 2620 (OpenPlay accepted=3).
    A separate first pass on 1801–2000 started 04:26:44 and was stopped ~17m later.
  - Continuation scan3 (per-seed progress, 04:45:04–05:15:25, logs
    `/tmp/s7b-logs/add4_scan3_*.log`) completed ranges 1261–1400, 1461–1600, 1861–2000,
    2061–2200, 2261–2400, 2461–2600, 2661–2800, 2861–3000, 3061–3200 (140 seeds each;
    summaries elapsed 1793.64–1820.14s) plus overlap 1850–1870 (21 seeds, 291.41s).
    Combined with the first pass (whose 30m run at measured ~5s CPU/seed covered ≈125 seeds,
    so the start+60 continuation overlaps with no gap), this covers 1201–1800 and 1801–3200.
    Accepted hits: seed 1569 (Range 1461–1600, matched_seeds=1, accepted_by_state[4]=1);
    seed 1996 (Range 1861–2000, matched_seeds=1, accepted_by_state[4]=1); seed 2916
    (Range 2861–3000, deferred state4, accepted_by_state all 0, model_checks=1).
- **1800s preview scans** (started as exploratory reselect scans; logs
  `/tmp/s7b-logs/add4_preview_scan_*.log`): 1–100 (820.51s, hit seed26 trigger state4,
  not accepted), 101–200 (797.92s), 201–300 (760.73s), 301–400 (803.30s), 1001–1050
  (301.87s), 1051–1100 (294.60s), 1101–1150 (314.59s, hit seed1137 trigger state4 at
  t=1141.5, not accepted), 1151–1200 (297.93s). `same_restart_accepted_clean=[]` in all.
- **Ranges not reused**: 3201–4000 Stage-2 confirmation was not reused; no v16.1 stage
  seeds were used; 1–400 was scanned at the 1800s preview horizon (full 5400s scan not needed
  because the required full-stream samples were found in the allowed ranges above).

### 6.3 Fixture/sample re-anchors

- Phase-1 `s4_1g_phase1_seeds_684_1780_2047_2236`: `[1569, 1996, 923]` (2 RestartPrep + 1
  OpenPlay; all full-stream safety/zero-RNG checks preserved).
- `s4_1_restart_prep_predictive_separation_seed684`: seed 1569 (same-decision trigger/accept;
  full-stream safety/zero-RNG; strategy 2); seed 1128 lost trigger.
- `s41_feasibility_preview_sees_seed684_risk_at_decision_boundary`: seed 1569 at 5400s
  fixture horizon (criterion above; see §6.1).
- `s41r_next_decision_model_matches_production_bit_for_bit`: `[661, 985]` (both
  checks>0/mismatches=0; 1058/1128 lost checks).
- `s4_1_green_window_deferred_next_window_seeds`: `[840, 841]` (accepted=0/deferred=1).
- `terminal_drain_emit_segment_is_noop_in_segment_mode`: `[7,11,12,14,36,40]`; valid scan set
  `[7,11,12,14,28,34,36,40,41,50,58,60]` (all calls=1/finalizes=1/dropped=0/drain_beats=0/
  emit_none=0).
- `tackle_infeasible_retry_loop_seed439`: pin `(42,1)→(44,1)` (C=44/F=1).
- `substep_budget_never_exceeds_amax`: seeds `[1,2,3,8,31]` (positive boundary_infeasible;
  max_dv=0.800000).
- Observation/p15 gaps: nine new gap samples prepended (1@1521.15/4770.58,
  3@2131.63/2384.80/5390.66, 4@1352.27/2564.27, 5@765.65/1731.18; old fallback retained);
  forms `[716, 40, 162]` prepended with old fallback; `SCAN_FORMS_ONLY` retained only as
  ignored-scanner test helper. Observation gap test PASS 4.39s, forms test PASS 40.97s
  (logs `/tmp/s7b-logs/add4_obs_gap_final.log`, `add4_obs_forms_final.log`).
- L2 `l2_sent_off_kickoff_seeds` seeds `[11,28,49,92]`; L2 report-only keeper/deep-shot
  metrics added; `l2_cross_event_invariants` full 300-seed result in §5.
- Non-blocking coverage gaps from review round 2 recorded explicitly: no separate fixture
  for direct in-range PassCaught/EnterShotWindow entry-zeroing counter, no dedicated aggregate
  non-final-tail invalid counter, terminal-cut custom fixture covers cut=2 (1 segment) but not
  cut=1 (2 segments), and `s7b_proto_setup_segments_invalid` is overwritten by
  `motion_valid=true` after integration (the protocol debug_assert still guards). These are
  documented residual test-coverage limits, not production behavior changes or gate waivers.

## 7. Legacy / protocol integration suites and frozen-reference exceptions

- p16: **34 passed / 1 failed / 4 ignored** in 484.96s (release, `--test-threads=4`, final
  binary; log `/tmp/s7b-logs/final_p16_default.log`); the only failure is the pre-existing
  base exception `provenance_carries_the_comparability_triple` (`engine/src/s7b0c_probe.rs`
  missing from `tests/p16/report.rs` `ENGINE_SOURCES`, same at base `074760c`).
- p17a: **23 passed / 1 failed / 2 ignored** in 314.34s (release, `--test-threads=2`; log
  `/tmp/s7b-logs/final_p17a_default.log`); the only failure is the pre-existing base exception
  `engine_source_fingerprint_covers_all_simulation_sources` (same `s7b0c_probe.rs` omission
  in `tests/p17a/report.rs` at base `074760c`).
- p15: **PASS 12 passed / 0 failed / 2 ignored** in 1542.91s (release, `--test-threads=4`;
  log `/tmp/s7b-logs/final_p15_default.log`).
- p124: **PASS 36 passed / 0 failed / 2 ignored** in 3640.47s (release,
  `--test-threads=2`; log `/tmp/s7b-logs/final_p124_default.log`).
- p17b: **PASS 30 passed / 0 failed / 7 ignored** in 3019.82s (release,
  `--test-threads=1`; log `/tmp/s7b-logs/final_p17b_default.log`).
- p18: **PASS 6 passed / 0 failed / 2 ignored** in 17.96s (release, `--test-threads=4`;
  log `/tmp/s7b-logs/final_p18_default.log`).
- realism fast/default (`--test-threads=4 --nocapture`): **7 passed / 1 failed / 11 ignored**
  in 3119.44s (log `/tmp/s7b-logs/final_realism_default.log`); the only failure is expected
  golden `gm_canary_seeds` (`seed 1 home_score golden=1 current=0`). Includes L2 above,
  `l2_all_beats_have_dt`, `l2_pass_fill_constant_matches_engine_tick`,
  `l2_sent_off_kickoff_seeds`, golden legacy/v10/v11 preserved checks.
- L1 paired report-only (`tests::s7b_l1_shot_distribution_paired_report --exact --ignored
  --nocapture`): **PASS 1 passed / 0 failed** in 2598.10s (final tree; log
  `/tmp/s7b-logs/final_l1_paired.log`; **report-only**, not a gate, selection, terminal, or
  non-inferiority claim): 401–600 legacy `box=143/1035/948/2126 arc=25/428/913/1366
  far=3/31/194/228 box_shot_share=0.571505376 goals=229 rect_goals=189
  inside_goal_share=0.825327511 header=464`; default `box=141/854/861/1856
  arc=16/394/828/1238 far=6/69/488/563 box_shot_share=0.507519825 goals=215
  rect_goals=184 inside_goal_share=0.855813953 header=376`.

## 8. Default-suite profile, debug subset, and `--ignored` dossier

### 8.1 Complete final-tree release default suite

Prior final-tree release default suite run as a **complete logged split** on production code
commit `fce3de8` (final code binaries; debug profile separate in §8.2). This remains the
production verification record under addendum 5 §6; the only later code change is the
test-only re-scope in `fceceee`, whose minimum post-errata profile is in §12:

- **Lib default tests** (expected 445 non-ignored + 20 ignored = 465):
  - `/tmp/s7b-logs/final_lib_default.log` — 230 passed / 0 failed (segment restarted after
    30+ min to extend the 2 h tool window; no failures).
  - `/tmp/s7b-logs/final_lib_remaining.log` — 98 passed / 0 failed (continuation segment;
    killed to extend timeout; no failures).
  - `/tmp/s7b-logs/final_lib_remaining2.log` — **119 passed / 0 failed / 20 ignored** in
    3115.99s (completed segment).
  - `/tmp/s7b-logs/final_holdout2001.log` — `tests::s4_1r_stage2_base_red_holdout_2001_2600`
    run separately as historical **FAILED 0 passed / 1 failed** in 4386.80s on `fce3de8`
    (see §4/§9; reclassified under addendum 5; post-errata rerun INCOMPLETE in §12).
  - Unique union across segments covers all 445 default lib tests: **444 passed**
    (including the 2 should-panic tests, rerun harmlessly in overlapping resume segments) and
    **1 historical failed** (holdout 2001–2600); 20 ignored. No other lib failure.
- **Integration defaults** (release final binaries):
  - p15: PASS 12 passed / 0 failed / 2 ignored, 1542.91s
  - p16: 34 passed / 1 failed (base exception `provenance_carries_the_comparability_triple`) /
    4 ignored, 484.96s
  - p17a: 23 passed / 1 failed (base exception
    `engine_source_fingerprint_covers_all_simulation_sources`) / 2 ignored, 314.34s
  - p17b: PASS 30 passed / 0 failed / 7 ignored, 3019.82s
  - p18: PASS 6 passed / 0 failed / 2 ignored, 17.96s
  - p124: PASS 36 passed / 0 failed / 2 ignored, 3640.47s
  - realism: 7 passed / 1 failed (expected golden `gm_canary_seeds`) / 11 ignored, 3119.44s
    (includes full 300-seed L2).
- Failure set in this prior `fce3de8` production record: historical hard-gate STOP holdout
  2001–2600 (now reclassified by addendum 5; post-errata targeted rerun INCOMPLETE in §12);
  expected golden `gm_canary_seeds`; base p16/p17a provenance exceptions. No test was
  skipped/waived to hide a failure.

### 8.2 Final-tree debug subset (profile waiver; not the literal debug full gate)

**PASS 20 passed / 0 failed / 0 ignored / 445 filtered out** in 644.66s (release debug
profile, final commit `fce3de8`, direct binary filters from S7a §7; log
`/tmp/s7b-logs/final_debug_subset.log`). Additional final-tree debug changed-path tests
(CHANGED paths: heading anchor fixture/scheduler, seed298 prefix, entry/exit anchor,
expiry tail, terminal cut, drive→window anchor, M1 fixture/policy guard, M3/M4 guard,
stripped-source hash) all PASS (11/11; log
`/tmp/s7b-logs/final_debug_changed_paths.log`). The qualified final-tree
`motion::metric::tests::s3c_stream_fingerprint_guard` PASS 1/0 (45.21s; log
`/tmp/s7b-logs/final_qualified_s3c_guard.log`).

Debug-assert site enumeration on the final tree (`grep -RIn debug_assert engine/src`):
`motion.rs:2124` (`next_boundary` grid check), `lib.rs:5067` and `lib.rs:9375`
(`drive_state_invariant_ok` pre-decision/pre-emit), `lib.rs:5474` (S7b Continuous ShotSetup
`motion_valid`), `lib.rs:6142` (`offset_in_pitch_m` in-pitch), `lib.rs:9094`/`9098`
(non-ShotSetup `swept_light`/`carrier_precision` false), `lib.rs:9583` (Continuous protocol
rejects static `Entry` phase), `lib.rs:12141`/`12307` (forward-pass keeper fallback and
flight-time arithmetic in existing S7a fixtures). There is no `cfg(debug)`/`debug_assertions`
behavior branch in `engine/src` (`grep -RIn "cfg(debug\|debug_assertions" engine/src` empty).

### 8.3 `--ignored` artifact gates: deferral dossier

**Exact progress**: no full `--ignored` suite was run (runtime/scope; artifact gates require
clean committed HEAD plus P124/P16/P17B_SOURCE_COMMIT and write ignored artifacts). Ran the
required report-only `tests::s7b_l1_shot_distribution_paired_report` (result in §7) and the
non-ignored qualified `motion::metric::tests::s3c_stream_fingerprint_guard` (§8.2; also
rerun PASS on `fceceee` in §12). All other ignored tests are deferred below; **addendum 5
§5.3 accepts this enumerated 49-test deferral dossier as a coordinator-signed waiver**. No
PASS is claimed for omitted tests; the residual artifact-gate gap and follow-ups are recorded.
If the final independent reviewer requires the core artifact-gate subset before ACCEPT, run
it on the clean committed HEAD with the source-commit env vars and record it. Default gates
are covered by §8.1 and §7. Exact omitted set (gitignored artifact gates and diagnostic/statistical scans):

- Lib (`engine/src/lib.rs` / `motion.rs` / `s7b0c_probe.rs`) ignored tests omitted (19):
  `motion::metric::tests::s5a_stream_fingerprint_guard`;
  `s7b0c_probe::s7b0c_calibration_6801_6840_6880`,
  `s7b0c_probe::s7b0c_extension_6941_6980`, `s7b0c_probe::s7b0c_pilot_6881_6883`,
  `s7b0c_probe::s7b0c_selection_6901_6940`, `s7b0c_probe::s7b0c_terminal_7001_7200`;
  `tests::bug0001_natural_max_loose_scan`, `tests::bug0001_probe_seed_margin`,
  `tests::p15_observation_overhead_caliber`,
  `tests::p32_interception_self_consistency`,
  `tests::projection_trigger_zero_over_20_seeds_harness`,
  `tests::s41r_model_fidelity_sample_scan`,
  `tests::s4_1g_stage2_general_holdout_2601_3200`,
  `tests::s4_1g_stage2_general_holdout_3201_4000`,
  `tests::scheduler_preserves_event_beat_multiset`,
  `tests::seed1820_61_loose_liveness_guard_absent_and_stream_identical`,
  `tests::seed7_61_loose_liveness_guard_triggers_and_preserves_prefix`,
  `tests::separation_instrumentation_does_not_change_stream`,
  `tests::stream_fingerprint_equals_s3a`.
  Rationale: expensive diagnostic/scanner/stage windows; 3201–4000 explicitly must not be
  reused (addendum 4 §3.2); v16 stage-probe ignored tests are outside fallback scope
  (no v16.1 stage seeds). `s7b_l1_shot_distribution_paired_report` was run (not omitted).
- p16 ignored (4): `goal_kick_amplifier_matches_the_pinned_share` (S8b re-label),
  `p16_baseline`, `p16_canary`,
  `phaseability_verdict_is_partial_and_the_evidence_is_duration_controlled`.
- p17a ignored (2): `p17a_baseline`, `p17a_canary`.
- p17b ignored (7): `instant_contest_covers_only_the_episode_closing_share_of_a2`,
  `instant_contest_uses_the_contest_duration_not_the_possession_duration`,
  `loose_census_reproduces_the_design_caliber_and_differs_from_the_card_caliber`,
  `p17b_baseline`, `p17b_canary`, `s3c_scan_restart_fallback_seeds`,
  `s3c_scan_zero_duration_contest_windows`.
- p18 ignored (2): `p18_baseline`, `p18_canary`.
- p124 ignored (2): `p124_baseline`, `p124_canary`.
- p15 ignored (2): `l3_300_seed_90min_calibration_lands_evidence_on_disk`,
  `s3c_scan_truncation_and_gap_candidates`.
- realism ignored (11): `dump_seed9_l2_gap`, `l1_fouls_and_cards`,
  `l1_home_away_goal_asymmetry`, `l1_pass_completion_rate`, `l1_shot_result_distributions`,
  `l1_tackle_dilution_and_slot_mix`, `l3_home_away_goal_calibration`, `l3_shot_ratios`,
  `p13_side_effect_snapshot`, `p31_frequency_5min_directional`,
  `s3c_scan_sent_off_kickoff_seeds`.
  Rationale: artifact gates/baseline writes (would require clean committed HEAD +
  P*_SOURCE_COMMIT and artifact cleanup), statistical/extended scans outside the default
  gate profile; L1 paired report-only was run separately as required.

No artifact directories were written; default gates and report-only runs are recorded above.

## 9. Known failures and STOP status

- Golden `gm_canary_seeds`: expected red (S8b; seed1 home_score golden=1 current=0; no
  golden acceptance/`MODEL_VERSION` change).
- p16 `provenance_carries_the_comparability_triple` and p17a
  `engine_source_fingerprint_covers_all_simulation_sources`: pre-existing base `074760c`
  source-list omission of `s7b0c_probe.rs`; not introduced by fallback and not relabeled
  passes (recorded base exceptions accepted by addendum 5 §5.4).
- **Historical addendum-4 STOP — Stage-2 holdout 2001–2600**: on `fce3de8`,
  `tests::s4_1r_stage2_base_red_holdout_2001_2600` **FAILED** (4386.80s;
  `/tmp/s7b-logs/final_holdout2001.log`, sha256 `98d02779…`):
  `predictive_triggers=3 predictive_accepted=0 predictive_failed=0 min_margin_m=0.1086
  min_margin_seed=2244 accepted_seeds=[] base_red=[2047,2236]`. Global safety gates
  (0/600 proj/sep_inf, min>-1e-9, physical d≥2.2m) and base-red greenness passed; the only
  failing assertion was the historical Stage-2 criterion `s.predictive_accepted > 0`; all
  three triggers (2020/2365/2519, state4 RestartPrep) were deferred next-window risks
  (`phase1_risk=0`, `corner=0`). Pre-heading accepted seeds 2014/2301/2417 have `triggers=0`
  on the heading-fixed stream. Original STOP record
  `notes/s7b-add4-holdout2001-stop.md` (sha256 `45c63648…`) remains unchanged.
- **Addendum-5 disposition and status**: addendum 5 (`2a45acb`, sha256 `239c6c…`) reclassifies
  the failure as a historical Stage-2 acceptance/coverage-criterion failure (NOT MET), not a
  physical safety failure, explicitly records the coverage loss, and authorizes only a
  test-only re-scope (`fceceee`) of this historical test; no Stage-2/mechanism-pass claim is
  made. Original addendum-4 STOP disposition is historical and superseded by addendum 5; no
  threshold, seed, window, other test, predictive logic, golden, or mechanism change is made
  or authorized. Post-errata guards PASS; the targeted safety-only holdout rerun is INCOMPLETE (interrupted at seed 2571/600, no PASS claimed) and is in §12. S7b
  fallback remains **not delivered** pending fresh independent review of the final tree
  (including `676a252` and `fceceee`) ACCEPTing.

### 9.1 Round-2 must-fix findings MF-1–MF-4 closure (evidence-to-commit mapped)

- **MF-1 (stripped source hash stale)**: final stripped hash updated to
  `cec27881a388da69f35ff89a47b667610701708a52a4c6f4b174148fdcd1a3d0` in `fce3de8`;
  `s7b0a_stripped_source_hash_recorded` PASS in prior final log and post-errata `fceceee`
  rerun (0.01s, `/tmp/s7b-logs/post_errata_guards.log`, sha256 `49873293…`), independently
  reproduced by the NUL-joined strip script; production prefix byte-identical to `fce3de8`.
  Closed in test-only commit `fceceee` + post-errata docs commit.
- **MF-2 (JSON/note stale)**: `c1a-slice-streams.json` line 2065 stale “L2 pending” corrected
  to the final L2 PASS reading; `s7b.addendum5` added while historical `s7b.addendum4` is
  preserved; verification note §12 added and its malformed §10 line/stale STOP claims fixed;
  all stale pre-fix statements replaced. Closed in post-errata docs commit.
- **MF-3 (records/hashes/evidence-to-commit)**: addendum-5 signed commit `2a45acb` (records
  `b1ab15a`), original STOP record `45c63648…`, L2 record `d6a74109…`, new STOP errata
  `a78799be458b8e6f9cebe074dc2c518284aa03f6fd1bdaff979ed0a4e3991607`, test-only commit `fceceee`, and evidence-to-commit mapping in §12.6 are
  recorded; original STOP bytes are not rewritten. Closed in post-errata docs commit.
- **MF-4 (final-tree verification profile)**: prior `fce3de8` complete logged release default
  split (444 passed / 1 historical holdout failure / 20 ignored; all integration defaults),
  debug subset 20/20 + changed-path debug tests, qualified S3C guard 1/0, all
  p15/p16/p124/p17a/p17b/p18 results, L1 paired report-only, holdouts, and enumerated
  ignored-gate deferral dossier remain recorded; addendum 5 §6 sets the post-errata minimum
  profile = targeted `fceceee` holdout rerun (INCOMPLETE, interrupted at seed 2571/600) + source/strip/identity guards (18/18 PASS in §12; the holdout rerun must be completed; full default split available if the reviewer requires). Only other reds remain expected
  golden + base p16/p17a exceptions. Closed in post-errata docs commit.

## 10. Logs and reproducible commands / hashes

All `/tmp/s7b-logs/` paths are external (本仓内不可自证). The prior final-tree logs below
were produced from production code commit `fce3de8` using the release (or debug where noted)
test binaries, exact test names, and `--release`/`--debug`/`--exact`/`--ignored`/`--nocapture`
as shown above; the post-errata logs in §12 were produced from test-only commit `fceceee` in
the same way. SHA-256 final-tree logs:

| log | sha256 |
|---|---|
| final_lib_default.log | `88748974dcc5b824cb9c13700b152869c1150ded16d6a2d6bb28ad3d683d8c5f` |
| final_lib_remaining.log | `78f922848c1d6df228c4aff983c8209d501574ad5a389b3133c937275e3d5e80` |
| final_lib_remaining2.log | `cb8dc3bb4373f57e19a73ab8e4f770e12992524d27734dbd58e451cb42ebbdd1` |
| final_holdout2001.log | `98d027790d57a245cc093bd536464c0923ce3d53becd5f7deba30e33482afcee` |
| final_holdout1801.log | `db6b1e34965f6bf80fd9a4f004b7d67f4324cfee0ff069c85df48f9b02f2c957` |
| final_realism_default.log | `cce6e0e944f8041cb01ea6bcf460d6b147b30dbdcdcbd05b51f0bab11561e99d` |
| final_p15_default.log | `1c7211937267e4d1df7388ebfe1a20126b85bb66d6201c58052841384a88bd1c` |
| final_p16_default.log | `26835a4dcb7939b03195555732fd66425c134bc42f85984fbd71c4f2c30e4e69` |
| final_p17a_default.log | `f188af85f3e5805b0cc435e2acf788f455754493ac246df0aa838ee67529fb8d` |
| final_p17b_default.log | `a4b0e4d461bd2c23a027b9d7f4af899c340eda016860fa30fd526005f732bd8e` |
| final_p18_default.log | `6fdc82eb15d08f99d89707a063f74ae177c91ddd2fd6f73521f56de7c02f3d05` |
| final_p124_default.log | `34c333e40ef74622084f37358c0e8d34851d248ee487d9bcba3ea15241c8f5af` |
| final_debug_subset.log | `bc326c8025965f1fdc89d4c4329f9e7bff7b2c25d75b4d6743ecc2019c5dc30e` |
| final_debug_changed_paths.log | `4bbd32ed5174173ced33a1cb9d61ecdf34edb9f21f4557363265780d3c53cd7a` |
| final_qualified_s3c_guard.log | `7143b9c22f389268812fec4db3e590bf291679a95e174eea40771cad7434a0f3` |
| final_s7b_legacy_reference_identity_matches_a777521.log | `3a380fc319dedb91b57478796911707f67a0661a49bd3c24b34e234308e0a85a` |
| final_s7b0a_stripped_source_hash_recorded.log | `41368d0b9e21bd06f1c0d19023b6febd0d94c4997d31fad857a8cced52d92ff8` |
| final_s7b_m1_commit_amax_policy_source_guards.log | `bc92062603e8a41dedb0825a6cfcc2bff3661f7a08308e29ce581885da543073` |
| final_s7b_m3_m4_protocol_conformance_source_guards.log | `4fa7f9feef73cd0f80f0058039fba0668549ddcb7a680fd54db565e91968a328` |
| final_l1_paired.log | `7af746f7f84b6956279aa703910903730ef4d9c189a8438bfd983556eb923b31` |
| final_p31_liveness.log | `e66a552f1a5d85b7912be59d76cf40901bb4ffbd2cad05f4fe03bed084fbe538` |
| post_errata_holdout2001.log | `03b7a3b0eeaba9269bac4fe221907f32fba93eaad56f034299851421ea6d889d` |
| post_errata_guards.log | `49873293569149de8c4c3f89cc01b5b2b3a5de8f1783ca8d372b9c21bba6a639` |

Key scan/support logs:
`add4_pins.log 27f10a8e08ff5ee647317abc9b2f3d18a637efca4a51228ad235c0eb3eb1b35f`;
`add4_fast_checks.log e4ed886e584a5c84d0a7ffb2be76771253adfbe312008d1b4075fc605d70482d`;
`add4_legacy_identity.log 63f204764c7ce1cef2efe57ae94503381cdd41df484d2597931be1a5cfc54c72`;
`add4_stripped_hash.log 2cb0b22718346d39dd978cda8feff4e862537a1531bfbfa19d515863fc45af38`;
`add4_obs_gap_final.log 7f7d32bcc8bfad41a2476bcac49b45f3cf1a3eca39026af792615371f32fad21`;
`add4_obs_forms_final.log 69d7973c6be7171e097cfe19366d241ef2ece17a38eed8615a79ef1235cbb05a`;
`add4_p31_liveness_final.log d8d3b64ac6115a7ebf8e63ca95a96086c3b8e7b29d0e58204d80cfe262efa6fb`;
`add4_single_1569.log ddf7b09a1f90e7e048c8cbed967826176479715b4cc0556214d695d6a70d9bf6`;
`add4_single_923.log 8f59e5bec45db291555655c48c2abca2fb579846dc448efb2988c2e714dc6ea6`.
First-pass A logs: `add4_first_...401_600.log 75e176aec323543d9d18eca5e2cbb9cba5fe86106b77dea874b76acd2421a7b0`,
`...601_800.log 9d6d149b25a9c3cc10ccaffc6338b9b9a9c5d84bf0d602bdfa2672207250286c`,
`...801_1000.log 9b7261bfe47c5d01528aa6f9dd498e7242c6c5cff6248e1df5e0b3194db2e88e`,
`...1001_1200.log 39e58bd4b244eba47a65044057d5d95bce12fb3cfbe3e5522d2bdc06cc6e5f12`,
`...1601_1800.log dc81a97baf3fd276d472e388807013ffaf7edb26fd63cbe6c11f7ffe37cfb757`.
Scan3 logs: `1261_1400 269b6e9d04279f5193563b02fb77b4059ae6a26b2f8e0e282e55ac176e79e8dd`,
`1461_1600 ebbf2dd8e47eb739852b91fda09b900d732d8adcf257ce2abc3c3eae24a79171`,
`1850_1870 5707bc8f9ddf870c837111bd88a75b11c7a055f1b059f6258ab46330d259cfd1`,
`1861_2000 0f4a36bde517e666abc09a872e2214be7a05f14327c1a5bb666926604638fc32`,
`2061_2200 a058b72ef97c5ed11088fbf4867259b3b1205442e5fa09cf8f378faadb7e47fa`,
`2261_2400 f82dd92508df9ade4184f79dc914ff933c374408fe7f6a4a86e4fe41d82d1957`,
`2461_2600 a1744472ec140d650327815f747da7f001a92d6f0aa64dcaf3c3dfe66b92b818`,
`2661_2800 da8a71cc3abc741f7b58a7b48f3765334dd244e9f20c564b726177252f740ced`,
`2861_3000 857aeed9de7851ca54b49248bf65c2c97e8d01792c389e6eb642f4338f2778b9`,
`3061_3200 00d669017786c931a46e0ce29e3c94ef7a31856381f7bab5d5d56dac0b598d35`.
Preview scans: `1_100 fb504e825e778f29f7430cb7752bca6c12fb55a960e7876e627bd2595dd5c01f`,
`101_200 0e47112a48e48efaee98320e9e0cff85a79e9adf8b5ead3d00be155407756a44`,
`201_300 b0b75412f2aa16ace9cbf8184082f84d5e6918a7110a3813ceab7c6de0cd0088`,
`301_400 3c39ea59c0da7aea7591e5c08085750f77ada4f5cbf742f8deb230e1abe2349e`,
`1001_1050 ed3e770471c644828277b4eb735e612a2a9846bfb83113ce35f6d6667cbd6438`,
`1051_1100 9410e1e2f28f81711ac1be6d3eb37cae324fa8f5475e0b3d4339dd6a0971118b`,
`1101_1150 92c4a4aef35b53a7ffdc1b3b23e8d12f4d4ae43456fcf73f77febe0e02db8c65`,
`1151_1200 18fb29f2fc533190b83430651c14ab84b65557af4e6da14375b8f2205e772db0`.

## 11. Non-claims and residual notes

No Stage-2 or mechanism pass, no selection/extension/terminal/non-inferiority claim, no
S6/S8/S9/6.29 progress, no golden acceptance, no L1 baseline/benchmark/`MODEL_VERSION`
change, no viewer change. Pre-existing separation horizon behavior
(`closest_approach_sq`/`separation_horizon`) is disclosed residual, not patched. The
historical Stage-2 acceptance coverage loss on 2001–2600 is explicit and is not restored by
acceptance exercised in other windows/fixtures. The original addendum-4 STOP record remains
historical; its disposition is superseded by addendum 5 (§12). The fallback remains not
delivered until a fresh independent review of the final tree (including `676a252` and
`fceceee`) ACCEPTs.

## 12. Addendum 5: historical Stage-2 holdout reclassification, test-only re-scope, and post-errata verification

### 12.1 Controlling ruling and historical status

Signed owner addendum 5 `notes/s7b-protocol-owner-addendum-5.md` (commit `2a45acb`, records
commit `b1ab15a`, sha256
`239c6c533897ca3a7b0aaafc8ff63d4a62bb629f237723f42bb2abf68ccfa7b3`) is the controlling ruling
for this section. It does not edit the original owner artifact (`245eb806…5c29f`), addenda 1–4,
frozen prereg bytes (`notes/s4.1R-stage2-base-red-holdout-prereg.md`, sha256
`dc39232ca09e672f3afe13af4f11023b1196e305d15f53b04590f666ae5d2f77`), or the original STOP
record `notes/s7b-add4-holdout2001-stop.md` (sha256
`45c6364855ade2f2b3999fd7b21ed980ae6d74635d470636b29a026e7284a7f3`). That STOP record remains
a historical record; only its disposition is superseded by the new errata
`notes/s7b-add4-holdout2001-stop-errata.md` (sha256 `a78799be458b8e6f9cebe074dc2c518284aa03f6fd1bdaff979ed0a4e3991607`).

The 2026-12-09 S4.1R Stage-2 prereg was a one-time confirmation on frozen tree `lib.rs`
sha256 `8f38dcd4…`; it failed on its own frozen tree (seed 2047 remained red, triggers=0) and
directed rollback of S4 to `7c452ab`, with no rerun, tuning, or expansion
(`notes/s4.1R-stage2-base-red-holdout-prereg.md:4-5,62-72,78-116`). That historical failure
and rollback remain facts. The final-tree run on `fce3de8` is a carried-forward
default-suite regression, not a rerun of that confirmation; no Stage-2 pass or
mechanism-activation claim is made. The 1801–2000 S4.1R window already follows the same
safety-only regression convention.

### 12.2 Failure classification and explicit coverage loss

On final code commit `fce3de8`, `tests::s4_1r_stage2_base_red_holdout_2001_2600` failed
(`FAILED 0 passed / 1 failed` in 4386.80s; `/tmp/s7b-logs/final_holdout2001.log`, 本仓内不可自证; sha256 `98d027790d57a245cc093bd536464c0923ce3d53becd5f7deba30e33482afcee`). The only
failing assertion was the historical Stage-2 criterion `s.predictive_accepted > 0`
(`engine/src/lib.rs:33380-33383` at `fce3de8`). All physical/safety gates and base-red checks
passed: `proj=0/600`, `sep_infeasible=0/600`, `min_margin_m=0.108638593` @seed 2244
(`below_5cm=0/600`), base-red `[2047, 2236]` green, `predictive_failed=0`, and no base-green
misacceptance.

The three predictive triggers were all state-4 RestartPrep `deferred_next_window` cases:
seed 2020 (`first_t=4303.0`, `model_checks=1`, `model_mismatches=0`), seed 2365
(`first_t=4398.5`, `model_checks=0`, `model_mismatches=0`), and seed 2519
(`first_t=4122.5`, `model_checks=0`, `model_mismatches=0`); all had
`deferred_next_window=1`, `triggers_phase1_risk=0`, `triggers_corner=0`, `accepted=0`, and
`accepted_seeds=[]`. Under `restart_prep_predictive_adjust` this is correct by design:
non-Corner RestartPrep next-window-only risks are deferred before candidate generation. This
is a **historical mechanism-activation/coverage-criterion failure, not a physical safety
failure**. On the pre-heading stream (external `/tmp/s7b-logs/holdout2001_rel.log`, 本仓内不可自证; sha256 `2dd39c094b99361cbf2b77acb23148ef5ef06923d75c100c6c6e112783f5d6cb`) the same test
had 6 triggers / 3 accepted (2014 and 2301 OpenPlay phase-1 risk; 2417 RestartPrep phase-2
risk). The addendum-4 heading anchor re-anchored the stream; those three seeds now have
`triggers=0`, leaving only the three deferred RestartPrep next-window cases. No S7b change
touched the predictive preview/deferral/candidate logic.

**Explicit coverage loss:** the historical Stage-2 acceptance criterion on 2001–2600 is NOT
MET (`predictive_triggers=3`, `predictive_accepted=0`, `predictive_failed=0`, deferred count
3, `accepted_seeds=[]`; pre-heading accepted seeds 2014/2301/2417 have `triggers=0`).
Acceptance remains exercised on other windows/fixtures for implementation verification only
(A windows accepted seeds 661/923/1798, holdout 1801–2000 seed 1996, Phase-1 full-stream
samples 923/1569/1996, constructed OpenPlay/RestartPrep tests); none restores 2001–2600
acceptance coverage or constitutes a Stage-2/mechanism pass.
Post-errata verification (see §12.4): guards 18/18 PASS; safety-only holdout rerun INCOMPLETE (interrupted at seed 2571/600; no PASS claimed).

### 12.3 Test-only re-scope commit `fceceee`

Commit `fceceee0dfb82f72d246576a7145475cafabd5dd` (`test(s7b): re-scope historical Stage-2
holdout to safety/base-red regression (addendum 5)`) changes only `engine/src/lib.rs`
(32 insertions / 13 deletions):

- Removed only the hard assertion `s.predictive_accepted > 0` (the line-33380 assertion at
  `fce3de8`), and updated the test doc comment to state the historical Stage-2 criterion is
  NOT MET on the S7b stream, no Stage-2/mechanism-pass claim is made, and the test is a
  safety/base-red regression only.
- Kept hard and unchanged for all 600 seeds: `S41R_STAGE2_BASE_RED` non-empty and unchanged
  `[2047, 2236]`; all global safety gates in `run_official_separation_window_impl`
  (`proj=0`, `sep_inf=0`, `min_margin_m > -1e-9`, physical `d >= 2.2m`); base-red greenness
  via the global gate; `predictive_failed == 0`; the accepted-seed misacceptance loop
  (accepted only on base-red or first-trigger margin `< 0`); non-vacuity assertions; and the
  default non-ignored 600-seed run.
- Kept the SUMMARY print and added a report-only derived deferred count
  (`predictive_triggers - predictive_accepted - predictive_failed`; each trigger resolves to
  exactly one of accepted/failed/deferred). It prints
  `[s4.1R-stage2 official 2001-2600 REPORT-ONLY] deferred_next_window=3 (historical Stage-2
  accepted>0 criterion NOT MET on S7b stream)`. No other test, seed/window,
  threshold/constant, production source, or predictive/deferral/candidate/acceptance code
  changed.
- Diff-scope proof: `git show --stat fceceee` touches only `engine/src/lib.rs`; the diff is
  entirely inside `#[cfg(test)] mod tests {`. The production prefix (bytes before that
  marker, offset 784344) is byte-identical to `fce3de8` with sha256
  `4b5f2747510cd8f6fddeb8495589bc0608057fe24b58757780c25702b5ebe764` both before and after
  (`engine/src/lib.rs` full sha256 `8503fb61…` at `fce3de8` → `0b0444bc…` at `fceceee`).
  Stripped-source combined hash remains
  `cec27881a388da69f35ff89a47b667610701708a52a4c6f4b174148fdcd1a3d0`.

### 12.4 Post-errata verification on `fceceee`

Run on the committed test-only HEAD `fceceee0dfb82f72d246576a7145475cafabd5dd` (clean tree,
release profile):

- `cargo test --release --lib tests::s4_1r_stage2_base_red_holdout_2001_2600 -- --exact
  --nocapture` (safety-only regression, not a confirmation rerun): **INCOMPLETE — interrupted
  for handoff at seed 2571/600** (571 SEED lines, seed 2001..2571; no SUMMARY and no test
  result line; no PASS claimed). Log `/tmp/s7b-logs/post_errata_holdout2001.log`
  (本仓内不可自证; sha256 `03b7a3b0eeaba9269bac4fe221907f32fba93eaad56f034299851421ea6d889d`). The rerun must be completed (all 600 seeds; release
  `--exact --nocapture`) before delivery; the prior complete `fce3de8` holdout record remains
  the last 600-seed holdout evidence (safety gates and base-red greenness passed; triggers=3
  deferred, accepted=0).
- Source/strip/identity guards: **18/18 PASS** in `/tmp/s7b-logs/post_errata_guards.log`
  (本仓内不可自证; sha256
  `49873293569149de8c4c3f89cc01b5b2b3a5de8f1783ca8d372b9c21bba6a639`): `s7b0a_stripped_source_hash_recorded`
  PASS 1/0 0.01s with unchanged
  `S7B0A_STRIPPED_SOURCE_SHA256=cec27881a388da69f35ff89a47b667610701708a52a4c6f4b174148fdcd1a3d0`;
  `s7b0a_source_identity_default_build`; `s7b_m1_commit_amax_policy_source_guards`;
  `s7b_m3_m4_protocol_conformance_source_guards`; `p31_slot_layer_is_gone`;
  `p31_liveness_section_never_emits_events`; `p15_recorder_stays_out_of_the_decision_path`;
  `p15_full_time_source_is_the_stream_not_the_config_duration`; all 8 `s7b0a_identity_*`
  fixtures; `s7b_legacy_reference_identity_matches_a777521` PASS 1/0 40.45s; and
  `motion::metric::tests::s3c_stream_fingerprint_guard` PASS 1/0 45.60s.
- The prior `fce3de8` final-tree release default suite (§8.1) remains the production
  verification record (444 passed / 1 historical holdout failure / 20 ignored; integration
  defaults; p16/p17a base exceptions; expected golden). Under addendum 5 §6 this targeted
  rerun plus source/strip/identity guards is the minimum profile; a full default split may be
  rerun if the independent reviewer requires it.

### 12.5 Additional addendum 5 sign-offs

- **A-window post-hoc cap acknowledgements (explicit, non-silent):** 601–800 `accepted=1`
  seed 661 (RestartPrep), `failed=1`, thin min `+0.0481m`, old cap `0→1`; 801–1000
  `accepted=1` seed 923 (OpenPlay), old cap `0→1`; 1601–1800 `accepted=1` seed 1798 (Loose,
  state 2), old cap `0→1`. These are acknowledged as post-hoc registrations; those windows no
  longer count as independent acceptance confirmation. 1001–1200 is re-registered
  `accepted=2→0`, cap `2→0` (not inherited); 401–600 cap 3 unchanged with accepted=0. No
  further cap raise is permitted without a new owner ruling.
- **Preview fixture ratification:** reselection of seed 1569 at the 5400s full-match fixture
  horizon after seed 1113 lost its 1800s trigger is ratified under the unchanged criterion
  (1.0s long-window RestartPrep preview sees a negative-margin risk at a decision boundary
  and the same decision accepts a preregistered adjustment; production safety/zero RNG).
  Recorded: no qualifying 1800s RestartPrep accepted sample in the allowed already-consumed
  ranges; 3201–4000 not reused; fixture-only, no prereg window/criterion change; strategy
  correction (pre-fix seed 1113 strategy 9 `target=None`; seed 1569 strategy 2); stale “hold
  adjustment” wording removed. If the independent reviewer objects to the post-hoc
  horizon/seed, a deterministic constructed preview fixture is the accepted stronger
  alternative (supplement or replace).
- **`--ignored` deferral waiver:** the full `--ignored` artifact-gate suite was not run; the
  enumerated 49-test deferral dossier in §8.3 is accepted as a coordinator-signed deferral.
  No PASS is claimed for omitted tests; residual artifact-gate gap and follow-ups are
  recorded. If the final independent reviewer requires the core artifact-gate subset before
  ACCEPT, run it on clean committed HEAD with the source-commit env vars and record it.
- **Base exceptions, golden, Phase-1:** p16
  `provenance_carries_the_comparability_triple` and p17a
  `engine_source_fingerprint_covers_all_simulation_sources` are pre-existing base-`074760c`
  source-list omissions of `s7b0c_probe.rs` (recorded exceptions, not fallback-caused reds
  and not relabeled passes); golden `gm_canary_seeds` remains expected red (S8b); Phase-1
  original criterion is satisfied (full-stream OpenPlay seed 923 + full-stream RestartPrep
  1569/1996, safety/zero-RNG; constructed RestartPrep retained and constructed OpenPlay
  added), so no 3-RestartPrep criterion errata is invoked.

### 12.6 Records, hashes, evidence-to-commit mapping, and MF closure

Record hashes (all in-repo unless marked external; this note/JSON/decision final hashes are
reported in the final delivery report):

| record | commit/status | sha256 |
|---|---|---|
| addendum 5 signed | `2a45acb` (records `b1ab15a`) | `239c6c533897ca3a7b0aaafc8ff63d4a62bb629f237723f42bb2abf68ccfa7b3` |
| original addendum-4 holdout STOP record | `619a96a` / historical, unchanged | `45c6364855ade2f2b3999fd7b21ed980ae6d74635d470636b29a026e7284a7f3` |
| original L2 seed-298 STOP record | final L2 PASS; unchanged | `d6a7410959ed195e4abc2d484e131cb9b8cb6c561d406b4f2f9ecd0fe22ee4d4` |
| new addendum-4 STOP errata (`s7b-add4-holdout2001-stop-errata.md`) | post-errata docs commit | `a78799be458b8e6f9cebe074dc2c518284aa03f6fd1bdaff979ed0a4e3991607` |
| post-errata holdout log (INCOMPLETE, interrupted at seed 2571/600) | external `/tmp/s7b-logs/` | `03b7a3b0eeaba9269bac4fe221907f32fba93eaad56f034299851421ea6d889d` |
| post-errata guards log | external `/tmp/s7b-logs/` | `49873293569149de8c4c3f89cc01b5b2b3a5de8f1783ca8d372b9c21bba6a639` |
| prior final holdout log | external `/tmp/s7b-logs/final_holdout2001.log` | `98d027790d57a245cc093bd536464c0923ce3d53becd5f7deba30e33482afcee` |
| prior pre-heading log | external `/tmp/s7b-logs/holdout2001_rel.log` | `2dd39c094b99361cbf2b77acb23148ef5ef06923d75c100c6c6e112783f5d6cb` |

**Evidence-to-commit mapping:**

| evidence | commit |
|---|---|
| Continuous ShotSetup heading anchor production fix, heading/seed298 fixtures, source guard | `676a252` |
| NB1–NB3 test-only cleanups / explicit M1 opt-out guards | `a2801d1` |
| S3C/A/L2/fixture/observation/p15/realism/JSON re-anchor | `fce3de8` |
| Addendum-4 verification/decision/STOP/L2 records, tasks | `619a96a` |
| Signed addendum 5 | `2a45acb` (records `b1ab15a`) |
| Test-only re-scope of historical holdout test | `fceceee` |
| Addendum-5 errata, verification §12, JSON `s7b.addendum5`, decision §6, tasks 6.40, MF closure | post-errata docs commit (hash in final delivery report) |

**MF-1–MF-4 closure:** MF-1 closed by `fce3de8` hash update + `fceceee` post-errata guard
PASS (`cec27881…`, prefix-identical production); MF-2 closed by JSON line 2065 L2 PASS fix,
`s7b.addendum5` addition preserving `addendum4`, verification §12, and §10 malformed-line/
stale-claim fixes in the post-errata docs commit; MF-3 closed by recording addendum 5/STOP/L2/
errata hashes, preserving original STOP bytes, and this evidence-to-commit map; MF-4 closed by
retaining the complete prior `fce3de8` production split and recording the addendum-5 minimum
post-errata profile (18/18 guards PASS; targeted holdout rerun INCOMPLETE, interrupted at
seed 2571/600; full default rerun available on reviewer request) in the post-errata docs commit.

### 12.7 Non-claims and delivery gate

All prior boundaries and non-claims remain: engine-only/no viewer; no S6/S8/S9/6.29; no
Stage-2/mechanism/selection/terminal/non-inferiority claim; no threshold/seed/window/constant
change; no golden/`MODEL_VERSION`/L1/benchmark change; committed locally, pushed to origin at user
request for handoff (2026-12-15). The
historical S4.1R Stage-2 confirmation is not rerun, 2001–2600 is not reused for selection/
tuning, and 3201–4000 is not reused. The fallback remains **not delivered** until the post-errata holdout rerun is completed and
a fresh independent review of the final tree (including heading-anchor commit `676a252` and
test-only commit `fceceee`) ACCEPTs.
