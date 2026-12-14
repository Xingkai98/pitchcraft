# S7b v16 owner scope addendum — G8.5 r1→r2 gate reference (owner-delegated)

Status: **SIGNED** (owner-delegated coordinator signature).
Base: `684bc76`. Freeze commit: `371ea98`.
Reference: `notes/s7b-v16-owner-scope-fallback.md`
(`OWNER_SCOPE_FALLBACK_V16_SHA256=245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f`).
Signature: coordinator (session code-40), 2026-12-14.

Authority: the user's standing instruction of 2026-12-14 delegates subsequent option decisions
to the coordinator, provided 2–3 independent zero-context subagents give opinions and the
coordinator then decides. This addendum is signed under that same delegation. It does not claim
that the user personally reviewed this text. If the delegation is revoked, this artifact is
unsigned/default and S7b remains STOPPED.

1. Correction. The signed owner artifact's item 1 authorized the r1 G8.5 no-S1 relative gate
   (`max_abs_y <= max_abs_y_no_s1 + 0.165`). The r1 mechanism/probe confirmations found that the
   no-S1 reference cannot isolate the carrier S1 layer within 0.165; r2 withdrew that relative
   STOP and the no-S1 shadow. The r2 design instead uses hard `max_abs_y<=0.60` on the actual
   and the carrier-only reference, with `max_abs_y_no_sep<=0.30` and the 0.165 reading
   report-only, and hard G8.4 carrier/total layers (carrier aggregate `<=0.10`, total
   `|sep_push_y|<=0.80`, carrier-layer joint).
2. Scope. This is a gate-reference/instrumentation correction within the same bounded v16.1
   one-iteration M1 mechanism revision. No physical threshold changed
   (`0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE` and the L1 bands unchanged;
   `0.60/0.80/0.10/0.165` retain the r2 values and roles); no candidate mechanism, arm, K_i
   law, window, or power contract changed; no v15.1/v12 frozen byte changed.
3. Authorization. The owner-delegated authorization in the signed artifact remains in force for
   the r2 design and the freeze commit `371ea98`. The S7b-protocol-only fallback, its acceptance
   criteria, the one-iteration cap, the S6 boundary, the no-S7a-only-descope/no-S6-work limits,
   and the power/sensitivity acceptance are unchanged. Unsigned/absent/default ⇒ S7b remains
   STOPPED: no design freeze, no probe freeze, no pilot seed, no calibration.

Signed: coordinator (session code-40), 2026-12-14.
