# S7b-protocol L2 seed-298 STOP record (in-repo)

Date: 2026-12-15. Status: fix-cycle STOP record, resolved under owner addendum 4 §1; fallback
remains **not delivered** until final-tree verification and fresh independent review ACCEPT.

## 1. Failure observed before addendum 4

The full 300-seed release L2 gate (`l2_cross_event_invariants`) failed on seed 298 before the
addendum-4 production heading fix: `gk_violations=1` with a shot at `t=2321.500`,
`subject=10`, `x=0.2901`, `y=1.0000`, `keeper_x=0.8395` (inside the L2 forbidden
`[0.15, 0.85]` band; see external debug capture `/tmp/s7b-logs/debug298_events.log`,
本仓内不可自证). The pre-existing base `074760c` seed 298 passes the same predicate.
The external root-cause analysis `/tmp/s7b-l2-reds-analysis.md` (本仓内不可自证) traces the
violation to stale headings at Continuous ShotSetup entry/drive→window handoff amplified by
pre-existing predictive separation; the keeper position is downstream.

## 2. Authorized resolution (addendum 4 §1)

Addendum 4 (`notes/s7b-protocol-owner-addendum-4.md`, commit `ba460a7`, sha256
`b9d2cbf65166ae51cbca74f6270dc6c5502e56267d5915a1c2f94e64dc05bb56`) authorizes a
Continuous-only pre-integration entry/drive→window heading anchor mirroring the OpenPlay
handoff rule. The production helper is called only inside the Continuous ShotSetup branch;
LegacyReference/Probe remain bit-identical and the frozen legacy-reference constants are
untouched. No keeper, shot-gating, threshold, seed, window, or solver/reverse-lock change is
part of the resolution.

## 3. Post-fix in-repo checks

- `s7b_continuous_seed298_prefix_regression`: release PASS (5.32 s; log
  `/tmp/s7b-logs/add4_s7b_continuous_seed298_prefix_regression_rebuilt.log`, 本仓内不可自证):
  `t=2322 shots=12 first_setup_t=Some(109.5)`, no shot at `t=2321.5`, no keeper-band
  violation in the prefix; debug PASS (30.68 s;
  `/tmp/s7b-logs/add4_debug_seed298_prefix.log`, 本仓内不可自证).
- `s7b_continuous_seed298_full_gk_regression`: release PASS (13.74 s; log
  `/tmp/s7b-logs/add4_s7b_continuous_seed298_full_gk_regression_rebuilt.log`, 本仓内不可自证):
  full 5400 s run `shots=24 max_keeper_goal_dist_m=8.9251`; all `keeper_x` outside
  `[0.15, 0.85]` (no masking/clamp).
- Deterministic entry-heading fixture and scheduler-driven fixture cover carrier/off-ball
  stale headings, sent-off/target-none/zero-displacement controls, single zeroing, anchor
  main emission, no reverse-lock trap, and zero RNG.
- `s7b_legacy_reference_identity_matches_a777521` remains exact for 8 S3C + seed42/401
  (frozen 8-seed decision-RNG SHAs unchanged).

Final full 300-seed release L2 result: **PASS** (`l2_cross_event_invariants`, seeds 1–300
including 299–300; log `/tmp/s7b-logs/final_realism_default.log`): `gk_violations=0`,
`bad_seeds=[]`, report-only `max_actual_keeper_dist_m=13.083000000`,
`max_keeper_target_dist_m=12.554322000`, `shots_ball_line_ge_66_4475m=0`. The pre-fix seed-298
violation does not recur; no seed exclusion, threshold change, or clamp was applied. Details
are also recorded in `notes/s7b-verification.md` §5.

## 4. Overall addendum-4 STOP status

The L2 seed-298 failure is resolved (L2 300-seed PASS above), but the overall addendum-4
final-tree verification STOPs on a separate hard-gate failure:
`tests::s4_1r_stage2_base_red_holdout_2001_2600` FAILED with `predictive_accepted=0`
(see `notes/s7b-add4-holdout2001-stop.md`). The fallback is not delivered; no waiver or
threshold/test change is authorized.
