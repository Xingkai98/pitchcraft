# S5b-a2 行为切片：官方窗/S3C 重锚、pass-only 门与 L1 F2 继承

日期：2026-12-11
基线：主树 B commit `a670d96`（feat(p1): C1a S5b — 可达性/修复探针与只读脚手架）。
本 note 随待提交的 rebase 候选一起：`/tmp/s5b-a2-final.patch`（相对 `a670d96`；
patch sha256 见交付报告——note 不自指）。

相关中间产物：
- V5 生产行为（相对 `4ddc4b6`）：`/tmp/s5b-v5.patch`，
  sha256 `d9484519761e192aa66900cc6005637a89e5273971685e2353294defe9eafd50`。
- V5 重锚树（生产 + test-only）：`/tmp/s5b-v5-reanchor.patch`，
  sha256 `7508a068557a54b8479ea2c4542786a50b379e7a0ce57efecacf38861dcb5387`。
- V5 完整候选：`/tmp/s5b-v5-final.patch`（本项目 a2 的起点；tackle repair 已在本片回退）。
- a2 树：`/root/code/pitchcraft-s5b-rebased`（base `a670d96`）。

## 性质与硬门（不放松）

这是**行为切片（a2）的确定性基线重锚**，不是放宽。硬门保持不变：

- 官方分离窗：0 投影 + 0 分离不可行 + 子步实际 `min_margin > -1e-9`（0/200 语义；
  物理门仍是 `d ≥ 2.2m`，EPS 只吸收 `d−2.2m` 的 IEEE-754 减法噪声）；
- 子步预算：`|Δv| ≤ A_MAX·SIM_DT`（`A_MAX`、`2.2m`、`0.4m`、`0.25m` 均未放宽）；
- **pass-only** repair/reject 率 ≤5%（分母 = pass 候选；逐 seed）；shot 只做
  check-only（report-only）；restart 回退 HEAD（report-only waiver）；tackle 不在
  本片分母（repair/0.027 门移交 S5b.2）；
- S3C 8-seed 全流 sha256 + events/beats 逐位一致；
- L1 F2 的 [16,30] 真实带**不 waiver**（见 §6）。

a2 的行为变化：tackle repair 整体回退 HEAD（事件流改变最大的一项）+ B1 非 decision
入口不做预测调整 + B5 shot check-only + B6 出界 pass 只读对账前移。事件流因此重录
（窗口 digest、S3C 指纹、样本测试），并在 rebase 树复跑确认。

## 1. 官方分离窗（final / rebase 树实测）

| 窗口 | proj | sep_inf | min_margin | min seed/pair | accepted | accepted 明细 | digest |
|---|---|---|---|---|---|---|---|
| 401–600 | 0 | 0 | +0.1049 | seed479 (0,4) | 0 | — | `17b27ec4c603ae93c7751b4d5fc7a691796a39ab3f805972206a8ccea62365b0` |
| 601–800 | 0 | 0 | +0.0500 | seed647 (0,1) | 2 | seed657 state=3(DeadBall) first_t=444.5 pair(11,14) first_margin=−0.2072m；seed674 state=4(RestartPrep) first_t=3518.5 pair(5,6) first_margin=−0.2050m | `a96aca58561fe572a52bf39ed00d90db7428af048ffd1c13db9edb8ddc162e2e` |
| 801–1000 | 0 | 0 | +0.0470 | seed955 (12,16) | 0 | — | `5ac1b1c07234776e13f4130f5bc64962ef024264a8c89a03af95a3b5978ee13c` |
| 1001–1200 | 0 | 0 | +0.0478 | seed1018 (1,5) | 0 | —（a2 accepted=0；V5 的 seed1052 cap 0→1 被取代，cap 回 0） | `1f4dbe212e9b048dc5e54866dbe8cc85582ac29af8a7be51f2796375c0e80df9` |
| 1601–1800 | 0 | 0 | +0.0001 | seed1634 (1,5) | 0 | —（极薄余量，开发窗） | `34848297fd0339201415524fb6cfee592451b28fd19c8058bcfa2f52c9756111` |

worst5（m）：
- 401–600：479:0.1049, 451:0.1318, 405:0.1355, 545:0.1434, 471:0.1457（0/200 ≤5cm）
- 601–800：647:0.0500, 759:0.1022, 697:0.1142, 673:0.1151, 760:0.1192（0/200 ≤5cm）
- 801–1000：955:0.0470, 822:0.1005, 930:0.1071, 900:0.1247, 923:0.1277（1/200 ≤5cm）
- 1001–1200：1018:0.0478, 1112:0.0666, 1076:0.1071, 1165:0.1107, 1046:0.1163（1/200 ≤5cm）
- 1601–1800：1634:0.0001, 1622:0.0174, 1715:0.0527, 1725:0.1043, 1791:0.1094（2/200 ≤5cm）

**五窗 accepted 合计 = 2**（601=2；401/801/1001/1601=0）。与 V5 的合计 2
（401=1、1001=1）与 S5b-a 的合计 2（401=1、801=1）**总量相同**，只是位置移到 601。
cap（a2 实际）：401=2、601=**2**（post-hoc，见下）、801=1、1001=**0**（a2 accepted=0，
V5 的 0→1 被取代）、1601=0。硬门（0 投影 + 子步 min>0）五窗均绿。

### 601–800：post-hoc cap 重登记（a2 行为改流；不得静默升）

- a2 的 tackle 回退 + B1/B5/B6 改流后，本窗出现 **2** 个真实前置调整：
  - seed657：state=3（DeadBall），first_t=444.5、pair(11,14)、first_margin=−0.2072m；
  - seed674：state=4（RestartPrep），first_t=3518.5、pair(5,6)、first_margin=−0.2050m。
- 读数来源：`/tmp/s5b_a2_win601_record.log`（本仓内不可自证）；硬门
  0 投影 + 0 分离不可行 + 子步 min=+0.0500m（seed647）**绿**。
- cap **0→2 是 post-hoc 重登记，不是“未抬高上限”**：本窗自此**不再计作预测调整的
  独立确认窗**（硬门确认仍成立）；defer 反事实读数未落盘，**本仓内不可自证**。
- 旧 V5 调用行：`Some("5803a5a5…"), 0`（V5 accepted=0；本树已 pin 新 digest）。

### 1001–1200：a2 accepted=0（V5 的 post-hoc cap 0→1 被取代）

- **a2 实测 accepted=0**（`/tmp/s5b_a2_win801_1001_1601_record.log`，本仓内不可自证），
  硬门 0 投影 + 0 分离不可行 + min=+0.0478m（seed1018）。因此 a2 把调用行 cap
  **从 V5 的 1 收紧回 0**（不是抬高；accepted>0 会红，须重新预注册）。
- 历史（V5）：seed1052 accepted=1（first_t=1724.5、pair(2,8)、first_margin=−0.1908m，
  RestartPrep；defer 反事实 proj=5/sep_inf=3/min=−0.1911m@1725.2，**本仓内不可自证**）。
  V5 当时按 post-hoc 把 cap 0→1 并停止充当独立确认窗；**a2 流上该接受不再出现**，
  故该 post-hoc 仅保留为历史记录，不再适用于 a2。
- 历史：1001 原窗在 S4.1 曾因 seed1162（Loose, wall pair(0,4)）红；V5 运行是
  0 投影 + min +0.1013。

## 2. 命令 / 日志 / 日期（2026-12-11，release，a2 树）

- 401–600 记录：`cargo test --release --lib
  s3b_actual_10hz_projection_zero_over_official_401_600 -- --nocapture`
  → `/tmp/s5b_a2_win401_record.log`（1512.06s；digest 断言红→pin）。
- 601–800 记录：同法 `..._601_800` → `/tmp/s5b_a2_win601_record.log`
  （1513.99s；digest 断言红→pin；accepted=2 触发 cap post-hoc）。
- 801/1001/1601 记录：直接跑 release test binary
  `fm_engine-<hash> actual_10hz_projection_zero_over_official --skip 401_600
  --skip 601_800 --skip 1801_2000 --test-threads=3 --nocapture`
  → `/tmp/s5b_a2_win801_1001_1601_record.log`（1776.40s；3 failed 均为记录跑的 digest 断言，结果见 §1）。
- S3C 记录/守卫（a2）：`cargo test --release --lib s5a_stream_fingerprint_recorded
  -- --nocapture` → `/tmp/s5b_a2_s3c_record.log`（70.71s）；`s3c_stream_fingerprint_guard`
  → `/tmp/s5b_a2_s3c_guard.log`（76.05s，ok）；8-seed 表见 §3。
- rate（pass-only）：test binary
  `fm_engine-<hash> repair_rate_and_reject_rate_within_budget --nocapture
  --test-threads=1` → `/tmp/s5b_a2_rate_record.log`（1281.14s，1 passed）。
- 401/601 的 `EXIT=101` 是“记录跑”的 digest 断言（预期红）。pin（401/601/801/1001/1601）
  后复跑：test binary `fm_engine-<hash> actual_10hz_projection_zero_over_official
  --skip 1801_2000 --test-threads=5 --nocapture` → `/tmp/s5b_a2_windows_green.log`
  （2723.03s，5 passed / 0 failed / 347 filtered out，EXIT=0；`test result: ok`）。
  注：本次与 lib 全量并行跑（9 线程/4 核），时间是**受限并行**读数，不是单跑基线。
- L1 F2（401–600，200 场）：`cargo test --release --test realism -- --ignored
  l1_fouls_and_cards --nocapture --test-threads=1` → `/tmp/s5b_a2_l1f2.log`
  （2163.97s；首次跑在 30m 后台时限处被停止、未产出读数，已用长 timeout 重跑；读数 34.13/场）。
- p53 / p31 / l2 / 全量默认套件：见 §7（最终树合并跑）。

## 3. S3C 8-seed 全流（a2 树重录）

| seed | sha256 | events | beats |
|---|---|---|---|
| 1 | `3c4a54b19d60b899b3a1e3c40b14ecafc2359da28131885b3de0739833b537c1` | 33442 | 32365 |
| 2 | `4874c169b044c5fa078eb4cbf971e003b8ea08d3267d420fb40c8e2f92b23280` | 33419 | 32341 |
| 3 | `9b03d9da9e1fc99e326dc94e62f506ef4804304269fba3d65c4343e95dfc5119` | 33633 | 32557 |
| 4 | `eeacdfb17e6ab09c8139a298c3ed0231d7ee55081080ba36343681150a0bb18c` | 33485 | 32393 |
| 5 | `222cbf281b5b01b56b683493289efebcf0826c9345416ad0167d0f057ac91e42` | 33526 | 32457 |
| 6 | `a4e6fb0a260f3334025870036b22b62a54d87c711d12c9516a11adff9526dde2` | 33514 | 32456 |
| 7 | `02f6ba401fb13c8330d7b282ff40bcec7e18de94eb8a945f12cfa522cef7328d` | 33324 | 32279 |
| 8 | `30841d1e0dec64aaad60f05b98149250f47ee77549553a4b5fcc0f61e1adb21e` | 33585 | 32517 |

采集：`cargo test --release --lib s5a_stream_fingerprint_recorded -- --nocapture`
→ `/tmp/s5b_a2_s3c_record.log`（70.71s）。守卫：`s3c_stream_fingerprint_guard` →
`/tmp/s5b_a2_s3c_guard.log`（76.05s，绿）。旧 V5 指纹（§相关中间产物）**不再适用**：
a2 的 tackle 回退/B1 改流后 8/8 全部重录。

## 4. 其它门与 stop-line

- **repair/reject rate（401–600，200 seed，pass-only）**：pass candidates=**173,832**、
  attempts=**2,291**、rejects=**1,152** ⇒ repair **1.32%**、reject **0.66%**；
  最差 seed repair **2.25%**（seed510）、reject **1.37%**（seed574），逐 seed 均 ≤5%。
  shot 只做 check-only（report-only）：candidates=4,197、attempts=rejects=0、
  check-only checks=4,197 / failures=388（9.2%，报告项）；restart candidates/attempts/
  rejects=0（report-only waiver）；tackle 计数器全 0（本片分母不含 tackle）。
  pass extended=178、moved=961、grid_extends=25,760（finalize 网格对齐，报告项）。
- **p53**：`p53_same_team_spacing_ge_2m` / `p53_same_team_spacing_holds_between_anchors`
  在最终 lib 跑均 **ok**（`/tmp/s5b_a2_final_lib_run2.log`）。
- **端点门**：`tackle_stream_participants_not_overlapping` 已按 a2 范围恢复
  `#[ignore]`（**0.027m 判据不动**，移交 S5b.2）；其余端点/锚点门
  （`s4_highlight_endpoint_equals_lookahead_anchor`、
  `s4_pass_x2_equals_planner_endpoint_and_speed_band`）在最终 lib 跑均 **ok**。
- **p31 liveness / l2**：p31 系列在最终 lib 跑 **ok**；
  `realism::l2_sent_off_kickoff_seeds` 重锚 [10,39,54,70] 后定向复跑 **ok**
  （54.22s，见 §7）。
- **stop-line / finalize-infeasible（401–600）**：a2 rate 跑实测合计 **7,826** 次
  （**39.13/场**；`/tmp/s5b_a2_rate_record.log`，本仓内不可自证），与 V5 的
  **36.94/场**（7,388 ÷ 200；`/tmp/s5b_v5_stopline.log`，本仓内不可自证）同量级。
  测试里的 **≤500 次/场只是防空转的非退化上限**（防「计数器恒 0」的假绿），不是
  质量门；0 需 C1b 计划缓存。V5 的 impact/分 kind 百分比读数为历史参考；a2 未再
  插桩分 kind（rate 测试只报总 finalize-infeasible），**不得**把 V5 的分 kind 数
  冒充 a2 读数。

## 4.1 数值容差（子步 min_margin 的 IEEE-754 噪声，2026-12-11）

- **容差来源（V5 历史读数，a2 未复现）**：V5 流上 seed2187（2001–2600 窗）实测
  `min_separation_margin_m = -6.81557033033186599e-10`（bits `be076b0a00000000`；
  `d = SEPARATION_MIN_DIST_M + margin = 2.19999999931844314m`），|margin| < 1e-9 →
  属 `d - 2.2m` 的 IEEE-754 减法/积分舍入噪声（1 nm 级），不是物理破带。
- 共享断言（`run_official_separation_window_impl`）改为
  `min_margin_m > -MIN_MARGIN_EPS`，新增 `const MIN_MARGIN_EPS: f64 = 1e-9;`。
  **物理硬门仍是 `d ≥ SEPARATION_MIN_DIST_M = 2.2m`**；EPS **只**吸收 `d - 2.2m` 的
  减法噪声，**不是物理容差**：任何 margin < -1e-9 仍失败；0 投影 / sep_infeasible 门不变；
  未改 2.2m / 0.4m / 0.25m / W / A_MAX。
- **a2 最终 lib 的 stage2 读数**：`s4_1r_stage2_base_red_holdout_2001_2600` 600-seed
  **绿**（`/tmp/s5b_a2_final_lib_run2.log`，`test result: ok`）：proj=0 / sep_inf=0，
  accepted=3（seeds **2350/2454/2520**），min_margin=**+0.0035m @ seed2267
  pair(11,13)**，below_5cm=2/600，stream_digest
  `1fa9508bb3ca209c80398ba5941623fe5ae964437d3f9946be07f1796aaddbdb`；
  **a2 本跑没有负 margin**，故 EPS 分支在本跑未被触发——它只作为数值守卫保留
  （任何 margin < -1e-9 仍失败）。
- A 五窗最小余量（a2）：401 **+0.1049m**（seed479）、601 **+0.0500m**（seed647）、
  801 **+0.0470m**（seed955）、1001 **+0.0478m**（seed1018）、1601 **+0.0001m**
  （seed1634）。均 > -1e-9（硬门绿），但 **1601 只有 +0.0001m**——开发窗极薄余量，
  如实记录，不当作确认证据。

## 5. Rebase 到 B `a670d96`（a2 收窄）

- scaffold 取 B 审阅版（`TACKLE_SETTLE_REPAIR_OFFSET_M` 改名/注释、
  `shot_keeper_reachable_point` 的 `(point, u)` 顺序与新增测试、helper 注释/守卫）；
  B 审阅 F2/F9 保留：`pass_band_solve` 接球者缺失返回 `(ends, tau, false)`；
  `st.pos[receiver]` 前加 id 域守卫；`plan_pass_with_speed_band` /
  `restart_pass_band_ends` 共用唯一 `pass_band_solve` 速度带实现。
- **a2 相对 V5 的收窄**：
  1. **tackle repair 回退 HEAD**：删除 `prepare_tackle_highlight` 接线与
     `highlight_settle_repairs` 计数；`emit_tackle_highlight_impl` 恢复 HEAD
     （`x2/y2`=`victim_pos`、端点=前视锚点、不移动/不拒绝）；B scaffold 只读 helper
     （`tackle_scheme_targets`/`tackle_repair_targets`/`tackle_anchor_gap`/
     `predict_participant_end`）保留为 S5b.2 预埋（dead_code 注记）。
  2. **B1**：`live_lookahead` 的入口 `predictive_adjust_at_decision` 只在
     `decision_due(t_start)` 时调用；循环内真 D 边界保持；`s4_apply_highlight_entry`
     同条件；`refresh_highlight_targets_at_decision` 仍无条件。
  3. **B5**：`prepare_shot_highlight` 只做候选计数 + 只读 `written_endpoints_ok`
     （独立 audit 计数；不改 keeper 目标/锚点、不拒绝、不产生 repair/reject）。
  4. **B6**：出界 pass 在 `events.push` 前做零 RNG 只读对账（失败只记独立 audit
     计数）；事件/高亮/RNG 序不变。
- 事件流不再与 V5 逐位一致（tackle 回退 + B1 改流）；§3 的 S3C 指纹与 §1 的窗口
  digest 均为 a2 树重录，**不得**用旧 V5 pin 冒充新行为。

## 6. L1 F2 继承（不 waiver，单开预注册标定切片）

同一命令：`cargo test --release --test realism -- --ignored l1_fouls_and_cards
--nocapture --test-threads=1`（401–600，200 场）。

| 阶段 | 犯规/场 | 出处 |
|---|---|---|
| S3b | 23.81 | `notes/s3b-contact-calibration.md` §7.1（黄 3.14/红 0.10/任意球 23.81） |
| S3c | 40.45 | `/tmp/s3c_l1_fouls_7c452ab.log`（2026-12-10，`每场犯规 40.45 ∉ [16,30]`；**本仓内不可自证**） |
| S4（HEAD 4ddc4b6） | **33.67** | `/tmp/s5b_head_l1f2.log`（2026-12-10，clean worktree；黄 4.41/红 0.09/任意球 33.67；**本仓内不可自证**） |
| V5 | **31.45** | `/tmp/s5b_v5_l1f2.log` 与 `/tmp/s5b_v5_l1f2_full.log`（黄 4.13/红 0.11/任意球 31.43；**本仓内不可自证**） |
| **S5b-a2** | **34.13** | `/tmp/s5b_a2_l1f2.log`（2026-12-11，a2 树；**本仓内不可自证**；黄/红/任意球分项在该日志的 panic 前未打印，只报犯规总均值） |

结论（**如实披露，不 waiver**）：a2 **34.13/场**，仍 **∉ [16,30]**；相对 S4 33.67
**高 +0.46/场**，因此**不再宣称 a2 相对 S4 非恶化**（V5 的 31.45 只作历史读数）。
F2 破带在 S4 已存在（HEAD >30），不是 S5b 引入；但 a2 的 tackle 回退/B1/B5/B6 改流后
fouls 略升。**[16,30] 真实带不 waiver**：本切片不宣称 F2 绿；
**单开预注册标定切片**修回（建议 S5b.2 之后做最终标定），不在本切片改行为常量。

## 7. 全量默认/realism 套件与样本重锚（2026-12-11，a2 树）

命令（a2 树，release；不跑 `--ignored` 产物门）：
- lib：`fm_engine-<hash> --skip official --test-threads=4 --nocapture`
  → `/tmp/s5b_a2_final_lib_run2.log`（**4852.76s**，`test result: ok. 336 passed;
  0 failed; 10 ignored; 6 filtered out`，EXIT=0；6 filtered = official 窗由独立跑覆盖）。
- integration：`cargo test --release --no-fail-fast --test p15_behavior_observation
  --test p16_spatial_features --test p17a_behavior_chain_baseline
  --test p17b_diagnosis_report --test p18_behavior_gates
  --test p124_intent_observations --test realism -- --test-threads=2 --nocapture`
  → `/tmp/s5b_a2_final_integration.log`（**≈3877s wall，含构建**；7 个 target 的
  test-time 合计 3797.43s）。

结果：**6/7 target 全绿；`realism` 仅 `gm_canary_seeds` 预期红**（S8b golden 漂移，
seed1 home_score golden=1 vs current=0），其余 **146 passed / 1 expected failed /
32 ignored**。各 target：p124 35/0/2、p15 **12/0/2**、p16 **32/0/6**、p17a 24/0/2、
p17b 30/0/7、p18 6/0/2、realism 7/1/11（1 = gm_canary，预期）。p15 的 contest 补种
（seed6）与 p16 指纹在**冻结源码后的重建**上均绿；诊断首跑（`/tmp/s5b_a2_integration_diag1.log`）
中的 p15 contest 红与 p16 指纹红分别是「样本失效」与「跑中途改源码」所致，均已在最终跑消除。

样本类重锚（**判据不变，换样本**）：
1. p15 截断形态：`FORM_SEED_CANDIDATES` 第一梯队 → **[151(①), 122(②), 229(③)]**，
   V5/旧表保留 fallback；扫描 `/tmp/s5b_a2_p15_scan_61_200.log` / `..._201_400.log` /
   `..._401_600.log`（forms 61..=600：①151/543/550/564、②122/124/231/243/360/464/
   546/562/572/579、③229/307/383/446/548；1..=60 的 gap 段在 seed 57 后被停止，
   未参与选种）。
2. p15 gap 两门：新第一梯队 (1,910.15)/(2,48.52)/(4,5050.15)/(7,368.64)/(9,897.15)/
   (11,723.29)/(12,3954.11)/(13,3542.17)/(16,1493.65)/(17,980.27)，V5/旧 26 条保留
   fallback；同 `/tmp/s5b_a2_p15_scan_1_200.log`（seeds 1..=57 的 68 条命中）。
3. p15 `deterministic_flight_end`：seed **1** 直接命中，无需重锚（9.13s ok）。
4. `observation::truncated_stream_produces_a_full_time_gap_by_design`：候选表加同一批
   a2 gap 样本，V5/旧表 fallback（0.95s ok）。
5. `observation::every_episode_and_restart_object_has_event_indexes_or_a_documented_exception`：
   `FORM_SEED_CANDIDATES` → [151,122,229,…]，V5/旧表 fallback（14.33s ok）。
6. `realism::l2_sent_off_kickoff_seeds`：[12,20,46,50] → **[10,39,54,70]**
   （扫描 `/tmp/s5b_a2_sentoff_scan.log`；10@3128.50 无进球、39@1176.50<3465.5、
   54@178.00<1586.0、70@362.50 无进球）；复跑 ok（54.22s）。
7. S4.1R/G 五个样本测试（历史测试名保留；扫描 `/tmp/s5b_a2_pscan_*.log`，
   本仓内不可自证）：
   - `s41_feasibility_preview_...`：seed2467@1500 → **seed657@1500**
     （long trigger t=444.5 pair(11,14) m=−0.2072m，accepted_t=444.5，min +0.2095m）。
   - `s4_1_restart_prep_predictive_separation_seed684`：seed532 → **seed674**
     （t=3518.5 pair(5,6) m=−0.2050m，accepted_t=3518.5，min +0.1805m）。
   - `s4_1_green_window_deferred_next_window_seeds`：[443,509] → **[554,1083]**
     （def=1 / acc=0；t=2353.0 m=−0.0574 / t=3413.5 m=−0.5628）。
   - `s4_1g_phase1_seeds_684_1780_2047_2236`：[532,1052,2467,2272] →
     **[674,2454,2520,3708]**（674/2454/2520 为 RestartPrep accepted_by_state[4]>0；
     3708 为 OpenPlay accepted_by_state[0]>0，t=2391.5 pair(1,4) m=−0.3185；
     四者 rng_changes=0 / proj=sep=0 / min>0）。**OpenPlay 接受样本稀少**：
     按同一判据扫完 4404 个 5400s seed，state-0 触发/接受仅 seed3708 一例
     （V5 的 2272 在本流为零）；判据与状态覆盖要求不变。
   - `s41r_next_decision_model_matches_production_bit_for_bit`：**674/2454**
     （checks=1 / mismatches=0 / max_diff=0）。**为什么是 2 个**：该门的 base 3
     （V5 候选 532/2467/409）中仅 2 个 checks>0（409 的 checks=0，保真门空转），
     故始终保留 2 个**有效**样本；a2 重锚同样取 2 个（674/2454）。这是防空转的
     换样本，不是降低样本量门槛。
   定向复跑：5/5 ok（feasibility 1.38s、restart prep 4.89s、deferred 9.41s、
   model fidelity 10.12s、phase1 20.93s）。
8. p15 `contest_reasons_and_settlements_are_bound_to_their_own_engine_events`：
   `CONTEST_SEEDS` 22 → **23（追加 seed 6）**。a2 流上 22-seed 集的 `match_end` 收束
   降为 0（`{"pickup": 2909}`）；按同一判据（事实是 `ContestEnd(MatchEnd)`）重扫
   release seed 1..=150，**seed 6** 命中 1 条（扫描
   `/tmp/s5b_a2_contest_me_1_150.log`，本仓内不可自证）。**样本只增不减**，防空转
   下限不变；定向复跑 ok（144.11s）。

**子步 min 的数值容差（2026-12-11）**：`s4_1r_stage2_base_red_holdout_2001_2600` 的
容差沿用 §4.1：`min_margin_m > -MIN_MARGIN_EPS`（`const MIN_MARGIN_EPS: f64 = 1e-9;`）；
**物理硬门仍是 d ≥ 2.2m**，EPS 只吸收 `d − 2.2m` 的减法噪声（任何 margin < −1e-9
仍失败），未改 2.2m/0.4m/0.25m/W/A_MAX。**a2 最终 lib 的 stage2 600-seed 跑绿**：
proj=0 / sep_inf=0、accepted=3（2350/2454/2520）、min_margin=**+0.0035m @ seed2267
pair(11,13)**、below_5cm=2/600、digest `1fa9508b…`；本跑无负 margin，EPS 分支未被触发
（V5 的 seed2187 −6.8e-10 仅作容差来源的历史记录，见 §4.1）。
- `gm_canary_seeds`：golden 漂移（**预期**；S8b 重基线登记，不在本切片改）。

lib 汇总：**336 passed / 0 failed / 10 ignored / 6 filtered（4852.76s，EXIT=0）**。
官方窗被 `--skip official` 过滤，由 §1 的五窗跑覆盖；`gm_canary` 属 realism（见下）
不在 lib。stage2 600-seed 在本次 lib 内跑绿（§4.1）。10 个 ignored 含
`tackle_stream_participants_not_overlapping`（a2 范围，0.027m 判据保留）与历史
ignored 门，未静默删除。
integration 汇总：**146 passed / 1 expected failed（gm_canary，S8b）/ 32 ignored**
（7 target，wall ≈3877s 含构建）。除 gm_canary 外无红；`gm_canary` 的 S8b 重基线
**不在本切片**，未用 `ACCEPT_GOLDEN` 改写基线（日志明确要求审阅后重基线）。
l2 的 11 个 ignored 是既有 `l1_*`/`l3_*`/`p13`/`p31`/scan 等显式门，未静默删除。

## 8. B1/B5/B6 与 tackle 回退的证据（a2）

- **B1（decision 守卫）**：`live_lookahead_impl` 的入口 `predictive_adjust_at_decision`
  只在 `decision_due(intent.t_start)` 时调用；循环内真 D 边界保持；`s4_apply_highlight_entry`
  同条件；`refresh_highlight_targets_at_decision` 仍无条件。测试：
  `b1_non_decision_entry_skips_predictive_adjust`（t=0.6 goal kick：入口不调整、
  与实跑 finalize 网格端点差 ≤0.25m、无 infeasible）与
  `b1_decision_entry_applies_predictive_adjust`（decision 入口置位；内部 shadow 在
  entry 投影已消解 pair 时 `entry_predictive_changed_targets=false`（正确行为）；
  同一 decision 的 **D 入口直接调用**在 adversarial 几何接受调整并改写 targets——
  N1 的等价证据）。两条均通过。
- **B5（shot check-only）**：`prepare_shot_highlight` 只计数 + 只读
  `written_endpoints_ok`（`highlight_check_only_*` 独立 audit）；不改 keeper 目标/锚点、
  不拒绝、shot attempts/rejects 恒 0。测试 `b5_shot_check_only_is_read_only` 覆盖
  「目标不变 + 计数」与「伪造不可达锚点 → 只增 audit 失败、不进 repair/reject」。
- **B6（出界 pass check 前移）**：出界分支在 `events.push` 前做零 RNG 前视对账
  （失败只记独立 audit），push 后的 `plan_goal_kick` 等 RNG 序不变。测试
  `b6_out_pass_audit_is_check_only`：4096 seed 内命中出界通道；事件照发、高亮仍为
  `PassOutOfPlay`；pass candidates=1、check-only checks=1、attempts/rejects=0。
- **tackle 回退**：`prepare_tackle_highlight` 与 `highlight_settle_repairs` 计数删除；
  `emit_tackle_highlight_impl` 恢复 HEAD（`x2/y2=victim_pos`、端点=前视锚点、不拒绝）；
  `tackle_stream_participants_not_overlapping` 恢复 `#[ignore]`（0.027m 判据不动）。
  B scaffold 只读 helper 保留（dead_code 注记，S5b.2 预埋）。

## 9. 未放宽声明

本切片未放宽：`2.2m` 同队间距、`A_MAX`（子步 0.8 m/s）、`0.4m` 场外容差、
`0.25m` `REACH_TOL_M`、L1 [16,30] 真实带（见 §6）、tackle 端点 **0.027m** 判据
（测试与判据均保留，只是按 a2 范围重新 `#[ignore]` 并移交 S5b.2）。
样本重锚只改**样本**；除 §1 的 post-hoc cap 重登记外，判据、阈值、窗口均未改。

**率门口径变化（不是放宽）**：V5 的 tackle-inclusive 5% 口径（1.23%/0.60%，
其中 tackle attempts/rejects=19/19）**作废**；a2 起只对 **pass** 判 5%（逐 seed），
shot/restart 显式 report-only，tackle 不在本片分母。S5b.2 必须重新预注册 tackle 的
分子/分母（分母 = 该类型全部候选，逐 seed）后才能恢复该率门；**不得**把 tackle
从分母删掉后宣称 5% 门通过。
