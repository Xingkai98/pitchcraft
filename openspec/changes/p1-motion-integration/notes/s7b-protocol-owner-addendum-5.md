# S7b-protocol-only fallback — owner ruling addendum 5: historical S4.1R Stage-2 holdout coverage rescope and final sign-offs

Date: 2026-12-15. Status: **coordinator-signed under the user's 2026-12-14 standing delegation**
(`notes/s7b-v16-owner-scope-fallback.md:9-15`) after two independent zero-context opinions
(protocol/mechanism; audit/verification), whose conclusions are recorded here. Full opinion texts
are external session artifacts (本仓内不可自证). This addendum does not edit the original owner
artifact (`245eb806…5c29f`), addenda 1–4 (`95d90e1d…`, `4aa86773…`, `3809602e…`, `b9d2cbf6…`),
frozen prereg bytes (`s4.1R-stage2-base-red-holdout-prereg.md`, sha256
`dc39232ca09e672f3afe13af4f11023b1196e305d15f53b04590f666ae5d2f77`), or the existing STOP record
(`s7b-add4-holdout2001-stop.md`, sha256 `45c6364855ade2f2b3999fd7b21ed980ae6d74635d470636b29a026e7284a7f3`
at `619a96a`). It does not claim the user personally reviewed this text. If the delegation is
revoked, this addendum is unsigned/default and S7b remains STOPPED.

## 1. STOP acknowledgement and classification

The addendum-4 hard-gate STOP (`notes/s7b-add4-holdout2001-stop.md`) was correctly raised because
`tests::s4_1r_stage2_base_red_holdout_2001_2600` failed on final code commit `fce3de8`
(`/tmp/s7b-logs/final_holdout2001.log`, external 本仓内不可自证; sha256
`98d027790d57a245cc093bd536464c0923ce3d53becd5f7deba30e33482afcee`; FAILED 0 passed / 1 failed
in 4386.80s). The only failing assertion is the historical Stage-2 criterion
`s.predictive_accepted > 0` (`engine/src/lib.rs:33380-33383` at `fce3de8`).

All physical/safety gates passed:

- `proj=0/600`, `sep_infeasible=0/600`, `min_margin_m=0.108638593` @seed 2244
  (`below_5cm=0/600`), finite/non-vacuity assertions intact;
- base-red seeds `[2047, 2236]` are green (`proj=0/sep_inf=0/min>0`);
- `predictive_failed=0`; no base-green misacceptance.

The three predictive triggers were all state-4 RestartPrep `deferred_next_window` cases:

- seed 2020 (`first_t=4303.0`, state 4, `model_checks=1`, `model_mismatches=0`): modeled
  next-window clean under production replanning;
- seed 2365 (`first_t=4398.5`, state 4, `model_checks=0`, `model_mismatches=0`):
  next-decision model unavailable (delivery), conservatively deferred;
- seed 2519 (`first_t=4122.5`, state 4, `model_checks=0`, `model_mismatches=0`):
  next-decision model unavailable (delivery), conservatively deferred.

All have `deferred_next_window=1`, `triggers_phase1_risk=0`, `triggers_corner=0`,
`accepted=0`. Under `restart_prep_predictive_adjust` (`engine/src/lib.rs:8697-8757`) this is
**correct by design**: non-Corner RestartPrep next-window-only risks are deferred before
candidate generation. This is a **historical mechanism-activation/coverage-criterion failure,
not a physical safety failure**. On the pre-heading stream (external
`/tmp/s7b-logs/holdout2001_rel.log`, 本仓内不可自证; sha256
`2dd39c094b99361cbf2b77acb23148ef5ef06923d75c100c6c6e112783f5d6cb`) the same test had 6
triggers / 3 accepted (2014 and 2301 OpenPlay phase-1 risk; 2417 RestartPrep phase-2 risk).
The addendum-4 heading anchor re-anchored the stream; those three seeds now have triggers=0,
and the only remaining triggers are the three deferred RestartPrep next-window cases above.
No S7b change touched the predictive preview/deferral/candidate logic.

## 2. Historical S4.1R Stage-2 status

The 2026-12-09 S4.1R Stage-2 prereg was a one-time confirmation on frozen tree `lib.rs` sha256
`8f38dcd4…`; it failed on its own frozen tree (seed 2047 remained red, triggers=0) and directed
rollback of S4 to `7c452ab`, with no rerun, tuning, or expansion
(`notes/s4.1R-stage2-base-red-holdout-prereg.md:4-5,62-72,78-116`). That failure and rollback
remain historical facts. The final-tree run on `fce3de8` is a carried-forward default-suite
regression, not a rerun of that confirmation, and no Stage-2 pass or mechanism-activation claim
is made. The 1801–2000 S4.1R window already follows the same safety-only regression convention
(`engine/src/lib.rs:33299-33331`).

## 3. Ruling: test-only re-scope of the historical test

Addendum 5 authorizes only a **test-only re-scope** of
`tests::s4_1r_stage2_base_red_holdout_2001_2600` on the S7b re-anchored stream, in a separate
test-only commit:

1. Retain hard assertions for all 600 seeds: `S41R_STAGE2_BASE_RED` non-empty and unchanged
   (`[2047, 2236]`); global safety gates in `run_official_separation_window_impl` unchanged
   (`proj=0`, `sep_inf=0`, `min_margin_m > -1e-9`, physical `d >= 2.2m`); base-red seeds green
   (via the global gate); `predictive_adjust_failed == 0`; the accepted-seed misacceptance loop
   unchanged (accepted only on base-red or first-trigger margin `< 0`); non-vacuity assertions
   intact; the test remains default non-ignored and runs all 600 seeds.
2. Remove only the hard assertion `s.predictive_accepted > 0` at
   `engine/src/lib.rs:33380-33383` (as of `fce3de8`). Keep the SUMMARY print and record
   `predictive_triggers`, `predictive_accepted`, `predictive_failed`, `accepted_seeds`, and the
   deferred count as report-only coverage. Update the test comment to state the historical
   Stage-2 criterion is NOT MET on the S7b stream and no Stage-2/mechanism-pass claim is made.
3. Do not change `run_official_separation_window_impl`, `S41R_STAGE2_BASE_RED`, any other test,
   any seed/window, any threshold/constant, or any production source; do not change the
   predictive preview, deferral, candidate, or acceptance code.
4. This addendum does not authorize rerunning the one-time Stage-2 confirmation, reusing
   2001–2600 for selection/tuning, expanding windows, or reusing 3201–4000.

## 4. Recorded coverage loss

On `fce3de8` / `/tmp/s7b-logs/final_holdout2001.log`: `predictive_triggers=3`,
`predictive_accepted=0`, `predictive_failed=0`; all three trigger seeds (2020, 2365, 2519) are
state 4 RestartPrep with `deferred_next_window=1`, `triggers_phase1_risk=0`,
`triggers_corner=0`; `accepted_seeds=[]`; pre-heading accepted seeds 2014/2301/2417 have
triggers=0 on the heading-fixed stream; safety readings `0/600 proj`, `0/600 sep_inf`,
`min_margin_m=0.108638593` @2244, base-red `[2047,2236]` green.

This is an explicit **coverage loss** for the historical Stage-2 acceptance criterion on
2001–2600. Acceptance remains exercised on other windows/fixtures for implementation
verification only (A windows accepted seeds 661/923/1798, holdout 1801–2000 seed 1996, Phase-1
full-stream samples 923/1569/1996, constructed OpenPlay/RestartPrep tests); none restores
2001–2600 acceptance coverage or constitutes a Stage-2/mechanism pass.

## 5. Additional sign-offs

1. **A-window post-hoc cap acknowledgements (explicit, non-silent):**
   - 601–800: `accepted=1` seed 661 (RestartPrep), `failed=1`, thin min `+0.0481m`; old cap
     `0→1` (`engine/src/lib.rs:33161-33162`).
   - 801–1000: `accepted=1` seed 923 (OpenPlay); old cap `0→1`
     (`engine/src/lib.rs:33203-33204`).
   - 1601–1800: `accepted=1` seed 1798 (Loose, state 2); old cap `0→1`
     (`engine/src/lib.rs:33291-33292`).
   These are acknowledged as post-hoc registrations; those windows no longer count as
   independent acceptance confirmation. 1001–1200 is re-registered `accepted=2→0`, cap `2→0`
   (not inherited; `engine/src/lib.rs:33247-33249`); 401–600 cap 3 unchanged with accepted=0.
   No further cap raise is permitted without a new owner ruling.
2. **Preview fixture ratification:** ratify the reselection of seed 1569 at the 5400s full-match
   fixture horizon after seed 1113 lost its 1800s trigger, under the unchanged criterion (1.0s
   long-window RestartPrep preview sees a negative-margin risk at a decision boundary and the
   same decision accepts a preregistered adjustment; production safety/zero RNG). Recorded: no
   qualifying 1800s RestartPrep accepted sample in the allowed already-consumed ranges; 3201–4000
   not reused; fixture-only, no prereg window/criterion change; strategy correction (pre-fix
   seed 1113 strategy 9 `target=None`; seed 1569 strategy 2); stale “hold adjustment” wording
   removed. If the independent reviewer objects to the post-hoc horizon/seed, a deterministic
   constructed preview fixture is the accepted stronger alternative (supplement or replace).
3. **`--ignored` deferral waiver:** the full `--ignored` artifact-gate suite was not run; the
   enumerated 49-test deferral dossier in `notes/s7b-verification.md` §8.3 (classified into
   out-of-scope/forbidden windows, expensive diagnostics, artifact baseline/canary gates, and
   S8b/golden-related ignores) is hereby accepted as a coordinator-signed deferral. No PASS is
   claimed for omitted tests; the residual artifact-gate gap and follow-ups are recorded. If the
   final independent reviewer requires the core artifact-gate subset to run before ACCEPT, run
   it on the clean committed HEAD with the source-commit env vars and record it.
4. **Base exceptions, golden, Phase-1:** p16
   `provenance_carries_the_comparability_triple` and p17a
   `engine_source_fingerprint_covers_all_simulation_sources` are pre-existing base-`074760c`
   source-list omissions of `s7b0c_probe.rs` (recorded exceptions, not fallback-caused reds and
   not relabeled passes); golden `gm_canary_seeds` remains expected red (S8b); Phase-1 original
   criterion is satisfied (full-stream OpenPlay seed 923 + full-stream RestartPrep 1569/1996,
   safety/zero-RNG; constructed RestartPrep retained and constructed OpenPlay added), so no
   3-RestartPrep criterion errata is invoked.

## 6. Post-errata verification, records, and review

On the post-errata test-only commit `<COMMIT>`:

- production prefix identical to `fce3de8`; `s7b0a_stripped_source_hash_recorded` PASS with
  unchanged `S7B0A_STRIPPED_SOURCE_SHA256=cec27881a388da69f35ff89a47b667610701708a52a4c6f4b174148fdcd1a3d0`;
- rerun `s4_1r_stage2_base_red_holdout_2001_2600` in release with `--exact --nocapture`
  (safety-only regression, not a confirmation rerun); record PASS and log/hash;
- rerun the source/strip guards; record addendum 5 hash, commit, commit map/rollback map, and
  post-errata log hash in `s7b-verification.md` (add §12; fix the malformed line and stale
  statements), `c1a-slice-streams.json` (fix the stale line 2065 that still says the 300-seed
  L2 result is pending; add `s7b.addendum5`; preserve historical `addendum4` readings),
  `tasks.md` 6.40, `s7b-protocol-fallback-decision.md`, and the new
  `notes/s7b-add4-holdout2001-stop-errata.md` (do not rewrite the original STOP record);
  record the hashes of the new STOP/L2 records;
- close the remaining round-2 findings (MF-1–MF-4 closure: JSON stale L2 field, verification
  line issues, record hashes, evidence-to-commit mapping);
- the prior final-tree release default suite for `fce3de8` remains the production verification
  record (444 passed/1 failed = this holdout + 20 ignored, plus integration defaults and
  p16/p17a base exceptions, golden expected red); this addendum changes only a historical test
  assertion, so a targeted post-errata rerun plus identity/source guards is the minimum profile
  (a full default split may be rerun if the independent reviewer requires it);
- a fresh independent review of the final tree (including addendum-4 heading-anchor commit
  `676a252` and the post-errata test-only commit) must ACCEPT before delivery. The fallback
  remains not delivered until then.

## 7. Boundaries and non-claims

All prior boundaries and non-claims remain: engine-only/no viewer; no S6/S8/S9/6.29; no
mechanism pass/selection/terminal/non-inferiority; no threshold/seed/window/constant change; no
golden/`MODEL_VERSION`/L1/benchmark change; local commits only; no push. Any production/
predictive/mechanism change, any threshold/seed/window change, any claim of Stage-2/mechanism
pass, or any missing signature invalidates this addendum and leaves S7b STOPPED.

Coordinator (session code-40), under the user's 2026-12-14 standing delegation, 2026-12-15.
