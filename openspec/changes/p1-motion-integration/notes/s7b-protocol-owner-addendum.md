# S7b-protocol-only fallback — owner-delegated addendum on Off semantics and acceptance

Date: 2026-12-14. Status: **coordinator-signed under the user's 2026-12-14 standing delegation**
(`notes/s7b-v16-owner-scope-fallback.md:9-15`) after **two independent zero-context opinions**
with distinct lenses (owner-intent/process; engineering-behavior/audit). Full opinion texts are
external session artifacts (本仓内不可自证); their conclusions and all cited numbers are backed by
in-repo files below. This addendum does **not** edit the signed original artifact
(`OWNER_SCOPE_FALLBACK_V16_SHA256=245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f`)
or any frozen r2 bytes. It resolves the pre-authorized fallback's internal tension and records the
resolution before any engine implementation. It does not claim that the user personally reviewed
this text. If the delegation is revoked, this addendum is unsigned/default and S7b remains STOPPED.

The v16.1 mechanism STOP is recorded in `notes/s7b-v16.1a-pilot-stopped.md` (records branch commit
`92cfd3e`): A16 failed G8.1/G8.2/G8.5 actual/G3; no v16.2 mechanism iteration. This addendum
concerns only the pre-authorized **S7b-protocol-only fallback**.

## 1. Interpretation: two axes, continuous protocol shipped

The owner artifact requires both "deliver the S7b protocol / continuous-time ShotSetup /
`shot_expiry_flush` / expiry tail / P29/p16 behavior re-anchor" and "keep `ShotSetupMode::Off` as
the production default". In current mainline code, `Off` literally selects the legacy 2 Hz
ShotSetup arm (no-dt beats), which cannot satisfy the S7 completion invariant (all production
beats carry `dt`, `legacy_beats==0`, `shot_window_beats>0`). The two clauses can only both hold on
two separate axes:

- **Mechanism/probe axis (unchanged):** `ShotSetupMode::Off` remains the production default and
  means **no M1/A16/C16/B16 injection**; `Probe` remains test-only (set only by the
  `#[cfg(all(test))]` probe module); the probe/S1 modules, hooks, `carrier_precision`/
  `swept_light` defaults, and candidate parameters are untouched.
- **Protocol-execution axis (new, private):** a separate private execution selector
  (`ShotSetupProtocol { Continuous, LegacyReference }` or equivalent) defaults to **Continuous**
  in the shipped production path. `LegacyReference` is reachable only from test/reference code and
  preserves the `a777521` legacy execution bit-for-bit for the identity proof. No public API or
  serialization change.

Thus "keep `Off` as the production default" is read as "no mechanism in production", not
"preserve the legacy timing that S7b exists to remove". The literal alternative (Off = legacy
default, protocol only behind a test/opt-in mode) is rejected: it would not ship the S7b protocol
on the default stream, would leave the S7 completion invariant false on the shipped stream, and
would reduce the signed deliverable to dead code. If the owner later rejects this interpretation,
implementation stops and the acceptance must be re-scoped by the owner.

## 2. Acceptance re-scope

The phrase "S7b-0a identity/default-stream ... green" is replaced by the conjunction of two
independently executable, non-vacuous proofs:

1. **Legacy-reference identity (i).** Under the explicit `LegacyReference` mode, the frozen
   `a777521` sample (8 S3C seeds at 5400 s + seed42/300 s + seed401/5400 s: event counts, stream
   SHA, decision-RNG SHA) and the old `Off` fixture (`dt=None`, shared-segment calls 0,
   `S7B0A_BASE_SHOT_OFF_FP`) remain bit-identical. The existing dedicated a777521 constants are
   preserved under explicit legacy-reference names before any S3C re-anchor; the identity test
   must use its own legacy harness/cache, not the re-anchored default pins.
2. **New default-stream protocol pin (ii).** Under the shipped default (no test-only injection),
   the same sample satisfies the S7 completion invariant: all production beats carry `dt`,
   `n_missing_dt==0`, `legacy_beats==0`, `shot_window_beats>0`, plus
   `beat_dt_matches_next_segment`, `production_emit_segment_never_none_in_segment_mode`,
   `l2_all_beats_have_dt`/`l2_cross_event_invariants` (`n_legacy_beats==0`), p16
   `legacy_d_beats_skipped==0` and `from == 同 t 快照` (including ShotSetup D beats), the P29 four
   life-cycle tests on the continuous path, the expiry-tail lifecycle, zero-RNG commit phase, and
   decision-RNG order preservation.

The default pin must fail if the default falls back to legacy; the legacy identity must fail if
the reference mode runs the continuous path. New hashes/counts go into
`notes/c1a-slice-streams.json` (`s7b` entry; keep `s7a`) and `notes/s7b-verification.md`; the
historical S7b-0a verification remains valid for its commit.

**Test dispositions authorized:** `s7b0a_identity_default_build_event_stream_matches_a777521`,
`s7b0a_identity_shot_setup_off_and_probe_differentiation`,
`s7b0a_source_identity_default_build`, and `s7b0a_stripped_source_hash_recorded` may be renamed/
re-scoped to the two proofs above; the other `s7b0a_*` tests stay green; the old expected `Off`
behavior is never silently changed — it moves to the explicit reference mode. The production
source-scan guards (`shot_setup_mode: ShotSetupMode::Off` literal; no production
`.shot_setup_mode = ShotSetupMode`; zero-RNG scans) remain; the stripped-source hash changes and
is re-recorded as supplementary evidence only.

## 3. Target policy

The continuous protocol uses **legacy-equivalent decision arithmetic**: a 2.5 m/decision drive
target (`CARRIER_SPEED_MS=5.0 × DECISION_DT=0.5`) and static window targets at the current point;
the carrier is driven only by `main`; ball pre-write/save/restore and `plan_mover_targets`
(excluding the carrier) follow the S7b-0a shared-segment semantics. No A/C/B/M1 candidate counts,
parameters, separation logic, or probe candidate is used. The mechanism STOP remains future work.

## 4. Behavior re-anchor

S7b is an independent behavior re-anchor. S3C/A/L2/adjacent/shot-distribution/P29/p16/p124 pins
may change only in the separate **re-anchor commit**, with old/new values, exact commands/readings,
and a committed verification record; no silent pin raise. The A five-window hard gates must still
pass (`proj=0`, `sep_inf=0`, `min>-1e-9`, physical d>=2.2 m, accepted cap not silently raised); any
accepted-over-cap reading is post-hoc registered. The non-ShotSetup prefix to the first ShotSetup
must remain byte-identical where the design requires it, and post-divergence is explained, not
masked. The 401–600 shot distribution is report-only/non-degradation, not a selection gate. Golden
stays expected red (S8b); no new L1 baseline/ratchet/benchmark, no golden v12, no `MODEL_VERSION`
bump, no `ACCEPT_GOLDEN`.

## 5. Scope and boundaries

- **Engine-only.** No viewer strict-`beat.dt`/wiring/`?v=` changes; S7b-viewer remains separate
  (owner artifact "No viewer work"; r2 §1.3). No S6 save-caught fields or S6 work; S6 remains
  STOPPED; S8a/S8b/S9b/6.29 remain blocked; no sync/archive; no `interpretation.js` change.
- **No mechanism claim.** The fallback is not a mechanism pass, candidate selection, terminal, or
  non-inferiority claim. No v16.2 mechanism iteration; no post-seed tuning; no silent C16 upgrade;
  no S7a-only descope.
- **No physical change.** No threshold/band/cap/seed/window/constant change
  (`0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE`, L1 bands, G1–G8.6 untouched).
- **Base/rollback.** Implement from mainline `074760c` (or `5ee42ee` for a probe-free engine base);
  do not base on the v16.1 probe-freeze worktree or import the v16.1 probe module/harness. The
  owner rollback pair is `a777521`/`5ee42ee`; the fallback's own change unit is two atomic commits
  (continuous protocol + re-anchor), and reverting both returns to the S7a/S7b-0a state with S7a
  intact. Local commits only; no push.
- **Records.** Integrate the STOP record `92cfd3e` as docs; update tasks 6.40 and the stage
  decision record; add `notes/s7b-verification.md`; add the `s7b` entry to
  `notes/c1a-slice-streams.json`; record this addendum's hash.

## 6. Verification

Before the fallback can be called delivered: the protocol commit and re-anchor commit pass the S7
acceptance command blocks; the full default suite is run (only the golden expected red) and every
failure is recorded; the heavy release split (P29/L2/A windows) is run and logged; independent
code reviews pass per CLAUDE.md §3; all counters/identity proofs above are recorded. The S7b-0a
full-suite gap is not repeated silently.

## 7. Invalidation

Missing opinion/hash/signature, any mechanism/candidate/physical-gate change, any claim expansion,
or any viewer/S6 work invalidates this addendum and the fallback. Unsigned/default means S7b
remains STOPPED.

## Sign-off

Coordinator (session code-40), under the user's 2026-12-14 standing delegation, 2026-12-14.
Original owner artifact hash unchanged: `245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f`.
