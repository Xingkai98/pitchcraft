# C1a S3c Stage-2：生产修正、夹具重采与冻结读数（2026-12-08）

> 分支 `p1-c1a/2026-12-05`，基线 HEAD `18995b5`（S3b）。工作树含 Stage 1（四状态
> 10 Hz、A 三窗投影门 0/200、p53 三硬门绿）与本文档记录的 Stage-2 改动。
> 本文件只登记**读数与出处**；判据（0.15、±0.03、0.05、2.2m、`A_MAX`、`0.4m`、门值）
> 均未放宽。

## 1. 生产修正（两处）

### 1.1 D2.2 停滞计时边界（p31 liveness）

- **问题**：`ticks_since_meaningful_action` 的每窗口 +1 原在 `tick_inner` 顶部
  （decision 阶段）；而 D2.2 阶段顺序是 A finalize → B decision → C 快照 → D 下一段。
  同一边界上 meaningful finalize 的归零会被 decision 顶部的 +1 覆盖，窗口结束于 1 而非 0。
- **修法**：+1 上移到 `scheduler_advance` 的 A 阶段**之前**，只在 `decision_due(s)` 执行。
  指向测试：`tests::p31_finalize_on_decision_boundary_keeps_counter_zero`（构造
  `t_end == decision 边界` 的出界高亮 → restart_prep；修复前结束于 1）。
- **读数门**：`p31_meaningful_action_resets_counter` 的上限门改测**护栏有作用对象**的窗口
  （carrier 存在、无 highlight/loose/dead_ball/restart_prep）。原因：S3c 连续追逐 + 硬
  2.2m 分离在队友占位时可让无持球段显著长于旧 12 s 余量，而护栏在这些段没有持球者可施压；
  全局墙钟 `max_seen` 仍逐 tick 采样并作为 `[p31]` 输出报告。门值（三档 + 12 s）不变。
  p31 全组 **21 passed / 0 failed**（新增 1 条定向测试）。

### 1.2 `obs_bind_*` 候选范围（observation 索引绑定）

- **问题**：kickoff 恢复的 `deterministic_flight_end`（`kickoff_end`）落在两个段边界之间；
  状态转场只能在 decision 边界发生（RNG 约束），两者之间可能夹着 0.1/0.2 s 的飞行/死球
  beat。按「段末最后一条 beat」绑定会跳过这些事实之后**最先出现**的事件，违反
  `every_bound_fact_event_index_is_not_after_the_fact` 的「不得跳过中间 beat」判据。
- **修法**：新增 `obs_bind_first_at_or_after`（`lib.rs`）：从事件流尾部回溯，绑定
  「≥ 事实时刻的第一条事件」（含同刻）。仅在 `advance_dead_ball_decision` 的 kickoff
  恢复处使用（`MatchState::obs_bind_first_at_or_after`，`NaN` = 未登记）。断言不放宽。

### 1.3 贴边预测提前量 0.75 → 0.85：**owner 批准的 waiver（超出预注册网格）**

**先说结论**：`SEPARATION_WALL_TARGET_MARGIN_M = 0.85` **不是预注册值**。预注册网格是
`{0.60, 0.75}`；0.85 是看到 seed670 失败后经 **owner 批准的 waiver**。正式门始终是
**0/200 + 子步实际 min margin>0**；**≤5cm 只是未签收的软目标**（本记录如实披露，不当作
通过依据）。

**完整时间线与尝试**：

| 步骤 | W | 读数 | 说明 |
|---|---|---|---|
| S3b 冻结 A | **0.60** | 三窗 0/200（历史读数见 `notes/c1a-slice-streams.json` 的 `s3b` 条目） | 预注册网格内 |
| S3c 新路径首轮 | **0.75** | 三窗 0/200，min margin 0.0233 / 0.0617 / 0.0488m | 预注册网格内，按「wall 按失败 state」收紧 |
| Stage-2 D2.2 计数边界改流后 | 0.75 | **601–800 红**：seed670 `t=2821.4` pair (16,20)，墙钉住，缺口 **0.0095m**（`proj=1 / sep_infeasible=1`）；该窗 `below_5cm=1/200`（seed670，wall） | 触发失败 state |
| **waiver** | **0.85** | 三窗 0/200：min margin **0.0500 / 0.0496 / 0.0537m**；601–800 `below_5cm` **2/200**（seed674 wall 0.0496；seed792 **non-wall** 0.0499） | **超出预注册网格**，owner 见 seed670 后批准 |
| 新独立确认窗 | 0.85 | **1001–1200：0/200，min margin 0.0380m**（seed1186 wall）；`below_5cm` **2/200**（seed1186 wall 0.0380；seed1146 **non-wall** 0.0481） | 冻结后最后未用窗；**不得用于调参**；绿 |

**如实披露（软目标未签收）**：waiver **没有降低 ≤5cm 场次**——601–800 由 `1/200`
（seed670，W=0.75 时）变为 `2/200`（seed674 wall + **seed792 non-wall**）；新窗
1001–1200 另有 `2/200`（seed1186 wall + **seed1146 non-wall**）。5cm 从未被签收为门，
故不据此判红；但它也不支持「waiver 改善了软目标」的说法。

**未动的硬约束**：硬投影门仍 **2.2m**，`A_MAX·dt`、普通 pair 的 0.4m 提前量、三档门值
均未动。核对日志：`/tmp/s3c_w085_windows.log`、`/tmp/s3c_window_1001_1200.log`
（本仓内不可自证）。定向回归：`tests::s3b_projection_blindspot_seed670`（先红后绿）。

### 1.4 p31 上限门：全局 max_seen → carrier 窗口 max_open（单独确认）

**这是独立的测量判据修正，与 §1.3 的 W waiver 无关、不打包。**

- **改前判据**：`p31_meaningful_action_resets_counter` 对**全场墙钟**
  `max_seen` 断言 `≤ LIVENESS_STAGE_3_TICKS + 12s/DECISION_DT`（= **38** ticks）。
- **改前读数**（同一 6 seed 扫描）：Stage-1 流旧计数行为 **65**；Stage-2a 流（p31 修正 +
  W=0.75）**50**；最终流（W=0.85）**253**——三者都 >38，**必红**。
- **改后判据**：只对**护栏有作用对象**的窗口（`carrier >= 0` 且无
  highlight/loose/dead_ball/restart_prep）取 `max_open`，断言同一个 **38** 不变；
  全局 `max_seen` 仍逐 tick 采样并作为 `[p31]` 输出**仅报告**。
- **改后读数**：Stage-2a **25**；最终流 **24**（≤38，绿）。p31 全组 **21/21**。
- **理由**：S3c 全状态 10 Hz 连续积分后，连续追逐 + 硬 2.2m 分离可让**无持球段**
  远长于旧 12s 余量（最终流全局 max_seen=253 ticks ≈126s）；护栏在这些段没有持球者
  可施压，用全局墙钟上限会把「无持球段较长」误判成「护栏失效」。改的是**测量窗口**，
  不是门值/档值（38 与三档 4/9/14 均未动），且 `max_open >= STAGE_1` 仍保证护栏可触发。
- **owner 确认**：已单独确认（经 coordinator 转达，2026-12-09）；不与 W waiver 打包。
- **备注**：全局 max_seen 升至 253 说明最终流存在**很长的无持球段**（报告读数，非本门
  失败）；若需归因/治理，另立 S8b 任务，不在本切片调参。

## 2. S3c 流指纹（Stage-2 重录）

Stage-2 生产修正（D2.2 计数边界 + observation 绑定）改变全流；随后的 wall 收紧
（§1.3）再次改流，最终 8/8 seed 实测如下。权威落盘：
`notes/c1a-slice-streams.json` 的 `s3c` 条目（含 Stage-1 → Stage-2 的逐 seed
sha256/计数差）。守门测试：`motion::metric::tests::s3c_stream_fingerprint_guard`（绿）。
记录命令：`motion::metric::tests::s5a_stream_fingerprint_recorded` 的 `[s5a stream]` 行；
最终日志 `/tmp/s3c_stream_record4.log`（Stage-2a 中间流见 `/tmp/s3c_stream_record3.log`；
本仓内不可自证）。

| seed | stream sha256（最终） | events | beats |
|---|---|---|---|
| 1 | `4f2fb1a1…016214e8` | 33510 | 32458 |
| 2 | `d2bc1315…8fd62dd4da` | 33440 | 32391 |
| 3 | `a51dd104…a10409fe` | 33475 | 32439 |
| 4 | `f7c1171f…1fada3b8` | 33476 | 32448 |
| 5 | `191d671e…3b68898e` | 33442 | 32417 |
| 6 | `baa574ef…4581c50e` | 33596 | 32531 |
| 7 | `cc70acbc…4c084b1` | 33484 | 32450 |
| 8 | `8d2a21e1…fac00f2d6c` | 33556 | 32508 |

（上表哈希为前缀展示；完整值以 JSON 条目为准——JSON 是唯一的逐位记录。）

## 3. 夹具重采（同判据，换样本）

| 位置 | 旧样本 | 新样本（S3c 最终流实测） | 判据 |
|---|---|---|---|
| `observation.rs` 三形态 | 16/17/26 | 394（①）/56（②）/85（③） | 截断形态计数，见 `p15_behavior_observation.rs::s3c_scan_truncation_and_gap_candidates` |
| `observation.rs` gap | 1@4025.75 等 4 条 | 3@2448.28 / 6@296.52 / 7@1450.77 / 2@1903.18 | 恰好 1 条 `full_time_during_ball_in_flight` |
| `p15_behavior_observation.rs` 三形态 | 618/149/79… | 394/56/85（旧表保留 fallback） | 同上 |
| `p15_behavior_observation.rs` gap | 1@2634.26 等 | 3@2448.28 / 6@296.52 / 7@1450.77 / 2@1903.18 | 同上 |
| `p17b` invisible 卡 | seed 1 | **seed 1（恢复默认；最终流重新有 Invisible 卡）** | 非空 reason + 闭集成因串 |
| `p17b` taken_t fallback | 79/84 | 46/56（各 1 条 `stream_end` 档） | `end_source != taken_t` 且防御档恒 0 |
| `realism::l2_sent_off_kickoff_seeds` | 6/36/57/83 | 33（红牌先于进球 2614.50<4534.0）/43（两红、无进球）/60（无进球）/102（红牌先于进球 856.00<5030.5） | 红牌先于进球 / 无进球仍有效 + 罚下零参与 + 开球无自传 |

扫描证据（本仓内不可自证）：`/tmp/s3c_stage2b_scan_wide.log`（p15 扫描，1..=400）、
`/tmp/s3c_p17b_scan2.log`（p17b 逐 seed 直方图）、
`/tmp/s3c_restart_fallback_scan.log`（taken_t fallback，1..=300 取前 4 命中）、
`/tmp/s3c_sentoff_scan2.log`（realism 扫描，4 个合格样本后停止）。

### 3.1 无覆盖 ⇒ ignore + S8b（p17b A2）

全状态 10 Hz 连续积分 + 连续追逐后，零时长争抢从多数类降为稀有类（扫描 seed
1..=120，逐 seed 直方图见 `p17b_diagnosis_report.rs::s3c_scan_zero_duration_contest_windows`，
ignored；最终流日志 `/tmp/s3c_p17b_scan2.log`，本仓内不可自证）：**无 seed/window 覆盖**「零时长占多数」或「零时长为最大单一类」。因此：

- `instant_contest_uses_the_contest_duration_not_the_possession_duration` 与
  `instant_contest_covers_only_the_episode_closing_share_of_a2` 均 `#[ignore]`（判据未改）；
- S8b 任务：`tasks.md` §6.21（按新分布重写 A2 口径解释，含 P17A 对照）。

### 3.2 p16 门球占比

`goal_kick_amplifier_matches_the_pinned_share`：S3c 最终流门球占重开比例 **0.268**，
偏离记录带（0.352±0.05）。按任务约定 `#[ignore]`（“S3c 行为窗口，S8b 重标”），门/带不改。

## 4. 冻结读数（owner 规则：当前值钉 ±0.03、0.15 阈值不动）

### 4.1 p124（30 seed 默认门）

| 量 | S3b | **S3c** | 处置 |
|---|---|---|---|
| 净化 `current` | 0.316 | **0.261** | 钉 ±0.03；`current<0.5` 方向断言不变 |
| 净化 `drop_restart` | 0.439 | **0.416** | 钉 ±0.03 |
| 净化 `drop_passcount` | 0.400 | **0.360** | 钉 ±0.03 |
| 净化 `empty_control` | 0.500 | **0.500** | 结构必然 |
| `current/def_jockey` | 0.615 | **0.674** | **重新越线**（\|Δ\|=0.174>0.15）：钉 0.674 ±0.03 + 断言仍越线 |
| `current/first_window_frac` | —（样本不足） | **0.326**（pos=56 neg=67） | **新发现**（\|Δ\|=0.174>0.15）：钉 0.326 ±0.03 + 断言仍越线 |
| `drop_passcount/pressure_share` | 0.346（A 流） | **0.427** | **回落**（\|Δ\|=0.073≤0.15）：钉 0.427 ±0.03 + 断言不再越线 |
| P16 `final_third` `forward_m/s` | 0.729（R6） | **0.645**（±0.03 内） | 钉 ±0.03 |
| P16 `build_up vs progression` | 0.316 | **0.260**（±0.03 内） | 钉 ±0.03；方向 <0.5 不变 |

出处：`engine/tests/p124_intent_observations.rs` 的 S3c 钉值实跑；
`engine/tests/p124/purify.rs::COUNTER_PROOF_EXPECTED`；日志 `/tmp/s3c_p124_actuals2.log`
（本仓内不可自证）。p124 默认门（改钉后）四条重跑见 `/tmp/s3c_p124_verify2.log`。
`openspec/changes/p124-intent-observations/tasks.md` 的裁决段与产物 Markdown 生成文本已同步。
p124 的 `#[ignore]` 产物门仍需干净树 + 提交后显式重跑。

### 4.2 realism

- `l2_cross_event_invariants`：Stage 1 已绿；本轮全量 release 复跑见 §5。
- `l2_sent_off_kickoff_seeds`：按同一判据重采为 **18/38/46**（扫描到第 3 个合格样本后停止；日志 `/tmp/s3c_sentoff_scan.log`，本仓内不可自证）；注释已同步。
- `gm_canary_seeds`：**保持预期红**（S3c 流未 accept golden；S8b 重基线），不写 golden。

## 5. 验证（最终稳定树）

全量 release：`cargo test --release --no-fail-fast`（日志
`/tmp/s3c_stage2_full_release3.log`，本仓内不可自证）。逐 target：

| target | 结果 |
|---|---|
| `--lib` | **309 passed / 0 failed / 7 ignored**（最终树复跑，含新增 1001–1200 确认测试；此前全量跑为 308，不含该测试） |
| `p124_intent_observations` | **35 / 0 / 2** |
| `p15_behavior_observation` | **12 / 0 / 2**（含新增 10 Hz 密度测试） |
| `p16_spatial_features` | **32 / 0 / 6** |
| `p17a_behavior_chain_baseline` | **24 / 0 / 2** |
| `p17b_diagnosis_report` | **30 / 0 / 7** |
| `p18_behavior_gates` | **6 / 0 / 2** |
| `realism` | **7 passed / 1 failed（唯一红 = `gm_canary_seeds`，预期）/ 11 ignored** |
| doc-tests | 0 |

- 唯一非预期问题在第一次全量跑暴露，已修：p17b `taken_t` fallback 定点 seed
  79/84 在最终流失效 → 按同一判据重采 **46/56**（§3）。
- 定向复验（最终流）：p31 **21/21**、`s3c_stream_fingerprint_guard` 绿、
  observation 绑定/三形态/gap 三测绿、p15 全组绿、p17b invisible 绿、
  realism sent-off 绿、p124 四条改钉测试绿。
- **新独立确认窗 1001–1200**（冻结 W=0.85 后新增测试
  `s3b_actual_10hz_projection_zero_over_official_1001_1200`，**最后未用窗、不得用于
  调参**）：**0/200**，min margin **0.0380m**（seed1186 wall）；`below_5cm=2/200`
  （seed1186 wall 0.0380；seed1146 non-wall 0.0481）——软目标未签收，如实披露。
  日志 `/tmp/s3c_window_1001_1200.log`（本仓内不可自证）。
- 最终树 `--lib` 复跑（含新增 1001–1200 测试；注释性改动后）：**309 passed / 0 failed /
  7 ignored**，日志 `/tmp/s3c_lib_final2.log`（本仓内不可自证）；其余 target 的二进制
  行为不受 lib.rs 新增测试/注释改动影响，上表全量结果仍成立。
- `openspec validate p1-motion-integration --strict`：**valid**。
