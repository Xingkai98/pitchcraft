# Spec: match-engine

## ADDED Requirements

### Requirement: 确定性单步运动积分

引擎 SHALL 为每名未罚下球员维护连续运动状态（`pos_m`、`vel_mps`、`heading`、`mode`），并按固定 `SIM_DT=0.1s` 积分。一个仿真子步的执行顺序 SHALL 固定为：期望速度 → 目标在身后的制动/不转向判定 → 朝向更新 → 速度指令 → **运动预算** → 位置更新 → 分离求解 → **总预算**。目标与 `mode` SHALL 只在 `DECISION_DT` 边界更新，子步内保持不变。`mode` 的速度上限 SHALL 只约束期望速度 `v_des`，SHALL NOT 直接 clamp 瞬时速度；减速 SHALL 受 `a_brake` 限制。目标在身后且 speed > `V_REVERSE` 时 SHALL 只制动、SHALL NOT 转向，待 speed ≤ `V_REVERSE` 后才转身；SHALL NOT 瞬时反向。约束不可行时求解器 SHALL 置 `constraint_infeasible` 并使守卫红，SHALL NOT 静默推端点、clamp 速度或在下一子步补回来。

#### Scenario: 起步（0 → 6 m/s）

- **GIVEN** 一名球员静止，目标在其前方 30m，`mode` 允许 6 m/s
- **WHEN** 连续仿真 2s（20 个 `SIM_DT`）
- **THEN** 速度从 0 单调增加且不超过 `V_MAX`；每个子步的 `|Δv_total| ≤ A_MAX·SIM_DT`；位置连续变化

#### Scenario: 近目标制动

- **GIVEN** 一名球员以 6 m/s 接近目标，剩余距离进入制动区
- **WHEN** 连续仿真到目标
- **THEN** `v_des` 按 `sqrt(2·a_brake·(d−ARRIVE_RADIUS_M))` 下降；速度下降而非瞬停；到达半径内 `v_des=0`，残余速度 ≤ `RESIDUAL_SPEED_MAX`

#### Scenario: 突然反向

- **GIVEN** 一名球员以 6 m/s 向 +x 移动，目标突然出现在 -x
- **WHEN** 下一个仿真子步
- **THEN** 若 `|θ_err| > π/2` 且 `v > V_REVERSE`，本子步 SHALL 只制动（`v_des=0`、`turn_allowed=false`），SHALL NOT 转向或瞬时反向；待 `v ≤ V_REVERSE` 后才按 `ω_max·dt` 转向

#### Scenario: 速度上限下调

- **GIVEN** 一名球员以 6 m/s 移动，`mode` 的 `v_cap` 从 6.8 下调到 4.0
- **WHEN** 后续子步执行
- **THEN** `v_des` 被限制到 4.0，但瞬时速度 SHALL 按 `a_brake` 减速，SHALL NOT 在一个子步内被 clamp 到 4.0；`|Δv_total| ≤ A_MAX·SIM_DT`

#### Scenario: 狭窄冲突不可行

- **GIVEN** 两名同队球员的目标点在同一位置，且预测本段内会进入 2.2m 内
- **WHEN** 分离求解执行
- **THEN** 预测层 SHALL 在进入冲突前介入；若 3 次迭代内无法在 `|Δv_total| ≤ A_MAX·SIM_DT` 下满足 2.2m，SHALL 置 `constraint_infeasible`，SHALL NOT 输出伪合法轨迹

### Requirement: 运动常量 v1

引擎 SHALL 使用 v1 标量常量：`S0=9.8 m/s`、`a_brake=6.4 m/s²`、`V_EPS=1e-3 m/s`、`MAX_TURN_RATE=4.0 rad/s`；`S0` SHALL ≥ `V_MAX`（9.8 ≥ 9.5），避免 `A0(1−v/S0)` 在期望速度上限内变负。

#### Scenario: 常量不变量

- **GIVEN** v1 常量与 `V_MAX=9.5`
- **WHEN** 加载运动参数
- **THEN** `S0 ≥ V_MAX` SHALL 成立；`a_brake` 在 `sqrt(2·a_brake·d)` 与 `−a_brake·dt` 两处是同一标量；`MAX_TURN_RATE=4.0` 只在 `speed < a_lat/4=1.625 m/s` 时比 `a_lat/max(v,1)` 更紧

### Requirement: 向量速度与位置提交

`vel_mps` SHALL 是**二维速度向量**（权威量）；`speed=|vel|`、`heading=atan2(vel.y,vel.x)`（speed > `V_EPS` 时，否则保留上一 heading）。运动预算后 SHALL 用最终 `vel_after` 直接更新位置 `pos += vel_after·SIM_DT`，SHALL NOT 再用「标量 speed × (cos heading, sin heading)」的混合写法；SHALL 从最终 `vel_after` 恢复 `speed`/`heading`。分离/边界再改速度后 SHALL 从最终 `vel_final` 恢复 `speed`/`heading`，并重做总预算检查。

#### Scenario: 向量速度提交

- **GIVEN** 一个子步的 `vel_before` 与朝向更新后的 `heading`
- **WHEN** 运动预算得到 `vel_after`
- **THEN** 位置 SHALL 为 `pos + vel_after·SIM_DT`（向量直接乘 dt）；`speed`/`heading` SHALL 从 `vel_after` 恢复，不得保留第 3 步的旧 heading 去积分缩放后的向量

### Requirement: 总向量加速度预算

运动预算 SHALL 先于位置更新检查（**budget first**）：`Δv_motion = vel_cmd − vel_before`（加速 + 转向 + 预测避碰）超 `A_MAX·SIM_DT` 时按比例裁剪到预算内，得到 `vel_after`；位置 SHALL 用 `pos += vel_after·SIM_DT`，并由 `vel_after` 恢复 `speed`/`heading`。分离后 SHALL 再检查总预算 `|vel_final − vel_before| ≤ A_MAX·SIM_DT`（`vel_final = vel_after + Δpos_sep/SIM_DT`）；超预算时先缩减分离修正并重解，仍不满足 2.2m 或仍超预算则置 `constraint_infeasible`。SHALL NOT 由各阶段分别过门。

#### Scenario: 总向量加速度预算

- **GIVEN** `v=6 m/s, A0=6.4, S0=9.8, a_lat=6.5, dt=0.1, θ_err=0.2 rad`
- **WHEN** 一个正常运行子步同时加速与转向
- **THEN** 纵向 `Δspeed=0.24816 m/s`、横向 `v·Δθ=0.650 m/s`；**精确二维旋转**的 `|Δv_total| ≈ 0.7079 m/s`；SHALL ≤ `A_MAX·dt`（`A_MAX=8.0` → 0.8）；不得用 `A0·dt=0.64` 误判为超界（那会把正常运动判红）。线性化 `sqrt(0.248²+0.650²)=0.696` 只是近似，SHALL NOT 用作精确验收值

### Requirement: A_MAX 预算优先

`A_MAX` SHALL 是**权威总向量预算**，不是「只要 ≥ `max(A0_max,a_lat)` 就不裁剪」：同时加速+转向的合成上界可达 `sqrt(7.8²+6.5²)=10.15`，低速大转向会被裁剪且裁剪有界（单测钉住）；裁剪率只报告、不作门。

#### Scenario: A_MAX 预算优先

- **GIVEN** `v=2 m/s, A0=6.4, S0=9.8, a_lat=6.5`
- **WHEN** 同时加速与转向
- **THEN** 纵向 `6.4×(1−2/9.8)=5.0939`、合成 `sqrt(5.0939²+6.5²)=8.258 > A_MAX=8.0`；该子步 SHALL 被裁剪到 `A_MAX·SIM_DT` 内；裁剪有界、裁剪率只报告

### Requirement: 米制边界与边界重置

`pos_m` SHALL 钳在 `[0,105] × [0,68]`（米制；归一化只在发射时做）。指向边界外的法向速度 > `A_MAX·dt` 时置 `constraint_infeasible`；否则清零并**重做一次总预算检查**（`|vel_final − vel_before| ≤ A_MAX·SIM_DT`），记 `boundary_reset`；仍超预算则 `constraint_infeasible`。

#### Scenario: 米制边界

- **GIVEN** 球员在 `(30m, 34m)`，速度指向场内
- **WHEN** 子步更新位置
- **THEN** `pos_m` SHALL 仍以米制钳在 `[0,105] × [0,68]`，不得被钳到 `[0,1]`；归一化只在事件发射时做；若指向边界外的法向速度 > `A_MAX·dt`，置 `constraint_infeasible`，否则清零并记 `boundary_reset`（计入总预算）

### Requirement: 到达与制动语义

引擎 SHALL NOT 使用「距目标小于固定 dead-zone 即整拍不移动」的冻结语义。到达目标 SHALL 用制动曲线/到达半径表达：普通球员进入 `ARRIVE_RADIUS_M` 后 `v_des=0`，速度按 `a_brake` 下降，残余速度 SHALL ≤ `RESIDUAL_SPEED_MAX`。**事件参与者 SHALL 使用独立的精确到达模式 `PRECISION_ARRIVE_RADIUS_M`（SHALL ≤ `REACH_TOL_M`）**，不得用 1m 普通到达半径把 0.5m 的接球判成不可达。

#### Scenario: 到达半径不冻结

- **GIVEN** 一名球员进入目标 `ARRIVE_RADIUS_M` 内
- **WHEN** 后续仿真子步执行
- **THEN** `v_des` SHALL = 0，速度按 `a_brake` 下降；SHALL NOT 因「距目标 < dead-zone」而整拍不产 mover；残余速度 ≤ `RESIDUAL_SPEED_MAX`

#### Scenario: 精确到达模式

- **GIVEN** 一名事件参与者在距落点 0.5m、速度 0 处，`ARRIVE_RADIUS_M=1.0`、`PRECISION_ARRIVE_RADIUS_M=0.25`
- **WHEN** 可达性检查与积分执行
- **THEN** 参与者 SHALL 用 `PRECISION_ARRIVE_RADIUS_M`（不是 1.0m）判定到达，能继续减速到 ≤ `REACH_TOL_M`；SHALL NOT 因 1.0m 普通到达半径让 `v_des=0` 而永远停在 0.5m

### Requirement: 高亮参与者与统一运动状态

高亮事件（pass/shot/tackle/重开）的参与者 SHALL 与其他球员使用同一 `MotionState` 积分器与同一分离 solver；SHALL NOT 冻结位置、SHALL NOT 隐藏、SHALL NOT 在 finalize 时瞬移。参与者**在该段有非零位移时** SHALL 出现在 `movers`（`action:"highlight"`）；零位移段按稀疏规则保持上一位置。事件锚点 SHALL 等于参与者**连续积分（含分离）到 `t_end`** 的位置（容差 `REACH_TOL_M`）；`t_end` 不在段边界时，用该段起点的分离结果 + 积分到 `t_end`，finalize 边界状态再施加段末分离。SHALL NOT 再用「事件锚点直线」合成参与者轨迹（没有第二条轨迹）。finalize 取连续积分结果；除合法断点（kickoff / 死球重开 / 进球回中圈 / 罚下 / 终场）外，SHALL NOT 有任何位置投影/跳变。

#### Scenario: 参与者不冻结

- **GIVEN** 一名接球者在高亮期内
- **WHEN** 逐仿真子步检查其位置/速度
- **THEN** 位置 SHALL 按同一积分器更新（含分离），SHALL NOT 冻结在动作前位置；子步 `|Δv_total| ≤ A_MAX·SIM_DT`

#### Scenario: 参与者进入 movers

- **GIVEN** 一条 pass/shot/tackle 高亮在 `[t,t_end)` 内
- **WHEN** 引擎产出该区间的 beat
- **THEN** 接球者/拦截者/门将/抢断双方在**有非零位移的段** SHALL 出现在 `movers`（`action:"highlight"`），零位移段保持上一位置；球由事件锚点驱动；`main`/`ball` 不携带；viewer 用 mover 端点渲染参与者

#### Scenario: 事件锚点等于积分终点

- **GIVEN** 一条 pass/tackle 的参与者连续积分到 `t_end`
- **WHEN** 事件字段写入 `x2/y2` / `subject_end` / `carrier_end`
- **THEN** 这些值 SHALL 等于参与者（含分离）连续积分到 `t_end` 的位置（容差 `REACH_TOL_M`）；SHALL NOT 用投影或另一条直线凑终点

#### Scenario: finalize 网格采样允许项

- **GIVEN** 一条高亮事件的真实 `t_end` 不在 0.1s 网格上，finalize 网格端点 = 第一个 ≥ `t_end` 的 0.1s sim step
- **WHEN** 对账事件锚点与 finalize 端点
- **THEN** 两者位置差 SHALL ≤ `max(REACH_TOL_M, v_end · dt_rem)`，`dt_rem = finalize_grid − t_end ∈ [0, SIM_DT)`；该差值 SHALL 定性为**采样网格允许项**，不是位置投影/瞬移；`reachable()` 仍按真实 T 判 `REACH_TOL_M`

### Requirement: 落点与时长一致

pass 的 `x2/y2` SHALL 用最终计划点；改落点后 SHALL 重算 `speed = dist/(t_end − t)`，使 viewer 的 `dist/speed` 推导与引擎 finalize 边界一致。重开 pass 的 `x/y` SHALL 用发球者积分位置（目标=固定点，在 `REACH_TOL_M` 内），不要求与固定点精确相等。

#### Scenario: 落点/速度一致

- **GIVEN** 一条 pass 的落点被可达性修复改动
- **WHEN** 引擎写事件
- **THEN** `x2/y2` SHALL 是最终计划点；`speed` SHALL 重算使 `dist/speed = t_end − t`；重开 pass 的 `x/y` 与固定点差 ≤ `REACH_TOL_M`

### Requirement: 事件提交协议

候选事件 SHALL 只定意图，**不先写** `x2/y2` / `subject_end` / `carrier_end` / `loose`。发射前 SHALL 用同一积分器 + 同一分离 solver 做确定性前视规划（含未来 decision 与分离；`PLAN_HORIZON` ≥ 最长高亮时长），得到球路、时长与全部参与者端点。candidate decision SHALL 恰执行一次；`cp_commit` 定义在意图确定之后；前视用 RNG 副本，覆盖内不消耗正式 RNG。拒绝时 live 保持 `cp_commit`（不是 `cp_end`），丢弃影子 state/events/RNG；重试从 `cp_commit` 起、不重抽 candidate result。验证后**原子提交事件 + `CommittedPlan`**；提交后 SHALL NOT 修改已承诺锚点。若视野不足或计划不稳定，SHALL 在事件 `t` 之前调整时间/落点或置 `highlight_infeasible`；SHALL NOT 先发事件再补计划。

#### Scenario: 发射前原子提交

- **GIVEN** 一条 pass 候选事件，`t_end − t = 0.475s`，期间无 decision
- **WHEN** 引擎决定是否发射
- **THEN** 先规划到包含 `t_end` 的完整输出段末端（`P_end=ceil(t_end/SIM_DT)·SIM_DT`，含 22 人与分离），得到参与者终点；验证后原子提交事件 + 计划；事件 `t` 之后 SHALL NOT 修改 `x2/y2`/`subject_end`/`carrier_end`

### Requirement: CommittedPlan 执行

`CommittedPlan` SHALL 覆盖 `[t_c, P_eff]`（`P_eff=min(P_end,dur)`），至少包含真实 `t_end` 所在完整输出段与 finalize 状态提交。**对 saved shot，调度 `t_end := save_t`；`x2/y2` 只是 L2 门线投影，不参与 `P_end`/`cp_end`**（R9-H1）。调度 SHALL 分四阶段：A 边界事件/decision 只处理一次 → B 同一迭代接管计划首段 → C snapshot（仅 decision_due）→ D 取缓存或 live 推进并发 beat；`start_marker` 防止重复消费起点。覆盖内 SHALL 只消费缓存（不 `decision()`、不掷骰、不积分）；逐边界核对实际状态。`P_eff` 原子交还 live（状态 + `cp_end`），不回滚已提交字段。follow-on 从 `P_eff` 起、无重叠，链上限 `MAX_PLAN_CHAIN=3`/`PLAN_CHAIN_MAX_S=30s`。

#### Scenario: 首段同迭代接管

- **GIVEN** `s=1.0, plan=None`，candidate decision 创建 plan#1（`t_end=1.65`）
- **WHEN** 同一迭代进入 B 阶段
- **THEN** 它 SHALL 接管 plan#1 的首段 `[1.0,1.1)` 并用缓存 `from/to` 发 beat；SHALL NOT 继续走 live `integrate`；`start_marker` 防止再次处理 1.0 的起点事件/decision

#### Scenario: 计划覆盖内不重掷

- **GIVEN** 一个 `CommittedPlan` 覆盖 `[1.0,1.7]`，1.5 是 decision 边界
- **WHEN** 调度器执行到 1.5
- **THEN** 它 SHALL 读取计划缓存的 decision 结果（动作机会/目标/mode/事件）；SHALL NOT 调用 `decision()` 或重掷 RNG；beat 的 `from`/`to` 取缓存状态

#### Scenario: 拒绝→重试→成功

- **GIVEN** 候选 decision 已确定意图并记录 `cp_commit`；`attempt=0` 原计划不可行被拒绝；预注册 `attempt=1` 修复档（只改落点/时限、不改 outcome）可达
- **WHEN** 重试
- **THEN** live SHALL 保持 `cp_commit`（不是 `cp_end`）；SHALL NOT 重抽 candidate result；`attempt=1` 从 `cp_commit` 起、意图/参数不变；影子 state/events/RNG 丢弃；成功后事件/decision 各只发射一次；`attempt=2` 仍不可行则拒绝

#### Scenario: 链上限拒绝

- **GIVEN** 已有 plan#1/#2/#3，计划末端又产生新高亮候选
- **WHEN** 需要第 4 个计划
- **THEN** 超过 `MAX_PLAN_CHAIN=3`（或 `PLAN_CHAIN_MAX_S=30s`）时 SHALL 置 `highlight_infeasible`、拒绝该候选；SHALL NOT 与已有计划重叠承诺

### Requirement: CommittedPlan 计划内容

计划内容 SHALL 含逐边界完整状态（motion + 球权/冷却/动作机会/活跃高亮/重开/decision 计数 + `last_emit`（S7a 稀疏判据；兼容位置缓存字段 `last_emitted` 另注））、decision 结果、事件列表、**只有 `cp_commit`/`cp_end` 两个 RNG checkpoint** 与规划轨迹。高亮期 SHALL NOT 有事件决策/事件 RNG，只有零 RNG 目标/模式刷新（G2-Q6）。

#### Scenario: 计划内容完整

- **GIVEN** 一个覆盖 `[1.0,1.7]` 的 `CommittedPlan`
- **WHEN** 检查计划内容
- **THEN** 每个边界 SHALL 有完整调度状态（含 `last_emit`；兼容位置缓存 `last_emitted` 另注）；RNG checkpoint SHALL 只有 `cp_commit`/`cp_end`（无 per-decision `cp_s`）；高亮期 SHALL NOT 有事件 RNG 消耗

### Requirement: P_end 与终场交接

**计划拥有 `[t_c, P_end)` 内的 decision；恰在 `P_end` 的 decision 归 live/下一个计划**。`cp_end` SHALL 是 `P_end^-`（该 decision **之前**）的 RNG/状态；`P_end` decision SHALL 只执行一次。若 `dur < P_end`，`P_eff=dur`，计划 SHALL 包含终场截段 `[last_boundary,dur]`（`dt=dur−last_boundary`，允许非 0.1/0.2）、`t≥dur` 不产 beat、`cp_end` 在 dur 终态且无未来 decision；SHALL NOT 发到 `P_end>dur`，也不得为修末段重新积分已承诺计划。

#### Scenario: P_end decision 只执行一次

- **GIVEN** `t_c=1.0, t_end=1.45, P_end=1.5`，1.5 是 decision 边界
- **WHEN** 计划在 1.5 交还
- **THEN** 计划 SHALL NOT 拥有/缓存 1.5 的 decision；`cp_end` 在 1.5^-；1.5 的 decision 由 live（或 follow-on plan）执行一次；不得再被计划缓存重放

#### Scenario: 终场截段

- **GIVEN** 计划 `[1.0,1.7]`，但 `dur=1.55`
- **WHEN** 执行到 1.5 之后
- **THEN** 计划 SHALL 以 `P_eff=1.55` 结束：最后段 `[1.5,1.55]` 的 `dt=0.05`；`t≥1.55` 不发 beat；`cp_end` 在 1.55 终态、无未来 decision；SHALL NOT 原样发到 1.7

#### Scenario: saved shot 计划终点

- **GIVEN** 一条 saved shot：射门 `t=1.0`、`save_t=1.03`、`save_x/save_y=S`；若按门线投影继续飞，到门线约在 1.08
- **WHEN** 建立 `CommittedPlan`
- **THEN** 调度 `t_end := save_t=1.03`；`P_end=ceil(1.03/0.1)·0.1=1.1`；计划覆盖 `[1.0,1.1]`，`cp_end` 在 1.1^-；SHALL NOT 用 `x2/y2` 产生 1.08 或第二个计划终点；1.1 提交 save-caught/transition

#### Scenario: 悬空高亮终场 finalize 链

- **GIVEN** 一条 shot 高亮的 `t_end=1.8 > dur=1.55`，`P_eff=dur=1.55`
- **WHEN** 计划提交 `P_eff` 终态
- **THEN** 计划 SHALL 缓存并提交该高亮的终场 finalize 结果（比分/球权/新高亮链）；终态账本每条恰发一次；`t≥1.55` SHALL NOT 再有 beat、decision 或 live finalize；SHALL NOT 保留 main 的独立排空循环

#### Scenario: 计划末端交还

- **GIVEN** 一个计划在 `P_end=1.7` 结束，`cp_end` 是影子末端 RNG checkpoint
- **WHEN** 执行到 1.7
- **THEN** 应用计划 finalize/状态后 SHALL 原子交还 live：状态 = 缓存末端状态、RNG = `cp_end`；SHALL NOT 回滚已发事件/锚点；此后 1.7 的新事件由 live 处理；**1.7 不是 decision 点**，`decision` 只在 `decision_due` 执行（此处无）

#### Scenario: follow-on 无重叠

- **GIVEN** 计划末端 `P_end` 产生新高亮候选
- **WHEN** 引擎决定接续
- **THEN** follow-on plan SHALL 从 `P_end` 开始（新事件 `t ≥ P_end`），与前一计划无重叠；若 `t < P_end`，必须合并进当前计划或拒绝；链数超过 `MAX_PLAN_CHAIN=3` 或总时长 > `PLAN_CHAIN_MAX_S=30s` 时置 `highlight_infeasible`

### Requirement: 高亮参与者的可达性检查与修复

可达性用**真实可用时长 `T`**（`floor(T/SIM_DT)` 个整步 + 一个 `dt_rem` 部分步，SHALL NOT 用 `ceil` 多给时间）。判据 SHALL 分 **settle / impact**：settle（重开者、需停的连接球）要求 `|pos_end−end| ≤ REACH_TOL_M` 且 `v_end ≤ REACH_SPEED_TOL`；impact（tackle 双方、门将扑救、拦截者、允许跑动接的接球者）只要求 `|pos_end−end| ≤ REACH_TOL_M` 且 `v_end ∈ [0, mode_cap]`，不要求停。参与者 SHALL 用 `PRECISION_ARRIVE_RADIUS_M`。不可达时的修复顺序 SHALL 为：① 延长时限（不把 pass 速度推出 L2 带）；② 沿原方向把落点移入可达集；③ 置 `highlight_infeasible` 并不发射结果。SHALL NOT 先固定事件结果再让参与者瞬移凑终态。

#### Scenario: settle / impact 两分

- **GIVEN** 一次 tackle（impact）与一次重开走位（settle）
- **WHEN** 做可达性检查
- **THEN** tackle 双方只要求位置可达且 `v_end ∈ [0, mode_cap]`（不要求停）；重开者要求 `v_end ≤ REACH_SPEED_TOL`；不得用统一 `v_end≤0.5` 把 tackle/扑救判成不可达

#### Scenario: 接球可达性检查

- **GIVEN** 一条 pass 事件，落点 `(x2,y2)`、接球者位置/速度与真实飞行时长 `T=0.475s`
- **WHEN** 事件发出前
- **THEN** 引擎 SHALL 用同一积分器跑 4 个整步 + 1 个 0.075s 部分步（**不是 ceil 到 0.5s**）；只有按真实 T 可达才写入事件；不可达时按修复顺序处理

#### Scenario: 不可达改落点

- **GIVEN** 接球者在飞行时限内到不了原落点
- **WHEN** 修复执行
- **THEN** 优先延长飞行（若 pass 速度仍在 [10,25)）；否则沿传球方向缩短落点并把**改后**的值写入 `x2/y2`；两者都不可行则置 `highlight_infeasible`

#### Scenario: 门将扑救点

- **GIVEN** 一条 shot 事件且原结果为 save（save-caught/rebound），球路固定
- **WHEN** 门将在真实时限内到不了扑救点
- **THEN** 扑救点 SHALL 前移到球路径上最早可达的交点，并写入 `save_x/save_y`；`save_t` 是该点的**精确时刻**（可非 0.1 网格），且 saved shot 的**调度 `t_end := save_t`**；`save_t→P_end=ceil(t_end/SIM_DT)·SIM_DT` 门将零速保持在扑救点、球停在扑救点，不发新事件/decision；**状态在 `P_end` 提交**；`x2/y2` 只是门线投影（L2），不是实际球路终点、不参与 `P_end`。若整条球路都不可达，结果 SHALL 改为 goal（几何否决）；**不得把原本 `off_target` 的 shot 改成 goal**；否决率报三个分母（全部 shot / 原 save / 尝试修复的 save）、逐 seed，超过**原 save 结果的 2%** 时停止并另立概率标定 change；挂 L1 射门结果分布的既有红非恶化门

#### Scenario: S5b-a 范围内 shot 仅 check-only（repair 延至 S6）

- **GIVEN** S5b-a 行为切片准备发射一条 shot 高亮
- **WHEN** 事件发出前的可达性检查执行
- **THEN** SHALL 只做候选计数与**只读 check-only** 对账（`written_endpoints_ok`）；
  SHALL NOT 改写 keeper 目标/锚点、SHALL NOT 拒绝候选、SHALL NOT 产生 shot 的
  repair/reject 计数；shot 的延长/移点/拒绝（含 `save_t/P_end` 与几何否决）在 **S6**
  落地。其余要求（真实 T、settle/impact 两分、0 投影 + 子步 min>0）不变。

#### Scenario: S5b-a 范围内 restart 回退 HEAD（report-only waiver）

- **GIVEN** S5b-a 行为切片准备发射一条重开（kickoff / goal kick / throw-in / corner）
  高亮
- **WHEN** 事件发出前执行可达性检查
- **THEN** SHALL 使用 HEAD `4ddc4b6` 的重开走位/发球行为（发球专属可达性修复不启用）；
  重开候选/修复/拒绝**不纳入**本片 pass-only 5% 分母，只作 report-only 记录；发球仍按
  原速度带/事件流发射。该 waiver 由 design §D9.1 明文豁免；重开专属修复的重新引入须由
  后续预注册切片决定。

#### Scenario: 抢断计划时长 / 接触交点 / 端点方案（S5b.2 已实现）

- **GIVEN** 一条 tackle 入口，success roll 已确定；入口状态为零速 + `SIM_DT` 入场分离后、
  保留 actual heading
- **WHEN** 规划高亮
- **THEN** 主计划 SHALL 在 `T' ∈ {0.5,0.6,…,1.2}s`（0.1s 网格）与
  scheme `0R,0,1,2,3` × 固定 `d ∈ {1.2,1.6,2.0,2.4,2.8,3.2,3.4,4.0,4.4,4.8}m`
  之间按 `T'` 升序 → scheme 序 → `d` 升序选择**首个全部通过**的组合（时长选择与端点
  外移是合法主计划，**不是** repair）；接触点 SHALL 是双方 actual-heading 可达集在
  起点连线 `q(u)=p_s+u·(p_c−p_s), u∈[0,1]` 上的确定性交点（禁外推；取离原
  `victim_pos` 最近，平局较大 `u`），事件 `x2/y2` 与 `outcome.contact` SHALL 写该交点；
  `subject_end/carrier_end` SHALL 写 `live_lookahead`（含分离）到 `t+T'` 的锚点；
  事件 SHALL 写 `duration = T' = t_end − t`。准入 SHALL 含双方 actual-heading 目标
  可达、`written_endpoints_ok`、`tackle_anchor_gap ≥ 0.029`、`v_end ≤ mode_cap+1e-9`；
  规划零 RNG。主计划失败后 SHALL 走 MoveEnd（改交点/端点，`T'` 可重选）→ Infeasible；
  Infeasible SHALL 不发射事件/高亮/movers，并只回滚 possession/transition；入口已提交的
  `tackle_cooldown[defender]`、`last_contact_pair`、`contact_age_ticks` SHALL **保留**
  （失败尝试按真实尝试计冷却，防止同一对在下一 decision 立即重试；入口 success roll
  已消费，不回滚）。
  `tackle_stream_participants_not_overlapping` SHALL 去掉 `#[ignore]`，判据仍为
  `d ≥ 0.9 × TACKLE_SETTLE_GAP_NORM`（0.027m，不得放宽）。

#### Scenario: 重开走位

- **GIVEN** 一次角球/界外球重开，发球者距固定点 > 到达半径
- **WHEN** 准备期执行
- **THEN** 发球者 SHALL 以正常运动学走位到固定点；到达前 SHALL NOT 发球；准备期 SHALL 延长而不是瞬移，上限 `RESTART_PREP_MAX_S`（工程初值 6.0s）

#### Scenario: finalize 无瞬移

- **GIVEN** 一条高亮事件在 `t_end` finalize，finalize 边界为第一个 ≥ `t_end` 的 0.1s 网格步；**save 的 finalize 是 `P_end=ceil(save_t/SIM_DT)·SIM_DT`**
- **WHEN** 检查参与者位置
- **THEN** `st.pos` SHALL 等于**连续积分（含分离）结果**；`save_t→P_end` 门将零速保持；事件锚点在 `t_end`（save 为 `save_t`）与 finalize 网格端点的差 SHALL ≤ `max(REACH_TOL_M, v_end · dt_rem)`（`dt_rem = finalize_grid − t_end ∈ [0, SIM_DT)`；**采样网格允许项**，不是投影/瞬移）；SHALL NOT 用「≤ `V_MAX·SIM_DT` 的位置投影」当连续性；除合法断点表外，任何跳变 SHALL 使守卫红

### Requirement: 段边界执行顺序

在一个段边界上，引擎 SHALL 按「上段终态 → finalize/事件 → decision → snapshot → 下一段积分/缓存 → 发出下一段 beat」执行；beat SHALL 描述事件之后的段。非 beat 事件与 beat 同时间戳时，事件 SHALL 排在 beat 之前。球的飞行终点 `t_end = t + dist/speed` 不要求落在段边界上：事件自身的锚点仍用真实 `t_end`；高亮 SHALL 在**第一个 ≥ `t_end` 的 0.1s 网格 sim step** finalize（该步进入段边界集合 `E`）。终场排空期（`t ≥ dur`）SHALL NOT 产 beat；同一 `dur` 上的链式 finalize SHALL 只保留一个**终态 beat**，不新增段；finalize 产生的**非 beat 事件全部保留**。最后一条 beat SHALL 满足 `t + dt ≤ dur`；若 `dur−0.1` 的 finalize 进入 RestartPrep（判定段 suppress beat），最后 beat 可以早于 `dur`。

#### Scenario: 顺序合同

- **GIVEN** 一个 live 段边界上同时有 finalize、decision 与 beat
- **WHEN** 引擎提交
- **THEN** 顺序 SHALL 为「上段终态 → finalize/事件 → decision → snapshot → 下一段积分/缓存 → beat」；beat 的 `from` 是 decision 后的状态

#### Scenario: 决策与事件先于 beat

- **GIVEN** 一个 `t=1.0` 的段边界上同时有决策、一条 tackle 事件与一条 beat
- **WHEN** 引擎提交
- **THEN** 顺序为「上段终态 → tackle → decision → snapshot → 积分下一段 → 发出 beat」；beat 的 `from` 是 tackle/decision 后的状态

#### Scenario: 非网格落地

- **GIVEN** 一条传球飞行 `t_end=0.975`，段边界为 0.9 与 1.0
- **WHEN** 引擎与 viewer 处理落地
- **THEN** 引擎在 1.0（第一个 ≥ 0.975 的 0.1s 网格步）finalize；0.9 段的 `to` 是 1.0 时刻状态（已落地）；viewer 用事件锚点在段内渲染球，不改变段端点的连续性

#### Scenario: 终场排空

- **GIVEN** 比赛在 `dur` 结束且仍有悬空高亮
- **WHEN** 终场 finalize
- **THEN** `t ≥ dur` 不产 beat；同一 `dur` 上的链式 finalize 只保留一个**终态 beat**、不新增段；finalize 的非 beat 事件全部保留；最后 beat 满足 `t + dt ≤ dur`（可因 `dur−0.1` finalize→RestartPrep suppress 而早于 `dur`）

### Requirement: 计划覆盖边界的执行

若一个段边界 `s ∈ [t_c, P_end)` 被 `CommittedPlan` 覆盖，finalize/事件/decision/下一段状态 SHALL 取计划缓存；SHALL NOT 重新 `decision()`、掷骰或积分。`plan_divergence` 守卫 SHALL 核对三路：① 完整调度状态 == 缓存（**接线守卫，不是物理等价证据**）；② 独立事件账本（顺序/每条恰好发射一次）；③ RNG 消费/checkpoint（覆盖内正式 RNG 不消耗，实际 == `cp_commit`/`cp_end`）。**`s=P_end` 的 decision 不在覆盖内**，归 live/下一个计划，只执行一次。

#### Scenario: 计划覆盖边界

- **GIVEN** 一个段边界被 `CommittedPlan` 覆盖（`s < P_end`）
- **WHEN** 调度器执行到该边界
- **THEN** decision/事件/下一段状态 SHALL 取计划缓存；SHALL NOT 调用 `decision()` 或重掷 RNG；实际状态与缓存不一致时置 `plan_divergence`；`s=P_end` 的 decision 由 live 执行一次

## MODIFIED Requirements

### Requirement: 事件流过程真实性不变量（L2）

引擎 SHALL 使事件流满足以下跨事件不变量，任意 seed 都成立。

#### Scenario: 比分与进球计数一致
- **WHEN** 引擎产出一场完整比赛
- **THEN** whistle 事件 score（`"{home}-{away}"`）SHALL 精确等于事件流中 shot[result="goal"] 的计数

#### Scenario: 射门落点在球门矩形内
- **WHEN** 引擎产出一条 shot 事件
- **THEN** goal/saved 的 y2 SHALL ∈ [0.455, 0.545]，x2 SHALL = 攻方门线（home 射 0.98 / away 射 0.02）；off_target 的 y2 SHALL ∈ [0.40, 0.445] ∪ [0.555, 0.60]（贴柱偏出）。**`saved` 的 `save_x/save_y` 是扑救点，可不在门线/球门矩形内；本 scenario 只约束 `x2/y2`，不得用 `save_*` 改写门线语义。**

#### Scenario: beat 节拍固定
- **WHEN** 引擎产出 beat 事件序列
- **THEN** 按路径/边界类型判定（不是单一常量集合）：开放比赛/重开准备的**相邻已发 beat** `t` 差 SHALL ∈ {0.1, 0.2} ± 0.001（0.1 = 决策/事件/高亮终点切段，0.2 = 名义；**0.4 不合法**）；死球窗口内**相邻已发 beat** 的 gap SHALL ≤ 2.0s，允许空/movers-only beat（**不再要求**每 2.0s 一条静态 beat）；最后一条 beat SHALL `t+dt ≤ dur`（`0 < dt ≤ 0.2`，可因 `dur−0.1` finalize→RestartPrep suppress 而早于 `dur`）；终场排空期（`t ≥ dur`）不产 beat，不受本断言约束

#### Scenario: 速度不超物理量
- **WHEN** 引擎产出带 speed 的事件
- **THEN** 普通射门 speed ∈ [22, 30)；头球射门 speed ∈ [15, 20)；pass 事件 speed ∈ [10, 25)；beat main.speed ≤ 5.1；beat mover.speed ≤ 8.1（重开走位 8 m/s 例外上限）。填拍（fill-to-`BEAT_DT`）SHALL NOT 把 pass speed 推出 [10,25)：若 `dist/(0.95×BEAT_DT)` 不在带内，引擎 SHALL 保持原飞行时长（可跨多个 beat），不得为填拍牺牲速度带

#### Scenario: 门将贴门线
- **WHEN** 引擎产出 shot 事件
- **THEN** keeper_x SHALL < 0.15 或 > 0.85（**射门瞬间**门将仍在本方门前区域 = 距本方门线 < 15.75 m）。
  ⚠️ **理由子句的口径（2026-10-17 订正）**：本 Scenario **只约束射门瞬间**，**不**约束门将的整场移动——
  M1b 之后门将随球出/退，其**目标**距本方门线的上界 = `GK_COME_OUT_SLOPE × PITCH_LENGTH_M − |GK_COME_OUT_INTERCEPT_M|`
  = `0.2440 × 105 − 0.4632` = **25.1568 m**（`≈25 m`；公式与两个系数见 `球相关队形目标` 的「门将随球出/退」，
  该 Scenario 本身**不印这个数**，故在此写出算式），
  原括号理由「门将不离开门线区域」**已不成立**（它是 M1b 之前的实情）。判据本身不受影响：
  实测射门瞬间距本方门线 max **9.55 m** < 15.75 m，0 违例、余量 **1.65×**。

#### Scenario: 事件时间范围
- **WHEN** 引擎产出一场时长 dur 的比赛
- **THEN** 全部事件 t SHALL ∈ [-0.001, dur+0.001]

#### Scenario: 罚下球员零参与
- **WHEN** 从事件流中 `foul[card=red]` 重建罚下集合并扫描其后所有事件
- **THEN** 罚下球员不得出现在任何事件的 `subject` / `movers[].id` / `carrier` / `interceptor` / `to` 中，违例计为零

#### Scenario: L2 门覆盖红牌派生路径
- **GIVEN** 罚下球员参与的违例只在少数 seed 出现（红牌约 1/6 场）
- **WHEN** 用窄 seed 窗口（如 15）运行 L2
- **THEN** 门可能在实际被违反时仍全绿（假绿）；故 seed 覆盖 SHALL ≥ 300（实测最早出现该路径的 seed 为 260），且开球者与接球者 SHALL 不同一人（自传退化）

### Requirement: 同队球员间距（≥2m）

引擎 SHALL 使同队两球员在引擎发射的任意位置采样点（lineup 初始站位、mover 终点 `to_x/to_y`、main 终点 `x2/y2`、以及模拟状态位置 `st.pos`）上的**米制**间距 ≥ 2m（阈值常量 `SAME_TEAM_MIN_DIST_M` = 2.2m，含 JSON 4 位小数序列化与 `beat.dt` 采样插值的安全余量）。间距 SHALL 用真实米制几何计算（x 方向 × 105、y 方向 × 68），SHALL NOT 用归一化欧氏距离（归一化圆在 105×68 球场上 x 方向 2.1m、y 方向仅 1.36m）。分离 SHALL 覆盖 carrier、门将、特殊站位（角球包抄 / close_down / chase / anticipate）与到达半径内停者；由事件直接指定的终点（传球接球点 / 门将扑救点 / 抢断结算点 / 开球落点 / 松散球拾取点）SHALL 在写入状态前经同一分离。分离 SHALL 为纯函数：零额外 RNG、固定遍历顺序、不改变事件类型/频率的判定逻辑。**分离产生的速度修正 SHALL 计入 D4.4 的总向量预算 `|Δv_total| ≤ A_MAX·SIM_DT`（不得与加速/转向各自单独过门）；若在 3 次迭代内不可行，SHALL 置 `constraint_infeasible` 并使守卫红，SHALL NOT 静默推端点。高亮参与者同样参与分离、不被冻结；其事件终点写成分离后的连续积分结果。** 分离预测视野 SHALL ≥ `max(0.75s, 到最近接近时间)`；投影层触发次数预注册目标 20 seed 内 0 次，触发即停止定位。**应急分支 B（仅预注册后启用）**：分离专用预算（每 0.1s 投影 ≤2.2m）+ `separation_push` 事件量；不得静默放宽 A0/a_lat 或 A_MAX。 段内插值中点 SHALL 由 viewer 侧 `player_overlap` detector 观测（不在引擎预计算每段中点推开）。

#### Scenario: 整场无同队重叠
- **GIVEN** 引擎以多 seed 模拟整场比赛
- **THEN** 每个段边界的同队两两米制距离 SHALL ≥ `SAME_TEAM_MIN_DIST_M - ε`（ε 为浮点容差）；lineup 初始站位、mover 终点、main 终点均满足

#### Scenario: 米制口径
- **GIVEN** 两个归一化坐标点，其归一化欧氏距离相同但轴向不同
- **THEN** 引擎按 x×105 / y×68 的真实米制距离判定是否 < 2m，而非归一化欧氏距离（y 方向 0.02 归一化 = 1.36m < 2m，须被分离；x 方向 0.02 归一化 = 2.1m ≥ 2m，不强制分离）

#### Scenario: carrier 参与分离
- **GIVEN** carrier 带球推进逼近同队队友至 <2m
- **THEN** 分离后 carrier 与队友米制间距 ≥ 2m，且 `main.x2/y2`、`st.pos[carrier]`、`ball_pos`、`carrier_from`、`last_emitted[carrier]`（位置缓存；稀疏判据是 `last_emit`）全部与分离后终点一致（`main.x/y` 保留起点）

#### Scenario: 特殊站位兜底
- **GIVEN** 角球包抄 / close_down / chase / anticipate 目标使同队球员 <2m
- **THEN** 最终分离仍使同队间距 ≥ 2m，且不重选目标、不重抽 RNG、保留 action 标签

#### Scenario: 拍内扫掠（viewer 插值口径）
- **GIVEN** 两名同队球员某一段的线性轨迹（`from`→`to`，viewer 在锚点间线性插值）在中途 <2m
- **THEN** 引擎 SHALL 对整条轨迹施加约束（侧向推移终点），使中点间距亦 ≥ 2m − 舍入余量；推移量 SHALL 有界（≤ 该球员本段步长 `speed×beat.dt`），超限时留给下一段而非横甩

#### Scenario: 分离预测视野

- **GIVEN** 两名同队球员以相对速度对穿，接近时间 >0.1s
- **WHEN** 分离预测执行
- **THEN** 预测视野 SHALL ≥ `max(0.75s, 到最近接近时间)`；投影层触发 SHALL 被预注册为 20 seed 内 0 次；触发即停止定位（或按预注册切 B），不得静默放宽预算

#### Scenario: 分离位移有界
- **GIVEN** 引擎产出的任一 beat
- **THEN** 每个 mover 的单段位移 SHALL ≤ 其 `speed × beat.dt` + `SAME_TEAM_MIN_DIST_M`（多轮扫掠的累积有界，不得横穿球场）

#### Scenario: 零 RNG 确定性
- **WHEN** 同 seed 同 config 两次模拟
- **THEN** 事件流（含分离后的坐标）完全一致（由 golden master 全流哈希守护）

#### Scenario: 跨队不适用
- **GIVEN** 抢断瞬间防守者与被抢者（跨队）结算到 `subject_end/carrier_end`
- **THEN** 该跨队分离 SHALL NOT 受同队 2m 约束（同队间距只作用于同队 pair）

#### Scenario: 状态与事件一致
- **GIVEN** 任一段边界结束
- **THEN** 每名未罚下球员的 `st.pos` SHALL 等于其最近一次发射位置（位置缓存 `last_emitted`；稀疏判据见 `last_emit`），不得出现状态与 viewer 所见错位

### Requirement: 球相关队形目标

引擎 SHALL 为每名球员计算目标位置 = 角色站位基准 + 队形偏移（随球位置、控球阶段、球侧变化），使球队呈现整体伸缩/平移而非独立人偶回位。**门将 SHALL NOT 走本队形目标**——其目标由**门将出/退律**单独计算（见「门将随球出/退」Scenario）。

#### Scenario: 防线随球前压/回撤
- **GIVEN** 球推进到前场
- **THEN** 防守方后卫线（防线 = 每队离己方门线最近的 4 名外场球员，**按 default_lineup 基准站位定静态身份，非逐 tick 动态重选**，不含门将）目标位置随球前压（push up）：目标 = `clamp01(clamp(base + shift + press + push, base, ball)).clamp(0.04, 0.9)`（末段为 P7 的"不顶门线/不进小禁区"钳制）沿己方进攻方向——home 攻左→右取 `min(球位, …)`、away 攻右→左取 `max(球位, …)`，**且不下穿角色基准 `base`**；球回撤时防线回收（drop back）；门将不参与防线前压（**不走本队形目标**）。**注意**：球位于该防线基准之后（球 x < base.x）时以 `base` 为准，此时目标可在球之前（地板优先于"不得越过球"）

#### Scenario: 全队随球侧平移
- **GIVEN** 球在球场左半
- **THEN** 外场球员目标位置向左偏移（ball-side shift，连续映射 shift ∝ ball_x−0.5，非二分切换），保持球侧紧凑；纵向同向随球压缩（y 偏移 = (ball_y−0.5)×`SIDE_SHIFT_FACTOR`×0.6）；门将不参与球侧平移（**不走本队形目标**，其横向按 `GK_TRACK_Y` 跟球，见下）

#### Scenario: 控球阶段压上
- **GIVEN** 己方处于 attack phase
- **THEN** 外场球员目标位置前压（门将不走本队形目标）；己方处于 defend phase 时回收（压上由 phase 驱动，不绑定瞬时持球状态——松散球期间 attack 方仍前压）

#### Scenario: 门将随球出/退
- **GIVEN** 引擎产出 `beat` 事件的 `movers` 数组（`id` = 0 / 21 的门将项，`action` = `keeper_return`）
- **THEN** 门将的目标位置 SHALL 由**球距本方门线的距离**决定，SHALL NOT 是常数：
  门将距本方门线 = `max(GK_COME_OUT_INTERCEPT_M + GK_COME_OUT_SLOPE × 球距本方门线, GK_COME_OUT_FLOOR_M)`，
  横向 `y = 0.5 + (球 y − 0.5) × GK_TRACK_Y`。⇒ 球越远、门将站得越出；球贴本方门线时钳在地板 `GK_COME_OUT_FLOOR_M`。
- **AND** 两个系数 SHALL 来自真实语料（22 场：Metrica 2 + SkillCorner 20）的**观测分箱中位最小二乘**
  （斜率 `0.2440`、截距 `−0.4632`；地板 `2.0` 取真实 q10 之下的保守值），
  SHALL NOT 由引擎现状标定。
- **AND** 本改动 SHALL NOT 改 `GK_SPEED_MS`、`keeper_return` 这个 action 名、
  同队间距分离，或任何其它常量。`DEAD_ZONE_METERS` 的「到点冻结」语义由本 change 的 C1 运动层删除
  （见 `match-engine` 的「每球员连续运动状态」）；门将同受到达半径/制动约束，不再有 2m 静区。
- **AND** **代价 SHALL 与实现一同记录，且每条读数 SHALL 带【树】与【口径】标签**——
  下面三条一律是**落地树（M5 + M1b，`672ea33`）**的读数：树不同则数不同、**机制画像也不同**，
  SHALL NOT 跨树搬运（早期记录里的 `<2.2 m` = `2/12/61`、`<5 m` 比值 = `29×/32×/28×`
  是 **M1b-only 树**（base + M1b patch）的读数，**不在本规格口径内**；两者在落地树上分别是
  `79/29/19` 与 `40.5×/30.0×/23.0×`）。
  (i) L2「门将贴门线」余量由 1.78×（节点表口径）降到 **1.65×**
  （300 seed，射门瞬间 `keeper_x` 离最近门线 max **9.55 m** vs 门限 15.75 m，0 违例）；
  (ii) 门将↔队友 `<5 m` 频次 **40.5× / 30.0× / 23.0×** 基线（seed 42/1/7，0.2 s 插值帧口径）；
  (iii) 同口径下 `<2.2 m` 对数 **79 / 29 / 19**。
  ⚠️ **出处与可自证性**：(ii)(iii) 的值出自**独立审阅 B 的自建探针**（`REVIEW-B.md §3.3`，探针**未入库**）
  ⇒ **本仓内不可自证**（方法可自证：同一支探针在 base 与 M1b-only 两棵树上的读数与旧记录逐位相同，
  而落地树行不同）。(i) 的 `15.75 m` 是可自证的算术（`0.15 × PITCH_LENGTH_M`），`9.55 m` 与 `1.65×` 同出一处审阅。
- **AND** **分离线未被越过这条结论 SHALL 带口径写**：上面 (ii)(iii) 用的 **0.2 s 插值帧**口径
  在两拍之间做线性插值，会切角、造出「两人交叉」的**帧间插值伪影对**；
  **tick 口径**（`state_snapshots` 逐拍 22 人位置）下三 seed 的最小同队间距恰 = **2.200 m**，
  且 `< 2.14 m` 与 `< 2.0 m` 的**对数全为 0** ⇒ **分离目标线在引擎自己的拍上从未被越过**
  （`spacing-sweep` 仍 0 findings）。⇒ 两种口径 SHALL 并列写明，SHALL NOT 把插值帧的对数
  直接读成「越过了分离线」。
- **AND** 「门将挤队友 → 外场被推开」这条**因果未做消融**（REVIEW 独立 dump 首处外场分歧，
  核到的是**球位驱动**：偏移比 0.28 = `(1−FORM_MIX_X)·SIDE_SHIFT_FACTOR + FORM_MIX_X·FORM_TRACK_X`，
  不是门将推移）⇒ SHALL 记为**解释**而非已证因果。

#### Scenario: 防橡皮筋
- **WHEN** 每段边界更新目标
- **THEN** 移动受速度/加速度/制动的上限约束（见「确定性单步运动积分」）；目标进入到达半径时 `v_des=0`、按 `a_brake` 减速，**不再有 `DEAD_ZONE_METERS` 的「到点整拍冻结」语义**；目标点间距约束（repulsion，作用域 = 同队内部，在队形/close_down 目标后施加最小间距修正；**最小间距 = `SAME_TEAM_MIN_DIST_M` = 2.2m，米制**——P34（#53）起判定与推开都走米制（`same_team_dist_m` + `separate_pair_m`），与 detector `player_overlap` 口径一致；旧归一化欧氏口径在 105×68 球场上 y 方向只保证 1.36m。间距 < 阈值的同队球员对沿连线推开至阈值，确定性迭代 ≤3 次；速度修正计入总向量预算 `|Δv_total| ≤ A_MAX·SIM_DT`，不可行时置 `constraint_infeasible`；carrier 不参与 repulsion——其位置由 main 带球轨迹决定），避免两圆点重叠；运算顺序：先到达半径判定，后 approach-rate cap 限幅

### Requirement: 控球阶段与攻防转换

引擎 SHALL 维护每队**基础 phase（attack/defend）+ transition 叠加窗口（transition_active 布尔）**；球权易主（抢断成功 / 射门被扑住（save-caught）——`TransitionSource` 的仅有两个来源）时触发固定 `TRANSITION_TICKS = 4` 的 transition 窗口（**tick 仍指 decision 拍 `DECISION_DT`，即窗口 = 2.0s**）：**窗口内的 decision 拍只产 main + movers、不走机会评估（因此不掷新高亮）**；新进攻方全队前压（经 `formation_target` 的 `press` 在窗口内放大 2× 经 movers 表达），新防守方回撤并就近收缩。

#### Scenario: 抢断成功触发反击
- **GIVEN** 一次抢断成功（球权易主）
- **THEN** 触发 transition（固定 `TRANSITION_TICKS = 4` 个 decision 拍）：tackle 高亮起点即武装 transition（tackle 高亮时长 1 个 decision 拍覆盖 `[T, T+DECISION_DT)`）；松散球自 `t_end=T+DECISION_DT` 产生，窗口内的 decision 拍只产 `beat.ball` + movers、不走机会评估；**main v11 实测拾取恒发生在 T+4（C1 必须重测；该实测值不是契约）**（`LOOSE_MAX_TICKS = 2` 只封顶球的滚动、不封顶追逐，追逐者每个 decision 拍走 `RUN_SPEED_MS`；拾取 decision 拍顶部窗口已被清除）——故 tackle 路径下**不存在"新持球者在窗口内前插"这一可见行为**（`carrier_move` 的反击前插分支只对窗口内持球者生效，而该路径下窗口内无持球者）；新进攻方队形前压（`formation_target` 的 `press` 窗口内放大 2×，经 movers 表达），新防守方整体回撤并**就近 2 名外场防守者收缩（close_down，执行者 = 距目标最近且非 carrier 的 2 名，确定性平局按 id 小者；目标 = 球位——tackle 源恒取 `st.ball_pos`，即松散球位置；收缩不进入拾取半径；原持球方"回位" = 不参与拾取竞争（不追球抢球），但按 close_down 向目标侧收缩/压迫，非静止不动）**

#### Scenario: 射门被扑救触发反击
- **GIVEN** 一次射门被门将扑住（save-caught，球权易主）
- **THEN** saved shot 的调度 `t_end := save_t`（精确扑救锚点；`x2/y2` 只是门线投影）；**状态在 `P_end=ceil(t_end/SIM_DT)·SIM_DT` 提交 save-caught 并武装 transition**（`save_t→P_end` 零速保持、不发新事件/decision）；transition 从 `P_end` 后的**首个 decision 边界**起算：门将持球 → main 恢复（P4 D12）；**门将 carrier 不参与"前插"**（前插只作用于外场球员，门将持球在门线零位移/短带，**transition 窗口结束后回到正常开放比赛的机会评估（自然 deadline，钳制 [3,12] 个 decision 拍，门将另有 `GK_DEADLINE_BONUS_TICKS` 放宽）；门将持球走出球档，直接掷 pass 高亮出球**）；新防守方整体回撤 + **就近 2 名外场防守者 close_down（执行者 = 距目标最近的 2 名外场球员，排除门将 / carrier / 罚下者，确定性平局按 id 小者；save-caught 源的目标 = `attacking_forward`——新进攻方中最靠其进攻方向球门的球员，即门前/禁区前沿的对方球员；收缩不进入拾取半径）**，transition 窗口从武装 decision 拍起算

#### Scenario: 射门扑出反弹不触发 transition
- **GIVEN** 一次射门被门将扑出（save-rebound）
- **THEN** 不触发 transition——进入普通松散球（P4 D11，**双方可争**，追逐者 = 距球最近者），拾取后 phase 按球权刷新（原进攻方补射拾取 → 继续 attack；防守方拾取 → 回 defend）

#### Scenario: 松散球期间 phase 按易主后归属
- **GIVEN** 球权易主后的松散球阶段（无人持球，新持球者尚未拾取）
- **THEN** 两队基础 phase 按易主后归属：新进攻方（抢断方/扑救方）为 attack、原持球方为 defend（transition_active 叠加），transition 窗口不因松散球中断；新持球者拾取后按球权刷新（save-rebound 未易主则沿用易主前归属，拾取后按实际拾取方刷新）

#### Scenario: transition 期间不掷新高亮
- **GIVEN** transition 进行中
- **THEN** transition 期间**不开启行动机会**（该 decision 拍只产 main + movers，不走机会评估），因此不再掷新高亮（保证反击窗口完整可见）；**窗口结束后恢复正常机会评估**（自然 deadline 驱动，无独立 hold 计数）；球权易主 → 新 carrier 的机会在其持球段起始处重新起算

#### Scenario: transition 窗口结束
- **GIVEN** transition 窗口（4 个 decision 拍）结束后
- **THEN** 每队回到 attack/defend 阶段（按球位置/持球方），队形目标恢复正常

### Requirement: 射门与抢断的体量带（L1 体积，真实量级）

引擎 SHALL 使普通射门与抢断的**绝对体量**对齐真实联赛量级（多 seed ≥200 聚合）。
本 requirement 取代先前隐含在 `l1_shot_result_distributions` / `l1_tackle_dilution_and_slot_mix`
里的**压缩态体量带**（原射门带 `[6,11]`、原单场角球上界 `12`）——那些带的语义是
「引擎无二次进攻链，射门设计上低于真实」，该前提已被 #104 证伪（射门体量只是一个可调常量）。

**带的推导 SHALL 来自真实侧分布，SHALL NOT 照引擎现状配**（「按现状标定」是本 requirement 要消除的对象）。
推导口径：真实侧样本按 90 分钟归一、**逐场算再平均**，带 = `mean ± 1.5·sd`。

体量 SHALL 由**既有常量**产生（射门频率 `OPEN_PLAY_SHOT_ENGAGE_SHIFT`、抢断倾向
`BASE_DEF_TACKLE`、犯规倾向 `BASE_DEF_FOUL`），SHALL NOT 依赖任何事件类型配额或固定节拍；
抢断的抬升 SHALL 与射门一起做（`volume-compensation.md` §2.4：体积是一组缺口，
只抬射门会让 shot/tackle 越界）。

#### Scenario: 普通射门体量
- **GIVEN** 引擎以 200 个 seed × 90 分钟模拟（seeds 401..600）
- **THEN** 普通射门（非头球）`shot` 事件 / 场 SHALL ∈ **[14, 29]**
  （推导：StatsBomb Open Data 大五联赛子集 n=170，mean **21.64** / sd **5.03**，`mean ± 1.5·sd` = [14.09, 29.18]）
- **AND** 引擎当前读数 **17.10** 落在带**下沿**（距下界 3.1）——这是**如实结果**，
  SHALL NOT 为让它居中而下压带的界

#### Scenario: 抢断体量
- **GIVEN** 引擎以 200 个 seed × 90 分钟模拟
- **THEN** `tackle` 事件 / 场 SHALL ∈ **[24, 50]**
  （推导：同上的大五子集 n=170，`Duel` 中 `type=="Tackle"`，mean **36.90** / sd **8.87**，`mean ± 1.5·sd` = [23.60, 50.21]）
- **AND** 口径对齐：StatsBomb `Duel/Tackle` 含**成功与失败两态**（`Success In Play`/`Success Out`/`Lost In Play`/`Lost Out`），
  与引擎 `tackle` 事件（`TACKLE_SUCCESS_RATE=0.5`，两态）**同口径**；
  WhoScored 的「~30（15-17/队）」是**成功抢断**口径，SHALL NOT 作为本带的依据

#### Scenario: 单场角球上界（数量级护栏）
- **GIVEN** 引擎以 **200** 个 seed × 90 分钟模拟（seeds 401..600，与 `l1_tackle_dilution_and_slot_mix`
  的 L1 窗口一致——这是**运行时门的口径**）
- **THEN** 单场 `detail="corner"` 的 pass 计数 SHALL ≤ **26**
  （Phase 0 重锚：`ceil(2.5 × 真实均值 10.27) = 26`；200 场基线实测 max = **18**，余量 8）
- **AND** 26 是 **provisional 数量级护栏**（2.5× 真实均值），SHALL NOT 被当作真实分位/真实上尾；
  真实逐场分布与真实上尾本仓不可得（StatsBomb 事件未入库），3000 场真实上尾重定仍欠账
- **AND** 本上界的语义 SHALL 是「不塌缩 / 不爆炸」的**数量级护栏**，SHALL NOT 被当作真实拟合
- **AND** 旧界 `≤15` 已退役：它定在旧低体量引擎（均值 3.44/场）上，相对真实均值 10.27 仅 1.46×，
  真实量级的 200 场峰值必然顶破（基线实测 18）

#### Scenario: 体积抬升不引入崩溃
- **GIVEN** 引擎以 200 个 seed × 90 分钟模拟
- **THEN** `crashedSeeds` SHALL = 0

### Requirement: 涌现频率带的经验体量守卫

删槽位后事件频率由状态涌现，各类事件的经验体量带 SHALL 按**涌现实测值**重新标定并记录依据（原槽位配额是虚高来源，SHALL NOT 作为频率目标）；带 SHALL 只守「某类事件塌缩/爆炸」，SHALL NOT 退化为配额断言。方向性（而非固定数量）的断言 SHALL 优先。

#### Scenario: 出界通道承重守卫
- **GIVEN** 引擎以多 seed 模拟 90 分钟比赛
- **THEN** 场均界外球（`detail="out_sideline"`，由 pass_risk 出界通道产出的界外球重开）SHALL 落在声明带内——该带是出界通道的**承重守卫**（通道失效时界外球由 8.74/场 崩至 ~0.06/场）

#### Scenario: 角球派生带按涌现重标定
- **GIVEN** 引擎以多 seed 模拟 90 分钟比赛
- **THEN** `detail="corner"` 的 pass 场均 SHALL ∈ **[6.68, 13.86]**
  （Phase 0 真实锚定：真实 ~10.27/场，出处 `p104-volume-recalibration/design.md` §D5.3 +
  `research/2026-08-23-match-realism-testability/report.md` 行 132/24；本带是 D11 #4 的**例外**——
  按真实锚而非涌现实测值重标定）
- **AND** 带宽是**工程宽度** `×[0.65,1.35]`（沿用同 requirement 射门/抢断真实拟合带的相对宽度：
  `10.27×0.65=6.6755→6.68`、`10.27×1.35=13.8645→13.86`），SHALL 在能取得真实逐场分位后
  以真实分位替换；SHALL NOT 被当作真实分位带
- **AND** 下沿 6.68 同时是塌缩守卫：出界通道置 0 时角球余 1.33/场，远低于下沿
