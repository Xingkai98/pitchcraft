# S7b-0b calibration STOP — errata and provenance (record-only)

- Date: 2026-12-14 (Asia/Shanghai; storage UTC 2026-12-13).
- Applies to `results/CALIBRATION_STOP_REPORT.md` at RESULTS commit
  `b4ba9d58d314b079d08318813ad5985011c2ef45`. That report is **not rewritten**;
  this file annotates it. The STOP is upheld.
- Scope: record-only. No gate/threshold/seed/analyzer/protection change, no
  waiver, no candidate switch, no selection/extension/terminal seed.

## 1. Named hashes and runtime

| item | value |
|---|---|
| `PROBE_COMMIT` | `eaa34742294101c54951604f5c5552eaf18f8e55` (`eaa3474`) |
| `FREEZE_COMMIT` | `bc404697e6ba4b70ad9be461d4918ad877e1557c` (`bc40469`) |
| `RESULTS_COMMIT` | `b4ba9d58d314b079d08318813ad5985011c2ef45` (`b4ba9d5`) |
| `PROBE_TREE_SHA256` | `bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20` |
| `MANIFEST_SHA256` | `c096356cd0aa5b8c2b462d9a63d8f94d6c8b7b2e22448ef01991fd8dd691126b` |
| `RESULTS_TREE_SHA256` | `da2fc37b59b8837f9293c50d26e685f1962272d49692f6da35bccef14a4ca491` |
| `PROTECTION_DECISION` (off) | `d65536696e045cb840c1cd9155923966bde261324f09ff27455a5d2c48e65741` |
| `PROTECTION_DECISION` (on) | `9ba7569d7da3323c3d1d10fe6d74ad3d5e3e8ddc8aedec6f756e2f4e381c3d71` |
| `results/CALIBRATION_STOP_REPORT.md` | `203565271d495c2129618f66033a79a91e99e391e1fd25b0d735faa00d5dc6fd` |
| `results/calibration_off/CALIBRATION_REPORT.md` | `91f842fe4f7d518d12ca77134849b5a3d7e22e1d386c1c8028a44d0e229e6042` |
| `results/calibration_off/analysis.json` | `52bd1ee004d92082e041ab58bbee251320f4a2d3685578c451a293834a07ab1f` |
| `results/calibration_on/analysis.json` | `721775ad9db1b5496e4c03a4445199d73259f5bf42533a26432ae2cb7bd02dac` |
| `RESULTS_RECORD.md` | `1e50d4700c2497f852213c67c1db4dec71401b80da0c100c9f97843ad0109c89` |

- `RESULTS_TREE_SHA256` was re-verified over the 249 files under `results/`
  using sorted `relative_path \0 sha256(file) \n` with paths relative to
  `results/`. The tree is unchanged by this errata (this file lives outside
  `results/`).
- `PROBE_TREE_SHA256` was re-verified with
  `run/probe_tree_hash.py --root . --commit eaa3474…`: 162 files.
- Runtime/wallclock: the cargo test reports `finished in 104.91s` (off) and
  `finished in 104.44s` (on) for
  `cargo test --release --lib s7b0b_calibration_7201_7220 -- --ignored --exact --nocapture`
  with `DUR=5400` s. `PROTECTION_DECISION.date_utc` is
  `2026-12-13T21:08:46Z` (off) and `2026-12-13T21:11:13Z` (on); the results
  commit is `2026-12-14 05:11:29 +0800`.

## 2. Frozen-status contradiction in v12

- `notes/s7b-prereg-v12.md` still carries the stale header
  “Status: DRAFT v12 — NOT FROZEN”.
- The coordinator sign-off `notes/s7b-prereg-v12-signoff.md` (sha256
  `11ce6aecc776c8e170c0a4806a8597490edea0ba951ddb571a9052d423ebc6bc`)
  freezes v12 at the **pre-errata** sha256
  `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d`.
- A header-only freeze-status errata was added to the prereg; no gate or
  process text was rewritten. Annotated sha256:
  `84c00380d63597f286d21e57cc819ebffc9f2849c4e4a6912561eb171f0c570f`.
  The frozen artifact remains the pre-errata bytes; the sign-off is the
  authority over the stale header.

## 3. Off-stage stale “no ON rerun” statements (provenance preserved)

- `results/calibration_off/CALIBRATION_REPORT.md` §9 and STOP say the
  protection-ON rerun and positive-control certification “were not started”
  and end with “**STOP/new version; no ON rerun, no selection, no terminal**”.
- `results/calibration_off/PROTECTION_DECISION.json` `stop_reason` ends with
  “no ON rerun, no selection/terminal”.
- Those statements were accurate when the off-stage report/decision was
  authored, before the ON rerun decision. The protection-ON rerun was then
  executed on the same frozen `PROBE_COMMIT` with no post-seed code change;
  its evidence is `results/calibration_on/` at RESULTS `b4ba9d5`. Both the
  off-stage statements and the actual ON run are preserved as provenance; no
  off-stage artifact was rewritten. The ON outcome is the second STOP reason
  (post-exemption STOP), not a contradiction of the probe STOP.

## 4. G1/G2/G3/G4 are selection-stage risks, not calibration STOP outcomes

Calibration is the v12 §9 protection screen, not selection; the hard gates
apply in selection (7221–7260). The following are recorded as
**selection-stage risks**:

- G1 last-`u_post` 1/7.
- G2 budget 0/3 fails (A′/C′).
- G3 p10 0.8350/0.8360 (<0.90).
- G4 distance 15/9.
- G5 passes; G8 (off) 40/62 is expected for the protection screen.

They are not added to the three STOP reasons and do not by themselves prove
mechanism infeasibility. Any fresh selection `G3 p10<0.90` or `p99>1.052` is
STOP/re-derive under v12 §8.3.

## 5. Instrumentation defects and the probe hook gap

### 5.1 pass_caught hook gap (STOP reason 1)

- The segment-mode `tick_inner` shot-setup creation at `engine/src/lib.rs:9484`
  calls `start_shot_setup` without `on_drive_start`.
- The hooked legacy site (`engine/src/lib.rs:11846–11852`) is guarded by
  `!st.segment_mode`, so the segment-mode `--lib` probe never reaches it.
- Observed: 332/355 drives have `origin=open_play`; `pass_caught=0`. The v12
  §14 anti-vacuity floor fails. This is a missing population, not a
  seed-window absence.
- No post-seed probe change was made (v12 §14/stop-line 15 => STOP/new
  version). This is a probe implementation defect, not evidence that the
  mechanism is infeasible.

### 5.2 R1 decomposition instrumentation defects (diagnostic)

- `sep_push_y` was `raw_actual_end_y - start_y`; v12 §8.7 defines it as
  `raw_actual_end_y - nominal_end_y`. Using `start_y` conflates nominal /
  kinematic `dy` with the separation component.
- `kin_dy` was hardcoded `0.0`; v12 defines `nominal_end_y - start_y`.
- `sep_push_y_pre_exemption` was `post_projection_end_y - start_y`, which
  includes kinematic `dy`; it should be measured against `nominal_end_y`.
  Therefore the natural-contact reading (199/310) cannot be cited as pure
  separation evidence.
- `swept_carrier_delta_y` recorded the whole-segment carrier net displacement
  (`end - start`), not the applied swept-correction total.
- `R1_total = raw_actual_end_y - start_y` is the v12 hard gate and is not
  affected as the STOP basis (A′ 1.316411/1.971857 m, C′ 1.412741/4.732292 m).
  The decomposition defects do not change the three STOP reasons; they make
  the component diagnostics unusable and are to be fixed in the v13
  instrumentation.

## 6. Seed-window and change provenance

- 7201–7220 are **consumed**: 20 seeds × A′/C′, off and ON; no extension.
- 7221–7260 (selection), 7261–7300 (extension), and 7301–7500 (terminal) were
  not run: no selection/extension/terminal seed ran.
- No post-seed change to the probe tree, gates, analyzer, seed lists, or
  candidates; no candidate switch; no waiver; no protection sign-off.
- The main tree was untouched by the probe worktree; no push.

## 7. The three STOP reasons (unchanged)

1. **Probe failure:** the segment-mode pass-caught ShotSetup creation path is
   unhooked in the frozen `PROBE_COMMIT`; `pass_caught=0` and anti-vacuity
   floors fail; calibration has no extension.
2. **Protection ON cannot restore R1:** post-exemption R1 still exceeds
   0.10/0.30 (A′ 1.316411/1.971857 m; C′ 1.412741/4.732292 m); 0 decisions
   used the 0.12 share and no 0.5 fallback occurred, so §8.7/§9 require
   STOP/redesign.
3. **Gate 8 is vacuous under ON** (no 0.12-share decision) — §14 STOP.

See `notes/s7b0b-stopped.md` for the STOP record and the v13 mechanism/gate
path.
