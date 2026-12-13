# S7b-0b calibration 7201–7220 — final STOP report (off + protection ON)

- Date: 2026-12-14. Worktree `/root/code/pitchcraft-s7b0b`, branch
  `s7b-0b/2026-12-14`.
- `PROBE_COMMIT` = `eaa34742294101c54951604f5c5552eaf18f8e55`;
  `FREEZE_COMMIT` = `bc404697e6ba4b70ad9be461d4918ad877e1557c`.
- `PROBE_TREE_SHA256` = `bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20`;
  `MANIFEST_SHA256` = `c096356cd0aa5b8c2b462d9a63d8f94d6c8b7b2e22448ef01991fd8dd691126b`.
- Seeds 7201–7220, A′/C′ in one process, 5400 s. The cargo guards passed
  (`running 1 test`, `1 passed`, both engine markers). No selection
  (7221–7260), extension (7261–7300), or terminal (7301–7500) seed was run.

## Readings (off and protection ON are identical)

| metric | A′ off | A′ ON | C′ off | C′ ON |
|---|---:|---:|---:|---:|
| drives / movement / entries | 332/583/332 | 332/583/332 | 355/686/355 | 355/686/355 |
| max per-decision \|R1_total\| | 1.316411 m | 1.316411 m | 1.412741 m | 1.412741 m |
| max cumulative Σ\|R1\| | 1.971857 m | 1.971857 m | 4.732292 m | 4.732292 m |
| max end drift | 1.971503 m | 1.971503 m | 4.731785 m | 4.731785 m |
| natural contacts (pre-share ≠0) | 199 | 199 | 310 | 310 |
| min 0.5 s-interval min_swept | 2.351699 m | 2.351699 m | 2.298570 m | 2.298570 m |
| proj / sep_inf / min margin | 0/0/+0.394715 | 0/0/+0.394715 | 0/0/+0.386771 | 0/0/+0.386771 |
| zero-RNG checks / violations | 1205/0 | 1205/0 | 1371/0 | 1371/0 |
| swept applied shares | — | [0.0] | — | [0.0] |
| 0.12-share decisions / 0.5 fallback | — | 0 / 0 | — | 0 / 0 |

Anti-vacuity floors (both runs): A′ fails `pass_caught` (0),
`long_rem_share` (<10 %), `high_lateral_reversal` (0); C′ fails `pass_caught`
(0) and `long_rem_share`. All other floors pass (P5a 131/146, P5b 201/209,
natural contacts 199/310, transient 28/51, steady 555/635, cap drives 81/82).

Gate diagnostics (calibration is a §9 screen, not selection): G2 budget 0/3
fails; G1 last-`u_post` 1/7; G3 p10 0.8350/0.8360 (<0.90); G4 distance 15/9;
G5 pass; G8 (off) 40/62.

## Protection decision

The §9 rule reads **ON** (`basis=r1_total`; both candidates exceed 0.10 m
per-decision and 0.30 m cumulative/end; local separation is clean). The
protection-ON rerun was executed on the same frozen commit. Post-exemption R1
is unchanged and still exceeds both thresholds (A′ 1.316/1.972 m, C′
1.413/4.732 m) => `post_exemption_STOP`. The legacy swept layer was invoked but
requested no correction (pre-share correction 0; `min_swept` was already
≥2.14), so **0 decisions used the 0.12 share and no 0.5 fallback occurred**;
gate 8 is vacuous under ON (§14/§8.7 => STOP).

Mandatory positive control (`results/calibration_on/POSITIVE_CONTROL.log`):
the synthetic 12 % control passes (R1_on −0.047915 m ≤0.10, min_swept 2.14,
pre-share y −0.389223 m); the synthetic 0.5 control explicitly records the
registered STOP risk (R1 1.820782 m, min_swept 1.311259 m).

## STOP reasons (final)

1. **Probe failure in the frozen PROBE_COMMIT.** The segment-mode
   pass-caught ShotSetup creation path has no `on_drive_start` hook; every
   recorded drive is `origin=open_play` (332/355) and `pass_caught` is 0. This
   is a missing population, not a seed-window absence; the frozen v12 §14
   per-window floor fails and calibration has no extension. Per stop-line 15
   this is STOP/new version; no post-seed probe change was made.
2. **Protection ON cannot restore R1.** Post-exemption R1 still exceeds
   0.10/0.30 for both candidates, the swept layer applies no share (0.12
   observed 0 times, no 0.5 fallback), so §8.7/§9 require STOP/redesign. No
   waiver, no coordinate restore, no skip.
3. **Gate 8 vacuous under ON** (no 0.12-share decision) — §14 STOP.

No candidate switch, threshold/seed/analyzer change, protection sign-off,
selection, or terminal run. No push. Main tree untouched.

## Evidence

- `results/calibration_off/` — 20+20 raw JSON, 80 CSV, log, `analysis.json`,
  off report, `PROTECTION_DECISION.json` (rule ON, certified=false).
- `results/calibration_on/` — 20+20 raw JSON, 80 CSV, log, `analysis.json`,
  `PROTECTION_DECISION.json` (post-exemption STOP), `POSITIVE_CONTROL.log`.
- `RESULTS_TREE_SHA256` is recorded in `../RESULTS_RECORD.md`.
