# S7b-protocol addendum 4 Stage-2 holdout 2001–2600 STOP — addendum 5 errata and reclassification (in-repo)

Date: 2026-12-15. Status: **errata/reclassification under signed owner addendum 5**
(`notes/s7b-protocol-owner-addendum-5.md`, commit `2a45acb`, records commit `b1ab15a`, sha256
`239c6c533897ca3a7b0aaafc8ff63d4a62bb629f237723f42bb2abf68ccfa7b3`). The original addendum-4
STOP record `notes/s7b-add4-holdout2001-stop.md` (sha256
`45c6364855ade2f2b3999fd7b21ed980ae6d74635d470636b29a026e7284a7f3`) is **not rewritten**;
its historical reading remains. This errata supersedes only the STOP **disposition**: the
historical Stage-2 acceptance criterion is NOT MET on the S7b stream, while the physical
safety and base-red gates passed. No Stage-2 or mechanism-pass claim is made, and the
fallback remains **not delivered** until a fresh independent review ACCEPTs.

## 1. Original STOP retained as historical fact

- Raised on final code commit `fce3de8` by `tests::s4_1r_stage2_base_red_holdout_2001_2600`
  (log `/tmp/s7b-logs/final_holdout2001.log`, 本仓内不可自证; sha256
  `98d027790d57a245cc093bd536464c0923ce3d53becd5f7deba30e33482afcee`; FAILED 0 passed /
  1 failed in 4386.80s).
- The only failing assertion was the historical Stage-2 criterion
  `s.predictive_accepted > 0` (`engine/src/lib.rs:33380-33383` at `fce3de8`).
- All physical/safety gates and base-red checks passed: `proj=0/600`,
  `sep_infeasible=0/600`, `min_margin_m=0.108638593` @seed 2244 (`below_5cm=0/600`),
  base-red `[2047, 2236]` green, `predictive_failed=0`, no base-green misacceptance.
- The three predictive triggers were all state-4 RestartPrep `deferred_next_window` cases:
  seed 2020 (`first_t=4303.0`, `model_checks=1`, `model_mismatches=0`), seed 2365
  (`first_t=4398.5`, `model_checks=0`, `model_mismatches=0`), and seed 2519
  (`first_t=4122.5`, `model_checks=0`, `model_mismatches=0`). All had
  `deferred_next_window=1`, `triggers_phase1_risk=0`, `triggers_corner=0`, `accepted=0`;
  `accepted_seeds=[]`. Under `restart_prep_predictive_adjust` this is correct by design for
  non-Corner RestartPrep next-window-only risks.
- On the pre-heading stream (external `/tmp/s7b-logs/holdout2001_rel.log`, 本仓内不可自证;
  sha256 `2dd39c094b99361cbf2b77acb23148ef5ef06923d75c100c6c6e112783f5d6cb`) the same test had
  6 triggers / 3 accepted (2014 and 2301 OpenPlay phase-1 risk; 2417 RestartPrep phase-2
  risk). On the addendum-4 heading-fixed stream those three seeds have `triggers=0`.

## 2. Historical S4.1R Stage-2 status

The 2026-12-09 S4.1R Stage-2 prereg (`notes/s4.1R-stage2-base-red-holdout-prereg.md`, sha256
`dc39232ca09e672f3afe13af4f11023b1196e305d15f53b04590f666ae5d2f77`) was a one-time
confirmation on frozen tree `lib.rs` sha256 `8f38dcd4…`; it failed on its own frozen tree
(seed 2047 remained red, triggers=0) and directed rollback of S4 to `7c452ab`, with no rerun,
tuning, or expansion. That failure and rollback remain historical facts. The final-tree run
on `fce3de8` is a carried-forward default-suite regression, not a rerun of that confirmation.
No Stage-2 pass or mechanism-activation claim is made. The 1801–2000 S4.1R window follows the
same safety-only regression convention.

## 3. Addendum 5 test-only re-scope

Commit `fceceee0dfb82f72d246576a7145475cafabd5dd` re-scopes only
`tests::s4_1r_stage2_base_red_holdout_2001_2600` in `engine/src/lib.rs`:

- Removed only the hard assertion `s.predictive_accepted > 0` (the doc comment now states the
  historical Stage-2 criterion is NOT MET on the S7b stream, no Stage-2/mechanism-pass claim
  is made, and the test is a safety/base-red regression only).
- Retained hard and unchanged for all 600 seeds: `S41R_STAGE2_BASE_RED` non-empty/unchanged
  `[2047, 2236]`; all global safety gates in `run_official_separation_window_impl`
  (`proj=0`, `sep_inf=0`, `min_margin_m > -1e-9`, physical `d >= 2.2m`); base-red greenness
  via the global gate; `predictive_failed == 0`; the accepted-seed misacceptance loop
  (accepted only on base-red or first-trigger margin `< 0`); non-vacuity assertions; and the
  default non-ignored 600-seed run.
- Kept the SUMMARY print and added report-only `deferred_next_window` (derived as
  `predictive_triggers - predictive_accepted - predictive_failed`; each trigger resolves to
  exactly one of accepted/failed/deferred). No other test, seed/window,
  threshold/constant, production source, or predictive/deferral/candidate/acceptance code
  changed.
- Diff-scope proof: `git show --stat fceceee` touches only `engine/src/lib.rs`; the diff is
  entirely inside `#[cfg(test)] mod tests {`; the production prefix (all bytes before that
  marker, offset 784344) matches `fce3de8` byte-for-byte with sha256
  `4b5f2747510cd8f6fddeb8495589bc0608057fe24b58757780c25702b5ebe764` both before and after.
  Stripped-source combined hash remains
  `cec27881a388da69f35ff89a47b667610701708a52a4c6f4b174148fdcd1a3d0`.

## 4. Recorded coverage loss

This is an explicit **coverage loss** for the historical Stage-2 acceptance criterion on
2001–2600: `predictive_triggers=3`, `predictive_accepted=0`, `predictive_failed=0`, deferred
count 3 (seeds 2020/2365/2519, state 4 RestartPrep, `triggers_phase1_risk=0`,
`triggers_corner=0`), `accepted_seeds=[]`; pre-heading accepted seeds 2014/2301/2417 have
`triggers=0` on the heading-fixed stream. Acceptance remains exercised on other
windows/fixtures for implementation verification only (A windows accepted seeds 661/923/1798,
holdout 1801–2000 seed 1996, Phase-1 full-stream samples 923/1569/1996, constructed
OpenPlay/RestartPrep tests); none restores 2001–2600 acceptance coverage or constitutes a
Stage-2/mechanism pass. The global safety readings remain `0/600 proj`, `0/600 sep_inf`,
`min_margin_m=0.108638593` @2244, base-red `[2047,2236]` green.

## 5. Post-errata verification (addendum 5 §6)

Run on post-errata test-only commit `fceceee0dfb82f72d246576a7145475cafabd5dd`:

- **Post-errata holdout rerun: INCOMPLETE (interrupted for handoff).** The release
  `--exact --nocapture` run of `tests::s4_1r_stage2_base_red_holdout_2001_2600` was started
  on `fceceee` and reached 571/600 seeds (`seed 2001..2571`, 571 SEED lines; no SUMMARY and
  no test result line) when work was stopped for handoff. Log
  `/tmp/s7b-logs/post_errata_holdout2001.log` (本仓内不可自证; sha256
  `03b7a3b0eeaba9269bac4fe221907f32fba93eaad56f034299851421ea6d889d`). **Not complete; no
  PASS is claimed.** The safety-only rerun must be resumed/completed before delivery. The
  earlier `fce3de8` run remains the last complete 600-seed holdout record (0/600 proj,
  0/600 sep_inf, min `+0.108638593m` @2244, triggers=3 deferred, accepted=0,
  base-red `[2047,2236]` green).
- Source/strip/identity guards: **18/18 PASS** (log `/tmp/s7b-logs/post_errata_guards.log`,
  本仓内不可自证; sha256 `49873293569149de8c4c3f89cc01b5b2b3a5de8f1783ca8d372b9c21bba6a639`),
  including `s7b0a_stripped_source_hash_recorded` PASS (0.01s) with unchanged
  `S7B0A_STRIPPED_SOURCE_SHA256=cec27881a388da69f35ff89a47b667610701708a52a4c6f4b174148fdcd1a3d0`,
  `s7b0a_source_identity_default_build`, `s7b_m1_commit_amax_policy_source_guards`,
  `s7b_m3_m4_protocol_conformance_source_guards`, source scanners, all
  `s7b0a_identity_*` fixtures, `s7b_legacy_reference_identity_matches_a777521` (40.45s), and
  `motion::metric::tests::s3c_stream_fingerprint_guard` (45.60s).
- The prior final-tree release default suite on code commit `fce3de8` remains the production
  verification record (444 passed / 1 historical holdout failure / 20 ignored, plus
  integration defaults, base p16/p17a exceptions, expected golden red). Under addendum 5 the
  targeted post-errata rerun plus source/strip/identity guards is the minimum profile; the
  guards passed, and the holdout rerun remains to be completed (a full default split may be
  rerun if the independent reviewer requires it).

## 6. Additional addendum 5 sign-offs

- **A-window post-hoc cap acknowledgements:** 601–800 `accepted=1` seed661 (RestartPrep),
  `failed=1`, thin min `+0.0481m`, old cap `0→1`; 801–1000 `accepted=1` seed923
  (OpenPlay), old cap `0→1`; 1601–1800 `accepted=1` seed1798 (Loose, state2), old cap
  `0→1`. These are post-hoc registrations and no longer count as independent acceptance
  confirmation. 1001–1200 is re-registered `accepted=2→0`, cap `2→0`; 401–600 cap3 unchanged
  with accepted=0. No further cap raise without a new owner ruling.
- **Preview fixture ratification:** reselection of seed 1569 at the 5400s full-match fixture
  horizon is ratified under the unchanged criterion (1.0s long-window RestartPrep preview sees
  negative-margin risk at a decision boundary and the same decision accepts a preregistered
  adjustment; production safety/zero RNG), after seed 1113 lost its 1800s trigger; no
  qualifying 1800s RestartPrep accepted sample was found in allowed already-consumed ranges;
  3201–4000 was not reused; fixture-only, no prereg window/criterion change; strategy
  correction recorded (seed1113 pre-fix strategy9 `target=None`; seed1569 strategy2); stale
  “hold adjustment” wording removed.
- **`--ignored` deferral waiver:** the full `--ignored` artifact-gate suite was not run; the
  enumerated 49-test deferral dossier in `notes/s7b-verification.md` §8.3 is accepted as a
  coordinator-signed deferral. No PASS is claimed for omitted tests; residual gap and follow-up
  recorded. If the final independent reviewer requires the core artifact-gate subset before
  ACCEPT, run it on clean committed HEAD with source-commit env vars and record it.
- **Base exceptions/golden/Phase-1:** p16
  `provenance_carries_the_comparability_triple` and p17a
  `engine_source_fingerprint_covers_all_simulation_sources` are pre-existing base-`074760c`
  source-list omissions of `s7b0c_probe.rs` (recorded exceptions, not fallback-caused reds and
  not relabeled passes); golden `gm_canary_seeds` remains expected red (S8b); Phase-1
  original criterion is satisfied (full-stream OpenPlay seed923 + full-stream RestartPrep
  1569/1996, safety/zero-RNG; constructed RestartPrep retained and constructed OpenPlay
  added), so no 3-RestartPrep criterion errata is invoked.

## 7. Record hashes and non-claims

- Original addendum-4 holdout STOP record:
  `notes/s7b-add4-holdout2001-stop.md`, sha256
  `45c6364855ade2f2b3999fd7b21ed980ae6d74635d470636b29a026e7284a7f3` (unchanged).
- L2 seed-298 STOP record: `notes/s7b-l2-seed298-stop.md`, sha256
  `d6a7410959ed195e4abc2d484e131cb9b8cb6c561d406b4f2f9ecd0fe22ee4d4` (final 300-seed L2
  PASS: `gk_violations=0`, `bad_seeds=[]`, `max_actual_keeper_dist_m=13.083000000`,
  `max_keeper_target_dist_m=12.554322000`, `shots_ball_line_ge_66_4475m=0`).
- Signed addendum 5: sha256
  `239c6c533897ca3a7b0aaafc8ff63d4a62bb629f237723f42bb2abf68ccfa7b3`, commit `2a45acb`,
  records commit `b1ab15a`; test-only rescope commit `fceceee`.
- Frozen prereg bytes, frozen legacy-reference constants, owner artifacts/addenda 1–4,
  addendum 5 bytes, and the original STOP record are untouched. No production/predictive/
  threshold/seed/window/constant change, no Stage-2/mechanism/selection/terminal/
  non-inferiority claim, no S6/S8/S9/6.29 progress, no golden acceptance, no L1/benchmark/
  `MODEL_VERSION` change, no viewer change, local commits only (pushed to origin at user
  request for handoff). Fresh independent review of the final tree (including `676a252` and
  `fceceee`) is required before delivery; fallback remains not delivered.
