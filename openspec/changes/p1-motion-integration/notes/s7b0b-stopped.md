# S7b-0b STOP record and v13 path (2026-12-14)

- **Status: STOP upheld.** Record-only; no waiver, no candidate switch, no
  coordinate restore, no post-seed probe/gate change, no push.
- **Authority:** `notes/s7b-prereg-v12.md`, frozen by the coordinator sign-off
  `notes/s7b-prereg-v12-signoff.md`
  (sha256 `11ce6aecc776c8e170c0a4806a8597490edea0ba951ddb571a9052d423ebc6bc`)
  at the pre-errata sha256
  `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d`.
  The prereg header now carries a header-only freeze-status errata; annotated
  sha256 `84c00380d63597f286d21e57cc819ebffc9f2849c4e4a6912561eb171f0c570f`.
  Gate/process text is unchanged.
- **Stage:** S7b-0b calibration 7201–7220, A′/C′, protection off and ON, on
  the same frozen `PROBE_COMMIT`. Calibration is the v12 §9 protection
  screen; selection/extension/terminal did not run.

## 1. Provenance

| item | value |
|---|---|
| `PROBE_COMMIT` | `eaa34742294101c54951604f5c5552eaf18f8e55` (`eaa3474`) |
| `FREEZE_COMMIT` | `bc404697e6ba4b70ad9be461d4918ad877e1557c` (`bc40469`) |
| `RESULTS_COMMIT` | `b4ba9d58d314b079d08318813ad5985011c2ef45` (`b4ba9d5`) |
| `PROBE_TREE_SHA256` | `bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20` |
| `MANIFEST_SHA256` | `c096356cd0aa5b8c2b462d9a63d8f94d6c8b7b2e22448ef01991fd8dd691126b` |
| `RESULTS_TREE_SHA256` | `da2fc37b59b8837f9293c50d26e685f1962272d49692f6da35bccef14a4ca491` |
| `PROTECTION_DECISION` off | `d65536696e045cb840c1cd9155923966bde261324f09ff27455a5d2c48e65741` |
| `PROTECTION_DECISION` on | `9ba7569d7da3323c3d1d10fe6d74ad3d5e3e8ddc8aedec6f756e2f4e381c3d71` |
| `CALIBRATION_STOP_REPORT.md` | `203565271d495c2129618f66033a79a91e99e391e1fd25b0d735faa00d5dc6fd` |

- Runtime: 104.91 s (off) and 104.44 s (on) cargo-test wallclock (`DUR=5400`
  s); decision timestamps `2026-12-13T21:08:46Z` (off) and
  `2026-12-13T21:11:13Z` (on).
- Detailed errata: `notes/probes/s7b0-v12/CALIBRATION_STOP_ERRATA.md`.
- Invalidated probe archive: `notes/probes/s7b0-v12/harness/` (test-only
  source copy and `lib.rs` patch; not production code).

## 2. What ran and what the three STOP reasons are

7201–7220 were consumed (20 seeds × A′/C′, off and ON). No selection
(7221–7260), extension (7261–7300), or terminal (7301–7500) seed ran. There
was no post-seed probe/gate/analyzer/seed/candidate change and no protection
sign-off.

The three STOP reasons are unchanged:

1. **Probe failure in the frozen `PROBE_COMMIT`.** The segment-mode
   pass-caught ShotSetup creation path (`engine/src/lib.rs:9484`) has no
   `on_drive_start` hook; all recorded drives are `origin=open_play`
   (332/355) and `pass_caught=0`. The v12 §14 anti-vacuity floor fails and
   calibration has no extension; §14/stop-line 15 => STOP/new version.
2. **Protection ON cannot restore R1.** Post-exemption R1 is still
   A′ 1.316411 m per decision / 1.971857 m cumulative, C′ 1.412741 m /
   4.732292 m, above 0.10/0.30. The legacy swept layer was invoked but
   applied no share (0 decisions at 0.12, no 0.5 fallback), so §8.7/§9
   require STOP/redesign.
3. **Gate 8 is vacuous under ON** (0 decisions with the 0.12 share) — §14
   STOP.

The R1 decomposition instrumentation was also defective (see the errata):
`sep_push_y` used `start_y` instead of `nominal_end_y`, `kin_dy` was
hardcoded 0, `sep_push_y_pre_exemption` included kinematic dy, and
`swept_carrier_delta_y` recorded whole-segment net displacement rather than
the applied swept correction. These diagnostics are not citable; `R1_total`
itself is the v12 hard gate and remains the STOP basis. The natural-contact
floor reading (199/310) is not pure separation evidence.

G1 last-`u_post` 1/7, G2 budget 0/3, G3 p10 0.8350/0.8360, and G4 distance
15/9 are **selection-stage risks**, not calibration STOP outcomes. Calibration
is the §9 screen; the hard gates apply in selection.

## 3. Three independent opinions and resolution

The following are external session artifacts **[P2]**, summarized here for the
record; they are not self-provable in this repo.

1. **Mechanism/gate BOTH.** The STOP is not probe-only: the mechanism and the
   gate definition both need work. A probe-only rerun would only reproduce the
   same STOP.
2. **Probe hook + R1 decomposition instrumentation defects.** The
   segment-mode pass-caught hook gap and the R1 decomposition defects are
   concrete implementation defects that must be fixed before the next
   measurement.
3. **v13 mechanism-first with gate split.** Move to a v13 measurement that
   changes the mechanism first (not a probe-only rerun), split gate 8 into
   end/kinematic/separation observables, use fresh seeds and new IDs, and do
   not descope.

Resolution: adopt the v13 mechanism-first + gate-split path, fix both the
probe hook and the R1 instrumentation, do **not** run a probe-only rerun, do
**not** descope, and do **not** claim mechanism infeasibility.

## 4. v13 path

### 4.1 Mechanism-first variants

Pre-register one axis per variant and measure them in the same fresh
calibration; do not substitute a probe-only rerun:

- **y-lock:** constrain the carrier's lateral (y) drift during the shot-setup
  segment so `R1_total` is bounded by construction, with separation
  corrections still allowed where the invariants require them.
- **align/brake-first:** align to the shot direction and brake before
  applying separation correction, so the kinematic component is reduced
  before any 0.12/0.5 share is considered.
- **carrier share variants:** treat the 0.12 and 0.5 carrier shares as
  mechanism variants, not only as a protection toggle; record the applied
  share, pre-share vector, and post-share R1/swept invariants.

### 4.2 Gate-8 split (end / kinematic / separation)

Split gate 8 into separately named observables, each with its own operator
and provenance:

- **end R1:** `raw_actual_end_y - start_y` (hard gate; 0.10 per decision,
  0.30 cumulative/end).
- **kinematic dy:** `nominal_end_y - start_y` (reported; policy pinned in the
  v13 prereg, not silently substituted for end R1).
- **separation push:** `raw_actual_end_y - nominal_end_y`, with the pre-share
  (`post_projection_end_y - nominal_end_y`) variant used for the
  natural-contact/vacuity floor.

The split must make the vacuity check explicit: a run with zero pre-share
separation contacts or zero 0.12/0.5 observations is STOP, not a pass.

### 4.3 Fresh seeds, new IDs, pilot

- Fresh windows **6801–6840 and 6880** (unclaimed in v12 §7.2; 7201–7220 are
  consumed and 6401–6800 are kept clean). The exact calibration/selection
  allocation is to be pinned in the v13 prereg before any seed.
- **New candidate IDs**; do not reuse A′/C′ or their IDs.
- **Pilot first**, then freeze the v13 prereg, then fresh calibration. No
  selection/terminal seed before the freeze and the intervening stage gates.
- Fix the segment-mode pass-caught hook and the R1 decomposition
  instrumentation in the v13 probe before the pilot; these are probe fixes,
  not a substitute for the mechanism-first variants.
- Take fresh zero-context opinions on the v13 mechanism/gate definitions.
  No probe-only rerun; no scope descope.

## 5. What is not claimed

- No claim that the S7b mechanism is infeasible.
- No claim that calibration passed or that any candidate passed selection or
  terminal.
- No waiver of the STOP reasons, no candidate switch, and no reuse of the
  consumed 7201–7220 window.

`tasks.md` 6.34 remains unchecked; S7b-engine/viewer remain unstarted.

## 6. v15.1 design freeze（2026-12-14）

S7b-0b 的 STOP 之后，mechanism-first 路径已冻结为
`notes/s7b-prereg-v15.1.md`（sha256 `a6f93662…`；changelog
`notes/s7b-prereg-v15.1-changelog.md`；签收
`notes/s7b-prereg-v15.1-signoff.md`），supersedes v12/v13/v14 作为 S7b
active contract，v12 prereg 字节保持不变（annotated `84c00380…` 仅留作
pre-v15.1 快照）。设计冻结只含设计 artifacts；probe freeze 与 pilot
6881–6883 是下一步。selection/terminal（6901–6940 / 7001–7200）在
pilot、calibration、separation-mechanism sign-off、baseline 与 threshold
签收前不得运行；7201–7500 reserved；S6 仍 STOPPED。
