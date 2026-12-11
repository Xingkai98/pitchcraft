# S5b.2b 实现与验证：tackle Infeasible 重试循环 — 失败尝试按真实尝试计冷却

日期：2026-12-11
基线：`/root/code/pitchcraft` HEAD `76bad80`（S5b.2：tackle 计划时长/接触交点/端点方案 +
0.027 门恢复；主树干净）。
实现树：隔离 worktree `/root/code/pitchcraft-s5b2b`（detached at `76bad80`；**未 commit**）。
预注册（冻结）：`notes/s5b2b-infeasible-retry-prereg.md`
（sha256 `52a5a3d5b8f04c33e3258eb9c7784383c8c18d70f3d8d675cf18a494a9d40e06`；
冻结后仅做 §7 引证行号更正与两处证据措辞更正（循环起点 3991.5、拒绝项描述），
判据/字段清单/停止线未改，见该文件末尾「Post-freeze …」两段）。

> **数字出处口径**：本 note 的实测数字来自本次**实现树**的 `/tmp` 日志（命令与种子集
> 在下文可复现）；`/tmp` 日志**本仓内不可自证**，重跑命令即可复核。
> 外部 F2 标定日志 `/tmp/f2cal_rate_401_600.log` 与预注册中的外部读数同样
> **本仓内不可自证**，最终门以实现树重测为准。

## 1. 实现摘要

- `TackleEntrySnapshot` 缩减为 `possession/transition`；`emit_tackle_highlight_impl` 的
  `Infeasible` 分支只回滚这两项。**不回滚** `tackle_cooldown[def_id]`、
  `last_contact_pair`、`contact_age_ticks`：入口已提交的本对本次尝试保持
  （`cooldown=4s`、pair 年龄=0、pair=6s 窗口），失败尝试按真实尝试计冷却。
- 不发射事件/高亮/movers；入口 success roll 仍只消费一次；规划零 RNG。
- `MotionProbe` 新增 report-only 的 `tackle_infeasible_log: Vec<((def, victim), t)>`，
  供 seed439 定向测试按 pair 计算连续间隔、冷却窗口内重试数与严格 60s 滑窗最大值；
  不参与准入/计数/RNG（空 Vec 时零分配）。
- 单测更新：
  - `tackle_no_intersection_infeasible_rolls_back`：possession/transition 回滚 +
    cooldown/pair/age 提交（入口预置不同值被覆盖，证明不是「恰好相同」）。
  - `tackle_infeasible_success_rolls_back_possession_and_transition`：同上，覆盖
    `success=true` 通道。
  - 新增 `tackle_infeasible_retry_loop_seed439`：`probe_run(439, 5400.0, false)` 的
    `C/P/F/M/R` 恒等式 + 预注册有界门 + 同对冷却窗口/60s 窗口读数；6.7 主树另钉
    `C=32/F=0` 基线。
- change spec `specs/match-engine/spec.md` 的 Infeasible 语义同步为：
  只回滚 possession/transition，cooldown/pair/age 保留。

## 2. seed439 定向（预注册 §3.1）

### 2.1 5.9 修复前基线（独立复现）

树：`git archive 76bad80 engine` + 单行 `FOUL_PRESS_DIST_M=5.9`（临时树
`/tmp/s5b2b-59-before`，不入 patch）。命令：

```
S5B_SEED_START=439 S5B_SEED_END=439 \
  cargo test --release --lib repair_rate_and_reject_rate_within_budget -- \
  --nocapture --test-threads=1
```

日志 `/tmp/s5b2b_59_seed439_before.log`（本仓内不可自证）。结果与外部 F2 标定日志
逐项一致：

| 口径 | C | P | F | M | R |
|---|---:|---:|---:|---:|---:|
| fail | 414 | 15 | 399 | 0 | 399 |
| success | 322 | 16 | 306 | 0 | 306 |
| 合计 | **736** | 31 | **705** | 0 | 705 |

`[S5b2 infeasible]` 共 **705** 条；同一对 `def=4/victim=12` 从 `t=3991.5` 到
`t=5399.5` 每 2.0s 重复。该复现确认了外部日志的读数与 2s 循环形态。

### 2.2 5.9 修复后

树：`/tmp/s5b2b-59`（S5b.2b 最终源码 + 单行 `FOUL_PRESS_DIST_M=5.9`，不入 patch）。
日志 `/tmp/s5b2b_59_final2_targeted.log`、`/tmp/s5b2b_59_final2_rate439.log`
（本仓内不可自证）。

| 口径 | C | P | F | M | R |
|---|---:|---:|---:|---:|---:|
| fail | 18 | 17 | 1 | 0 | 1 |
| success | 24 | 24 | 0 | 0 | 0 |
| 合计 | **42** | 41 | **1** | 0 | 1 |

- `[S5b2 infeasible]` 仅 **1** 条（`t=3991.5`，即修复前循环的起点）；之后同对
  **不再重试**。预注册 §2.3 的预期机制是 `score_tackle` 被冷却压到 `contain/jockey`
  之下并推进比赛；本测量只直接记录 Infeasible 的缺席（未记录动作类型），机制解释
  仍属**预期**而非直接观测。
- 定向读数（`[S5b2b seed439]`）：`infeasible_events=1 pairs=1
  same_pair_min_gap=None within_cooldown_retries=0 window60_max=1`。
- 预注册硬判据：`C=42 ≤ 368`、`F=1 ≤ 352`、冷却窗口内重试 **0**、60s 窗口最大 **1 < 10**
  ⇒ 全部满足。

### 2.3 6.7 主树（生产常量）

日志 `/tmp/s5b2b_seed439_67_final2.log`（本仓内不可自证）：

- `C=32 F=0 infeasible_events=0`（fail `C=19 F=0`、success `C=13 F=0`），与 S5b.2b 前
  基线一致；6.7 下 seed439 本无 Infeasible 循环，本片不改变其流。
- 定向测试断言 `(C,F)=(32,0)` 防漂移；通过。

## 3. P1/P2 与 pass-only（401–600，200 seed）

命令：

```
S5B_SEED_START=401 S5B_SEED_END=600 \
  cargo test --release --lib repair_rate_and_reject_rate_within_budget \
  -- --nocapture --test-threads=1
```

日志 `/tmp/s5b2b_rate_401_600.log`（669.16s，`test result: ok`；本仓内不可自证）：

| 类型 | C | P | F | M | R | P1=P/C | P2=F/C |
|---|---:|---:|---:|---:|---:|---:|---:|
| success | 4397 | 4351 | 46 | 0 | 46 | **0.9895** | **0.0105** |
| fail | 3782 | 3733 | 49 | 0 | 49 | **0.9870** | **0.0130** |
| all-tackle | 8179 | 8084 | 95 | 0 | 95 | **0.9884** | **0.0116** |

- 恒等式 `C=P+F`、`F=M+R`、`E=0` 逐 seed 通过；覆盖 `C_fail=3782`、`C_success=4397`
  （各 ≥200）；含 fail 候选的 seed ≥100。
- **逐 seed 停查红 0 条**（S5b.2 时 seed531 的 `F/C>10%` 长尾已消失：seed531 现为
  fail `C=28 P=27 F=1`、success `C=21 P=21 F=0`）。
- 端点间距：全部已发射 tackle 的内存值 `tackle_anchor_gap ≥ 0.029`；JSON 4 位模拟舍入
  `≥ 0.027`。
- pass-only 同跑：repair **1.28%**、reject **0.65%**（最差 seed 2.149%/1.469%，≤5%）；
  与 S5b.2 的 1.28%/0.65% 同量级。
- `finalize_infeasible=7792`（≈38.96/场，≤500/场非退化门）。

> **最终源码口径**：本 run 的行为代码与最终 patch 相同；之后的源码变化仅为
> report-only `MotionProbe` 日志重构（`cfg!(test)` 门控；不写决策输入、不消费 RNG）、
> A 五窗 digest 测试常量重 pin（仅测试常量，不改行为）、以及注释/规格文字。
> 最终源码上已复跑 seed439 定向测试（§2.3）与 5.9 测量（§2.2）；全量 lib 测试构建下
> `cfg!(test)=true`，日志路径与已跑结果一致，其余行为门不受这些改动影响。

## 4. 0.027 / S3C / p53 / p31

| 门 | 命令 | 结果 |
|---|---|---|
| 0.027 端点门 | `tackle_stream_participants_not_overlapping` | **绿**（123.26s；日志 `/tmp/s5b2b_0027.log`） |
| S3C 记录 | `s5a_stream_fingerprint_recorded` | 8/8 与 S5b.2 pin **逐位相同**（seeds 1–8 流未变；日志 `/tmp/s5b2b_s3c_record.log`） |
| S3C guard | `s3c_stream_fingerprint_guard` | **绿**（68.77s；无需重 pin；日志 `/tmp/s5b2b_s3c_guard0.log`） |
| p53 | `p53_` | **13/13 绿**（88.90s；2.2m 未放宽；日志 `/tmp/s5b2b_p53.log`） |
| p31 | `p31_` | **21/21 绿**（136.36s；日志 `/tmp/s5b2b_p31.log`） |

S3C 8-seed 流哈希与 S5b.2 完全一致，说明 seeds 1–8 不含 Infeasible tackle（或该路径
未改其流），因此 `S3C_STREAM_SHA256/COUNTS` 不重 pin；这不是静默替换。

## 5. A 五窗（记录 + 重 pin）

命令（逐窗）：`cargo test --release --lib <window_test> -- --nocapture --test-threads=1`。
S5b.2b 改变 Infeasible 语义后，五窗**全部**有流变化 ⇒ 记录跑 digest 红（`/tmp/s5b2b_A*_record.log`，
本仓内不可自证），重 pin 后复跑**全绿**（`/tmp/s5b2b_A*_confirm.log`，本仓内不可自证）。

| 窗口 | proj | sep_inf | min_margin | min seed/pair | accepted | 新 digest | 复跑 |
|---|---:|---:|---|---|---:|---|---|
| 401–600 | 0 | 0 | +0.106027698 | seed529 (0,4) | 3（cap 3） | `29592c16d7f7b61b11bc69aac421523c506dd9642a3f2394d4703c7855f32cb2` | **绿** 930.53s |
| 601–800 | 0 | 0 | +0.102176271 | seed759 (16,19) | 0 | `e17b7190f3d8685e1940d37141007244b9805be6d1ed0742cff13edc966c9875` | **绿** 1002.82s |
| 801–1000 | 0 | 0 | +0.107738652 | seed900 (18,19) | 0 | `ad9a7ea466583c59fd7f674dfbf2b5d167e265d50ca2e2f6780be80b56356e8b` | **绿** 899.45s |
| 1001–1200 | 0 | 0 | −3.553e-15（> −1e-9） | seed1129 (0,4) | 0 | `e24ead498624be6ec2779c6b5e3f80949ac6f760156c782c3c2c4a9ef78493cf` | **绿** 898.30s |
| 1601–1800 | 0 | 0 | −8.438e-15（seed1603）/−5.773e-15（seed1691），均 > −1e-9 | seed1603 (18,19) | 0 | `feb9af67d9d813c2db576b7c62c7c7319eafac8494a44c6d0b7e3288e41918e7` | **绿** 902.02s |

**安全读数与 S5b.2 逐位相同**（proj/sep_inf/min margin 均不变）；变化只在流 digest。
accepted/cap 不变（401–600 仍为 post-hoc cap 3；其余 0），未静默升 cap。
两处负 margin 均为 IEEE-754 减法噪声（`> -1e-9`），物理门仍是 `d ≥ 2.2m`，未放宽。

## 6. l2 / stage2 / 样本重锚

- **stage2（2001–2600，600 seed）**：
  `cargo test --release --lib s4_1r_stage2_base_red_holdout_2001_2600 -- --nocapture
  --test-threads=1` → **绿**（4063.56s；日志 `/tmp/s5b2b_stage2.log`，本仓内不可自证）。
  `proj=0 / sep_inf=0`；`predictive_triggers=6`、`predictive_accepted=1`
  （seed2463，OpenPlay，first_margin=−0.003791m <0）、`predictive_failed=0`；
  min_margin **0.000000000**（seed2487 pair(1,2)，> −1e-9，物理门 `d ≥ 2.2m`）；
  base-red 2047/2236 全部转绿；stream_digest
  `fa7509b029f0bfeb2527f0753de0d09a12299e3e4841c3d99c68a967e24c0e05`。
  accepted seed/margin 与 S5b.2 **相同**（seed2463 −0.0038m），无需重锚。
- **l2**：realism target 内 `l2_cross_event_invariants`、`l2_beat_gap_allowed_set_is_exact`、
  `l2_pass_fill_constant_matches_engine_tick`、`l2_sent_off_kickoff_seeds`
  （样本 **[27,35,38,52]**）**全绿**（见 §7.2）。
- **样本重锚**：**本片未改任何样本 seed**。p124 的 pinned 四臂 AUC、p15 三形态/gap 样本、
  p16/p17a 源指纹、S4.1R/G 样本门在最终 integration 全绿；无「换样本」变更。

## 7. 全量默认 lib + integration

### 7.1 全量默认 lib

命令：

```
cargo test --release --lib -- --skip official --skip s4_1r_stage2 \
  --test-threads=3 --nocapture
```

日志 `/tmp/s5b2b_full_lib.log`（2380.56s；本仓内不可自证）：
**346 passed / 0 failed / 10 ignored / 7 filtered**（`test result: ok`）。

- 覆盖：0.027、rate 401–600（`[S5b2 tackle all] C=8179 P=8084 F=95 ... P1=0.9884
  P2=0.0116`，与 §3 独立跑一致）、p53、p31、S3C guard、p30/p29/p28 全状态、
  S4.1R/G 样本门、observation/源扫描守卫等。
- 10 ignored 为既有显式门（未静默删除）；7 filtered 为 `--skip official --skip
  s4_1r_stage2`（官方五窗与 stage2 由独立跑覆盖）。
- 早前一次同命令跑在 30 分钟后台时限处被运行时停止（不是测试失败），已删日志重跑；
  本结果为完整跑。

### 7.2 Integration

命令：`cargo test --release --test <targets> -- --test-threads=2 --nocapture`
（realism 单独跑）。日志 `/tmp/s5b2b_integration_a.log`、`/tmp/s5b2b_realism.log`
（本仓内不可自证）。

| target | passed | failed | ignored | 墙钟 |
|---|---:|---:|---:|---:|
| p124_intent_observations | 35 | 0 | 2 | 1209.04s |
| p15_behavior_observation | 12 | 0 | 2 | 483.00s |
| p16_spatial_features | 32 | 0 | 6 | 124.36s |
| p17a_behavior_chain_baseline | 24 | 0 | 2 | 85.39s |
| p17b_diagnosis_report | 30 | 0 | 7 | 429.58s |
| p18_behavior_gates | 6 | 0 | 2 | 11.97s |
| realism | 7 | 1（`gm_canary_seeds`，S8b 预期） | 11 | 1597.01s |

- **p124**：pinned 四臂 AUC `[0.324, 0.435, 0.423, 0.500]` 仍在 ±0.03 内（无需重锚）；
  `contact_intents_match_the_event_stream` 绿（Infeasible 不发射事件、延迟意图仍自洽）。
- **p15 / p16 / p17a / p17b / p18**：S5b.2 重锚的样本门全部保持绿，
  **本片未改任何样本 seed**。
- **realism**：**7 passed / 1 failed / 11 ignored**（1597.01s）。唯一失败
  `gm_canary_seeds`（seed1 away_score golden=2 / current=0）是 **S8b 预期 golden
  漂移**，未用 `ACCEPT_GOLDEN` 改写基线。`l2_cross_event_invariants`、
  `l2_sent_off_kickoff_seeds`（样本 **[27,35,38,52]**，S5b.2 重锚值）**均绿**，
  l2 样本无需重锚。

### 7.3 剩余红（如实登记）

1. **`gm_canary_seeds`（realism）**：golden 漂移（seed1 away_score golden=2 /
   current=0；S5b.2 已因改流预期红），**S8b 预期红**；本片未 `ACCEPT_GOLDEN`、
   未改 golden/版本。
2. 无其他红：0.027 / A 五窗 / S3C / P1/P2 / pass-only / p53 / p31 / l2 / stage2 /
   全量默认 lib / 其余 integration targets 均绿。

## 8. 未放宽声明

本片**未放宽**任何物理/概率门，也未改概率/评分常量：

- 0.027m（`0.9 × TACKLE_SETTLE_GAP_NORM`）、0.029 预注册余量门；
- 2.2m 同队间距 / `0.25m` `REACH_TOL_M` / `A_MAX=8.0` / 子步预算；
- 5% pass/tackle repair/reject 门；
- `TACKLE_SUCCESS_RATE` / 射门概率 / 评分常量均未改；
- `FOUL_PRESS_DIST_M=6.7` 生产常量未改；5.9 仅用于一次性测量覆盖（不入 patch）。
