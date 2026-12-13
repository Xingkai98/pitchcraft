# S7b 预注册 v5（C1a：ShotSetup/shot_expiry 连续化 + 行为重锚）

> 状态：**FROZEN — v5（base `S7A_FINAL_SHA=a7775211…`，2026-12-14）**；冻结 commit `a8751f3`，
> tasks 6.33 声明冻结。S7b-0 STOP 执行记录与偏差见 `notes/s7b0-stopped.md` 与
> `notes/probes/s7b0/s7b0-report.md` §0 ERRATA（2026-12-14）：**STOP 维持；v5 候选 ID 不得用于严格评分；
> 修正门物理下机制 A 仍可行；需 v6**。本次只改状态头，不改下方冻结门文本/阈值。
> 入库副本取代原 `/tmp/s7b-prereg-v5.md`；v4→v5 的 13 条映射见 `notes/s7b-prereg-changelog.md`。
> 上游：S7 冻结预注册 `.../p1-motion-integration/notes/s7-prereg.md`（**S7-prereg**）；S7a 验证记录
> `.../notes/s7a-verification.md`（**S7a-note**）。
>
> 溯源：**[P1]** 仓内指针/公式；**[P2]** 本仓内不可自证；**[P3]** 本预注册工程设定（冻结后不得改）；
> **[P4]** S7b-0/S7b 实测后填（draft 留空）。

## 0. 基树、切片、签收与前置

### 0.1 基树

- S7b 基树 = **`S7A_FINAL_SHA = a7775211d65ee4d904fc9ca3d043b4ac1006aa70`**（S7a 已合入，2026-12-14
  fast-forward；主树 clean）[P1: coordinator 本轮消息 + final SHA]。**不再占位**。S7b-0/S7b-engine/
  S7b-viewer 全部以此 SHA 为基；不得在旧树/脏树上叠。
- 回滚目标 = `a7775211d65ee4d904fc9ca3d043b4ac1006aa70`；不得回滚到 `36c1c50`（S7a 之前）
  [P1: S7-prereg §4.3(10)、§7.4]。

### 0.2 切片与 commit 分配（不得再拆）

1. **S7b-0 probe commit（独立、在 mechanism 之前）**：候选只 A/C（B 负对照）；无候选过门 ⇒ STOP 重设计。
   **文件范围（写死）**：
   - `engine/tests/realism.rs`：`#[ignore]` 的 `s7b0_401_600_paired_selection_gate`（命令带
     `-- --ignored --exact`，外层 harness 检查非零 test count/`1 passed`）；
   - `openspec/changes/p1-motion-integration/notes/probes/s7b0/`：harness、fixture preflight identity、
     seed list、S7a baseline JSON（per-seed counts）、S7b-0 raw JSON/CSV、note；
   - 结果摘要 `/tmp/s7b0-probe.md`（[P2]）。
   S7b-0 commit **不包含** mechanism 生产改动；mechanism/re-anchor 的文件范围见 §0.2(2)(3)，二者不得混。
   probe harness 本身可复用 selection gate 的解析器，但不得改 L1 断言。
2. **S7b-engine 机制 commit**：engine 连续化 + expiry tail + P29/p16 重写 + **S7a golden 测试数据** +
   **S7a 基线退役**（`s7a_nonbeat_event_digest_matches_head`、`s7a_legacy_d_beats_baseline_8seeds`、
   `s3c_shot_expiry_flushes_legacy_beat_not_overwritten` 等）。预期 S3C/A/p16/continuity 旧 pin 红；
   中间 commit 不适用“仅 golden 红”规则。
3. **S7b-engine re-anchor commit**：只改 **pin/test-expectation 常量**（S3C/A digest/counts 在
   `engine/src/lib.rs` 的常量数组、测试期望）与 notes；**不改生产逻辑/行为**。pins 在 engine source
   里，所以 re-anchor 必然改 `engine/src/lib.rs`，但不得改任何生产代码路径。golden 数据仍在 mechanism
   commit。机制+re-anchor 两个 commit 是一个回滚单元。
4. **S7b-viewer**：在 re-anchor 后；严格 dt + wiring + `?v=`；可独立回退（不改引擎流）。

### 0.3 对冻结 S7-prereg §4.3(7) 的签收修订（仅 S7b-0 选择门）

- coordinator 于本轮**显式签收**：401–600 的 paired delta 作为 **S7b-0 选择门**，是对冻结 S7-prereg
  §4.3(7)“射门分布仅报告”的修订。**范围仅限 S7b-0 选择**；S7b 最终 L1 仍 report-only；绝对带不放宽、
  known-red 不得写成全绿。签收记录：本轮 coordinator 消息（2026-12-13），无仓内文件号；实现时在
  `notes/s7b-verification.md` 复述。
- 选择门测试 `s7b0_401_600_paired_selection_gate`：见 §2.6/§4.9；命令、变异行、DoD 必须一致。

### 0.4 中间 commit 红规则与 divergence 规则

- 机制 commit 预期与 S3C/A/p16/continuity 旧 pin 冲突；默认套件“仅 golden 红”不适用于中间 commit；
  PR 附“预期 pin 红”清单。只有 re-anchor 后默认套件才要求仅 golden `gm_*` 红。re-pin 后不得改
  **生产逻辑/行为**；若必须改，重做 re-anchor 并重跑受影响门。
- **divergence 规则（修正 v2 误杀）**：**前缀到 `t_first_setup`（第一个 ShotSetup decision）完整流
  （含 beat）与非 beat 字节逐位一致**；之后的分歧**不自动按“非 ShotSetup window/tail ⇒ STOP”判红**——
  drive 段的第一处分歧是预期的。之后分歧必须由 ShotSetup 机制解释（§4.7 的 in-situ 参考/配对证据）；
  无法解释的非 beat 分歧才 STOP。

### 0.5 S2C `rng_unchanged_by_extra_beats`（`lib.rs:27834`）

- 该测试的 S2C 绝对前缀（`S2C_DECISION_RNG_PREFIX_SEED1`，`lib.rs:23960`，10 个 decision，t=0.5..5.0）
  在 `t_first_setup < 5.0` 时会被 S7b 合法改写。处理（冻结）：
  1. 保留“多发 beat 不消费 RNG”（with_beats == no_beats）与 `inter_decision_rng_changes==0`；
  2. S2C 绝对前缀断言**收窄到 `t < t_first_setup` 的 decision**；
  3. 收窄后前缀 ≥1 decision ⇒ 在该子集上保留断言；=0 decision ⇒ 改用“前 5s 无 ShotSetup”的 fixture
     覆盖；若 fixture 也不可行，退役该绝对前缀断言并记录；
  4. 逐 seed 记录 `t_first_setup` 与收窄后的前缀长度。不得让 ShotSetup 改写后的前 5s 继续冒充 S2C 等价。

## 1. 范围 / 非范围

**做**：ShotSetup 连续段；`shot_expiry_flush` → 零 RNG OpenPlay expiry tail（保留 flag，不新增 SegmentState）；
carrier target 只 A/C（B 负对照）；`planned_step_end_m`（ball pre-write）与 `planned_end_m`（报告/gate）
拆分；precision/entry tolerance；
ball save/restore；anchor/planning 完整性；提交/积分/发射零 RNG；in-situ per-decision RNG 参考；
`all_production_beats_have_dt`；p16；P29 四测 + drive-to-arrival；S3C/A 重锚；L2 收紧；401–600 paired
选择门；viewer 严格 dt/wiring/`?v=`；行为重锚与回滚。

**不做**：不改非 ShotSetup 状态机；不把 OpenPlay decision 目标规划提前到 expiry 边界；不放宽门/带/cap；
不用 (b) 位置/速度覆盖；不新开 L1/ratchet/benchmark/golden v12/`MODEL_VERSION`（S8b）；不改
`interpretation.js`；不 sync/archive delta spec；不声称 S6；不新增 seed/window
[P1: S7-prereg §0.2、§8.2、§8.3]。

## 2. S7b-0：候选、冻结实现与选择门（机制冻结前必须完成）

### 2.1 候选（只 A/C 可选；B 负对照）

- **A（可选）**：target = 最终射门点 `(clamp(p.x + dir*(dist-target_dist), 0, 105), p.y)`；`dir=±1`；
  `precision[carrier]=true`（0.25m 到达 [P1: `motion.rs:49`]）；`ENTRY_TOL_A=0.25m`。
- **C（可选）**：target = `(p.x + dir*min(dist-target_dist, 8.0), p.y)`；`FAR_WAYPOINT_M=8.0` [P3]；
  `precision[carrier]=false`（1.0m 到达 [P1: `motion.rs:47`]）；`ENTRY_TOL_C=1.0m`。
- `ENTRY_TOL` 是 **decision 阈值**（0.25/1.0）；测量门在 `entry_dist` 上额外 `+0.05m` 吸收 separation
  push（§2.3 gate 5）。不做 `ENTRY_TOL=arrive_radius+0.05` 的 decision 侧改写。
- **B（负对照，不可选）**：target = `(p.x + dir*min(rem, 2.5), p.y)`；precision 0.25。**真实失败是
  gate 3：`ss≈0.74 < 0.90`**（precision/到达语义压低 per-decision 稳态步长）。**gate 6 的预期 entry=4
  是 B 满足的**，不得写“gate 3/4/6 必挂”；gate 4 的 reachable 子集 B 可能通过。34m 是
  `sample_shot_target` 的 **target distance** 上限 [P1: `lib.rs:3683-3700`]，**不是 `rem`**；`rem` 可更大。
  B 的失败读数作为负对照证据保留，**不占选择名额**。
- **无其它候选**；选择顺序固定 **A→C**；不得事后换候选/回退。
- **禁止 (b)**：不得给 carrier 额外位置/速度覆盖；运动权威唯一。

### 2.2 冻结实现（探针绑定一个实现，先于任何 seed 运行）

- **`planned_step_end_m`** = `p + dir*min(rem, 2.5)`（**legacy 等价的 decision 名义步长端点**，clamp）；
  用于 **ball pre-write** 与 `s7b_ball_input_matches_legacy_reference` 的逐位对账。
- **`planned_end_m`** = **模拟 decision 末位置**（用当前 v0/TARGET_MODE target/积分器模拟 0.5s，
  `clamp ≤2.5m`）；**仅用于报告/gate**，不用于 ball pre-write。A/C 的 target 可远，但 `planned_end_m`
  仍是 2.5m 上限的预测末位置。
- **C 的 8.0m 是 TARGET_MODE 目标，不是 per-decision step**；per-decision step 恒为
  `min(rem,2.5)`，gate 2 用 `planned_step_end_m`（≤2.5m）。
- 目标写 x-only：`(p.x + dir*min(rem, X), p.y)`；`dir=±1`；不得写 y。
- 积分器契约：`integrate_substeps_masked_ex` [P1: `motion.rs:1472`]；`dt_total=segment dt`；
  `SIM_DT=0.1`；`extra_iters=6` [P1: `lib.rs:8602`]；`wall_tangent_fix=true`；非 carrier
  `precision=false`；`MotionMode::Hold` cap 5.0 [P1: `motion.rs:865-873`]；drive main speed=5.0、
  window main speed=0.0 [P1: `lib.rs:10678/10616`]；`SHOT_DRIVE_MAX_TICKS=16` [P1: `lib.rs:900`]；
  禁 (b)。
- Entry 判定：`dist_to_goal_m` 仅 x-depth；短路顺序 `dist <= target_dist + ENTRY_TOL || ticks==0`
  （epsilon 1e-6）[P1: `lib.rs:10651-10663`]；非终结 entry（decision 后仍 `shot_setup.is_some()`）
  清零 active 一次；hold/commit 分开。
- 冻结 fixture 初始 `MotionState`/位置/朝向/decision 索引。**两套 v0（四处统一：§2.2/§2.3.6/§4.4.1/§10）**：
  - **M**：`v0=(4,0)`、heading 朝球门、y 在门线；7m/target3；**预期 entry A/C=3、B=4**；
  - **R**：`v0=(0,0)`、同 heading/y；**预期 entry A/B/C=4**（from rest）。
  门 6 用 M 的 A/C=3、B=4；R 只作 from-rest 对照，不得与 M 混写。
  **推导不是声明**：probe harness 的 `s7b0_fixture_entry_identity` 在跑候选前用冻结 integrator 方程
  复算 M/R 的 entry decision（冻结 v0/target/precision/decision 索引），断言 M A/C=3/B=4、R A/B/C=4；
  复算不一致 ⇒ probe failure，不得进入候选。物理直觉：M 从 4 m/s 起步、需 4m，A/C 3 拍到达、B 的
  2.5m waypoint+0.25 precision 4 拍；R 从静止，三者均 4 拍——最终以 preflight 复算为准。
- 探针必须走**完整 mover planning + separation 路径**（真实 `plan_mover_targets` + 分离/积分），
  不得用简化路径测 lateral push。
- 候选 ID/参数 manifest 入库；任何参数在跑过任何 seed 后不得改；改了 = 新 candidate ID + 全量重跑。

### 2.3 门物理（P3，冻结）

1. 每个 drive 段的 gate 1：**排除首个加速段**；其余段要求 `actual_dx >= -0.05m`，**或** heading
   error >30° 且记为 **turn-in-place**（记录 heading/位移证据）；边界 clamp 单独记录。若
   `actual_dx < -0.05m` 且非 turn-in-place/clamp：最后接近段（`rem <= 2*ARRIVE_RADIUS_M + ENTRY_TOL`）
   只报告；其余段 **红（候选失败）**；任何 `actual_dx < -0.25m` 即使最后接近段也红。
2. 每个 drive decision：`actual_dx_decision <= |planned_step_end_m - p| + 0.05m`；`planned_step_end_m`
   恒为 `p + dir*min(rem,2.5)`（A/B/C 同一口径）；**不用 C 的 8.0m**。
3. 稳态 `ss=actual_dx/(5.0*dt)`，**population 冻结**：总是排除 drive 前 0.5s；只有**达到 cap** 的
   drive 才排除 pre-cap 段；**never-cap** drive 用 0.5s 后的段评估。每候选 ss 样本 **≥10 段**，否则
   probe failure（防 median/p10/p99 空转）。`median(ss)∈[0.95,1.00]`、`p10>=0.90`、`p99<=1.02`。
   B 是 never-cap，按 0.5s 后段评估，其 `ss≈0.74` 失败可判定。
4. reachable = **实际 v0 的 16 拍可达距离 `R16(v0)`**（由冻结积分器模拟/冻结值，不是 16×2.5=40m）；
   `drive_start_rem <= R16(v0)`。**硬门 `reachable && exhausted==0`**；只有 `rem > R16(v0)` 可
   exhaustion，单独报告 `rem∈[30,34]` 的 share。
5. entry_dist 仅对**非 exhaustion entry**：`entry_dist ∈ [target_dist - STEP, target_dist + ENTRY_TOL + 0.05]`
   （`STEP=2.5m`；+0.05 吸收 separation push），100% 命中；exhaustion entry 不适用。
6. fixture **M**（`v0=(4,0)`）：7m/target3，A/C entry=3、B=4；fixture **R**（`v0=(0,0)`）：A/B/C=4。
   由 `s7b0_fixture_entry_identity` 在候选前用冻结 integrator 方程复算并断言；不写泛化 `{2,3}`；
   两套不得混用。
7. 优先级：**距离谓词先，exhaustion 仅在距离谓词 false 时**；不得反过来。
8. lateral push：per-decision 0.10m、cumulative/end-of-drive 0.30m；**超阈值 ⇒ STOP/reopen**，
   不是 post-hoc mask（mask 必须在候选前由 §2.5 calibration pass 决定）。
9. shot 距离/角度：20-seed **report-only**（distance median/p90、angle median/p90 对 S7a 报告）；
   不纳入 20-seed 选择门；200-seed 的 11 项 paired 终验也不含它们。

### 2.4 阈值/豁免冻结（P3）

- **删除“参数 P3，探针可调”**：任何候选参数/门值在跑过任何 seed 后不得改；改了 = 新 candidate ID + 重跑。
- **known-red 7 项**（全部 paired-only；绝对带不得写成全绿）[P1: `notes/l1-bands.md:28-37`]：
  S3 禁区内 goal 0.0619、S4 禁区内 saved 0.5042、S5 禁区内 off 0.4338、S6 禁区弧 goal 0.0239、
  S7 禁区弧 saved 0.3192、S10 远射 saved 0.2050、S12 禁区内射门占比 0.7122。
- **非 known-red 3 项**（arc off/far goal/far off）绝对带 + paired。
- **L3 禁区内进球占比**：S7a/l1 基线 **0.8421，绿** [P1: `notes/l1-bands.md:94`、
  `tests/realism.rs:1528`]；**0.699 是 swept-light-off 损失读数，不是 S7a 基线**。L3 **不再标
  known-red**；恢复绝对带 `[0.80,0.91]` + paired `|Δ|<=0.02` **双门**。
- **shot 距离/角度**：20-seed 仅 report-only（不设 hard band、不纳入选择）；200-seed 11 项 paired
  终验不含它们。若未来要纳入选择，必须另写功效分析（本 v5 不纳入）。
- **删除 p95 tie-break**（定义歧义）；选择只用 §2.7 的冻结主指标。

### 2.5 swept-light：两阶段（calibration vs candidate run）

- 依据：`swept_light` 的损失读数是**禁区内进球占比 0.758→0.699** [P1: `lib.rs:13674-13676`]；
  S7a 当前 L3 基线是 **0.8421（绿）**，0.699 只是 swept-light-off 损失读数（§2.4）。
- **阶段 1 calibration（候选前、同 20-seed 子集、不选候选、deterministic）**：固定
  **legacy-equivalent drive 语义**：target=`planned_step_end_m`（`p.x+dir*min(rem,2.5)`）、
  `precision=true`、**无 mask**、走完整 mover planning+separation。测量
  `predicted_pos.y - nominal.y` per decision、`cumulative_lateral`、`end_of_drive_drift`。
  阈值 **0.10m/0.30m 只决定 mask ON/OFF**。
- **阶段 2 candidate run**：在阶段 1 决定的模式（ON 或 OFF）下跑候选。ON ⇒ **所有候选在 mask 模式
  重跑**（阶段 2 开始前完成）；OFF ⇒ 接受损失，**之后不得补 mask**。
- **候选 run 在已决定模式下若仍超阈值 ⇒ STOP/reopen**（不是 post-hoc mask）；gate 8 与本条统一，
  删除“超阈 ⇒ 按 §2.5 处理”的旧表述。
- **A 五窗与“mask 改 A 窗读数 stop-and-reopen”明确推迟到 S7b-engine re-anchor**；probe 只报告局部
  `proj=0/sep_inf=0/min>-1e-9`，不报告 A 五窗。

### 2.6 401–600 paired 选择门（S7b-0 harness；不在默认套件）

- **位置（本 v5 写死）**：实现为 `engine/tests/realism.rs` 的 **`#[ignore]`** 测试
  `s7b0_401_600_paired_selection_gate`；数据/baseline/note 放 `notes/probes/s7b0/`。它属于
  **S7b-0 probe commit**，不属于 mechanism/re-anchor。**默认 `cargo test` 不得跑 200 seed**
  （`#[ignore]`），也不得因零测试而绿退出。
- 命令：`cargo test --release --test realism s7b0_401_600_paired_selection_gate -- --ignored --exact
  --nocapture`。**零测试守卫**：外层 harness 解析 `running 1 test`/`1 passed`（或非零 test count）；
  0 tests/0 passed ⇒ harness failure（不得只靠测试体断言）。测试体另断言解析到 200 seed / 11 指标。
- **baseline 生成**：在 `S7A_FINAL_SHA=a7775211…` 上跑
  `cargo test --release --test realism l1_shot_result_distributions -- --ignored --nocapture`。
  **该命令是 known-red，预期非零退出**；**只解析 `L1_SEED_METRIC`/counts 输出，不把断言失败当 probe
  失败，不改其断言**。S7b 侧同一命令/解析器。
- **baseline 存 per-seed counts**（不是 9-dp ratio）：box/arc/far 的 shots 与 goal/saved/off、
  `regular`（n_box+n_arc+n_far）、`n_goal_in_rect`、`goals`，**含零分母 seed**；文件头写 base SHA、
  seed list、命令、生成时间。聚合用**分子/分母求和**（`sum(num)/sum(den)`），**不得**用 9-dp ratio
  求和/相等。
- 指标（11 项，由 counts 计算）：box/arc/far × goal/saved/off（9）+ `box_shot_share` +
  `inside_goal_share_rect`（L3，`n_goal_in_rect/goals`；若逐 seed 未打印，新增测试-only
  `L1_SEED_METRIC` counts print，不改行为）。
- 断言：每项 paired `|Δ|<=0.02`；**L3 双门**：绝对带 `[0.80,0.91]` **且** paired；S7a 基线 0.8421
  绿 [P1: `notes/l1-bands.md:94`、`tests/realism.rs:1528`]，0.699 是 swept-light-off 损失。
- known-red 7 项只 paired；非 known-red 3 项（arc off/far goal/far off）绝对带 + paired。不得把
  known-red 绝对带写成全绿。
- **无 waiver**：任一指标越带 ⇒ 候选淘汰；A/C 都淘汰 ⇒ STOP。变异：扰动一个 ShotSetup 射门桶概率/
  一次 outcome ⇒ 本测试必红。

### 2.7 选择规则（可执行，二选一已写死）

- 固定 **A→C**；先过 **hard mechanics gates**（§2.3）；两候选都过硬门时，按：
  1. **`entry_dist - target_dist`（arrival offset）的 p95**：population = **非 exhaustion entries**，
     每候选、20-seed、升序；raw `entry_dist` 只报告，不参与排序；
  2. A 优先（物理自然度）。
- **20-seed paired delta 仅报告，不驱动选择**；不采用“20-seed paired 驱动选择”（若未来采用，必须写
  acknowledged underpower 并删除本句，二选一；本 v5 选前者）。
- **本 v5 写死**：A/C 都跑 20-seed 过硬门 → `entry_dist` p95→A 优先选一个 → **只对选中候选**跑
  200-seed 11 项 paired 终验（§2.6）；失败 ⇒ STOP，**不得再试另一个**。不采用“两个都跑 200-seed
  后再选”。
- 无 fallback/事后换候选；B 不占名额。

### 2.8 证据可复现（探针入库）

- harness/seed list/raw JSON/CSV/note 入库 `notes/probes/s7b0/`；结果摘要 `/tmp/s7b0-probe.md`（[P2]）。
- 探针级零 RNG：每个 drive decision + integration 前后 `rng_state_of` 逐位相同；baseline 跑与候选跑分开，
  baseline 必须与 S7a 前缀逐位一致。
- 探针 run 上测局部 separation 不变式（proj=0/sep_inf=0/min>-1e-9）；A 五窗/长门留到 S7b-engine re-anchor。
- anti-vacuity（逐 seed）：≥1 drive 序列、≥5 drive decisions、≥10% drives `rem>20m`、≥1
  OpenPlay-started、≥1 pass_caught-not-in-range、≥1 immediate entry；另加 forced exhaustion fixture。
  不满足 ⇒ **在 401–600 内扩集**（预注册：401–440 或固定 40 seed）后重跑；不得缩小门，不得跨窗选种。
- 20-seed 的 shot 距离/角度只报告（§2.4）；200-seed 路径/baseline 命令见 §2.6。

### 2.9 探针报告（[P4]）

逐候选、逐 seed：`drive_segments`、`actual_dx` p10/median/p90、`ss`、entry 方式/dist、`drive_ticks_left`、
`R16(v0)`、exhaustion、`lateral_push`（per-decision/cumulative/end）、swept-light mask 状态、11 项 paired
delta、L3 inside share、局部 `proj=0/sep_inf=0/min>-1e-9`。**不报告 A 五窗**（推迟到 S7b-engine
re-anchor）。缺项 ⇒ 探针不完整，不得冻结机制。

## 3. 机制契约（选中候选 A 或 C）

### 3.1 状态、相位与代数

- `ShotSetup` 字段保持 [P1: `lib.rs:3626-3668`]；可加不序列化 `planned_step_end_m`/`planned_end_m`/
  `target_generation`。
- `DriveState` 映射不变（`in_window` false→Dribble，true→Hold）[P1: S7-prereg §2.1]。
- **相位 = 段首 post-decision `in_window`**；不用 `pending_beat_origin`。
- 代数：`setup_decisions` = decision 入口有 `shot_setup` 或本 decision 内创建的 decision 数；
  `exits` = decision 后 `shot_setup.is_none()` 的数量（shot/tackle/foul/expiry，含同 decision
  entry+commit），按 class 记录；`alive=setup_decisions-exits`；
  `drive+window == 3*alive - terminal_cut`；`terminal_cut` 用自定义 dur fixture 测，8 S3C 上为 0。
- **非 D entry** 必须为 0（不是“非 D 段”）；entry 路径计数 `entries_open_play`/`entries_pass_caught` >0。

### 3.2 Decision 相

- `tick_inner` 顺序不变：`invalidate_action_opportunity(PlayBroken)` → `advance_shot_setup`
  [P1: `lib.rs:8913-8918`]。
- 推进相：`dist` 用上一段积分后的 `st.pos_m[carrier]`；短路 `dist<=target+entry_tol || ticks==0`
  → `enter_shot_window`；否则 `drive_ticks_left-=1`，按选中候选写 target；**不写位置/beat/RNG**
  [P1: `lib.rs:10651-10683`]。
- 窗口相：`shot_window_plan` [P1: `lib.rs:10693-10762`] 逻辑/RNG 原样；删除两处
  `emit_shot_window_beat`（`lib.rs:10654/10760`）；hold `window_ticks+=1`；expiry 清 `shot_setup`、
  `expiries+=1`、置 tail；shot/tackle/foul 不变。
- 入口时序：`shot_pending_after_pass already_in_range` 同 decision 进窗口相并掷 hazard
  [P1: `lib.rs:8875-8889`]；OpenPlay `EnterShotWindow` 下一 D 才掷。
- 非终结 entry 清零 active 一次；commit 走目标状态 entry projection；hold/commit 分开测。
- `window_ticks` 每次 hold decision +1；`SHOT_WINDOW_TICKS=4` [P1: `lib.rs:922,747`]；tail 内无 decision/
  hazard/`window_ticks+=1`。

### 3.3 Carrier target、precision、entry

- carrier 只由 main 驱动、永不进 movers [P1: `lib.rs:9648,9858,8659-8684`]。
- target 按选中 A/C；`target_mode=Hold`（cap 5.0）；`precision[carrier]` A=true/C=false；
  `ENTRY_TOL` A=0.25/C=1.0；target x-only。
- 窗口相 target=当前 `st.pos_m[carrier]`；窗口 main speed=0.0，drive main speed=5.0
  [P1: `lib.rs:10616/10678`]。
- `planned_step_end_m` = `p + dir*min(rem,2.5)`（legacy 等价名义步长端点，clamp）：**ball pre-write
  与 ball-input 逐位对账用它**。`planned_end_m` = 模拟 decision 末位置（≤2.5m）：**只用于报告/gate**。
  C 的 8.0m 是 TARGET_MODE target，不是 per-decision step。
- 分离推动 >1e-3 [P1: `lib.rs:803`] 时 main 照常表达；记录 lateral push。

### 3.4 Ball 输入

- save/restore（同 `plan_open_play_targets` [P1: `lib.rs:5416-5429`]）：保存球位 → pre-write（drive：
  **`planned_step_end_m`**；window：carrier 当前点）→ `plan_mover_targets`（零 RNG [P1: `lib.rs:9648`]）
  → 逐位 restore。
- pre-write 与 legacy 一致：drive `set_ball_pos_norm(st,to)` [P1: `lib.rs:10672-10673`]；window
  carrier 当前点 [P1: `lib.rs:10611`]。
- 快照仍用 `ball_boundary`；段末球=post-separation carrier 位置；pre-write 不得泄漏进 `snapshot.ball`。
- `s7b_ball_input_matches_legacy_reference` 用**移动 drive D**；在**相同 pre-state + legacy-equal
  ball pre-write** 下，断言 `plan_mover_targets` 的 **target 数组逐位相等**（formation delta **不再
  只作报告**），且 `planned_step_end_m` 逐位相等。删 restore/改 step 端点变异必红。

### 3.5 段积分与 beat

- Scheduler ShotSetup：`dt=continuous_segment_dt` [P1: `lib.rs:5380`] +
  `integrate_continuous_segment(...,ShotSetup,false)` [P1: `lib.rs:8526`]；删除
  `lib.rs:4991` 的 `anchor_pending=false`。
- 子步按 §2.2 契约；段末投影 + `set_ball_pos_norm(st,st.pos[carrier])`。
- movers：排除 carrier/罚下/无 target；`|Δpos|>1e-3`；from=段首 `st.pos`，to=段末投影；
  action/speed 取 `target_action`/`target_mode.speed_cap()`。
- main：carrier，`|Δpos|>1e-3` 或 `anchor_pending`；x/y=段首点，x2/y2=段末投影；
  **窗口 main speed=0.0、drive main speed=5.0**；touch_freq=1.5；carrier 永不进 movers。
- 稀疏：窗口静止段可发空 beat（dt 必有）；不得每段发零位移 main。
- 唯一发射点 `emit_segment`；不得新增 `beat_event` 路径 [P1: S7-prereg §1.1]。
- 计数：`shot_setup_substeps>0`、`shot_setup_projection_checks>0`、mismatches=0、
  `shot_setup_carrier_in_movers==0`。

### 3.6 Anchor / planning 完整性

- 每个 alive ShotSetup decision 调 `plan_mover_targets`（含 hold/expiry）；`plan_mover_targets_calls_shot_setup_context
  == alive + expiry_tails`。
- `target_generation`：ShotSetup 段用本 decision generation；tail 段用 tail generation；下一 D
  OpenPlay **积分**用新 generation；下一 D `anchor_motion_for_open_play` 用 tail targets 做 entry
  separation 是锚点输入，不算 stale。
- `motion_valid`：ShotSetup 段 true；仅 tail 末 false；非 tail false 红。
- `anchor_pending` 只由实际 main/ball 消费；零位移窗口首段锚不得被清除。
- 转移表（简）：进入 ShotSetup（OpenPlay/PassCaught 首次）→ kind 变化置锚、main 必发、不 entry
  separation、不终结窗口时 active 零速一次；drive→window → mode 变化置锚、窗口首段 main、active 零速
  一次；ShotSetup→Highlight/Loose/Restart → 目标状态事件锚 + entry projection 清零；expiry→OpenPlay
  tail → expiry 置 `open_play_main_anchor_pending`、tail 起点 active 零速、tail 末 `motion_valid=false`、
  下一 D `anchor_motion_for_open_play`；tail 结束 → 清 flag、下一 D 重锚。**窗口 main speed=0**；entry
  零速仅非终结。

### 3.7 RNG（decision-only in-situ 参考）

- **参考边界**：复制 `advance_shot_setup`/`shot_window_plan`/`enter_shot_window` 的**纯决策数学**，
  以及其调用的纯决策 helper（如 `build_action_plan`/`evaluate_defensive_action` 的决策部分）；
  **停在任何 production emitter / `execute_action_resolution` / emit_* 之前**。不要求复制 emitter 闭包。
- 每个 S7b pre-state **就地**执行参考决策；记录 pre-decision positions/RNG state；按 decision 序列
  配对；**只在 class 未变时**比较。不得用跨状态不可判定的 golden pre-state。
- **比较字段**：RNG state + decision outputs（action plan 的 carrier action/exec/defensive/resolution、
  `shot_setup` 字段、window tally 字段）；源扫描或 wrapper 计数断言参考路径不调用 production
  mutable helper。
- **全事件 JSON 的适用范围**：完整非 beat JSON **只用于 prefix gate（`t_first_setup` 之前）**；
  之后用 in-situ **decision-output 配对**（每个 pre-state 的参考输出 == SUT 输出，具名断言），
  **不再声称全事件 JSON 相等**。
- **post-divergence 归因**：具名配对断言，不是人工“必须解释”；class 变了的 decision 按 class 序列
  配对，比较 RNG/draw 数，不比较位置相关事件字段。
- draw 数：`sample_shot_target`=2 [P1: `lib.rs:3683-3700`]；hold/expiry=1（facing；不 facing 0，走 Pass
  [P1: `lib.rs:2372`]）；pass_caught already_in_range=2+1；shot/tackle/foul 执行沿用既有。
- 提交/积分/发射 0 RNG；`s7b_commit_paths_are_zero_rng`；`inter_decision_rng_changes==0`
  [P1: `lib.rs:24058`]。
- 变异：真实 reorder/extra-draw；`sample_shot_target` 3 draws、hold 2 draws；plan/integrate/emit 插
  `rng.next_u64()`。

### 3.8 Expiry tail（OD-1=A）

- expiry 清 `shot_setup`；p124 intent `no_shot_setup`；置 `shot_expiry_tail=true` +
  `open_play_main_anchor_pending=true`；tail 归 OpenPlay，不新增 SegmentState。
- `[s,下一 D)`：carrier=当前（Hold）；球 save/pre-write/`plan_mover_targets`/restore；
  `integrate_open_play_segment` 跳过 `predictive_adjust_at_decision`；`entry_projection_due` 排除 OpenPlay
  [P1: `lib.rs:4875-4877/4954`]；段末 `motion_valid=false`；到下一 D 清 flag；下一 D
  `anchor_motion_for_open_play` 正常锚定。
- tail 3 段到下一 D；无 RNG/hazard/`window_ticks+=1`；首 main from==同 t 快照。
- S7a `s3c_shot_expiry_flushes_legacy_beat_not_overwritten` [P1: `lib.rs:24640`] 在机制 commit 退役。

### 3.9 P29

- 窗口仍是射门唯一生产者；`committed` 不可回溯；窗口内抢断/犯规取消射门不产 Shot
  [P1: `lib.rs:20522`]；方向门 gap>0.10/overall<0.995 不变 [P1: `lib.rs:20500-20520`]。
- 推进相不产 Shot；hazard 首掷时机按入口（同 §3.2）。

## 4. 门与测试

### 4.1 `all_production_beats_have_dt`

- 8 S3C seed、5400s [P1: S7-prereg §7.1]；`t>=dur`=0、`t+dt<=dur+1e-9`、`n_missing_dt==0`、
  `legacy_beats==0`、dt>0、非终场 `{0.1,0.2}`、终场短段。
- 两相：逐 seed drive/window >0（段首 post-decision `in_window`）；phase/DriveState 一致。
- 代数：`setup_decisions>0`、`alive=setup_decisions-exits`、`drive+window==3*alive-terminal_cut`、
  exits 按 class；terminal_cut 自定义 dur；8 S3C 上 0。
- 非 D entry=0；`entries_open_play>0`、`entries_pass_caught>0`。
- tail：聚合 `shot_expiry_tails>0`、`tail_beats>0`（S7a flush callsite 8 seed 合计 40
  [P1: S7a-note §2]，natural>0 必须成立；forced fixture 只补 lifecycle 形状，不替代 natural）；
  `tail_beats == 3*shot_expiry_tails - terminal_cut_tail`；tail 3 段结构。
- carrier-in-movers=0；substeps/projection；`plan_mover_targets_calls_shot_setup_context==alive+expiry_tails`；
  无 stale；`motion_valid` 仅 tail 末 false；main speed by phase（drive 5.0/window 0.0）。
- 删除全量 `new_beats-old_beats==2×`；只允许 **alive-only fixture**（无 exits/tails）上的
  `new_beats-old_beats==2*alive`。

### 4.2 `beat_dt_matches_next_segment` / `production_emit_segment_never_none...`

- 8 S3C seed；suppressed-boundary 探针核边界类型；`legacy_beats==0`；S7a 258,010/283 只作对照
  [P1: S7a-note §2]。
- allowlist 清空、`n_none==0`、`callsite_other==0`；删除旧数组 [P1: `lib.rs:25825-25884`]。

### 4.3 p16

- `legacy_d_beats_skipped==0`；删除 `dt.is_none()` skip。
- `s7b_shot_setup_d_beats_match_boundary_snapshot`：8 seed 或两 entry 路径+expiry；main/mover from
  逐位相等 [P1: `probe_run_full` `lib.rs:25728`]；**anti-vacuity：`shot_setup_drive_from_checks>0` 且
  `shot_setup_window_from_checks>0`**（分开计数）。
- expiry-D 位置检查空转：用 tail lifecycle + p124 intent/快照顺序补证。
- ball pre-write 变异用移动 drive D。

### 4.4 P29

1. `p29_window_not_shot_on_arrival`：7m/target3、`ShotSetup::new(3.0,false)`、`segment_mode=true`；
   decision-only 后 `!in_window`、无 Shot、`shot_window_entries==0`、位置/RNG 不变；积分 0.5s（3 段）；
   carrier 位移>0 沿 x、每段 dt、carrier 不在 movers、首段 main.from==决策后位置；**fixture M
   （`v0=(4,0)`）entry A/C=3、B=4；fixture R（`v0=(0,0)`）A/B/C=4**（§2.3 gate 6）；entry_dist 容差。
2. `p29_window_arrival_enters_window_without_shooting`：OpenPlay 到达；`in_window && window_ticks==0 &&
   !committed`、无 Shot；窗口首段 main（锚点）from==快照；下一 D 才掷；另加 pass_caught
   already_in_range 同 decision 对照。
3. `p29_window_tackle_cancels_without_shot`：**anti-vacuity 移到 40-seed constructed/fixture**（保留
   40 seed 几何；D 走完整窗口 decision；Shot=0/Tackle=1/`shot_setup=None`/tackles==1/转 Loose；随后
   Loose 连续积分）。
4. `p29_window_commit_rate_falls_with_pressure`：401–700（300 seed、5400s）**只保留 lifecycle/direction**
   （`shot_window_holds>0`、桶样本≥20（方向门 anti-vacuity）、gap>0.10、overall<0.995、
   `entries==ends+dangling`）；**tackle anti-vacuity 与 phase anti-vacuity 不在 300-seed**（tackle 在
   40-seed §4.4.3；phase 在 8-seed §4.1）。
5. entry zeroing：hold/commit 分开；只非终结 entry 清零一次。

### 4.5 S3C / A 五窗

- S3C 重 pin [P1: `motion.rs:788`、`lib.rs:22206/22224`]；记录命令
  `cargo test --release --lib s5a_stream_fingerprint_recorded -- --nocapture` [P1: `motion.rs:724`]。
- A 五窗硬门 proj=0/sep_inf=0/min>-1e-9/accepted<=cap（3/0/0/0/0）[P1: S7a-note §4/§5]；digest 重 pin；
  安全读数 before/after；accepted 超 cap ⇒ STOP + owner post-hoc 登记。负余量 bits 见
  S7a-note §5（`bcf…`/`bd03…`/`bcfa…`）[P1]。
- 命令见 §4.10。

### 4.6 L2 收紧

- `aggregate` 增加 `n_legacy_beats`；`dt=None` ⇒ 红；`l2_cross_event_invariants` 断言 `n_legacy_beats==0`；
  删除 `legacy_beat_gap_ok` 的 `{0.5,1.0}`。
- `l2_beat_gap_allowed_set_is_exact` 退役/改名 `l2_all_beats_have_dt`；保留 `open_play_dt_ok` 精确集。
- 保留 `beat_dt_violations==0`、`n_open_play_beats>0`、max gap、speed/GK/红牌/事件 t。

### 4.7 RNG 门

- **完整非 beat JSON 只用于 prefix gate（`t_first_setup` 之前，含 beat 与非 beat）**；之后**不再
  声称全事件 JSON 相等**，改用 **`s7b_decision_rng_matches_s7a_reference` 的 decision-output 具名
  配对断言**：每个 pre-state 的参考 decision outputs/RNG 与 SUT 逐项一致；class 变了按 class 序列
  配对；无法配对/解释的差异 ⇒ STOP；**drive 段首处分歧是预期，不按 window/tail 误杀**。
- `s7b_decision_rng_matches_s7a_reference`：decision-only in-situ 参考（§3.7：复制三个决策函数+纯
  decision helper，停在 emitter 之前）；比较 RNG state、action plan、shot_setup/tally；不共享 mutable
  helper（源扫描/wrapper 计数）；不比较位置相关事件字段（全 JSON 只在 prefix）。
- `s7b_commit_paths_are_zero_rng`；`inter_decision_rng_changes==0`。
- 差分 fixture：drive step/arrival、hold、expiry、shot commit、tackle、foul、pass_caught
  already_in_range、not-facing（若可构造）8 类；另加 forced 0-draw/2-draw/3-draw 断言。
- 变异：真实 reorder/extra-draw；plan/integrate/emit 插 draw。

### 4.8 Viewer 严格 dt + wiring + `?v=`（OD-5）

- `parseEvent(raw,{requireBeatDt=false}={})` 默认不严格；
  `parseEventStream(input,{requireBeatDt=true}={})` 默认严格并显式传递。
- strict 只对 beat：dt 有限、`>0`、`<=0.2+1e-9`；缺失/null/字符串/NaN/Infinity/0/负/超上界抛错。
- 生产调用点显式 true：`viewer/game.js:763`（createGame）、`viewer/visual-probe.js:42`、
  `viewer/e2e-v2.mjs:84`、`tools/spacing-sweep-core.mjs:88`、
  `tools/visual-review/render-ablation.mjs:561/721`、
  `tools/fixtures/generate-real-audit-fixture.mjs:81`。
- 浏览器链：`protocol.js`→`viewer/game.js:12`→`viewer/app.js:12`→`viewer/index.html:537`；三处
  `protocol.js?v=`（现 `20261211-1` [P1]）+ `game.js?v=`/`app.js?v=` 全 bump。Node/tools 脚本无
  `?v=`（明确为 `tools/` 系）。
- **tree-wide 精确 allowlist 源扫描**：扫全树，排除 `viewer/protocol.js`、`viewer/protocol.test.js`、
  `node_modules`；未在 allowlist 的新调用点/未显式传参 ⇒ 红。行为 wiring：createGame 缺 dt 抛错、
  legacy opt-out 通过、0.1/0.2/终场 0.05 通过；旧 protocol.test beat fixtures 补 dt 或显式 false + 注释。

### 4.9 401–600 选择门与最终 L1

- 选择门：§2.6 `s7b0_401_600_paired_selection_gate`（S7b-0 harness，`#[ignore]`，命令
  `-- --ignored --exact` + 零测试守卫）；11 项 paired `|Δ|<=0.02`；known-red 7 项只 paired；
  非 known-red 3 项绝对+paired；
  **L3 双门**：绝对 `[0.80,0.91]` + paired；S7a 基线 0.8421 绿 [P1: `l1-bands.md:94`、
  `realism.rs:1528`]，0.699 是 swept-light-off 损失；无 waiver；A/C 都失败 ⇒ STOP。
- 最终 S7b L1：仍 report-only（S7-prereg §8.2）；**不新开 L1 基线、不把 200 场变成新门**；
  known-red 绝对带红是预期并记录，不得写成全绿。

### 4.10 命令块

```bash
cd engine && cargo test
cd engine && cargo test --test realism l2_cross_event_invariants
cd engine && cargo test --lib all_production_beats_have_dt
cd engine && cargo test --lib beat_dt_matches_next_segment
cd engine && cargo test --lib open_play_mover_continuity
cd engine && cargo test --lib from_to_continuity_property
cd engine && cargo test --lib production_emit_segment_never_none_in_segment_mode
cd engine && cargo test --lib s3c_terminal_no_beats_after_dur_and_last_short_dt
cd engine && cargo test --lib p29_window_
cd engine && cargo test --test p16_spatial_features
cd engine && cargo test --test p124_intent_observations
cd engine && cargo test --test p15_behavior_observation
cd engine && cargo test --test realism l2_all_beats_have_dt
cd engine && cargo test --lib s7b_shot_expiry_tail_lifecycle
cd engine && cargo test --lib s7b_shot_setup_carrier_never_in_movers
cd engine && cargo test --lib s7b_ball_input_matches_legacy_reference
cd engine && cargo test --lib s7b_commit_paths_are_zero_rng
cd engine && cargo test --lib s7b_decision_rng_matches_s7a_reference
cd engine && cargo test --lib s7b_prefix_and_divergence_attribution
cd engine && cargo test --lib s7b_shot_setup_d_beats_match_boundary_snapshot
cd engine && cargo test --lib s7b_shot_setup_main_speed_by_phase
cd engine && cargo test --lib state_key_mode_change_forces_anchor
cd engine && cargo test --lib shot_setup_invariant_is_enforced_at_emit_scan
cd engine && cargo test --lib drive_state_exclusive_invariant
cd engine && cargo test --lib s3c_inter_decision_rng_zero_over_full_match
cd engine && cargo test --release --lib s3c_stream_fingerprint_guard
cd engine && cargo test --release --lib s5a_stream_fingerprint_recorded -- --nocapture
cd engine && cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_401_600
cd engine && cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_601_800
cd engine && cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_801_1000
cd engine && cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_1001_1200
cd engine && cargo test --release --lib s4_1_actual_10hz_projection_zero_over_official_1601_1800
cd engine && cargo test --release --test realism l1_shot_result_distributions -- --ignored --nocapture
cd engine && cargo test --release --test realism s7b0_401_600_paired_selection_gate -- --ignored --exact --nocapture
node --test viewer/protocol.test.js
node --test viewer/strict-dt-wiring.test.js
```

- 长门：release + 显式 profile waiver + 预算。A 窗实测上限 **3036.62s ≈ 50.6min** [P1: S7a-note §4]；
  工程预算 55min/窗 [P3]。L2 **4847.69s** [P1: S7a-note §4]。p29 300-seed 在默认 lib 套件内。
  中间机制 commit 的预期 pin 红见 §0.4；waiver 不称门绿。

### 4.11 新门 fixture/断言/变异矩阵（must-fix I）

| 门 | fixture | 断言 | 变异（必红） |
|---|---|---|---|
| plan 调用 | drive+hold+expiry 三 decision | `plan_mover_targets_calls_shot_setup_context==alive+tails` | 删 expiry plan |
| stale targets | tail 后下一 D | OpenPlay 积分用新 generation；anchor 可用 tail targets | 跳过下一 D plan |
| motion_valid | drive/hold/tail | ShotSetup 段 true；仅 tail 末 false | 非 tail 段置 false |
| substeps/projection | 一个 ShotSetup 段 | substeps>0、projection_checks>0、mismatches=0 | 跳过积分/投影 |
| p124 expiry intent | forced expiry | C 点 `no_shot_setup`；同 t beat dt；tail 拍无 `has_shot_setup` | tail 保留 shot_setup |
| entry zeroing | hold vs commit fixture | 非终结 entry 清零一次；commit 不清 | 对 commit 清零/对 hold 不清 |
| state_key_mode_change | drive→window | `anchor_pending` 置位；窗口首段 main（0 位移） | 删锚 |
| tail lifecycle | forced+natural | 3 段到下一 D、无 decision/hazard/RNG、flag 清 | 2 段/flag 不清/掷 hazard |
| main speed | drive/window | drive 5.0、window 0.0 | window 5.0 |
| carrier movers | ShotSetup 段 | carrier 不在 movers | 加 carrier |
| ball input | moving drive D | `planned_step_end_m` 与 `plan_mover_targets` target 数组均逐位等 legacy；球位 restore | 删 restore/改 step 端点/改 formation target |
| RNG | all decision classes | draw 数/结果符合 §3.7 | reorder/extra draw |
| p16 drive/window anti-vacuity | 8 seed 或两路径+expiry | `shot_setup_drive_from_checks>0` 且 `shot_setup_window_from_checks>0` | 删窗口 from-check |
| p16 from 用 to | ShotSetup D beat | main/mover from 逐位等快照 | `from` 改用 `to`/规划终点 |
| prefix/divergence 具名断言 | 首段 + post-divergence pre-state | prefix 全 JSON 全等；post-divergence decision-output 配对 | 删配对/改 golden |
| ss 样本下限 | 每候选 drive 段 | ss 段数 ≥10 | 删一段使 <10 |
| 401–600 选择门 | S7b-0 harness，200-seed + S7a baseline | 11 项 paired `|Δ|<=0.02`；L3 双门；known-red 只 paired | 扰动一个桶概率/outcome |

### 4.12 S7a 基线退役/处理（must-fix 7/10）

| S7a 基线/测试 | 处理 |
|---|---|
| `s7a_nonbeat_event_digest_matches_head`（`lib.rs:25748`） | 机制 commit 退役；改 `s7b_prefix_and_divergence_attribution`：prefix 到 `t_first_setup` 逐字节一致；之后分歧须由 ShotSetup 机制解释（不按 window/tail 误杀） |
| `s7a_legacy_d_beats_baseline_8seeds`（`:25778`） | 机制 commit 退役；改 `legacy_d_beats_skipped==0` + alive/exit 代数；198/175 引 S7a-note §2 |
| `production_emit_segment_never_none...`（`:25825`） | 删除旧数组；只留 `n_none==0`/`callsite_other==0` |
| p16 skip counts | `==0`；删 skip |
| continuity class0==40/0.195520（`:27105/:27113`） | 去固定等式；S7b 重录，unexplained=0；40/0.195520 只作 S7a 参考 |
| `rng_unchanged_by_extra_beats` S2C 前缀（`:27834`） | 按 §0.5 收窄/退役/换 fixture；逐 seed 记录 `t_first_setup` |
| `s3c_shot_expiry_flushes...`（`:24640`） | 机制 commit 退役；tail lifecycle 替代 |
| S3C/A pins | re-anchor commit **只改 pin/test-expectation 常量**（不改生产逻辑/行为）；不得吸收非 ShotSetup 漂移（§0.4） |
| `notes/c1a-slice-streams.json` | 保留 s7a；新增 s7b |
| p124/p15 pins | p124 canary/baseline 若编码 ShotSetup 时机则重生成/记录；p15 预期不 repin，源扫描红 ⇒ STOP |

- `new_beats-old_beats==2*` 仅 alive-only fixture；`extra_iters=6` [P1: `lib.rs:8602`]；`touch_freq=1.5`
  [P1: `lib.rs:10678`]；`SHOT_DRIVE_MAX_TICKS=16` [P1: `lib.rs:900`]。
- natural tail：S7a flush callsite 8 seed 合计 40 [P1: S7a-note §2]；natural>0 必须成立，forced fixture
  只补形状。

### 4.13 p124 / p15

- p124：`p124_expiry_decision_reports_no_shot_setup`：扫描 intent snapshots，找
  `has_shot_setup && in_window` → 下一拍 `!has_shot_setup` 且无 Shot/Tackle/Foul 的 expiry 候选；
  候选数>0；下一拍 `no_shot_setup`；同 t 位置快照存在；同 t beat dt；tail 拍无 `has_shot_setup`。
- p15：compaction 顺序/行为保持；p15 源扫描红 ⇒ STOP。

## 5. 行为重锚协议

- 允许变化：S3C 全流 sha/counts、A digest、ShotSetup 窗口内的非 beat 事件、intent 计数、adjacent 签名、
  射门分布、L2 分布 [P1: S7-prereg §8.2]。
- 必须不变：阈值/带/cap、seed/window、常量、同一 pre-state 下 decision RNG、非 ShotSetup 机制、S6、
  viewer 解释、终场/快照/p15。为绿改阈值/换 seed = STOP [P1: S7-prereg §7.3(8)]。
- 非 ShotSetup 漂移：prefix + divergence 解释门（§0.4/§4.7）；不得用 S3C/A 新 pin 掩盖。
- **机制 commit**：engine + golden 数据 + S7a 基线退役 + 新测试；预期 pin 红（§0.4）。
  **re-anchor commit**：只改 pin/test-expectation 常量与 notes；**不改生产逻辑/行为**（pins 在
  `engine/src/lib.rs` 常量区，故会改 engine source）。golden 数据不在 re-anchor。两 commit 是一个回滚单元。
- `notes/s7b-verification.md`：S7a golden、in-situ 参考结果、prefix/divergence 表、S3C old/new、A 五窗、
  L2、401–600 paired 表、adjacent、RNG/零 RNG、viewer wiring/`?v=`、默认套件失败清单 + waiver。
  owner 签收“不改阈值/band、不声称 S6”。
- viewer 独立回退；时间盒/waiver 同 §4.10。

## 6. 停止线

1. 生产 beat 缺 dt/`dt<=0`/非终场 `dt∉{0.1,0.2}`/`t>=dur`/`t+dt>dur+1e-9`。
2. `legacy_beats!=0`；逐 seed drive/window 任一为 0；alive/exit 代数不成立；非 D entry 出现。
3. 提交/积分/发射消费 RNG；`inter_decision_rng_changes!=0`；同一 pre-state RNG/结果变；prefix/divergence
   解释失败。
4. P29 红；lifecycle 破；方向门破；tackle anti-vacuity 缺失（40-seed）。
5. carrier 进 movers；ball pre-write 泄漏；targets 不逐位；stale；非 tail `motion_valid=false`。
6. p16 D beat 无快照/from 不等；`legacy_d_beats_skipped!=0`；tail lifecycle 红。
7. A 五窗红；accepted>cap 未签收；min<-1e-9。
8. L2 `n_legacy_beats!=0`/`beat_dt_violations!=0`/`n_open_play_beats==0`/其它违例。
9. 401–600 选择门 11 项任一 paired |Δ|>0.02；known-red 被写成全绿。
10. viewer 生产调用点未显式 strict；strict 接受非法 dt；`?v=` 缺；tree-wide allowlist 有未登记调用点。
11. 非 ShotSetup 分歧无法解释；S7b 无法回滚到 `S7A_FINAL_SHA=a7775211…`。
12. 默认套件除 golden 外红且未 waiver；中间机制 commit 预期红当通过。
13. S7b-0 无候选过门却继续；或跑过 seed 后改候选参数/门值（未新 ID+重跑）。

## 7. Coordinator 裁决（已关闭）

- OD-1=A（§3.8/§4.13）；OD-2=segment-start（§3.1/§4.1）；OD-3=in-situ per-decision 自包含参考 +
  prefix（§3.7/§4.7）；OD-4=A/C 可选、B 负对照、先 S7b-0（§2）；OD-5=wiring 修正 + tree-wide allowlist
  （§4.8）。
- 新裁决：B 负对照（§2.1）；401–600 paired 选择门为签收修订（§0.3/§2.6/§4.9）；per-decision 参考
  （§3.7）；P29 tackle anti-vacuity 移 40-seed（§4.4）；slice 分配/golden 在机制 commit（§0.2/§5）；
  S2C `rng_unchanged_by_extra_beats` 处理（§0.5）。

## 8. 残余风险

1. S7b-0 A/C 谁过门未知；都失败 ⇒ STOP 重设计。
2. 连续推进 vs 射门分布；20-seed 只按 entry_dist p95 选择，最终依赖 200-seed 11 项 paired 终验。
3. swept-light mask 若改变 A 五窗 ⇒ stop-and-reopen（推迟到 S7b-engine re-anchor）。
4. p124/p15 pin 结果未知（p124 若产物编码 ShotSetup 时机则重生成；p15 预期不 repin）。

## 9. 数字溯源

| 数 | 标签 | 出处 |
|---|---|---|
| `SIM_DT=0.1`/`DECISION_DT=0.5`/`BEAT_DT=0.2` | [P1] | `motion.rs:21-27`；S7-prereg §1.1 |
| `CARRIER_SPEED_MS=5.0`；`SHOT_WINDOW_TICKS=4`；`SHOT_DRIVE_MAX_TICKS=16` | [P1] | `lib.rs:800,922,900` |
| `MOVER_EPS_MOVE_M=1e-3`；`ARRIVE_RADIUS_M=1.0`；`PRECISION_ARRIVE_RADIUS_M=0.25` | [P1] | `lib.rs:803`；`motion.rs:47,49` |
| legacy drive 公式 `10665-10683`；window plan `10693-10762`；emit `10654/10760`；ball pre-write `10672-10673/10611` | [P1] | v5 行号修正（v1 误写 10688/10717/10702） |
| `planned_step_end_m = p + dir*min(rem,2.5)`；`planned_end_m` = 模拟 decision 末位置（≤2.5m） | [P3] | 本 v5 冻结实现拆分 |
| fixture M `v0=(4,0)`：entry A/C=3、B=4；fixture R `v0=(0,0)`：A/B/C=4 | [P3] | 本 v5 冻结 fixture；M/R 四处统一 |
| B 负对照 `ss≈0.74`；34m 是 target distance 不是 rem | [P3]/[P1] | ss 为 B 参数+precision 物理推导 [P3]；34m 为 `sample_shot_target` 上限 [P1: `lib.rs:3683-3700`] |
| `sample_shot_target` 2 draws | [P1] | `lib.rs:3683-3700` |
| 不 facing 0 draw / facing 1 draw | [P1] | `lib.rs:2372`；`lib.rs:2415-2427` |
| S3C 8 seed；events 33,358…/beats 32,318… | [P1] | `lib.rs:22206-22232` |
| legacy D 1,292；dt-D 84,790；198/175 per-seed | [P1] | S7-prereg §5.2；S7a-note §2 |
| 258,010/283 | [P1] | S7a-note §2 |
| A 窗耗时 3036.62/1917.40/1960.45/1953.49/3026.95s；L2 4847.69s | [P1] | S7a-note §4 |
| 修正指针 24058/2372/8875-8889 | [P1] | `s3c_inter_decision_rng_zero_over_full_match` / 不 facing 分支 / pass_caught 入口（v5 修正 v1 的 24056/2380/8875；pass_caught 取 8875-8889） |
| 快照 10,799 | [P1] | S7-prereg §5.1 |
| A 五窗 cap 3/0/0/0/0；min 读数 | [P1] | S7a-note §4/§5 |
| L1 200/401–600；known-red S3=0.0619/S4=0.5042/S5=0.4338/S6=0.0239/S7=0.3192/S10=0.2050/S12=0.7122 | [P1] | `notes/l1-bands.md:28-37` |
| L3 S7a 基线 0.8421（绿）；0.758→0.699 是 swept-light-off 损失读数 | [P1] | 基线：`notes/l1-bands.md:94`、`tests/realism.rs:1528`；损失：`lib.rs:13674-13676` |
| adjacent 34,561/40/0.195520 | [P1] | S7-prereg §4.1；S7a-note §2；仅参考 |
| viewer `?v=` `20261211-1`/`20261213-1` | [P1] | `viewer/*.js`、`index.html:537` |
| 101/33490、4、6、3.72m | [P2] | 调用方读数；S7-prereg §4.4；不进门 |
| 候选参数/门值（2.5/8.0/0.25/1.0/0.05/0.90/0.95/1.02/0.10/0.30/0.02；entry M A/C=3/B=4、R A/B/C=4；B ss≈0.74） | [P3] | 本 v5 冻结工程设定/物理推导；shot 距离/角度 20-seed report-only |
| `R16(v0)` / anti-vacuity 阈值（≥5/≥10%/rem>20m） | [P3] | 本 v5 冻结 |
| S7A_FINAL_SHA `a7775211d65ee4d904fc9ca3d043b4ac1006aa70` | [P1] | coordinator 2026-12-14；S7a 已合入 fast-forward；主树 clean |
| `planned_step_end_m`/`planned_end_m` 拆分；M/R preflight `s7b0_fixture_entry_identity` | [P3] | 本 v5 冻结；M A/C=3/B=4、R A/B/C=4 由 integrator 方程复算 |
| ss population（排前0.5s；cap-reaching 排 pre-cap；never-cap 用 0.5s 后；≥10 段） | [P3] | 本 v5 冻结；B never-cap `ss≈0.74` |
| `entry_dist - target_dist` p95；population=非 exhaustion、20-seed、per candidate | [P3] | 本 v5 冻结；raw entry_dist 只报告 |
| 200-seed baseline per-seed counts + `sum(num)/sum(den)`；`l1_shot_result_distributions` known-red 预期非零退出，只解析输出 | [P3]/[P1] | 本 v5 冻结；L1 known-red 见 `notes/l1-bands.md:28-37` |
| decision-only RNG 参考（三个决策函数+纯 helper，停 emitter 前；全 JSON 只 prefix） | [P3] | 本 v5 冻结 |
| S7b-0/S7b 新 sha/counts/min/paired/adjacent | [P4] | 实测后填 |

## 10. DoD

1. S7b-0：M/R preflight identity、A/C 硬门、B 负对照（真实失败 gate 3 `ss≈0.74`）、
   `entry_dist - target_dist` p95→A 优先选择、200-seed 11 项 paired 终验（per-seed counts 聚合、
   只对选中候选）、zero-test harness 守卫、swept-light 两阶段 calibration/mask、证据入库、
   anti-vacuity；无候选过门 ⇒ 不进入 engine。
2. S7b-engine 两 commit（机制+re-anchor）基于 `S7A_FINAL_SHA=a7775211…`；§4.10 全绿（默认套件除
   golden）；prefix/divergence 解释门证明非 ShotSetup 不漂移。
3. `all_production_beats_have_dt`：8 seed、两相、alive/exit、tail、非 D entry=0、carrier-in-movers=0、
   substep/projection、plan calls/stale/motion_valid、main speed by phase。
4. tail lifecycle、p124 expiry intent、state_key_mode_change、ball-input（moving drive D；target 数组
   逐位等 legacy）、zero-RNG、decision-only in-situ RNG（全 JSON 只在 prefix）、D-beat snapshot
   （8 seed 或两路径+expiry）。
5. P29 四测 + drive-to-arrival（fixture M A/C=3、B=4；fixture R A/B/C=4）+ 40-seed tackle
   anti-vacuity；300-seed lifecycle/direction；entry zeroing hold/commit 分开。
6. S3C/A 重锚单独 commit + `notes/s7b-verification.md` + owner 签收；A 五窗硬门；accepted 超 cap 签收。
7. L2 `n_legacy_beats==0`；401–600 选择门 11 项 paired `|Δ|<=0.02` 通过（per-seed counts +
   `sum(num)/sum(den)`；L3 双门；known-red 只 paired、无 waiver、不称绝对带全绿）；adjacent
   unexplained=0。
8. S7b-viewer 在 engine 后；strict/legacy + tree-wide allowlist + 行为 wiring + 完整 `?v=` 链；可独立回退。
9. 失败原子回滚 `S7A_FINAL_SHA=a7775211…`；PR 写 S7b-0 选择、S7a golden、C1a temporary、不声称 S6、
   不 sync/archive。
