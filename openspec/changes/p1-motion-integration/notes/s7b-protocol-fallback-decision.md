# S7b-protocol-only fallback — decision record (M7, addendum 4 final tree)

Date: 2026-12-15. Status: implementation and final verification record; the fallback is
**not delivered** until all addendum 2/3/4 items are closed, the final-tree verification
record is committed, and a fresh independent review ACCEPTs. This record does not claim a
mechanism pass, selection/terminal/non-inferiority, S6/S8/S9/6.29 progress, golden
acceptance, L1/benchmark change, or `MODEL_VERSION` change.

## 1. STOP attribution (v16.1a pilot)

The v16.1a pilot (seeds 6841–6843, records commit `92cfd3e`) ended in a **mechanism STOP**
for A16. Controlling frozen pointer:
`notes/probes/s7b0-v16-results/pilot-ALL/PILOT_DECISION.json` (records `92cfd3e`; sha256
`68b598916cff83204e70fd3933f9d2fb1db2edebfc300020400b5687ed2dbc77`; results tree
`PILOT_RESULTS_TREE_SHA256=c0c62305cb401f2641f4e6bee0df3142d4ae610a8a6390538231d34b4e15e94b`).
Frozen STOP report `notes/s7b-v16.1a-pilot-stopped.md` (sha256
`090b7daca42361f822e261f92c11337eb7a8f5931a76203d7168d1a78cc09e35`) and analysis files are
unchanged; the results-path typo (`notes/probes/s7b-v16-results/` → `notes/probes/s7b0-v16-results/`)
is corrected in `notes/s7b-v16.1a-pilot-stopped-errata.md` (sha256
`b6c491bef4e2739680d0af54cda1dc658237ce0bc3b34b687aba484597398f93`).

A16 hard-gate failures (unchanged frozen readings): G8.1 end shot-y `<=0.30` FAIL (9/70;
max 0.648630615944839, seed 6843 drive 4); G8.2 no-separation end `<=0.25` FAIL (5/70; max
0.5437763755978438, seed 6841 drive 10); G8.5 actual `max_abs_y<=0.60` FAIL (1/70 seed 6843
drive 4, 0.6531947697950145); G3 pooled median `[0.95,1.00]` / p10 `>=0.90` FAIL (n=331,
median 0, p10 0, p99 0.9999999940618338; M1 stop-turn-go/align-only). G8.3/G8.4/G8.6/S1
pass. No v16.2 mechanism iteration, calibration, selection, or terminal run followed.

## 2. Authorization and addenda

- Owner scope fallback artifact `notes/s7b-v16-owner-scope-fallback.md` (sha256
  `245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f`).
- Owner addendum 1 `notes/s7b-protocol-owner-addendum.md` (sha256
  `95d90e1d1d0a6e7a9bdf1284189de42ab6fc2a0df511869feb757efa48c09d52`).
- Coordinator addendum 2 `notes/s7b-protocol-owner-addendum-2.md` (sha256
  `4aa867731755041fb663e391775f27cfa2f5e841ccc2dc499ff0d74724acc9e2`).
- Owner addendum 3 `notes/s7b-protocol-owner-addendum-3.md` (sha256
  `3809602e87cd6e07b9f32522c29b7e05e17e971e362569f77dd63cc4c56cf889`).
- **Owner addendum 4** `notes/s7b-protocol-owner-addendum-4.md` (commit `ba460a7`, sha256
  `b9d2cbf65166ae51cbca74f6270dc6c5502e56267d5915a1c2f94e64dc05bb56`): Continuous
  ShotSetup entry/drive→window heading anchor (production pre-integration fix), L2 seed 298
  keeper violation resolution, Phase-1/preview coverage errata path, NB1–NB3 round-2
  cleanups, final-tree verification profile.
- In-repo STOP record `notes/s7b-l2-seed298-stop.md` documents the pre-fix L2 seed-298
  failure and addendum-4 resolution; external `/tmp/s7b-l2-reds-analysis.md` is marked
  本仓内不可自证.
- Frozen prereg bytes, frozen legacy-reference constants, owner artifacts 1–3, and STOP
  bytes remain untouched.

All boundaries remain: engine-only/no viewer; no S6/S8/S9/6.29; no mechanism/selection/
terminal/non-inferiority claim; no physical threshold/seed/window/constant change; no
golden acceptance/`MODEL_VERSION`/L1/benchmark; no v16.1 stage seeds; no reuse of
3201–4000; local commits only, no push.

## 3. Chosen resolutions (M1–M7 + addendum 4)

- **M1 (Option a)**: private `CommitAmaxPolicy` in `motion.rs`; production/default
  Continuous paths pass `Enforce` explicitly; `Enforce` commits `boundary.vel_cleared` on
  commit-infeasible and limits `Δv` to `A_MAX*dt` on `wall_cleared || constraint_infeasible`;
  deterministic commit-infeasible/`wall_cleared=false` fixture and source guards. **NB2**
  makes `default_commit_amax_policy()` return `Enforce` in tests too; opt-out is explicit
  only at LegacyReference/Probe/test-reference call sites via
  `test_legacy_reference_opt_out_policy()`/`integrate_substeps_masked_ex_flags_legacy_opt_out`;
  fixture checks the public wrapper is bit-identical to `Enforce` in tests. Non-test builds
  compile out the opt-out.
- **M2 + NB1**: `p31_meaningful_action_resets_counter` accepts non-empty all-Beat multi-beat
  windows with at least one main (all filters/counter/bounds kept);
  `p31_liveness_stages_reachable_and_pulls_back` uses a dedicated test-only open-play
  opportunity counter sampled at production `open_action_opportunity`, excluding non-open/
  transition and `action_opportunity.is_none()` ticks; bound 30, thresholds 14/8s,
  reachability/pull-back and anti-vacuity kept. Final diagnostic max=11 (old global
  diagnostic max=34).
- **M3/M4**: no Continuous static Entry phase; phase = segment-start post-decision
  `in_window` (Drive/Window); `drive+window == 3*alive - terminal_cut`; non-terminal entry
  and drive→window clear active once then integrate normally; commit/tackle/foul target-state
  entry projection unchanged; expiry tail `motion_valid=true` except final tail; counters/
  tests/JSON/note updated. Probe-only static `Entry` retained and documented as test-only;
  Continuous guard rejects it.
- **Addendum 4 §1 heading anchor**: Continuous ShotSetup entry/drive→window applies exact
  OpenPlay handoff heading rule to all active target-bearing players (skip sent_off/None/
  zero-displacement), in a helper called only from the Continuous branch after velocity
  zeroing. No exits; LegacyReference/Probe bit-identical; no other production change; zero
  RNG; preserves entry zeroing/counters/`anchor_pending`/`motion_valid`/positions/ball/from.
  Fixes L2 seed-298 downstream keeper violation; deterministic entry/scheduler/seed-298
  fixtures and Continuous-only source guard cover it.
- **M5**: 8-seed legacy decision-RNG SHAs independently derived from base `a777521`/
  `074760c`, frozen, asserted in `s7b_legacy_reference_identity_matches_a777521`, recorded
  in `c1a-slice-streams.json`; unchanged.
- **M6 + addendum 4 §5**: final-tree re-anchor and verification profile recorded in
  `notes/s7b-verification.md`: complete release default suite, debug subset + `debug_assert!`
  enumeration, full 300-seed L2 with report-only keeper/deep-shot metrics, A five-window hard
  gates (1001–1200 accepted reading re-registered; not inherit accepted=2), holdouts,
  p15/p16/p124/p17a/p17b/p18, legacy identity, source/strip guards, `--ignored` gates or
  enumerated deferral dossier, qualified `motion::metric::tests::s3c_stream_fingerprint_guard`
  evidence, accurate failure set (golden expected; base p16/p17a provenance exceptions).
- **Addendum 4 §3 coverage**: post-fix scanned official A 401–1800 and consumed ranges
  1801–3200 (plus 1800s preview scans 1–400/1001–1200; logs `/tmp/s7b-logs/add4_first_*.log`,
  `add4_scan2_*.log`, `add4_scan3_*.log`, `add4_preview_scan_*.log`, 本仓内不可自证).
  Found full-stream OpenPlay accepted **seed 923** and full-stream RestartPrep accepted
  **seeds 1569 and 1996** (also seed 661 found; used as model-fidelity sample); Phase-1
  selects 923 + 1569 + 1996, retaining the constructed RestartPrep compensation and adding
  constructed OpenPlay coverage. No criterion errata was needed. Seed 1113 lost its 1800s
  trigger; no qualifying 1800s RestartPrep accepted sample was found in the allowed ranges,
  so preview fixture reselects seed 1569 under the same criterion at full-match fixture
  horizon 5400s (`first_t=first_accepted_t=3701.0`, state 4, margin −0.231589m,
  min +0.123564682m, strategy 2; fixture-only horizon, no prereg window/criterion change);
  stale "hold adjustment" wording removed (seed1113 pre-fix strategy 9 `target=None`;
  seed1569 strategy 2). Details/scans in `notes/s7b-verification.md` §6.
- **M7**: this decision record, STOP errata, in-repo L2 seed-298 STOP record, tasks 6.40,
  verification note/JSON updates, archived/reproducible logs.

## 4. Commit and rollback map

- `676a252` — `fix(s7b): anchor Continuous ShotSetup entry/drive-window headings (addendum 4 §1)`
  (production heading anchor helper/call + fixtures + Continuous-only source guard; lib.rs only).
- `a2801d1` — `test(s7b): tighten p31 measure and explicit M1 opt-out guards (addendum 4 NB1-NB3)`
  (lib.rs test/probe cleanup, motion.rs/s7b0c_probe.rs explicit test-only opt-out; no production
  behavior change beyond C1).
- `fce3de8` — `chore(s7b): re-anchor S3C/A/L2/fixtures/JSON after addendum 4 heading fix`
  (pins/fixtures/L2 metrics/observation/p15/JSON; no production code).
- Docs commit(s) after `fce3de8` record the final-tree verification, STOP/errata/decision
  records and tasks 6.40; hash reported in the delivery/final report.
- Rollback units: reverting the addendum-4 increment (`676a252..fce3de8` plus its docs
  commit(s)) returns to `ba460a7` (fallback addendum-4 ruling docs; S7a intact). Reverting the
  entire fallback change unit (all fallback commits after `aeb5408`, including earlier
  protocol/M1/M2/M3/M4/M5/re-anchor commits, this addendum-4 increment, and docs) returns to
  base `aeb5408`/`074760c` with S7a intact.

Base: `074760c` / addendum-1 commit `aeb5408` (S7a intact). Reverting the fallback change
unit returns to `aeb5408`/`074760c` with S7a intact; frozen prereg and legacy-reference
constants are untouched.

## 5. Verification outcome and non-claims

**Final-tree verification outcome: STOP (hard-gate failure; fallback not delivered).**
On final code commit `fce3de8` with the signed addendum-4 scope implemented:

- **Failure / STOP:** `tests::s4_1r_stage2_base_red_holdout_2001_2600` FAILED (4386.80s;
  `/tmp/s7b-logs/final_holdout2001.log`): `predictive_triggers=3 predictive_accepted=0
  predictive_failed=0 min_margin_m=0.1086 min_margin_seed=2244 accepted_seeds=[]
  base_red=[2047,2236]`. Global safety gates and base-red greenness passed; the
  pre-registered Stage-2 efficacy assertion `accepted>0` failed (all three triggers
  2020/2365/2519 were deferred state-4 next-window risks). Recorded in
  `notes/s7b-add4-holdout2001-stop.md`. Under addendum 4 §5.2 any hard-gate failure is STOP;
  no threshold/seed/window/test/waiver/mechanism change was made. Return for owner ruling.
- **Green evidence:** L2 300-seed PASS (`gk_violations=0 bad_seeds=[] max_actual_keeper_dist_m=13.083
  max_keeper_target_dist_m=12.554322 shots_ball_line_ge_66_4475m=0`); all five official A
  windows PASS with hard gates/caps (including 1001–1200 re-registered accepted=0); holdout
  1801–2000 PASS; legacy identity PASS; default protocol pin, prefix, strip/source guards,
  P29/P30, fixtures, debug subset (20/20) and changed-path debug tests PASS; p15/p17b/p18/p124
  PASS; p16 34/1(base)/4 and p17a 23/1(base)/2 (base `s7b0c_probe.rs` fingerprint omission);
  realism default 7 passed/1 expected golden red/11 ignored; L1 paired report-only PASS
  (report-only only). Complete logged release default split covers all default tests; only
  failures are the new holdout STOP, expected golden `gm_canary_seeds`, and the two recorded
  base p16/p17a exceptions. Ignored artifact gates deferred in enumerated dossier
  (`s7b-verification.md` §8.3).
- **Delivery:** not delivered; a fresh independent review cannot ACCEPT while this STOP
  stands. No mechanism pass, selection, terminal, non-inferiority, S6/S8/S9/6.29, golden
  acceptance, or L1/benchmark/`MODEL_VERSION` claim is made.

No mechanism pass, no selection/extension/terminal/non-inferiority claim, no S6/S8/S9/6.29
progress, no claim that the legacy-reference opt-out satisfies A_MAX (Continuous default is
the budget-enforcing path), no golden acceptance, no L1/benchmark/model-version change, and
no viewer changes. The final-tree verification STOP stands; the fallback remains not delivered
until an owner ruling and fresh independent review ACCEPT.
