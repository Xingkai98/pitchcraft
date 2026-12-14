# S7b v16 owner scope + fallback + sensitivity sign-off (owner-delegated)

Status: **SIGNED** (owner-delegated coordinator signature)
Base: `684bc76`.
Design: `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r2.md`
(hash recorded in the design-freeze signoff).
Signature: coordinator (session code-40), 2026-12-14.

Authority: the user's standing instruction of 2026-12-14 delegates all subsequent option
decisions to the coordinator, provided 2–3 independent zero-context subagents give opinions and
the coordinator then decides. This artifact is signed under that delegation after three v16
opinions (process, probe/pilot, mechanism/gates) and three v16.1 confirmation reviews. It does not
claim that the user personally reviewed this text. The same delegation pattern was used for the
S6 v4 coordinator signature under the user's 2026-12-10 `/goal` grant. If the user revokes the
delegation, this artifact is unsigned/default and S7b remains STOPPED.

1. Scope. The owner authorizes the bounded v16.1 one-iteration M1 mechanism revision on the S7b
   line: M1 two-phase align (all turns at speed<=V_EPS), K_i/C_TRACK re-derivation, G8.5 relative
   gate with 0.60 instrumentation guards, G8.4 carrier-layer joint/signed report-only layers, G3
   pooled with exact entry/exhaustion, S1 actual/predicted/raw t*/horizon, seven-arm
   collection-first pilot + forced control, new windows/ids, and the staged order. No S7a-only
   descope. No viewer work. No sync/archive. No S6 claim.
2. S6 boundary. S6 remains STOPPED; S6 save-caught fields (save_x/save_y/save_t/P_end/epoch/
   first-anchor) are out of scope. S8a is blocked by S6; S8b/S9b by S6+6.29; 6.29 is blocked by
   S6 and S7 (errata §2.4). Proceeding on S7b while S6 is STOPPED is authorized by this signed
   artifact, consistent with the tasks 6.31 v4 sub-bullet (S6 保持 STOPPED；先推进 S7 非 save
   依赖部分); it does not lift the S6 freeze or unblock S8/S9/6.29. No parking S7b for S6.
3. One iteration. Exactly one M1 mechanism iteration; no v16.2; no post-seed tuning; M1-damp,
   M1-C, M1-cap, M1-sweep are non-selectable; A16→C16 fixed order; B16 non-selectable.
4. Fallback. If A16/v16.1 fails any hard gate, the run STOPs. The owner pre-authorizes the
   S7b-protocol-only fallback: deliver the S7b protocol / continuous-time ShotSetup /
   shot_expiry_flush / expiry tail / P29/p16 behavior re-anchor; keep ShotSetupMode::Off as the
   production default; use the two-commit rollback unit a777521/5ee42ee; document the mechanism
   STOP as future work. Protocol-only acceptance: S7b-0a identity/default-stream and protocol
   tests green; no mechanism-pass, selection, terminal, non-inferiority, or S6/S8/S9/6.29 claim;
   the STOP and its attribution are recorded in tasks 6.40 and the stage decision record. The
   fallback is not a mechanism pass. If this artifact is unsigned/default, the fallback is not
   authorized and S7b remains STOPPED.
5. Power/sensitivity. The owner accepts the 200-seed terminal at a 3·SE threshold
   (threshold_i=max(0.020, ceil_to_0.001(3*SE_i))), with ≈50 % power at the signed threshold,
   80 % power only at ≈3.84·SE (roughly 325 seeds would be needed for 80 % at the threshold on
   high-variance metrics), and family-wise null false-failure 0.024 (v12 §11.2 bootstrap; the
   11-metric independent normal approximation is ≈0.0147 and is diagnostic only). Pass = failure
   to reject, never non-inferiority or “no degradation”. No 600-seed fallback, no 0.02 run. The
   coordinator is delegated to sign the fresh 3·SE threshold table and sensitivity loss before
   selection. If the owner requires powered non-inferiority, this terminal is not used; options
   are a new prereg with a larger terminal or the protocol-only fallback.
6. Default. Unsigned, absent, or default => S7b remains STOPPED: no design freeze, no probe
   freeze, no pilot seed, no calibration.
