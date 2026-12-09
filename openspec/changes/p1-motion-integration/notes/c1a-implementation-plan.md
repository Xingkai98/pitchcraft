# C1a 实施计划（只读规划，2026-12-05）

> 分支：`p1-c1a/2026-12-05`（基线 `8dc5057`，Phase 0 已合入的 v11 树）
> 依据：`openspec/changes/p1-motion-integration/{tasks.md,design.md,specs/**}`。
> 本文只做规划，不改代码/测试/tasks。所有结论标仓内出处；查不到出处的写「待定」。
>
> **阶段边界**：C1a 只做 **运动核心 + live scheduler + 参与者确定性前视终点**，
> **不建全状态 `CommittedPlan` 缓存**（design D1.3，`design.md:81-93`）。design D2.2 中
> 计划提交/缓存/交还的 SHALL 属于 C1b；C1a 的最小验收合同是 live path + 参与者在
> `REACH_TOL_M` 内落到连续积分终点（R8-M1，`notes/review-gpt61-2026-11-21.md:995-1001`）。
> C1b 条目 3.13/3.15/3.16/3.17 不在本文范围。

---

## 0. 范围、硬门与前置

### 0.1 C1a 条目 → 切片映射

| 任务 | 内容 | 本文切片 |
|---|---|---|
| 3.1 | `engine/src/motion.rs` + `MotionState` | S0 |
| 3.2 | 加速度/制动/转向/到达半径 + v1 常量 + `S0≥V_MAX` | S0 |
| 3.3 | 删除 dead-zone 整拍冻结、保留到达半径、内部米制 | S2a/S2c/S3b |
| 3.4 | D4.4 确定性单步算法（含运动预算） | S0/S2a/S2c/S3b |
| 3.5 | 三层分离 + 总向量预算 + `constraint_infeasible` | S2b（插桩）+ S5a（预测层+硬预算） |
| 3.6 | 权威 live scheduler（A/B/C/D、段边界、`beat.dt`） | S1/S3/S7 |
| 3.7 | carrier/无球/高亮参与者/门将/重开/分离统一；参与者进 movers | S3/S4 |
| 3.8 | 全部 `*_TICKS` 重新挂到 decision 拍 | S1 |
| 3.9 | p16/p124 快照语义（边界状态、对 `beat.from`） | S7 |
| 3.10 | 新状态首段强制 `main`/`ball`（零位移也发） | S7 |
| 3.11 | `reachable()` 真实 T + 精确到达 + finalize 连续积分 | S0/S4/S5b |
| 3.12 | save 几何否决（固定球路、三分母、≤2% 原 save） | S5b/S6 |
| 3.14 | 四态驱动状态机 | S7 |
| 3.18 | 扑救/到达语义；`t_end=save_t`；`P_end` 提交；`x2/y2` 仅 L2 | S6 |
| 3.21 | 分离预算 A（预测视野 ≥0.75s；20 seed 投影 0 次）；B 预注册应急 | S5a |
| 3.22 | `save_t` 精确锚点、`P_end`、保持期、状态提交、无第二终点 | S6 |

外部依赖（不在上述 C1a 条目内，但**不完成就无法过 S9a 视觉门/S8b 全量**）：
- Viewer 协议兼容（section 5 的最小集）：`viewer/config.js:47` 的 `tickSeconds=0.5`、
  `viewer/interpretation.js:304/350/426` 的固定 0.5s 铺拍、`viewer/game.js:416` 的
  `currentCarrier()` 只看当前 beat。引擎一旦 5Hz/稀疏化，viewer 会把每段拉成 0.5s，
  benchmark 的 `sampleEngineFrames` 也经 viewer 采样（`tools/benchmark-engine.mjs:65,78`）。
  见 §5.3 与 S8a。**owner 已决：viewer 最小兼容是 C1a 必需前置**（S8a），先于 S9a
  视觉门与 S8b benchmark/全量；不存在「只批引擎」分支。
- Phase 0 的 2.9 预注册非恶化边界、2.7 数据身份、2.13 性能硬门（`tasks.md:34-43,66-67`）。

### 0.2 硬门 vs 报告（先冻结）

**硬门（任一红即停止/不得合并）**
- `S0 ≥ V_MAX`；v1 常量钉死 `A0=6.4`、`S0=9.8`、`a_brake=6.4`、`V_EPS=1e-3`、
  `MAX_TURN_RATE=4.0`（tasks 3.2；design D4.2；A0 取文献区间 6.4–7.8 的下界并与数值例一致）。
- 每个 `SIM_DT` 子步 `|Δv_total| ≤ A_MAX·SIM_DT`（含分离与边界清零后重查）；
  不可行置 `constraint_infeasible`，不得静默推端点（tasks 3.4/3.5；design D4.4 第 5–8 步）。
- 子步零 RNG：一次 decision 的 RNG 消费与 v11 同点同量；积分/分离/前视不掷骰
  （tasks 3.4；design D2.2/D4.4）。
- `reachable()` 用真实 `T`（整步 + 余数步，不 `ceil`）；参与者用 `PRECISION_ARRIVE_RADIUS_M`
  （tasks 3.11；design D5.4）。
- finalize 边界 = 第一个 ≥ `t_end` 的 0.1s 网格；事件 `t`=该边界，内部锚点仍为真实 `t_end`
  （design D2.3/D5.4；tasks 3.11）。**H3 已定**：`st.pos` 只按整 `SIM_DT` 步推进；
  部分步只用于 `reachable()` 与事件锚点 `anchor=pos(t_end)` 对账，**绝不写 `st.pos`**。
  settle：`|anchor−mover_endpoint|≤REACH_TOL_M` 且 ≤0.05m；impact：
  `v_end ≤ REACH_TOL_M/dt_rem`（`dt_rem=P_end−t_end>0`；`dt_rem=0` 无额外限制），
  从而 `|anchor−mover_endpoint|≤REACH_TOL_M`。`REACH_TOL_M` 保持 0.25；
  `mode_cap` 仍是上界，但锚点对账可更紧；达不到就修复/`highlight_infeasible`，不放宽 0.25。
- **H2 已定**：高亮期每个 decision 的零 RNG 目标/模式刷新必须在前视中复现
  （design D2.2）；刷新函数的**纯输入闭包**必须声明并复制：`possession/carrier/transition/
  loose/restart_prep/dead_ball`、`tackle_cooldown/contact_age/foul/shot/pressure` 冷却、
  `targets/mode/sent_off/motion/ball path/ticks_since_meaningful_action`。闭包内不得读
  `action_opportunity`/RNG/事件；长高亮 `t_end>0.5s` 的前视与实跑终点差 ≤`REACH_TOL_M`。
- **H4/High B 已定**：S2b 只插桩计数（不改行为、不阻断）；**S5a 在 10Hz 之前**启用
  预测层+硬预算 `A_MAX·dt`，sweep/rescue 计数且超限置 `constraint_infeasible`；
  S3b 在实际 10Hz 上逐子步验证硬预算，不留无预算路径。
- `from(N+1)==to(N)` 连续性与事件锚点=连续积分终点（容差 `REACH_TOL_M`）；
  除合法断点外不得位置跳变（design D2.3 表 + D5.4）。
- 稀疏 `main`/`ball` 的新状态首段强制锚点；高亮期禁 `main`/`ball`；高亮结束首段再强制
  （design D5.1；tasks 3.10/3.14）。
- 段合同：每段一条 beat、`beat.dt∈{0.1,0.2}`（终场末段 `0<dt≤dur−s_last≤0.2`）、
  同刻事件先于 beat（design D2.3；spec delta `specs/event-stream-protocol/spec.md:7-36`）。
- save：`t_end=save_t`、`P_end=ceil(save_t/SIM_DT)·SIM_DT` 提交、`save_t→P_end` 不发事件/不做
  decision、`x2/y2` 仅门线投影、无第二终点、不得把 off-target 改 goal、否决率 ≤2% 原 save
  （tasks 3.12/3.18/3.22；design D5.3/D9.1）。
- 可达性修复率、`highlight_infeasible` 拒绝率各 ≤5%（design D1.2/D9.1；tasks 3.12）。
- 分离 A：预测视野 ≥0.75s（或到最近接近时间），**20 seed 内投影层触发 0 次**；触发即停
  （tasks 3.21；D13 #10）。
- L1：**gate seed 401–600、留出 201–320（owner 已决）**；新增破真实拟合带 = 失败；
  已有真实机制红过预注册非恶化门；不得放宽带（design D7.2/D9.1；
  `notes/l1-bands.md` §7 的 3 条既有红：S3/H2/L3-2）。
- p16/p124 快照契约（条数、同拍对齐、对 `beat.from`）迁移后必须绿
  （design D2.4；`engine/tests/p16_spatial_features.rs:361,445`；
  `engine/tests/p124_intent_observations.rs:471`）。
- `MODEL_VERSION 11→12`、`golden-v12`、`ACCEPT_GOLDEN=1` 干净树重基线
  （tasks 4.5；design D7.3；`engine/tests/realism.rs:1580`）。
- benchmark 哨兵绿：行为已变必须重生成基线，`engineFingerprint` 覆盖 `lib.rs`+`motion.rs`+wasm
  （tasks 6.5；`tools/benchmark-baseline.test.mjs:193-246`）。
- 性能硬门：L1 ≤2× v11（本机 v11 670.93s ⇒ ≤1341.9s）、wasm 90min `simulate` ≤10s
  （v11 0.909s；`notes/phase0-perf-smoke.md:52-64,79,96`；D13 #12）。

**报告/预算项（超限只允许保真度不变优化，不得改判据）**
- 裁剪率、加速度尾部（beat 口径软目标 ≤`A_MAX+10%`）、修复/拒绝逐 seed 分布、
  save 三分母逐 seed、路径效率/回环、低速转向、残余漂移、`ballStatic`
  （design D4.2/D9.1）。
- JSON 体积：正常 ≤3.0×、事件密集上界 ≤5.0×；viewer 加载/seek/帧耗时
  （design D7.5；tasks 6.6/6.8）。超限先压缩静止段/重复字段，**不得省略移动段 main/ball**。
- 条件 `turn120`/`staticFrac` 是 C1 最终验收门（design D9.1），C1a 只报告并供视觉门参考。

### 0.3 进入 S8b 前的 Phase 0 前置

- `notes/ratchet-before.json` 已在本工作树落盘（未跟踪，1698 B）；S8b 的 ratchet diff 以它为准。
- **owner 已决 L1 gate 401–600、留出 201–320**；2.9 的逐指标非恶化边界仍需落盘——
  没有它只能报新增破带/非恶化读数，不能声称完整非恶化门通过。
- **owner 已决 SkillCorner 完整下载 + 全量重生成**（§5.5），不走 engine-only；S8b 按此执行。
- 2.13 的「活体 5×+规划」性能读数本来就等 C1a；C1a 自己承担该硬门。

---

## 1. 现状地图（file:line）

### 1.1 `match_events()` 的一拍 = 决策 + beat

- 主循环：`engine/src/lib.rs:3339-3370`。`t` 从 `TICK_SECONDS=0.5` 起（`:3339`），
  每次 `tick(&mut st, &mut rng, ..., t, obs)`（`:3341`）后 `t += TICK_SECONDS`（`:3369`）。
  因此 **一次 tick 同时是一次决策和一条 beat**；没有独立 beat 网格。
- `tick()`：`engine/src/lib.rs:3487-3578`。顶部先无条件衰减各 tick 计时器（`:3498-3512`）；
  随后按优先级分支：死球 `:3514-3519`、重开准备 `:3520-3526`、射门推进/起脚窗口
  `:3527-3533`、高亮 `:3543-3558`、松散球 `:3559-3565`、开放比赛 `:3566-3577`。
- beat 构造：`beat_event()` `:3427-3433`，目前**没有 `dt` 字段**。
- beat 发射点共 27 处（含定义）：`rg "beat_event\\(" engine/src/lib.rs`；其中生产分支从
  `:3555` 到 `:6391`，包含 `emit_*`、`finalize_highlight`、`advance_loose`、
  `advance_restart_prep`、`advance_dead_ball` 内部直接 `events.push(beat_event(...))`。
  这是「一拍一条 beat」的实现方式，也是 C1a 要收口为**单一 scheduler 发射点**的原因。
- 终场：主循环结束后先跑排空循环 `while st.highlight.is_some()`（`:3395-3398`），
  再去重 `t=dur` 的重复 beat（`:3399-3415`），最后 whistle（`:3417-3422`）。
  design G1-Q1 要求 C1b 改成计划内终态 finalize；C1a 至少要保证 `t≥dur` 不产 beat、
  末段短 dt，且不能保留两套调度语义（design D2.2 末段/D2.3 终场）。

### 1.2 运动与分离函数

| 组件 | 位置 | 现状关键点 |
|---|---|---|
| `carrier_move` | `engine/src/lib.rs:3655-3693` | 每次 decision 抽 RNG（`:3669,3673-3674,3680,3686`）；原地抖动幅度 `wob=TICK_SECONDS`（`:3671`）；普通推进固定 `0.03` 归一化/拍；`max_step=norm_step(CARRIER_SPEED_MS*TICK_SECONDS)`（`:3689`）。 |
| `compute_mover_candidates` | `:4159-4313` | 先算目标（门将 `:4277-4286`、close_down/chase/corner/formation `:4227-4246`），目标层 repulsion `:4255-4270`，再按 `d<dead_zone` 直接跳过（`:4304`），步长 `d.min(norm_step(speed*TICK_SECONDS))`（`:4305`）。**dead-zone 整拍冻结就在这里**。 |
| `tick_filling_flight` | `:3645-3653` | 填拍时长 `0.95×TICK_SECONDS`（`:3646`，2Hz 下 0.475s）。C1a 改为 `0.95×BEAT_DT=0.19s`（tasks 4.7；design D5.3）。 |
| `separate_pair_m` | `:6571-6601` | 纯米制两点分离，clamp01。 |
| `separate_same_team_m` | `:6617-6710` | 端点扫掠 + 拍内 sweep 侧推 + 每拍预算 `SAME_TEAM_MIN_DIST_M*3`（`:6628`）+ rescue；零 RNG。C1a 要加总向量预算/投影层约束。 |
| `sweep_pair_lateral` | `:6716-6782` | 拍内轨迹侧推，cap `SAME_TEAM_SWEPT_PUSH_CAP_M`。 |
| `separate_target_point(s)` | `:6794-6854` | 事件指定终点先与同队当前位置分离；C1a 应被「前视积分 + 分离」取代，不能先写锚点。 |
| `commit_beat_positions(_ex)` | `:6873-6955` | 统一写入 `st.pos`/mover 终点；`frozen` 跳过写回；补被推动者 mover。 |
| `beat_movers(_main)` | `:6963-6976` / `:7066-7075` | 无球/主 beat 的候选→分离→写回；后者 carrier 经 `extras` 参与分离。 |
| `highlight_frozen_segs` | `:7028-7060` | 高亮参与者的「拍内滑行显示线」；C1a 3.7/D5.4 要求退役。 |
| `sync_main_after_commit` | `:7081-7087` | 五处一致（main x2/y2、ball_pos、last_emitted、carrier_from）。 |

### 1.3 `MatchState`、`last_emitted`、`carrier_from`

- `MatchState`：`engine/src/lib.rs:2665-2725`。
  - `pos: [(f64,f64);22]`（`:2667`，归一化）、`ball_pos`（`:2668`）、`carrier`（`:2670`）、
    `carrier_from`（`:2671`）、`last_emitted`（`:2672`）。
  - 四态目前用 Option 字段表示：`highlight`/`loose`/`dead_ball`/`restart_prep`
    （`:2673-2676`），没有显式互斥枚举。
  - 决策状态：cooldowns `:2684-2686`、transition `:2691`、shot_setup `:2693`、
    action_opportunity `:2713`、liveness `:2721`。
- `last_emitted`：**生产段只有写、没有读**。`rg "last_emitted" engine/src/lib.rs` 的 22 处
  全是写入/注释；`engine/tests/` 无引用。viewer 也不读引擎内部状态，它从 beat 重建。
  ⇒ C1a 可以把它保留为兼容字段，但**新的发射缓存/状态键不要依赖它**；应新增
  `last_emit: Option<EmitState>`（含状态键），见 §3.6。
- `carrier_from`：tackle 事件字段来源（`:5145`），finalize 在接球/扑救/抢断等分支写回
  （`:5202,5316,5537,5910,5985,6154,6423`）。C1a 应由 motion 的 carrier 位置在动作起点派生。
- `Highlight`：`:3128-3147`；`participants: Vec<(id, end_pos)>`（`:3134`）保存的是**发射时
  算出的终态**，`finalize_highlight` 直接写回（`:5186-5189`）。C1a 要改为连续积分结果。

### 1.4 `*_TICKS` 常量清单与当前拍域

当前所有计时器都在 `tick()`（2Hz）里按「拍」递减/计数，所以拍域 == `DECISION_DT=0.5s`。
tasks 3.8 说 #170 列了 17 个；v11 实际有 **19 个**（后续新增 liveness 三档），C1a 必须逐项核，
不能按旧清单只改 17 个：

| 常量 | 行 | 现值 | 当前语义/域 | C1a 处置 |
|---|---:|---|---|---|
| `TICK_SECONDS` | 639 | 0.5 | 决策/物理/beat 三合一 | 拆 `SIM_DT/DECISION_DT/BEAT_DT`，删除旧名 |
| `TPF` | 641 | 2 | 每秒拍数 | `1/DECISION_DT`（秒语义常量仍用） |
| `TACKLE_COOLDOWN_TICKS` | 400 | 4×TPF=2s | decision 拍 | 保持 decision 域 |
| `CONTACT_PAIR_COOLDOWN_TICKS` | 404 | 6×TPF=3s | decision 拍 | 保持 |
| `PRESSURE_STATE_HOLD_TICKS` | 542 | 8×TPF=4s | decision 拍 | 保持 |
| `LOOSE_MAX_TICKS` | 647 | 2×TPF=1s | loose 每拍推进 | 保持 decision 域；球滚动另用 SIM_DT |
| `HOLD_MIN_TICKS` | 730 | 8×TPF=4s | decision 拍 | 保持 |
| `HOLD_MAX_TICKS` | 731 | 15×TPF=7.5s | decision 拍 | 保持 |
| `SHOT_DRIVE_MAX_TICKS` | 736 | 8×TPF=4s | decision 拍 | 保持 |
| `SHOT_WINDOW_TICKS` | 758 | 2×TPF=1s | decision 拍 | 保持 |
| `SHOT_COOLDOWN_TICKS` | 765 | 8×TPF=4s | decision 拍 | 保持 |
| `CORNER_SETUP_MIN_TICKS` | 892 | 8×TPF=4s | decision 拍 | 保持（走位用 SIM_DT 积分） |
| `TRANSITION_TICKS` | 902 | 4×TPF=2s | decision 拍 | 保持 |
| `LIVENESS_STAGE_1_TICKS` | 1043 | 2×TPF=2s | decision 拍计数 | 保持；`ticks_since_meaningful_action` 只在 decision 边界 +1 |
| `LIVENESS_STAGE_2_TICKS` | 1044 | 4×TPF=4s | 同上 | 保持 |
| `LIVENESS_STAGE_3_TICKS` | 1045 | 7×TPF=7s | 同上 | 保持 |
| `BASE_ACTION_DEADLINE_TICKS` | 1334 | 2×TPF=1s | decision 拍 | 保持 |
| `MIN_ACTION_DEADLINE_TICKS` | 1344 | 2×TPF=1s | decision 拍 | 保持 |
| `MAX_ACTION_DEADLINE_TICKS` | 1345 | 12×TPF=6s | decision 拍 | 保持 |
| `GK_DEADLINE_BONUS_TICKS` | 1347 | 3×TPF=1.5s | decision 拍 | 保持 |
| `FOUL_MIN_GAP_TICKS` | 2729 | 11×TPF=5.5s | decision 拍 | 保持 |

> 关键判断：这些常量**不应该**改成 SIM_DT 计数。C1a 的 10Hz 是 `tick()` 内部子步；
> 计时器只在 decision 边界推进（design D1.1/D2.4）。真正换域的是
> `tick_filling_flight`（`BEAT_DT`）、tackle 高亮时长（`DECISION_DT`）、
> 事件 `t_end`/finalize 网格（真实秒 + 0.1 网格），以及所有 `TICK_SECONDS` 的物理步长用法。
> 迁移时必须同时改测试里的 `ticks_per_sec`/`TICK_SECONDS` 引用：
> `engine/tests/realism.rs:1384,1402`、`p16_spatial_features.rs:371,406`、
> `p124_intent_observations.rs:2271`、`p17b_diagnosis_report.rs:1535,1543`、
> `p16/report.rs:172`、`viewer/interpretation.test.js:163-168`。

### 1.5 高亮 / 松散球 / 重开 / 死球分支

- 高亮：`tick()` `:3543-3558`。`t>=t_end` 时 `finalize_highlight`（`:3549`），否则
  `beat_movers(excluded=participants)`（`:3553-3555`）且**不发 main/ball**；球位置取
  `highlight_ball_end()`（`:3581-3601`）的结局终点（静态）。
- 事件发射：
  - pass：`emit_pass_highlight_inner` `:4370-4530`；拦截 `:4536-4578`；传失 `:4585-4635`；
    成功 `:4639-4693`（接球点 `separate_target_point` 在 `:4645`，`x2/y2` 即该点）。
  - shot：`emit_shot_highlight` `:4709-4822`；`x2=0.98/0.02` 门线（`:4756`）、门将终点先分离
    （`:4750`）、`t_end=t+flight`（`:4758`）；saved 分支在 `:4784-4810`。
  - tackle：`emit_tackle_highlight_impl` `:5046-5168`；`t_end=t+TICK_SECONDS`（`:5083`）；
    `participants=[(victim,carrier_end),(def,subject_end)]`（`:5092`）。
- `finalize_highlight` `:5171-5550`：先把 participants 写回 `st.pos`/`last_emitted`
  （`:5186-5189`），再按 outcome 分支。PassCaught `:5191-5235`；ShotSavedCaught
  `:5312-5340`；ShotOffTarget→门球 `:5362-5368`；出界/角球/门球/抢断等 `:5369-5549`。
  多个分支内部直接 `events.push(beat_event(...))`（如 `:5310`）。
- 松散球：`advance_loose` `:5853-5973`；追逐者每拍 `RUN_SPEED_MS*TICK_SECONDS`（`:5936`）；
  球滚动 `l.speed*TICK_SECONDS`（`:5949`）、阻尼 `0.5^TICK_SECONDS`（`:5952`）；
  拾取半径 `PICKUP_RADIUS_METERS=0.5m`（`:5867`）。
- 重开准备：`start_corner/start_throw_in` `:5600-5630`；`advance_restart_prep`
  `:5640-5701`；走位 8m/s×TICK（`:5655`），角球等待 `CORNER_SETUP_MIN_TICKS`（`:5671`），
  到位后发交付高亮；期间球用静止 `BallState{speed:0.1,loose:true}`（`:5666,5677`）。
  犯规路径 `emit_foul_and_free_kick` `:7834-7919`，**犯规拍不产 beat**（`:7917`），
  下一拍进入 restart_prep。
- 死球：`advance_dead_ball` `:6307-6426`；庆祝 2×TPF 拍（`:5283-5291`），开球者走位
  `8m/s×TICK`（`:6380`），kickoff 飞行用 `tick_filling_flight`（`:6415`），飞行期
  beat 只有 movers（`:6321-6324`）。

### 1.6 observation 快照点

- 当前快照在主 tick 循环内、`tick()` 返回之后：`engine/src/lib.rs:3352-3368`。
  即采的是**该拍 `tick()` 全部状态变更之后**的位置（含 finalize/链式新高亮），
  不是「下一段的 from」。
- `observe_state`：`engine/src/observation.rs:2556-2572`；`StateSnapshot.frozen`
  当前是「本拍结束时仍活跃的高亮参与者 id」：`:1185-1205`。
- p16 契约：
  - 条数 = `ceil(DUR/TICK_SECONDS)-1`：`engine/tests/p16_spatial_features.rs:371`；
  - 首拍 t=`TICK_SECONDS`：`:406`；
  - 快照位置与**同 t beat 的 to**逐位相等：`:445-488`（`main.x2/movers.to`）；
  - `frozen` 非空且少数拍：`:495-529`。
- p124：`intent_snapshots` 与 `state_snapshots` 同拍：`engine/tests/p124_intent_observations.rs:471-495`；
  `tick_ms` 仍按 `TICK_SECONDS`：`:2268-2271`。
- design D2.4（`design.md:359-377`）把快照点改为「`s∈D`、事件与 decision 之后、下一段积分之前」，
  记录边界状态（=上段 to = 下段 from），因此 p16 的 `to` 断言必须迁移到 `beat.from`/上段 `to`。

### 1.7 realism / golden / 协议 / viewer

- L2 beat 门：`engine/tests/realism.rs:41` 的 `BEAT_INTERVAL_S=0.5`；`beat_gap_ok` `:52-56`；
  `aggregate` 的 beat 分支 `:474-502`；违例断言 `:1435`；max gap ≤1.0 `:1442`；
  允许集合精确性测试 `l2_beat_gap_allowed_set_is_exact` `:1406`。
  这是 tasks 2.6 的「单一锚」，C1a 要按路径/边界类型改成 `{0.1,0.2}` + 死球 ≤2.0 +
  终场 0<dt≤0.2（design D7.2）。
- golden：`golden_dir()` `:1580-1595`（当前到 11）；canary `gm_canary_seeds` `:1738`；
  `ACCEPT_GOLDEN=1` 生成在 `:1739-1745`；当前 `MODEL_VERSION=11`
  （`engine/src/lib.rs:253`）。
- 协议：`Event` 无 `dt`/`save_*`（`engine/src/lib.rs:96-136`）；`to_json` beat 特判
  `:161-177`；`MODEL_VERSION` `:223-253`。delta 已要求 `dt`、稀疏 main/ball、
  `save_x/save_y/save_t`、`P_end`（`specs/event-stream-protocol/spec.md:7,76,114,142,154`）。
- viewer：`tickSeconds=0.5` `viewer/config.js:45-47`；`interpretBeat` 铺满
  `t+tickSeconds` `viewer/interpretation.js:304`；tackle 终点 `:350`；`buildTimeline`
  `:426-493`；`currentCarrier()` 只看当前 beat `viewer/game.js:416`；
  `derive-audit-features` 用 `tickSeconds` 铺段 `viewer/derive-audit-features.js:122-130`；
  viewer 与引擎常量同步测试 `viewer/interpretation.test.js:163-168`。
- benchmark：行为变而基线未重生成 → 硬失败 `tools/benchmark-baseline.test.mjs:193-246`；
  `engineFingerprints` 目前只哈希 `lib.rs` `tools/benchmark-baseline.mjs:89-98`；
  `generateBaseline` 需要真实帧文件和 wasm `:295-312`；当前基线主数据集是 SkillCorner
  （`viewer/data/benchmark-baseline.json` 的 `primaryDataset`）。
- 研究产物指纹清单（新增 `motion.rs` 必须同步）：
  `engine/tests/p17a/report.rs:38-42`、`p18_behavior_gates.rs:50-54`、
  `p16/report.rs:23-25`、`p124/report.rs:27-30`、`p17b/report.rs:40-42`；
  覆盖性守卫 `p17a_behavior_chain_baseline.rs:1978-2011` 会枚举 `engine/src/*.rs`。
- 源码扫描守卫（重构时必改）：
  `p31_slot_layer_is_gone` 要求生产段有 `fn tick(` `engine/src/lib.rs:12443`；
  `p31_liveness_section_never_emits_events` 逐函数体扫描 `carrier_move` 等 `:12855-12868`；
  `p15_compaction_boundary_is_actually_registered` 要求 `match_events` 内含
  `while st.highlight.is_some()`/`note_event_stream_compaction` `:8281-8329`。

---

## 2. 切片顺序

> 每个切片 = 一个可独立审阅的 PR/commit；「可编译 + 可跑定向测试」是下限，不要求全绿。
> 回滚点统一为**上一绿 commit**；C1a 不引入运行时双调度/双流开关（design D2.2 末段），
> 高风险切片靠提交拆分而不是 feature flag。所有切片都禁止顺手改概率常量。

| # | 切片 | 解决的问题 | 行为变化 | 主要风险 |
|---|---|---|---|---|
| S0 | `motion.rs` 纯模块 | 3.1/3.2/3.11 纯函数 | 无 | 数值例/预算公式写错 |
| S1 | 常量拆分 + 纯段调度器 | 3.8/D2.1/D2.3 纯计算 | 无 | 机械改名漏测试 |
| S2a | 纯抽取：target planner + 旧适配器 | 3.3/3.4 目标保持与零 RNG | 无（仍归一化 `dist_norm`） | 抽取不逐位等价 |
| S3a | 主循环收口 + **beat 发射点收口** | 3.6 单一发射点 | 仅同 t 顺序（tackle） | 事件顺序对账 |
| S2b | 分离插桩（只计数，不阻断） | 3.5 的超预算量观测 | 无 | 计数接错 |
| S2c | 米制决策迁移（独立窗口） | 3.1/3.3/3.4 的物理口径 | **有**（距离/排序变化） | 几何/事件漂移 |
| S5a | 预测分离 + 硬预算（10Hz 前置） | 3.5/3.21 | **有**（分离几何） | 投影 0/20 |
| S3b | 开放比赛 5Hz beat + 10Hz 积分 | 3.3/3.4/3.6/3.7 | **有** | 全流重基线 |
| S3c | 高亮/松球/重开/死球连续积分 | 3.6/3.7 | **有** | 状态机时序 |
| S4 | 高亮参与者前视终点 + 进 movers | 3.7/3.11 | **有** | 事件几何/速度带 |
| S5b | 可达性/修复 + impact 末速上限 | 3.11/3.12/3.18 | **有** | 修复率/0.25m |
| S6 | save_t/P_end + 几何否决 | 3.12/3.18/3.22 | **有** | ≤2%/三分母 |
| S7 | 四态/稀疏/首锚点/快照/协议 | 3.9/3.10/3.14/D2.3 | **有** | viewer/seek |
| S8a | viewer 最小兼容（dt/稀疏/seek） | benchmark 采样前置 | 有 | 不在 C1a 3.x |
| S9a | 5min 视觉门（用户先看） | 3.19 | 无新机制 | D13 #4；No-Go 停 |
| S8b | golden v12/L1/ratchet/benchmark/性能 | 4.5/6.1-6.6 | 无新机制 | 数据/成本/边界 |
| S9b | Go/No-Go + 全量 viewer section 5 | 3.20/5.x | 有 | 用户判 |

### S0 — `engine/src/motion.rs` 纯模块

**改动**
- 新建 `engine/src/motion.rs`；`engine/src/lib.rs` 只加 `mod motion;`（是否 `pub` 取决于测试，
  优先 `#[cfg(test)]` 内部测试，避免扩大公共 API）。
- `MotionState { pos_m:(f64,f64), vel_mps:(f64,f64), heading:f64, mode:MotionMode }`
  （tasks 3.1；design D4.3/D4.4 的状态表示）。
- 常量（v1 **钉死**）：`SIM_DT=0.1`、`A0=6.4`（D4.2 文献区间 6.4–7.8 的工程下界，
  与数值例和 `a_brake` 同值；不是“范围待定”）、`S0=9.8`、`a_brake=6.4`、`V_EPS=1e-3`、
  `MAX_TURN_RATE=4.0`、`a_lat=6.5`、`V_MAX=9.5`、`A_MAX=8.0`、`ARRIVE_RADIUS_M=1.0`、
  `PRECISION_ARRIVE_RADIUS_M=0.25`、`REACH_TOL_M=0.25`、`REACH_SPEED_TOL=0.5`、
  `RESIDUAL_SPEED_MAX=0.2`、`V_REVERSE=0.5`（完整表见 design D4.2）。
  单测 `v1_constants_are_pinned` 逐值断言 `A0==6.4`/`S0==9.8`/`a_brake==6.4` 等。
- `step_motion(...) -> StepOutcome`：严格 D4.4 九步（期望速度→反向/制动→朝向→速度指令→
  运动预算→位置→分离修正入口→边界→提交）；本切片只做单球员/无分离部分；分离入口先留
  `apply_separation_correction(delta_v)` 的预算校验函数。
- `reachable(pos,vel,end,T,arrive_mode)`：`n=floor(T/SIM_DT)` + `dt_rem` 余数步，**不用 ceil**；
  `ArriveMode::{Settle,Impact}`；纯函数零 RNG。
- `grid_ceil(t) -> f64`：用整数 decisecond 实现 `ceil(t/SIM_DT)`；单独暴露 `grid_ceil_i`。
- `budget_clip(dv, dt) -> Vec2`：`|dv|≤A_MAX·dt` 的比例裁剪；`clip_rate` 统计返回值供报告。

**新增/修改测试**
- `s0_ge_vmax`、`v1_constants_are_pinned`（`A0==6.4`/`S0==9.8`/`a_brake==6.4` 等）、
  `numeric_example_v1`（`speed=6, A0=6.4, S0=9.8, a_lat=6.5, dt=0.1,
  θ_err=0.2` ⇒ `|Δv|≈0.7079 ≤0.8`，且不裁剪；design D4.4 数值例）、
  `low_speed_large_turn_clipped_and_bounded`（v=2、**θ_err∈(0,π/2)** 且 `turn_allowed=true`，
  如 θ_err=1.0 rad；先 `assert!(θ_err < π/2 && turn_allowed)` 防走反向制动分支；
  构造的合成指令 >A_MAX·dt ⇒ 裁剪后 `|Δv|=A_MAX·dt` 且有限；若 θ_err>π/2 则 |Δv| 是
  `a_brake·dt`，不得作为本测试用例）、
  `brake_distance_no_overshoot`、`reverse_brake_only_no_instant_turn`、
  `heading_hold_below_veps`、`budget_includes_turn_not_just_A0`、
  `boundary_reset_rebudget`、`arrive_normal_vs_precision`、
  `reachable_real_T_0475_not_ceil`、`reachable_settle_vs_impact`、`reachable_zero_rng`、
  `grid_ceil_exact_and_non_grid`。
- 这些测试先红（模块不存在/函数未实现），实现后绿；不得用「空转测试」——每个函数至少一条
  反例断言（如把 `reachable` 改成 `ceil`，`T=0.475` 测试必须红）。

**预期会红的既有测试**：无（模块未被调用）。

**验收命令**
```bash
cd engine && cargo test --lib motion::
```

**回滚点**：删除 `motion.rs` + `mod motion;` 即回到上一绿。

### S1 — 时间常量拆分 + 纯段调度器

**改动**
- 在 `motion.rs` **单一来源**定义 `SIM_DT=0.1`、`DECISION_DT=0.5`、`BEAT_DT=0.2`；
  `lib.rs` 用 `pub use` 暴露给测试；`TPF=1/DECISION_DT`。机械替换
  `engine/src/lib.rs` 的 52 处 `TICK_SECONDS`：
  - 物理步长类（`carrier_move:3689`、`compute_mover_candidates:4305`、`advance_loose:5949/5952`、
    `advance_restart_prep:5655`、`dead_ball:6380`）→ 目标保持/积分切片再换语义；
    本切片先换名为 `DECISION_DT` 以保持行为（后续切片再改公式）。
  - 填拍 `tick_filling_flight:3646` 本切片**暂保持** `0.95*DECISION_DT=0.475s`
    （行为零变化）；S3b 启用 5Hz 时再切 `0.95*BEAT_DT=0.19s` + 速度带守卫
    （tasks 4.7；design D5.3）。
  - tackle 高亮 `:5083` → `DECISION_DT`（值仍 0.5）。
  - 事件 finalize/段边界在 S3/S7 换真实秒/0.1 网格，不在本切片。
- 新增纯函数 `next_boundary(s, dur, next_beat, next_decision, next_event) -> f64`：
  输入是 decisecond 整数更佳；返回 `min(next_beat, next_decision, next_event, dur)`；
  要求 `dt>0`。纯单测覆盖 design D2.3 的 0–1s 表：
  `0.5,0.7,0.9,1.0,1.1,1.3,1.5`；终场 `dur=1.55` 最后 `0.05`；
  死球窗口跳过名义边界但相邻已发 beat gap ≤2.0；重开准备判定段抑制。
- **切片流指纹**：S1 落盘 `notes/c1a-slice-streams.json`（固定 seed 集、每 seed 的
  stream hash + event/beat 计数）；S2a 以 `slice=s1` 为对照，S2b 以 `slice=s3a` 为对照。
  这样后续切片的「无行为变化」不依赖 v11 golden（v11 golden 只在 S2a 前成立）。
- 更新所有测试/报告/工具的 `TICK_SECONDS` 引用；若保留 `TICK_SECONDS` 别名，
  必须**同批**更新 `viewer/interpretation.test.js:163-168` 的正则与文案，不能让旧名断言悬空
  （design D2.4 末段）。至少包括（审阅 M3）：
  `engine/tests/p17a/report.rs:243`、`engine/tests/p17b/report.rs:124,1222-1229`、
  `engine/tests/p17b/evidence.rs:400`、`engine/tests/p17b_diagnosis_report.rs:1535-1547`、
  `tools/visual-review/render-ablation.mjs:593,645`。这些文件必须进 S1 的 allowed files，
  否则 `TICK_SECONDS` 清零验收不可达。

**测试**：`scheduler_boundary_table_0_1s`、`scheduler_terminal_short_dt`、
`scheduler_dead_ball_gap_bound`、`scheduler_restart_decision_no_beat`、
`scheduler_no_zero_or_negative_dt`；`l2_beat_gap_allowed_set_is_exact` 仍保持旧语义到 S3b。

**预期红**：若漏改某个测试的 `TICK_SECONDS`/填拍常量，`realism.rs:1384`、
`p16_spatial_features.rs:371/406`、`p124:2271`、`p17a/report.rs:243`、
`p17b/report.rs:124/1224`、`p17b/evidence.rs:400`、`p17b_diagnosis_report.rs:1535/1543`、
`tools/visual-review/render-ablation.mjs:593`、`viewer/interpretation.test.js:163` 会红；
本切片应全部同步改绿，golden 不动。

**验收**
```bash
cd engine && cargo test
node --test viewer/interpretation.test.js
# 代码行引用必须为 0：逐条核对 rg 命中，只允许注释/文档/字符串；实际符号引用=0。
# 或保留显式别名时：rg 只命中定义行，且所有断言已改为 DECISION_DT。
rg -n "TICK_SECONDS" engine/src engine/tests tools/visual-review
```

**回滚点**：S0 绿 commit（常量/调度器是纯改名+新函数，revert 即回）。

### S2a — 纯抽取：target planner + 旧适配器（决策层仍归一化）

**改动（只做抽取，不做米制迁移）**
- `MatchState` 增加 `pos_m: [(f64,f64);22]`、`targets: [Option<Target>;22]`
  （S2a 用 `Target { pos_norm }`）、`target_action: [ActionKind;22]`、
  `target_mode: [Mode;22]`；可选加 `motion` 镜像但**不参与决策/步进**。
- **A1 桥落点（S2a 先接线，审阅修订）**：增加 `sync_pos_m_from_pos()`，在两处执行
  `pos_m = st.pos*(105,68)` **且** `ball_m = st.ball_pos*(105,68)`：
  1. 每个 decision 边界（事件/决策后）；
  2. **planner 入口**：`plan_carrier_target`/`plan_mover_targets` 开头按需再 sync，
     避免 `tick_inner` 返回后才 sync、tick 内 planner 读到陈旧值。
  S2a 仍用归一化决策，桥只建立/测试，不改变输出。S2c 让 planner 读桥后的
  `pos_m/ball_m`；S3b 删除桥时**两类调用都删**（decision 边界 + planner 入口）。
- **`st.targets` 清空规则**：每个 decision 开始时先把 `targets` 全置 `None`，再填本轮；
  excluded / 旧 carrier / `sent_off` 球员必须保持 `None`（不得沿用上一拍目标）。
- 从 `carrier_move` 抽出 `plan_carrier_target(st,rng)->CarrierTarget`（RNG 抽取顺序不变）；
  旧 `carrier_move` 作为适配器保留：用当前 target + `max_step=CARRIER_SPEED_MS*DECISION_DT`
  得到与旧实现逐位相同的 `MainAction`。
- 从 `compute_mover_candidates` 抽出 `plan_mover_targets(st,rng,t,excluded)->Vec<Option<Target>>`
  （目标层 repulsion、B 层、门将目标、action/speed 全保留；**仍用 `dist_norm`/归一化目标**），
  旧函数用抽取结果 + 旧步长公式生成 movers。本切片**行为应逐位不变**。
- `beat_movers`/`beat_movers_main`/`separate_*` 不变；新增未接线
  `integrate_substeps(state, dt_total, targets)`（零 RNG、目标保持），S3 才接。
- **不得**在本切片改 `formation_target`/`nearest_*`/`pass_risk`/射门距离的物理口径。

**测试**
- `stream_fingerprint_equals_s1`：同 seed 下与 S1 的事件流逐字节相同
  （v11 golden 只在 S2a 前成立；S2a 以 S1 落盘流哈希为权威对照）。
- `target_planner_rng_order_unchanged`：同 seed 下新 planner + 旧适配器的流与 S1 相同。
- `targets_hold_across_substeps`：10 个子步内 `targets` 不变；RNG 状态不变。
- `legacy_adapter_bit_identical_to_s1`：100 个随机 `MatchState` 点，新旧 mover/main 端点逐位。
- `zero_rng_integration`：调用 `integrate_substeps` 前后 RNG 状态相同。
- `targets_cleared_each_decision`：每个 decision 开始时 `targets` 全 `None`；
  excluded/旧 carrier/`sent_off` 保持 `None`，不沿用上一拍。
- **A1 桥** `pos_m_bridge_matches_pos_after_decision`：每个 decision 边界后
  `pos_m == st.pos*(105,68)`（1e-12）；S2a 决策仍归一化、输出不变。
- **A1 桥** `ball_m_bridge_matches_ball_pos_after_decision`：每个 decision 边界后
  `ball_m == st.ball_pos*(105,68)`（1e-12）。
- **A1 桥** `pos_m_bridge_fresh_at_planner_entry`：在 `plan_carrier_target`/
  `plan_mover_targets` 入口（tick 内、未到 decision 返回点）`pos_m/ball_m` 已与
  `st.pos/st.ball_pos*(105,68)` 一致（1e-12）；把 planner 入口 sync 删掉时该测试必红。
- **A1 桥** `pos_m_bridge_is_one_way`：桥不写 `st.pos`/`st.ball_pos`、不改变事件流；
  源扫描只允许 `sync_pos_m_from_pos` 一处定义 + 两类调用（decision 边界、planner 入口）。

**预期红**：无；**与前一切片 S1 的事件流逐字节相同**（v11 golden 只在 S2a 前成立）。
若 `plan_*` 抽取改变 RNG 顺序，同切片流哈希红——修抽取，不重基线。

**验收**
```bash
cd engine && cargo test --lib motion::target
cd engine && cargo test --lib stream_fingerprint_equals_s1
# 参考（非唯一判据）：cd engine && cargo test --test realism gm_canary_seeds
```

**回滚点**：S1 绿 commit（S2a 以 S1 落盘的逐 seed 流哈希为对照）。

### S3a — 主循环收口 + beat 发射点收口（仍 2Hz beat）

**改动**
- `match_events` 主循环（`:3339-3370`）替换为 `Scheduler` 循环骨架：
  `s=0.5; while s<dur { process_boundary_events(s); if decision_due(s){ decision_at(s); } snapshot(s); let dt=next_decision_or_dur(s); integrate_or_legacy(s,dt); emit_segment(s,dt); s+=dt; }`
  本切片 `next_beat` 仍等于 decision 网格；事件内容/时间戳/快照应不变，但同 t 顺序按
  下表统一为「非 beat 事件先、beat 后」（tackle 会改序）。
- **beat 发射点本切片一次性收口**：把 27 处（含定义）`beat_event` 调用改为写
  `st.pending_beat: Option<BeatPayload>`（movers/main/ball），由 `emit_segment` 在每个边界
  统一 `events.push`。这样 S3b 才能声称「唯一发射点」；否则 pass/shot 的
  `emit_*` 内部仍会重复发 beat（例：`lib.rs:4503,4577,4634,4692,4821`）。
- **同边界两个 producer 的合并规则（审阅 Medium 3）**：finalize 与 decision 可能在同一
  边界各写一次 `pending_beat`。合并是**按字段、按 produce 顺序**：
  1. 先 finalize 写 payload，再 decision/emit 写；
  2. `main`/`ball` 以**后写者（decision 后的状态）**为准；
  3. `movers` 按 id 合并：后写者覆盖同 id，其他 id 保留；不重复 id、不拼接两条 beat；
  4. 最终每个边界只 flush 一次，且在所有非 beat 事件之后。
  重启判定段（finalize 进入 restart_prep）仍不产 beat（例外）。
- `tick()` 拆为 `decision_at()` + `flush_pending_beat()` 适配器；生产段保留 `fn tick(` 名称
  包一层，以满足 `lib.rs:12443` 的源扫描（或同批改扫描，二选一并写清）。
- **A1 桥**：scheduler 在每个 `decision_due(s)` 的 `decision_at` 前保留边界 sync
  （刷新 `pos_m`/`ball_m`）；**planner 入口 `plan_carrier_target`/`plan_mover_targets`
  仍需按需 sync**——tick 内 planner 可能早于/不属于该 decision 返回点，只靠边界 sync
  会读到陈旧值。S2a 测试 `pos_m_bridge_fresh_at_planner_entry` 守此保证；S3b 删除桥时
  两类调用一起删。
- 拆出 `process_boundary_events(s)`：本切片只处理 `finalize_highlight` 的 `t>=t_end`
  （仍由旧 tick 内部调用则先不拆；最小骨架可先保留 tick 原样，由 scheduler 统一调用）。
- 终场排空循环保留到 S7；但 scheduler 必须保证 `t≥dur` 不再进入循环。
- S3a 落盘 `notes/c1a-slice-streams.json` 的 `slice=s3a`（用于 S2b 的「无行为变化」对照；
  因 tackle 同 t 顺序变化，对照是事件/beat 多重集 + 顺序规则，不是全流字节）。

**`pending_beat` 与旧 push 点顺序对账表**（审阅要求；S3a 的验收不能只看「逐字节绿」）

| 路径 | 旧 push 顺序 | S3a flush 点 | 结果 |
|---|---|---|---|
| pass/out/intercept/lost/normal | 事件先，beat 后（`:4503,4577,4634,4692`） | 边界全部事件后 | 顺序不变 |
| shot | 事件先，beat 后（`:4821`） | 同上 | 不变 |
| **tackle** | **beat 先（`:5138`），tackle 事件后（`:5150`）** | 边界全部事件后 | **改序为事件先/beat 后（D2.3）** |
| goal kick/corner/throw-in/free-kick | 事件先，beat 后（`:5595,5746,5786,5828`） | 同上 | 不变 |
| goal finalize | 无新事件，beat 后（`:5310`） | 同上 | 不变 |
| dead-ball/restart | 事件/whistle 先，beat 后（`:6324,6352,6372,5667`） | 同上 | 不变 |
| **finalize + decision 同边界**（如 t_end 与 D 重合） | finalize payload + decision payload（旧实现同 tick 只走一条） | 合并后一次 flush：main/ball 后写者为准，movers 按 id 后写覆盖 | 一条 beat；事件先、beat 后 |

⇒ S3a 的准确验收是：**事件/beat 多重集相同 + 同 t 顺序符合 D2.3**；
tackle 的 beat/tackle 同 t 顺序会变，相关 golden/L2 `same_t_order` 断言预期红，留 S8b
重基线；不得声称 S3a 全流逐字节绿。

**测试**
- `scheduler_calls_tick_once_per_decision`（用测试观察 `t` 序列）。
- `scheduler_preserves_event_beat_multiset`（同 seed 与 S2a 对比事件/beat 多重集相同；
  不做逐字节哈希）。
- `same_t_order_events_before_beat`（尤其 tackle：tackle 事件在 beat 前）。
- `scheduler_snapshot_still_after_tick`（本切片暂保持旧快照点，S7 再改）。
- `beat_emitted_exactly_once_per_boundary`：统计 beat 数与边界数；pass/shot/tackle 边界
  不得出现两条同 t beat（含 `lib.rs:4503` 这类 emit 内部调用）。
- `no_internal_beat_event_calls`：生产段 `beat_event(` 调用点只剩 `emit_segment`/定义。
- `pending_beat_merge_finalize_decision`：构造 t_end 与 decision 同边界，断言只有一条 beat；
  main/ball 取 decision 后状态，movers 无重复 id 且后写覆盖；事件先于 beat。

**预期红**：tackle 同 t 顺序相关 golden/L2 断言（预期，S8b 重基线）；其余事件内容不变。
若 multiset/时间戳变化，是调度错误，禁止重基线掩盖。

**验收**：`cargo test --test realism l2_` + `cargo test --lib scheduler_` + `cargo test`
（golden 的 tackle 序相关红记录在 PR）。

**回滚点**：S2a 绿 commit。

### S2b — 分离插桩（只计数/报告，不改行为；S3a 后、S2c/S3b 前）

**目标（审阅 H4 修复）**：在预测层就位前**不阻断**分离；只把现有端点分离、
`sweep_pair_lateral`、rescue 的触发次数与超预算量记录下来，供 S5a 参考定预算；
**20-seed 门只由 S5a 硬口径计数判定，不用 S2b 的 decision 拍计数**。
本切片**行为零变化**，不得产生 `constraint_infeasible` 或裁剪。

**改动**
- 在现有 `separate_same_team_m`/`sweep_pair_lateral`/rescue 的调用点插桩：
  `separation_projection_count`、`separation_sweep_count`、`separation_rescue_count`、
  `separation_correction_max_m`、`separation_over_amax_count`、`separation_over_amax_m`
  （按当前拍 `dt` 计算 `|Δpos|/dt > A_MAX` 的次数/最大超出量）；只写 tally/测试报告，
  **不改变任何端点/事件流**。
- 记录 `separation_push` 候选（B 应急口径）但不启用；不得放宽 2.2m。
- 明确 S2b 不做的事：不裁剪、不置 `constraint_infeasible`、不改 `budget=6.6m`、不改
  sweep/rescue 的几何；S5a 预测层 + 硬预算才做这些。
- **两套口径（审阅 S2b 修订）**：
  - **观测口径（S2b 专用）**：按 decision 拍 `dt_D=DECISION_DT`，`|Δpos| > A_MAX·dt_D`
    （2Hz 下阈值 = 4m/拍）。`separation_over_amax_count/m` 只用于观察，不得当硬门。
  - **硬口径（D4.4#7/D4.5 层 3）**：`|Δv| ≤ A_MAX·dt_sim`；等价分离位置上界
    `|Δpos| ≤ A_MAX·dt_sim²`（0.1s 下 0.08m）。只有
    `motion::apply_separation_correction`（及 S5a/S3b 的 SIM_DT 子步）能判硬门。
  - 两者不可混用：S2b 的 5m/0.5s 是观测超限；0.2m/0.1s 是硬口径超限（0.2>0.08），
    但在观测口径下**不超**（0.2<4）。同一 fixture 两条断言都要写。

**测试**
- `separation_instrumentation_counts`：构造端点/sweep/rescue 触发，三个计数均 >0。
- `separation_over_budget_reported_not_enforced`：分两口径断言——
  观测口径用 5m/0.5s（5>4）⇒ `separation_over_amax_count/m` >0；
  硬口径用 0.2m/0.1s（Δv=2>A_MAX 且 0.2>A_MAX·SIM_DT²=0.08）⇒ 在
  `apply_separation_correction` 的预算断言中判超；同一 0.2m/0.1s fixture 在观测口径下
  **不计数**（0.2<4），证明两口径未混用。位置/事件流与未插桩版本逐字节相同。
- `separation_instrumentation_does_not_change_stream`：同 seed 与**前一切片 S3a**
  的事件流逐字节相同（不引 v11 golden 作判据）。
- `full_match_same_team_spacing_ge_2m`：本切片仍按旧行为跑，报告而非硬门。

**预期红**：无；与**前一切片 S3a** 的事件流逐字节相同（不引 v11 golden 作判据）。
若插桩改变事件流/位置，是接线错误，回退。

**验收**
```bash
cd engine && cargo test --lib separation_instrumentation
cd engine && cargo test --lib stream_fingerprint_equals_s3a
```

**回滚点**：S3a 绿 commit；S2b 只加计数，revert 即回。**硬预算与 `constraint_infeasible`
在 S5a，不在本切片。**

### S2c — 米制决策迁移（独立行为变化窗口；S2b 后、S3b 前）

**目标（审阅 H1 修复）**：S2a 仍是归一化 `dist_norm`；本切片把决策几何与 planner 目标
一次性迁到米制。**行为会变**（排序/边界比较/距离口径），预期 golden/L2/p31/p53 红；
不 accept golden（重基线窗口留给 S8b）。S2c 完成后最终代码**不得保留归一化物理双路径**。

**改动**
- `Target { pos_m }`；`plan_carrier_target`/`plan_mover_targets` 输出米制目标；
  `formation_target`/`nearest_*`/`close_down`/`pass_risk`/射门距离/同队间距改读
  `pos_m/ball_m` + `distance_m`。旧归一化目标只允许在 planner 入口用唯一
  `norm_to_m(x,y)=(x*105,y*68)` 换算，之后禁止 `dist_norm`/`norm_step` 做物理判定。
- **A1 桥（本切片依赖）**：planner 读的 `pos_m/ball_m` 由 S2a 的
  `sync_pos_m_from_pos()` 在 decision 边界**和 planner 入口**从 `st.pos/st.ball_pos`
  单向刷新；本切片不引入运动权威，不反向写 `st.pos/st.ball_pos`。
  `st.pos/st.ball_pos` 降为发射/兼容缓存；planner/决策几何不再读它们。
  只靠 decision 边界 sync 不够（tick 内 planner 可能先跑），`plan_*` 入口必须再 sync。
- 删除 S2a 的归一化目标/旧 `dist_norm` 物理分支（不保留运行时 switch）。
  **桥删除时点：S3b**（motion 权威后）；S3b 必须删 `sync_pos_m_from_pos` 并让
  `st.pos ← m_to_norm(motion.pos_m)`、`st.ball_pos ← m_to_norm(ball_motion.pos_m)`；
  最终源码零桥引用。
- **时间线理由**：S2c 与 S3b 都可能改行为，但一个改“距离口径”、一个改“cadence/积分”；
  分开提交才能用同一 seed 的 before/after 流定位。S2c 放在 S3a/S2b 之后（调度与计数已
  稳定）、S3b 之前（避免与 5Hz 采样混淆）。不并入 S3b，因为两者同时改会让 L1/几何红
  无法归因。

**测试**
- `norm_to_m_roundtrip`（往返 ≤1e-12）、`planner_targets_are_metric`、
  `formation_target_metric_input`。
- `no_normalized_physics_in_planner`（源码扫描：planner/integrator/决策几何不出现
  `dist_norm`/`norm_step`；`st.pos` 只在发射/JSON/旧测试）。
- `metric_distance_matches_old_geometry`：对固定 `pos` 比较 `distance_m(to_m(pos))` 与
  旧米制换算，差 ≤1e-9；证明迁移不是换尺子。
- **A1 桥新鲜度** `planner_pos_m_is_fresh_at_every_decision`：每个 decision 后
  `planner` 看到的 `pos_m == st.pos*(105,68)` **且** `ball_m == st.ball_pos*(105,68)`；
  无 decision 时不得消费陈旧 `pos_m/ball_m`（桥只在 D 边界调用）。
- `s2c_stream_fingerprint_recorded`：记录 S2b→S2c 的逐 seed 流哈希变化清单，
  S8b 用同一清单重基线；不得在本切片 accept。

**预期红**：golden/L2/p31/p53 可能因距离排序/边界比较变化；L1 可能移动。**这是预期
行为变化窗口**，PR 必须附逐 seed 流哈希 diff 与受影响事件计数；不得把 red 解释成插桩错误。

**验收**
```bash
cd engine && cargo test --lib motion::metric
cd engine && cargo test --lib p31_
cd engine && cargo test --lib p53_
# 记录但不 accept：cargo test --test realism gm_canary_seeds（预期红）
```

**回滚点**：S2b 绿 commit（S2c 是独立 revert 点）。

**S2c 显式延期清单（owner/审阅 High 3；不是"漏迁"，是分片合同）**

S2c 把 planner 目标与**决策几何**迁到 `pos_m/ball_m` + 米制距离；以下**纯 movement/advance
与跨队结算**路径仍按归一化协议坐标步进，显式延期到 S3b/S3c（motion 成为位置权威后替换），
并允许 `no_normalized_physics_in_planner` 以"延期白名单 + 理由 + 非陈旧断言"覆盖：

- `advance_restart_prep`：重开准备期发球者走向角旗/出界点（`dist_norm` + `norm_step`）。
  保留原因：这是移动执行路径，不是 planner 目标/选人几何；S3b/S3c 连续积分时统一替换。
- `advance_loose`：松散球滚动与追逐者的归一化步进（`dist_norm`/`norm_step`）。同上。
- `advance_dead_ball`：死球/开球准备期走位（`dist_norm`/`norm_step`）。同上。
- `separate_target_points`：跨队抢断结算点间距仍按 `TACKLE_SETTLE_GAP_NORM` 的归一化欧氏
  契约（`dist_norm`），守护测试同源；S5b/S3b 迁移结算几何时一并替换。
- `pass_score` 的 `PASS_W_*` 权重是**标定在归一化特征空间**的打分器；S2c 只把几何源迁到
  `pos_m`（内部 `m_to_norm` 还原特征标量），不改权重/标定。

**排除项**：`advance_shot_setup` 已在本切片改为纯米制步进（`dist_to_goal_m` + 米制 `nx_m`，
只在发射时 `m_to_norm`），不属延期。

**owner 已批准的 S2c 例外：`pick_close_down_players` 的 k=105/68 各向异性度规**
（2026-12-06，复审+owner 决定）：该函数保留米制域（输入 `target_m`、位置 `st.pos_m`、
输出 id），但排序度规为 `d = dx² + (k·dy)²`，`k = PITCH_LENGTH_M / PITCH_WIDTH_M`。
`k` **无量纲**，`d` 的量纲仍是 m²；这是米制域内的**各向异性选人度规**，不是回到归一化
坐标。理由：S2b 的 `dist_norm` 欧氏排序在米制下正是该 k 度规；S2c 初版改成各向同性米制
曾打破 L1 tackle 体量带与 P31 停滞上限。该例外只作用于 close_down **选人**，步进/决策
距离仍为纯米制。单测 `s2c_pick_close_down_uses_anisotropic_metric_rule` 钉住排序差异。

### S5a — 预测分离 + 硬预算（S3b 的 10Hz 前置）

**目标（审阅 High B）**：在 10Hz 启用**之前**把分离的预测层与硬预算落地，使 S3b 一开
就没有无预算路径。本切片只做分离/预算，不做可达性/修复（S5b）。

**改动**
- 层 1 目标 repulsion（保留 `compute_mover_candidates:4255-4270`，carrier 不参与）。
- 层 2 预测：积分前对同队 pair 在 `horizon=max(0.75s, 到最近接近时间)` 内求最近距离；
  `<2.2m` 时沿相对速度确定性垂线调 `v_des`；选边按 `(小 id, 大 id)` 叉积符号，
  叉积为 0 用 `(id_a+id_b)%2`；修正计入总预算。
- 层 3 投影：启用 `separate_same_team_m_metric` + 总预算 `A_MAX·dt`；超预算缩减 ≤3 次；
  仍不可行 ⇒ `constraint_infeasible`（带 step/pair/量）。删除旧 6.6m/拍无预算路径；
  sweep/rescue 只能在预算内作防御网且计数。
- `dt` 由调用方传入：S5a 的既有 2Hz 路径用 `DECISION_DT`；S3b 起用 `SIM_DT`。
  S5a 同时提供未接线的 `integrate_substeps` 预算 harness，用 SIM_DT 预演 S3b。
- **硬门口径（审阅修订）**：S5a/S3b 的硬预算只认
  `motion::apply_separation_correction` 的 `|Δv|≤A_MAX·dt_sim`，等价
  `|Δpos|≤A_MAX·dt_sim²`（S3b 的 `SIM_DT=0.1` ⇒ 0.08m）；**禁止**把 S2b 的
  decision 拍 `|Δpos|>A_MAX·DECISION_DT` 计数/阈值当 20-seed 门或缩减依据。
- 20 seed 投影触发目标 **0 次**（S5a 用 harness；S3b 用实际 scheduler 复跑）。
- **2Hz 先跑硬预算可能较多 `constraint_infeasible`**：S5a 保留逐 seed 次数/量报告，
  **不在 S5a 判门/停止**；S3b 10Hz 实际调度才是硬预算/投影 0 的验收点。

**测试**
- `separation_budget_all_paths`（端点/sweep/rescue 三路径 ≤A_MAX·dt）。
- `projection_budget_enforced_hard`：只经 `motion::apply_separation_correction`
  判 `|Δv|≤A_MAX·dt_sim`/`|Δpos|≤A_MAX·dt_sim²`；0.2m/0.1s 判超（0.2>0.08），
  1.0m/0.1s 也应判超；不得用 S2b 的 `|Δpos|>A_MAX·DECISION_DT` 替代。
- `projection_trigger_zero_over_20_seeds_harness`（失败即停）。
- `separation_side_choice_deterministic`、`separation_prediction_horizon_075`。
- `full_match_same_team_spacing_ge_2m`：S5a 的 2Hz 路径**只报告**（infeasible 可能偏多）；
  **S3b 只做开放比赛 10Hz 的分离/投影硬门**；全状态 p53 硬门在 S3c（高亮/重开仍 2Hz，
  S3b 跑必红）。

**预期红**：预算化会改变分离几何 → golden/L1 预期移动；不 accept（S8b 重基线）。
2Hz 的 `constraint_infeasible` 可能偏多，**只逐 seed 报告，不在 S5a 判门**；硬门在 S3b。
**验收**：`cargo test --lib separation_` + `cargo test --lib projection_`
**S5a 审阅修订（2026-12-06，预注册）**

- **预测提前量（替代 D4.5 严格 2.2m 触发的 ablation）**：严格按 D4.5 只对
  `d_min < 2.2m` 触发、gain=1 的版本在 20-seed harness 上 seed3 即出现
  `proj_triggers=10`（pair 0/1；门将贴门线，0.1s/0.08m 预算内无法靠后验修正），
  故**预注册**预测检测门 = `2.2m + 0.4m`、gain=`1.0`、触发后收敛目标同门；硬投影门
  仍是 `2.2m`。ablation 结论：提前量把 `proj_triggers` 从 10 降到 0，**没有掩盖**
  投影触发（严格版会真实触发并红）；gain=1.5/0.5m 不是最小解，不采用。
- 入场清理：状态切换时用层 3 硬预算把既有 pair 推到 `2.2 + 0.05m`，单独记
  `entry_pairs/entry_infeasible`，不计入 `projection_triggers`。
- **验收边界（审阅修订）**：
  - **S3b 只判开放比赛 10Hz**：分离/投影硬门 + 20-seed `projection_triggers=0`；
    **不跑全状态 p53 硬门**（高亮/重开/死球仍 2Hz，S3b 跑必红）。
  - **S3c 才判全状态 p53 硬门**（高亮/松散球/重开/死球连续积分完成后）：
    `p53_same_team_spacing_ge_2m` 的 `below_2_0 == 0` 且 `worst >= 2.0m`
    （S5a 10-seed 读数：worst=0.9189m、below_2_0=1）；
    `p53_same_team_spacing_holds_between_anchors` 的 `below_2_0 == 0`
    （S5a 8-seed 读数：worst=0.6612m、at_or_below_2.0=376）；
    `full_match_same_team_spacing_ge_2m` 的 `at_or_below_2.0 == 0`（S5a seed1 为 0）。
    这些读数在 S3b 只作报告，不作门。
- S5a 2Hz `constraint_infeasible` 实测范围 **152–234 次/场**（20 seed），只报告。
- **p32 定向诊断**（S5A 309 vs 期望 270.78，95% CI [239.9,301.7]，n=3263）：偏差 +38.2
  分散在 8 seed（seed4 最大 +12.3；仅 seed2 为负），且全部集中在贴防桶；中距桶
  143 vs 期望 144.3、远距桶 2 vs 期望 2.5 均在区间内。期望概率/桶边界未变，属 S5A
  改写事件顺序后的确定性 RNG 抽样尾（z≈2.4），不是接线/桶偏移。**owner 裁决
  （2026-12-06）**：保留拦截逻辑/桶边界，`p32_interception_self_consistency` 加
  `#[ignore = "S5a RNG 尾事件：309 vs 期望 270.78、CI 上界 301.7（z≈2.4）；S8b 重采样/重锚"]`；
  **S8b 任务**：用 C1a 最终流重采样/重锚后恢复默认门。
- **p17b census**：2231 vs 记录带 [1500,2100]，确定性 +24%。**owner 裁决
  （2026-12-06）**：不改带；机制为 S5a 分离预算化改变争抢/松散球事件密度；给
  `loose_census_reproduces_the_design_caliber_and_differs_from_the_card_caliber`
  加 `#[ignore = "S5a 行为密度 +24%；S8b 用 C1a 最终流重算分布后重定带"]`；
  **S8b 任务**：用 C1a 最终流重算 30-seed 分布后重定带。
- **p124 def_jockey**：S5a 后 `current` 臂 AUC=0.660（|Δ|=0.160，越 0.15 判据）。
  **owner 裁决（2026-12-06）**：接受新发现、**阈值不放宽**；按「记录 + 钉值 +
  断言仍越线」更新 p124 裁决/记录（`tasks.md §S5a 复跑裁决改写`），其余行仍按 0.15 判；
  **S8b 任务**：用 C1a 最终流重跑确认（含 300-seed 口径）后再由 owner 决定 15B/phase。
- **p124 R6 `drop_passcount/pressure_share`（A 冻结，2026-12-08）**：A 流 AUC=**0.346**
  （|Δ|=0.154）越过 0.15；按 owner 规则「接受新发现→改写裁决，0.15 不放宽」，在净化
  测试中钉值 **0.346 ±0.03** 并断言**仍越线**，其余非循环特征仍 ≤0.15；**S8b 任务**：
  用 C1a 完整流重跑确认。
  - **S3c 最终树（2026-12-08/09，W=0.85）已改写该裁决**：`pressure_share` 回落到
    **0.427**（|Δ|=0.073，不再越线），而 `current/def_jockey` 重新越线为 **0.674**
    （|Δ|=0.174），并新增 `current/first_window_frac` **0.326**（|Δ|=0.174，pos=56
    neg=67，样本过门槛）。三条均按同一 owner 规则钉值 ±0.03 + 断言越/未越 0.15
    （阈值未动）。**口径说明**：本段此前记的 0.435/0.668 是 Stage-2a 中间流
    （p31 修正 + W=0.75）读数；最终树加入 W=0.85 waiver 后重跑为 0.427/0.674，
    测试常量与产物已按最终树同步（见 `engine/tests/p124_intent_observations.rs` 的
    `S3C_*` 钉值、`target/p124-intent/canary.md`）。详见
    `notes/s3c-stage2-recalibration.md` §4.1 与
    `openspec/changes/p124-intent-observations/tasks.md` 的「S3c 复跑裁决改写」。
- **p15/observation 定向夹具重采（2026-12-06，同一判据）**：
  - 三形态（episode / restart 未 taken / restart 已 taken，5400）：S5a 后旧候选全失效；
    debug/release 扫 seed 1..=120/800，取 **70 / 11 / 6**（计数 1/1/1，均不在
    `CANARY_SEEDS`），恢复 `p15 event_indexes_are_non_empty_monotonic_and_in_range`
    与 `observation::tests::every_episode_and_restart_object_has_event_indexes_or_a_documented_exception`
    默认跑（不 ignore）。
  - 尾哨截断 gap（goal-restart kickoff +0.05..0.5s）：扫 seed 1..=60，取
    **2@1460.10 / 3@2129.65**（各恰好 1 条 `full_time_during_ball_in_flight`，
    `total_gaps=1`；备份 60@4979.10 / 2@3307.10），恢复
    `p15 gap_is_a_classified_outcome_not_a_failure` /
    `every_gap_on_the_canary_streams_is_a_designed_truncation_not_a_defect` 与
    `observation::tests::truncated_stream_produces_a_full_time_gap_by_design`。
  - 以上均只换样本，谓词、允集、防空转断言与判据未动；五条测试默认全绿。
- **realism `l2_sent_off_kickoff_seeds` 重采（2026-12-06，同一判据）**：S5a 后旧
  31/166/253/325 失效（seed31 无红牌）。按同一判据（红牌先于进球）release 重扫
  seed 1..=600，命中 5/47/50/51/139/178/…，取 **5/47/50/51**；谓词、零参与/自传
  断言均未动，测试默认已绿。

**回滚点**：S2c 绿 commit；S3b 不得在 S5a 未绿时开始。

### S3b — 开放比赛 5Hz beat + 10Hz 积分

**改动**
- 只对 `controlled`/开放比赛（`carrier>=0 && highlight/loose/dead_ball/restart_prep 均 None`）
  启用新段边界 `S=B∪D`：每段 `dt∈{0.1,0.2}`；每段在 `s` 先处理 decision（D）或仅保持目标，
  然后 `integrate_substeps` 按段长拆成 1–2 个 0.1 子步，最后 `emit_segment` 发一条 beat。
- `emit_segment` 已是 S3a 收口后的唯一 beat 发射点；`carrier_move` 只产生目标/动作，
  `compute_mover_candidates` 只产生目标；movers 端点取段首/段末 `pos_m` 的归一化投影。
- 运动积分按 D4.4 执行；**所有**走 `compute_mover_candidates` 的状态（开放、门将、
  重开走位、松球追逐、死球走位）都停用 `dead_zone`（`compute_mover_candidates:4301-4305`），
  改用 `ARRIVE_RADIUS_M=1.0` + 制动曲线；稳定后速度归零（`speed≤V_EPS`）。
  不得只改开放比赛分支而让其他状态继续整拍冻结（审阅 M5）。
- `beat_event` 增加 `dt` 字段并在 `to_json` 输出（见 §3.5）；本切片先只在开放比赛 beat 带 dt。
- `tick_filling_flight` 切到 `0.95*BEAT_DT=0.19s`，并加**速度带守卫**：仅当
  `dist/0.19 ∈ [10,25)` 才填拍，否则保持原 `speed/flight`（tasks 4.7；design D5.3）；
  同步 `realism.rs:1384` 的测试值。
- `st.pos`/`ball_pos` 在每个段边界由 `motion.pos_m` 归一化回写；`last_emitted` 暂时继续写。
- **A1 桥删除**：S3b 起 motion 权威，删除 `sync_pos_m_from_pos()` 及**两类调用**
  （decision 边界 + `plan_carrier_target`/`plan_mover_targets` 入口）；
  `st.pos`/`st.ball_pos` 只由 `m_to_norm(motion.pos_m/ball_motion.pos_m)` 产生。
  源码守卫 `zero_pos_m_bridge_references`：生产段不再出现 `sync_pos_m_from_pos`/
  `pos_m = st.pos`/`ball_m = st.ball_pos` 桥；planner 直接读 motion 权威。

**测试**
- `scheduler_boundary_table_0_1s`（t=0.5,0.7,0.9,1.0,1.1,1.3; dt=0.2,0.2,0.1,0.1,0.2,0.2）。
- `beat_dt_matches_next_segment`：每条 beat `t+dt` == 下一条 beat/切段事件的 t。
- `open_play_mover_continuity`：任意球员 `from(N+1)==to(N)`（EPS 1e-9；浮点用序列化前后允许 1e-4）。
- `substep_budget_never_exceeds_amax`：S5a 已启用硬预算；S3b 在**实际 10Hz scheduler**
  上逐子步断言 `|Δv_total|≤A_MAX·SIM_DT`（等价 `|Δpos|≤A_MAX·SIM_DT²`），并复核
  `constraint_infeasible` 计数/量。**0.2m/0.1s fixture 两口径都断言**：
  观测口径（S2b `|Δpos|>A_MAX·DECISION_DT`=4m）判**不超**；硬口径
  `apply_separation_correction` 判**超**（0.2>0.08）。另加 5m/0.5s 观测/硬均超的
  对照（观测 5>4、硬 Δv=10>A_MAX）。不得留无预算路径，也不得把 S5a 的 harness
  结果当 S3b 实际调度证据。
- `arrival_no_dead_zone_stall`：目标在 1.5m 外时仍减速到点，不整拍冻结。
- `no_dead_zone_freeze_in_any_state`：开放/门将/重开走位/松球/死球五类状态均无
  `d<2m` 整拍冻结（可用 `st.pos` 连续两拍不变 + 目标 >1m 构造）。
- `rng_unchanged_by_extra_beats`：对比 **S2c** 日志的每 decision RNG 状态（同 seed；
  S2c 是最后一个 2Hz 行为切片，S3b 只加子步/beat，不应改 decision RNG）。
- `fill_flight_uses_beat_dt_019`、`fill_flight_speed_band_guard`（`dist/0.19` 恰在
  10/25 边界内外各一条）。
- **A1 桥删除** `zero_pos_m_bridge_references`：生产源码零 `sync_pos_m_from_pos`/
  `pos_m = st.pos`/`ball_m = st.ball_pos`；`motion_authoritative_pos_projection`：
  每个段边界 `st.pos == m_to_norm(motion.pos_m)` 且
  `st.ball_pos == m_to_norm(ball_motion.pos_m)`。
- **扩展硬门（2026-12-08 审阅）**：
  `s3b_actual_10hz_projection_zero_over_official_401_600`（官方 401–600 的 0/200
  非入场投影/分离不可行探针）+ `s3b_projection_blindspot_seed29` /
  `s3b_projection_blindspot_seed484`（边界盲区 0 投影回归；2.2m/A_MAX/0.4m 不变）。

**验收边界（审阅修订）**：S3b **只判开放比赛 10Hz** 的分离/投影硬门与
20-seed `projection_triggers=0`；**不跑** `p53` 全状态/高亮/重开 `<2.0m` 硬门
（这些状态仍 2Hz，S3b 跑必红）。全状态 p53 硬门移到 S3c。

**预期处理**：`realism.rs` 的 L2 beat gap 已在本切片更新到新路径集合（不再预期红）；
所有 golden（`gm_canary_seeds`）**预期红**；`p16` 位置投影
（`state_snapshots_are_per_tick_and_bit_identical` /
`state_snapshot_positions_match_the_beat_projection_bit_for_bit`，S3b 5Hz beat vs 2Hz
快照语义，S7 迁移）与 `p16`
`phaseability_verdict_is_partial_and_the_evidence_is_duration_controlled`
（S3b 流改变记录 AUC，S8b 重标）在本切片加 `#[ignore]` 迁移；benchmark 哨兵、
viewer/interpretation 测试（若运行）预期红。golden **不在本切片 accept**。

**验收**
```bash
cd engine && cargo test --test realism l2_beat_gap_allowed_set_is_exact
cd engine && cargo test --test realism l2_cross_event_invariants -- --nocapture
cd engine && cargo test --lib scheduler_
cd engine && cargo test --lib substep_budget_never_exceeds_amax
```

**回滚点**：S5a 绿 commit。

### S3c 前置 — 投影余量预注册与实测（2026-12-08 对抗审阅）

**预注册**：普通 pair 仍用 `2.2 + 0.4m`；贴边（`near_pitch_wall` ≤0.25m）pair 的 wall
专用提前量候选 `W ∈ {0.60, 0.75}`（检测/收敛门 `2.2 + W`），并测试“贴边 pair 始终用
位置连线方向”；另测通用额外 Gauss-Seidel 收敛轮 `E ∈ {0, 6}`（仅对 `d_min < 2.3m`
的 pair）。**判据**：官方 401–600 0/200 且子步实际最小余量 `min(d − 2.2m) > 5cm`；
ablation 去掉 wall 余量应复现 seed543/seed29 红。2.2m 硬门、A_MAX·dt、0.4m 通用提前量
不得放宽。

**实测**（隔离副本）：
- baseline（W 不特殊、E=0）：官方 0/200，min 余量 **0.0083m**，9/200 ≤5cm。
- W=0.75（无 E/连线）：官方红 seed525 0.5127m。
- W=0.60（无 E/连线）：0/200，min **0.0008m**，7/200 ≤5cm。
- W=0.60 + 贴边位置连线：0/200，min **0.0222m**，4/200 ≤5cm。
- W=0.60 + 连线 + E=6：**0/200，min 0.1001m，0/200 ≤5cm，wall min 0.1056m**。
- 去 W/连线、保留 E=6：官方**红 seed553** t=2442.8 pair(17,18) 0.0426m；seed543/29
  被 E=6 补偿为绿。去 E、保留 W/连线：0/200 但 min 0.0222m。

**结论**：纯 wall 专用余量无法把 401–600 全局最小余量稳定做到 >5cm；联合候选达标但
指定 ablation（seed543/29 红）未复现，wall 余量与额外迭代存在冗余。按“无法稳定 >5cm /
不硬签”要求，**本切片不采用 wall 余量**，`FOUL_PRESS_DIST_M` 维持 6.7；候选（联合/
当前基线/纯 wall）与代价见 `notes/s3b-contact-calibration.md` §5.4。

**Owner 决定（2026-12-08）：选 B（当前 6.7 基线），A/C 不采用。** S3c 预注册门 = 401–600
与 601–800 均 0 投影且 min margin>0。独立窗 601–800 实测 **红 seed607**
（t=2239.6 pair(12,16) proj=3/sep_inf=2，min −0.0478m），预注册门未满足，S3b 停止提交；
详见 `notes/s3b-contact-calibration.md` §5.5。

**2026-12-08 owner 条件收口：采纳 A（W=0.60 + 贴边线 always + 通用 extra6[d_min<2.3m]），
冻结不再调参。** 401–600 与 601–800 均 **0/200**（min 0.1001 / 0.0664，两窗
0/200≤5cm）；三件套为**非线性最小必要集**（单件 ablation 失败记录保留，不宣称单件
充分）。601–800 **不再是留出窗**；冻结后的新确认窗为 **801–1000**（0 投影 + min>0，
红则停止报告、不调参）。残余风险：`boundary_infeasible` 2280/2420（B 1947/2151）
列为非恶化报告项，不作硬门。诊断/候选/计数器见 `notes/s3b-contact-calibration.md`
§5.6–§5.7。

### S3c — 高亮/松散球/重开/死球连续积分

**改动**
- `highlight`：球由事件锚点路径驱动；参与者/其他球员继续 10Hz 积分；每段仍只发一条 beat，
  高亮期禁 main/ball（S4 再把参与者放进 movers）。
- `loose`：球按连续滚动/阻尼在 10Hz 积分；追逐者按目标积分；拾取判定在 0.1 网格确认
  （design D5.1 Trace B 的「状态转移只在下一个 0.1 网格」）。
- `restart_prep`：走位 8m/s 连续积分；判定段（从 finalize 进入 prep 的边界）不产 beat；
  首准备段发静止 ball。
- `dead_ball`：庆祝/走位/开球飞行连续；相邻已发 beat gap ≤2.0s；kickoff 飞行期无 main/ball。
- 审计 S3a 之后的 `beat_event(`：生产段只允许 `emit_segment`/定义；各
  `emit_*`/`finalize`/`advance_*` 只能写 `pending_beat`，不得直接 push。若有遗漏，
  S3b 的 `beat_emitted_exactly_once_per_boundary` 会红。

**测试**
- `highlight_participants_not_frozen`（本切片先只断言位置连续，不要求进 movers）。
- `loose_state_transition_on_grid`：球停点不在网格时，确认在下一个 0.1 边界切 loose→?；
  不产生非终场短 dt。
- `restart_prep_decision_segment_has_no_beat`。
- `dead_ball_static_anchor_gap_le_2s`（构造 3s 死球）。
- `beat_order_events_before_beat_same_t`：同 t 非 beat 事件先。
- `finalize_first_grid_ge_t_end`：t_end=1.03 ⇒ 1.1；t_end=1.0 ⇒ 1.0。
- `terminal_no_beats_after_dur` / `terminal_last_short_dt`。
- **全状态 p53 硬门（S3c 才判）**：`p53_same_team_spacing_ge_2m` 的
  `below_2_0 == 0` 且 `worst >= 2.0m`；`p53_same_team_spacing_holds_between_anchors` 的
  `below_2_0 == 0`；`full_match_same_team_spacing_ge_2m` 的 `at_or_below_2.0 == 0`。
  高亮/松散球/重开/死球全部连续积分完成后再跑；S5a/S3b 只报告。

**验收边界（审阅修订）**：S3c 收口后，高亮/松弛球/重开/死球与开放比赛统一 10Hz，
此时才把 `p53` `<2.0m` 硬门转为正式门；S3b 的开放比赛 10Hz 门不替代它。

**预期红**：`p6_*`（事件结构/同刻顺序）、`p53_*`（高亮/分离）、`p15` 源扫描（排空循环）、
`gm_canary_seeds`、L1 体量。迁移测试与实现同批；golden 留 S8b。

**验收**：`cargo test --test realism l2_` + `cargo test --lib p6_` +
`cargo test --test p16_spatial_features`（快照点仍在 S7 改，先看红在哪）+
`cargo test --lib p53_`（全状态硬门在 S3c 绿）。

**回滚点**：S3b 绿 commit（若 S3b 未全绿，禁止进 S3c）。

### S4 — 高亮参与者前视终点 + 进入 movers

**改动**
- 新增 `live_lookahead(st, intent, t_end) -> ParticipantEnds`：
  - 复制**声明的纯输入闭包全部字段**（`possession/carrier/transition/loose/restart_prep/
    dead_ball`、冷却、`targets/mode/sent_off/motion/ball path/ticks_since_meaningful_action`）
    与事件目标（**不复制 `action_opportunity`/事件/RNG**）；
  - **H2 已定**：高亮期每个 decision 边界（D）仍有零 RNG 的目标/模式刷新
    （design D2.2「高亮期零事件决策，只有零 RNG 目标/模式刷新」）。前视必须在
    相同 D 边界调用同一个 `refresh_highlight_targets_at_decision(st)`（该函数只改
    target/mode，不读机会、不掷骰、不发事件）；否则 `t_end>0.5s` 的 pass/shot 锚点
    与实跑必分叉。**纯输入闭包**声明为：`possession/carrier/transition/loose/
    restart_prep/dead_ball`、`tackle_cooldown/contact_age/foul/shot/pressure` 冷却、
    `targets/mode/sent_off/motion/ball path/ticks_since_meaningful_action`；前视复制
    这些字段（或只读引用），不得读 `action_opportunity`/RNG/事件。
    **不采用「冻结高亮期全体目标」**——那会改 design，须 owner 另批，本计划不擅自改。
  - 用同一 `step_motion` + 三层分离跑 `t_end`（可非 0.1 网格；取 `t_end` 处连续值）；
  - 返回每个参与者终点、球路端点与 `pos_at_t_end`；**零 RNG**。
- 各 emit：
  - pass：接球者目标=落点；`x2/y2` = 最终计划点（接球者 t_end 积分位置，含分离）；
    `receiver_x/y` 保留 t_start 位置；`speed` 按 `dist/(t_end-t)` 重算并守 [10,25)；
    分数/出界等守卫不变。
  - pass 拦截者：目标=拦截点 `at`；`at`/`interceptor` 端点=积分结果。
  - shot：门将目标=扑救点；本切片先不改 `save_*`（S6），但 `keeper` 参与者终点用积分结果；
    射手终点=起点（或按设计保持）。
  - tackle：双方目标=接触点；`subject_end/carrier_end` = 分离后积分结果。
  - 重开：走位者终点=固定点（setttle），发球者位置=积分位置。
- `finalize_highlight` 不再直接写 `st.pos` 为发射时的静态终点；`s=ceil(t_end/SIM_DT)`
  为 finalize 网格。**`st.pos_s` 只按整 `SIM_DT` 步推进**（D2.2）：从上一网格状态连续
  积分 `s−last_grid` 个整步，**不得**从 `anchor` 做部分步写 `st.pos`。
  **事件锚点**仍是真实 `t_end` 的连续值 `anchor=pos_at_t_end`（仅由 lookahead/部分步
  对账，`reachable()` 同样允许部分步；两者都不写 `st.pos`）。
  可执行断言（H3 修复；`dt_rem=s−t_end∈[0,SIM_DT)`）：
  - settle（`v_end≤REACH_SPEED_TOL=0.5`）：`|anchor−st.pos_s|≤REACH_TOL_M` 且
    `|anchor−st.pos_s|≤0.05m`（D5.4 的 0.05m 界只对这一档成立）。
  - impact（`v_end∈(0.5,mode_cap]`）：额外约束
    `v_end ≤ REACH_TOL_M/dt_rem`（`dt_rem=s−t_end>0`；`dt_rem=0` 无额外限制），
    因此 `|anchor−st.pos_s|≤REACH_TOL_M`。`REACH_TOL_M` 保持 0.25；`mode_cap` 仍是
    上界，但锚点对账可更紧；达不到就修复/`highlight_infeasible`，不放宽 0.25。
  - `st.pos_s` 与「从上一网格整步积分」逐位一致（浮点 1e-9）；`mover.to` = `st.pos_s`。
  - 事件锚点（真实 t_end）与 mover 端点（网格 s）的差用上界；不要求 impact 也 ≤0.25m。
- 参与者进入 movers：每段位移 > `ε_move=1e-3m` 时输出 `Mover{action:"highlight"}`；
  零位移段保持上一位置；不再从 beat_movers 排除参与者；`highlight_frozen_segs` 退役，
  `frozen_mask` 不再用于参与者（观察层 `frozen` 标签保留）。
- 若前视不可达：按 S5b 的修复顺序处理；本切片先接 `highlight_infeasible` 占位计数器，
  **不得**先写锚点再让分离推位置。

**测试**
- `highlight_endpoint_equals_lookahead_anchor`（pass/tackle/shot 各一条；settle 容差
  `REACH_TOL_M`，impact 只要求 `anchor==lookahead`；不再统一 0.25m）。
- **H2 守护** `long_highlight_lookahead_matches_runtime`：构造 `t_end` 跨 ≥2 个 decision
  的长 pass/shot（如 2.0s），前视内每 D 调用 `refresh_highlight_targets_at_decision`，
  运行时同函数；终点/锚点差 ≤`REACH_TOL_M`。若把刷新冻结/省略，该测试必红。
- `refresh_input_closure_is_pure`：刷新函数只读声明的闭包字段；改变
  `action_opportunity`/RNG/事件队列不影响输出；复制闭包后前视与实跑一致。
- `highlight_refresh_is_zero_rng_and_decisionless`：刷新前后 RNG 状态相同，且不调用
  `decision()`/不发事件。
- **H3 守护** `impact_end_speed_cap_and_anchor_bound`：构造 impact 非网格 t_end；
  断言 `v_end ≤ REACH_TOL_M/dt_rem`（dt_rem>0）且
  `|anchor−st.pos_s| ≤ REACH_TOL_M`；若构造 `v_end` 超上限，必须走修复或
  `highlight_infeasible`，不得放宽 0.25 或把 mode_cap 当免死金牌。
- `finalize_full_steps_only_no_partial_pos`：`st.pos_s` 必须等于从上一网格整步积分
  的结果；把实现改成 `advance(anchor,...)` 写 `st.pos` 时该测试必红。
- `settle_finalize_within_005_and_reach_tol`：`v_end≤0.5` 时
  `|anchor−st.pos_s|≤0.05m` 且 ≤`REACH_TOL_M`。
- `participants_in_movers_action_highlight`（有位移段必出现；零位移段不出现/保持）。
- `no_main_ball_during_highlight`。
- `pass_x2_equals_planner_endpoint_and_speed_band`。
- `tackle_subject_end_carrier_end_continuous`。
- `finalize_grid_continuous_no_projection`（构造 t_end=1.03；`st.pos_s` 整步结果 +
  `anchor` 上界）。
- `frozen_display_line_retired`（源码/行为守卫：不再有 `frozen_segs` 显示线用途）。

**预期红**：`p53_constructed_*`/`p53_highlight_*`、`p6_*` 事件字段、
`realism.rs` 的 `tackle_stream_participants_not_overlapping` 类断言、golden、L1。

**验收**：`cargo test --test realism l2_` + `cargo test --lib p53_` +
`cargo test --lib p6_`。

**回滚点**：S3c 绿 commit。

### S5b — 可达性/修复（S4 后）

**改动**
- `reachable()` 接入 emit 前置：pass/tackle/shot/restart 的参与者用真实 `T`（S0 实现）+
  `PRECISION_ARRIVE_RADIUS_M=0.25`；`Settle`/`Impact` 按 design D5.4 表归属。
- **H3 impact 末速上限**：impact 在 finalize 前须满足
  `v_end ≤ REACH_TOL_M/dt_rem`（`dt_rem=P_end−t_end>0`；`dt_rem=0` 无额外限制），
  否则延长 T/改落点；仍不可行 ⇒ `highlight_infeasible`。`REACH_TOL_M` 保持 0.25。
- 修复顺序（确定性，零 RNG）：
  1. 延长 `T`（≤`T_MAX`；pass 不得把速度推出 [10,25)）；
  2. 沿原方向移动落点/扑救点/接触点到可达集；
  3. 失败 ⇒ `highlight_infeasible`，不发射该候选/结果。
  记录修复数、拒绝数、分母；逐事件类型/逐 seed 报告；**分母为 0 时测试必须显式失败并
  报 `no_candidates`，不得让 0/0 静默绿**。
- 本切片**不做**分离/预算（S5a 已完成）；只消费其 `constraint_infeasible` 计数。

**测试**
- `reachable_actual_T_0475`（旧 ceil 实现会假绿；变异 `ceil` 必红）。
- `impact_end_speed_cap_and_anchor_bound`（impact 末速上限 + 锚点差 ≤0.25m）。
- `repair_order_extend_then_move_then_infeasible`。
- `repair_rate_and_reject_rate_within_budget`（200 seed，硬门 ≤5%；先断言
  `candidates>0`、`attempted_repairs>0`）。
- `repair_denominator_nonzero_guard`。
- `full_match_same_team_spacing_ge_2m` 复跑（S3b 10Hz 已作为硬门；S5b 只防回归）。

**必恢复（S4.1 遗留，不得静默删）**：`engine/src/lib.rs` 的
`tackle_stream_participants_not_overlapping` 在 S4 最终流上红（seed1 subject/carrier
端点间距 **0.0194m < 0.027m**；独立构建的 base S4 同红 ⇒ S4 事件端点几何，非 S4.1
引入）。S4.1 已 `#[ignore = "S4 事件端点间距；S5b 可达性/修复迁移（不得静默删）"]`。
S5b 必须按**可达性/修复机制**恢复该门并去掉 ignore：tackle 0.5s 的参与者端点位移
须经可达性/修复结算到 ≥0.027m，不得删除测试或放宽 0.027m 判据。证据见
`notes/s4.1-predictive-separation-prereg.md` §7.9/§7.10。

**预期红**：`p53_*` 整场、L1 事件体量、golden；修复若改变接球点/扑救点会改事件几何。

**验收**
```bash
cd engine && cargo test --lib p53_
cd engine && cargo test --test realism l2_cross_event_invariants
```

**回滚点**：S4 绿 commit；若影响 impact 不可行率超 5%，停止定位，不得放宽 0.25。

### S6 — save 语义（save_t/P_end）与几何否决

**改动**
- `Event` 增加 `save_x/save_y/save_t` 可选字段；`to_json` 输出；仅 `result="saved"` 的 shot 携带。
- 射门发射：
  - 保持 `x2/y2` 为门线投影（L2 `realism.rs:580-590` 不变）；
  - **save_t 求解已定（审阅 M6）**：球路参数化 `P(u)=shooter+u·(goal_line−shooter)`，
    `t(u)=t0+u·flight_goal`；在 `u∈[0,1]` 上按固定 **1ms 时间网格**（步长
    `SIM_DT/100=0.001s`）扫描 `reachable(gk_pos, gk_vel, P(u), t(u)−t0, Impact)`，
    取第一个可达点 `u_hi` 与前一不可达点 `u_lo`，在该区间做固定 **20 次二分**；
    `save_t=t(u*)`，保留 1e-6s 精度（**不 snap 到 0.1**）。固定次数、零 RNG、可复现；
    `save_x/save_y` = 门将在 `save_t` 的连续积分位置。若 owner 将来要求解析解，另立设计；
    C1a 不把该选择留成待定。
  - 调度/`Highlight.t_end := save_t`；`P_end=ceil(save_t/SIM_DT)·SIM_DT`；
  - `speed` 保持原射门速度 [22,30)；`x2/y2` 不参与 `P_end`。
- 调度器：
  - `save_t` **不切 beat 段**；`P_end` 是段边界（finalize 事件边界）；
  - `[save_t,P_end]`：门将零速保持在 `save_x/save_y`、球停在扑救点、**不发事件/不做 decision**；
  - `P_end` 提交 save-caught/transition；`x2/y2` 不再产生第二个终点；
  - 不得出现由门线外推的额外边界（如 save_t=1.03 时不得在 1.08 切段）。
- 几何否决：
  - 仅对原结果 saved 且球路固定（`x2/y2` 在门线目标内）的 shot；
  - 不可达且修复失败 ⇒ 改 result=goal；**off_target 一律不改**；
  - 记录三分母：全部 shot / 原 save / 尝试修复的 save；逐 seed 计数；
  - 否决率 >2% 原 save ⇒ 停止并另立概率标定 change（design D9.1）。

**测试**
- `save_fields_only_on_saved` / `save_t_not_grid_snapped`（1.03 保持 1.03）。
- `save_p_end_hold_no_event_no_decision`（save_t=1.03 ⇒ P_end=1.1；1.03–1.1 无事件/decision）。
- `save_t_143_p_end_15_same_decision`（R9-M1：save_t=1.43 ⇒ P_end=1.5，恰与 decision
  同刻；先 finalize/提交 save-caught，再执行 1.5 的 live decision，顺序不得倒）。
- `save_no_second_endpoint_from_x2`（不得在 1.08 切段/发 beat）。
- `save_state_commits_at_p_end`（1.1 才切 controlled/transition）。
- `save_veto_only_saved_not_off_target`。
- `save_veto_rate_three_denominators`（200 seed；硬门 ≤2% 原 save；先断言
  `all_shots>0`、`original_saves>0`、`attempted_repairs>0`，分母为 0 必须失败/报
  `no_saved_candidates`，不得 0/0 绿）。
- `save_t_fixed_scan_bisection_is_deterministic`：同输入两次求值逐位相同；1ms 网格+
  20 次二分；非网格样例 `save_t` 不落在 0.1 倍数。
- `l2_saved_x2_goal_line_unchanged`（realism 既有断言保持绿）。

**预期红**：`p6_*` saved/corner/goal-kick、golden、L1 射门结果分布。若否决率超 2%，停止。

**回滚点**：S5b 绿 commit；几何否决可单独 revert（save 字段/保持期仍保留）。

### S7 — 四态/稀疏/首锚点/快照/协议

**改动**
- 显式 `DriveState { Controlled{carrier,mode}, Loose, Highlight, Restart }`（或 `Dead` 归 Restart），
  从现有 Option 派生；加互斥 `assert`/单测。状态键至少含：球权、carrier id、
  `controlled↔loose`、mode（dribble/hold）、重开、`save-caught` epoch（design D5.1）。
- `last_emit: Option<EmitState>`：保存状态键 + 已发锚点；`last_emitted` 保留写兼容但不再作判据。
- 发射规则：
  - controlled：该段 carrier 位移 > `ε_move=1e-3m` 发 `main`；进入 controlled 首段即使零位移也发；
  - loose：球位移 > ε 发 `ball`；进入 loose 首段即使零位移也发；
  - restart：首个准备段发静止 `ball`；其后稳定可省；
  - highlight：禁 `main`/`ball`；事件本身=首锚点；高亮结束后的首个 controlled/loose 段强制发；
  - 失效事件（pass/shot/tackle/out/whistle/foul）递增 epoch；movers-only beat 不失效。
- `movers`：位移 > `ε_move` 才发；参与者 `action:"highlight"`；稳定静止段省略；
  但被分离推动者若位移 >ε 仍需 mover（保持 viewer/状态连续）。
- `beat.dt`：`Event.dt: Option<f64>`，只有 beat 输出；`{:.3}`；`beat_event(t,dt,...)`。
  终场末段 `0<dt≤0.2`；非终场只允许 0.1/0.2；重开准备判定段无 beat。
- 快照：`observe_state` 移到 scheduler 的 D 边界、`process_boundary_events` + `decision` 之后、
  积分之前；`frozen` 仅作活跃高亮参与者**标签**，不再表示冻结。
  p16 迁移（**审阅 M2 补齐**）：条数仍 `ceil(DUR/DECISION_DT)-1`；首 t=0.5；位置断言改为对
  同 t `beat.from` 或上段 `to`；`frozen` 去掉「位置冻结」语义断言。**同时修改
  `p16_spatial_features.rs:415-428`**：5Hz beat 不再都落在 2Hz 快照轴上——对 `t∈D` 的 beat
  断言快照存在且 `from` 对齐；对非 D 的 beat 断言它落在两条相邻快照之间、**无快照**，
  不得沿用「每条 beat 的 t 必须在快照轴上」的旧断言（那会必红）。
- 终场：去掉旧排空循环/重复 beat 去重；`t≥dur` 不产 beat；末段短 dt；同一 dur 链式 finalize
  只保留一个终态（C1a live 版；完整计划缓存归 C1b）。**审阅 M5**：删除
  `while st.highlight.is_some()` 会破 `p15_compaction_boundary_is_actually_registered`
  （`lib.rs:8280-8329` 要求排空循环前 `note_event_stream_compaction`/`suspend...`）。
  迁移方式二选一并写进 PR：① 保留 `fn finalize_terminal_at_dur()`，在 `match_events` 内
  按其等价顺序登记边界/暂停绑定/恢复；② 同批改 p15 源扫描到新的终场函数结构，
  但必须继续守「边界在 finalize 前登记、暂停/恢复成对」。不得只删循环不改测试。

**测试**
- `drive_state_exclusive_invariant`（整场 22 人/球）。
- `first_anchor_controlled_zero_displacement`、`first_anchor_loose_zero`、
  `first_anchor_restart_static_ball`、`first_anchor_save_caught`。
- `highlight_start_event_is_anchor_no_main_ball`；`after_highlight_first_controlled_forces_main`。
- `sparse_stable_segment_omits_main_ball`；`movers_epsilon_1e-3`。
- `beat_dt_non_terminal_only_01_02`；`terminal_short_dt`；`restart_decision_no_beat`。
- `snapshot_at_decision_equals_beat_from`（p16 迁移）；`p124_intent_tick_aligned` 仍绿。
- **`p16_beat_axis_allow_non_decision`**：t∈D 的 beat 有快照；0.7/0.9/1.1 等 5Hz beat
  无快照且落在相邻快照之间；不得要求所有 beat t 在快照轴上。
- `p15_compaction_boundary_is_actually_registered` 迁移绿（终场 finalize 结构变更后仍守
  边界登记与暂停/恢复顺序）。
- `seek_after_highlight_does_not_fall_back_to_old_main`（由 S8a 的 viewer 最小兼容覆盖；
  C1a 引擎侧只要求首锚点属性绿，不再记待定）。

**预期红**：`p16`（位置对 `to` 的断言 + `:415-428` 的 beat 轴断言）、`p124`（tick_ms 常量）、
`p15`（golden/字节一致 + 排空循环源扫描）、viewer protocol/interpretation 测试、golden。
**本切片必须把 p16/p124 与 p15 迁移绿**；golden 留 S8b。

**验收**
```bash
cd engine && cargo test --test p16_spatial_features
cd engine && cargo test --test p124_intent_observations
cd engine && cargo test --test realism l2_beat_gap_allowed_set_is_exact
```

**回滚点**：S6 绿 commit。

### S8a — viewer 最小兼容（必须早于 benchmark 重基线）

**目标（审阅 M4）**：benchmark 的引擎采样经 `viewer/game.js`（`tools/benchmark-engine.mjs:63-67`
的 `createGame` + `sampleEngineFrames`），viewer 若仍按 0.5s/旧 seek，S8b 重生成的
`engine` 段是错的。本切片只做**最小协议兼容**，不做视觉风格/全量 section 5。

**改动**
- `viewer/config.js`：`tickSeconds` → `beatSeconds=0.2`/`tackleSeconds=0.5`/
  `highlightSeconds=0.5`（tasks 5.1）。
- `viewer/interpretation.js:304` 用 `e.dt` 铺段；`:350` tackle 用 `tackleSeconds`；
  `buildTimeline` 缺 `dt` 直接报错，无 legacy（tasks 5.4；D6.1）。
- `viewer/game.js:416` `currentCarrier()` 向后扫描最近 main，遇失效事件停止（D6.2）。
- `viewer/derive-audit-features.js:122-130` 改读 `beat.dt`（tasks 5.12）。
- 同步测试 `viewer/interpretation.test.js:163` 改为 `DECISION_DT`/`BEAT_DT`；
  `index.html`/import `?v=` bump（CLAUDE.md §4）。

**测试/证据**
- `node --test viewer/interpretation.test.js viewer/game.test.js`；
- 引擎 5min 流可被 `createGame` + `sampleEngineFrames` 按 0.2s 采样；
- `currentCarrier` 稀疏 main 测试；缺 dt 报错；tackle 0.5s 跨 3 段；
- 不要求轨迹/contact-sheet（视觉门在 S9a）。

**回滚点**：S7 绿 commit；随后 S9a 5min 视觉门，Go 后 S8b benchmark 重基线才可开始。

### S9a — 5min 视觉门（S8a 后、S8b 全量前；D13 #4）

**改动/产出**
- 用 S8a 的 viewer 产出 1 seed×5min 回放 + trajectory/contact-sheet
  （开放/转换/长传/禁区/松散球/死球）；**用户先看**并给 Go/No-Go。
- 本切片不跑 L1 200/benchmark 重基线（S8b 才做）；engine 机制冻结。
- No-Go：停止、分支留档，S8b 不得开始；不得用 24 窗/L1 指标替代视觉门。

**测试/证据**：视觉产物路径、用户结论、`player_overlap` findings=0、
saved shot 段内采样（`save_t` 在段中不闪回门线）。

**回滚点**：S8a 绿 commit；No-Go 即停。

### S8b — golden v12 / L1 / ratchet / benchmark / 性能（S9a Go 后）

**改动**
- **前置**：S8a 绿 + S9a 视觉门 Go；否则不得开始全量/重基线。
- `MODEL_VERSION 11→12`；`golden_dir(12)` `engine/tests/realism.rs:1580-1595`；
  新建 `engine/tests/golden-v12/`；在**已提交、干净工作树**上用 `ACCEPT_GOLDEN=1` 生成
  （design D7.3；tasks 4.5）。
- `engineFingerprint` 覆盖 `lib.rs` + `motion.rs` + wasm：
  `tools/benchmark-baseline.mjs:89-98` 改为有序组合哈希；`benchmark-baseline.test.mjs:193-246`
  同步；基线 JSON 记录 `motion.rs` 哈希与 source commit。
- p17a/p18/p16/p124/p17b 的 `ENGINE_SOURCES` 加 `motion.rs`；
  `p17a_behavior_chain_baseline.rs:1978` 的覆盖性守卫必须绿。
- benchmark 重基线：**完整下载 20 场 SkillCorner tracking + 转换 + 全量重生成**
  （owner 已决，§5.5）；**必须在本切片之前先完成 S8a/S9a**，否则 viewer 采样口径错误；
  不得 engine-only/手改 JSON。
- D13 #4：S9a 先由用户看 **1 seed×5min 视觉门**；Go 后 S8b 才铺全量 L1/benchmark/基线，
  之后 S9b 再判 Go/No-Go 并铺全量 viewer 5.x。
- L1/ratchet/性能：
  - `node tools/ratchet.mjs diff`（`notes/ratchet-before.json`；退化 exit 1）；
  - **L1 gate 401–600（200 场 release）、留出 201–320**（owner 已决）；按
    `notes/l1-bands.md` §7/§9 判；已有红过预注册非恶化门；留出不参与调参；
  - `wasm` 90min simulate ≤10s；L1 ≤2× v11（`notes/phase0-perf-smoke.md:52-64,79,96`）；
  - JSON/viewer 成本报告。

**测试/证据**
- `gm_canary_seeds` 全绿（v12），旧 v11 目录保留；
- `l1_*` 输出 gate 401–600 逐条读数与红/绿；`l1_holdout_201_320` 报告非恶化/新增破带；
  新增破带清单（硬失败）；
- ratchet diff 输出；benchmark 哨兵绿；
- 性能墙钟与 wasm 读数；JSON 字节/加载/seek/RSS。

**预期红**：S7 之前所有 golden 都红；S8b accept 后绿。benchmark 在重基线前必红
（这是哨兵设计）；S8a 之前跑 benchmark 一律视为无效，不得落盘。
**回滚点**：S7 绿 commit；golden v12 可单独 revert（但 MODEL_VERSION 必须同 revert）。

### S9b — Go/No-Go + 全量 viewer section 5（S8b 后）

> D13 #8：S8b 出全量后，用户看 5min 回放 + 24 窗 + L1 非恶化，显式判 Go/No-Go；
> Go 后才铺全量 viewer 5.x。S9a 已做视觉门，本切片不重复最小兼容。

**改动**
- 汇总 5min 回放 + 24 窗指标 + L1 非恶化，交用户判 Go/No-Go；No-Go = 停止、分支留档。
- Go 后落地全量 section 5 剩余项（5.2 逐点归属、5.6–5.13 演绎/seek/扑救/缓存版本等）。
- saved shot 段内采样断言（R9-L1）；`player_overlap` findings=0。

**测试**：viewer 单测 + `viewer-match`/seek + 用户签字 Go/No-Go。
**回滚点**：No-Go 停止留档；不得提前铺全量。

---

## 3. 关键实现决策

### 3.1 米制与归一化边界

**已定（审阅 H1 修复）**：物理权威只有米制；`st.pos`/`st.ball_pos` 降为**发射/兼容缓存**，
不得参与 planner 或决策几何。design D4.1（`design.md:395-405`）要求内部全米制，
不允许「决策层继续读归一化、只有运动层用米」。

- 唯一物理量：`pos_m/vel_mps/accel` 全米制；`PITCH_LENGTH_M=105`、`PITCH_WIDTH_M=68`
  （`engine/src/lib.rs:277-278`）。
- 目标/模式：`Target { pos_m }`、`v_des_mps`、`mode_cap_mps` 全米制；
  `plan_carrier_target`/`plan_mover_targets` 输出米制目标。现有
  `formation_target`/`close_down`/`chase`/`corner_setup_target` 若仍返回归一化，
  只允许在 planner 入口用**唯一换算** `norm_to_m(x,y)=(x*105,y*68)` 转米制；
  换算之后所有距离、预算、分离、到达判定都在米制，不得把归一化目标喂 `dist_norm`。
- 决策层几何（`nearest_*`、`close_down`、`pass_risk`、射门距离/分桶、同队间距）
  在 S2c 同步迁移到 `pos_m` + `distance_m`；`formation_target` 改读 `pos_m/ball_m`。
  `dist_norm` 只允许用于非物理归一化（坐标合法性/显示），不得用于物理距离；
  加源码/调用点守卫（如禁止 planner 函数体出现 `dist_norm`/`norm_step`）。
- **A1 单向桥（审阅 High A；已定，复审修订）**：S2a/S2c 在**每个 decision 边界**和
  **planner 入口**（`plan_carrier_target`/`plan_mover_targets` 开头）执行
  `sync_pos_m_from_pos()`：`pos_m = st.pos*(105,68)` 且
  `ball_m = st.ball_pos*(105,68)`，只读快照供 planner/几何使用；该桥**不供运动层/发射**，
  也绝不反向写 `st.pos`/`st.ball_pos`。只靠 decision 边界 sync 不够（tick 内 planner 可能
  先跑）。S3b 改为 `st.pos ← m_to_norm(motion.pos_m)`、
  `st.ball_pos ← m_to_norm(ball_motion.pos_m)` 的 motion 权威路径后**删除桥及两类调用**；
  最终代码零桥引用（源码守卫 `zero_pos_m_bridge_references` 同时检查 `pos_m`/`ball_m`）。
  不选 A2（把 S2c 移到 S3b 后），因为会让米制迁移与 10Hz 混在同一窗口，无法归因。
- 发射边界：`m_to_norm(pos_m)=(x/105,y/68)` 只在 `to_json`/beat/main/ball/mover/
  `save_x/y`/事件锚点转换时调用；`pos_m` clamp `[0,105]×[0,68]`。边界法向速度清零后
  **重做总预算**（D4.4 第 8 步）。
- 换算测试（守护 H1）：`norm_to_m_roundtrip`（往返 ≤1e-12）、
  `planner_targets_are_metric`（`Target.pos_m` 的单位/量级断言）、
  `formation_target_metric_input`（同一 lineup/ball 下米制与换算值一致）、
  `no_normalized_physics_in_planner`（源码扫描：planner/integrator 不出现
  `dist_norm`/`norm_step`）。`st.pos` 只允许在发射/旧测试/JSON 路径出现。

### 3.2 `MotionState` 如何挂到 `MatchState`

- `motion: [MotionState;22]`，`MatchState::new` 由 lineup 归一化坐标 × (105,68) 初始化
  （`lib.rs:2824-2872`）。S2a/S2c 期间另有 `pos_m` 单向桥快照（A1），S3b 后由 motion
  直接供 `st.pos`，桥删除。
- `ball_motion: BallMotion`：不复用球员 `MotionState` 的 heading/turn 约束；字段
  `pos_m/vel_mps/mode::{Attached(carrier), Flight{path}, Loose, Static, Dead}`。
  controlled 时 ball 位置 ≡ carrier 位置（`carrier_from`/ball 由 main 驱动）；
  highlight 时由事件路径驱动；loose 时独立滚动；restart 时 Static；dead kickoff 用 Flight。
- 门将：id 0/21 同样一条 `MotionState`，`mode=Keeper`，`v_cap=GK_SPEED_MS=3.0`
  （`:670`）；不再有「门将本 tick 不动」的特殊冻结，扑救/回位都走积分器。
- carrier：`mode=Carrier`，target 由 `plan_carrier_target` 产生；ball attached；
  分离仍作用于 carrier（D4.5）；`carrier_from` 在动作起点由 carrier 位置派生。
- `last_emitted`：保留字段（viewer 不读、引擎无读），继续写以减小 diff；新的发射状态存
  `last_emit: Option<EmitState>`，不要复用 `last_emitted` 做稀疏判据。

### 3.3 决策拍目标如何保持、子步零 RNG

- `plan_carrier_target`/`plan_mover_targets` 只在 D 边界调用；RNG 消费点与 v11 一一对应
  （`carrier_move` 的 `next_u64` 次数、B 层、事件 emit 的 RNG 顺序都不变）。
- `targets` 在一次 decision 内固定；每个 decision 开始时先全清 `None`，excluded/旧
  carrier/罚下保持 `None`；10Hz 子步只做 D4.4 的确定体积分。
- 事件参与者的目标覆盖也只在事件发射边界写入，`t_end` 前保持。
- **高亮期例外（H2）**：高亮持续跨过 decision 边界时，每个 D 仍执行
  `refresh_highlight_targets_at_decision(st)`（零 RNG、只改 target/mode；不评估机会、
  不发事件）。`live_lookahead` 必须在相同 D 调用同一函数；不允许“前视只复制一次目标”
  （那会让 `t_end>0.5s` 的 pass/shot 锚点与实跑分叉）。
- 子步零 RNG 的机器守卫：给 `SeededRng` 加 `#[cfg(test)] fn state()`；集成测试断言
  `integrate_substeps`、`live_lookahead`、`separate_*`、`reachable` 前后状态相同。
  生产路径不应为此加字段/分支。
- 禁止「目标每子步重算」——那会把微抖直接变成方向抖（D4.3）。

### 3.4 live scheduler 的段边界生成

- 用**整数 decisecond** 时钟，起点 `sim=5`（t=0.5；D2.3）。
  `B={5+2k}`、`D={5+5m}`；`E` = 已发射/待 finalize 事件的 decisecond 边界
  （`P_end=ceil(t_end*10)`）。
- 每轮 `s` 取 `min(next_B, next_D, next_E, dur)`；`dt=s_next-s`；非终场 `dt∈{1,2}`；
  终场 `dt=dur-s`（`0<dt≤0.2`）。（数值单位 decisecond。）
- 顺序严格 A/B/C/D（design D2.2）：边界事件/decision → 快照 → 积分/取缓存 → 发 beat；
  C1a 无计划缓存，D 恒为 live 积分。
- 同刻：非 beat 事件先，beat 最后（spec delta `:7-36`）。
- 死球窗口可跳过名义边界；若相邻已发 beat gap 将 >2.0s，发静态 `ball` 锚点。
- 重开准备判定段（从 finalize 进入 `restart_prep` 的边界）不产 beat；其后每段产。
- 终场：最后一个边界 ≤dur；`t≥dur` 不产 beat；C1a 的 live finalize 在 `dur` 完成，
  链式终态只保留一个；完整 `cp_end`/计划交还归 C1b。
- 事件密集时 `E` 把 0.2 段切成 0.1；不得产生非终场任意短 dt（D2.3/spec `:46-52`）。

### 3.5 `beat.dt` 发射

- `Event.dt: Option<f64>`（或 `beat_dt`）；`Default=None`；只有 `EventType::Beat` 输出。
- `beat_event(t, dt, main, ball, movers)`；`to_json` beat 分支输出 `"dt":{:.3}`。
- `dt` 是**段长**（时序），不是运动矢量；不加 `vx/vy/heading`（D11 #3）。
- 非终场只允许 0.1/0.2；终场 `0<dt≤0.2`；`dt=0`/负值/0.4 一律实现错误。
- 测试：每条 beat `t+dt` == 下一段边界；`l2_beat_gap` 按路径/边界类型派生（D7.2）。

### 3.6 稀疏 main/ball 与首锚点

- `DriveState` 四态派生 + 互斥断言；`EmitState { key, t, main_pos, ball_pos }`；
  `last_emit_key`。
- 状态键：球权、carrier id、`controlled↔loose`、mode（dribble/hold）、重开 kind、
  `save-caught` epoch；事件失效（pass/shot/tackle/out/whistle/foul）递增 epoch。
- 发射：
  - `controlled`：位移 >1e-3m 或 key 变化 ⇒ `main`；
  - `loose`：位移 >1e-3m 或 key 变化 ⇒ `ball`；
  - `restart`：首准备段 ⇒ 静止 `ball`；稳定段可省；
  - `highlight`：禁 `main`/`ball`；事件=首锚点；结束后首段强制。
- `movers` 同阈值；稳定段可省但被分离推动者若 >ε 必须出现，否则 viewer 位置断裂。
- 跨表示切换（main↔movers）端点一致；`st.pos` = mover 端点 = 事件锚点（容差内）。
- viewer 不是本切片的依赖：引擎先保证状态键/首锚点正确；viewer seek 由 S8a 接，
  视觉/全量由 S9a/S9b 接。

### 3.7 高亮参与者与 finalize 网格

- 发射前用 `live_lookahead`（§3.3）算参与者/球端点；事件字段写**最终计划点**：
  - pass 接球者：`receiver_x/y`=t_start 位置；`x2/y2`=t_end 积分位置（含分离）；
    `speed=dist/(t_end-t)` 并守 [10,25)；
  - 拦截者：`at`/`interceptor` 端点=积分结果；
  - shot：`keeper_x/y`=射门瞬间；`save_x/y`=门将 t_end 位置（S6）；`x2/y2`=门线投影；
  - tackle：`subject_end/carrier_end`=分离后积分结果；
  - 重开：发球者位置=积分位置（目标固定点在 `REACH_TOL_M` 内）。
- finalize 边界：`P_end=ceil(t_end/SIM_DT)·SIM_DT`（实现用 decisecond 整数）；事件 `t`=该
  边界；内部锚点仍真实 `t_end` 的 `anchor`。**`st.pos` 只由上一网格状态整 SIM_DT 步
  推进到 `P_end`**（D2.2），绝不用 `anchor` 部分步写 `st.pos`；部分步只用于
  `reachable()` 与 `anchor`。断言：
  `v_end ≤ REACH_TOL_M/dt_rem`（`dt_rem=P_end−t_end>0`），从而
  `|anchor−st.pos|≤REACH_TOL_M`；settle 另要求 ≤0.05m；`REACH_TOL_M` 保持 0.25，
  `mode_cap` 仍上界但锚点对账可更紧；达不到就修复/`highlight_infeasible`。不投影/不瞬移。
- 参与者每段正常进 movers（`action:"highlight"`，位移 >ε）；`frozen` 仅观察标签。
- `highlight_frozen_segs` 的显示线退役；`frozen_mask` 不再用于参与者。
- 若 finalize 时链式产生新高亮/重开：同刻事件先，beat 描述其后段；重开判定段不产 beat。

### 3.8 三层分离如何落到现有 `separate_same_team_m`

- 层 1（目标）：保留 `compute_mover_candidates:4255-4270` 的目标 repulsion；carrier 不参与。
- 层 2（预测）：在 `integrate_substeps` 之前，对同队 pair 用当前 `pos_m/vel_mps` 与
  `targets` 计算 `horizon` 内最近距离；调整 `v_des`；修正计入 D4.4 第 5 步预算。
- 层 3（投影）：**S2b 只插桩；S5a 才启用硬预算**。S5a 复用
  `separate_same_team_m_metric` 的端点/扫掠结果作为候选修正，把 `Δpos/dt` 加到 `vel`，
  再做总预算；超预算缩减修正（≤3 次）；仍不可行 ⇒ `constraint_infeasible`。旧函数的
  `budget = SAME_TEAM_MIN_DIST_M*3`（`:6628`）不再是“每拍可推 6.6m”的许可；sweep
  （`:6763-6764`）与 rescue（`:6683-6709`）只能在预算内作防御网，且每次触发都计数
  （`separation_sweep_trigger`/`separation_rescue_trigger`）。
  C1a 的常规路径必须由层 2 保证；S5a 的 20-seed `separation_projection_trigger=0` 才放行；
  S3b 的 10Hz 实际调度复跑同一硬预算。
  **接口**：米制核心输入 `pos_m/starts_m`，阈值仍 `SAME_TEAM_MIN_DIST_M`，现有归一化函数
  变薄包装以保住 p53 纯函数测试；运动层**不得**用 `dist_norm` 当物理距离。
  量级：`A_MAX=8, dt=0.1` ⇒ 每子步速度修正 ≤0.8 m/s，对应位置修正 ≤0.08 m；
  这解释了为什么投影层必须罕见（tasks 3.21 的 G2-Q3 预算）。
- A/B：A 先；20 seed 投影 0 次是硬门；B（≤2.2m/0.1s + `separation_push`）只在预注册后启用。
- 跨队不约束（spec scenario）；tackle 双方跨队间距仍由既有结算契约守。

### 3.9 `reachable()` 用真实 T

- `n=floor(T/SIM_DT)` 整步 + `dt_rem` 部分步；**不得 ceil**。
- `ArriveMode::Settle`：`|pos_end−end|≤REACH_TOL_M` 且 `v_end≤REACH_SPEED_TOL`；
  `Impact`：位置可达且 `v_end∈[0,mode_cap]`，不要求停。
- 参与者使用 `PRECISION_ARRIVE_RADIUS_M=0.25`；普通球员 `ARRIVE_RADIUS_M=1.0`。
- 修复顺序：延长时间（≤`T_MAX`，守 pass 速度带）→ 移动落点/扑救点/接触点 → 失败
  `highlight_infeasible`。
- 纯函数、零 RNG、可单测；修复/拒绝计数逐事件类型/逐 seed。

### 3.10 `save_t/P_end`

- `save_t` 是门将可达集与球路最早交点的**物理时刻**（可非 0.1 网格）；实现固定为
  **1ms 时间网格扫描（`SIM_DT/100`）+ 首个可达/前一不可达区间 20 次二分**，零 RNG、
  不 snap 到 0.1；`save_x/save_y` 是门将在 `save_t` 的连续积分位置；`x2/y2` 仍是同速度
  门线外推（L2）。该算法由 `save_t_fixed_scan_bisection_is_deterministic` 守护。
- `P_end=ceil(save_t/SIM_DT)·SIM_DT`；调度 `t_end=save_t`；状态在 `P_end` 提交；
  `save_t` 不切 beat 段；`[save_t,P_end]` 门将零速保持、球停在扑救点、无事件/decision。
- 不允许 `x2/y2` 产生第二终点/额外段边界；viewer 用 save 字段，不闪回门线。
- 几何否决只在原 saved 且固定球路内；off_target 不改；三分母 + ≤2% 原 save。

### 3.11 常量审计与测试同步

- 一次全仓 `rg "TICK_SECONDS|0\.95\s*\*\s*TICK|ticks_per_sec"`；S1 必须清到 0（或显式别名 +
  同批断言），不得只改 `lib.rs`。必改文件含 `p17a/report.rs:243`、
  `p17b/report.rs:124/1222-1229`、`p17b/evidence.rs:400`、
  `p17b_diagnosis_report.rs:1535-1547`、`tools/visual-review/render-ablation.mjs:593,645`。
- 所有计时器只在 decision 边界推进；子步不得调用 `tick()`/衰减计时器。
- `tick_filling_flight` = `0.95*BEAT_DT`；tackle 高亮 = `DECISION_DT`；save 用真实秒；
  finalize 用 0.1 网格。
- v1 常量**钉死**：`A0=6.4`、`S0=9.8`、`a_brake=6.4`、`V_EPS=1e-3`、`MAX_TURN_RATE=4.0`、
  `V_MAX=9.5`、`A_MAX=8.0`；单测 `v1_constants_are_pinned`。
- 单测钉死 `S0≥V_MAX`、A_MAX 预算（S5a 的 sweep/rescue/投影路径）、低速大转向裁剪有界
  （θ_err<π/2）、到达半径、分离预算。

### 3.12 observation 快照

- 采样点：`s∈D`、`process_boundary_events(s)` 与 `decision(s)` 之后、下一段积分之前；
  记录边界状态（=上段 to = 下段 from）。
- `expected_ticks = ceil(DUR/DECISION_DT)-1` 不变；首 t=0.5；终场排空不采样。
- p16 改为对同 t `beat.from`（或上段 `to`）；p124 同拍对齐不变。
- **p16 `:415-428` 的 beat 轴断言必须迁移**：5Hz beat 不再都在 2Hz 快照轴上；只对 t∈D
  的 beat 断言快照存在/对齐，非 D beat 断言落在相邻快照之间且无快照。
- `frozen` 改为活跃高亮参与者标签；删除「位置被冻结」语义断言；保留非空/少数拍门。

---

## 4. 测试策略（先红后绿）

### 4.1 定向测试清单

| ID | 测试（建议名） | 层 | 先红证明/变异 | 性质 |
|---|---|---|---|---|
| M1 | `s0_ge_vmax` / `v1_constants_are_pinned` | motion | 删断言/改 A0 或 S0 ⇒ 红 | 硬门 |
| M2 | `numeric_example_v1` | motion | 用线性化 0.696 代替精确 0.7079 ⇒ 红 | 硬门 |
| M3 | `low_speed_turn_clip_bounded` | motion | 去掉 budget ⇒ 超 0.8 ⇒ 红；θ_err 必须 ∈(0,π/2) 且 turn_allowed（否则走反向制动的 a_brake·dt） | 硬门 |
| H1 | `stream_fingerprint_equals_s1` / `pos_m_bridge_fresh_at_planner_entry` / `ball_m_bridge_matches_ball_pos_after_decision` / `no_normalized_physics_in_planner` / `zero_pos_m_bridge_references` | S2a/S2c/S3b | S2a 与 S1 流不同、planner 入口 pos/ball 陈旧/反向写、S2c 仍读 st.pos、S3b 仍留桥 ⇒ 红 | 硬门 |
| M4 | `boundary_reset_rebudget` | motion | 清零后不重查 ⇒ 红 | 硬门 |
| M5 | `reachable_real_T_0475` | motion | 改 ceil ⇒ 0.475 假绿 ⇒ 红 | 硬门 |
| M6 | `reachable_settle_impact` | motion | 统一 v_end≤0.5 ⇒ impact 误判 ⇒ 红 | 硬门 |
| M7 | `zero_rng_substep` | motion/scheduler | 在积分里抽一次 RNG ⇒ 状态变 ⇒ 红 | 硬门 |
| T1 | `boundary_table_0_1s` | scheduler | `next_boundary` 恒 0.2 ⇒ 0.9/1.0 段红 | 硬门 |
| T2 | `terminal_short_dt` | scheduler | 末段用 0.2/丢 dur ⇒ 红 | 硬门 |
| T3 | `restart_decision_no_beat` | scheduler | 发一条 beat ⇒ 红 | 硬门 |
| T4 | `dead_ball_gap_le_2s` | scheduler | 跳过 >2s ⇒ 红 | 硬门 |
| T5 | `beat_dt_matches_next` | protocol | 手写 dt=0.2 ⇒ 0.1 红色 | 硬门 |
| T6 | `terminal_no_beats_after_dur` | scheduler | 排空拍未删 ⇒ 红 | 硬门 |
| C1 | `from_to_continuity_property` | scheduler | 任一段 to 被改 ⇒ 红 | 硬门 |
| C2 | `finalize_first_grid_ge_t_end` | finalize | floor/snap 到 1.0 ⇒ 1.03 测试红 | 硬门 |
| C3 | `highlight_endpoint_equals_lookahead_anchor` | finalize | 事件锚点仍用 lead point ⇒ 容差外 ⇒ 红 | 硬门 |
| H2 | `long_highlight_lookahead_matches_runtime` / `refresh_input_closure_is_pure` | highlight | 前视省略 D 目标刷新/冻结目标/读闭包外状态 ⇒ 长高亮终点分叉 ⇒ 红 | 硬门 |
| H3 | `impact_end_speed_cap_and_anchor_bound` / `finalize_full_steps_only_no_partial_pos` | finalize | impact 末速超 `REACH_TOL_M/dt_rem` 仍放行、用 anchor 部分步写 st.pos、或锚点 snap 到网格 ⇒ 红 | 硬门 |
| S1 | `first_anchor_controlled_zero` | sparse | 去掉强制标志 ⇒ 零位移段无 main ⇒ 红 | 硬门 |
| S2 | `first_anchor_loose_zero` | sparse | 同上 ball | 硬门 |
| S3 | `first_anchor_restart_static_ball` | sparse | 省略首准备段 ball ⇒ 红 | 硬门 |
| S4 | `first_anchor_save_caught` | sparse | 高亮后回旧 main ⇒ 红 | 硬门 |
| S5 | `highlight_no_main_ball` | sparse | 高亮期发 main/ball ⇒ 红 | 硬门 |
| S6 | `participants_in_movers_highlight` | sparse | 排除参与者 ⇒ 红 | 硬门 |
| S7 | `movers_epsilon_1e-3` | sparse | 用 2m dead-zone ⇒ 红 | 硬门 |
| R1 | `separation_prediction_horizon_075` | separation | 只看 0.1s ⇒ 对穿测试红 | 硬门 |
| R2 | `projection_budget_enforced_hard` | separation（S5a） | 保留 6.6m 预算或 S2b 前启用阻断 ⇒ 红 | 硬门 |
| R3 | `projection_trigger_zero_20seed` | separation | 层 2 不生效 ⇒ 触发 >0 ⇒ 停 | 硬门/停止 |
| R4 | `repair_rate_reject_rate_le_5pct` | reachability | 关修复 ⇒ 拒绝超 5%；先断言分母>0（0/0 必须失败） | 硬门 |
| H4 | S2b `separation_instrumentation_counts`/`_does_not_change_stream`；S5a `separation_budget_all_paths`/`projection_budget_enforced_hard` | separation | S2b 改行为/阻断 ⇒ 红；S5a 保留 6.6m/sweep/rescue 无预算 ⇒ 超 A_MAX ⇒ 红；S3b 实际 10Hz 未继承预算 ⇒ 红 | 硬门（S5a/S3b） |
| V1 | `save_t_not_grid` | save | snap 到 0.1 ⇒ 红 | 硬门 |
| V2 | `save_p_end_hold_no_event_decision` | save | 在 save_t 切段/发事件 ⇒ 红 | 硬门 |
| V3 | `save_no_second_endpoint` | save | 用 x2/y2 推终点 ⇒ 1.08 边界 ⇒ 红 | 硬门 |
| V4 | `save_veto_only_saved` | save | off_target 被改 ⇒ 红 | 硬门 |
| V5 | `save_veto_rate_le_2pct` | save | 200 seed；超 2% 停；先断言 `original_saves>0`/`attempted_repairs>0`，0/0 必须失败 | 硬门 |
| P1 | `p16_snapshot_matches_beat_from` | observation | 仍对 beat.to ⇒ 红 | 硬门 |
| P2 | `p124_intent_tick_aligned` | observation | 通道错位 ⇒ 红 | 硬门 |
| P3 | `p16_beat_axis_allow_non_decision` | observation | 沿用 `:415-428`「每条 beat 都在快照轴」⇒ 5Hz 必红 | 硬门 |
| P4 | `p15_compaction_boundary_is_actually_registered` | observation | 删排空循环未迁移边界登记/暂停 ⇒ 红 | 硬门 |
| G1 | `gm_canary_seeds` | golden | v12 未重基线 ⇒ 红（预期） | 硬门 |
| L1 | `l1_*` | L1 | 新破带/旧红恶化 ⇒ 红 | 硬门 |
| B1 | benchmark sentinel | tooling | 行为变未重基线 ⇒ 红 | 硬门 |
| PERF | L1 ≤2× / wasm ≤10s | perf | 超限 ⇒ 停 | 硬门 |

**报告/预算测试**
- `clip_rate_report`（裁剪率仅报告）
- `accel_tail_beat_and_substep`（beat 口径软目标；子步仅对照）
- `json_volume_budget`（3×/5×；超限先优化）
- `repair_reject_per_seed`、`save_veto_three_denominators`
- `path_efficiency_loop`、`low_speed_turn_jitter`、`residual_drift`、`ball_static`
- viewer 加载/seek/帧耗时、5min/90min 回放。

### 4.2 迁移与重基线顺序

1. S1 迁移所有 `TICK_SECONDS` 引用（src/tests/tools/viewer 同步测试），golden 不动。
2. **S2a 纯抽取**：p32 拦截 roll 记账/RNG 顺序应直接绿；决策几何仍归一化，
   与**前一切片 S1** 的事件流逐字节相同（v11 golden 只在 S2a 前成立）。
3. **S3a 顺序收口**：tackle 的 beat/tackle 同 t 顺序改为事件先/beat 后（D2.3），
   相关 golden/L2 `same_t_order` 预期红；只对账 multiset，不重基线。
4. **S2b 插桩**：只计数/报告，流不变；S2c 米制迁移：p31 决策几何米制化，golden/L1
   行为变化预期红，记录 S2b→S2c 流哈希清单，**不 accept**。
5. S3b/S3c 更新 L2 beat 门为路径/边界类型派生；**不 accept golden**。
6. S5a 在 S3b 前启用分离硬预算并迁移 p53 分离断言；S4 迁移 `p53`/`p6` 高亮/事件字段；
   S5b 迁移可达性/修复与 impact 末速上限。
7. p31 源扫描锚（`fn tick`/`carrier_move`/排空循环，`lib.rs:8281,12443,12861`）
   与 liveness/action deadline 计时域必须与 S2a/S3a/S7 同批迁移。
8. S7 迁移 p16（条数/首 t/对 `beat.from`/frozen 标签 + **`:415-428` beat 轴**）
   与 p124（tick_ms）；同时迁移 p15 排空循环源扫描（`:8280-8329`）。
9. S8a viewer 最小兼容先绿 → **S9a 5min 视觉门 Go** → S8b `MODEL_VERSION=12` +
   `golden-v12`；同批把 p17a/p18/p16/p124/p17b 的 `ENGINE_SOURCES` 加 `motion.rs`；
   benchmark 重基线；跑 L1/ratchet/perf → S9b Go/No-Go + 全量 viewer 5.x。
10. p15/p17a/p17b/p18/p16/p124 产物门按 CLAUDE.md §3 用 `P*_SOURCE_COMMIT=$H` 显式重跑；
    工作树必须干净。

---

## 5. 最大风险与未知

### 5.1 现有 `tick()` 隐含「一拍=0.5s」的假设（最高风险）

- `match_events` 每次 `tick` 后 `t+=TICK_SECONDS`（`:3339-3369`）；所有状态推进/计时器
  都在 `tick` 顶部按拍衰减（`:3498-3512`）。
- 运动步长/抖动：`carrier_move:3671,3689`、`compute_mover_candidates:4305`、
  `advance_loose:5936,5949,5952`、`advance_restart_prep:5655`、`advance_dead_ball:6380`。
- 高亮 `t_end=t+TICK_SECONDS`（tackle `:5083`）；填拍 `0.95*TICK`（`:3646`）；
  `highlight_frozen_segs` 的 `t_rem` 也按 `TICK` 分档（`:7037-7038,7056`）。
- 27 处 `beat_event` 散落在 emit/finalize/advance 内部；不集中就会产生重复/漏段。
- 源码扫描测试把 `fn tick(`/`carrier_move`/排空循环当结构锚（`:12443,12861,8281`）。
- 缓解：S1 常量审计 → S2a 纯目标抽取 → S3a 收口循环+beat 发射点（顺序调整预期红）→
  S2b 分离插桩 → S2c 米制迁移 → **S5a 预测分离+硬预算** → S3b/S3c 分状态切换 →
  S4 → S5b 可达性/修复；每步用流哈希证明「纯重构」或明确记录预期 red。
  **不要让 5Hz 第一刀直接改全部状态**；S2b 不阻断，硬预算在 S5a（S3b 前）。

### 5.2 事件几何与 `t_end` 如何改（次高风险）

- 当前 `x2/y2` 在 emit 时由 lead point/门线/接触点直接算出（pass `:4645-4650`、
  shot `:4750-4758`、tackle `:5083`），finalize 只是写回（`:5186-5189`）。C1a 要求
  「事件锚点=连续积分结果」，必须前视积分 + 分离；这会改变事件几何、速度带、
  接球点/扑救点，甚至事件计数（D5.3 M6）。
- pass 的 `speed` 要按最终落点重算且仍在 [10,25)；若分离/修复把落点推远，可能出带。
  需要在修复顺序里把「不把 pass 速度推出 L2 带」作为约束（D5.4）。
- 链式事件（PassCaught→Shot、ShotOffTarget→GoalKick、出界→Corner/ThrowIn）在 finalize
  同刻产生新高亮；scheduler 必须保证同刻事件先、beat 后，且只发一条 beat。
- 死球/重开/门球路径目前内部直接发 beat（`:5595,5667,5678,6324` 等），必须收口。
- 缓解：S5a 先做分离硬预算，S4 做端点，S5b 做可达性/修复；每类事件一条
  `endpoint==integrated` 测试；
  若某类无法在 C1a 内落地，标记并按「候选拒绝」处理，不得先写锚点。

### 5.3 `last_emitted` / viewer 兼容

- `last_emitted` 生产段只写不读（`lib.rs:2672` + 22 处写）；viewer 从 beat 重建。
- viewer 的段长仍由 `tickSeconds=0.5` 固定（`viewer/config.js:47`、
  `viewer/interpretation.js:304`）；5Hz beat 会被拉成 2.5× 长；`currentCarrier()` 只看当前
  beat（`viewer/game.js:416`），稀疏 main 后会丢 carrier；`derive-audit-features` 也用
  `tickSeconds`（`:122-130`）。benchmark 的引擎采样经过 viewer（`benchmark-engine.mjs:65,78`），
  因此 viewer 不兼容时 benchmark 数字不可信。
- seek/高亮结束「不得跳回旧 main」是 design D6.2 的属性测试；C1a 引擎侧先保证首锚点，
  viewer 回扫放在 **S8a**（最小兼容），**必须先于 S8b 的 benchmark 重基线**。
  视觉门本身在 **S9a**（D13 #4 用户先看 1 seed×5min），在 S8b 全量之前。
- **owner 已决：S8a 是 C1a 必需前置**，不是可选外部优化；没有它，S8b 的 `engine` 段
  来自错误采样，S9a 视觉门也无法执行。C1a 验收包含 S8a。
- 缓解：S7 引擎先发正确状态键/首锚点；S8a 最小改 `beatSeconds`/`dt`/currentCarrier；
  测试 `viewer/interpretation.test.js:163` 与 seek 属性同批迁移；S9a/S9b 只做视觉/全量 5.x。

### 5.4 benchmark 哨兵对行为变化的硬失败

- `tools/benchmark-baseline.test.mjs:193-246`：源码哈希变 → 构建 wasm 重算引擎指标；
  指标不一致 → `assert.fail`。C1a 必然改行为，因此在 S8b 重基线前该测试必红；
  **S8a 未绿前不得跑 S8b 重基线**（采样经 viewer game，`benchmark-engine.mjs:63-67`）。
- `engineFingerprints` 只哈希 `lib.rs`（`:89-98`），不覆盖 `motion.rs`；C1a 必须扩展，
  否则 motion 单独改动不会触发哨兵（tasks 6.5/D7.3）。
- 重基线需要 `viewer/engine.wasm`；缺 wasm 时测试直接 fail（`:218-221`）。
- 合规重生成见 §5.5。

### 5.5 SkillCorner 数据与 benchmark 重基线（owner 已决：完整下载）

**事实（本工作树）**
- `viewer/data/` 只有 `real-game-1.json`、`real-game-2.json` 与 `benchmark-baseline.json`；
  没有 `skillcorner-*.json` 帧序列。
- `.scratch/tracking-data/skillcorner/opendata-master/data/matches/` 有 **20 个 `*_match.json`**
  （约 105MB），但 `find ... -name '*_tracking.json' | wc -l = 0`——原始 tracking 文件不在。
- `tools/benchmark-baseline.mjs:295-312` 对每个数据集要求帧序列；SkillCorner 是
  `primary: true`（`:55-62`），缺帧会抛 `MISSING_REAL_HINT`；缺 wasm 也抛错。因此
  `node tools/benchmark-baseline.mjs` 在当前树**无法完成**。
- design D7.4（`design.md:990-996`）要求数据身份/可用；**owner 已决：完整下载并重生成**，
  不走 engine-only。

**已决方案（owner 2026-12-05）**
- S8b 前置：`node tools/fetch-tracking-data.mjs --dataset skillcorner-opendata` 拉 20 场
  tracking（CLAUDE.md §5：实体走 `media.githubusercontent.com`，并发 6 路可续）；
  `node tools/convert-skillcorner-to-frames.mjs --match ... --out viewer/data/skillcorner-<id>.json`；
  Metrica 两场已具备；然后 `node tools/benchmark-baseline.mjs` **全量**重生成。
- 数据身份/授权/离线可用按 D7.4 记录（MIT、源 URL、字节/哈希、20 场清单），落盘 evidence。
- **不采用 engine-only / 只改版本号或哈希**；基线必须来自全量真实帧 + 当前 committed wasm。
  若下载/转换失败，S8b 停止，不得用局部重生成绕过。
- 方案 C（让哨兵跳过/放宽）违反 tasks 6.5 与 D7.3，不得采用。

### 5.6 L1 / ratchet / Phase 0 边界（owner 已决）

- **L1 门 seed 401–600，留出 201–320**（owner 2026-12-05）。S8b 必须按此报告：
  gate 用 401–600 的 200 场；留出 201–320 只判非恶化/新增破带，不参与调参。
- L1 已有 3 红（S3 箱内 goal、H2 主队进球、L3-2 射正率；`notes/l1-bands.md` §7），
  且 S6/S12/L3-3 是真实拟合带的 dump 红。C1a 改运动几何必然改变射门/抢断/传球体量与分布；
  没有 2.9 的预注册非恶化边界，就无法区分「旧红未恶化」与「新增破带」。
- 角球带已重锚 `[6.68,13.86]`/单场 ≤26（Phase 0 2.1）；不得回退。
- ratchet diff 可能因形状指标变化报退化；需按 D7.1 判断是优化还是退化，不得改基线掩盖。
- 缓解：S8b 前完成 2.9；L1 401–600/201–320 逐 seed 配对输出；任何新增破带停止定位。

### 5.7 save 否决与分离 A 的经验性

- save 否决 ≤2% 原 save、修复/拒绝 ≤5%、投影触发 20 seed 0 次都是**经验门**；
  实现正确也可能超预算。按 design D1.2/D9.1/D13 #10，超预算 = 停止并定位，
  不得静默放宽可达性/分离判据。因此这些条目**不能承诺一次完成**（见 §7）。

### 5.8 其他

- **源指纹清单**：新增 `motion.rs` 会让 `p17a_behavior_chain_baseline.rs:1978` 覆盖性守卫红；
  p18/p16/p124/p17b 的 `ENGINE_SOURCES` 必须同批加；否则产物「同源」证据失效。
- **p15 字节一致**：`simulate_with_behavior_observations` 与 `simulate` 必须共享同一
  scheduler/emit；recorder 不得参与决策（`p15_recorder_stays_out_of_the_decision_path`）。
- **性能**：L1 ≤2× v11、wasm 90min ≤10s；5× 子步 + 22 人前视/分离可能超；只允许保真度
  不变的优化（目标缓存/邻居表/预分配/只查可能冲突 pair）。
- **浮点/时间**：用整数 decisecond 避免 `t+=0.1` 累积；事件序列化 3 位小数；
  跨平台 wasm/native 事件流不保证逐位相同（`notes/phase0-perf-smoke.md:114`），
  性能读数不替代 `cargo test`。
- **MODEL_VERSION/golden**：S8b 前不要 bump；否则所有 golden 立刻红且掩盖其他信号。
- **viewer 缓存版本**：改 viewer JS/HTML 必须 bump `?v=`（CLAUDE.md §4）。
- **C1b 边界**：C1a 不做 `CommittedPlan`/`cp_commit`/`cp_end`/`plan_divergence`；
  若实现中发现必须引入全状态计划缓存，停止并回到 design D1.3。

---

## 6. 给开发 agent 的交接格式

### 6.1 通用约定

每个 brief 可直接复制到开发 agent 的任务说明。通用禁止项（除非该 brief 明确允许）：

- 禁止改 `openspec/changes/p1-motion-integration/{tasks.md,design.md,specs/**}` 或其他 notes；
- 禁止改概率常量（射门/抢断/犯规/传球成功率/出界通道）与 decision 拍 RNG 消费顺序；
- 禁止在子步/前视/分离中掷骰；禁止新增随机；
- 禁止「先写事件锚点，再让分离推位置」；
- 禁止静默放宽 `A0/a_lat/A_MAX/REACH_TOL/S0` 或 L1 带；
- 禁止在 dirty tree 上 `ACCEPT_GOLDEN=1`；禁止手改 benchmark baseline JSON；
- 禁止保留 v11 双流/双调度（C1a 最终必须单路径）；
- 任何超预算/不可行必须写 `constraint_infeasible`/`highlight_infeasible` 并报告，不得 clamp 掩盖。

### 6.2 S0 brief（motion 纯模块）

```text
目标：新建 engine/src/motion.rs，实现 MotionState、D4.4 单步运动学、预算裁剪、
       精确到达/可达性（真实 T）、0.1s grid_ceil；v1 常量钉死 A0=6.4/S0=9.8/a_brake=6.4；
       本切片不接入 tick，行为零变化。
允许改：engine/src/motion.rs（新）、engine/src/lib.rs 仅 `mod motion;`。
验收：cd engine && cargo test --lib motion::
证据：测试列表 + numeric_example_v1 的精确 |Δv|、v1_constants_are_pinned、
       低速大转向裁剪值（θ_err∈(0,π/2) 且 turn_allowed）、reachable T=0.475 反例；
       git diff --stat 只含 motion.rs/lib.rs 两文件。
禁止：改 tick/golden/realism/事件流；在模块里读 MatchState/Event；用 ceil 做可达性；
       用线性化 0.696 代替精确 0.7079；把 θ_err>π/2 的反向制动当裁剪用例。
回滚：删除 motion.rs 与 mod 行。
```

### 6.3 S1 brief（常量 + 纯调度边界）

```text
目标：拆 SIM_DT=0.1/DECISION_DT=0.5/BEAT_DT=0.2；清掉 TICK_SECONDS 引用；
       实现纯 next_boundary，覆盖 D2.3 的 0–1s 表/终场短 dt/死球 gap/重开判定段例外；
       本切片行为零变化（仍 2Hz beat）。
允许改：engine/src/lib.rs、engine/src/motion.rs、engine/tests/{realism,p16_spatial_features,
       p124_intent_observations,p17b_diagnosis_report}.rs、engine/tests/{p16,p124}/report.rs、
       engine/tests/p17a/report.rs、engine/tests/p17b/{report,evidence}.rs、
       tools/visual-review/render-ablation.mjs、viewer/interpretation.test.js（仅源同步正则）、
       notes/c1a-slice-streams.json（新增，切片流指纹）。
验收：cd engine && cargo test；node --test viewer/interpretation.test.js；
       rg -n "TICK_SECONDS" engine/src engine/tests tools/visual-review 逐条核对：
       代码行引用=0（只允许注释/文档/字符串；或显式别名只命中定义行+同批断言）。
证据：next_boundary 的 t/dt 表；所有 TICK 引用清单；golden 未变。
禁止：改 beat cadence（本切片仍 0.5）；accept golden；bump MODEL_VERSION；
       只改 lib.rs 留下测试旧常量。
回滚：revert 本 commit（S0 绿点）。
```

### 6.4 S2a brief（纯抽取：target planner + 旧适配器）

```text
目标：把 carrier_move/compute_mover_candidates 的“目标计算”抽成 plan_*（RNG 顺序不变），
       保留旧步进适配器；新增归一化 Target/targets 字段与未接线 integrate_substeps；
       **A1：在 decision 边界 + planner 入口建立单向桥 `pos_m = st.pos*(105,68)` 且
       `ball_m = st.ball_pos*(105,68)`**，本切片不供 planner 用；不迁移米制，
       决策层继续 dist_norm。**`st.targets` 每 decision 先全清 None**，
       excluded/旧 carrier/罚下保持 None。
允许改：engine/src/lib.rs（MatchState/carrier_move/compute_mover_candidates/beat_movers/
       decision 边界）、engine/src/motion.rs、engine/src/rng.rs（仅 #[cfg(test)] state）。
验收：cd engine && cargo test --lib motion::target；
       cd engine && cargo test --lib stream_fingerprint_equals_s1
证据：与 S1 事件流逐字节相同；target 10 子步不变且每 decision 先清空；
       积分前后 RNG 相同；100 点新旧适配器端点逐位；
       decision 边界与 planner 入口的 pos/ball 桥值 == st.pos/st.ball_pos*(105,68) 且只读。
禁止：改 movers/main 事件字段；改 dead-zone/速度公式；在积分里调用 RNG；
       在本切片做米制迁移/改 formation_target/nearest_* 物理口径；桥反向写 st.pos；
       重基线 golden。
回滚：S1 绿点。
```

### 6.5 S3a brief（scheduler 骨架 + beat 发射收口）

```text
目标：把 match_events 主循环收口为 scheduler 骨架（仍 2Hz beat、旧快照点）；
       **把 27 处 beat_event 收口为 pending_beat + emit_segment 单一发射点**；
       按对账表统一 flush 在边界事件后，tackle 的 beat/tackle 同 t 顺序会改为
       事件先/beat 后（D2.3），其余路径顺序不变。
允许改：engine/src/lib.rs（match_events/tick/beat_event/所有 emit_*/finalize）、
       engine/src/motion.rs、notes/c1a-slice-streams.json（slice=s3a）。
验收：cd engine && cargo test --test realism l2_；cd engine && cargo test --lib scheduler_
证据：事件/beat 多重集与 S2a 相同；同 t order 事件先/beat 后（tackle 有变化并记录）；
       每边界恰一条 beat；finalize+decision 同边界按字段合并（main/ball 后写者为准、
       movers 按 id 后写覆盖）；A1 边界 sync 保留且 planner 入口仍按需 sync
       （`pos_m_bridge_fresh_at_planner_entry`）；生产段 beat_event 调用只剩
       emit_segment/定义；p16/p124 仍绿。
禁止：改 beat 频率/积分器/事件内容；改快照点；保留 emit 内部重复 beat；
       同一边界 flush 两条 beat/拼接 movers 重复 id；用 tackle 顺序变化重基线掩盖其他差异；
       accept golden。
回滚：S2a 绿点。
```

### 6.6 S2b brief（分离插桩，只计数）

```text
目标：在预测层就位前不改分离行为；只记录端点/sweep/rescue 次数、超 A_MAX·dt 的
       修正次数/最大超出量、separation_push 候选；不裁剪、不置 constraint_infeasible。
允许改：engine/src/lib.rs（separate_same_team_m/sweep_pair_lateral/rescue/commit 调用）、
       engine/src/motion.rs、engine/tests 的分离计数测试。
验收：cd engine && cargo test --lib separation_instrumentation；
       cd engine && cargo test --lib stream_fingerprint_equals_s3a
证据：三类计数 >0；观测口径 5m/0.5s（5>4）计数>0；硬口径 0.2m/0.1s（0.2>0.08）
       只作插桩测试、不阻断；同一 0.2/0.1 在观测口径下不计数；与 S3a 流逐字节相同。
禁止：裁剪/置 infeasible/改 6.6m/改 sweep/rescue 几何；把本切片当硬预算；
       调大 A_MAX/降低 2.2m。
回滚：S3a 绿点；硬预算/不可行在 S5a。
```

### 6.7 S2c brief（米制决策迁移，独立行为窗口）

```text
目标：S2a 仍是归一化 dist_norm；本切片把 planner/决策几何迁到米制（Target.pos_m、
       formation_target/nearest_*/pass_risk/射门距离/同队间距），st.pos 仅发射缓存；
       归一化目标只在 planner 入口 norm_to_m 换算；**A1 桥**在每个 decision 边界把
       pos_m=st.pos*(105,68) 且 ball_m=st.ball_pos*(105,68) 单向刷新，planner 读桥后值；
       最终代码不留双路径。
允许改：engine/src/lib.rs（planner/决策几何/formation_target/nearest_*/shot/pass risk）、
       engine/src/motion.rs、engine/tests 的 p31/p53 迁移。
验收：cd engine && cargo test --lib motion::metric；cd engine && cargo test --lib p31_；
       cd engine && cargo test --lib p53_；记录但不 accept gm_canary_seeds（预期红）。
证据：norm_to_m 往返；planner 目标全米制；无 dist_norm/norm_step 物理判定；
       planner 每 decision 读到新鲜 pos_m/ball_m 桥值；S2b→S2c 逐 seed 流哈希/事件计数变化清单。
禁止：保留归一化物理双路径/运行时 switch；桥反向写 st.pos/在非 decision 边界刷新；
       accept golden；把变化解释成插桩错误；同时改 cadence/5Hz（留 S3b）。
回滚：S2b 绿点。
```

### 6.8 S5a brief（预测分离 + 硬预算，10Hz 前置）

```text
目标：在 S3b 之前落地分离预测层+硬预算，使 10Hz 一开就带 A_MAX 预算；
       三路径（端点/sweep/rescue）超预算缩减 ≤3 次/置 constraint_infeasible 并计数；
       20-seed 投影触发 0 次（harness；S3b 实际 scheduler 复跑）。
允许改：engine/src/lib.rs（separate_same_team_m_metric/sweep/rescue/commit 调用）、
       engine/src/motion.rs、engine/tests 的 p53/分离断言。
验收：cd engine && cargo test --lib separation_；cargo test --lib projection_
证据：三路径经 `motion::apply_separation_correction` 判 |Δv|≤A_MAX·dt（等价
       |Δpos|≤A_MAX·SIM_DT²）；0.2/0.1 硬超（0.2>0.08）；不得用 S2b 决策拍
       |Δpos|>A_MAX·DECISION_DT 计数当 20-seed 门；投影触发=0；S3b 可继承预算；
       2Hz infeasible 逐 seed 只报告，不在 S5a 判门。
禁止：保留 6.6m/无预算推移；S2b 本切片前阻断；放宽 A_MAX/A0/a_lat/2.2m；
       B 分支未预注册即启用。
回滚：S2c 绿点；S3b 不得在 S5a 未绿时开始。
```

### 6.9 S3b brief（开放比赛 5Hz/10Hz）

```text
目标：开放比赛启用 S=B∪D 段边界与 10Hz 子步；每段一条 beat + beat.dt；
       所有走 compute_mover_candidates 的状态都删除 dead-zone 冻结，改用 1m 到达半径/
       制动；子步零 RNG；**S3b 一开 10Hz 就继承 S5a 硬预算**，逐子步断言
       |Δv_total|≤A_MAX·SIM_DT；**A1：删除 `sync_pos_m_from_pos` 桥（pos_m/ball_m 两路）
       及两类调用（decision 边界 + planner 入口），motion 成为 pos/ball 权威**。
允许改：engine/src/lib.rs（scheduler/tick/beat_event/carrier_move/compute_mover_candidates/
       beat_movers/emit_beat_with_main）、engine/src/motion.rs、engine/tests/realism.rs
       的 L2 beat 门。
验收：cd engine && cargo test --test realism l2_beat_gap_allowed_set_is_exact；
       cd engine && cargo test --lib scheduler_；
       cargo test --lib substep_budget_never_exceeds_amax
证据：0–1s dt 表；每条 beat t+dt=下一边界；开放比赛 10Hz 逐子步 ≤A_MAX·dt 且
       constraint_infeasible 计数/量；20-seed 投影触发=0；五类状态无 dead-zone 冻结；
       同 seed 每 decision RNG 状态与 S2c 相同；零桥引用且 st.pos/st.ball_pos =
       m_to_norm(motion.pos_m/ball_motion.pos_m)；golden/benchmark 预期红清单。
禁止：改 decision cadence（仍 2Hz）；在子步调用 tick/计时器；保留 dead-zone；
       只改开放比赛而让门将/重开/松球/死球继续冻结；留无预算路径；保留 A1 桥；
       **在本切片跑/判 p53 全状态 `<2.0m` 硬门**（高亮/重开仍 2Hz，必红；留 S3c）；
       本切片 accept golden 或改 L1 带。
回滚：S5a 绿点。
```

### 6.10 S3c brief（全状态连续积分）

```text
目标：highlight/loose/restart_prep/dead_ball 都按 10Hz 连续积分/滚动；每段一条 beat；
       审计 S3a 收口后不再有内部 beat_event；事件先于同刻 beat；重开判定段不产 beat。
允许改：engine/src/lib.rs（tick/advance_*/emit_*/finalize_highlight/beat_event）、
       engine/src/motion.rs、engine/tests 的 p6/p53/p15 迁移。
验收：cd engine && cargo test --test realism l2_；cd engine && cargo test --lib p6_；
       cd engine && cargo test --test p16_spatial_features；cd engine && cargo test --lib p53_
证据：highlight 连续、loose 状态转移只在 0.1 网格、3s 死球相邻 beat gap≤2.0、
       finalize 首个 ≥t_end 网格、终场短 dt；生产段 beat_event 调用只剩 emit_segment/定义；
       **全状态 p53 硬门绿**（`below_2_0==0 && worst>=2.0m`，高亮/松散球/重开/死球都 10Hz 后）。
禁止：在 emit/finalize 内再发 beat；高亮期发 main/ball；用位置投影算 finalize；
       在本切片前跑/判 p53 全状态门；本切片 accept golden。
回滚：S3b 绿点。
```

### 6.11 S4 brief（高亮锚点 + 参与者 movers）

```text
目标：事件发射前用 live_lookahead（参与者前视 + 分离，零 RNG）算终点；
       前视复制声明的纯输入闭包（possession/carrier/transition/loose/restart_prep/
       dead_ball、冷却、targets/mode/sent_off/motion/ball path/ticks），在每个 decision
       边界复现零 RNG 的 refresh_highlight_targets_at_decision；事件锚点=真实 t_end 的
       连续积分结果；参与者每段进 movers(action=highlight)；删除 frozen 显示线用途；
       st.pos 只按整 SIM_DT 步推进，部分步只做 reachable/锚点对账。
允许改：engine/src/lib.rs（Highlight/emit_pass*/emit_shot/emit_tackle/finalize_highlight/
       beat_movers/highlight_frozen_segs/refresh）、engine/src/motion.rs、
       engine/tests 的 p53/p6 迁移。
验收：cd engine && cargo test --test realism l2_；cd engine && cargo test --lib p53_；
       cd engine && cargo test --lib p6_
证据：长高亮（t_end>0.5s）前视与实跑差≤REACH_TOL_M；st.pos=整步积分；
       impact 末速受 v_end≤REACH_TOL_M/dt_rem 约束、锚点差 ≤0.25m；
       settle 额外位移≤0.05m；高亮期无 main/ball；参与者 action=highlight。
禁止：前视省略 D 目标刷新/冻结全体目标；先写锚点再推；lookahead 掷骰/读 decision 机会；
       保留 frozen 显示线；把 x2/y2 建立在不含分离的 lead point 上。
回滚：S3c 绿点。
```

### 6.12 S5b brief（可达性/修复 + impact 末速上限）

```text
目标：reachable 用真实 T；settle/impact 两分；impact 末速额外上限
       v_end≤REACH_TOL_M/dt_rem（dt_rem>0），保证锚点差≤0.25m；
       确定性修复顺序（延长→改落点→infeasible）；不重复做分离预算（S5a 已完成）。
允许改：engine/src/lib.rs（emit_*/reachable 接线/finalize）、engine/src/motion.rs、
       engine/tests 的 p53/realism L2/L1 断言。
验收：cd engine && cargo test --lib p53_；cd engine && cargo test --test realism l2_
证据：T=0.475 反例；impact 末速上限与锚点差≤0.25m；修复/拒绝率逐事件/逐 seed
       （≤5%，分母>0）；不可行样本以 highlight_infeasible 报告。
禁止：ceil 可达性；impact 超上限仍放行或放宽 0.25；放宽 A_MAX/A0/a_lat/2.2m；
       在分母为 0 时让比率测试空转；静默推端点/clamp 掩盖。
回滚：S4 绿点；影响不可行率超 5% 时停止并报告，不进 S6。
```

### 6.13 S6 brief（save 语义 + 几何否决）

```text
目标：saved shot 增 save_x/save_y/save_t；调度 t_end=save_t；
       save_t 用固定 1ms 扫描 + 20 次二分（零 RNG，非网格，不待定）；
       P_end=ceil(save_t/0.1)*0.1 提交状态；save_t→P_end 零速保持、无事件/decision；
       x2/y2 仅门线投影；几何否决只在原 saved 固定球路，off_target 不改，否决≤2%。
允许改：engine/src/lib.rs（Event/emit_shot_highlight/finalize_highlight/scheduler/L2 相关）、
       engine/src/motion.rs、engine/tests/realism.rs 的 shot 断言、p6 saved 迁移。
验收：cd engine && cargo test --test realism l2_；cd engine && cargo test --lib p6_；
       200-seed 三分母统计（全部 shot / 原 save / 尝试修复的 save；分母>0 守卫）。
证据：save_t=1.03 非网格；P_end=1.1；1.03–1.1 无事件/decision；无 1.08 额外边界；
       1ms+20 次二分确定性；saved x2 仍在门线；否决率≤2%；off_target 无 save 字段。
禁止：snap save_t 到 0.1；用 x2/y2 推第二个终点；在保持期发事件/decision；
       把 off_target 改 goal；把 speed 改成 dist/save_t；0/0 比率空转。
回滚：S5b 绿点；否决可单独 revert，字段/保持期保留。
```

### 6.14 S7 brief（四态/稀疏/首锚点/快照/协议）

```text
目标：DriveState 四态互斥；状态键/失效 epoch；稀疏 main/ball + 新状态首段强制；
       参与者 movers；beat.dt；快照移到 D 边界、p16 对 beat.from、p124 同拍；
       **p16 `:415-428` beat 轴迁移**；**p15 排空循环源扫描迁移**；
       终场无 t≥dur beat、末段短 dt、链式终态去重。
允许改：engine/src/lib.rs（MatchState/Event/beat_event/emit_*/scheduler/snapshot/终场）、
       engine/tests/{p16_spatial_features,p124_intent_observations,realism}.rs、
       engine/src/lib.rs 内 p15 源扫描所在测试、viewer/protocol.js 仅当同步 dt 校验。
验收：cd engine && cargo test --test p16_spatial_features；
       cd engine && cargo test --test p124_intent_observations；
       cd engine && cargo test --test realism l2_beat_gap_allowed_set_is_exact；
       cargo test p15_compaction_boundary_is_actually_registered
证据：四态互斥整场；三类首锚点（controlled/loose/restart/save-caught）零位移也发；
       高亮期无 main/ball；快照位置==beat.from；非 D beat 无快照且落在相邻快照之间；
       p124 逐拍 t 相同；dt 非终场=0.1/0.2；终场 finalize 边界登记/暂停顺序仍守。
禁止：per-segment 发 main/ball；高亮期发锚点；快照仍采窗口末态；
       要求每条 beat 都在 2Hz 快照轴上；缺 dt 回退 legacy；只删排空循环不改 p15。
回滚：S6 绿点。
```

### 6.15 S8a brief（viewer 最小兼容，先于 benchmark）

```text
目标：viewer 能按 beat.dt 播放、稀疏 main/ball 下 currentCarrier/seek 正确；
       只做最小协议兼容，不做视觉风格/全量 5.x。必须先于 S8b benchmark 重基线。
允许改：viewer/config.js、viewer/interpretation.js、viewer/game.js、
       viewer/derive-audit-features.js、viewer/index.html、对应 *.test.js。
验收：node --test viewer/interpretation.test.js viewer/game.test.js
       viewer/tracking-player.test.js（数据缺失自动跳过）；
       引擎 5min 流可被 createGame + sampleEngineFrames 按 0.2s 采样。
证据：tackle 0.5s 跨 3 段；缺 dt 报错；稀疏 currentCarrier；sampleEngineFrames 帧数正确。
禁止：legacyBeatSeconds/旧五段式/旧序 tackle 回溯；靠 0.5s 门槛碰巧关 T1；
       合成事件直线替代 mover；忘 bump ?v=；在此切片做视觉验收。
回滚：S7 绿点；S9a 视觉门在本切片绿后进行，S8b 全量必须等 S9a Go。
```

### 6.16 S9a brief（5min 视觉门，先于 S8b 全量）

```text
目标：S8a 后先出 1 seed×5min 回放 + trajectory/contact-sheet（开放/转换/长传/禁区/
       松散球/死球）交用户看；No-Go 立即停止，不付 S8b 全量成本。
允许改：viewer 的视觉/回放脚本、视觉产物；engine 机制冻结；不做全量 section 5。
验收：用户先看 5min 回放/轨迹图并给 Go/No-Go；player_overlap findings=0；
       不要求 L1 200/benchmark 重基线（S8b 才做）。
证据：视觉产物路径；用户结论；saved shot 段内采样（save_t 在段中不闪回门线）。
禁止：在视觉门之前跑 S8b 全量/重基线；提前铺全量 5.x；用指标替代视觉门；
       No-Go 后继续合并。
回滚：若视觉门 No-Go，按 D13 #8 停止、分支留档；S8b 不得开始。
```

### 6.17 S8b brief（golden/L1/benchmark/perf，视觉门 Go 后）

```text
目标：MODEL_VERSION=12 + golden-v12（干净树 ACCEPT_GOLDEN=1）；engineFingerprint 覆盖
       lib.rs+motion.rs+wasm；p17a/p18/p16/p124/p17b 源清单加 motion.rs；
       **完整下载 20 场 SkillCorner tracking + 转换 + 全量重生成 benchmark**（owner 已决，
       不 engine-only）；L1 gate 401–600 / 留出 201–320；ratchet/性能硬门。
允许改：engine/src/lib.rs（仅版本）、engine/tests/realism.rs（golden_dir）、
       engine/tests/{p17a/report,p18_behavior_gates,p16/report,p124/report,p17b/report}.rs、
       tools/benchmark-baseline*.mjs、engine/tests/golden-v12/**、notes 证据文件。
验收：前置：S8a 绿 + S9a 视觉门 Go；
       node tools/fetch-tracking-data.mjs --dataset skillcorner-opendata；20 场 convert；
       H=$(git rev-parse HEAD)（已提交、干净树）；
       cd engine && ACCEPT_GOLDEN=1 cargo test --test realism gm_canary_seeds；
       cd engine && cargo test；
       node --test tools/benchmark-baseline.test.mjs；
       node tools/ratchet.mjs diff ...；L1 401–600（200 场 release）+ 201–320 留出；wasm 90min。
证据：golden v12 10 seed 摘要/哈希；旧目录保留；fingerprint 三文件；
       L1 401–600 逐条红/绿、201–320 非恶化；ratchet diff；benchmark 全量重生成哨兵输出；
       L1 墙钟≤2×、wasm≤10s。
禁止：视觉门未 Go/ S8a 未绿时跑全量；放宽 L1 带/角球带；dirty tree accept；
       手改 baseline JSON；跳过 benchmark 哨兵；为性能删 22 人/移验证到 nightly 掩盖。
回滚：S9a 绿点；golden v12 可单独 revert（MODEL_VERSION 同 revert）。
```

### 6.18 S9b brief（Go/No-Go + 全量 viewer section 5）

```text
目标：S8b 出全量后，交用户 5min 回放 + 24 窗指标 + L1 非恶化，显式 Go/No-Go；
       Go 后才铺全量 section 5 剩余项（5.2、5.6–5.13）。
允许改：viewer 剩余 section 5 项、index.html/import 版本；engine 不再改机制。
验收：Go/No-Go 记录；24 窗与 L1 非恶化；player_overlap findings=0。
证据：用户结论；全量 viewer 测试；saved shot 段内采样。
禁止：No-Go 后继续合并/铺全量；用指标替代用户判断；忘 bump ?v=。
回滚：No-Go 停止留档。
```

---

## 7. 无法在 C1a 一次完成的条目 / 需 owner 决策

1. **3.21 分离预算 A 的「20 seed 投影触发 0 次」**：经验门；预测层可能无法在 0.75s 视野内
   拦住所有对穿。触发即按 tasks 3.21 停止，是否切 B 需 owner 预注册决策，C1a 不能自行放宽。
2. **3.12/3.18/3.22 的 save 否决 ≤2% 与三分母**：实现可完成，但「不超 2%」只能由 200 场 L1
   读数判定；超限即停止并另立概率标定 change，不能承诺一次通过。
3. **3.9/3.10/3.14 的视觉/seek 验收**：引擎侧状态键/首锚点可完成；**owner 已决：
   viewer 最小兼容是 C1a 前置**（S8a），视觉验收在 **S9a**（S8b 全量之前）。
   不再有「只批引擎」的可选分支。
4. **4.5/6.5 golden + benchmark 重基线**：**owner 已决：完整下载 20 场 SkillCorner
   tracking + 转换 + 全量重生成**，不走 engine-only。数据身份/授权按 §5.5 落盘。
   **顺序固定：S8a viewer 最小兼容 → S9a 5min 视觉门 Go → S8b benchmark/全量 → S9b
   Go/No-Go**；不得颠倒。
5. **L1 非恶化门**：**owner 已决 L1 gate 401–600、留出 201–320**。Phase 0 2.9 的逐指标
   边界仍需落盘；没有它只能报新增破带/非恶化读数，不能声称完整非恶化门通过。
6. **3.6/3.7 的调度/事件几何**：按 S2a（纯抽取）→ S3a（收口/顺序）→ S2b（插桩）→
   S2c（米制）→ **S5a（预测分离+硬预算）** → S3b/S3c → S4 → S5b（可达性/修复）
   多次提交；一次大改会把「纯重构」与「行为变化」混在一起，无法用流哈希定位。
7. **性能硬门（L1 ≤2×、wasm ≤10s）**：5× 子步 + 22 人前视/分离可能超；只能优化或停止，
   不能一次保证。
8. **`save_t` 求解**：已定，不再是待定项——S6 使用固定 1ms 时间网格扫描 + 20 次二分，
   零 RNG、不 snap 到 0.1；`save_t` 非网格样例由 `save_t_fixed_scan_bisection_is_deterministic`
   守护。若 owner 要求解析闭式，需另立设计，但不阻塞 C1a。
9. **球的运动表示**：已定——球用独立 `BallMotion`（`pos_m/vel_mps/mode`，无 heading/turn
   约束），不复用球员 `MotionState`；球员/门将/carrier 用 `MotionState`。不得把球的 heading
   当球员转向约束。
10. **`constraint_infeasible` 的表示**：已定——`MatchState` 内部计数器/`Vec`（带
    step/pair/量）+ 测试/报告暴露，**不进事件流**；若将来要协议可见，另立字段与协议 bump。

---

## 8. 审阅修复记录（High=4 处置）

### 8.1 每条 High 的落点与守护

| High | 已改章节 | 改成的明确决策 | 守护测试 |
|---|---|---|---|
| H1 米制冲突 | §3.1、S2a/S2c、S2a/S2c brief、§4.1 H1 行 | **拆两片**：S2a 只抽 target planner + 旧适配器，决策层仍用归一化 `dist_norm`，与**前一切片 S1** 事件流逐字节相同（v11 golden 只在 S2a 前成立）；S2c 在 S3a/S2b 之后、S3b 之前单独做米制迁移，行为变化、预期红、重基线窗口 S8b，最终代码不保留双路径。物理权威只有 `pos_m/vel_mps`；S2a/S2c 用 A1 单向桥 `pos_m=st.pos*(105,68)` + `ball_m=st.ball_pos*(105,68)`（decision 边界 + planner 入口）；S3b 删除桥及两类调用。归一化目标只在 planner 入口 `norm_to_m` 换算，之后禁止 `dist_norm`/`norm_step` 做物理判定；`st.targets` 每 decision 先清空，excluded/旧 carrier/罚下保持 None | S2a：`stream_fingerprint_equals_s1`、`legacy_adapter_bit_identical_to_s1`、`pos_m_bridge_matches_pos_after_decision`、`ball_m_bridge_matches_ball_pos_after_decision`、`pos_m_bridge_fresh_at_planner_entry`、`targets_cleared_each_decision`；S2c：`norm_to_m_roundtrip`、`planner_targets_are_metric`、`planner_pos_m_is_fresh_at_every_decision`、`no_normalized_physics_in_planner`；S3b：`zero_pos_m_bridge_references` |
| H2 高亮前视不确定 | §3.3、§3.7、S4、§4.1 H2 行、S4 brief | 前视复制**已声明的纯输入闭包**：`possession/carrier/transition/loose/restart_prep/dead_ball`、冷却、`targets/mode/sent_off/motion/ball path/ticks_since_meaningful_action`；在每个 D 调用同一个零 RNG `refresh_highlight_targets_at_decision`；不读机会/RNG/事件；不冻结全体目标；长高亮前视与实跑终点差 ≤`REACH_TOL_M` | `long_highlight_lookahead_matches_runtime`（≥2 个 D 的长 pass/shot，端点逐位/容差一致）、`highlight_refresh_is_zero_rng_and_decisionless`、`refresh_input_closure_is_pure` |
| H3 finalize 容差不可行 | §3.7、S4、§4.1 H3 行、§0.2 硬门 | **`st.pos` 只按整 SIM_DT 步推进**（D2.2）；部分步只用于 `reachable()` 与事件锚点 `anchor=pos(t_end)` 对账，绝不写 `st.pos`。settle：`|anchor−mover_endpoint|≤min(REACH_TOL_M,0.05m)`；impact：额外约束 `v_end ≤ REACH_TOL_M/dt_rem`（`dt_rem=P_end−t_end>0`），从而锚点差 ≤`REACH_TOL_M`；`REACH_TOL_M` 保持 0.25，不用 mode_cap 放宽；达不到就修复/`highlight_infeasible` | `impact_end_speed_cap_and_anchor_bound`、`settle_finalize_within_005_and_reach_tol`、`finalize_full_steps_only_no_partial_pos` |
| H4 分离预算未落地 | S2b、S5a、S3b、§3.8、§4.1 H4 行 | S2b **只插桩**：端点/sweep/rescue 次数、超 `A_MAX·dt` 量与 `separation_push` 候选，不阻断/不改行为；**S5a 在 S3b 之前**启用预测层、硬预算、缩减 ≤3 次与 `constraint_infeasible`，删除 6.6m/拍无预算路径；S3b 实际 10Hz 逐子步继承并验证预算 | `separation_instrumentation_counts`、`separation_over_budget_reported_not_enforced`、`separation_instrumentation_does_not_change_stream`（S2b）；`separation_budget_all_paths`、`over_budget_marks_infeasible_not_push`、`projection_budget_enforced_hard`、`projection_trigger_zero_over_20_seeds`（S5a）；`substep_budget_never_exceeds_amax`（S3b） |

### 8.2 Medium/Low 处置

| 项 | 落点 | 处置 |
|---|---|---|
| Medium：S3b 唯一发射点但 emit 内部仍发 beat | S3a、S3a brief、S3b | 把 27 处 `beat_event` 在 S3a 收口为 `pending_beat` + `emit_segment`；S3a 附「旧 push 点→flush 点」顺序对账表；tackle 由 beat 先/事件后改为事件先/beat 后（D2.3），相关 golden/L2 预期红；S3a 测试 multiset + `same_t_order_events_before_beat` + `no_internal_beat_event_calls`；S3b 才启用 5Hz |
| Medium：p16 `:415-428` beat 轴 5Hz/2Hz 必红 | S7、S7 brief、§3.12、§4.2 第 6 步 | 只对 t∈D beat 断言快照存在/对齐；非 D beat 断言无快照且落在相邻快照之间；测试 `p16_beat_axis_allow_non_decision` |
| Medium：S1 `TICK_SECONDS=0` 不可达 | S1、S1 brief、§3.11 | 把 `p17a/report.rs:243`、`p17b/report.rs:124/1224`、`p17b/evidence.rs:400`、`p17b_diagnosis_report.rs:1535/1543`、`render-ablation.mjs:593,645` 加入 allowed files/验收 |
| Medium：S8 benchmark 在 viewer 前 | S8a/S9a/S8b/S9b、§5.3/§5.4、§7.3/§7.4、briefs | 新增 S8a viewer 最小兼容；顺序 S8a → **S9a 5min 视觉门（用户先看，No-Go 停）** → S8b 全量 L1/benchmark/golden/性能 → S9b Go/No-Go + 全量 5.x；D13 #4 先看 5min |
| Medium：dead-zone 只在开放比赛停 + p15 排空循环 | S3b、S7、S7 brief、§5.1 | S3b 所有走 `compute_mover_candidates` 的状态都停用 dead-zone（测试 `no_dead_zone_freeze_in_any_state`）；S7 保留/迁移终场 finalize 的 `note_event_stream_compaction`/suspend 顺序，p15 测试迁移绿 |
| Medium：A0 未钉死 | S0、§3.11、§0.2、S0 brief | 钉死 `A0=6.4`（D4.2 区间下界、与数值例/a_brake 一致）；`v1_constants_are_pinned` 守护 |
| Medium：save_t 仍待定 | S6、§3.10、§7.8、S6 brief | 已定固定 1ms 扫描 + 20 次二分（零 RNG、不 snap）；`save_t_fixed_scan_bisection_is_deterministic` 守护；从待定列表移除 |
| Low：低速大转向走反向制动 | S0、§4.1 M3 | 用例限定 θ_err∈(0,π/2) 且 `turn_allowed=true`，先 assert；θ_err>π/2 的 `a_brake·dt` 不作裁剪用例 |
| Low：repair/veto 0 分母 | S5b/S6、§4.1 R4/V5 | 先断言 `candidates>0`/`original_saves>0`/`attempted_repairs>0`；0/0 必须失败或报 `no_candidates`/`no_saved_candidates` |

### 8.3 复审第二轮处置（H1/H3/H4 未闭 + H2 部分 + Medium）

| 复审项 | 落点 | 关闭方式 |
|---|---|---|
| H1 未闭：S2 同时要求米制迁移与 golden 逐字节绿，矛盾 | S2a、S2c、§2 表、S2a/S2c brief、§8.1 | **拆两片**：S2a 纯抽取（决策层仍 `dist_norm`、旧适配器、与**前一切片 S1** 事件流逐字节相同；v11 golden 只在 S2a 前成立）；S2c 在 S3a/S2b 之后、S3b 之前单独做米制迁移（行为变化、预期红、重基线窗口 S8b、最终无归一化物理双路径）。**High A 选择 A1**：S2a/S2c 在 decision 边界 + planner 入口单向桥 `pos_m=st.pos*(105,68)` + `ball_m=st.ball_pos*(105,68)`；S3b motion 权威后删除桥及两类调用，`zero_pos_m_bridge_references` 守最终零引用；`st.targets` 每 decision 先清空（excluded/旧 carrier/罚下 None）；不选 A2（会与 10Hz 混淆归因） |
| H3 未闭：`st.pos` 由 anchor 部分步推进违反 D2.2 | §0.2、§3.7、S4、§4.1 H3、§8.1 | `st.pos` **只按整 SIM_DT 步**推进；部分步只用于 `reachable()` 与事件锚点 `anchor=pos(t_end)` 对账。断言：settle `|anchor−mover_endpoint|≤min(REACH_TOL_M,0.05m)`；impact **额外约束 `v_end ≤ REACH_TOL_M/dt_rem`**（`dt_rem=P_end−t_end>0`），从而 `|anchor−mover_endpoint|≤REACH_TOL_M`；`REACH_TOL_M` 保持 0.25，不用 mode_cap 放宽；达不到就修复/`highlight_infeasible`；`finalize_full_steps_only_no_partial_pos` 守卫 |
| H4/High B 未闭：S2b 2Hz 压预算导致大量 infeasible/环；S3b 先于硬预算 | S2b、S5a、S3b、§3.8、briefs、§8.1 | S2b 只插桩计数/报告，不改行为/不阻断；**S5a 前移到 S3b 之前**，启用预测层、硬预算、缩减 ≤3 次、`constraint_infeasible` 与 20-seed 投影 0 次；S3b 一开 10Hz 就继承硬预算并逐子步复验，不存在无预算窗口 |
| H2 部分闭：刷新函数未声明纯输入闭包 | §3.3、S4、§4.1 H2、§8.1 | 声明并复制闭包：`possession/carrier/transition/loose/restart_prep/dead_ball`、冷却、`targets/mode/sent_off/motion/ball path/ticks_since_meaningful_action`；不读机会/RNG/事件；增 `refresh_input_closure_is_pure` 与长高亮端点一致测试 |
| Medium：S9 视觉门前置 | §2 表、S8a/S9a/S8b/S9b、§4.2、§7 | 顺序改为 S8a viewer 最小兼容 → **S9a 5min 视觉门（用户先看，No-Go 停）** → S8b 全量 L1/benchmark/golden/性能 → S9b Go/No-Go + 全量 viewer 5.x |
| Medium：S3a `pending_beat` 顺序对账 + 双 producer 合并 | S3a、§4.2、§8.2 | 新增「旧 push 点→S3a flush 点」表；tackle 改为事件先/beat 后（D2.3），相关 golden/L2 预期红；**finalize 与 decision 同边界时按字段合并**（main/ball 后写者为准、movers 按 id 后写覆盖、只 flush 一条）；新增 `pending_beat_merge_finalize_decision`；S3a 用 multiset + order 测试，不声称全流逐字节绿 |

### 8.4 最终复审处置（High A/B + Medium 1–4 + owner 决策）

| 项 | 落点 | 关闭方式 |
|---|---|---|
| High A：S2c 无 `pos_m` 数据源 | §3.1、S2a、S2c、S3b、S2a/S2c/S3b brief、§8.3 | **选 A1**：S2a/S2c 在 decision 边界**和 planner 入口**单向桥 `pos_m=st.pos*(105,68)` **且 `ball_m=st.ball_pos*(105,68)`**，planner 读桥后值；S3b motion 权威后删除桥及两类调用；`pos_m_bridge_fresh_at_planner_entry`/`ball_m_bridge_matches_ball_pos_after_decision`/`planner_pos_m_is_fresh_at_every_decision` 守桥，`zero_pos_m_bridge_references` 守最终零引用。`st.targets` 每 decision 先清空，excluded/旧 carrier/罚下保持 None。不选 A2（会与 10Hz 混淆归因） |
| High B：S3b 先于硬预算 | §2 表、S5a、S3b、§3.8、§4.2、S5a/S3b brief | 拆 S5a（预测分离+硬预算，S3b 前）/S5b（可达性修复，S4 后）；S5a 启用 `A_MAX·dt`+`constraint_infeasible`；S3b 实际 10Hz 逐子步继承并验证 `substep_budget_never_exceeds_amax`；无预算窗口不存在 |
| Medium 1：RNG 对照 | S3b 测试/brief | `rng_unchanged_by_extra_beats` 对照 **S2c**（最后 2Hz 行为切片），不是 S2a |
| Medium 2：golden 判据 | S2a/S2b、§4.2、§8.1 | S2a 与**前一切片 S1** 事件流逐字节相同；S2b 与**前一切片 S3a** 相同；v11 golden 只在 S2a 前成立；S3a 因 tackle 顺序改序不声称全流逐字节绿 |
| Medium 3：双 producer 合并 | S3a、S3a brief、§8.2 | finalize+decision 同边界按字段合并：main/ball 后写者为准、movers 按 id 后写覆盖、只 flush 一条；表加该行；测试 `pending_beat_merge_finalize_decision` |
| Medium 4：impact 0.25m | §0.2、§3.7、S4/S5b、§4.1 H3、S4/S5b brief | 选**约束 impact 末速**：`v_end ≤ REACH_TOL_M/dt_rem`（dt_rem>0），从而锚点差 ≤0.25m；`REACH_TOL_M` 不变、不用 mode_cap 放宽；达不到走修复/`highlight_infeasible` |
| owner：SkillCorner | §5.5、S8b、§7.4 | 已决完整下载 20 场 tracking + 转换 + 全量重生成；不 engine-only/不手改 JSON |
| owner：L1 | §0.2、§5.6、S8b、§7.5 | 已决 gate 401–600、留出 201–320；留出不参与调参 |
| owner：viewer | §0.1、§5.3、§7.3 | 已决 viewer 最小兼容是 C1a 前置（S8a），先于 S9a/S8b |
| S2b 审阅：两套预算口径 | §S2b、§S5a、S3b、S2b/S5a/S3b brief | 观测口径 = decision 拍 `|Δpos|>A_MAX·DECISION_DT`，只报告；硬口径 = `motion::apply_separation_correction` 的 `|Δv|≤A_MAX·dt_sim`/`|Δpos|≤A_MAX·dt_sim²`（0.1s=0.08m）；S5a/S3b 硬门只认后者，禁止拿 S2b 计数当 20-seed 门；0.2m/0.1s 两口径都断言（观测不超、硬超），5m/0.5s 为观测超限对照 |
| S5a 残留：p53 `<2.0m` 硬门前移 | S5a、S3b、S3c、S3b/S3c brief | S3b 只判开放比赛 10Hz 的分离/投影硬门 + 20-seed 投影 0；全状态 `p53_same_team_spacing_ge_2m`（`below_2_0==0 && worst>=2.0m`）、`p53_holds_between_anchors`、`full_match_same_team_spacing_ge_2m` 硬门移到 S3c（高亮/松散球/重开/死球也 10Hz 后）；S3b 只报告、不判 |
