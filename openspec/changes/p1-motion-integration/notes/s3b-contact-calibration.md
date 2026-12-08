# C1a S3b 接触 / 犯规标定（2026-12-08）

> 目标：S3b 开放比赛 10Hz 连续积分后，L1 犯规从 S5a 的 23.6/场升到官方 401–600 的
> 30.52/场（>30 上界）。本标定调**连续运动下的接触几何 / 时机 / 压迫行为**，把犯规带回
> `[16,30]`，同时保住抢断 `[24,50]`、射门 `[14,29]`、传球成功率 `[0.82,0.90]`、角球
> `[6.68,13.86]` / 单场 max≤26，以及 S3b 双硬门、子步预算、p31/p53。另含审阅要求的
> **分离预测盲区修复**（§5/§9）。
>
> **不改任何概率 / 评分常量**（`FOUL_*_P`、`TACKLE_SUCCESS_RATE`、`CARD_*`、各类 `*_GAIN`、
> `BASE_DEF_*` 等一律不动）。最终生产常量只有**一个**取值变化（`FOUL_PRESS_DIST_M`），
> 另含分离预测盲区修复；无运行时开关/双路径。

## 0. 结论（先给读数）

| 项 | 值 |
|---|---|
| 生产常量 | `FOUL_PRESS_DIST_M`: **8.0 → 6.7**（`engine/src/lib.rs`） |
| 训练 1–160 犯规 | **24.19**/场（sd 6.32） |
| 留出 201–320 犯规 | **23.90**/场（sd 6.03） |
| 最终门 401–600 犯规 | **23.81**/场（官方 L1 复跑；黄 3.14 / 红 0.10 / 任意球 23.81） |
| 同窗其余带（401–600） | 抢断 / 射门 / 传球率 / 角球均复跑 ok（角球 7.97/场、max=19；抢断/射门/传球精确值未重录；标定期为 35.45 / 21.28 / 0.8303 / 7.97，max 22） |
| S3b 硬门 | 20-seed + 401–600（0/200 投影）+ 预算 5-seed [1,2,3,6,17] + seed6/A1 零桥/RNG/p31/p53/指纹均通过；**新增独立窗 601–800 红（seed607，proj=3/sep_inf=2，min −0.0478m）⇒ 本切片停止提交**（golden 仍预期红，见 §7） |
| 阈值复扫（最终夹具） | **6.6 / 6.8 红，6.65 / 6.7 绿**；6.65 是已测最低可行点，6.7 保留（boundary 11 vs 7、20-seed 余量 5.06 vs 4.74cm），旧“6.7 最低”撤回（§5.1） |
| S3c 投影余量（前置） | Owner 先选 B；B 的 601–800 红（seed607 −0.0478m）后按复核数据**条件采纳 A**（wall 0.60 + 线 always + extra6，冻结）。主树 A：**401–600 / 601–800 / 801–1000 均 0/200**（min **0.1001 / 0.0664 / 0.0657m**，三窗 0/200≤5cm）。601–800 不再是留出窗；801–1000 为新确认窗。残余风险 `boundary_infeasible` 2280/2420/2350（非硬门）。**未 commit，待复审后提交**（§5.5–§5.7） |

6.7m **不再是“已证最低阈值”**：最终夹具下 6.65 也可行（6.6/6.8 红）；保留 6.7 的理由是
更大的 budget boundary 样本与略高的 20-seed 余量，不是“低于 6.7 必红”。本标定没有为
把读数压到 21 而放宽或改硬门；B 的 601–800 失败与 A 的复核/采纳见 §5.5–§5.7。
A 已并入主树（未 commit），601–800 不再是留出窗，801–1000 为冻结后新确认窗。

## 1. 快速标定 harness

仓库内的 L1 只跑固定 401–600（种子窗口与常量写死在测试里），无法做参数扫描。标定在**仓库外的
隔离副本** `/tmp/s3b-calib/`（复制 `engine/Cargo.toml` + `engine/src`，加一个临时
`examples/calib.rs`；不入库）里做：

> **本仓内不可自证**：harness、`/tmp/s3b-calib/` 的扫描读数与盲区探针
> `/tmp/blindspot_probe.log` 均未入库，无法由本仓复算；下文这些读数是**选参/修复过程
> 记录**（外部来源：本机 `/tmp`，未入库）。正式结论只认仓内 `realism.rs` 的 L1 复跑与
> S3b 硬门。

- `simulate(seed, MatchConfig{match_duration_seconds: 5400, demo_mode: false, model_version: MODEL_VERSION})`；
- 用与 `engine/tests/realism.rs` 同口径的事件解析统计：`type=foul`、`type=tackle`、
  普通射门（`type=shot` 且 `detail != "header"`）、`type=pass`（`result` + `detail`）、
  `type=pass detail=corner`；
- 每参数一次编译（release，~10s）+ 一次批量跑；多工作副本并行。

**harness 与官方 L1 的校准**（先做一次，不用于选参）：S3b 原始树（8.0m）跑 401–420
（20 seed）：犯规 **32.4**/场、抢断 **36.35**/场；官方 200 场为 **30.52 / 36.7**。
20-seed 子集在 200-seed 均值的 ~1.9σ 内（犯规逐场 sd ~4.7 → SE ~1.05），口径一致。

种子纪律：调参主要用 **1–160**（快跑用 1–80/1–40），验证用 **201–320**。

**Holdout 污染（如实记录）**：6.3 的官方 401–600 读数在选定 6.7 **之前**就被跑过
（用于检查 6.3 是否能过 L1 带），因此 401–600 对 6.7 的选择**不是干净 holdout**。
修正原稿「401–600 只在选定 6.7 后跑」的表述：该窗口的 6.7 读数只作为**最终门**使用，
不再声称未参与选参；201–320 仍是唯一的验证留出窗口。

## 2. S3b 基线（8.0m）

| 窗口 | 犯规 | 抢断 | 射门 | 传球率 | 角球 |
|---|---|---|---|---|---|
| 1–80 | 30.98 ± 6.78 | 35.50 ± 7.21 | 22.08 | 0.8294 | 8.23 |
| 201–240（初始口径核对） | 29.65 ± 7.41 | 36.23 ± 6.10 | 21.90 | 0.8311 | 7.73 |
| 401–600（owner 给定） | 30.52 | 36.7 | — | — | — |

## 3. 单因素扫描

除注明外均为 seeds 1–20（快跑筛方向）；关键点用 1–80 复测。表中只列 L1 影响量，
`shots/pass/corners` 均在带内（除非单列）。

| 参数 | 值 | 犯规 | 抢断 | 射门 | 注释 |
|---|---:|---:|---:|---:|---|
| `FOUL_PRESS_DIST_M` | 8.0 | 30.30 | 37.40 | 23.20 | 基线（1–20）；1–80 复测 30.98/35.50 |
| | 7.0 | 22.40 | 32.75 | 21.45 | 1–80 复测 24.93/34.29 |
| | 6.5 | 23.80 | 35.05 | 22.35 | 1–80 复测 24.18/34.96 |
| | 6.3 | 22.21 | 35.15 | 21.71 | 1–80；训练 1–160 = 21.64（但硬门红，见 §5） |
| | 6.0 | 19.10 | 36.25 | 20.05 | 1–80 复测 19.16/35.03 |
| | 5.0 | 10.80 | 34.50 | 23.65 | 破下界（<16），排除 |
| `DEF_CONTACT_SCALE_M` | 3.5 | 23.40 | **71.70** | 19.40 | 犯规降但抢断破上界（>50），排除 |
| `OPEN_PRESS_STOP_M` | 6.0 | 27.00 | 32.95 | 21.25 | |
| | 7.0 | 27.45 | 30.15 | 25.80 | |
| | 8.0 | 27.30 | 29.30 | **27.95** | 射门贴近上界（29），且抢断余量小 |
| `DEF_APPROACH_SCALE_M` | 3.0 | 31.30 | 37.65 | 21.05 | 无效（犯规不降） |
| `DEF_JOCKEY_IDEAL_M` | 6.0 | 35.70 | 34.15 | 22.10 | 反向，排除 |
| `DEF_JOCKEY_IDLE_MIN_M` | 2.0 | 35.65 | 33.20 | 21.80 | 反向，排除 |
| `ARRIVE_RADIUS_M` | 2.0 | 33.75 | 29.40 | 21.00 | 反向，排除 |
| `TACKLE_DISTANCE_THRESHOLD_METERS` | 10.0 | 29.80 | 37.75 | 22.45 | 几乎无效 |
| `TACKLE_COOLDOWN_TICKS` | 2×TPF | 30.00 | 37.50 | 22.65 | 几乎无效 |
| `CONTACT_PAIR_COOLDOWN_TICKS` | 12×TPF | 30.50 | 38.65 | 22.80 | 几乎无效 |
| `CLOSE_DOWN_STOP_M` | 3.0 | 28.15 | 34.55 | 21.80 | 1–20 有降幅但组合不叠加（§4） |
| `PRESSURE_STATE_HOLD_TICKS` | 0 | 30.35 | 40.70 | **0.00** | 退化（射门=0，除法/NaN 通道），排除 |

方向结论：**犯规对 `FOUL_PRESS_DIST_M` 最敏感**（阈值 + `foul_closeness` 同尺度），
其次是 `OPEN_PRESS_STOP_M`（压迫者停距）与 `DEF_CONTACT_SCALE_M`（但后者抢断破带）。
其余候选在本树上的单因素效应 <1–2 次/场或方向相反。

## 4. 组合 / 坐标下降

| 组合 | 窗口 | 犯规 | 抢断 | 射门 | 传球率 | 角球 | 结论 |
|---|---|---:|---:|---:|---:|---:|---|
| `FOUL_PRESS_DIST_M=7.0` + `CLOSE_DOWN_STOP_M=3.0` | 1–80 | 25.96 | 35.50 | 21.29 | 0.8285 | 7.79 | 不叠加（7.0 单用 24.93） |
| `FOUL_PRESS_DIST_M=7.0` + `OPEN_PRESS_STOP_M=6.0` | 1–80 | 23.65 | 32.54 | 22.69 | 0.8287 | 7.96 | 有效但**硬门红**（投影+预算） |
| `FOUL_PRESS_DIST_M=6.3` + `DEF_PRESS_SCALE_M=8.0`（解耦） | 1–80 | 22.21 | 35.15 | 21.71 | 0.8274 | 8.64 | **与 6.3 单用逐项相同**；硬门仍红 → 主因是犯规资格/尺度，不是 jockey 派生尺度 |
| `FOUL_PRESS_DIST_M=6.3` + `ARRIVE_RADIUS_M=1.1` | 1–20 | — | — | — | — | — | 投影绿、预算 anti-vacuity 红 |
| `FOUL_PRESS_DIST_M=6.3` + `ARRIVE_RADIUS_M=0.9` | 1–20 | — | — | — | — | — | 投影红（seed2） |
| `FOUL_PRESS_DIST_M=6.3` + `OPEN_PRESS_STOP_M=5.2` | 1–20 | — | — | — | — | — | 投影红（seed15） |

组合没有带来可用的更低犯规点：能到 ~21 的 6.3 及其小组合都过不了 S3b 硬门；能过门的 7.0
组合（+`OPEN_PRESS_STOP_M=6.0`）只到 23.65 且需要两个常量。**最终选单常量 6.7。**

## 5. S3b 硬门边界 / S3c 前置（2026-12-08 对抗审阅修订）

硬门：`s3b_actual_10hz_projection_zero_over_20_seeds`（seeds 1–20）+
`s3b_actual_10hz_projection_zero_over_official_401_600`（seeds 401–600）的
`projection_triggers`/`constraint_infeasible` 必须为 0；`substep_budget_never_exceeds_amax`
（最终夹具 5 seed × 300s = **[1,2,3,6,17]**；除预算断言外**要求
`boundary_infeasible > 0` 防止断言空转**）。

### 5.1 最终夹具下的阈值复扫（撤回旧“6.7 最低”结论）

旧 6.6/6.65 的 `boundary_infeasible=0` 来自旧 3-seed 夹具，作废。用最终夹具重跑
（阈值变体在 `/tmp/pc_thresh_*` 隔离副本；日志 `/tmp/thresh_<v>_gates.log`）：

| `FOUL_PRESS_DIST_M` | 20-seed 门 | 官方 401–600 门 | 预算门（boundary） | L1 1–80：fouls / tackle / pass / corners |
|---:|---|---|---|---|
| 6.6 | 绿（min margin 0.0474m） | **红** seed452 t=5365.1 pair(1,2) proj=3, 0.1108m | 绿（7） | 23.44 / 33.98 / 0.8303 / 7.48 |
| 6.65 | 绿（0.0474m） | **绿 0/200**（min margin 0.0083m；6/200 ≤5cm） | 绿（7） | 23.99 / 33.25 / 0.8288 / 7.70 |
| 6.7 | 绿（0.0506m） | **绿 0/200**（min margin 0.0083m；9/200 ≤5cm） | 绿（11） | 25.03 / 34.03 / 0.8282 / 8.01 |
| 6.8 | 绿（0.0600m） | **红** seed516 t=2282.5 pair(2,3) proj=1, 0.0126m | 绿（7） | 26.61 / 34.49 / 0.8312 / 7.80 |

L1 小样本日志：`/tmp/l1_thr_6.6.log` / `6.65` / `6.7` / `6.8`（`CALIB_START=1
CALIB_COUNT=80`）。结论：**可行集非单调**——6.6 与 6.8 红、6.65 与 6.7 绿。
6.65 是**已测最低可行点**；L1 犯规比 6.7 低约 1.0/场（23.99 vs 25.03），但预算
boundary 样本只有 7（6.7 为 11）、20-seed 最小余量 4.74cm（6.7 为 5.06cm）。
本切片**仍保留 6.7**：优先 budget anti-vacuity 与 20-seed 余量；6.65 作为备选记录，
若 owner 选择它需按新流重做全量 fixture/stream 基线。旧“6.7 是保门最低值”表述**撤回**。

### 5.2 归因：入场缓冲与贴边份额/位置连线都承重（更正）

原 note 声称“预测层修复、不是入场缓冲掩盖”，**不成立**。反事实（隔离副本）：
- 去入场缓冲（保留贴边份额/位置连线）：seed3 t=2469.1 pair(3,8) 最小余量
  **−0.011927m**、proj=4（`/tmp/entry_audit_nocushion.log`）；seed29 t=765.0
  pair(11,13) **−0.063384m**、proj=3。与审阅 seed3 0.0119m 读数一致。
- 去贴边份额/位置连线（保留缓冲）：seed543 t=1359.0 pair(1,4) **−0.000518m**、
  proj=1（`/tmp/ablation_noline.log`）；seed29/484 保持绿。
⇒ **两类修复都承重**：缓冲负责入场首段，份额/连线负责贴边非入场 pair；此前“只有
预测层承重”的归因已更正。2.2m 硬门 / `A_MAX·dt` 预算 / 0.4m 通用提前量均未放宽。

### 5.3 entry 审计（豁免收到交接点）

代码已把 `entry_*` 收到 `anchor_motion_for_open_play` 的**一次性交接调用**；交接后的
首段积分计入 `projection_triggers` 硬门（`open_play_entry_segment` 仅作审计计数，不豁免）。
审计结论：**被豁免的积分段数 `entry_seg` 结构上恒为 0**——该 flag 只喂
`entry_first_segment_*` 计数，不进入任何跳过/豁免分支，硬门没有任何豁免段。
- 保留 0.05m 入场缓冲：seed3 / seed29 的 `entry_first_segment_projection_triggers=0`，
  总 proj=0（`/tmp/entry_audit_cushion.log`）。
- 去缓冲：seed3 / seed29 各出现 **3 次首段投影**（`entry_first_proj=3`；seed3 另有
  t=2469.1 的非首段 proj；seed29 全部 3 次均为首段），即**无缓冲时存在隐藏入口盲区**；
  有缓冲时不存在（`/tmp/entry_audit_nocushion.log`）。因此入场缓冲不可删。

### 5.4 S3c 投影余量候选（wall 专用余量未签收）

基线实际（子步投影后）最小同队间距余量（`d − 2.2m`，窗口 capping）：
- 20-seed：min **0.0506m**（seed4）；官方 401–600：min **0.0083m**（seed471
  pair(0,1)），**9/200 ≤5cm**；wall pair min 0.0083m（`/tmp/s3b_gates_baseline_tightened.log`、
  `/tmp/gate401_nowall2.log`）。审阅的 0.5mm 读数在本仓复现为**去份额/连线后**
  seed543 的 0.000518m 投影量，而不是当前基线全局余量。

试探的 wall 专用余量（隔离副本；均不改 2.2m / A_MAX / 0.4m 通用提前量）：
| 配置 | 官方 401–600 | 最小余量 | 结论 |
|---|---|---|---|
| wall 0.75（无额外迭代/连线） | 红 seed525 0.5127m | — | 过激，拒绝 |
| wall 0.60（无额外迭代/连线） | 0/200 | 0.0008m（7/200≤5cm） | 不够 |
| wall 0.60 + wall 位置连线 | 0/200 | 0.0222m（4/200≤5cm） | 不够 |
| wall 0.60 + 连线 + 通用自适应额外 6 轮（仅 d_min<2.3m） | **0/200** | **0.1001m（0/200≤5cm，wall min 0.1056m）** | 达标候选，但非纯 wall |
| 去 wall 余量/连线、保留额外 6 轮 | **红 seed553** t=2442.8 pair(17,18) proj=3, 0.0426m | — | wall 路径仍承重（但不是 543/29） |

候选日志（均在 `/tmp`）：wall075 `/tmp/gate401_wall075.log`；wall060
`/tmp/gate401_wall060.log`；wall060+连线 `/tmp/gate401_wall060_linealways.log`；
联合候选 `/tmp/gate401_adapt6.log`；去 wall/连线保留额外 6 轮
`/tmp/gate401_extra_only.log`；基线 `/tmp/gate401_nowall2.log`。

关键事实：**纯 wall 专用余量无法把 401–600 全局最小余量稳定做到 >5cm**；联合候选
（wall 0.60 + 连线 + 通用额外 6 轮）虽 0/200 且 min 0.1001m，但去掉 wall 余量后
官方红在 **seed553**，seed543/29 被通用额外迭代补偿为绿——**没有复现审阅指定的
seed543/29 红**；去掉额外迭代则 0/200 但 min 只有 0.0222m。即 wall 余量与额外迭代
都对最终门承重，但存在冗余，无法用指定 ablation 把 wall 余量单独钉成 543/29 的
承重件。按“无法稳定 >5cm / 不硬签”要求，**未采用 wall 余量**；候选与代价：
- A（联合候选）：wall 0.60 + 贴边位置连线 + 通用自适应额外 6 轮；门/余量达标，
  代价是全流/fixture/S3c 重基线，且 wall ablation 红点变为 seed553。
- B（当前基线 6.7）：门 0/200，余量 8.3mm，S3c 同路径改动可能再触发。
- C（纯 wall）：全局余量仍 <5cm，不满足目标。

Owner 已在 A/B/C 中选定 **B**；A/C 不采用。独立窗 601–800 的实测红使 S3c 预注册门
未满足，按停止条件不提交 S3b。决策、薄余量清单与失败定位见 §5.5。

### 5.5 Owner 决策 B、S3c 预注册门与独立窗 601–800（2026-12-08）

**Owner 决策：选 B（当前 6.7 基线），不采用 A/C。** 理由（owner 口径）：
- A 的 min 0.1001m 是 2.3m 触发窗的**边缘**（≈2.3−2.2），不是收敛后的缓冲；
- A 的 ablation 因果不可辨识（去 wall/连线后官方红点是 seed553 而非 543/29）；
- A 不覆盖 S3c 最可能的高亮/死球**无目标 pair**（额外迭代仅对 `d_min<2.3m` 的 pair 生效）；
- B 已 0/200（401–600），失败可干净归因；
- 性能上 A 代价不大，但正确性/可辩护性优先。

**Owner waiver（记录，不扩大解释）**：B 的 401–600 薄余量 **8.3mm、9/200≤5cm** 被接受
为 S3b 的提交基线；**不得**写成“S3c >5cm 前置已签收”——该前置未满足。

**S3c 预注册门（冻结）**：`401–600` 与 `601–800` 两个连续窗均须
`projection_triggers=0`、`constraint_infeasible=0`，且子步实际最小余量
`min(d − 2.2m) > 0`。任一窗红 = S3c 不得合并；若 S3c 红，按失败 state 在 entry 缓冲 /
wall+extra 中定向修，且 A 的参数（wall 0.60 + 贴边连线 + 额外 6 轮）必须在**新路径**
重验，不得直接移植。

**独立窗 601–800 实测（B，2026-12-08）**：
`[s3b official 601-800] seeds=200 substeps=6105840 beats=3663504
boundary_infeasible=2151 proj=3 sep_infeasible=2 min_margin_m=-0.0478
min_margin_seed=607 pair=(12,16) below_5cm=7/200 wall_below_5cm=2/200`。
失败定位：**seed607 t=2239.6** pair(12,16)，`entry_first=false`、最近交接
t=2238.0（handoff_phase=highlight）→ **距交接 1.6s**；wall_near=true；首投影/不可行
0.0478m，共 proj=3、sep_inf=2。按 owner 的停止条件（601–800 红或 min<0），
**S3b 提交停止**，不修、不签，等 owner 决定。日志
`/tmp/s3b_official_401_600_and_601_800.log`。

**401–600 薄余量（min≤5cm，9 seed）**：

| seed | min margin | t | pair | state / entry_first | 交接 phase / since |
|---:|---:|---:|---|---|---|
| 471 | **0.0083m** | 5345.1 | (0,1) | open_play / false | **shot_setup / 0.1s**，wall_near=true |
| 587 | 0.0149m | 122.5 | (7,8) | open_play / true | loose / 0.0s |
| 508 | 0.0252m | 1305.5 | (14,19) | open_play / true | loose / 0.0s |
| 484 | 0.0304m | 3726.5 | (1,5) | open_play / true | highlight / 0.0s |
| 490 | 0.0349m | 3944.5 | (13,19) | open_play / true | highlight / 0.0s |
| 443 | 0.0369m | 4973.5 | (14,19) | open_play / true | loose / 0.0s |
| 488 | 0.0420m | 3371.0 | (1,5) | open_play / true | loose / 0.0s，wall_near=true |
| 529 | 0.0457m | 544.5 | (1,2) | open_play / true | loose / 0.0s，wall_near=true |
| 458 | 0.0479m | 4863.0 | (18,19) | open_play / true | loose / 0.0s |

**seed471 是否紧邻 S3c 段**：若只问**重开/死球/高亮**，seed471 **否**——它的 8.3mm
出现在 `shot_setup → open` 交接后 **0.1s**（交接 5345.0，min 5345.1；第二段起点，
故 `entry_first=false`）。但 shot_setup 同属 S3c 的迁移范围，因此它仍紧邻 S3c 将改的
状态交接。其余 8 个 401–600 薄余量全部在 `entry_first` 段（6×loose、2×highlight），
即**9/9 薄余量都紧邻 S3c 状态交接**（1×shot_setup、6×loose、2×highlight）——这是
601–800 红之外的额外风险信号。

**601–800 薄余量（min≤5cm，7 seed；607 为红）**：

| seed | min margin | t | pair | state / entry_first | 交接 phase / since |
|---:|---:|---:|---|---|---|
| 607 | **−0.0478m** | 2239.6 | (12,16) | open_play / false | highlight / **1.6s**，wall_near=true（**红**：proj=3/sep_inf=2） |
| 798 | 0.0192m | 225.5 | (2,5) | open_play / true | loose / 0.0s |
| 632 | 0.0359m | 4190.0 | (2,4) | open_play / true | highlight / 0.0s |
| 606 | 0.0429m | 3468.0 | (13,18) | open_play / true | loose / 0.0s |
| 739 | 0.0442m | 3969.5 | (11,13) | open_play / true | highlight / 0.0s，wall_near=true |
| 770 | 0.0459m | 4458.5 | (5,6) | open_play / true | loose / 0.0s |
| 744 | 0.0485m | 2448.0 | (11,13) | open_play / true | loose / 0.0s |

### 5.6 601–800 诊断与候选实测（2026-12-08，owner 要求的数据，未裁决）

本节不改变 §5.5 的历史记录；主树仍为 B，A 尚未采用。所有候选在隔离树
（`/tmp/pc_candA`、`/tmp/pc_canda/b/c`、`/tmp/pc_A_*`、`/tmp/pc_extra6_only`）运行，未入主树。

**seed607 诊断（trace，`/tmp/trace_seed607.log`，隔离树 `/tmp/pc_trace607`）**：
t=2239.4–2239.6 pair(12,16) 在 x=0 边线附近。p12 被墙钳在 x=0（wall_near），p16 的
open-play target 在 `(0.0, 23.66)`（同样贴线）。层 2 在每个子步都检测到 d_min<2.6
（2239.4: 0.835；2239.5: 0.951；2239.6: 1.206），且 `wall_near=true`、
`already_violating=true`、位置连线已启用（`dir_line=true`）。份额 (0,1) 正确
（p12 方向朝墙→0，p16 全担）；**两人都有 target**，不是无 target 跳过；入场缓冲在
1.6s 前已结束（`entry_first=false`）。失败子步 p16 的 `|Δv|` 已达 `A_MAX·dt=0.8 m/s`
上限（pre `(-0.413,-1.624)` → post ≈`(0.127,-2.215)`），8 轮收敛到预算极限
（d_min 1.73–2.03，仍 <2.2），层 3 只能补 0.0478m 并记 infeasible。
⇒ 根因不是墙份额/无 target/连线未触发/入场缓冲单点漏拦，而是**贴边目标 + 每子步
预算饱和**的几何硬冲突；层 2 知道距离不足但在 `A_MAX·dt` 内无法再推。

**候选 A（wall 0.60 + 贴边线 always + 通用 extra6[d_min<2.3m]）在最终树重建**：
- 401–600：**0/200**，min **0.1001m**（seed541 pair(12,15)），wall min 0.1056m（seed517），
  0/200≤5cm；totals 6103450/3662070/2280。
- 601–800：**0/200**，min **0.0664m**（seed643 pair(14,19)），wall min 0.1111m（seed634），
  0/200≤5cm；totals 6095260/3657156/2420。
- 两窗门测试耗时 161.00s（并行），与 B 的 179.05s 同量级，无显著性能退化。
- 20-seed 门 **0/20**、min 0.1009（seed19 pair(1,4)）；seed6/29/484 回归绿
  （`/tmp/candA_20seed.log`、`/tmp/candA_seed29_484.log`、`/tmp/candA_seed6.log`）；
  budget `max_dv=0.800000`、boundary 11（B 为 7；`/tmp/candA_budget.log`）。
- L1 三测 **3 passed**（`--nocapture` 复跑 520.37s）：fouls **24.34/场**、黄 3.25、
  红 0.10、角球 7.83/max18；tackle/pass 均过带（B 为 23.81/3.14/0.10/7.97/max19）。
  日志 `/tmp/candA_l1_three_nocapture.log`（无 `--nocapture` 的 435.18s 日志
  `/tmp/candA_l1_three.log`）。
- 副作用：`boundary_infeasible` 上升（401–600 2280、601–800 2420、20-seed 305，
  B 分别为 1947/2151/171）——非硬门，但说明 wall clamp 更频繁。
- 日志 `/tmp/candA_401_800.log`（401–600 精确复现此前已知的 0.1001/0.1056，说明重建一致）、
  `/tmp/candA_20seed.log`。

**A 组件 ablation（均只跑 601–800）**：

| 配置 | 结果 | 红点 / min margin |
|---|---|---|
| A 全量 | 0/200 | min 0.0664 |
| 去 extra6（wall+线，E=0） | 红 | seed616 t=1049.1 pair(2,3), proj=1/sep_inf=1, **−0.0161m** |
| 去 wall 0.60（线+extra6，W=0.40） | 红 3/200 | seed608 −0.0712、seed632 −0.0083、seed756 −0.0204 |
| 去线 always（wall+extra6，仅已违反连线） | 红 | seed620 t=5091.7 pair(0,1), proj=2/sep_inf=2, **−0.0518m** |
| 纯 extra6（无 wall/线 always） | **601–800 绿** min 0.0060（1/200≤5cm） | **但 401–600 红** seed553 t=2442.8 pair(17,18), proj=3/sep_inf=1, **−0.0158m**（首投影 0.0426m） |

⇒ 在 A 的三件套里，去掉任一件都会在 601–800 变红；但纯 extra6 又能单独过 601–800、
却在 401–600 红——**因果不可线性归因**（流对组合高度敏感）。只有 A 全量在本次测试中
**401–800 两窗均 0/200 且 min>0**。日志：`/tmp/A_noextra_601_800.log`、
`/tmp/A_nowall_601_800.log`、`/tmp/A_noline_601_800.log`、`/tmp/extra6_only_601_800.log`、
`/tmp/extra6_only_401_600.log`。

**定向候选（均只跑 601–800）**：
- (a) 贴边线方向从“已违反 2.2m”扩到预测 d_min<2.6：**红 seed794** t=4781.9
  pair(0,1), proj=7/sep_inf=4, **−0.2051m**；原 seed607 被修掉（新 min 0.0332
  t=3442.0 pair(0,4)）——**修好 607 但改流后产生更差的新红**，不可用。
  `/tmp/canda_601_800.log`。
- (b) highlight/loose/shot_setup→open 首段复用 entry wall 缓冲（wall pair 入口目标 2.8m）：
  **seed607 原样红**（−0.0478，proj=3/sep_inf=2）；totals 变（6103560）但失败未动。
  `/tmp/candb_601_800.log`。
- (c) 无 target 的贴边 pair 也做 wall/线修正：**totals 与 B 逐位相同**
  （6105840/3663504/2151），seed607 原样红——该窗口无此路径，候选无效。
  `/tmp/candc_601_800.log`。

**若 owner 选 A 的完整代价**：改 `motion.rs` 三处（wall 0.60 提前量、贴边 pair 线方向
always、通用 extra6）；不改 2.2m / `A_MAX·dt` / 普通 0.4m。事件流已变：
`s3b_stream_fingerprint_guard` 红（seed1 `b573c426…` → `7a84ebe2…`，8/8 需重录），
需重录 `S3B_STREAM_SHA256/COUNTS`、重跑完整 release 套件/wasm 哨兵；L1 三测已复跑通过
（见上），golden 仍按 S8b 重基线（预期红）。性能：门耗时同量级；extra6 只对
d_min<2.3m 的 pair 加迭代，未见吞吐退化。**A 未入主树、未 commit，等 owner 在 A /
定向修复 / 暂停 S3c 间裁决。**

### 5.7 A 主树收口、冻结后确认窗与残余风险（2026-12-08）

**主树已并入 A**（`motion.rs`）：W=0.60（贴边 pair 检测/收敛门 2.80m）、贴边位置连线
always、通用 extra6（仅 `d_min < 2.2+0.1m`）；不改 2.2m / `A_MAX·dt` / 普通 0.4m。
新增 4 个只读计数并纳入 20-seed/官方窗口输出：`extra_rounds`（额外轮中实际处理过
pair 的轮数）、`wall_trig`（iter0 贴边 0.60 触发 pair 数）、`line_dir`（位置连线方向
修正的 pair·轮次）、`extra_scans`（额外轮 pair-scan 数）。

**冻结配置门读数（主树 A，0/200 均含 0/200≤5cm）**：

| 窗口 | 0/200 | min margin | wall min | boundary | extra_rounds | wall_trig | line_dir | extra_scans |
|---|---|---|---|---|---|---|---|---|
| 401–600 | **0/200** | **0.1001m**（seed541 pair(12,15)） | 0.1056m | 2280 | 3837724 | 16826 | 140074 | 420431114 |
| 601–800 | **0/200** | **0.0664m**（seed643 pair(14,19)） | 0.1111m | 2420 | 3839793 | 15431 | 129212 | 420856460 |
| 801–1000 | **0/200** | **0.0657m**（seed998 pair(0,4)） | 0.0948m | 2350 | 3825954 | 16856 | 140239 | 419133679 |
| 20-seed | **0/20** | 0.1009m（seed19 pair(1,4)） | — | 305 | 385971 | 1667 | 14115 | 42318090 |

**601–800 已不再是留出窗**；**801–1000 为配置冻结后的新确认窗**（0/200、min 0.0657m>0）。
W/E/line 已冻结，**不再调参**。日志 `/tmp/mainA_401_800.log`（三窗）、
`/tmp/mainA_801_1000.log`、`/tmp/mainA_20seed.log`。

**其余验收（主树 A）**：
- L1 三测 **3 passed**，1067.16s（`--nocapture`）：fouls **24.34**/场、黄 3.25、红 0.10、
  角球 7.83/max18（B：23.81/3.14/0.10/7.97/max19）。
  `/tmp/mainA_l1_three_nocapture.log`。
- budget `max_dv=0.800000`、boundary 11；seed6/29/484 绿（`/tmp/mainA_budget.log`、
  `/tmp/mainA_seed_regressions.log`）；p31 **20 passed**、p53 **14 passed**
  （`/tmp/mainA_p31.log`、`/tmp/mainA_p53.log`）。
- 流指纹按纪律重录 8 seed（seed1 `7a84ebe2…`），guard 绿 31.43s
  （`/tmp/mainA_stream_guard.log`）。fixture 重采：p15 形态 `[16,17,26]`、gap
  `1@4025.75 / 2@3137.24 / 3@1808.20 / 4@270.18`（扫描 `/tmp/mainA_p15_scan.log`）；
  observation 同表；p16 33 passed/0 failed/5 ignored（`/tmp/mainA_p16_after_resample.log`）。
- p124：**35 passed / 0 failed / 2 ignored**（331.23s）。`purification_over_intent_features_
  reproduces_the_verdict` 已删除 `#[ignore]`；按 owner 规则把 R6 跨臂信号
  `drop_passcount/pressure_share` = **0.346（|Δ|=0.154）**写成**新发现**：钉值
  0.346±0.03 并断言**仍越 0.15**，其他非循环意图特征仍 ≤0.15，**0.15 阈值未动**；
  产物 Markdown/notes 与 plan 同步改写；S8b 用 C1a 完整流重跑确认
  （`/tmp/mainA_p124_final.log`）。
- realism fixture/detector 重采（A 流）：
  - `p6_goal_kick_produced_on_off_target`：A 流下门将**开放比赛长传**（seed1 t=344，
    x=0.9642，无 `to`）被旧查找器误当门球；查找器按测试语义（“从门线飞向中场”）
    要求起点贴门线（判据本身未变），修后 1 passed（`/tmp/mainA_p6_gk.log`）。
  - `l2_sent_off_kickoff_seeds`：旧 124/159/209/67 中 124 已无红牌；按同一判据重扫
    seed 1..=300，命中 14 个，取 **6 / 36 / 57 / 83**（红牌>0、罚下零参与、开球无自传），
    1 passed（`/tmp/mainA_red_scan.log`、`/tmp/mainA_l2_sentoff.log`）。
  - `l2_cross_event_invariants`：seed1 的 1.90m 传球落在填拍速度带 10 m/s 边界；
    序列化坐标量化（≤0.0126m ⇒ filled_speed ≤0.066 m/s）使「内部是否在带内」不可判。
    新增 `PASS_FILL_BAND_QUANT_EPS_MPS=0.07` 的不可判带（与 0.52m 下限同理），
    判据本身未变；复跑 **1 passed，664.40s**（`/tmp/mainA_l2_cross2.log`）。
- **完整 release 套件（最终稳定树，A 冻结 + p124 新发现改写，2026-12-08）**：
  lib **295 passed / 0 failed / 7 ignored**（891.01s）、p124 **35/0/2**（335.05s）、
  p15 11/0/1（132.62s）、p16 33/0/5（109.62s）、p17a 24/0/2（21.97s）、
  p17b 32/0/3（130.22s）、p18 6/0/2（3.90s）、realism **7 passed / 1 failed /
  9 ignored**（991.99s）、doc-tests 0；**唯一红为预期 `gm_canary_seeds`**（golden seed1
  home_score=1 vs current=2；golden 未 accept，S8b 重基线）。日志
  `/tmp/full_release_mainA3.log`（历史 A2 运行见 `/tmp/full_release_mainA2.log`）。
- wasm 由 A 最终源码重建（331985 B，sha256 `4365289…bf687d`，构建
  `/tmp/wasm_build_mainA.log`）；benchmark 哨兵**预期红** 9 pass/1 fail，漂移
  hd 24.7935→24.2545、ad 24.3470→24.0248、spread 15.4996→15.5294、gap 6.6248→6.9612、
  width 41.8256→42.1158、ballDist 15.1863→13.3811；**不重生成基线**
  （`/tmp/benchmark_sentinel_mainA.log`）。

**残余风险（不作硬门，D4.4#8 报告项）**：`boundary_infeasible` 由 B 的 1947/2151
（401–600/601–800）升至 2280/2420，801–1000 为 2350；20-seed 由 171 升至 305。
说明 A 的 wall/extra 修正让 wall clamp 更频繁；S3c 需继续观察，若恶化再定向处理。
A 的三件套是**非线性最小必要集**（§5.6 单件 ablation 均红），不宣称单件充分。

## 6. 最终读数（选定 6.7m）

| 窗口 | 犯规 | 抢断 | 抢断成功率 | 射门 | 传球率 | 角球（max） |
|---|---:|---:|---:|---:|---:|---:|
| 训练 1–160 | **24.19 ± 6.32** | 35.36 ± 6.67 | 0.539 | 21.83 | 0.8289 | 8.26（16） |
| 验证 201–320（D9.1 留出） | **23.90 ± 6.03** | 36.28 ± 6.39 | 0.544 | 20.99 | 0.8313 | 7.73（16） |
| 最终门 401–600（盲区修复后官方 L1） | **23.81**（sd 未重录；三门均 ok） | 带内 | 带内 | 带内 | 带内 | 7.97（19） |

派生的 L1 纪律读数（401–600，盲区修复后官方复跑）：黄牌 3.14/场（带 [2.0,5.0]）、
红牌 0.10/场（≤0.8）、任意球 23.81/场（与犯规一致）。

## 7. 官方 L1 / 硬门复跑

### 7.1 盲区修复后最终树（2026-12-08）

- `l1_fouls_and_cards` **ok**：**23.81/场**（黄 3.14、红 0.10、任意球 23.81）。
- `l1_tackle_dilution_and_slot_mix` **ok**（角球 max=19、均值 7.97/场；抢断体量/成功率、
  界外球均在带内）。
- `l1_pass_completion_rate` **ok**。
  （三测试同进程共享 200 场聚合；`--ignored` release。最终树二进制复跑 **469.48s**，
  3 passed，日志 `/tmp/l1_three_final_tree_rerun.log`；带 `[fouls]`/`[corners]` 打印的
  `--nocapture` 复跑 534.90s，日志 `/tmp/l1_three_final_tree_ignored.log`。）
- S3b 扩展硬门：
  - `s3b_actual_10hz_projection_zero_over_20_seeds`：**0/20**；totals 609965 子步 /
    365979 beat / boundary_infeasible 171 / entry_projection_triggers 1314 /
    entry_infeasible 6（entry_* 单独计，不作硬门）。
  - `s3b_actual_10hz_projection_zero_over_official_401_600`：**0/200**；totals 6,052,985 子步 /
    3,631,791 beat / boundary_infeasible 1947。
  - `s3b_actual_10hz_projection_zero_over_official_601_800`（S3c 独立窗）：**红 1/200**，
    seed607 t=2239.6 pair(12,16) proj=3 sep_inf=2，min margin **−0.0478m**
    （`entry_first=false`，距 highlight 交接 1.6s，wall_near=true；§5.5）。
    加入只读交接上下文读数后 401–600 复跑逐项不变（6052985/3631791/1947，
    min 0.0083 / 9≤5cm），`s3b_stream_fingerprint_guard` 绿（22.02s）——行为未受读数影响。
    日志 `/tmp/s3b_official_401_600_and_601_800.log`。
  - `s3b_projection_blindspot_seed29` / `s3b_projection_blindspot_seed484` **ok**；
    `substep_budget_never_exceeds_amax` max_dv=**0.800000**、boundary_infeasible=7
    （5 seed × 300s，含 seed6/17 wall 覆盖；明细 `/tmp/s3b_budget_final_tree.log`）；
    `s3b_seed6_boundary_separation_no_projection` **ok**。
    S3b 六测同进程日志 `/tmp/s3b_gates_baseline_tightened.log`（6 passed，149.63s；
    含 20-seed/官方余量读数）。
  - 余量读数（基线）：20-seed min **0.0506m**；官方 401–600 min **0.0083m**（seed471
    pair(0,1)），**9/200 ≤5cm**；wall pair min 0.0083m。entry 审计：0.05m 缓冲下
    seed3/29 `entry_first_proj=0`；去缓冲各 3 次首段投影（§5.3；日志
    `/tmp/entry_audit_cushion.log` / `/tmp/entry_audit_nocushion.log`）。
  - p31 **20 passed**、p53 **14 passed**（`/tmp/p31_final_tree.log`、`/tmp/p53_final_tree.log`）。
- 完整 release 套件（加入只读交接读数与 601–800 独立门**之前**的树；加门后按 owner 停止
  条件未复跑全套。跳过该门的 lib 复跑：293 passed / 0 failed / 7 ignored / 1 filtered，
  343.06s，日志 `/tmp/lib_suite_after_601_gate.log`——lib 除新增门外逐项不变）：lib 293 passed / 0 failed /
  7 ignored（341.84s）；p124 35/0/2（195.39s）；p15 11/0/1（87.88s）；p16 33/0/5
  （70.63s）；p17a 24/0/2（15.47s）；p17b 32/0/3（100.01s）；p18 6/0/2（1.84s）；
  realism **7 passed / 1 failed / 9 ignored**（694.73s），唯一红为预期 `gm_canary_seeds`
  （golden seed1 home_score=1 vs current=2；golden 未 accept，S8b 重基线）；doc-tests 0。
  日志 `/tmp/full_release_s3c_final.log`。
- benchmark 哨兵（`viewer/engine.wasm` 由最终源码重建，含只读交接读数；331511 B，
  sha256 `ae483d71…8324a`，构建 `/tmp/wasm_build_s3c_final2.log`）：**预期红**，引擎行为
  漂移 hd 24.7935→23.6158、ad 24.3470→24.2247、spread 15.4996→15.2975、gap 6.6248→6.9599、
  width 41.8256→41.9122、ballDist 15.1863→13.3061；**不重生成基线**。
  日志 `/tmp/benchmark_sentinel_s3c_final2.log`（9 pass / 1 fail；加入读数前的重建
  `/tmp/benchmark_sentinel_s3c_final.log` 与历史 `/tmp/benchmark_sentinel_final_tree*.log`
  漂移相同）。
- `l1_shot_result_distributions` 的既存 S3 红（禁区内 goal 比例）与本标定无关，仍按
  `notes/l1-bands.md` §1 记录；本标定不触碰射门分桶。

### 7.2 历史（标定选参阶段，blindspot 修复前）

- 6.7 选定时曾跑过 401–600（`23.55` 犯规；选参期外部 harness 读数，**本仓内不可自证**）
  与三 L1 门；该读数在盲区修复后已由 §7.1 的 23.81 取代。6.3 的 401–600 在选点前已跑
  （holdout 污染，见 §1）。
- 行为变化后 `S3B_STREAM_SHA256/COUNTS` 按仓库既有纪律重录（8 seed 全流，最终值见
  `engine/src/lib.rs`；录制来源 `s5a_stream_fingerprint_recorded` 的 `[s5a stream]` 行）。
  S8b 仍须用最终流重基线 golden。

## 8. 机制

S3b 的开放比赛段把位置从「2Hz 单拍步进」换成「0.1s 连续积分」。防守者的目标点不变，但
整个 0.5s decision 窗口内都保持运动，`st.pos` 在 decision 边界上的最近防守距离分布整体
左移；犯规资格（`dist_m ≤ FOUL_PRESS_DIST_M`）与 `foul_closeness = 1 - d / FOUL_PRESS_DIST_M`
同时受益，导致同一批 decision 里 `score_foul` 更常压过 contain/jockey，犯规从 S5a 23.6
升到 30.5+。把资格与尺度从 8m 收到 6.7m 后，6–8m 的「可犯规但不够贴身」机会点减少，
`foul_closeness` 在 2–4m 的斜率变陡但资格窗口同步收紧，净效应是犯规回到 ~24/场；
抢断/射门/传球/角球的体量带对这条几何不敏感（实测均在带内）。

`DEF_PRESS_SCALE_M` 派生自 `FOUL_PRESS_DIST_M`，因此 jockey 的远距 `distance_fit` 衰减
也从 8m 收到 6.7m；解耦实验（`DEF_PRESS_SCALE_M=8.0`）与 6.3m 单用的全部读数逐项相同，
说明这条派生尺度在现行打分竞争里不是主因，**主因是犯规资格/`foul_closeness`**。

## 9. 最终 diff 清单

生产代码（`engine/src/lib.rs`）：
- `FOUL_PRESS_DIST_M`: `8.0` → `6.7`；
- 跟随注释更新：`FOUL_PRESS_DIST_M` 标定段、`DEF_CONTACT_SCALE_M` / `DEF_PRESS_SCALE_M`
  注释、`BASE_DEF_FOUL` 历史注记、`OPEN_PLAY_PASS_PRESSURE_M` 历史注记、
  `foul_closeness` 注释；
- 测试侧必要重录：`S3B_STREAM_SHA256` / `S3B_STREAM_COUNTS`（8 seed，行为窗口记录）。

分离预测盲区修复（`engine/src/motion.rs` + `engine/src/lib.rs`，§5/§7.1）：
- 预测层边界感知份额 + 已违反且贴边 pair 改用位置连线方向（`plan_predictive_separation`）；
- 开放比赛交接入场 2.25m 缓冲（`anchor_motion_for_open_play` 调
  `project_entry_separation`，报告计入 `entry_*`）。
- **entry 豁免收到交接点**：`entry_*` 只记交接调用；交接后首段积分计入
  `projection_triggers` 硬门（`open_play_entry_segment` 只作审计，不豁免）。
- **新增只读余量读数**：`min_separation_margin_m`（子步投影后实际 `d−2.2m`，窗口
  capping）、`min_wall_separation_margin_m`、entry 首段审计计数，以及薄余量归因用的
  `min_separation_margin_entry_first/handoff_t/handoff_phase`（交接前非开放类别
  highlight/loose/dead_ball/restart_prep/shot_setup）；不参与行为/门限。
- `2.2m` 分离门 / `A_MAX·SIM_DT` 预算 / `0.4m` 通用预测提前量均未放宽。
- **新增 S3c 独立窗 601–800 硬门**
  （`s3b_actual_10hz_projection_zero_over_official_601_800`）：与 401–600 共用断言
  （0 投影 / 0 分离不可行 + min margin>0）并打印 ≤5cm 明细；实测 **seed607 红**，
  故 S3b 停止提交（§5.5）。
- Owner 选 B、A/C 未采用（§5.5）；`FOUL_PRESS_DIST_M` 维持 6.7；
  `S3B_STREAM_SHA256/COUNTS` 因行为未变保持原值（stream guard 绿）。

新增 note：本文件。

无运行时开关、无第二套路径、无概率/评分常量改动。

## 10. 复现

临时 harness 不在仓库内。复现参数扫描：在 `engine` 的隔离副本里把
`FOUL_PRESS_DIST_M` 改为目标值，release 跑
`CALIB_START=<seed> CALIB_COUNT=<n> examples/calib`（90min，`simulate()`），按本文 §3–§6
的 seed 窗口聚合。阈值复扫用 `/tmp/pc_thresh_<v>` 副本（§5.1），L1 1–80 用
`/tmp/s3b-calib-s3c`（`CALIB_START=1 CALIB_COUNT=80`）。最终门用
`CALIB_START=401 CALIB_COUNT=200`。官方门用 §7.1 列出的 L1 三测与 S3b 硬门测试
（`cargo test --release --test realism -- --ignored …` /
`cargo test --release --lib s3b …`）。
