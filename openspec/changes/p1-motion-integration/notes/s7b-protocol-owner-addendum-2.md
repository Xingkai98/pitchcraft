# S7b-protocol-only fallback — owner-delegated addendum 2: fix-cycle authorizations and waivers

Date: 2026-12-14. Coordinator-signed under the user's 2026-12-14 standing delegation after two
independent zero-context opinions (design-conformance; audit/scope) and the independent review
(`/tmp/s7b-protocol-review.md`, verdict REJECT, M1–M7) plus root-cause analysis
(`/tmp/s7b-protocol-reds-analysis.md`). Full opinion texts are external session artifacts
(本仓内不可自证); their conclusions are recorded here. This addendum does not edit the original
owner artifact (`OWNER_SCOPE_FALLBACK_V16_SHA256=245eb806…5c29f`), addendum 1
(`95d90e1d1d0a6e7a9bdf1284189de42ab6fc2a0df511869feb757efa48c09d52`), or any frozen prereg
bytes. The fallback is **not delivered** until M1–M7 are closed and independently re-reviewed.

## 1. Review outcome

Commits `e5ba1c4` (protocol) + `25d1c08` (re-anchor) were REJECTed on M1–M7: real `motion.rs`
A_MAX invariant violation; p31 default reds; expiry-tail `motion_valid`; Entry-phase/algebra and
drive→window deviations from the frozen prereg; missing 8-seed legacy decision-RNG SHA; a false
PASS record and missing final-tree full-suite/`--ignored` evidence; and the missing stage/fallback
decision record. The core continuous-protocol direction, scope boundaries, legacy identity
independence and re-anchor bookkeeping passed.

## 2. M1 — `motion.rs` A_MAX clamp authorization

**Authorized** as a narrowly scoped pre-existing shared-solver bug fix enforcing the existing
hard D4.4 budget (`|Δv| <= A_MAX*dt`):

- Code change: on the commit path, when `wall_cleared[id] || boundary.constraint_infeasible`, use
  `boundary.vel_cleared` for an infeasible commit boundary and apply
  `limit_velocity_delta(..., vel_before[id], A_MAX*dt)`. No change to `A_MAX`, `SIM_DT`, any
  threshold/band/cap/seed/window/separation constant.
- Landed as a **separate, clearly attributed fix commit** plus re-anchor; not folded into the
  protocol commit. The fallback change unit is updated to protocol + motion fix + re-anchor
  commits; reverting all of them returns to base `074760c`/`aeb5408` with S7a intact.
- **Legacy-identity pre-check:** before accepting the fix, freeze the independent 8-seed legacy
  decision-RNG SHAs from base `a777521`/`074760c` (M5) and run
  `s7b_legacy_reference_identity_matches_a777521`. If the legacy-reference sample is bit-identical
  with the fix, proceed. **If the shared fix changes the legacy-reference a777521 sample: STOP
  and return for an owner ruling.** Do not edit `S3C_LEGACY_REF_*`, `S7B0A_LEGACY_REF_*`,
  `legacy_reference_frozen`, or frozen a777521 bytes to absorb the change; do not silently
  bifurcate the solver. The owner ruling options (requiring 2–3 opinions) are: (a) explicitly
  scope the fix to the Continuous path only (with documented opt-out of the legacy bug); (b)
  redefine the legacy baseline as a777521-with-fix with new independently derived frozen SHAs and
  old→new tables; or (c) waiver/STOP.
- After the fix: re-run and re-anchor S3C/default pins, A five-window hard gates, L2, P29, p16,
  p124, p15, holdouts, fixtures and full verification; any hard-gate failure ⇒ STOP.

## 3. M3/M4 — direct conformance to the frozen prereg

No prereg amendment is authorized. The implementation must align to the frozen `s7b-prereg.md`:

- **Phase classification:** segment-start post-decision `in_window` (no `pending_beat_origin` /
  separate static `Entry` phase); two-phase algebra `drive+window == 3*alive - terminal_cut`
  (`terminal_cut=0` on 8 S3C).
- **Entry:** non-terminal entry zeroes active velocities once and the segment integrates normally
  (no static integration skip); commit/tackle/foul entries use the target-state entry
  projection/anchor and do not apply non-terminal zeroing.
- **Drive→window:** per §3.6, mode change sets anchor, window first `main`, and active zero once;
  no entry separation.
- **Expiry tail:** `motion_valid=true` in ShotSetup segments; **false only on the final tail
  segment** reaching the next decision/`dur`; earlier tail segments true. Update the tail
  lifecycle/zero-RNG tests and remove the note deviation.
- Update tests, counters, JSON and verification; re-run pins/gates/holdouts. The external plan
  `/tmp/s7b-protocol-fallback-plan.md` is task input, not a controlling amendment; where it
  conflicts with the frozen prereg, the prereg controls.

## 4. M2 — p31 test-only dispositions

- **`p31_meaningful_action_resets_counter`:** approved test-only rewrite of the pure-carry
  predicate to accept a multi-beat all-`Beat` window with at least one `main` (continuous
  ShotSetup emits 3 beats per decision window), preserving all existing filters (no meaningful
  event, state/carrier unchanged), the exact counter-increment assertion, `reset_on_event>0`,
  `grew_on_plain_beat>0`, and existing bounds. No production/stream/pin change.
- **`p31_liveness_stages_reachable_and_pulls_back`:** approved test-only open-play-only
  measurement-window re-scope, keeping bound `30`, stage thresholds (`14`, `8s`),
  reachability/pull-back assertions, and adding anti-vacuity that open-play opportunity windows
  were measured. Measure only carrier-controlled open-play opportunity windows (exclude inherited
  non-open ShotSetup/loose/dead/restart time; use a test-only counter or equivalent proven
  measure). Run a fast diagnostic first printing old and new maxima against the 8 seeds. **If the
  open-play-only maximum is >30, STOP and return for an owner decision; do not raise the bound.**
  No production liveness change.

## 5. M5 — legacy identity evidence

Add independently derived frozen decision-RNG SHAs for the 8 legacy-reference S3C seeds from
`a777521`/`074760c` (not from the re-anchored default run), assert them in
`s7b_legacy_reference_identity_matches_a777521`, and record them in
`notes/c1a-slice-streams.json` (`s7b.legacy_reference_frozen`) and the verification note.

## 6. M6 — verification profile waiver and recorded exceptions

- **Profile waiver (new, for this fallback):** the literal debug full default suite is not run.
  Accepted substitute: (1) a **complete final-tree release default suite** (all default tests,
  including the six official 200-seed windows and the s4.1R stage-2 holdout, P29/L2, either one
  run or a complete logged split); (2) a final-tree debug subset covering all changed paths and
  the new `debug_assert!` (`engine/src/lib.rs:5367`), with the debug-assert site enumeration and
  no-`cfg(debug)`-behavior-branch argument; (3) every failure recorded; not relabeled as the
  literal debug gate; re-issued if later fixes change the tree. This follows the S7a F6
  precedent; the old S7a waiver is not inherited silently.
- **Base pre-existing failures exception:** `p16::provenance_carries_the_comparability_triple`
  and `p17a::engine_source_fingerprint_covers_all_simulation_sources` are base-`074760c` defects
  (`s7b0c_probe.rs` missing from the fingerprint source lists), not caused by this fallback.
  Record them as pre-existing failures with base provenance and a follow-up outside this slice;
  they are not fallback-caused reds. Golden `gm_canary_seeds` stays expected red (S8b);
  `tools/benchmark-baseline.test.mjs` stays stale until S8b.
- **`--ignored` artifact gates:** prefer running the full `--ignored` suite on the final clean
  committed HEAD with `P124_SOURCE_COMMIT`/`P16_SOURCE_COMMIT`/`P17B_SOURCE_COMMIT` set (then
  remove the artifact dirs before default tests). If runtime/scope makes this infeasible, return
  with exact progress and an enumerated deferral dossier listing every omitted ignored test for a
  coordinator-signed waiver; no unaddressed residual.
- **1001–1200 cap acknowledgement:** the prior `accepted=2` vs cap `0` (seeds 1058/1128) was
  post-hoc registered and the window lost independent confirmation; this acknowledgement is
  conditional on the post-fix rerun, whose new readings must be re-registered (do not inherit
  `accepted=2` if the stream changed).

## 7. M7 — decision record and documentation corrections

- Add in-repo `notes/s7b-protocol-fallback-decision.md` recording: STOP attribution (A16
  G8.1/G8.2/G8.5 actual/G3), the v16.1a `PILOT_DECISION.json` pointer (records `92cfd3e`,
  sha `68b59891…`), fallback authorization/addenda/errata hashes, chosen resolutions (M1–M7),
  commit/rollback map, and explicit non-claims (no mechanism pass/selection/terminal/
  non-inferiority/S6/S8/S9/6.29). Update tasks 6.40.
- STOP-record results-path errata (new file; do not rewrite frozen STOP bytes/results):
  `notes/s7b-v16.1a-pilot-stopped.md` says `notes/probes/s7b-v16-results/pilot-ALL/`; the
  controlling path is `notes/probes/s7b0-v16-results/pilot-ALL/` (records `92cfd3e`, tree
  `c0c62305…`). Record the errata hash in verification/tasks.
- Verification note: rerun and cite the correctly qualified
  `motion::metric::tests::s3c_stream_fingerprint_guard` on the final tree (non-zero tests);
  replace the 0-test PASS entry/hash; record final-tree commands/counts/log hashes for every
  claimed PASS; update JSON/note/tasks for all fixes and re-anchors; archive key final logs
  in-repo where feasible (or record reproducible commands and hashes).

## 8. Boundaries and sign-off

All prior boundaries remain: engine-only/no viewer; no S6/S8/S9/6.29; no mechanism/selection/
terminal/non-inferiority; no physical threshold/seed/window change; no golden acceptance/
`MODEL_VERSION`/L1/benchmark; no push; local commits only. The fallback remains not delivered
until M1–M7 are closed, full re-verification is completed, and an independent review ACCEPTs.

Coordinator (session code-40), under the user's 2026-12-14 standing delegation, 2026-12-14.
