# S7b-protocol-only fallback — owner ruling addendum 4: Continuous ShotSetup anchor, L2 seed 298, and fixture coverage

Date: 2026-12-15. Status: **coordinator-signed under the user's 2026-12-14 standing delegation**
after independent root-cause analysis (`/tmp/s7b-l2-reds-analysis.md`, external artifact,
本仓内不可自证) and two independent zero-context opinions (protocol/mechanism; audit/
verification), whose conclusions are recorded here. This addendum does not edit the original
owner artifact (`245eb806…5c29f`), addenda 1–3 (`95d90e1d…`, `4aa86773…`, `3809602e…`), frozen
prereg bytes, or frozen legacy-reference constants. It does not claim the user personally
reviewed this text. If the delegation is revoked, this addendum is unsigned/default and S7b
remains STOPPED. The fallback remains not delivered until this ruling is implemented, review
round-2 findings MF-1–MF-4 are closed, final-tree verification is recorded, and a fresh
independent review ACCEPTs.

## 1. L2 seed 298 — authorized Continuous ShotSetup handoff-anchor fix

1.1 **Classification.** The L2 seed-298 `gk_violations=1` (`keeper_x=0.8395` in `[0.15,0.85]`)
is a production protocol handoff omission in Continuous ShotSetup entry, amplified by pre-existing
predictive separation; the keeper position is downstream. The root-cause trace is external
(`/tmp/s7b-l2-reds-analysis.md`); the base `074760c` seed 298 passes.

1.2 **Authorized production change.** In the `ShotSetupProtocol::Continuous` production branch
only, at the existing non-terminal transition block `if shot_entering || drive_to_window`
(`engine/src/lib.rs:5101-5106, 5362-5392`), after the already-required active velocity zeroing,
align the heading of every active target-bearing player to its planned target direction using the
exact OpenPlay handoff rule (`engine/src/lib.rs:7866-7877`): for each id with
`!sent_off[id]`, `Some(tg) = targets[id]`, and
`|tg.pos_m.0 - pos_m.0| + |tg.pos_m.1 - pos_m.1| > 1e-12`, set
`heading = atan2(tg.pos_m.1 - pos_m.1, tg.pos_m.0 - pos_m.0)`. Apply to all Continuous ShotSetup
entries (OpenPlay DriveThenShoot/EnterShotWindow and PassCaught, including in-range PassCaught
window entry) and the drive→window anchor. Skip `sent_off` players, `targets == None`, and
zero-displacement targets (at window entry the carrier target is its current point, so the
carrier heading is unchanged there).

1.3 **No exits, no Probe/LegacyReference.** Commit/tackle/foul are ShotSetup exits
(`engine/src/lib.rs:11799-11817`), not entries; target-state entry projection/anchor
(`engine/src/lib.rs:5141-5181`) remains unchanged. `ShotSetupProtocol::LegacyReference`
(`5340-5361`) and `ShotSetupMode::Probe` (`5297-5339`) remain bit-identical and do not execute
this anchor. Put the logic in the Continuous branch or a helper called only there; do not put it
unconditionally into shared `integrate_shot_setup_segment_impl`.

1.4 **No other changes.** No constants, thresholds, seed/window sets, targets,
`planned_step_end_m`, precision, modes, separation/solver code, reverse-lock, `step_motion`,
keeper logic, event schema, or RNG change. The 2.5 m/decision carrier step
(`s7b-prereg.md:286-288`; legacy-equivalent `5.0 × 0.5`) remains; the stale “5m/decision” phrase
in `s7-prereg.md:352` is not implemented as 5 m. Entry zeroing remains exactly once (counters
unchanged); `anchor_pending` is still consumed only by actual main emission; `motion_valid`
remains true; positions, ball, and beat `from` remain unchanged.

1.5 **Prereg/stop-line interpretation.** This is a production pre-integration handoff anchor
mirroring existing OpenPlay production behavior (`engine/src/lib.rs:7866-7877`; flags at
`4838-4873, 5184-5186`; shadows at `8221-8233, 8285-8293`). It is not an override, mask,
coordinate restore, extra velocity zeroing, post-integration write, test-only write, or post-hoc
gate correction. The stop-lines against override/mask/coordinate restore/velocity zeroing/heading
teleport remain in force for candidate/probe gate evidence and post-integration/test-only writes;
this addendum narrowly authorizes only the pre-integration anchor above. Any broader application
or use to mask a gate is STOP.

1.6 **Required tests.** A deterministic Continuous entry heading-anchor test covering carrier and
off-ball stale headings, sent-off/target-none/zero-displacement controls, zero RNG, single
zeroing, anchor main emission, and no reverse-lock trap; a seed-298-style regression fixture (red
before, green after; no shot at t=2321.5 / no keeper violation) plus full seed-298 check; a
source guard restricting the write to the Continuous ShotSetup branch/helper; and legacy/probe
identity checks. Re-run `s7b_legacy_reference_identity_matches_a777521`, all protocol/p16/p124/p15
invariants, prefix/divergence, and all re-anchor gates.

1.7 **Alternatives not authorized.** Changing `closest_approach_sq`/`separation_horizon`
(pre-existing unbounded-future separation horizon; `engine/src/motion.rs:3722-3755`), reverse-lock
/ turning / `step_motion`, drive targets/precision, shot gating, or keeper logic is not authorized
by this addendum; each requires its own owner ruling and identity/re-anchor analysis. The
pre-existing separation behavior is disclosed as residual, not patched here.

## 2. L2 keeper and residual deep-shot risk

2.1 No keeper code, `GK_*` constants, `keeper_line_dist_m`, L2 thresholds/bands, or shot-gating
change is authorized. The seed-298 keeper violation is downstream and must not be masked by a
clamp.

2.2 After the heading fix, the full 300-seed release `l2_cross_event_invariants` (including seeds
299–300) and `l2_all_beats_have_dt` are mandatory. Record report-only: max actual keeper distance
from goal line, max keeper target distance, count of shots with ball line ≥66.4475 m (derived
from `keeper_line_dist_m` at `engine/src/lib.rs:878-885, 906-909` and the L2 15.75 m band), and
per-seed gk violations.

2.3 If any gk violation recurs, STOP and return for an owner decision. Do not exclude seeds,
change L2, change thresholds, or silently clamp keeper/shot policy. Any keeper/far-shot policy or
protocol drive-policy change is a new owner decision with separate re-anchor consequences.

## 3. S4.1G Phase 1 and preview fixture coverage

3.1 The loss of full-stream OpenPlay state-0 samples after the S7b/M1/M3/M4 stream re-anchor is
classified as expected behavioral stream re-anchor / verification-coverage loss, not a production
mechanism regression; the OpenPlay call remains at `engine/src/lib.rs:5282` and
`generic_predictive_adjust` remains at `8788-8821`. All pre-heading-fix scans and provisional
seeds are provisional and are not ratified by this addendum.

3.2 After the production heading fix and fresh stream, re-scan the already-consumed
non-confirmation ranges (official A windows 401–1800 and consumed holdout/dev ranges 2001–3200;
1–400 and 1801–2000 full 5400 s if needed) for a full-stream state-0 accepted sample under the
original safety/source criteria (`proj=0`, `sep_inf=0`, `min>0`, `rng_changes=0`). Do **not** reuse
3201–4000 (Stage-2 independent confirmation). If found, use one full-stream OpenPlay plus two
full-stream RestartPrep accepted samples and keep the existing constructed RestartPrep
compensation: a sample swap, not a criterion change.

3.3 If none exists, this addendum authorizes a signed criterion errata: the Phase-1 full-stream
gate is **three RestartPrep accepted samples** (post-fix re-selected; no pre-fix seed list is
ratified), retaining all safety assertions and the constructed RestartPrep compensation;
OpenPlay branch acceptance is covered by the constructed OpenPlay test, which must be
strengthened with scheduler/dispatch evidence (source guard for `engine/src/lib.rs:5282` and/or a
test-only OpenPlay preview/call-by-state counter, preferably a scheduler-driven positive test).
The record must explicitly state that runtime OpenPlay full-stream accepted coverage was lost,
list exact scanned ranges/durations, and update test names/comments, JSON, and verification
notes. A bounded fixture-only scan of an explicitly named non-confirmation range is an
alternative only if separately authorized; any scanned range must be recorded as
contaminated/sample-source only. Do not manufacture OpenPlay triggers or change behavior.

3.4 The preview test is authorized to use the re-selected seed 1113 at a 1800 s fixture horizon
after post-fix revalidation, with the criterion stated as: “the 1.0 s long-window RestartPrep
preview sees a negative-margin risk at a decision boundary and the same decision accepts a
preregistered adjustment,” with production `proj=0 / sep_inf=0 / min>0 / rng_changes=0`. The
horizon 1500→1800 change is fixture-only and changes no preregistered window. Correct the stale
“hold adjustment” wording: seed 1113’s accepted strategy is 9 (`target=None`). If the stream
changes seed 1113’s trigger, re-select under the same criterion; do not relax it.

## 4. Review round-2 cleanup dispositions

The following round-2 items are authorized as test-only/documentation/probe-isolated cleanups (no
production behavior change beyond §1):

- **NB1 (p31 liveness measurement):** tighten the test-only open-play opportunity counter to
  sample the pre-reset counter at the production `open_action_opportunity` point in
  carrier-controlled open play, excluding non-open/transition ticks where
  `action_opportunity.is_none()`; keep bound 30, thresholds 14/8s, reachability/pull-back
  assertions and anti-vacuity; rerun the diagnostic and stop if the tightened maximum >30.
- **NB2 (M1 test-build opt-out):** narrow the test-build default so the public wrapper does not
  silently opt out; opt-out must be explicit at LegacyReference/Probe/test-reference call sites
  (e.g., an explicit policy argument/helper), with the default Enforce in tests too where not
  explicitly opting out; keep production call sites explicit and source-guarded; rerun M1
  fixture/policy/identity/substep-budget tests.
- **NB3 (guards):** strengthen/verify the policy forwarding and the source guards (avoid brittle
  fixed-size slices; document any remaining textual limitations) and add behavioral coverage
  where cheap.
- **Probe-only static `Entry` symbol:** documented as test-only retained for probe/S7b-0a
  reproducibility; M3/M4 “no static Entry phase” applies to production Continuous, and the
  source guard rejects Continuous use.
- Other round-2 test-only coverage/comment/formatting items are fixed or explicitly recorded.

## 5. Sequencing, verification, and boundaries

5.1 The production heading fix lands as a separate clearly attributed commit before a fresh
re-anchor commit. The existing dirty provisional re-anchor (S3C/A/L2/fixture/p15/JSON changes) is
superseded and must not be committed as final.

5.2 On the final tree, re-run and record all S7b gates, full 300-seed L2, A five-window hard gates
(caps not silently raised; re-register the 1001–1200 accepted reading after the fix—do not
inherit `accepted=2`), p16/p124/p15/p17/p18, legacy identity, default-suite profile (complete
final-tree release default suite + debug subset covering changed paths and the `debug_assert!`
site enumeration), source/strip guards, and all addendum 2/3 verification evidence (including
`--ignored` gates or an enumerated deferral dossier). Close MF-1–MF-4 from
`/tmp/s7b-protocol-review-2.md`; update `c1a-slice-streams.json`, `s7b-verification.md`,
`tasks.md` 6.40, the fallback decision record, and the STOP/errata records (including an in-repo
L2 seed-298 STOP record); record this addendum’s hash. Any hard-gate failure is STOP.

5.3 All prior boundaries remain: engine-only/no viewer; no S6/S8/S9/6.29; no mechanism/selection/
terminal/non-inferiority claim; no threshold/seed/window/constant change; no golden/`MODEL_VERSION`
/L1/benchmark changes; local commits only; no push.

Coordinator (session code-40), under the user's 2026-12-14 standing delegation, 2026-12-15.
