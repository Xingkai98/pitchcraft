# S5b-a probe：可达性修复的几何读数（落盘 note）

本 note 是 C1a S5b-a 相关代码注释的**数字出处**。`engine/src/lib.rs` 与
`engine/src/motion.rs` 的关键读数以本 note 为准；常量值/结构值（如 `DECISION_DT`、
扫描段数）允许在代码注释中重复。本 note 按「仓内可复算」与「probe 实测但未落盘」
**分节**记录，同一段不混用两种标准。

## 1. 树状态与方法

- 基线：`HEAD 4ddc4b6`（`feat(p1): C1a S4 — 高亮前视/参与者 movers + S4.1G 通用预测分离`）。
- S5b-a probe 树：**历史 B（修复前）** 纯新增（`lib.rs` 530 行 / `motion.rs` 15 行，
  共 545 行；**外部记录，未入库/本仓内不可自证**）。
- probe 补丁落盘为 `/tmp/s5ba-current.patch`
  （sha256 `68dc5ea912a89c7dad6e1d4b8563e77dc38da928308fc46ebef7117f45dd7fc0`；
  **外部文件，未入库/本仓内不可自证**）。
- B 树修复前（545 行）的 diff 另存 `/tmp/s5b-b.patch`
  （sha256 `3c1d77692e9fd837fd468e62c079bd48d6ca2e15ce6a979d20dad61055d30d9c`；
  **外部文件，未入库/本仓内不可自证**）。
- 方法：
  1. **几何量**：临时 probe 测试直接调用 `motion::step_motion` 的同一积分器（零 RNG；
     10Hz 完整子步 + 余数步；零速起步、`precision_arrive=true`），按目标类型分别取
     「到达律」与「追远目标」两条路径的终点位移/末速。
  2. **行为量**：`tmp_s5ba_variant_probe`（8 seed × 全场，release 构建）逐候选统计
     `cand/att/rej/settle`；输出在 `/tmp/s5ba_var_v4.log`、`/tmp/s5ba_var_v5.log`
     （外部日志，未入库）。
  3. probe 代码与原始几何读数输出**只存在于会话/`/tmp`，没有入库**；因此 §3 的每条
     都按「本仓内不可自证」处理，而不是与 §2 的仓内常量混写。

## 2. 仓内可复算的读数

以下数字的全部操作数都在仓内，可按给定算式逐位复算。

### 2.1 归一化间距 → 米制

- 归一化间距常量：`TACKLE_SETTLE_GAP_NORM = 0.03`（`engine/src/lib.rs`）。
- 场尺寸：`PITCH_LENGTH_M = 105`、`PITCH_WIDTH_M = 68`（`engine/src/lib.rs`）。
- 米制分量：`0.03 × 105 = 3.15 m`（x 向）、`0.03 × 68 = 2.04 m`（y 向）。
- 既有测试硬门：`0.9 × TACKLE_SETTLE_GAP_NORM = 0.027`（`engine/src/lib.rs` 的
  `tackle_settle_endpoints_separated` 等断言按该乘积计算）。
- `TACKLE_SETTLE_REPAIR_OFFSET_M = 3.4` 的取值依据：每侧外移需覆盖最远米制分量
  `3.15 m` 并留余量；它只是**外移候选距离**，不是间距保证。

### 2.2 零速起步的净位移（`HIGHLIGHT_T_MAX_S` 复算）

操作数（均在仓内）：

- `A0 = 6.4`（m/s²）、`S0 = 9.8`（m/s）、`SIM_DT = 0.1`（s）：`engine/src/motion.rs`。
- 目标速度上限：`MotionMode::Chase` 的 `speed_cap()` = `BALL_LOCAL_SPRINT_MS = 6.8`（m/s），
  见 `engine/src/lib.rs` / `engine/src/motion.rs`。
- 积分顺序：半隐式 Euler（第 6 步位置用加速后的速度乘 `dt`），与 `step_motion` 一致。

复算（Python，可直接重复）：

```python
A0, S0, dt, cap = 6.4, 9.8, 0.1, 6.8
for T in (1.0, 1.1, 1.2):
    v, x = 0.0, 0.0
    full, rem = int(T / dt + 1e-9), T - int(T / dt + 1e-9) * dt
    for _ in range(full):
        v = max(v + min(cap - v, A0 * (1 - v / S0) * dt), 0.0)
        x += v * dt
    if rem > 1e-9:
        v = max(v + min(cap - v, A0 * (1 - v / S0) * rem), 0.0)
        x += v * rem
    print(T, round(x, 4), round(v, 4))
```

| T (s) | 净位移 (m) | 末速 (m/s) |
|------:|-----------:|-----------:|
| 1.0 | 2.9127 | 4.8121 |
| 1.1 | 3.4265 | 5.1378 |
| 1.2 | 3.9707 | 5.4423 |

⇒ 注释里的「约 2.9 / 3.4 / 3.9 m」是本表三行的四舍五入；操作数即 `MotionMode::Chase`
（cap `6.8 m/s`）、`A0=6.4`、`S0=9.8`、10Hz（`SIM_DT=0.1`）。

### 2.3 180° 掉头时间

`π / MAX_TURN_RATE = π / 4 ≈ 0.785 s`（`MAX_TURN_RATE = 4.0 rad/s`，
`engine/src/motion.rs`）；注释里的「~0.8s」即此式的四舍五入。

## 3. S5b-a probe 实测（本仓内不可自证：probe 读数未落盘）

以下 1–4 是 S5b-a probe 的实测读数，但 probe 代码/原始输出**没有入库**，
也未保存为可复核的落盘日志；第 5 条是 S5b.1 计划/待验证（非实测）。逐条标注：

1. **到达律 vs 追远点（0.8s / 1.98m）**：**本仓内不可自证（S5b-a probe，未落盘）**。
   读数：0.8s、端点距离 1.98m 时，`ArriveMode::Settle` 式到达律在同一积分器上净移
   **1.67m**；追远目标（impact 穿行）净移 **1.98m**。
2. **分离修正推过 mode cap**：**本仓内不可自证（S5b-a probe，未落盘）**。
   读数：`A_MAX·dt` 预算内的分离修正可把提交速度推过 `mode_cap` 约 **+0.5 m/s**。
3. **反向「回撤」方向的净位移**：**本仓内不可自证（S5b-a probe，未落盘）**。
   读数：高亮入口零速 + 保留 heading 时，原「回撤」方向在 **1.2s** 内只净移约 **1.1m**，
   端点间距仍小于 §2.1 的归一化测试硬门。
4. **上下文（外部日志）**：`/tmp/s5ba_var_v4.log`、`/tmp/s5ba_var_v5.log` 的 `[V]` 行
   保存了 8 seed 的候选/尝试/拒绝/结算修复计数；**本仓内不可自证（外部日志，未入库）**。
5. **S5b.1 计划/待验证（非 S5b-a 实测）**：连续运动下 **0.5s**（0.5s = DECISION_DT）
   tackle 计划“几乎总要”外移/延长才能达到 **≥0.03** 归一化间距（0.03 的常量出处见
   §2.1）。本条是 S5b.1 的计划性判断，**本仓内不可自证（S5b.1 计划/待验证）**。
