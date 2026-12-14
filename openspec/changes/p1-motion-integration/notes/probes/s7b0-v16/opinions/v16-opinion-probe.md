Verdict: **NOT FREEZE-READY**.

V16-D5: **REJECT as written; conditional ACCEPT after fixes.** Pooled G3 per stage and per-seed report-only are the right direction, but the calibration pool is internally contradictory, the entry/exhaustion exclusion is underspecified and gate-bearing, and the harness completeness check omits the forced control. One-iteration cap, fallback, and stage order are sound.

Evidence spot-check: I independently recomputed the v15.1 pilot raw at `/root/code/pitchcraft/openspec/changes/p1-motion-integration/notes/probes/s7b0-v15-results/pilot/raw/A_prime/seed-{6881,6882,6883}.json`. The draft's evidence claims check out: 16 `pair_infeasible` rows = 14 decision rows = 13 unique pairs; 14 predicted-hard rows / 12 unique; 2 trigger-only; 602 real 0.12 shares/pairs; 61 clipped all paired; G3 pooled n=112 median 0.9999597 p10 0.9995873 p99 1.0; 6882 n=33 p10=0.161443; 13 G8.3 failures all at decision 1 (7 low-speed/align-off, 6 higher-speed/align-on); 7 joint failures; 3 G8.5 drives above 0.60; endpoint margin 0.400, swept 2.339958, projections 0. The problems are in v16's proposed formulas, population, and harness, not the v15.1 readings.

Must-fix (6):

1. **§4.6:440-448 — `t_close` clamp makes future-predicted impossible.** `t_close` is clamped to `H_pair`, then `pair_predicted_hard` checks `t_close <= H_pair` (always true) and `pair_future_predicted` checks `t_close > H_pair` (never true). This reclassifies the pilot's 2.5–55.9 s predicted pairs as in-horizon STOPs, exactly the v15.1 predicted-only defect. Compute and classify on a raw `t*`; compute `d_close` at `t*`; add a future-pair self-test that must be report-only.

2. **§4.6:443 and §5.3:549-551 — "actual" pair distance still uses predicted fields.** `pair_actual_min = min(pair_pre_m, pair_post_m, swept_min_m)` reuses v15.1 fields that are predicted closest approaches (`/root/code/pitchcraft/engine/src/motion.rs:1104`, `:705-714`), not actual pre/post/swept distances. The new `pair_d_actual_min_m` is in the schema but not the STOP rule. Record actual pairwise distances from integrated positions, use them for `pair_actual_hard`, and separate/rename predicted fields.

3. **§4.5:414-422, §6.3:630, §7.2:663 — G3 population contradictory and underspecified.** (a) Calibration pools 6880, while §6.3 says 6880 has no percentile and v15.1 §5.3 says not to pool a singleton; exclude 6880 from the G3 pool. (b) "entry/exhaustion" is undefined; the frozen analyzer has no predicate. On the pilot raw, excluding only the last exhausted decision gives n=107/p10=0.99955, while excluding whole exhausted drives gives n=53/p10=0.856, which would STOP. Pin exact 1-based predicates and add a self-test. (c) The pilot STOP row lists only p10/p99; include median `[0.95,1.00]` and pooled n>=10.

4. **§3.3:238-251, §5.1:518, §5.3:540-541 — M1-cap is both a behavior variant and an analysis.** Once the 0.30 m budget is exhausted, carrier requests are rerouted to the teammate, which changes behavior; it therefore cannot be an analysis over A16 raw. It is also not one of the six collected arms, and its promised `drive_cap_clipped`/`drive_carrier_y_remaining_m` fields are missing from the per-drive schema. Either collect it as a seventh arm (update runtime/completeness/schema) or redefine it as a pure counterfactual without rerouting.

5. **§5.1:512-518 — collection completeness omits the forced control.** The completeness check is only `arms_collected==6` and `raw_files==6*seeds_run`; the forced lateral fixture is not counted. This is the v15.1 F4 failure mode: the forced fixture did not run. Add `forced_collected==1`, forced raw/status, and assert it in the test-the-test before the expected failure. Also specify that the synthetic A16 failure is injected at gate evaluation and that the env var is cleared/refused during stage runs.

6. **§4.3:375-382 — per-layer residual is tautological.** `other_player_layer_m` is defined as `sep_push_y - carrier - teammate`, so `layer_residual_m = sep - (carrier + teammate + other)` is identically zero; `MATERIAL_LAYER_RESIDUAL_M=1e-6` can never fire and cannot detect a missing term. Also `carrier_y_layer_m` is left as "signed/absolute." Measure the other-player/non-separation term independently (or drop the materiality claim), and pin signed vs absolute.

Residual risks:

- **§4.1:320-322 — stale reference-drive claim.** At `cd374fa`, `reference_drive` already uses `y_entry` and `cand.align()` (`/root/code/pitchcraft/engine/src/s7b0c_probe.rs:1318-1362`), not "current y and no align." It records only `end_y`, not per-beat y; v16 needs per-beat reference y for `max_abs_y_no_sep` at 0.5 s beats.
- **§6.2:594-597 — freshness whitelist incomplete.** The v16 whitelist list omits `engine/src/s7b0c_probe.rs` and the v15.1 `run/` scripts, which v15.1 `DEFINITION_PATHS.json` includes and which contain window definitions. A literal full-repo scan will flag them. Add the v16 probe source/run/seed files; the regex `72\d\d` also does not cover reserved 7300–7500.
- **§5.4/§9 — PROBE_TREE/RESULTS_TREE scope not pinned.** v15.1 hashes `engine/` plus `notes/probes/s7b0-v15/` and excludes manifest/FREEZE; v16 should state its roots, add a `FREEZE_JSON_V16_SHA256`, and require per-stage results-tree hashes. The draft requires only one `RESULTS_TREE_V16_SHA256` at terminal.
- **§5.2 — runner status on build/analyze failure.** Specify `analysis_status` for `build_raw`/analyzer parse or runtime failure, not only `no_raw`; always write a status record.
- **§4.5:430-435 / `motion.rs:3783` — 1e-12 projection semantics.** Existing `projection_triggers` increments when `d_now < 2.2 - 1e-9`; the draft's 1e-13 "numeric" example cannot occur under that counter. Define whether v16 changes the counter or the analyzer filters events.
- **§5.3:532-533 — B16/G3 wording.** "G3 is asserted only for A16/C16" conflicts with §7.2's B16 G3-direction STOP. State explicitly that B16's pooled G3 direction is a gate.
- **§7.1:638 — calibration STOP column** mentions only floor/vacuity/instrumentation; add pooled G3/G8 hard gates to avoid ambiguity.
- **G3 pooling mask.** Per-seed report-only can hide a pathological seed; retain per-seed raw and consider a non-percentile sanity floor, but do not reintroduce a per-seed G3 gate.

Advisory only; no repo changes or seed runs were made.
