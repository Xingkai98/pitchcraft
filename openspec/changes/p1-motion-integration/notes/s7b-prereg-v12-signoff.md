# S7b v12 预注册签收（2026-12-14）

- **Frozen doc**: `notes/s7b-prereg-v12.md`
  sha256 `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d`
- **Changelog**: `notes/s7b-prereg-v12-changelog.md`
  sha256 `aa74689727fedc353a9bda910c6edc30c4f5452366f2ce5fd073dae483081f1b`
- **Base**: engine/probe branch `a7775211d65ee4d904fc9ca3d043b4ac1006aa70`
  (S7A_FINAL_SHA); records/prereg/opinions on `494eedc`.
- **Supersedes**: `notes/s7b-prereg.md` v5 S7b-0 strict execution; see
  `notes/s7b0-stopped.md` and `notes/probes/s7b0/s7b0-report.md` §0 ERRATA.
  v5 remains as historical text; v12 is the active S7b-0 contract.

## Independent reviews

| lens | verdict | scope |
|---|---|---|
| gate physics | **PASS v12** | gate-1 steady nominal-relative; gate-2 two-sided `sep_dx_internal` + endpoint consistency; gate-4 `backward_push_sum`; gate-8 R1/0.5s swept/pre-share contact. Gate-3 thin margins and gate-8 12%/0.5 feasibility registered as STOP risks. |
| probe fidelity | **PROBE-READY v10/v11**, v12 unchanged structurally | S7b-0a Off/Probe single call site; 12 identity tests; `--lib` probe; schema/accessors; PROBE/RESULTS tree hashes. |
| process/power | **FREEZE-READY v10/v11**, v12 unchanged structurally | staged freeze; fresh 7301–7500 terminal; 3·SE table (0.024…0.107); freshness scan; stop-line carve-outs; no 0.02/600-seed/401–600 fallback. |

Raw review outputs are external session artifacts [P2]; this note records the
three verdicts and the coordinator resolution. The reviews were zero-context,
independent, and read-only.

## Coordinator sign-off

1. **Freeze v12** as the S7b-0 prereg. The v5 S7b-0 strict execution and its
   gate table are invalidated; the v5 STOP is upheld but does not prove
   mechanism infeasibility.
2. **Authorized revisions**: fresh terminal window 7301–7500 and the signed
   3·SE terminal table (0.024…0.107), with the sensitivity loss
   (~50 % power at the threshold; ~325 seeds for 80 % power on high-variance
   metrics) explicitly accepted. No absolute L1 band, physical gate, or
   threshold is relaxed; final S7b L1 remains report-only.
3. **Authorize S7b-0a** behavior-preserving refactor before S7b-0b:
   `shot_setup_mode Off|Probe`, `carrier_precision`/`swept_light` default-off,
   shared production segment, 12 identity tests, `--lib` probe. Identity
   failure => STOP, no engine behavior change without review.
4. **Staged order**: initial freeze -> S7b-0a identity -> calibration
   7201–7220 -> protection sign-off -> terminal baseline 7301–7500 ->
   threshold sign-off -> selection 7221–7260 -> terminal candidate.
   No candidate-selection seed before the earlier stages; any post-selection-
   seed change => new version/IDs/full rerun; no candidate switch; no waiver;
   no post-hoc mask.
5. **STOP risks** (no waiver): gate-3 thin margins; gate-8 12 %/0.5 swept/R1
   infeasibility; fresh G1 last-`u_post`/G5a failure; fresh terminal SE
   >1.25x proxy; all-player 200-seed runtime >6 h. Fresh probe failure =>
   STOP, not selection.
