# BUG-0001 — seed7 @ `FOUL_PRESS_DIST_M=6.1`：Loose 追击被远距 pair 预测分离推离，比赛停摆 4548.5s

> **数字出处口径**：本记录的实测数字来自本次实现树/诊断树的 `/tmp` 日志与 release
> 测试输出（命令见 §5/§9）；`/tmp` 日志**本仓内不可自证**，重跑命令即可复核。诊断
> 原始读数见 `/tmp/seed7_61_diagnosis.md`（外部材料）。

- 状态：**FIXING**（修 bug 优先路线：`LOOSE_LIVENESS_DECISIONS=240` = 120s；
  seed7 @6.1 pass=944 / shot=17 达标；S3C 8-seed 0 触发、旧 pin 保持；
  A 五窗已显式重锚并复跑确认；未 commit，待审阅后落 commit）
- 严重度：major（C1a F2 标定 6.1 的停止依据；引擎 liveness 缺陷，任何阈值/seed 可达）
- 代码 tag：无 annotated tag（复现树为未提交状态）
  - base commit：`6f4f8bb9d089ade28fee418b504634f0fb008305`
  - 实现树：`/root/code/pitchcraft-looseguard`（detached HEAD `6f4f8bb`，未提交改动
    `engine/src/lib.rs` + 本记录/note；**不 commit**）
  - 诊断树：`/root/code/pitchcraft-f2cal-v2`（detached HEAD `6f4f8bb` + 未提交
    `FOUL_PRESS_DIST_M=6.1` diff / test-only harness）
- 发现：2026-12-12，工作树 `/root/code/pitchcraft-f2cal-v2`；
  全量默认 lib 日志 `/tmp/f2cal2_default_lib.log`
- 影响阶段：C1a S3c/S5b.2b → F2 标定 v2

## 1. 现象

`tests::simulate_produces_minimal_match`（seed 7，5400s，release）在
`FOUL_PRESS_DIST_M=6.1` 下：

- 事件流：pass=162 / foul=5 / tackle=10 / shot=0 / corner=0；
- 最后一条非 beat 事件 `t=851.5s`（tackle success），到终场 `5400s` 的非 beat
  事件间隔 **4548.5s**；
- 同 seed 其它阈值正常：6.7 pass=948 / 非 header shot=14；6.4 975/11；
  5.9 966/19；6.2 979/17；6.0 965/19；
- 6.1 的完整事件流 sha256 为
  `e603fbcfb1087bfd010f6603d29f38f492003942c362eb16889dc09481dae10b`
  （6.1 诊断基线；**不是**官方 6.7 S3C seed7 pin `4e0b978e…`——同名不同树）。

## 2. 环境与代码版本

- 机器：Linux 6.8.0-147-generic，4 核；release；
- 工具链：rustc/cargo 1.100.1；
- 配置：`MatchConfig { match_duration_seconds: 5400.0, demo_mode: false,
  model_version: MODEL_VERSION }`；
- 实现树源码 sha256（冻结后实测）：`6ca45d940ccb7f984dc4c647b990a8eece68f9a55913f0ee5fb9be9b1d5d5c17`。

### 2.1 复现资产（代码/seed 型；本项目无 ROM/存档）

| 资产 | 路径 | sha256 | 入库 | 可用性 |
|---|---|---|---|---|
| 基线源码 | `/root/code/pitchcraft` @ `6f4f8bb` | `lib.rs` 见 git | 是 | 可用 |
| 诊断树 | `/root/code/pitchcraft-f2cal-v2` @ `6f4f8bb` + 未提交 6.1 diff | `lib.rs` `5812d61c…`；`motion.rs` = HEAD `392d69e4…` | 否（worktree） | 可用 |
| seed | `7` / `1820` / 自然 max 扫描 1160 seed / A 五窗 1000 seed | — | — | 可用 |
| 时长/model | `5400s` / `MODEL_VERSION`（11） | — | — | 可用 |
| 6.1 基线事件流 | `/tmp/seed7_6.1_events_base.json` | `e603fb…`（6.1 诊断基线；≠ 官方 6.7 S3C seed7 pin `4e0b978e…`） | 否（/tmp） | 可用 |
| 6.1 健康对照流 | `/tmp/seed1820_6.1_events.json` | `9b75c36e…` | 否（/tmp） | 可用 |
| 现场 trace | `/tmp/f2cal_trace_61.log`、`/tmp/f2cal_motion_61c.log` | `8c4381…`、`3709fd…` | 否（/tmp） | 可用 |

## 3. 证据（文件/字段/值）

1. 事件流 dump（`/tmp/seed7_6.1_events_base.json`）：
   - `t=851.5` tackle success（subject 10，carrier 13，
     `loose_x=0.7184, loose_y=0.9995`）；
   - 首条 loose beat `t=852.5`：ball `(0.7184,0.9995)→(0.7238,1.0)`，之后球滚到
     `(0.7603,1.0)` 并停住；此后无 `main`、无 `pass/foul/tackle/shot`。
2. F2TRACE（`/tmp/f2cal_trace_61.log`）：
   - `post-seg t=854.30`：`loose=(0.74987,1.00000)`，`chaser=10`，
     `pos_m=(78.217,68.000)` → 距离 **0.519m**（`PICKUP_RADIUS_METERS=0.5`）；
   - `post-decision t=854.50`：同一位置，`advance_loose_decision` 因
     `0.519 > 0.5 + 1e-9` 返回；
   - 之后 chaser 沿 `y=68` 继续 `+x`，`t=927.9` 到 `(1.0,1.0)`。
3. F2MOTION/F2PAIR（`/tmp/f2cal_motion_61c.log`）：
   - `a=6 b=10`：`pos=(69.310,46.713)/(78.170,68.000)`，`d_min=0.034`，
     `t_close=5.8671s`，`trigger=3.050`（贴边）；
   - `a=7 b=10`：`d_min=2.647`，`t_close=2.8236s`；
   - 同一子步 `step_motion` 的 `nominal vel=(3.521,0)`（制动生效），但
     `pred_vel=(4.082,0)`（separation planner 把速度加回）。
4. 状态机：`LooseBall.ticks` 在 S3c 段调度下恒为 0（`roll_loose_ball_substep`
   不自增）；`LOOSE_MAX_TICKS` 只在 legacy `advance_loose` 生效。
   `roll_loose_ball_substep` 用 `clamp01` 把球夹在场内，loose 球在 `y=1.0`
   不触发出界。
5. 消融（`/tmp/seed7_6.1_events_ablate852.json`）：只在 `t≥852.4` 忽略
   “当前距离 > trigger 且 t_close > 1s” 的 pair，852.4 前与基线逐字节相同；
   之后 pass=948 / shot=27，比赛恢复。
6. **自然 max 扫描**（guard off，1160 seed）：正常 6.7 流也存在同型长停摆；
   总体自然 max = **3757 decisions = 1878.5s**（seed1133，A 1001–1200）。
   seed1133：`t=3202.0` tackle success（球贴右边线 `y≈0.99`）→
   `t=5086.0` 才出现下一条非 beat 事件（pass），**非 beat 间隔 1884s**。
   完整窗口表见 §9.1。

## 4. 根因链

### 4.x primary cause

`plan_predictive_separation`（`engine/src/motion.rs`）对每个同队 pair 使用
`closest_approach_sq` 的**无界时间**最近点：

```rust
let t_raw = -proj / vv;
let d_sq = (rr - proj * proj / vv).max(0.0);
```

当 pair 当前距离远（10–45m）且相对速度方向近乎平行于两人连线时，`d_sq` 会很小，
而 `t_close` 可达数秒。planner 把这种“未来最近点”当作当前分离违规，对贴边球员沿
边线施加 `+x` 修正。6.1 的 seed7 在 `t=851.5` 产生边线 loose 球；chaser 在
`t=854.5` 以 0.519m 错过 0.5m 拾取半径后，该修正持续抵消 `step_motion` 的制动，
把 chaser 推到 `(1.0,1.0)` 并在角旗附近钉住；最近一次离球 3.02m（`t=1886.7`），
永远无法在 decision 边界进入 0.5m。

### 4.y contributing factors

- 拾取只在 0.5s decision 边界检查 0.5m 半径；chaser 速度约 4.2–6.8 m/s，
  可在一个 decision 间隔内穿过 1m 窗口（本次差 19mm）。
- `Loose` 无 liveness 上限；段调度路径的 `LooseBall.ticks` 不自增，
  `LOOSE_MAX_TICKS` 形同虚设；loose 球被 `clamp01` 夹在边线，不触发出界。
- 贴边 pair 的预测分离门是 `2.2+0.85=3.05m`，与 loose chaser“必须到球点”
  的目标冲突：chaser 被同队 separation 推开，即使硬门 2.2m 并未被违反。
- 不同 `FOUL_PRESS_DIST_M` 的流在第一个跨阈值犯规（`t=5.5/402.0/808.0`）即分叉，
  因此 6.1 的崩溃是混沌流暴露 latent bug，不是阈值附近的连续相变
  （6.0/6.2 同 seed 正常）。
- **有限视野 fix 的反例**：seed1820 @6.1 在有限视野 fix 树上于 `t=4521.0`
  **新引入**同类 Loose 死锁（879s 非 beat 间隔；chaser 最近 1.365m 后被推回
  角旗）。注意：seed1820 在**未修** 6.1 树上正常（pass=966 / shot=18 /
  max gap 19.5s / 最长 loose 11.8s）。⇒ 只截远距 pair 的 horizon 不足以通用修复，
  且可能制造新停摆；必须配 liveness guard + 全窗 loose 时长扫描。

## 5. 最小可复现实验

### 5.1 生产常量 6.7 的构造型单元测试（本片回归门）

```bash
cd /root/code/pitchcraft-looseguard/engine
cargo test --release --lib loose_liveness_guard_forces_pickup_at_threshold \
  -- --nocapture --test-threads=1
```

- 构造：球停在右边线 `(0.76,1.0)`，chaser 10 在 0.519m 外（与 seed7 的 19mm
  越界同形）；其余球员默认站位。
- 无 guard（本片实现前的阶段）：到阈值拍 `Loose` 仍存活 → 红
  （`/tmp/looseguard_red.log`）。
- 有 guard：阈值前一拍仍 Loose；阈值拍（240 = 120s）强制拾取 chaser 10 → 绿。

### 5.2 seed7 @6.1（test-only 覆盖，不改生产常量）

```bash
cd /root/code/pitchcraft-looseguard/engine
cargo test --release --lib seed7_61_loose_liveness_guard_triggers_and_preserves_prefix \
  -- --ignored --nocapture --test-threads=1
cargo test --release --lib seed1820_61_loose_liveness_guard_absent_and_stream_identical \
  -- --ignored --nocapture --test-threads=1
```

`FOUL_PRESS_DIST_M` 生产常量仍为 6.7；6.1 经 `#[cfg(all(test))]` 线程本地覆盖注入
（见 `openspec/.../notes/bug-0001-loose-liveness-guard.md` §2.1）。

### 5.3 自然 max 扫描（guard off，report-only）

```bash
cd /root/code/pitchcraft-looseguard/engine
LOOSEGUARD_SCAN_START=401 LOOSEGUARD_SCAN_END=600 \
  cargo test --release --lib bug0001_natural_max_loose_scan -- --ignored --nocapture --test-threads=1
```

### 5.4 诊断树原复现（外部，本仓内不可自证）

```bash
cd /root/code/pitchcraft-f2cal-v2/engine
cargo test --release --lib -- --exact tests::simulate_produces_minimal_match --nocapture
# 期望（未修）：assertion failed: types.iter().any(|t| t == "shot")
```

## 6. 影响面

- 任何阈值/seed 只要落入“边线 tackle → loose 球停在边线 + chaser 贴边 +
  同队 separation（远距无界外推或近 pair 贴边 3.05m 门）与拾取目标冲突”的几何，
  都可能复现；6.1/seed7 只是首次观测。
- 不是 6.1 特有的合法行为；6.0/6.2/6.4/5.9/6.7 的 seed7 均正常。
- **正常 6.7 流本身也存在长停摆**：自然 max 扫描（§9.1）显示 seed1133
  （A 1001–1200）自然 loose 3757 decisions = 1878.5s，非 beat 间隔 1884s；
  seed1728（A 1601–1800）自然 loose 841 = 420.5s。⇒ D=240 会在这些 seed 上
  触发 guard，这是**修 bug 的预期流变化**，A 五窗已按预注册纪律显式重锚。
- 对 F2 标定：6.1 的 4401–4600 一次性确认已消耗；改变流的修复必须新预注册 +
  新确认窗（本片仅做引擎门与样本重锚，不做 F2 标定确认）。

## 7. 修复方案

### 7.1 本片实现：Loose liveness guard（D=240 = 120s）

- `LooseBall.stale_ticks`：每个 decision +1；拾取/状态切换时随结构体清零。
- `LOOSE_LIVENESS_DECISIONS = 240`（120s；备选 120 = 60s，仅当 D=240 质量/硬门
  失败时回退）。
- `stale_ticks >= 240`：确定性选最近球员（`nearest_any`，id 升序平局小 id、罚下
  排除），绕过 0.5m 半径与 battle 分支，复用普通 pickup 分支（球移到球员当前位置，
  不瞬移球员；set carrier/possession、`plan_open_play_targets`、
  `obs.control_established`）。
- 零新增 RNG：选人纯确定性；普通 pickup 消耗与合法拾取相同的 RNG；battle 掷点跳过。
- 不改概率/评分常量、2.2m/0.027/A_MAX/位置预算。
- `MotionProbe` 新增只写/报告 `loose_liveness_forces` 与 `max_loose_stale_ticks`
  （不参与决策）。
- test-only 线程本地覆盖（仅 lib 单测构建）：`foul_press_dist_m()` 可覆盖为 6.1；
  `loose_liveness_limit()` 可覆盖为 `u32::MAX`（关闭 guard）以生成同源基线。
- 回滚：还原 `engine/src/lib.rs` 对应 hunk；无常量表/概率表/物理门改动。

### 7.2 未采用：严格流中性高阈值

- 自然 max 3757；严格流中性 D=3900（1950s）使 seed7 deadlock 持续 ≥1950s，
  post-guard pass=622 <700；D=7560（2×，3780s）更差（83% 死锁 =
  3780s/4548.5s；4548.5s 为诊断基线，见 §1，**本仓内不可自证**）。
  ⇒ 高阈值路线被否决；采用 D=240 + 显式重锚。

### 7.3 未采用：有限视野预测分离（根因 candidate）

`plan_predictive_separation` 把 `closest_approach_sq` 截到
`SEPARATION_HORIZON_S=0.75s` 可使 seed7 恢复，但会在 seed1820 @6.1 新引入 879s
停摆（诊断 §3.2/§5.3）。需作为独立 change 与贴边 3.05m 门 vs loose 目标的冲突一起
设计，并配 liveness guard 与全窗 liveness 扫描。

## 8. 回归门禁（先红后绿）

| 测试 | 位置 | 判据 | 结果 |
|---|---|---|---|
| `loose_liveness_guard_forces_pickup_at_threshold` | `engine/src/lib.rs` tests | 239 拍不拾取；240 拍强制 id 10；`forces=1`；常量=240 | **红→绿**（红证据为同一代码路径的 120-decision 变体 `/tmp/looseguard_red.log`，结构与 240 完全相同、仅阈值常量不同；240 绿见 `/tmp/looseguard_green_240_final.log`） |
| `loose_liveness_force_pickup_breaks_ties_by_ascending_id` | 同上 | 同位 9/10 ⇒ 取 9 | 绿 |
| `loose_liveness_force_pickup_skips_sent_off_nearest` | 同上 | 最近者 9 已罚下 ⇒ 取 active 的 10 | 绿 |
| `loose_liveness_force_pickup_bypasses_battle_at_threshold` | 同上 | battle loose 达阈值走普通 pickup（取 10，不消费 battle 掷点） | 绿 |
| `loose_healthy_pickup_does_not_use_liveness_guard` | 同上 | 0.4m 第一拍普通拾取；`forces=0` | 绿 |
| `seed7_61_loose_liveness_guard_triggers_and_preserves_prefix` | 同上（ignored） | guard@972；`t≤` guard 前与基线逐字节相同；pass≥700/shot≥1 | 绿：pass=944 / shot=17 / gap 123s |
| `seed1820_61_loose_liveness_guard_absent_and_stream_identical` | 同上（ignored） | `forces=0`；guard-on/off 流逐字节相同 | 绿（sha `9b75c36e…`） |

禁止换 seed、放宽 0.5m/2.2m/0.027 或改判据来变绿。

## 9. 验证记录

### 9.1 自然 max-loose 扫描（guard OFF）

`bug0001_natural_max_loose_scan`；0.5s/decision。两路日志
`/tmp/looseguard_scan_natural_p1.log`、`/tmp/looseguard_scan_natural_p2.log`；
聚合脚本 `/tmp/aggregate_natural_scan.py`。

| 窗口 | n | max decisions | max 秒 | seed | >60s | >120s | >300s |
|---|---:|---:|---:|---:|---:|---:|---:|
| S3C 1–8 | 8 | 220 | 110.0 | 2 | 1 | 0 | 0 |
| 1–160 | 160 | 220 | 110.0 | 2 | 1 | 0 | 0 |
| A 401–600 | 200 | 296 | 148.0 | 424 | 2 | 1 | 0 |
| A 601–800 | 200 | 252 | 126.0 | 762 | 1 | 1 | 0 |
| A 801–1000 | 200 | 250 | 125.0 | 968 | 2 | 1 | 0 |
| A 1001–1200 | 200 | **3757** | **1878.5** | **1133** | 2 | 2 | 1 |
| A 1601–1800 | 200 | 841 | 420.5 | 1728 | 3 | 1 | 1 |

总体自然 max = **3757 decisions = 1878.5s @ seed1133**。
top5 明细见 design note §3；seed1133 的 1884s 非 beat 停摆证据见 §3.6。

### 9.2 阈值选择（D=240 = 120s）

- 60s 假设（“正常 loose 12–15s”）已被 §9.1 证伪。
- **D=240**：seed7 @6.1 guard `t=972.00`，**pass=944 / shot=17 / max gap 123s**
  ⇒ 满足 pass≥700、无死锁。
- **S3C 8-seed** 自然 max=220 <240 ⇒ **0 触发**；旧 `S3C_STREAM_SHA256/COUNTS`
  保持（`/tmp/looseguard_s3c_240_final.log`，46.92s）。
- 备选 D=120（60s）保留为回退值（本轮 D=240 已满足质量门，无需回退）。
- 严格流中性 D=3900 被否决：seed7 pass=622 <700；D=7560 为死锁 83%
  （3780s/4548.5s，4548.5s 见 §1，**本仓内不可自证**），更差。

### 9.3 A 五窗显式重锚（D=240）

旧 pin → 新 pin；`proj=0 / sep_inf=0 / min_margin > -1e-9` 全部保持。
guard 触发的 seed 来自 §9.1 自然 max >240 的列表。

| 窗口 | old digest | new digest | accepted (old→new cap) | min_margin | guard 触发 seed / t |
|---|---|---|---|---|---|
| A 401–600 | `29592c16…` | `d7f649537b35…cab0bb` | 3 → 3 | +0.106027698 @529 | seed424 @1410 |
| A 601–800 | `e17b7190…` | `3f42cc9c1b4d…2082e9` | 0 → 0 | +0.102176271 @759 | seed762 @832 |
| A 801–1000 | `ad9a7ea4…` | `ef38c61d147f…ecbe8` | 0 → 0 | +0.107738652 @900 | seed968 @3415.5 |
| A 1001–1200 | `e24ead49…` | `8c07f6743482…c8a55` | 0 → 0 | −3.553e-15 @1129 (> −1e-9) | seed1050 @3296；seed1133 @3323 |
| A 1601–1800 | `feb9af67…` | `223b4ac0f0f4…4c44f6` | 0 → 0 | −8.438e-15 @1603 / −5.773e-15 @1691（均 > −1e-9） | seed1728 @5068 |

重锚后 A 五窗确认复跑见 §9.4；若任一新 `proj/sep_inf` 红则停止，本片未放宽。

### 9.4 重锚后门（结果）

| 项 | 日志 | 结果 |
|---|---|---|
| fast loose 回归 | `/tmp/looseguard_green_240_nits.log` | **绿**（12 passed，含新增 sent-off/battle 反证） |
| seed7 @6.1 | `/tmp/looseguard_seed61_240_nits.log` | **绿**（pass=944/shot=17/gap 123s） |
| seed1820 @6.1 | 同上 | **绿**（forces=0，逐字节相同） |
| S3C 8-seed | `/tmp/looseguard_s3c_240_nits.log` | **绿**（0 触发，旧 pin；44.31s） |
| rate 401–600 | `/tmp/looseguard_rate_401_600_240.log` | **绿**（C=8180 P=8085 F=95；P1=0.9884 P2=0.0116；pass-only 1.28%/0.65%） |
| 0.027 | `/tmp/looseguard_0027_240.log` | **绿**（119.83s） |
| A 五窗确认（新 pin） | `/tmp/looseguard_A*_240_confirm.log` | **全绿**：401–600 (915.17s)、601–800 (907.34s)、801–1000 (934.95s)、1001–1200 (938.27s)、1601–1800 (1230.43s)；digest 与 §9.3 新 pin 相同，`proj=0/sep_inf=0/min>-1e-9` |
| 全量默认 lib（最终源码） | `/tmp/looseguard_full_lib_240_nits.log` | **绿**：351 passed / 0 failed / 14 ignored / 7 filtered（2075.36s；含 p53 13/13、p31 21/21、新增 sent-off/battle guard 反证；ignored 14 = 删除临时 probe 后的计数） |
| l2 / integration | `/tmp/looseguard_integration_240_*.log` | **绿（golden 预期红）**：p124 35/0/2（2332.72s）；p15 12/0/2（658.61s）；realism 7 passed / 1 failed（`gm_canary_seeds` seed1 away_score，基线树同红）/ 11 ignored（1620.55s；l2 4/4 绿）；p16 32/0/6（147.37s）；p17a 24/0/2（125.12s）；p17b 30/0/7（607.24s）；p18 6/0/2（11.61s） |
| Node / viewer 门 | `/tmp/looseguard_node_*.log`、`/tmp/looseguard_base_benchmark.log` | `benchmark-baseline` **预存红**（base `6f4f8bb` 同漂移：hd 24.7935→23.9774 等；benchmark seeds 自然 max≤28，guard 未触发）；`match-metrics` 绿（1 skip）、`tracking-player` 绿、`tracking-e2e` 绿（5 skip）、`benchmark-compare` 绿、`benchmark-crossvalidation` 绿 |

### 9.5 交付物 / 源码哈希

- 实现树：`/root/code/pitchcraft-looseguard`（detached `6f4f8bb`；**未 commit**）
- `engine/src/lib.rs` sha256（冻结后实测）：
  `6ca45d940ccb7f984dc4c647b990a8eece68f9a55913f0ee5fb9be9b1d5d5c17`
  （`motion.rs` = `392d69e4…`，与 HEAD 一致 ⇒ separation 未改）
- patch（相对 `6f4f8bb`，含本记录与 design note）：`/tmp/looseguard-lowthreshold.patch`
  （sha256 与 diffstat 见交付报告；patch 文件本身不入库）

## 10. 时间线 / 关联

- 2026-12-12：6.1 在 4401–4600 一次性确认通过 F2，但全量默认 lib 中
  `simulate_produces_minimal_match` 红 → 标定停止（预注册 §4.6）。
- 2026-12-12：诊断定位为 Loose 追击死锁；方案 A（有限视野）在隔离树验证后因
  seed1820 反例被放弃；方案 B（Loose liveness guard）建议作最小通用修复。
- 2026-12-12（第一轮）：60s guard 实现；S5b.2b 门发现正常 6.7 流也存在 >60s loose，
  按停止线停止。
- 2026-12-12（第二轮，严格流中性路线）：自然 max 扫描 1160 seed，max=3757@1133；
  严格流中性 D=3900 使 seed7 pass=622 <700，路线否决。
- 2026-12-12（第三轮，修 bug 优先）：D=240=120s；seed7 pass=944/shot=17；
  S3C 0 触发；A 五窗显式重锚（seed424/762/968/1050/1133/1728 触发，安全读数不变）。
- 关联 note：`openspec/changes/p1-motion-integration/notes/bug-0001-loose-liveness-guard.md`；
  诊断：`openspec/.../notes/s3c-stage2-recalibration.md`、
  `notes/s5b2b-infeasible-retry-verification.md`。
