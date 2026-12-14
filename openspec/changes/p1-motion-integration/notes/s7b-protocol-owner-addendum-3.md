# S7b-protocol-only fallback — owner ruling addendum 3: M1 budget fix scope (Option a)

Date: 2026-12-14. Status: **coordinator-signed under the user's 2026-12-14 standing delegation**
after two independent zero-context opinions (identity/acceptance integrity; production
physics/engineering), whose conclusions are recorded here. Full opinion texts are external session
artifacts (本仓内不可自证). This addendum does not edit the original owner artifact
(`OWNER_SCOPE_FALLBACK_V16_SHA256=245eb806…5c29f`), addendum 1 (`95d90e1d…09d52`), addendum 2
(`4aa86773…acc9e2`), frozen prereg bytes, or frozen legacy-reference constants. It does not
claim that the user personally reviewed this text. If the delegation is revoked, this addendum is
unsigned/default and S7b remains STOPPED.

## 1. Context and STOP evidence

The addendum 2 §2 M1 pre-check STOPped because the unconditional shared-solver fix changes the
frozen legacy-reference `a777521` sample (seed 1 stream SHA `2f751470…` → `635448e6…`; the old
legacy path also hits the pre-existing commit-infeasible budget bug at 5400 s) while it fixes the
default production invariant (`substep_budget_never_exceeds_amax`: seed2 `max_dv` 0.861238 →
0.800000, `max_dv_clean=0.800000`, `boundary_infeasible>0`). The candidate patch was reverted;
worktree at `97e8eea` (M5 done).

## 2. Ruling: Option (a)

1. **Production fix scope.** The M1 fix in `engine/src/motion.rs` enforces the existing D4.4 hard
   commit budget (`|Δv_total| <= A_MAX*dt`): on the commit path, when the commit boundary is
   `constraint_infeasible`, commit `boundary.vel_cleared`, and apply
   `limit_velocity_delta(..., vel_before[id], A_MAX*dt)` when
   `wall_cleared[id] || boundary.constraint_infeasible`. No constant/threshold/band/cap/seed/
   window/`A_MAX`/`SIM_DT` change. It applies to **all production/default execution paths** under
   `ShotSetupProtocol::Continuous`: OpenPlay actual integration, Highlight/Loose/DeadBall/
   RestartPrep continuous integration, continuous ShotSetup drive/window/entry, expiry-tail
   segments, and production preview/shadow/planning paths that emulate production integration
   (highlight lookahead, decision shadow, highlight-spill shadow). **No production/default path
   may commit a velocity above `A_MAX*dt` through the commit-infeasible branch.**
2. **Legacy-reference opt-out.** The pre-M1 commit arithmetic is retained **only** as an explicit
   reference/test opt-out for the test/reference-only `ShotSetupProtocol::LegacyReference` mode
   (and, under `#[cfg(all(test))]`, the test-only `Probe` path so probe evidence stays
   bit-reproducible). It is selectable only in test builds; non-test builds compile only the
   enforced policy. This is the explicitly authorized documented opt-out; it is not a silent
   bifurcation. `LegacyReference` bit-identity is an execution-compatibility anchor, not a claim
   that the legacy path satisfies A_MAX; the production default is the path that satisfies D4.4.
3. **Implementation shape.** Use a private policy enum in `motion.rs` (e.g.,
   `CommitAmaxPolicy::{Enforce, LegacyReferenceOptOut}`) and a crate-private policy-aware solver
   entry point. Derive the policy in `lib.rs` from `MatchState.shot_setup_protocol` (test-only
   Probe also opt-out under `#[cfg(all(test))]`) and pass it explicitly at every production
   integration call site. Do not add a public field/signature change to `SolverSegmentFlags`, do
   not add fields to `MotionState` or a new persisted `MatchState` field, do not add an ambient
   thread-local/match cache, and do not change event JSON/serialization. Keep the existing
   `boundary_infeasible_count` increment and report fields unchanged.
4. **Guards.** Keep and extend the source-scan guards: `ShotSetupMode::Off` mechanism default,
   `Continuous` execution default, no production assignment of `LegacyReference`, non-test builds
   cannot select/compile the opt-out, and production solver call sites use the policy-aware entry
   and enforce the budget in both `wall_cleared` and commit-infeasible cases. Probe/S1 modules,
   hooks, defaults, and candidate parameters remain untouched; Probe is not exempt from D4.4
   (fixture deltas solely from the shared fix are recorded as test-only re-anchors; any
   mechanism/gate/candidate change is STOP).

## 3. Identity and default proofs

- **Legacy identity:** `S3C_LEGACY_REF_*`, `S3C_LEGACY_REF_RNG_SHA256` (M5), `S7B0A_LEGACY_REF_*`,
  and `c1a-slice-streams.json:s7b.legacy_reference_frozen` remain unchanged.
  `s7b_legacy_reference_identity_matches_a777521` must pass exact on the final tree (8 S3C 5400 s
  + seed42/300 s + seed401/5400 s streams/counts/decision-RNG SHAs + old Off fixture), with
  anti-vacuity evidence that the opt-out path is exercised.
- **Default protocol:** the default `Continuous` stream changes again from M1; re-measure and
  re-anchor default pins (`S3C_STREAM_SHA256/COUNTS`, seed42/401 default pins,
  `s7b_default_stream_protocol_pin`, `s3c_stream_fingerprint_guard`, fixtures, JSON, note) in the
  separate re-anchor commit with old→new tables; update `S7B0A_STRIPPED_SOURCE_SHA256` as
  supplementary evidence.
- **Prefix attribution:** re-run `s7b_prefix_and_divergence_attribution`. If any pre-`t_first_setup`
  difference occurs solely because `LegacyReference` retains the documented opt-out, record
  per-seed first-diff `t`, pair, and `Δv` and re-scope only that test-only attribution assertion to
  allow the documented opt-out cause; any other pre-`t_first` drift or any production/default drift
  is STOP. Do not silently edit the assertion.
- **New tests:** a deterministic fixture exercising commit-infeasible with `wall_cleared==false`
  that asserts both policies (Enforce: `vel_cleared` and `|Δv| <= A_MAX*dt`; opt-out: the old
  over-budget commit), and a policy/source guard test (Continuous→Enforce; LegacyReference→opt-out
  in tests; production cannot select the opt-out).

## 4. Re-verification and delivery

M1 lands as a separate clearly attributed fix commit plus re-anchor commit; the fallback change
unit is protocol + motion fix + re-anchor; reverting all returns to base `074760c`/`aeb5408` with
S7a intact. On the final tree, run and record: `substep_budget_never_exceeds_amax` PASS (release
and debug), the exact legacy identity test, the default protocol pin, source/strip guards, all S7
gates, A five-window hard gates (`proj=0`, `sep_inf=0`, `min > -1e-9`, physical `d >= 2.2 m`, caps
not silently raised; re-register 1001–1200 accepted readings after the fix—do not inherit
`accepted=2`), L2, P29/p30, p16, p124, p15, p17b/p18, holdouts, L1 paired report-only, fixtures,
and the addendum 2 §6 verification profile (final-tree complete release default suite + debug
subset covering changed paths and `lib.rs:5367` + `--ignored` gates or enumerated deferral
dossier). Record every failure; only golden expected red plus the recorded base p16/p17a
exceptions remain. Any hard-gate failure is STOP. Delivery requires a fresh independent review
ACCEPT.

## 5. Boundaries and non-claims

All addendum 2 §8 boundaries remain: engine-only/no viewer; no S6/S8/S9/6.29; no mechanism/
selection/terminal/non-inferiority claim; no physical threshold/seed/window change; no golden
acceptance/`MODEL_VERSION`/L1/benchmark; no push; local commits only. The fallback remains not
delivered until all of the above is closed and independently accepted.

Coordinator (session code-40), under the user's 2026-12-14 standing delegation, 2026-12-14.
