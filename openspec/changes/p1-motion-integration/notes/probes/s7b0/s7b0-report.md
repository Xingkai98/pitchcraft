# S7b-0 probe report（read-only carrier-drive probe, 2026-12-14）

> Outcome: **STOP — no candidate passes the executed hard-gate implementation. STOP is upheld
> for v5.** Executed gates: A and C fail gates 1 and 4; A also fails gate 2. B is the negative
> control and fails gate 3 measurably (`ss` median 0.7408 ≈ the frozen 0.74 expectation). Per
> prereg §2.1/stop-line 13 and the coordinator instruction, S7b-engine/viewer are **not** started
> and the candidate is **not** switched. The 401–600 terminal paired gate is therefore **not run**
> (it is defined only for a selected candidate).
>
> **ERRATA (2026-12-14 post-STOP review): the run was not a strict v5 execution.** Literal frozen
> gate 3/5 also fail; post-seed gate-population and measurement-path changes, a non-legacy mask,
> a mislabeled calibration operator, an unauthorized 401–440 expansion, and missing evidence are
> disclosed in **§0 ERRATA**. v5 candidate IDs are invalid for strict scoring; mechanism A remains
> viable under corrected gate physics; **v6 is required**. The STOP does **not** prove mechanism
> infeasibility.
>
> Authority: `notes/s7b-prereg.md` v5 (frozen); manifest `notes/probes/s7b0/s7b0-MANIFEST.md`;
> post-seed analysis clarifications `notes/probes/s7b0/s7b0-analysis-addendum.md`. No prereg
> threshold, band, seed set/window, candidate parameter, or selection rule was changed; the
> post-seed **gate-population** and **measurement-path** changes are disclosed in §0 ERRATA.

## 0. ERRATA（2026-12-14 post-STOP review；记录级修正，不改已跑数据）

> **Status: STOP upheld for v5, but this was not a strict v5 execution.** Three independent
> post-STOP reviews [P2: not self-provable in this repo] found the terminal STOP robust while
> identifying the deviations below. This section is the authoritative correction record; it does
> not rewrite measured data and does not claim mechanism infeasibility. **v5 candidate IDs A/C/B
> are invalid for strict scoring; mechanism A remains viable under corrected gate physics; v6 is
> required.**
>
> Labels: [P1] in-repo path/command or recomputable from in-repo data; [P2] not self-provable in
> this repo; [P3] frozen engineering setting.

### E1. Gate 3 / gate 5 populations were changed after seeds (addendum A2/A3)

- A2 (gate 5 excludes immediate entries) was introduced in the analyzer at `379d9ca`
  (00:24:24, after the first seed run); A3 (gate 3 excludes final-approach/braking decisions)
  at `f89234c` (00:37:30); the addendum file recording both was added at `f89234c`.
  [P1: `s7b0-analysis-addendum.md` A2/A3; `git log a777521..HEAD`]
- Thresholds/bands are unchanged, but which decisions are scored changed, so these are
  **gate-definition deviations**, not mere analysis definitions. The v5 changelog §2 explicitly
  **rejected** relaxing the gate-3 population with a last-approach exclusion, so A3
  contradicts the frozen v5 record. [P1: `notes/s7b-prereg-changelog.md` §2, row
  “ss 排除…+ 最后接近 → 修正”]
- Literal frozen populations, recomputed from the in-repo candidate logs
  (`logs/candidate_{A,C}_401_420.log`, `S7B0_DRIVE_JSON`; frozen percentile convention):
  - **Gate 3**（always drop the first movement decision; cap-reaching drives drop decisions
    ≤ first cap index; never-cap drives keep post-0.5 s decisions; **no braking/last-approach
    exclusion**）: **A n=1482, median 1.000000, p10 0.425402, p99 1.000000 ⇒ FAIL**;
    **C n=1334, median 1.000000, p10 0.449055, p99 1.000000 ⇒ FAIL**. Reference B literal:
    n=2303, median 0.740843, p10 0.580131, p99 0.758829 ⇒ FAIL (expected).
  - **Gate 5**（population = all `entry && !exhausted` entries, immediate entries included;
    band `[target_dist − 2.5, target_dist + ENTRY_TOL + 0.05]`）: **A checked 451, fails 162**
    (all 162 are immediate entries, 162/198); **C checked 377, fails 138** (all 138 immediate,
    138/178) ⇒ both FAIL; **B checked 372, fails 145** (all immediate). Immediate-entry offsets
    reach −22.77 m (A); the band presumes ≥1 drive step.
  [P1: logs above; attack-direction sign per A1; formula stated here so the numbers are
  recomputable in-repo.]
- Executed addendum populations (not frozen v5) give the table readings in §4: gate 3 A
  n=1215 p10 0.962416 PASS, C n=1117 p10 0.947678 PASS; gate 5 A 253/253 PASS, C 199/199 PASS.

### E2. Measurement path changed after the first seed run; A/B/C IDs reused

- The first-seed run（committed at `379d9ca`）used the pre-seed all-active operator
  (`integrate_substeps_masked_ex` over all active players + `project_open_play_motion`;
  manifest R1's `predicted_pos.y − nominal_y`). It failed gate 2 massively: A 473, C 540,
  B 1297 fails; gate-3 medians 0.256911 / −0.263792 / −0.155442. [P1: `git show
  379d9ca:.../raw/candidate_{A,C,B}_401_420.json`]
- `598f75a` (00:32:18) replaced it with carrier-only 0.5 s nominal integration + legacy beat
  mover planning/separation commit, explicitly because “all-player separation corrections were
  exceeding gate 2's +0.05 m absorption”. `f89234c` (00:37:30) added the post-commit actual-y
  operator and mask/analysis. [P1: commit messages + injection-patch diff `88ba3b5..598f75a`]
- Candidates were rerun under the new path but **A/B/C IDs were reused**. Prereg §2.2/§2.4 and
  the manifest “Implementation lock” require a new candidate ID + a full rerun after any
  parameter/gate change post-seed. Manifest R1's all-active operator was superseded and the
  frozen operator was never re-measured ⇒ **v5 IDs are not strict-scoring entities**.

### E3. The mask is a post-hoc carrier-coordinate restore, not legacy swept-light

- The probe mask sets carrier `y := decision-start y` and `vy := 0` **after** the full separation
  commit. Legacy `commit_beat_positions_ex` swept-light only exempts the **intra-beat swept
  lateral push**; same-team **endpoint** separation still applies (`engine/src/lib.rs:13671-13699`
  doc comment; `beat_movers_main`). The probe mask therefore bypasses endpoint separation.
  [P1: `engine/src/lib.rs:13671-13699`; `injection/s7b0_candidate.patch` mask branch]
- Mask-ON candidate runs report same-team endpoint `min_margin` **−1.053513 m (A)**,
  **−1.063469 m (C)**, **−1.053513 m (B)** [P1: `raw/candidate_*_401_420.json`
  `local_separation`]; mask-OFF calibration reports **−0.0 m** [P1:
  `raw/calibration_PROXY_401_420.json`]. The coordinate restore is the direct cause of the
  negative margin.
- Masked `lateral_signed = actual_y − planned_step_end_y` is identically 0, so candidate
  **gate 8 is structurally 0.0/0.0 (vacuous)**, not a pass. [P1: `harness/s7b0_probe.rs`
  `lateral_signed`; `raw/candidate_*_401_420.json` `gate8`]
- Strict v5 evidence requires the manifest-R1 predicted pre-mask operator and a
  legacy-equivalent sweep exemption; neither was measured/implemented.

### E4. Calibration operator mislabeled; addendum A4 numbers stale

- The calibration artifact records `max_abs_per_decision = 1.448185374` and
  `max_cumulative_or_drift = 4.167816593` [P1: `raw/calibration_PROXY_401_420.json` `gate8`].
  These are **post-commit actual y deltas** (`lateral_signed = actual_y −
  planned_step_end_y`), **not** the manifest-R1/frozen `predicted_pos.y − nominal_y`.
- Addendum A4's `1.374 / 3.94` are **stale**: they match
  `git show 379d9ca:.../raw/calibration_PROXY_401_420.json` gate8（`1.374111598 /
  3.939536862`）from the superseded all-active path. [P1: git show above]
- The frozen predicted operator was never recorded, so strict v5 mask calibration is not
  derivable from the artifacts. Mask ON is retained as a **prototype intervention**, not a
  strict v5 calibration result.

### E5. 401–440 is not an authorized anti-vacuity expansion

- Anti-vacuity already passed at 401–420 for A/B/C (rem>20 m share 0.179012 / 0.217391 /
  0.245575; OpenPlay, pass_caught, immediate-entry classes present) [P1: raw candidate JSON
  `anti_vacuity_*`]. Prereg §2.8 authorizes the 401–440 extension only if anti-vacuity fails.
- The 401–440 runs (`f89234c`) are therefore **non-preregistered**. They stay in-repo as
  report-only corroboration, not gate readings, and are excluded from STOP/v6 decisions.

### E6. Missing required evidence

- **Zero-RNG `rng_state_of`**: not measured anywhere in the harness/logs; prereg §2.8 requires
  per-decision + integration before/after bit equality. [P1: absence in
  `harness/s7b0_probe.rs` and logs]
- **`s7b0_401_600_paired_selection_gate`**: not implemented in `engine/tests/realism.rs` despite
  prereg §0.2/§2.6; **recorded as not implemented** (moot because no candidate was selected).
- **Run-tree sha256**: manifest R4 requires it; absent. Only the counts-print patch sha256 is
  recorded (`baseline/s7a_401_600_counts.json`).
- **Coordinator sign-off restatement**: prereg §0.3 requires it in `notes/s7b-verification.md`;
  that note is created only at S7b-engine and does not exist yet.

### E7. Frozen prereg header contradiction (fixed in this commit)

- `notes/s7b-prereg.md`'s header still said “v5 CANDIDATE … 仍未冻结” while commit `a8751f3`
  and tasks 6.33 declare it frozen. This commit changes **only the header status block** to
  FROZEN (base `a777521`, 2026-12-14) plus a pointer to this ERRATA and
  `notes/s7b0-stopped.md`; the frozen gate text/thresholds are untouched.

### E8. Corrected gate physics: A/C pass gates 1/2/4; STOP is a gate-definition/prototype issue

Recomputed from the in-repo candidate logs (post-hoc corrected definitions; **not** frozen v5
gate readings):

- **Gate 4**: frozen §2.3 gate 7 says distance predicate first, exhaustion only when it is
  false; the probe flagged `exhausted = ticks_left == 0` even when entry was by distance. All
  A (4) and C (3) gate-4 failures are `entry_by_distance` (`entry_dist ≤ target_dist +
  ENTRY_TOL`); the corrected flag `ticks==0 && !entry_by_distance` gives **A 0, C 0**（B still
  25）. [P1: logs; entries listed by `raw/candidate_*_401_420.json` `gate4.examples`]
- **Gate 1**: all 4 A and 4 C failures are inherited backward velocity (`v0_attack` negative);
  the negative displacement is smaller than `|v0_attack|·0.5` in every case, i.e. inherited
  deceleration, not a steering failure. A velocity-based reversal bound gives **A 0, C 0**
  (the prototype's heading re-anchor also reports `heading_err_deg=0`, defeating the frozen
  >30° turn-in-place exemption).
- **Gate 2**: all 6 A failures are last-approach decisions (`rem < 0.44 m`, entry overshoot);
  a last-approach exclusion gives **A 0, C 0**.
- **Gate 3/5** pass only under the post-seed addendum populations (braking exclusion /
  immediate-entry definition). Those populations are physically motivated but must be frozen
  **a priori** in v6, not retrofitted after seeds.

[P1: `logs/candidate_{A,C}_401_420.log`; recomputation rules stated in E1/E8.]

**Conclusion（required statement）**: STOP upheld for v5; v5 candidate IDs invalid for strict
scoring; mechanism A remains viable under corrected gates; v6 required. This probe does not
prove mechanism infeasibility.

## 1. Worktree / commits / isolation

| item | value |
|---|---|
| base | `S7A_FINAL_SHA=a7775211d65ee4d904fc9ca3d043b4ac1006aa70`（engine byte-identical to a8751f3） |
| worktree / branch | `/root/code/pitchcraft-s7b` / `s7b/2026-12-14` |
| probe commits | `88ba3b5` manifest+harness（pre-seed freeze）；`379d9ca` instrumentation sign/immediate-entry；`598f75a` full mover planning/separation around nominal carrier step；`f89234c` mask=ON carrier exemption + analysis definitions；final artifacts commit = this report's commit |
| injection | `notes/probes/s7b0/injection/s7b0_candidate.patch`（env `S7B0_CANDIDATE`, `S7B0_MASK`）; applied only to the scratch probe tree and reverted; committed `engine/src/lib.rs` is byte-identical to a777521 |
| main tree | `/root/code/pitchcraft` untouched (`git status --porcelain` empty at end); no push |
| S7b-engine/viewer | untouched (no files changed in those slices) |

The probe harness is `notes/probes/s7b0/harness/s7b0_inject.rs` (candidate/env logic in the
patched tree) and `harness/s7b0_probe.rs`（`#[cfg(all(test))]` instrumentation + preflight +
20-seed probe）. Runners/analysis: `run/run_preflight.sh`, `run/run_probe.sh`,
`run/analyze_probe.py`, `run/jsonl_to_csv.py`, `run/paired_metrics.py`,
`baseline/gen_baseline.sh`, `run/build_counts_json.py`.

## 2. Preflight identity（before candidates）

Command: `notes/probes/s7b0/run/run_preflight.sh`（log `logs/preflight.log`; guards: 1 test,
1 passed, marker）。Frozen integrator-equation recomputation:

```
S7B0_PREFLIGHT M A=3 C=3 B=4 | R A=4 C=4 B=4 | forced_exhaust=17
expected M A/C=3 B=4, R A/B/C=4, forced=17
```

Both fixtures and the forced-exhaustion fixture match the frozen prereg（§2.2/§2.3 gate 6）。
No seed was run before the manifest/harness commit.

## 3. Mask calibration（PROXY, 401–420, no mask）

Command: `S7B0_CANDIDATE=PROXY S7B0_MASK=off S7B0_SEED_START=401 S7B0_SEED_END=420
OUT=.../logs/calibration_PROXY_401_420.log run/run_probe.sh`
（raw `raw/calibration_PROXY_401_420.json`; CSV `csv/calibration_PROXY_401_420_*.csv`）。

- 454 drives / 454 entries; anti-vacuity OK（origins: open_play 341, pass_caught 113,
  immediate 187; rem>20 m share 0.2225）。
- Operator actually recorded（**not** the manifest-R1 `predicted_pos.y − nominal_y`）: max
  `|actual_y − planned_step_end_y|` = **1.448185 m** > 0.10; max cumulative/end-drift =
  **4.167817 m** > 0.30 [P1: `raw/calibration_PROXY_401_420.json` gate8]. The frozen predicted
  operator was never recorded; addendum A4's 1.374/3.94 are stale first-path values（see
  §0 ERRATA E4）.
- **Mask decision = ON**（prototype intervention, not a strict v5 calibration result; the mask
  is **not** legacy swept-light, see ERRATA E3）. All candidate runs below use
  `S7B0_MASK=on`（full carrier coordinate restore at the decision end）。

## 4. Candidate gate tables（20 seeds 401–420, mask ON）

Logs `logs/candidate_{A,C,B}_401_420.log`; raw `raw/candidate_*_401_420.json`；CSV
`csv/candidate_*_401_420_{drives,decisions}.csv`. All runs were verified by external guards
(`running 1 test`, `1 passed`, `S7B0_ENGINE_ACTIVE candidate=...`)。

> **Population caveat**: the gate-3 and gate-5 rows below use the **post-seed addendum
> populations**（A2/A3）, not the literal frozen v5 populations. Literal frozen results: gate 3
> A/C **FAIL**（A p10 0.425402 n=1482; C p10 0.449055 n=1334）, gate 5 A **162/451** and C
> **138/377** immediate-entry fails（ERRATA E1）. Gate 4 uses the probe's `exhausted =
> ticks_left==0` flag; the frozen gate-7-priority reading is **A 0 / C 0**（ERRATA E8）.

| gate | A | C | B (negative control) |
|---|---|---|---|
| drives / entries | 486 / 486 | 414 / 414 | 452 / 452 |
| 1 per-segment `actual_dx>=-0.05` | **FAIL 4 decisions** | **FAIL 4** | FAIL 4 |
| 2 `actual_dx<=planned_step+0.05` | **FAIL 6 decisions** | PASS | FAIL 4 |
| 3 ss samples ≥10 / median / p10 / p99 | PASS n=1215 / 1.0 / 0.9624 / 1.0 | PASS n=1117 / 1.0 / 0.9477 / 1.0 | **FAIL n=2076 / 0.740843 / 0.734282 / 0.758829** |
| 4 reachable∧not-exhausted | **FAIL 4 reachable-exhausted** | **FAIL 3** | FAIL 34 |
| 5 non-exhaustion entry offset | PASS 253/253 | PASS 199/199 | PASS 199/199 |
| 6 M/R identity | PASS | PASS | PASS |
| 8 lateral 0.10/0.30 | PASS (0.0 / 0.0, **vacuous**; E3) | PASS (0.0 / 0.0, **vacuous**; E3) | PASS (0.0 / 0.0, **vacuous**; E3) |
| anti-vacuity | PASS | PASS | PASS |
| `entry_dist−target_dist` p95 (selection key) | 0.208812 | 0.961200 | 0.235703 |

- **B negative control** fails gate 3 exactly in the expected direction（median 0.7408, p10
  0.7343, p99 0.7588; frozen expectation `ss≈0.74`）。B is non-selectable.
- Gate-4 exhausted entries（A 35, C 37, B 80）are reported separately; only the
  reachable-but-exhausted subset is a hard-gate failure.
- Local separation（report-only, addendum A6）：A `max_proj=6, max_infeas=1, min_margin=-1.0535 m`;
  C `4, 1, -1.0635`; B `4, 1, -1.0535`（negative endpoint margin disclosed as residual risk）。
- The 401–440 runs（`logs/candidate_*_401_440.log`）are **not an authorized anti-vacuity
  expansion**（anti-vacuity already passed at 401–420）and are **non-preregistered/report-only**;
  they are not gate readings（ERRATA E5）. Reported for completeness: A gate1 8 / gate2 7 /
  gate4 11; C gate1 10 / gate2 0 / gate4 8; B gate3 median 0.7408.

## 5. Selection outcome

Fixed A→C. Under the executed addendum populations A fails gates 1, 2, 4 and C fails gates 1, 4;
under the **literal frozen populations** A also fails gates 3 and 5, and C also fails gates 3
and 5（ERRATA E1）. **No candidate passes the v5 hard gates ⇒ STOP; no `entry_dist` p95
selection; no candidate switch; no S7b-engine work.** The selection p95 above is reported only
for provenance. v5 candidate IDs are invalid for strict scoring（ERRATA E2）.

## 6. 401–600 terminal paired gate

**Not run**: the prereg defines it only for the selected candidate, and there is none. The
required `s7b0_401_600_paired_selection_gate` test was **not implemented** in
`engine/tests/realism.rs`（recorded as not implemented; moot without a selection; ERRATA E6）。
The a777521 baseline was nevertheless generated per manifest R3:

- `baseline/gen_baseline.sh`（base `a777521…`, probe commit `f89234c…`, command
  `cargo test --release --test realism l1_shot_result_distributions -- --ignored --nocapture`）。
- The test is known-red（expected nonzero exit：`禁区内 goal 比例 0.067 ∉ [0.10,0.20]`）；only
  `S7B0_SEED_COUNTS` lines were parsed. `baseline/s7a_401_600_counts.json` has 200 seeds, header
  base SHA / probe commit / patch sha / command / UTC.
- Full-window baseline（sum(num)/sum(den)）：box goal/saved/off 0.067262/0.486830/0.445908；
  arc 0.018302/0.313324/0.668375；far 0.013158/0.135965/0.850877；box_shot_share 0.571505；
  L3 `n_goal_in_rect/goals = 0.825328`（regular 3720, goals 229）。
  Provenance note: the prereg's known-red readings（e.g. S3 0.0619, S12 0.7122）are from
  `notes/l1-bands.md`（main-v11 measurement）, not this a777521 run; the paired gate would use
  this measured baseline.

20-seed paired metrics are **report-only**（`raw/paired_candidate_*_401_420.json`）：
A 7/11 metrics exceed |Δ|>0.02（L3 0.9259 vs baseline subset 0.9130）；C 5/11（L3 0.9000）；
B 8/11（L3 0.7692）。They do not drive selection and are underpowered at 20 seeds.

## 7. Residual risks / STOP reason details

1. **Gate-1 turn/velocity ambiguity**：the prototype re-anchors the drive heading toward the
   x-only target; a carrier that still has backward velocity then records heading error 0° while
   `actual_dx<0`, so the frozen “heading error >30°” turn-in-place exemption does not apply
   (4 decisions for A/C at 20 seeds). All 4 A and 4 C failures are inherited negative `v0` and
   are within `|v0_attack|·0.5`; a velocity-based reversal bound gives A 0 / C 0（ERRATA E8）.
   Without the heading anchor, gate 1 passes but gate 3 steady-state samples degrade. The final
   mechanism must define heading/turn-in-place consistently.
2. **Gate-2 vs gate-5 terminal overshoot**：with `precision=true` and `ENTRY_TOL=0.25`, a fast
   carrier whose remaining distance is <2.5 m can overshoot the target by >0.05 m within one
   0.5 s decision (A: 6/486 decisions; all `rem < 0.44 m` last-approach, offsets still inside
   gate 5's −2.5 m lower bound). Gate 2 has no last-approach exemption in the frozen text; a
   last-approach exclusion gives A 0 / C 0（ERRATA E8）。
3. **R16 definition**：the manifest froze R16 as a far-target 16-decision reach; the actual
   candidate target/braking is slightly less reachable, so a few `rem<=R16` drives exhaust
   (A 4, C 3 at 20 seeds; 11/8 at 40 seeds). A drive-specific R16 or an entry-tolerance margin
   would change the gate and was **not** adopted.
4. **Local separation / mask**：the mask **causes** the same-team endpoint margin −1.05 m
   (A −1.0535, C −1.0635) by restoring carrier y after separation; mask-OFF calibration reports
   −0.0 m. The mask is **not** legacy swept-light（which still applies endpoint separation）and
   makes gate 8 vacuous（0/0）。This is a prototype/mask-design defect, disclosed in ERRATA E3;
   the continuous S7b-engine path must use a legacy-equivalent exemption. Infeasible counts up
   to 1 are report-only in S7b-0.
5. **Prototype fidelity**：the probe uses carrier-only nominal 0.5 s integration plus the legacy
   beat mover planning/separation commit (per manifest §R4). The final mechanism's continuous
   all-player segments may change gate-2/gate-4 edge behavior; no claim is made beyond the probe.
6. **No 200-seed evidence**：terminal paired deltas are unknown; the 20-seed report-only deltas
   suggest several metrics would move >0.02, but this is not a gate reading.
7. **Baseline provenance**：the prereg known-red numeric readings come from `l1-bands.md`
   (main-v11); the a777521 baseline measured here differs numerically（e.g. S12 0.5715,
   S10 0.1360, L3 0.8253）. The known-red 7 are still treated as paired-only per prereg.
8. **Execution validity**：the post-seed gate-population changes（A2/A3）, the post-seed
   measurement-path change with reused candidate IDs, the non-legacy mask, the mislabeled/stale
   calibration operator, the unauthorized 401–440 expansion, and the missing evidence are
   disclosed in §0 ERRATA. The STOP is a gate-definition/prototype issue, not a demonstration
   of mechanism infeasibility; v6 must freeze corrected gate definitions and run the production
   continuous path with new IDs/windows and new independent opinions.

## 8. Reproduction

```bash
export PATH="$HOME/.cargo/bin:$PATH"
# preflight (no seed)
openspec/changes/p1-motion-integration/notes/probes/s7b0/run/run_preflight.sh
# calibration
S7B0_CANDIDATE=PROXY S7B0_MASK=off S7B0_SEED_START=401 S7B0_SEED_END=420 \
  OUT=.../logs/calibration_PROXY_401_420.log .../run/run_probe.sh
# candidates (mask ON after calibration)
S7B0_CANDIDATE=A S7B0_MASK=on S7B0_SEED_START=401 S7B0_SEED_END=420 \
  OUT=.../logs/candidate_A_401_420.log .../run/run_probe.sh
# analysis
python3 -I .../run/analyze_probe.py --log ... --candidate A --mode candidate --out ...
# baseline (known-red expected nonzero exit)
PROBE_COMMIT=$(git rev-parse HEAD) .../baseline/gen_baseline.sh
```

All logs/raw/CSV/baseline files are under
`openspec/changes/p1-motion-integration/notes/probes/s7b0/`. The `/tmp/s7b0-probe.md` summary
is an external convenience copy [P2].
