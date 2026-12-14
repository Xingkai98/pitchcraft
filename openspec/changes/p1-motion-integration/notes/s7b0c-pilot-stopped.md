# S7b v15.1 pilot STOP（6881–6883，2026-12-14）

> 状态：**STOP（run-level）**。Pilot 只跑了 6881–6883、A″；冻结测试在 A″ assert
> 内 panic（`s7b0c_probe.rs:2330` “A"/C" pair infeasible ⇒ STOP”），C″/B″/A1/A2/
> A3-alone ablations 未跑。无 calibration/selection/extension/terminal seed；无
> post-freeze gate/seed/candidate 改动；无 waiver。Pilot 原始记录：
> `notes/probes/s7b0-v15-results/pilot/`（`PILOT_DECISION_SHA256=de3c525c…`）。

## 1. A″ pilot 读数（§7.2 scope）

| check | reading | threshold | result |
|---|---|---|---|
| G8.1 end shot-y | max 0.090875 | ≤0.30 | PASS |
| G8.2 no-sep end | max 0.084867 | ≤0.25 | PASS |
| G8.3 kin | **13 decisions fail**, worst +0.158017 | any >K_i | **STOP** |
| G8.4 carrier aggregate | max 0.055754 | ≤0.10 | PASS |
| G8.4 total sep guard | max 0.216416 | ≤0.80 | PASS |
| G8.4 joint | **7 decisions fail** | 0 | **STOP** |
| G8.5 max_abs_y | **0.752993**, 3 drives >0.60 | ≤0.60 | **STOP** |
| G8.6 | endpoint 0.400, swept 2.339958, proj 0, sep_inf 0 | pass | PASS |
| G3 per-seed (6882) | **p10=0.161443** | p10≥0.90 | **STOP** |
| G3 pooled (report) | n=112, p10=0.999587 | — | pass, not substituted |
| S1 | **16 pair_infeasible** (9/3/4); 602 real 0.12; 602 pairs; 61 clipped paired; fallback 0 | no infeasible | **STOP** |
| floors | per-seed + aggregate | — | PASS |
| integrity/runtime | 0 violations; 2.85 s/candidate-seed | ≤108 | PASS |
| G1/G2/G5 | report-only | — | pass |
| G4 | report-only | — | fail (10: exhausted/distance/index) |

## 2. STOP 判定与原因

- 首个冻结断言：A″ seed 6881 pair infeasible；独立地 A″ 还 fail G8.3(13)、
  G8.4 joint(7)、G8.5 max_abs_y(0.753)、S1(16 pair infeasible)、frozen per-seed
  G3(6882 p10=0.161)。按 v15.1 §7.3，A″ fail ⇒ run-level STOP。
- **pilot 测试设计缺陷**：冻结测试在 A″ assert 内 panic，未按 v15.1 “all
  ablations run even if A″ fails”跑 C″/B″/A1/A2/A3-alone；归因不完整。这是
  probe/pilot-test 缺陷，不是机制结论。
- **per-seed G3 vs pooled**：6882 p10=0.161，pooled p10=0.9996；需确认 v15.1
  的 G3 population 应是 per-seed 还是 window pooled，以及 pilot scope。
- **S1 pair infeasibility**：16 个真实 hard pair（post<2.2），不是 sign 假
  STOP；与 freeze-record residual（self-test seeds1/3）一致，pilot 复发。
- **G8.3/G8.5**：end-y 0.09 通过，但 mid-drive kin 13 次、max_abs_y 0.753，
  说明 y-lock/align 只保住终点、未压住过程漂移；是机制/gate 口径的核心问题。

## 3. 未做 / 不声称

- 未跑 C″/B″/ablations；B″ G3 negative-control 方向未测。
- 未跑 calibration/selection/extension/terminal；未改 gate/seed/candidate；
  未 waive；未 push；主树/冻结树 clean。
- 不声称 A″/C″ 机制不可行；不声称 pilot STOP 是最终机制结论。

## 4. 下一步

- 取 2–3 份独立意见（mechanism/physics、pilot/probe design、process）。
- 选项：v16 机制/门修订（A3 y 阻尼/align 调参/S1 share/fallback/两阶段；
  G8.3 K_i、G8.5 max_abs_y、G3 population 重推；pilot test 改为全 arms 收集后
  STOP）或 scope/redesign 决策。6881–6883 已消耗；6801–6840+6880 / 6901–6940 /
  7001–7200 未用；S6 仍 STOPPED。
