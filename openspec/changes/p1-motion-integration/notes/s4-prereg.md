# S4 RestartPrep 贴墙 stand「结果门槛」定向修 — 预注册（2026-12-09）

> 本文件在实现与跑窗之前落盘。触发谓词、作用域、验收判据、失败即停四条此后不得改动；
> 本轮只实现一次，失败即回退 S4（到 `7c452ab`），不带红进 S5b，不做 waiver。

## 0. 背景与已否决候选

- base S4：A 601–800 红 —— seed 684，`proj=3, sep_inf=2, min=-0.0460m`，pair (13,14)，
  `wall_near=true`，t≈1475.1（S4 预注册门）。
- 候选 A′（贴墙 fixed point 的 stand 恒加 0.60m、推挤 3→6 轮，目标层）：
  601–800 修好（0/200，min +0.0497 seed765），但 401–600 出现 **seed493 新红**
  （`proj=1, sep_inf=1, min=-0.0181m`，pair (1,4)，`wall_near=true`，t≈1093.7）。
  broad A（所有重开都加余量）在 401–600 的失败读数与 A′ **完全相同**。
- 结论：A′/broad 是全场改流（把红从 684 移到 493），记为 **rejected**。
- 关键事实（seed684 trace）：失败的 pair (13,14) **不是重开走位者**（走位者 player=11，
  角球 (0,1)→stand≈(1.89,66.78)m，ticks=4 在等待）；pair(13,14) 是两名去队形目标的球员
  （targets (5.25,34.68)/(2.1,39.44)m，Sprint），贴边 x=0。A′ 修好 684 靠的是走位者
  stand 变化引发的**全场轨迹变化**，不是局部修复该 pair。故本轮用「结果门槛」把改流面
  限制到干跑判定为「投影层在一个 SIM_DT 内修不好」的 stand 点。

## 1. 触发谓词（唯一实现；不再窄化）

在 `restart_prep` 走位期每个 decision 的站立点规划处：

1. 用 **base 原算法**（3 轮推挤，`want = SAME_TEAM_MIN_DIST_M + 0.05 = 2.25m`，贴墙固定点
   先向场内退 2.25m）计算 base stand `S0`（米制）。
2. **零 RNG 干跑**（只读，不写任何状态、不掷骰）：对同队、未罚下、`id != player` 的每名队友 i：
   - `p_i = st.pos_m[i]`，`d = |S0 - p_i|`。
   - 若 `d >= 2.2m - 1e-9`：跳过（投影层不会触发硬门）。
   - `gap = 2.2 - d`；`u = (p_i - S0)/d`（`d < 1e-9` 时取 `u=(1,0)`，与
     `motion::metric::separate_pair_m` 的退化分支一致）。
   - 可动性（与投影层同判据）：
     `movable_a = !(near_pitch_wall(S0) && direction_hits_wall(S0, -u))`（走位者），
     `movable_b = !(near_pitch_wall(p_i) && direction_hits_wall(p_i, +u))`（队友）。
     `near_pitch_wall` = 距边 ≤0.25m；`direction_hits_wall` = 位置在边界上且方向指向场外。
   - 份额（与 `separate_pair_m` 一致）：双可动 0.5/0.5；单可动 1/0；双不可动直接判不可行。
   - **SIM_DT 位置预算** `B = A_MAX * SIM_DT^2 = 8.0 * 0.1^2 = 0.08m`（投影层单子步
     位置修正上限）。若 `gap * share_a > B + 1e-9` 或 `gap * share_b > B + 1e-9`，
     该 pair 判为「一个 SIM_DT 内投影层修不好」。
3. **门槛打开（gate ON）当且仅当存在任一「修不好」的同队 pair。**
   （干跑只判定「投影层结果是否可恢复」；仅触发但可在一个 SIM_DT 内修好的 pair 不打开门槛。）
4. gate ON：用同一算法但 `want = 2.2 + 0.05 + 0.60m`、贴墙退让步长同样 +0.60m、
   推挤轮次 6，得到 margin stand。
   gate OFF：返回 `S0`；实现上用同一参数化函数取 `extra=0.0`、`rounds=3`，
   算术与 base 逐位相同（`x + 0.0` 为精确恒等；轮数相同）。

## 2. 作用域

- 仅 `advance_restart_prep_decision` 的**走位目标刷新**使用门槛版本；且仅当走位者在
  base stand 的 `ARRIVE_RADIUS_M = 1.0m` 之外（仍在走位）时才评估干跑。
  已到位（等待角球包抄/发球）时返回 base stand，不评估门槛——保持发球时机语义不变。
- `emit_corner_kick` / `emit_throw_in` / `emit_free_kick` 的 settle 目标继续用
  base `restart_stand_point`，**不变**。
- 无 seed/kind 特判；零 RNG；干跑纯读。
- 不改：贴边预测提前量 W=0.85、2.2m 硬门、A_MAX、普通 pair 0.4m、W waiver、
  decision cadence、概率常量；不改 golden/MODEL_VERSION。

## 3. 验收判据（任一红即停）

1. **四窗**（现有 runner，逐 seed 200 个）：
   401–600 / 601–800 / 801–1000 / 1001–1200 每窗 `proj=0 && sep_inf=0 && min margin > 0`。
2. **新独立窗 1401–1600**（未使用过）：同样 0/200 且 min > 0。这是最终确认。
3. **绿窗流逐字节不变**（base 绿窗 = 401–600、801–1000、1001–1200）：
   - 窗口 runner 对每个 seed 计算 `events_to_json` 的 sha256，并输出
     `stream_digest = sha256(concat("seed:sha\n"))`；
   - 先在 **clean base**（同一测试 harness）上跑四窗记录 digest，再在修复版上复跑；
   - 三个绿窗 digest 必须逐字节相同；任一不同 → 停（说明门槛误触发/实现改流）。
   - 同时报告 `gate_checks` / `gate_on` 计数：绿窗 `gate_on` 应为 0；若 digest 相同但
     `gate_on>0`，报告异常但不静默。
4. **回归** `s4_restart_prep_wall_seed684`：base 红（seed684 `proj>0/sep_inf>0/min<0`），
   修复后绿（0/0/min>0）。
5. **变异**：
   - 干跑恒 false → 回归应红（复现 684）；
   - 干跑恒 true → seed493 单 seed probe 应复现 401–600 新红读数
     （`proj=1, sep_inf=1, min≈-0.0181m, pair(1,4)`），或说明为何不同。
6. **既有门不回退**：20-seed、p53 三硬门、p6、l2、p124/p16/p17b 迁移。
7. 不改 golden/MODEL_VERSION；不 commit。

## 4. 失败即停

- 若 seed684 回归仍红（门槛未在该处打开或打开后无效）→ 停止，不尝试第二个谓词/不窄化。
- 若四窗或 1401–1600 任一红 → 停止，不继续调参。
- 若任一绿窗 stream digest 变化 → 停止，不继续窄化。
- 报告以上证据后，由 owner 决定回退 S4 到 `7c452ab`。

## 5. 结果（跑后追加，2026-12-09；不改写上面的预注册）

- **回归失败即停**：seed684 实跑 `gate_checks=97, gate_on=0`，
  `proj=3, sep_inf=2, min=-0.0460m`，与 base 完全相同 → §4 第一条触发，停止。
- 原因：seed684 的失败 pair (13,14) 不是重开走位者（走位者 player=11），base stand
  (≈(1.89,66.78)m) 周围没有任何同队队友落在 2.2m 内；干跑结果永远是「可恢复」，
  门槛没有可打开的时刻。`预演该 stand 点` 不能预测/修复这个失败点。
- seed493（A′ 的 401–600 新红点）在真实门槛下：`checks=149, on=0`，
  `proj=0, sep_inf=0, min=+0.2000m`（base 绿，门槛 no-op）。
- 干跑 no-op 证据：`s3c_stream_fingerprint_guard` 8 seed 全流哈希/计数与已记录值一致；
  13 条原 S4 测试、`full_match_same_team_spacing_ge_2m` 全绿。
- 变异（预注册 §3.5）：
  - M1 恒 false → seed684 仍红（`proj=3, inf=2, min=-0.0460m`，复现 base）。
  - M2 恒 true（仅走位期）→ seed684 绿（`proj=0, inf=0, min=+0.2096m`）；
    **seed493 也绿**（`proj=0, inf=0, min=+0.1982m`）——A′/broad 的 493 红依赖
    **发球/settle 路径**的 stand 余量，不是走位目标路径。故 M2 不能复现 493 红，
    按 §3.5「或说明」记录；但这不改变结论：真实门槛不打开，684 不修。
- 未跑四窗/新窗：601–800 由构造仍红（门槛 no-op），四窗判据不可能满足；
  按 §4 停止，不窄化、不换谓词。
- 基线窗 digest（clean base、同一 harness，供后续复核）：
  401–600 `cc3f5903bb7d83b76fe8ddc81120b4d78e0accd1e211b88c8a1e710c8b3c1529`；
  801–1000 `99fab0d2af73ad7afa515e8bd11cce6958a64e5f21530862c11d5e53bff7584d`；
  1001–1200 `bf706b81c7cb20e05a0f5d97ca911d35b15f1eeb1d14ff0304e6a0de3f32b643`；
  601–800（红）`5431a6d98ecb2b94319c8d38584669324f55b6a910d960b5b71763b5f9bebacc`；
  1401–1600 base 亦绿：`proj=0, sep_inf=0, min=+0.0497m`（seed1401），
  digest `f7aa79ae8798594872aefff884d415c5dc1e5535fa91be3e52ba824d27c0cabf`。
- 工作树已恢复为 clean base S4（`engine/src/lib.rs` 仅 S4 实现，`motion.rs` 与 HEAD 相同）；
  本轮实验未 commit。A′ 维持 rejected。按 owner 决定回退 S4 到 `7c452ab`。
