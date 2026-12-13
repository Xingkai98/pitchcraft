# S7b v15.1 design freeze 签收（2026-12-14）

- **Frozen doc**: `notes/s7b-prereg-v15.1.md`
  sha256 `a6f936623e0529c83fa11745d0dd81905ac0e3dfed2512d9012e24bcf504abcb`
- **Changelog**: `notes/s7b-prereg-v15.1-changelog.md`
  sha256 `29e265e3c4ba967035706318e6436f271135c292c7302b67f7642df096912bf1`
- **Base**: code `a12daec`/`5ee42ee`（engine behavior `a777521`）；v12 frozen
  pre-errata `4134826a`，annotated `84c00380` **字节不变**；v15.1 pointer 记录在
  `notes/s7b0b-stopped.md` 与 tasks 6.36，不回写 v12 prereg。
- **Supersedes**: v12/v13/v14 作为 S7b active contract；v12 STOP record
  `849dec13…` 保留为历史 provenance。

## 三路独立零上下文签收

| lens | verdict | scope |
|---|---|---|
| mechanism | **PASS v15.1** | S1 remainder/aggregate、K_i max form、94% counterfactual、A3/A3-alone、G3 no-exclusion、carrier residual/clipping |
| gate/statistics | **PASS v15.1** | G8.4 三字段非 tautology、K_i forced/joint 0.10/0.19/0.24、G3 4.203125/0.9737、floors/power/freshness |
| process/evidence | **PASS v15** | design/probe freeze 分离、pilot scope、freshness 白名单、S6 scope、hashes |

原始 lens 输出为外部 session artifacts [P2]；本 note 记录签收与 coordinator resolution。

## Design-freeze DoD

- 设计 artifacts：prereg/changelog/opinions/signoff/scope/freshness **设计**；
- **不含** analyzer/gates/self-test/manifest/`V13_PROBE_COMMIT` clean（这些属 probe freeze）；
- 设计侧 seed/candidate matrices 与 stop-lines 已冻结；
- v12 字节未改；v15.1 为 active contract。

## Implementation pins（probe freeze 前落实）

1. per-pair residual 用 `pair_requested_m - pair_net_applied_m`（或等价）单独命名，
   不得与 per-decision `carrier_y_residual_m = sep_push_y_i - carrier_y_net_m` 混用。
2. forced disturbance 的 `vy0=0.65/0.75` 必须记录构造出的 `kin<=0.10`；否则机制 STOP。
3. 所有新数字带仓内指针或本仓内不可自证标签；freshness scan 按 v15.1 白名单/负控制。

## Next

1. **Probe freeze**：fresh v15.1 probe（pass-caught hook、R1 分解、S1/A3/C1、analyzer/gates/
   self-test、manifest/PROBE_TREE/freshness hashes），identity/self-test 绿后我签 probe freeze。
2. **Pilot 6881–6883**：只在 design + probe freeze 后；pilot STOP 仅 A″/C″ 的 mechanism/G3/G8，
   ablations report-only。
3. **Calibration 6801–6840+6880** → separation-mechanism sign-off → terminal baseline →
   3·SE thresholds → selection 6901–6940 → terminal 7001–7200 → S7b-engine。
   selection/terminal 前不得跑；7201–7500 reserved；S6 仍 STOPPED。
