# S7b-0b probe protocol (frozen before the first calibration seed)

Authority: `notes/s7b-prereg-v12.md` (sha256
`4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d`).
This note records only **implementation bindings** of already-frozen v12 text; it
does not add or change a gate, threshold, population, candidate, or seed window.

## Probe path

- `engine/src/s7b0b_probe.rs` is `#[cfg(all(test))]` only. It never exists in a
  production build.
- `ShotSetupMode::Probe` is set only by the `--lib` probe. The S7b-0a shared
  segment (`integrate_shot_setup_segment`) remains the only movement/emit path:
  five `SIM_DT=0.1` substeps, all active players, `extra_iters=6`,
  `wall_tangent_fix=true`, one beat per segment with `dt=Some(segment_dt)`.
- Candidate target (v12 §6), x-only, `target_mode=Hold` (cap 5.0):
  A′ `clamp(p.x + dir*rem,0,105)` precision true; C′ `clamp(p.x + dir*min(rem,8),0,105)`
  precision false; B′ `clamp(p.x + dir*min(rem,2.5),0,105)` precision true.
- Mover planning per decision is the production `plan_mover_targets` (zero RNG;
  carrier excluded). The v12 §5.2 ball save → pre-write → plan → exact restore is
  performed and recorded (`ball_before/prewrite/restore/restore_ok`).
- Entry predicate: distance first, `dist <= target_dist + ENTRY_TOL + ENTRY_EPS`
  with `ENTRY_EPS=1e-9`; ticks only when the predicate is false. This binding is
  required by the frozen candidate table (`ENTRY_TOL` A′=0.25/C′=1.0) and the
  gate-5 P5a band `[target_dist-2.5, target_dist+ENTRY_TOL+ENTRY_EPS]`; a
  `1e-9`-only predicate would make every A′ drive exhaust short of the target
  because precision arrival settles within 0.25 m.
- Entry segment: non-terminal entry zeroes all active velocities once and emits
  a static main (speed 0), exactly one shared call and one beat.
- Window phase: the production `shot_window_plan` decision math and RNG run
  unchanged, so shots/tackles/fouls/expiry still occur. The legacy
  `emit_shot_window_beat` transition beat is suppressed under Probe; the shared
  segment emits the single beat. This is the "no legacy emit" clause of §5.2.
- After an expiry the production `shot_expiry_flush` line is left as-is; the
  Probe then flushes one empty pending beat and starts OpenPlay at the next
  boundary. This is probe-lifecycle behavior only; it is not a gate and does not
  add a legacy window beat.
- Protection ON passes `swept_light=true` into the S7b-0a true legacy path
  (`12 %` carrier share, `0.5` two-share fallback, endpoint 2.2, 0.5 s-interval
  swept 2.14). No coordinate restore, no velocity zeroing, no y overwrite.

## Operators (v12 §8.7, §9)

- `R1_total = raw_actual_end_y - start_y` (raw post-integration y, including any
  swept correction). Per decision 0.10 m; cumulative `Σ|R1|` and end drift
  `|last_end_y - drive_start_y|` 0.30 m.
- `sep_push_y = raw_actual_end_y - nominal_end_y` (nominal y = decision-start y;
  targets are x-only).
- `sep_push_y_pre_exemption` = pre-sweep **post-projection** y minus nominal y
  (the separation component before any 0.12/0.5 share). The additional legacy
  swept request vector is reported separately as `sweep_correction_pre_share`.
- `sep_dx_internal = predicted_precommit_x - planned_end_x` (attack-projected),
  recorded by the shared segment; `sep_dx_endpoint = actual_dx - planned_dx` is
  the consistency diagnostic only. `planned_end_m` is recorded independently by
  the scheduler from the same carrier-only nominal integrator contract, so the
  gate-2(b) consistency check is not tautological.
- `min_swept_separation_m` is the 0.5 s emitted-beat interval minimum
  (start→end linear interpolation); the 0.1 s substep minimum is diagnostic only.

## Evidence

- `PROBE_COMMIT` is the commit containing this probe tree and the engine probe
  code; `MANIFEST.md` is detached (added in the freeze commit) and is excluded
  from `PROBE_TREE_SHA256`. `MANIFEST_SHA256` lives in
  `notes/s7b0b-freeze-record.md` (outside the probe tree).
- Raw JSON headers cite `PROBE_COMMIT`, `PROBE_TREE_SHA256`, `MANIFEST_SHA256`.
- `DEFAULT_BUILD_STREAM_SHA256` is the sha256 of `run/default_build_stream.json`
  (the S7b-0a default-build stream hashes/counts, all equal to `a777521`).
- `STRIPPED_SOURCE_SHA256` is the S7b-0a supplementary hash; the strip script
  (v2) removes both `S7B0A_TEST_ONLY_*` and `S7B0B_TEST_ONLY_*` blocks and the
  output is bit-identical to the S7b-0a value `9f7c0753…b1914e5`.

## Known diagnostic risk (not a calibration gate)

On pilot seeds 1–3 (outside every v12 window) gate 3 `p10` read below 0.90 with
the v12 `planned_dx` operator. Calibration is a §9 protection screen, not
selection; the analyzer reports gate 3 as a diagnostic. If the selection window
reproduces `p10<0.90` or `p99>1.052`, v12 §8.3 stop-lines apply.
