# S7b v16.1 pre-freeze errata (r1)

> Status: **ERRATA DRAFT — NOT A FREEZE.** Companion to `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r1.md`.
> The §0 sha256 values are the pre-normalization before values; the canonical copies are
> path-normalized and their after hashes are in errata r2 §7. No repo edit, no cargo/build, no seed run. This errata closes the new must-fixes from the
> v16.1 probe review (NF1–NF5), mechanism review (M1–M6), and the process residuals without
> changing any physical threshold or candidate mechanism. It is read-only work in `/tmp`;
> `/root/code/pitchcraft` remained at `684bc76` and clean.

## 0. Inputs, outputs, hashes

| item | value | label |
|---|---|---|
| input prereg v16.1 | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1.md`, 1504 lines, sha256 `e374cf02704a6cbf1995bc74708f5a6e6d8a7d79fd1c4c365cc9b4012bbe7bb0` | [P1] |
| output prereg r1 | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-r1.md`, 1741 lines, sha256 `cf5ff25cf1ec11614f7d148541148323c7ba07dbaedcaccb2a1a5a2291c43c6e` | [P1] |
| changelog (not modified) | `openspec/changes/p1-motion-integration/notes/s7b-prereg-v16.1-changelog.md`, 183 lines, sha256 `9448b61264ec6ee36717c41d8d3abb1ee0f76b45d82dae3479af098fd4167249` | [P1] |
| input response matrix | `openspec/changes/p1-motion-integration/notes/s7b-v16.1-response-matrix.md` before update, 66 lines, sha256 `b63d1dc077f74e51833cd272b9dcd2a52113d902f17bbfdbdd82f4a024c845f3` | [P1] |
| output response matrix | `openspec/changes/p1-motion-integration/notes/s7b-v16.1-response-matrix.md`, 98 lines, sha256 `87070b47ccceab1613b9bf47c4daef541875eae176f3dc57b547fda74b9bdf00` | [P1] |
| probe review input | `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16.1-review-probe.md`, sha256 `a239fab503d9e7d61c76c79603e796e43dffea8da083b89ff35d58674dda607e` | [P1] |
| mechanism review input | `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16.1-review-mechanism.md`, sha256 `04bffcfc226ccc95d05fb3cfd5b5f6f8f9ca5e5ee3ec62380dca95b79f9b1d7e` | [P1] |
| process review input | `openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/opinions/v16.1-review-process.md`, sha256 `4b13ba19ec47593cfc994ff10f9994130d233eb03a2fba97cb6e101ae6ae182a` | [P1] |
| repo base (read-only) | `/root/code/pitchcraft`, HEAD `684bc769207dafa16a3aca562a7b96b4357e8ff5`, tree `2b8623ec1240203f156244790b3c034919f0168d`; `git status --porcelain` empty | [P1] |
| v15.1 / v12 frozen bytes | v15.1 prereg `a6f93662…`, changelog `29e265e3…`, signoff `f8a3545d…`, freeze errata `e2874dd8…`; v12 annotated prereg `84c00380…`; not modified | [P1] |

The errata's own sha256 is reported in the delivery message after the final write (a file cannot
contain its own stable hash).

## 1. Scope statement

**No physical threshold changed.** `0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE` and the L1
bands are untouched. `0.60` is not a physical threshold; it was already only an instrumentation
STOP and is now labelled as a frozen v15.1 [P3] setting (M3). `0.165` and the `0.80` total
instrumentation guard are unchanged. No v15.1/v12 frozen byte is rewritten. No repo file was
edited.

**No candidate mechanism changed.** M1's phase law, A16/C16/B16 x-laws, S1 shares/caps, K_i,
C_TRACK, G3 population/thresholds, and all arm definitions are unchanged. The one substantive
change is the **G8.5 reference population**: the quality gate is now measured against a no-S1
reference that keeps other players present and moving (M2 blocker fix), rather than the
carrier-only no-separation reference. This is a gate-reference/instrumentation definition, not a
mechanism or physical-threshold change; the carrier-only reference remains for G8.2/G4 and as a
diagnostic, and the absolute 0.60 instrumentation now covers the actual and both references.

## 2. Item-by-item closure

Line numbers are 1-based. “v16.1 Lx” is the input prereg line; “r1 Lx” is the output line.

| item | v16.1 issue / lines | r1 change / lines | status |
|---|---|---|---|
| **NF1 / M1** layer sign/closure | §4.3 v16.1 L630–633 defined `carrier_y_layer_m = carrier_y_aggregate_m` and called it signed; L641–650 mixed aggregate 0.013113 with net 0.001992 and other ~0.203; §4.8 L833 and §13 L1337 disagreed (other ≈ −0.214920 vs −0.203799) | §4.3 r1 L723–777, key block L746–748 and example L752–771: `carrier_y_layer_m = carrier_y_net_m` (signed); `carrier_y_aggregate_m` explicitly unsigned hard/joint reading (`motion.rs:749`); closure `other = -0.216415866 - 0.001992111 - (-0.014608817) = -0.203799160`; aggregate/net/other/total fixture; `layer_sign_convention` names net vs unsigned; no gate uses the closure. §4.8 r1 L975; §13 r1 L1551. | **CLOSED** |
| **M2** G8.5 other-player false-STOP (blocker) | §4.4 v16.1 L654–692 set the quality gate `max_abs_y <= max_abs_y_no_sep + 0.165` against the carrier-only reference; the 0.165 covers carrier authority 0.10 + C_DISC 0.065, but the pilot other-player layer is ~0.203, so a legal other-player contact can false-STOP A16/C16 | §4.1 r1 L582–610: new **no-S1 other-player reference** (`ref_no_s1_beat_y`): shadow replay from the full 22-player drive-creation snapshot, M1 carrier law with carrier target recomputed from the shadow state, other players use the same `st.targets` and the ordinary solver separation, `s7b0c_s1_configure(false, …, Some(ALIGN_THRESH))` (S1 carrier share/cap off, M1 align on), no RNG/writes. §4.4 r1 L778–832: gate `max_abs_y <= max_abs_y_no_s1 + 0.165 + KIN_EPS`; the residual is the carrier S1 layer; `max_abs_y_no_sep` stays G8.2/G4/diagnostic. Absolute 0.60 hard instrumentation on `max_abs_y`, `max_abs_y_no_s1`, and `max_abs_y_no_sep`. Forced other-player contact fixture §3.5 r1 L497–513; schema §5.3 r1 L1051–1063; implementation impact §5.5 r1 L1105–1122. 0.165 and 0.80 not raised. | **CLOSED** |
| **M3** 0.60 provenance | §4.4 v16.1 L656–657 and L667–669 called 0.60 “[P1 carried]”; v15.1 §13 labels it [P3] with no derivation, and §0.4 L124–127/§1.1 L157–166 omitted it from the carried list | §0.3 r1 L91–94; §0.4 r1 L132–135; §1.1 r1 L172–176; §4.4 r1 L780–783; §13 r1 L1558: 0.60 is a frozen v15.1 **[P3] setting** with no written derivation, used only as an explicit instrumentation STOP on the actual and both references; it is not in the carried physical-threshold list. | **CLOSED** |
| **M4** turn-zero K fixture | §4.2 v16.1 L593 pinned K=0.594845344204 for `v=2.0, v0y=1.0, theta=π`; that value belongs to the `v0x=1.732051, v=2.000000167` row; exact turn-zero K is 0.594845331184 | §4.2 r1 L688 (state table) and L709 (fixture table): turn-zero state pinned `v0x=√3, v0y=1, v=2, offset=0, rem=10, theta_err=π`, K=0.594845331184; the `v0x=1.732051` row keeps 0.594845344204; §13 r1 L1557 lists both. kin=0, so no functional pass/fail impact. | **CLOSED** |
| **M5** G8.5 reference sentence | §4.4 v16.1 L689–691 said the 0.733/0.108/0.541 references “would fail the 0.60 guard if reproduced”; only 0.733 exceeds 0.60 | §4.4 r1 L827–830: all three actual values 0.679343/0.752993/0.688427 and the 0.733 carrier-only `max_abs_y_no_sep` reference exceed 0.60; the 0.108/0.541 carrier-only references do not. The v16.1 no-S1 reference is [P4] and the same 0.60 instrumentation applies. | **CLOSED** |
| **M6** provenance pins | v16.1 “6882 drive 7/2” had no index convention (§2.3 L305, §4.3 L642, §4.4 L675); near-target/high-speed fixtures lacked `v0x`/`v0y` (§4.2 L579–599); `r` in the §3.2 `d-r` law was undefined | §2.1 r1 L278–281: 0-based `drive_docs`; “drive 7”=`drive_docs[7]` t=1693.5, “drive 2”=`drive_docs[2]` t=820. §3.2 r1 L377–382: `d` is the Euclidean target distance, `r=0.25` for precision A16/C16/B16 and `r=1.0` otherwise, `max(d-r,0)`. §4.2 r1 L668–692: full `(v0x,v0y,v,offset,rem,theta_err)` table; near-target `v0x=4.989312361572114, v0y=-0.326744791333684`, high-speed `v0x=9.487969628403047, v0y=0.477945949351341`, with `h=atan2(-offset,rem)-theta_err`; K uses `\|v0y\|`. §4.4 r1 L804 repeats `drive_docs[2]`. | **CLOSED** |
| **NF2** freshness whitelist | §6.2 v16.1 L991–1009 whitelisted the v15.1 manifest/seed lists/FREEZE but not `engine/src/s7b0c_probe.rs`, `notes/probes/s7b0-v15/run/*`, or `notes/probes/s7b0-v15-results/pilot/*`; the full-repo scan hits 6881–6883/7201–7220 there | §6.2 r1 L1173–1189: `HISTORICAL_CONSUMED` class, path+hash frozen, enumerated in `HISTORICAL_CONSUMED_V16_SHA256` and `DEFINITION_PATHS_V16`; the paths are `engine/src/s7b0c_probe.rs`, `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/run/*`, and `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15-results/pilot/*` (the short `notes/...` form is relative to the change root). 6881–6883/7201–7220 are consumed evidence; the independent scan still requires **0 fresh uses in 6801–7500**; a new/unlisted file is `USE`. §7.1 r1 L1239 and §9 r1 L1381 add the hash. | **CLOSED** |
| **NF3** runtime | §8 v16.1 L1126–1131 defined `T_pilot=21c+T_forced` but wrote `T_total=...=423c+T_base`, dropping `T_forced`; the 2191.63 s and 3× figures inherited the slip | §8 r1 L1321–1331: `T_total=423c+T_forced+T_base`; at c=2.85 s `423c+T_base=2191.63 s ≈36.53 min` **excludes measured T_forced** and the total is `2191.63 s + T_forced`; 3× `4602.73 s ≈76.71 min` excludes the forced cost and the conservative projection is `4602.73 s + 3*T_forced`; terminal 1710 s has no forced term; `T_pilot_timebox`/`T_total_timebox` already carry `T_forced` through `T_pilot`. `T_forced` is [P4] measured and frozen in `RUNTIME_BUDGET_V16_SHA256`, not assumed. §13 r1 L1563. | **CLOSED** |
| **NF4** pseudocode/forced | §5.1 v16.1 L848–853 wrote `summary/<arm>/aggregate.json` after the arm loop with `arm` out of scope; completeness was `forced_collected==1`; test-the-test fixture source unstated | §5.1 r1 L990–1016: pseudocode fixed seeds, per-arm aggregate in a second `for arm in [...]` loop after the seed loop (arm in scope); `run_forced_control()` writes `forced/<level>/{raw,status}.json`; completeness `arms_collected==7`, `raw_files==21` (7×3), `forced_levels_collected==6` for `{0.2,0.3,0.4,0.65,0.70,0.75}`, per-level raw/status; test-the-test uses synthetic seven-arm + six-level forced records and asserts all arms/levels. §5.2 r1 L1027–1029 adds `forced_levels_collected`. | **CLOSED** |
| **NF5** pilot seeds | §5.1 v16.1 L848–854 and §7.2 L1093–1098 left the adaptive loop and the “2× margin” rule underspecified; §4.5 L732–736 used n<10→6842/6843 | Fixed schedule chosen (the probe review's preferred option): §5.1 r1 L990 `for seed in [6841,6842,6843]`; §4.5 r1 L873–876 fixed three seeds, pooled n<10 after 6843 is an inconclusive STOP/new design; §7.2 r1 L1285–1291 all three seeds unconditional, all seven arms + six forced levels each, no adaptive continuation, no fourth seed, pooled gates after collection. The 2× margin rule is removed. No gate change. | **CLOSED** |
| **Process PR1** family-wise 0.024 | §8 v16.1 L1151 labelled the OC family-wise 0.024 ambiguously; the 11-metric independent normal is ≈0.0147 | §8 r1 L1356–1362: explicitly states 0.024 is the **v12 §11.2 bootstrap** value; `1-(1-0.001350)^11 ≈ 0.01475` is a diagnostic only; §13 r1 L1563 and §14.4 item 5 carry the same provenance. | **CLOSED** |
| **Process PR2** `pair_d_actual_min_m` | §4.6 v16.1 L776 prose said actual distances include “pre/post substep and the 0.5 s swept interval”, while the formula L767 is substep-only; the 0.5 s swept gate is G8.6 | §4.6 r1 L916–923: `pair_d_actual_min_m` is the minimum over the decision's integrated 0.1 s substeps, substep-only; the 0.5 s swept reading is the separate G8.6 `min_swept_separation_m`. §5.3 r1 L1060–1063 repeats substep-only. | **CLOSED** |
| **Process PR3** owner/tasks freeze-prep | Process review residual: the owner artifact and tasks 6.39/6.40 could read as open design choices | §14.1 r1 L1588–1592: the owner signature, tasks 6.39/6.40, and the design/probe freshness scans are design-freeze actions (freeze-prep), not open design choices; they do not re-open V16.1-D1…D5. §14.5 r1 L1720–1723: no open design decision remains. | **CLOSED** |
| **Errata #7** fixture-state completeness | §4.2 v16.1 L579–599 gave K/pass values without full `v0x/v0y/v/offset/rem/theta_err` for several fixtures; near-target/high-speed states were implied | §4.2 r1 L668–692: full fixture-state table for all 13 fixtures/mutations, including the constructed-pre-state caveat (theta_err/kin are oracle inputs) and the near/high velocity-along-heading formula; each K reproduces from the pinned state and constants. | **CLOSED** |
| **Errata #13** C_TRACK envelope | Conditional instruction: if the mechanism review found a concrete large-`\|offset\|`/small-`rem` underbound, use `d_i=hypot(rem_i,offset_i)`; otherwise keep `rem` and its rationale | §4.2 r1 L647–659: mechanism review found no concrete underbound; `rem_i` retained. Added rem/d upper-bound rationale: the Phase C perpendicular y drift is at most `sqrt(2*A_BRAKE*rem)*DECISION_DT*sin(ALIGN_THRESH)` because `cos(alpha)=rem/d`; the along-line y motion is the `\|offset\|` term. Fixtures unchanged; a silent rem→d swap is red. | **CLOSED** |

## 3. Conflict resolutions

| conflict | sides | chosen resolution |
|---|---|---|
| G8.5 reference population | v16.1/probe PrMF6/MMF2 accepted the carrier-only `max_abs_y_no_sep` reference; mechanism M2 shows the 0.165 allowance does not cover the pilot ~0.203 other-player layer | **M2 wins**: the gate baseline is the no-S1 reference with other players present/moving; the carrier-only reference is retained for G8.2/G4/diagnostic. This is the only substantive change and is a reference/instrumentation fix, not a threshold or mechanism change. 0.60 is applied to the actual and both references. |
| Pilot seed schedule | Probe NF5 preferred fixed 6841–6843 but allowed a fully specified adaptive rule | **Fixed schedule chosen**: 6841–6843 unconditional, seven arms + six forced levels each, no adaptive continuation; pooled gates after collection; n<10 after 6843 is an inconclusive STOP. |
| 0.60 label vs hard-stop role | Process MF2(c) required demotion/justification as instrumentation; mechanism MF2 wanted a hard guard; mechanism M3 required the [P3] provenance label | **Both retained**: 0.60 remains a **hard instrumentation STOP** on the actual and both references, explicitly labelled frozen v15.1 [P3] with no physical derivation and not the quality gate. |
| C_TRACK `rem` vs `d` | Errata item 13 allowed a `d` substitution only on a concrete underbound; mechanism MMF1 found the `rem/d` geometry valid | **Keep `rem`**: no concrete underbound; the rem/d upper-bound rationale is pinned; fixtures unchanged; a silent rem→d swap is red. |

## 4. Verification performed (read-only)

- Recomputed the 6882 drive 7 decision 1 layer example from the frozen pilot raw at `684bc76`:
  `sep_push_y=-0.216415865682`, `carrier_y_aggregate_m=0.013112625936`,
  `carrier_y_net_m=0.001992111426`, teammate sum `-0.014608817125`;
  `other=-0.216415866-0.001992111-(-0.014608817)=-0.203799160`. Confirmed `drive_docs[7]`
  `t_start=1693.5` and `drive_docs[2]` `t_start=820`.
- Recomputed the K fixtures and states with `-I` Python from the pinned constants:
  0.916720331184, 0.910903023492 (A_LAT-mutation oracle), 0.594845344204 (v0x row),
  0.471603143684, 0.482540643684, 0.851720331184 (C_DISC-omitted), 0.481660631274,
  0.993320840468, 1.180782831184, 0.477665642903, 0.065; turn-zero K=0.594845331184.
  Near-target `v0x=4.989312361572114, v0y=-0.326744791333684`; high-speed
  `v0x=9.487969628403047, v0y=0.477945949351341` reproduce K exactly with
  `h=atan2(-offset,rem)-theta_err`.
- Verified the historical freshness paths exist at `684bc76`:
  `engine/src/s7b0c_probe.rs`, `openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/run/*`,
  and `.../notes/probes/s7b0-v15-results/pilot/*` (raw/CSV/PILOT_DECISION/analysis/HASHES); the
  v15.1 `run/DEFINITION_PATHS.json` already hashes the probe source and run files. No new seed
  use was performed; the authoritative scan remains the design/probe-freeze §6.2 scan.
- Verified the runtime arithmetic: `423*2.85=1205.55`, `+986.08=2191.63 s`; `423*8.55=3616.65`,
  `+986.08=4602.73 s`; `200*8.55=1710 s`. `T_forced` is [P4], so the corrected totals are
  expressed as `2191.63+T_forced` and `4602.73+3*T_forced`.
- Verified `1-(1-0.001350)^11≈0.014750`; family-wise gate value remains the v12 §11.2 bootstrap
  0.024.
- No repo edit, no cargo/build, no seed run. `git -C /root/code/pitchcraft status --porcelain`
  empty; HEAD `684bc76`.

## 5. Residual open items

**None design-side.** V16.1-D1…D5 remain resolved by r1 §14.3. The only outstanding items are
pre-declared freeze-preparation actions, not design choices:

1. Three fresh zero-context freeze-readiness opinions (design-freeze gate).
2. Signed `OWNER_SCOPE_FALLBACK_V16_SHA256` at
   `notes/s7b-v16-owner-scope-fallback.md`; unsigned/default leaves S7b STOPPED.
3. Tasks 6.39/6.40 entries (freeze-prep; not yet present at `684bc76`).
4. Design and probe freshness scans (including the new `HISTORICAL_CONSUMED` class) and the
   independent 0-fresh-use scan.

The new no-S1 reference values (`ref_no_s1_beat_y`, `max_abs_y_no_s1`,
`max_beatwise_diff_m`), the forced other-player fixture readings, and `T_forced` are **[P4]**
measurements to be filled by the probe/pilot; they are not open design choices and do not change
any threshold.

## 6. Frozen-byte and threshold statement

No physical threshold was changed: `0.30`, `0.25`, `0.10`, `0.80`, `2.2`, `2.14`, `0.90`,
`1.052`, `3·SE` (and the L1 bands) are untouched. `0.165` and the `0.80` total instrumentation
guard are unchanged. The v15.1 prereg/changelog/signoff/freeze-errata and v12 annotated prereg
bytes are not rewritten. No candidate mechanism, arm, or K_i law was changed. The G8.5
reference population changed from carrier-only to no-S1-with-other-players as required by M2;
this is a gate-reference/instrumentation fix, not a physical threshold or mechanism change.
