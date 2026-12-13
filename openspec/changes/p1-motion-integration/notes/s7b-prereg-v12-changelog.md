# S7b prereg v11 → v12 changelog (draft, not frozen; final consistency)

> Status: **DRAFT v12 — NOT FROZEN; final consistency revision.** Companion to
> `/tmp/s7b-prereg-v12.md`. v11 process was **FREEZE-READY** and v11 probe was **PROBE-READY**;
> the v11 gate-physics re-review left one must-fix and two small items. v12 changes only those
> three gate-physics/doc items; process/probe structure is unchanged. No repo change, no seed.
>
> v12 file: `/tmp/s7b-prereg-v12.md`, sha256
> `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d`, 1187 lines.
> v11 file: `/tmp/s7b-prereg-v11.md`, sha256
> `da0b547d48c06c793a501986fad360c116a95f7fab1f2a938ccc1c037bf794a7`, 1173 lines (superseded).
>
> Engine/probe branch base/rollback: `a7775211d65ee4d904fc9ca3d043b4ac1006aa70`.
> Records/prereg/opinions base: `494eedc`. S7b-0 artifacts at `494eedc`: report
> `c4197a1e…5b00769`, manifest `39c4a7b9…be9dda`, addendum `61d959a4…ba190a9`, STOP note
> `ce53951c…8a6aa8`; pre-errata `1be2c3f` report `f7c86237…41431f02`.

## 1. Three fixes

| # | v11 | v12 |
|---|---|---|
| 1 | Gate-1 steady rule `actual_dx_attack >= -0.05` (raw) | **Nominal-relative** `actual_dx_attack - sep_dx_internal >= -0.05`, matching the transient rule's basis and avoiding legitimate-separation false fails. v12 does not use the raw stricter rule; if a future revision does, it must explicitly declare it an intentional stricter control and carry the self-test. Self-test: `sep_dx_internal=-0.10`, `actual_dx=-0.08` => diff 0.02 green under v12; raw `actual_dx>=-0.05` would make it red. |
| 2 | Zero-separation/target-shrink fixture implied shrink without nonzero `s` | `prioritized_budget_delta` only shrinks when separation correction `s` is nonzero, so the v11 fixture was unsatisfiable. v12 mandates **method (a)**: direct synthetic `prioritized_budget_delta(target_part, s, budget)` unit test with nonzero `s`, then feed the target deficit into an early substep of a full 5-substep segment fixture; or **method (b)**: construct opposing pair pushes with nonzero per-pair `s` so the net separation endpoint is zero but shrink triggers. Both assert `sep_dx_internal == actual_dx-planned_dx` and `abs(sep_dx_internal) <= EPS`; deleting the reallocation field is red. A pure zero-separation/no-`s` fixture is invalid. |
| 3 | Doc pointer said §15.6 (v11 has no such subsection) | Pointer corrected to **§15 stop-line 6**; content (`sep_dx_internal=null`) is unchanged/correct. |

## 2. What did not change

- Gate-2 two-sided budget `abs(sep_dx_internal) <= 0.80`; gate-2(b) endpoint consistency.
- Gate-4 `backward_push_sum`/reference-entry deficit tolerance and distance check; net/forward
  reporting.
- Gate-8 R1 raw-actual 0.10/0.30; 0.5 s swept interval; pre-share contact; 0.5-share rule.
- Gate-3 high-start/p99=1.052; thin-margin STOP risk.
- All process/staged-freeze structure and probe structure/schema (v11 PASS carried).
- O1-D4 0.5-share wording.

## 3. Recomputed 379d9ca readings (unchanged; no selection)

| reading | A′ | C′ | B′ |
|---|---|---|---|
| drives / movement decisions | 459 / 2114 | 427 / 2374 | 465 / 2501 |
| G1 run-sum / last-u_post<0 | 0 / 6 | 0 / 11 | 0 / 1 |
| G2 `sep_dx_internal` / endpoint diagnostic | ND | ND | ND |
| G2 raw actual-planned max (diagnostic) | 1.372 | 0 | 1.801 |
| G3 clean n/median/p10/p99 | 1022/1.000/0.911/1.047 | 1216/1.000/0.947/1.041 | 1967/0.741/0.697/0.882 |
| G4 old-R16 / v12 R_drive | 7 / ND | 2 / ND | 27 / ND |
| G5a P5a pass/checked | 227/265 | 220/264 | 216/277 |
| G5b P5b pass/checked | 194/194 | 163/163 | 188/188 |
| G8 R1_total | ND | ND | ND |
| G8 pre-share natural contacts | 266 | 253 | 226 |
| G8 pre-projection pred_y lateral max (diagnostic) | 2.031 | 1.961 | 0.794 |

Available readings still fail A′/C′ on G1 last-u_post and G5a; G2/G4/G8 ND. v12 does not select
from this table; fresh probe must re-measure; fresh failure => STOP. Gate-3 thin margins remain
STOP risks.

## 4. Review scope

Only the **gate-physics lens** re-reviews the three items above. Process/probe v11 PASS is
carried; no re-run unless v12 changed their structure (it did not).

## 5. Open decisions (gate lens: V12-D2–D4)

- V12-D1 selection unchanged; V12-D2 gate-1 nominal-relative steady + transient; V12-D3
  `sep_dx_internal`/endpoint split + gate-2 two-sided + enforceable fixture; V12-D4 gate-8
  R1/0.5 s swept/pre-share/0.5 rule; V12-D5 terminal/power unchanged.

## 6. Verification performed for this changelog (read-only)

- Read v11/v10, v5, S7b-0 errata/STOP note at 494eedc, 379d9ca logs, baseline counts, engine
  constants, legacy `sweep_pair_lateral`/12 %/0.5.
- Confirmed the v11 fixture was unsatisfiable without nonzero `s`; specified methods (a)/(b).
- Recomputed/relabeled gate-1 steady self-test (`sep_dx_internal=-0.10`, `actual_dx=-0.08`).
- No repo edits, no cargo test/seed. Deliverables are /tmp only.

## 7. Residual notes

- v12 is a consistency revision; it does not make the 379d9ca prototype pass. G1 last-u_post and
  G5a fail on available readings; G2/G4/G8 ND. Fresh probe is the measurement; fresh failure is
  STOP.
- Gate-1 steady is nominal-relative; a future raw stricter rule is not authorized without an
  explicit declaration and self-test.
- The shrink fixture must use nonzero `s` (direct unit test or opposing pair pushes); a pure
  zero-separation fixture is invalid.
- This file is a draft and must not be cited as frozen.
