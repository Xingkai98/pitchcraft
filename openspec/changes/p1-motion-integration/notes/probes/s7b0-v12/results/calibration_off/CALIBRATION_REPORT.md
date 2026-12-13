# S7b-0b calibration 7201–7220 (PROTECTION=off) — STOP report

- Date: 2026-12-14.
- Branch/worktree: `s7b-0b/2026-12-14` @ `/root/code/pitchcraft-s7b0b`.
- `PROBE_COMMIT` = `eaa34742294101c54951604f5c5552eaf18f8e55`.
- `FREEZE_COMMIT` = `bc404697e6ba4b70ad9be461d4918ad877e1557c`.
- `PROBE_TREE_SHA256` = `bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20`.
- `MANIFEST_SHA256` = `c096356cd0aa5b8c2b462d9a63d8f94d6c8b7b2e22448ef01991fd8dd691126b`.
- Authority: v12 prereg sha256 `4134826a…e57d`; calibration command
  `run/run_stage.sh` (cargo `--release --lib s7b0b_calibration_7201_7220
  -- --ignored --exact --nocapture`; guards: 1 test/1 passed/marker present).
- Seeds: 7201–7220, both candidates in one process, 5400 s, protection off.
  No selection (7221–7260), extension (7261–7300), or terminal (7301–7500)
  seed was run.

## Readings (surviving evidence; see STOP below)

| metric | A′ | C′ |
|---|---:|---:|
| drives / movement decisions / entries | 332 / 583 / 332 | 355 / 686 / 355 |
| origins | open_play 332 | open_play 355 |
| max per-decision \|R1_total\| | 1.316411 m | 1.412741 m |
| max cumulative Σ\|R1\| | 1.971857 m | 4.732292 m |
| max end drift | 1.971503 m | 4.731785 m |
| natural contacts (pre-share ≠0) | 199 | 310 |
| min 0.5 s-interval min_swept | 2.351699 m | 2.298570 m |
| projection triggers / constraint-infeasible | 0 / 0 | 0 / 0 |
| min separation margin | +0.394715 m | +0.386771 m |
| zero-RNG checks / violations | 1205 / 0 | 1371 / 0 |
| P5a / P5b entries | 131 / 201 | 146 / 209 |
| cap-reaching drives | 81 | 82 |
| first-decision transient / zero-crossing | 24 / 1 | 35 / 8 |
| high-lateral reversal (\|vy\|≥1, transient) | **0** | 5 |
| transient / steady decisions | 28 / 555 | 51 / 635 |

Gate diagnostics (calibration is a §9 screen, not selection): G2 budget/
consistency 0 fails for A′ (3 budget fails for C′ at 0.80–0.81 m); G1
last-`u_post` fails 1/7; G3 p10 0.8350/0.8360 (<0.90, p99 1.000); G4 distance
fails 15/9; G5 passes; G8 (off) fails 40/62 as expected for the protection
screen.

## §9 protection rule

The rule evaluates to **ON** (`basis=r1_total`): A′/C′ both exceed the
pre-declared 0.10 m per-decision and 0.30 m cumulative/end thresholds; local
separation flags are clean (proj 0, sep_inf 0, min margin >0). However, the
decision is **not certifiable** because the calibration evidence is incomplete
(see STOP), so the protection-ON rerun and positive-control certification were
not started.

## STOP — exact reason

**Probe/instrumentation failure in the frozen PROBE_COMMIT: the segment-mode
pass-caught ShotSetup creation path has no `on_drive_start` hook.** All 332/355
recorded drives have `origin=open_play`; `origin=pass_caught` is **0**. The
v12 §7.3 provenance expects pass-caught-started drives (~100/128 per 20 seeds
at `379d9ca`), and the §14 per-window floor is ≥1. The missing class is not a
seed-window absence: `tick_inner`'s segment-mode `shot_pending_after_pass` ->
`start_shot_setup` branch (the path that actually runs in this `--lib` probe)
was not wired to the collector; only the legacy non-segment branch was.
Consequently the analyzer reports `A_prime:anti_vacuity_floors` and
`C_prime:anti_vacuity_floors` (pass_caught 0; long_rem_share below 10 %; A′
high-lateral reversal 0). Per v12 §14 there is no extension for calibration,
and per stop-lines 1/15 any probe-path change after the first calibration seed
is a new version, not a silent fix. **STOP/new version; no ON rerun, no
selection, no terminal.** Thresholds, seed sets, candidates, analyzer, and the
probe tree were not changed after seeding.

Positive control availability (already in PROBE_COMMIT, not re-run): 12 %
share control passes (`r1_on=-0.047915…`, min_swept 2.14, pre-share y
−0.389223…); the 0.5-fallback control explicitly records the registered STOP
risk (`r1=1.820782…`, `min_swept=1.311259…`).

## Evidence

- `calibration_protection-off.log` — full cargo log, guards passed.
- `raw/<candidate>/seed-<seed>.json` — 20 per candidate, headers cite
  PROBE_COMMIT/PROBE_TREE/MANIFEST.
- `csv/<candidate>/seed-<seed>-{decisions,drives}.csv` — 80 files.
- `analysis.json` — analyzer output, including the failed anti-vacuity floors.
- `PROTECTION_DECISION.json` — rule result ON, certified=false, STOP reason.
- Main tree untouched; no push; no selection/extension/terminal seed ran.
