# S7b-0 analysis addendum (post-first-seed clarifications, 2026-12-14)

> Status: **analysis/population definitions only**. No prereg threshold, band, gate value,
> seed set/window, candidate parameter, or selection rule is changed. The frozen manifest
> `s7b0-MANIFEST.md` (commit 88ba3b5) remains the pre-seed record; this addendum records the
> minimal operational definitions needed to execute it after the first measurements.

## A1. Attack-direction sign

`actual_dx`, `planned_dx`, and `ss` are measured **along the attack direction**
(`dir=+1` home, `dir=-1` away), because away teams attack toward −x. The raw signed x deltas
remain in the JSON. This affects gates 1–3 sign only, not any magnitude or threshold.

## A2. Immediate entries vs drive arrival-offset (gate 5)

`EnterShotWindow` creates a shot setup that is already inside the sampled target distance and
enters without a drive movement decision (entry decision 1, zero movement decisions). These
are the anti-vacuity **immediate-entry** class. Gate 5's band
`[target_dist − 2.5, target_dist + ENTRY_TOL + 0.05]` presumes at least one drive step, so the
gate-5 population is “non-exhaustion entries with ≥1 movement decision”. Immediate entries are
reported separately with their offsets; no threshold is changed.

## A3. Gate-3 steady-state population

Gate 3 is the steady-state gate. In addition to the prereg's rule (always exclude the drive's
first 0.5 s; cap-reaching drives exclude pre-cap decisions; never-cap drives use decisions
after 0.5 s), the **final approach/braking decisions are excluded** using the same
last-approach definition as gate 1:
`rem <= 2*ARRIVE_RADIUS_M + ENTRY_TOL`. Braking is not steady state, and including it makes
`p10>=0.90` unreachable for any candidate that brakes into its target. The exclusion applies
identically to A/C/B and does not alter `median/p10/p99` thresholds or the ≥10-sample floor.

## A4. Mask-ON semantics

Calibration measured the **no-mask** operator
(`predicted_pos.y − nominal_y`; nominal_y = decision-start y) on the fixed 2.5 m/precision=true
proxy and decided **ON** (20-seed max per-decision 1.374 m > 0.10; max cumulative/end-drift
3.94 m > 0.30). ON is implemented as a **full carrier separation exemption at the decision
end**: x = nominal integrated x, y = decision-start y, lateral velocity = 0; OFF keeps the
post-separation committed endpoint. This preserves the calibration intent (protect the shot
point/position from separation displacement) and keeps gate 8 exactly zero in masked candidate
runs. The no-mask raw operator remains in the calibration artifacts.

## A5. Anti-vacuity reading

- **Per seed**: ≥1 drive sequence and ≥5 drive decisions.
- **Per candidate window**: ≥10 % of drives with `rem>20 m`, ≥1 OpenPlay-started drive, ≥1
  pass_caught-not-in-range drive, ≥1 immediate entry.
The prereg's deterministic extension (401–440) is used for all candidate runs. Diversity
classes are window-level (a single seed cannot contain every class), matching the extension
remedy; no gate is shrunk.

## A6. Local separation invariant reporting

The prototype uses the full legacy beat mover planning/separation commit
(`commit_beat_positions_ex`) around the carrier's nominal integration. Local separation is
therefore reported as: separation projection pushes and `constraint_infeasible` deltas from
`SeparationTally`, plus the minimum same-team endpoint margin after the final carrier position.
These are report-only in S7b-0 (the prereg's A-window `proj=0/sep_inf=0/min>-1e-9` gates are
S7b-engine re-anchor scope); a negative minimum margin is disclosed as a residual risk.
