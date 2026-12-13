# S7b-0 analysis addendum (post-first-seed clarifications, 2026-12-14)

> Status: **POST-SEED DEVIATION RECORD — not frozen v5 gate definitions.** Thresholds, bands,
> seed set/window, candidate parameters and the selection rule are unchanged, but A2/A3 change
> **which decisions are scored**（gate populations）after seeds; those are gate-definition
> deviations under prereg §2.3, not mere analysis definitions. The frozen manifest
> `s7b0-MANIFEST.md` (commit 88ba3b5) remains the pre-seed record. The authoritative correction
> record is `s7b0-report.md` §0 ERRATA and `notes/s7b0-stopped.md`；where this addendum conflicts
> with them, the ERRATA/STOP note governs.

## A1. Attack-direction sign

`actual_dx`, `planned_dx`, and `ss` are measured **along the attack direction**
(`dir=+1` home, `dir=-1` away), because away teams attack toward −x. The raw signed x deltas
remain in the JSON. This affects gates 1–3 sign only, not any magnitude or threshold.

## A2. Immediate entries vs drive arrival-offset (gate 5)

`EnterShotWindow` creates a shot setup that is already inside the sampled target distance and
enters without a drive movement decision (entry decision 1, zero movement decisions). These
are the anti-vacuity **immediate-entry** class. Gate 5's band
`[target_dist − 2.5, target_dist + ENTRY_TOL + 0.05]` presumes at least one drive step, so this
addendum（introduced post-seed at `379d9ca`）changed the executed population to “non-exhaustion
entries with ≥1 movement decision”. **This is not the frozen gate-5 population**: literally,
non-exhaustion immediate entries are included and fail — A 162/451, C 138/377（ERRATA E1）。
Immediate entries are reported separately with their offsets; no threshold is changed.

## A3. Gate-3 steady-state population

Gate 3 is the steady-state gate. In addition to the prereg's rule (always exclude the drive's
first 0.5 s; cap-reaching drives exclude pre-cap decisions; never-cap drives use decisions
after 0.5 s), this addendum（introduced post-seed at `f89234c`）excluded the **final
approach/braking decisions** using the same last-approach definition as gate 1:
`rem <= 2*ARRIVE_RADIUS_M + ENTRY_TOL`. **This is a post-seed gate-population change**: the v5
changelog §2 explicitly rejected adding a last-approach exclusion to the gate-3 population
[P1: `notes/s7b-prereg-changelog.md` §2]. Literal frozen gate 3 fails A/C：
**A n=1482, p10 0.425402; C n=1334, p10 0.449055**（ERRATA E1）。Braking is not steady state,
and including it makes `p10>=0.90` unreachable for a braking candidate — this is a v5 gate
defect to be corrected **a priori in v6**, not retrofitted after seeds. The exclusion applies
identically to A/C/B and does not alter `median/p10/p99` thresholds or the ≥10-sample floor.

## A4. Mask-ON semantics

Calibration **actually recorded** the post-commit actual-y operator
(`lateral_signed = actual_y − planned_step_end_y`; nominal endpoint y = decision-start y) on the
fixed 2.5 m/precision=true proxy: 20-seed max per-decision **1.448185374 m** > 0.10; max
cumulative/end-drift **4.167816593 m** > 0.30 [P1: `raw/calibration_PROXY_401_420.json` gate8].
**This is not the manifest-R1 `predicted_pos.y − nominal_y` operator**（ERRATA E4）。The
**1.374 / 3.94** values previously stated here are **stale first-path readings** from the
superseded all-active operator (`git show 379d9ca:.../raw/calibration_PROXY_401_420.json`:
1.374111598 / 3.939536862). The frozen predicted operator was never recorded, so mask ON is a
prototype intervention, not a strict v5 calibration result. ON is implemented as a **post-hoc
carrier coordinate restore** at the decision end: x = nominal integrated x, y = decision-start
y, lateral velocity = 0; OFF keeps the post-separation committed endpoint. This is **not legacy
swept-light**（which still applies endpoint separation）; it creates same-team endpoint margins
of −1.05 m and makes gate 8 structurally 0/0（ERRATA E3）。The no-mask raw operator remains in
the calibration artifacts.

## A5. Anti-vacuity reading

- **Per seed**: ≥1 drive sequence and ≥5 drive decisions.
- **Per candidate window**: ≥10 % of drives with `rem>20 m`, ≥1 OpenPlay-started drive, ≥1
  pass_caught-not-in-range drive, ≥1 immediate entry.
The prereg authorizes the deterministic 401–440 extension **only if anti-vacuity fails**.
Anti-vacuity **passed** at 401–420 for A/B/C (rem>20 m shares 0.179012 / 0.217391 / 0.245575;
all diversity classes present), so the 401–440 runs are **non-preregistered/report-only** and
are **not gate readings**（ERRATA E5）。Diversity classes are window-level (a single seed cannot
contain every class); no gate is shrunk.

## A6. Local separation invariant reporting

The prototype uses the full legacy beat mover planning/separation commit
(`commit_beat_positions_ex`) around the carrier's nominal integration, and then（mask ON）
restores carrier y to the decision-start y. Local separation is therefore reported as:
separation projection pushes and `constraint_infeasible` deltas from `SeparationTally`, plus
the minimum same-team endpoint margin after the final carrier position. **The coordinate
restore bypasses endpoint separation**: masked candidate runs report min_margin −1.053513 m (A),
−1.063469 m (C), −1.053513 m (B), versus −0.0 m in the mask-OFF calibration. This is **not
legacy swept-light**（legacy still applies endpoint separation）and it makes gate 8 structurally
0/0（ERRATA E3）。These are report-only in S7b-0 (the prereg's A-window
`proj=0/sep_inf=0/min>-1e-9` gates are S7b-engine re-anchor scope); the negative margin is a
**mask-design defect**, not an accepted legacy behavior.
