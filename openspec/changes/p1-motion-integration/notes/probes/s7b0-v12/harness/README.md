# S7b-0b invalidated probe archive (record-only)

This directory preserves the probe code that produced the S7b-0b calibration
STOP, for audit and reproduction only. **It must not be merged into the engine
or compiled.** The active engine source remains the S7b-0a tree at `5ee42ee`
(the `engine/` directory in the record-only mainline is byte-identical to that
commit).

## Provenance

- `s7b0b_probe.rs` is copied from `engine/src/s7b0b_probe.rs` at
  `PROBE_COMMIT eaa34742294101c54951604f5c5552eaf18f8e55` (`eaa3474`).
  sha256 `798c6d715dfb16a90ca764631771b749723ed40a96cf6bd4011e23240fde50ce`
  (the manifest's `PROBE_HOOK_SHA256`).
- `lib.rs.s7b0b-invalidated.patch` is
  `git diff 5ee42ee eaa3474 -- engine/src/lib.rs`
  (sha256 `e2ad156ba979398bf92bf08466f63cc3ac5235567138782b54879dc0b7383310`;
  352 lines). It contains the `S7B0B_TEST_ONLY` probe hooks and report fields.
- The probe module is `#[cfg(all(test))]`-only at `eaa3474`; no production
  behavior is present in this archive.

## Why it is invalidated

1. **pass_caught hook gap.** The segment-mode `tick_inner` shot-setup
   creation at `engine/src/lib.rs:9484` calls `start_shot_setup` without
   `on_drive_start`. The hooked legacy site at `engine/src/lib.rs:11846–11852`
   is guarded by `!st.segment_mode`, so the segment-mode `--lib` probe never
   reached it. Result: 332/355 drives `origin=open_play`, `pass_caught=0`,
   anti-vacuity floor fail => STOP (v12 §14/stop-line 15).
2. **R1 decomposition defects (diagnostic).** In
   `s7b0b_probe.rs::fill_decision_end`:
   - `sep_push_y` used `raw_actual_end_y - start_y` instead of
     `raw_actual_end_y - nominal_end_y`;
   - `kin_dy` was hardcoded `0.0` instead of `nominal_end_y - start_y`;
   - `sep_push_y_pre_exemption` used `post_projection_end_y - start_y`,
     including kinematic `dy`, instead of measuring against `nominal_end_y`;
   - `swept_carrier_delta_y` recorded whole-segment net carrier displacement
     (`end - start`), not the applied swept-correction total.

   `R1_total = raw_actual_end_y - start_y` remains the v12 hard gate and the
   STOP basis; the decomposition diagnostics are not citable.

## Use

Read-only. Do not copy these files back into `engine/`, do not build them, and
do not rerun the S7b-0b probe. The v13 path is recorded in
`notes/s7b0b-stopped.md`; the calibration errata are in
`notes/probes/s7b0-v12/CALIBRATION_STOP_ERRATA.md`.
