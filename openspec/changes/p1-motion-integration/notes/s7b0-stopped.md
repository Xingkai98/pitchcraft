# S7b-0 STOP record（v5, 2026-12-14）

> **STOP upheld for v5. This was not a strict v5 execution.** v5 candidate IDs A/C/B are
> **invalid for strict scoring**; mechanism A remains **viable** under corrected gate physics;
> **v6 is required**. The STOP does **not** prove mechanism infeasibility.
>
> Authority: `notes/s7b-prereg.md` v5（frozen, base `a777521`, commit `a8751f3`）;
> `notes/probes/s7b0/s7b0-MANIFEST.md`（pre-seed freeze, `88ba3b5`）;
> `notes/probes/s7b0/s7b0-report.md` §0 ERRATA（authoritative correction record）。
> Labels: [P1] in-repo path/command/recomputation; [P2] not self-provable in this repo;
> [P3] frozen engineering setting.

## 1. Dates / base / tree

| item | value |
|---|---|
| date | 2026-12-14 |
| base | `S7A_FINAL_SHA = a7775211d65ee4d904fc9ca3d043b4ac1006aa70` |
| prereg freeze commit | `a8751f3`（00:09:56 +0800; header said “CANDIDATE … 仍未冻结”, fixed in the errata commit） |
| pre-seed manifest/harness | `88ba3b5`（00:17:45） |
| first-seed run committed | `379d9ca`（00:24:24; all-active operator） |
| measurement-path change | `598f75a`（00:32:18; carrier-only nominal integration + legacy beat commit） |
| mask + analysis addendum | `f89234c`（00:37:30; A2/A3/A4） |
| final probe artifacts/report | `1be2c3f`（01:15:02） |
| worktree / branch | `/root/code/pitchcraft-s7b` / `s7b/2026-12-14` |
| engine source | `engine/src/lib.rs` byte-identical to `a777521`（sha256 `a0551c73…` both trees）; no engine behavior change |

## 2. What was run

- **Preflight identity PASS**: M A/C=3, B=4; R A/B/C=4; `forced_exhaust=17`
  [P1: `notes/probes/s7b0/logs/preflight.log`].
- **Calibration PROXY 401–420, no mask** on the fixed 2.5 m/precision=true proxy. The first-seed
  all-active measurement (`379d9ca`) was superseded; final artifacts record post-commit actual-y
  deltas 1.448185374 / 4.167816593 ⇒ mask ON [P1: `raw/calibration_PROXY_401_420.json`].
- **Candidates A/C (selectable) and B (negative control), 401–420, mask ON**, final carrier-only
  nominal + legacy beat path [P1: `logs/candidate_{A,C,B}_401_420.log`,
  `raw/candidate_{A,C,B}_401_420.json`].
- **401–440**: non-preregistered/report-only expansion [P1: `logs/candidate_*_401_440.log`].
- **a777521 baseline 401–600 per-seed counts** via a test-only print patch; the source test is
  known-red and its nonzero exit is expected [P1: `baseline/gen_baseline.sh`,
  `baseline/s7a_401_600_counts.json`].
- **20-seed paired metrics**: report-only, underpowered [P1: `raw/paired_candidate_*_401_420.json`].
- **401–600 terminal paired selection gate**: not run (defines only a selected candidate); the
  required `s7b0_401_600_paired_selection_gate` test was **not implemented** in
  `engine/tests/realism.rs`（moot, recorded as not implemented）.

## 3. Literal-vs-addendum gate table（401–420）

| gate | executed probe（post-seed addendum） | literal frozen v5 | corrected-gate recomputation（post-hoc, from logs） |
|---|---|---|---|
| 1 | A FAIL 4; C FAIL 4 | A FAIL 4; C FAIL 4（`heading_err_deg=0`; no velocity exemption in frozen text） | A 0; C 0 with velocity-based reversal bound（all fails have negative inherited `v0`, within `abs(v0)·0.5`） |
| 2 | A FAIL 6; C PASS | A FAIL 6; C PASS（no last-approach exemption） | A 0; C 0 with last-approach exclusion（all 6 A fails have `rem < 0.44 m`） |
| 3 | A PASS n=1215 p10 0.962416; C PASS n=1117 p10 0.947678 | **A FAIL n=1482 p10 0.425402; C FAIL n=1334 p10 0.449055**（no braking exclusion） | addendum braking exclusion is physically motivated but must be frozen **a priori** in v6 |
| 4 | A FAIL 4; C FAIL 3（probe `exhausted=ticks==0`） | A 0; C 0 under §2.3 gate 7 priority（`ticks==0 && !entry_by_distance`; all 4 A / 3 C are entry-by-distance） | B still 25 under the same corrected flag（negative control） |
| 5 | A PASS 253/253; C PASS 199/199 | **A FAIL 162/451; C FAIL 138/377**（all immediate entries included; offsets down to −22.77 m） | addendum immediate-entry definition must be frozen **a priori** in v6 |
| 6 | PASS（M/R identity） | PASS | PASS |
| 8 | PASS 0/0（**vacuous**: mask forces `lateral_signed=0`） | not strictly measured（frozen `predicted_pos.y−nominal_y` operator never recorded） | mask is not legacy swept-light; redesign in v6 |
| anti-vacuity | PASS（A/B/C rem>20 m share 0.179012 / 0.217391 / 0.245575; all classes） | PASS | ⇒ 401–440 was **not** an authorized expansion |
| B negative control | gate 3 FAIL median 0.740843 / p10 0.734282 / p99 0.758829 | gate 3 FAIL median 0.740843 / p10 0.580131 / p99 0.758106 | expected direction（`ss≈0.74`） |

[P1: gates 1–5 recomputed from `logs/candidate_{A,C,B}_401_420.log` `S7B0_DRIVE_JSON` with the
frozen percentile convention; gate-3 literal population = drop first movement decision,
cap-reaching drop ≤ first cap index, never-cap keep post-0.5 s, no braking exclusion; gate-5
literal population = all `entry && !exhausted`, band `[target_dist−2.5, target_dist+ENTRY_TOL+0.05]`;
gate-4 corrected flag per frozen §2.3 gate 7; gate-1/2 corrected definitions as stated in the
row. A1 attack-direction sign applies.]

**Reading**: under literal frozen gates A fails 1/2/3/5 and C fails 1/3/5; under the post-seed
addendum A fails 1/2/4 and C fails 1/4. Either way **STOP v5**. The corrected physics shows the
failures are gate-definition/prototype artifacts (heading re-anchor, last-approach overshoot,
braking inclusion, immediate-entry inclusion, `ticks==0` vs entry-by-distance), **not** evidence
that mechanism A is infeasible.

## 4. Root causes

1. **Post-seed gate-population changes（A2/A3）**: gate 5 excluded immediate entries and gate 3
   excluded braking decisions after the first seed run. Thresholds unchanged, but the scored
   population changed; v5 changelog §2 had explicitly rejected the gate-3 last-approach
   exclusion [P1: `s7b0-analysis-addendum.md`; `notes/s7b-prereg-changelog.md` §2].
2. **Measurement-path change after seeds with reused IDs**: first-seed all-active operator failed
   gate 2 heavily（A 473 / C 540 / B 1297; gate-3 medians 0.256911 / −0.263792 / −0.155442）
   [P1: `git show 379d9ca:.../raw/candidate_*_401_420.json`]. `598f75a` switched to carrier-only
   nominal integration + legacy beat commit because separation exceeded gate-2 absorption;
   `f89234c` added the post-commit actual-y operator. A/B/C IDs were reused, violating the
   prereg/manifest rule requiring new IDs + full rerun; manifest R1's all-active
   `predicted_pos.y−nominal_y` operator was superseded.
3. **Mask is not legacy swept-light**: it restores carrier `y := decision-start y`, `vy := 0`
   after the separation commit, bypassing endpoint separation. Legacy swept-light only exempts
   intra-beat swept lateral push and still applies endpoint separation [P1:
   `engine/src/lib.rs:13671-13699`]. Result: same-team endpoint `min_margin` −1.053513 m (A),
   −1.063469 m (C), −1.053513 m (B) vs −0.0 m mask-OFF calibration; gate 8 is structurally
   vacuous 0/0 [P1: raw candidate/calibration JSON `local_separation`/`gate8`].
4. **Calibration operator mislabeled; stale numbers**: final artifacts record post-commit actual
   y deltas（1.448185374 / 4.167816593）, not `predicted_pos.y−nominal_y`. A4's 1.374/3.94 are
   stale first-path readings（`379d9ca` raw: 1.374111598 / 3.939536862）. The frozen predicted
   operator was never recorded ⇒ strict v5 calibration is not derivable.
5. **Unauthorized 401–440 expansion**: anti-vacuity passed at 401–420, so the prereg's extension
   condition was not triggered; 401–440 is non-preregistered and report-only.
6. **Missing evidence**: no zero-RNG `rng_state_of` measurements（prereg §2.8）; no
   `s7b0_401_600_paired_selection_gate` implementation（§0.2/§2.6）; no run-tree sha256
   （manifest R4）; no coordinator sign-off restatement in `notes/s7b-verification.md`（§0.3;
   note does not exist yet）.
7. **Prereg header contradiction**: `notes/s7b-prereg.md` still said “v5 CANDIDATE … 仍未冻结”
   despite `a8751f3`/tasks 6.33 declaring frozen; fixed in the errata commit（header only;
   gate text/thresholds untouched）.

## 5. Invalidated / retained

**Invalidated for strict scoring**: v5 candidate IDs A/C/B（post-seed path change + reused IDs）;
executed gate-3/gate-5 PASS readings as frozen-v5 evidence（post-seed populations）; 401–440
readings（non-preregistered）; masked gate 8 0/0（vacuous）; calibration 1.374/3.94 and the
“predicted operator” label（stale/mislabeled）; strict v5 mask calibration（predicted operator
absent）.

**Retained**: preflight identity and gate 6; anti-vacuity pass; B negative-control failure
direction; raw logs/CSV/JSON and the a777521 baseline counts（test-only print patch, known-red
source test）; 20-seed paired metrics as underpowered report-only data; all raw artifacts remain
provenance for v6.

## 6. v6 path

1. **Freeze corrected gate definitions before any seed**: gate 3 braking/last-approach exclusion
   with exact population and sample floor; gate 5 immediate-entry classification and band
   population; gate 4 `ticks==0 && !entry_by_distance`（§2.3 gate 7 priority）; gate 1
   velocity-reversal/turn-in-place semantics under continuous heading; gate 2 last-approach
   exemption; gate 8 legacy-equivalent, non-vacuous operator（no post-hoc coordinate restore）.
2. **Production continuous path**: run A/C on the S7b-engine continuous all-player integration
  （segment dt）, not the carrier-only nominal prototype + legacy beat commit.
3. **New candidate IDs and new seed windows**, full rerun; no reuse of A/C/B IDs or v5 decision
   windows.
4. **New independent opinions**（zero-context）on design and on numbers/screens, per the
   adversarial-explore workflow.
5. **Implement the missing evidence** before first seed: `rng_state_of` zero-RNG before/after
   each decision + integration; the required terminal selection-gate test with zero-test guard;
   run-tree sha256; coordinator sign-off restatement.
6. **No post-seed changes**: any gate/population/path change after a seed ⇒ new IDs + full rerun;
   freeze manifest + prereg first.

## 7. Provenance note

All gate/calibration numbers above are [P1] recomputable from in-repo logs/JSON with the
formulas stated in §3 and `notes/probes/s7b0/s7b0-report.md` §0; commit timestamps are [P1]
`git log`. The “three independent opinions” are external review records [P2: no in-repo file].
Frozen thresholds/candidates/seed windows are [P3] prereg/manifest settings. No number here
claims mechanism infeasibility or a strictly executed v5 gate.
