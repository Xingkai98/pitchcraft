# S7b-0b RESULTS record (calibration 7201–7220, off + protection ON)

- `RESULTS_COMMIT` = the commit containing this record and `results/`.
- `PROBE_COMMIT` = `eaa34742294101c54951604f5c5552eaf18f8e55` (frozen before seeding).
- `FREEZE_COMMIT` = `bc404697e6ba4b70ad9be461d4918ad877e1557c`.
- `PROBE_TREE_SHA256` = `bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20`.
- `MANIFEST_SHA256` = `c096356cd0aa5b8c2b462d9a63d8f94d6c8b7b2e22448ef01991fd8dd691126b`.
- `RESULTS_TREE_SHA256` =
  `da2fc37b59b8837f9293c50d26e685f1962272d49692f6da35bccef14a4ca491`
  (249 files under `results/`: calibration_off + calibration_on raw JSON, CSV,
  logs, `analysis.json`, `PROTECTION_DECISION.json`, positive-control log, and
  `CALIBRATION_STOP_REPORT.md`; serialization = sorted
  `relative_path \0 sha256(file) \n`).
- Outcome: **STOP**.
  1. Probe failure: the segment-mode pass-caught ShotSetup creation path was
     not hooked in the frozen probe; `pass_caught` population 0 and
     anti-vacuity floors fail (no calibration extension allowed).
  2. Protection ON cannot restore R1: post-exemption per-decision/cumulative
     still exceed 0.10/0.30; the legacy swept layer applies no share
     (0 decisions with 0.12, no 0.5 fallback) => §8.7/§9 STOP/redesign.
- Positive control: 12 % synthetic control passes; the 0.5 control records the
  registered STOP risk (`results/calibration_on/POSITIVE_CONTROL.log`).
- No post-seed probe/gate/analyzer/seed change; no protection sign-off; no
  selection/extension/terminal seed. Main tree untouched; no push.
