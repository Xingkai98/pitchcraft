# S7b-0 probe report（read-only carrier-drive probe, 2026-12-14）

> Outcome: **STOP — no candidate passes the frozen hard mechanics gates.** A and C fail
> gates 1 and 4; A also fails gate 2. B is the negative control and fails gate 3 measurably
> (`ss` median 0.7408 ≈ the frozen 0.74 expectation). Per prereg §2.1/stop-line 13 and the
> coordinator instruction, S7b-engine/viewer are **not** started and the candidate is **not**
> switched. The 401–600 terminal paired gate is therefore **not run** (it is defined only for a
> selected candidate).
>
> Authority: `notes/s7b-prereg.md` v5 (frozen); manifest `notes/probes/s7b0/s7b0-MANIFEST.md`;
> post-seed analysis clarifications `notes/probes/s7b0/s7b0-analysis-addendum.md`. No prereg
> threshold, band, gate value, seed set/window, candidate parameter, or selection rule was
> changed.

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
- Operator（addendum A4）：max `|predicted_y − nominal_y|` = **1.448185 m** > 0.10；
  max cumulative/end-drift = **4.167817 m** > 0.30。
- **Mask decision = ON**。All candidate runs below use `S7B0_MASK=on`（full carrier
  separation exemption at the decision end）。

## 4. Candidate gate tables（20 seeds 401–420, mask ON）

Logs `logs/candidate_{A,C,B}_401_420.log`; raw `raw/candidate_*_401_420.json`；CSV
`csv/candidate_*_401_420_{drives,decisions}.csv`. All runs were verified by external guards
(`running 1 test`, `1 passed`, `S7B0_ENGINE_ACTIVE candidate=...`)。

| gate | A | C | B (negative control) |
|---|---|---|---|
| drives / entries | 486 / 486 | 414 / 414 | 452 / 452 |
| 1 per-segment `actual_dx>=-0.05` | **FAIL 4 decisions** | **FAIL 4** | FAIL 4 |
| 2 `actual_dx<=planned_step+0.05` | **FAIL 6 decisions** | PASS | FAIL 4 |
| 3 ss samples ≥10 / median / p10 / p99 | PASS n=1215 / 1.0 / 0.9624 / 1.0 | PASS n=1117 / 1.0 / 0.9477 / 1.0 | **FAIL n=2076 / 0.740843 / 0.734282 / 0.758829** |
| 4 reachable∧not-exhausted | **FAIL 4 reachable-exhausted** | **FAIL 3** | FAIL 34 |
| 5 non-exhaustion entry offset | PASS 253/253 | PASS 199/199 | PASS 199/199 |
| 6 M/R identity | PASS | PASS | PASS |
| 8 lateral 0.10/0.30 | PASS (0.0 / 0.0) | PASS (0.0 / 0.0) | PASS (0.0 / 0.0) |
| anti-vacuity | PASS | PASS | PASS |
| `entry_dist−target_dist` p95 (selection key) | 0.208812 | 0.961200 | 0.235703 |

- **B negative control** fails gate 3 exactly in the expected direction（median 0.7408, p10
  0.7343, p99 0.7588; frozen expectation `ss≈0.74`）。B is non-selectable.
- Gate-4 exhausted entries（A 35, C 37, B 80）are reported separately; only the
  reachable-but-exhausted subset is a hard-gate failure.
- Local separation（report-only, addendum A6）：A `max_proj=6, max_infeas=1, min_margin=-1.0535 m`;
  C `4, 1, -1.0635`; B `4, 1, -1.0535`（negative endpoint margin disclosed as residual risk）。
- The deterministic 401–440 anti-vacuity extension（`logs/candidate_*_401_440.log`）corroborates
  the result: A gate1 8 / gate2 7 / gate4 11; C gate1 10 / gate2 0 / gate4 8; B gate3 median
  0.7408. No trend reversal.

## 5. Selection outcome

Fixed A→C. A fails gates 1, 2, 4; C fails gates 1, 4. **No candidate passes the hard mechanics
gates ⇒ STOP; no `entry_dist` p95 selection; no candidate switch; no S7b-engine work.** The
selection p95 above is reported only for provenance.

## 6. 401–600 terminal paired gate

**Not run**: the prereg defines it only for the selected candidate, and there is none. The
a777521 baseline was nevertheless generated per manifest R3:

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
   (4 decisions for A/C at 20 seeds). Without the heading anchor, gate 1 passes but gate 3
   steady-state samples degrade. The final mechanism must define heading/turn-in-place
   consistently.
2. **Gate-2 vs gate-5 terminal overshoot**：with `precision=true` and `ENTRY_TOL=0.25`, a fast
   carrier whose remaining distance is <2.5 m can overshoot the target by >0.05 m within one
   0.5 s decision (A: 6/486 decisions; all last-approach, offsets still inside gate 5's −2.5 m
   lower bound). Gate 2 has no last-approach exemption in the frozen text.
3. **R16 definition**：the manifest froze R16 as a far-target 16-decision reach; the actual
   candidate target/braking is slightly less reachable, so a few `rem<=R16` drives exhaust
   (A 4, C 3 at 20 seeds; 11/8 at 40 seeds). A drive-specific R16 or an entry-tolerance margin
   would change the gate and was **not** adopted.
4. **Local separation**：mask ON protects the shot point, but the full mover planning/commit path
   still reports same-team endpoint margins down to −1.05 m and infeasible counts up to 1. These
   are report-only in S7b-0; they are a warning for the continuous S7b-engine path.
5. **Prototype fidelity**：the probe uses carrier-only nominal 0.5 s integration plus the legacy
   beat mover planning/separation commit (per manifest §R4). The final mechanism's continuous
   all-player segments may change gate-2/gate-4 edge behavior; no claim is made beyond the probe.
6. **No 200-seed evidence**：terminal paired deltas are unknown; the 20-seed report-only deltas
   suggest several metrics would move >0.02, but this is not a gate reading.
7. **Baseline provenance**：the prereg known-red numeric readings come from `l1-bands.md`
   (main-v11); the a777521 baseline measured here differs numerically（e.g. S12 0.5715,
   S10 0.1360, L3 0.8253）. The known-red 7 are still treated as paired-only per prereg.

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
