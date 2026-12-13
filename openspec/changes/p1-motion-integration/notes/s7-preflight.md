# S7 冻结前 evidence note（HEAD 36c1c50）

> 状态：evidence note，拟入库为 `openspec/changes/p1-motion-integration/notes/s7-preflight.md`。
> 日期：2026-12-13。
> 目标树：`/root/code/pitchcraft-s7preflight`（isolated git worktree，HEAD `36c1c50`，detached）。
> 主树 `/root/code/pitchcraft` 未改动（`git status --porcelain` 为空）。
> 完整外部报告：`/tmp/s7-preflight-report.md`，sha256
> `dd45923cadefabbc29d8c621dc3342f79ca8e24db60fbd4c89ff819583d84f65`
> （外部文件，本仓内不可自证；本 note 已复制所有门要用的值）。

## 0. 命令与生产同一性

Worktree 内只有两处未提交 probe 改动，均只在 test 构建生效/执行，未改引擎常量、RNG、调度或发射逻辑：

- `engine/src/lib.rs`：测试段新增 `s7_preflight_scan` / `s7_extra_scan`；
- `engine/src/motion.rs`：`project_entry_separation` 后新增 `#[cfg(all(test))] pub mod s7_entry_probe` 与只读记录。

复现命令：

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd /root/code/pitchcraft-s7preflight/engine
cargo test --lib s7_preflight_scan -- --nocapture   # 153.26s，日志 /tmp/s7-preflight/run5.log
cargo test --lib s7_extra_scan -- --nocapture       # 29.68s，日志 /tmp/s7-preflight/run6.log
```

同源性证明：扫描用与 `match_events_with_probe` 相同的初始化 + `scheduler_advance` 主循环 +
终场排空 + 去重 + whistle 复跑 8 个 S3C seed；**8/8 seed 全流 sha256 与 `S3C_STREAM_SHA256`
逐位相同**，事件/beat 计数与 `S3C_STREAM_COUNTS` 全等。故下述读数即 HEAD 生产流。

## 1. Option 组合直方图（D1 前置）

扫描点：每次 `scheduler_advance` 入口（A 边界事件/B decision 之前），8 个 S3C seed、5400s。
总计 **259,845** 个边界。

五 bit 定义：bit0 highlight、bit1 loose、bit2 dead_ball、bit3 restart_prep、bit4 `carrier>=0`。

| mask | 组合 | count |
|---|---|---|
| `00001` | highlight（无 carrier） | 7,220 |
| `00010` | loose | 13,418 |
| `00100` | dead_ball（无 carrier） | 419 |
| `01000` | restart_prep | 7,984 |
| `10000` | carrier only | 170,908 |
| `10001` | highlight + carrier | 59,848 |
| `10100` | dead_ball + carrier | 48 |

- 四个非 carrier 状态 Option（highlight/loose/dead/restart_prep）overlap（2+ Some）= **0**。
- `carrier<0` 且四个 Option 全 None 的非法行 = **0**。
- carrier>=0 与某个 Option 共存 **59,896 行**（59,848 highlight；48 dead_ball）。按优先级
  highlight > loose > dead > restart_prep > carrier 映射，这是设计允许；**carrier 不是互斥
  Option**。冻结文本不得把 carrier 计入“五 Option 互斥”的 overlap 判据。
- DriveState 派生计数：
  - Controlled/Dribble **170,499**
  - Controlled/Hold（`shot_setup.in_window`）**409**
  - Loose **13,418**
  - Highlight **67,068**
  - Restart{Prep} **7,984**（Corner 4,677 / ThrowIn 2,521 / FreeKick 786）
  - Restart{Dead} **467**
  - invalid **0**
- 逐 seed：**seed4/seed8 的 Restart{Dead} 入口计数为 0**；seed1 为 59。冻结门用 seed1
  整场覆盖 Dead；不能要求 8 seed 每个子类逐 seed >0。
- 限制：本扫描只覆盖 `scheduler_advance` 入口；`emit_segment` 发射前的第二次扫描/断言
  留 S7a 实现时补。`shot_setup` 未纳入本五 bit 扫描，S7a 实现时应作为第五 bit 单列。

## 2. HEAD 非 beat digest 基线（S7a 必须逐 seed 匹配）

口径（精确）：

```rust
let filtered: Vec<Event> = events.iter()
    .filter(|e| e.type_ != EventType::Beat)
    .cloned().collect();
let json = events_to_json(&filtered);   // simulate() 同一序列化点；UTF-8
let sha = sha256_hex(json.as_bytes());  // 小写 hex
```

`events_to_json` = `[` + 每个 `Event::to_json()` 以 `,` 连接（无空格、无换行）+ `]`；
`t` 3 位小数、坐标 4 位小数、`speed` 1 位小数，`None` 字段省略。

| seed | non-beat sha256 | 非 beat 事件数 | beat 数 | 总事件 |
|---|---|---|---|---|
| 1 | `2e2f613522e0fc4028aa7c2ab97ec3ad35b72b6fb18d8c1030e66b3ca5c26206` | 1,040 | 32,318 | 33,358 |
| 2 | `9b4bf83c547145f8eadc1d81109fb66d1328e0e71d7325c36491cb59d54a97ad` | 1,049 | 32,374 | 33,423 |
| 3 | `581b7df17a943312a1d5345b1c6b3b0b68628d642027aa35ec15feede1c850b0` | 1,044 | 32,318 | 33,362 |
| 4 | `ce8fe28ac20f00a81e56eb42ed119677ae3c44cb7a6d1fe98bf1f6a3871b8f3f` | 1,060 | 32,457 | 33,517 |
| 5 | `af9b6272c6fd1a2d0df68fd62ea1f223c03f8ac7efa013751d8f551d9eeffa51` | 1,061 | 32,473 | 33,534 |
| 6 | `2ad97dee6a4b580266ff84b9316218b0c4e3a238cf509755344dca651b2191a7` | 1,054 | 32,287 | 33,341 |
| 7 | `74010811f7004284f8d3e202431f44c871dce2329fcc69c31fb598f2764cdf8b` | 1,044 | 32,550 | 33,594 |
| 8 | `1dee8eda3ec57c520f6e67729a34da4b2728e07e9c8e6d9b5c5ab6777c758913` | 1,061 | 32,525 | 33,586 |

同批 run 的全流 sha256 8/8 等于 `S3C_STREAM_SHA256`，总事件/beat 8/8 等于
`S3C_STREAM_COUNTS`，证明基线来自 HEAD 生产流。

## 3. Entry-projection 边界样例

8 个 S3C seed、5400s 内 `entry_projection_triggers > 0` 的边界共 **5 个**、**7 条样例行**
（seed5/seed7 的 t=2550.0 / 3218.5 同一边界有两次投影调用）。kind 编码：
0 OpenPlay, 1 Highlight, 2 Loose, 3 DeadBall, 4 RestartPrep, 5 ShotSetup。

| seed | t | kind_entry→kind_post | pair | moved_a (m) | moved_b (m) | deficit |
|---|---|---|---|---|---|---|
| 1 | 2487.5 | 0→0 | (7,10) | 0.0250 | 0.0250 | 0.0500 |
| 4 | 5125.5 | 5→4 | (2,4) | 0.0224 | 0.0224 | 0.0447 |
| 5 | 2550.0 | 5→1 | (1,4) | 0.0250 | 0.0250 | 0.0500 |
| 7 | 3218.5 | 5→1 | (11,13) | 0.0250 | 0.0250 | 0.0500 |
| 7 | 4361.0 | 0→0 | (18,19) | 0.0036 | 0.0036 | 0.0073 |

归因：

- seed4 `5→4`：ShotSetup → RestartPrep 起始；
- seed5/seed7 `5→1`：ShotSetup → Highlight 起始；seed5 t=2550.0 同刻 `Shot result=off_target`，
  seed7 t=3218.5 同刻 `Shot result=saved`（addendum D 事实修正）；
- seed1/seed7 `0→0`：无 kind 变化；是 decision 时 `open_before && !motion_valid` 的
  `anchor_motion_for_open_play` 重锚（常见来源 `shot_expiry_flush` 后 `motion_valid=false`）。
- 8 个 S3C seed 中**没有** Loose / RestartPrep / DeadBall 起始的 entry projection；
  因此相关覆盖必须用合成 fixture，不能声称 S3C 自然样本已覆盖。

全部投影位移 **0.0036–0.0250m**，不能解释调用方 0.19m 级 last-known 跳变。本表只记录
seed/t/pair/位移/缺口；from/to 坐标由测试在引擎内重算，note 不作为坐标来源。

## 4. 终场 drain `emit_segment(..., dur, None)` no-op

- 代码：`finalize_highlight` 仅在 `!st.segment_mode` 分支写 `set_pending_beat`
  （`lib.rs:10789`、`:11162`）；生产 `match_events_with_probe` 置 `segment_mode = true`；
  `emit_segment` 仅在 `pending_beat.take()` 为 Some 时 push beat。
- 实测：
  - 8 个 S3C seed × 5400s：`drain_emit_calls = 0`（终场前高亮已 finalize 完）；
  - seeds 1..=40 × 300s：`drain_emit_calls = 6`，分布 **seed 3/7/16/21/36/40 各 1 次**；
    `drain_beats_emitted = 0`（6 次调用期间 pending 始终 None）。
- 结论：HEAD `segment_mode` 下终场 drain 的 `emit_segment(..., dur, None)` 是 no-op；
  删掉它不改变事件流。回归测试 `terminal_drain_emit_segment_is_noop_in_segment_mode`
  用 seed 3/7/16/21/36/40 + 300s 复现 drain 路径，并分两步：删除前验证 6 次 drain/0 beat，
  删除后断言 drain 期 0 beat（避免删后空转）。

## 5. 异常分类（含调用方未复现项）

调用方数字统一标记 **本仓内不可自证**。

### 5.1 缺 dt（调用方：4 条 @265..266.5）

- seed42/300s：**0 条**缺 dt；调用方 seed42 读数在 HEAD 不可复现。
- seeds 1..=40 × 300s：缺 dt 共 **424 条，32/40 seed**（逐 seed：1:18, 2:1, 3:19, 4:9, 6:10,
  8:29, 9:4, 11:6, 12:14, 13:18, 14:9, 15:10, 16:5, 17:12, 19:20, 20:23, 21:4, 22:2, 24:21,
  25:19, 27:18, 28:8, 29:35, 30:10, 31:27, 33:1, 34:1, 35:5, 37:10, 38:10, 39:15, 40:31）。
- **424/424 全部是 legacy `SegmentState::ShotSetup`**（`scheduler_advance` ShotSetup 分支
  `emit_segment(..., None)`）；首条 entry=0→post=5，其余 entry=post=5，时间 0.5s 连续；
  这些行 `shot_expiry_flush=false`；drain 期 beat 数为 0。无 drain/flush 缺 dt 实例。
- 调用方 4 条：**未精确复现**。最接近 seed25：缺 dt 时间 `…264.0, 264.5, 265.0, 265.5, 266.0`
  （19 条连续 ShotSetup，覆盖 265/265.5/266，266.5 已退出）。调用方 harness/seed/时长未知。
- 路径归 S7b：ShotSetup 连续化后 `n_missing_dt` 必须清零；S7a 不 claim 全局 dt。

### 5.2 dt/下拍不匹配（调用方：6 条）

- seed42/300s 按“下一条 beat”定义 = **2 条**：
  - `t=109.9, dt=0.1, next beat t=110.1`；`t+dt=110.0` 是 Highlight→RestartPrep 边界，不产 beat；
  - `t=195.3, dt=0.2, next beat t=195.7`；**195.3 本身是 OpenPlay→OpenPlay**，`t+dt=195.5`
    才由 `Foul@195.5(foul_hold)` 触发 OpenPlay→RestartPrep，不产 beat（addendum D 事实修正）。
- 两条均精确等于**下一个 scheduler 边界**（合法抑制 beat 边界），不是 dt 生产缺陷。
- 调用方 6 条：**未精确复现**；300s 窗口只复现 2 条同类别。应按合法抑制边界重分类，不挂 bug。

### 5.3 mover from/to 连续性（addendum 定稿）

两种口径必须分开（完整签名见 §7-A/B）：

- **adjacent 全合同**（seed42/300s）：同一实体相邻两次已发表示（main→main / main→mover /
  mover→main / mover→mover）共 **34,561 对**；精确断点 **40**；max **0.195520m**。
  40 条全部是 `dead_restart` 的 **beat-suppressed transition segment**：
  t=110.1（Pass@109.0 out_sideline→throw-in，110.0 边界 kind 1→4，20 movers）与
  t=195.7（Foul@195.5→free kick，195.5 边界 kind 0→4，20 行）。
  已验证 `prev.to == pos(抑制边界)`、`next.from == pos(下一边界)` 均 0.000000，
  delta 为抑制段连续位移（0.064000/0.195520m）。**unexplained=0**。
  旧 **3,182/1,373,228** 是 40 seed × 300s 的 **mover-destination-only** 口径
  （不把 main 作目的行，漏 main→main 与 mover→main）；seed42 旧等价 34,753 mover 行/40 断点；
  新全合同加 1,078 个 main 相关对（1,029+49）、0 断点。**不得再用 3,182 当全合同基线**。
- **last-known 全表示**（seed42/300s）：main 用 `x2/y2`、mover 用 `to_x/to_y`，两者都更新
  last；共 **35,890 行**；exact 断点 **252**（>1e-9 252；>1e-6 246；>1e-3 43）；
  max **0.195520m**。旧 286/100 是“只更新 mover 的 last、不写 main 终点”的 stale-main
  口径伪影（carrier main 段结束后 last 停在旧位置，造成 8–13m 伪影），不得引用。
- **Highlight→Highlight**：修正口径后 **70 条**：高亮参与者被高亮表示覆盖 **11** 条
  （每段位移 >ε，next_from 与 t_end anchor ≤0.5m）；非参与者 sub-ε/beat-gap 合法省略
  **59** 条；**真实 mover 漏发缺陷 = 0** ⇒ **defects 0 / legal signatures 70**。
  v1 的 227 条不是真实缺口，不得作为缺陷清单。
- 调用方 101/33490 仍**本仓内不可自证**；预检 0.195520m 与调用方 0.19m 是同类现象，
  不做逐条对照，不再与 100 对照。

### 5.4 shot→pass 3.72m（调用方：seed42 5-min t=268）

**未复现**：seed42/300s 的 t∈[266.5,269.5] 全是 OpenPlay（kind 0→0，carrier=12），
beat 带 dt（0.1/0.2），只有 `main`，无 Shot/Pass/Foul/Whistle；该窗口 main 起点连续
（每条 `main.x/y == 上一条 main.x2/y2`），全窗口 main 最大跳变 0.00091m（除 t=0.5 初始
12.5723m）。t≈268 无 ball 状态；seed42 300s 内无 entry projection。
线索：seed13 在 300s 的缺 dt 时间为 `…268.0, 268.5, 269.0`（ShotSetup），说明 t≈268 的
shot 序列在 seed13，不在 seed42。调用方案例 **本仓内不可自证、HEAD seed42 不可复现**。

## 6. 已证明 / 未证明

**已证明（本仓内可复现）**

1. 8 个 S3C seed 全流与 `S3C_STREAM_SHA256/COUNTS` 逐位相同 ⇒ 扫描读数即 HEAD 生产流。
2. 四个状态 Option 两两互斥、无非法空状态；carrier 与 highlight/dead 共存 59,896 行是设计结果。
3. DriveState 四态 + Restart Prep/Dead 子类在 8 seed 聚合均 >0；seed4/8 的 Dead 入口为 0。
4. 非 beat digest 8 seed 基线（§2）与精确序列化口径。
5. 5 个 entry projection 边界、位移 0.0036–0.0250m；无 Loose/Restart/Dead 起始投影实例。
6. 终场 drain 在 segment_mode 为 no-op（代码守卫 + 6 次真实 drain 0 beat）。
7. HEAD 缺 dt 全部来自 legacy ShotSetup（300s 扫描 424/32 seed；5400s D 基线 1,292/8 seed）；
   无 drain/flush 实例。
8. seed42 300s 的 dt/next-beat “不匹配”为合法无 beat scheduler 边界；195.3 本身 OpenPlay→
   OpenPlay，195.5 才由 Foul 触发 OpenPlay→RestartPrep。
9. adjacent 全合同 seed42/300s 34,561 对/40 断点/max 0.195520m，40/40 为 beat-suppressed
   transition，unexplained=0；last-known 全表示 35,890/252，Highlight 70 全合法、defects=0。
10. HEAD legacy D 基线（8 seed 5400s）：legacy_D_beats_skipped=198/175/193/157/135/222/98/114
    （sum 1,292），全部 ShotSetup（drive 1,031 + window 261）；dt-bearing D beats sum 84,790。

**未证明 / 本仓内不可自证**

1. 调用方精确 `101/33490`、`4@265..266.5`、`6`、`3.72m@268` 均未逐位复现。
2. 调用方 harness/seed 编号/时长未知。
3. `emit_segment` 发射前的第二扫描点未扫（只在 scheduler 入口扫）。
4. addendum 的 40-seed adjacent 全合同聚合未重跑（时间盒）；旧 3,182/1,373,228 只能按
   mover-destination-only 定义解释。
5. 8 个 S3C 5400s seed 的终场 drain 未触发；drain no-op 实测来自 300s 的 6 次触发 + 代码守卫。

---

## 7. Addendum 全值（A/B/C/D 证据 + 完整签名）

> 来源：`/tmp/s7-preflight-addendum.md`，sha256
> `96dea9c888d5a5e4fbc89a59202ff4b8cf8d4bb6c92711968fdee04aec884ea1`
> （外部文件，本仓内不可自证；下列数值/签名已原样复制）。
> 命令：`cargo test --lib s7_addendum_scan -- --nocapture`（worktree HEAD `36c1c50`；
> 主树未改）；日志 `/tmp/s7-preflight/run14.log`。

### 7.A adjacent 连续性全合同分类（seed42 / 300s）

**合同**：同一实体相邻两次**已发表示**（beat N → beat N+1）满足 `from(N+1) == to(N)`。
表示 = main 或 mover；main 的 from=`main.x/y`、to=`main.x2/y2`，mover 的 from=`from_x/from_y`、
to=`to_x/to_y`。覆盖四种转移：main→main、main→mover、mover→main、mover→mover。

#### 7.A.1 总量

| 指标 | 值 |
|---|---|
| 总相邻对 | **34,561** |
| 精确断点（f64 逐位不等） | **40** |
| >1e-9 断点 | **40** |
| max delta | **0.195520 m** |

四类转移：

| 转移 | 相邻对 | 断点(>1e-9) |
|---|---|---|
| main→main | 1,029 | 0 |
| main→mover | 25 | 1 |
| mover→main | 49 | 0 |
| mover→mover | 33,458 | 39 |

#### 7.A.2 确定性分类

分类码：0 terminal、1 entry_projection、2 kickoff、3 dead_restart、4 highlight_start_handoff、
5 state_changed_no_projection、6 UNEXPLAINED。逐条签名见附录 A（40 条全列）。

| 类别 | 条数 |
|---|---|
| terminal | 0 |
| entry_projection | 0 |
| kickoff | 0 |
| dead_restart（死球重开） | **40** |
| highlight_start_handoff | 0 |
| state_changed_no_projection | 0 |
| **UNEXPLAINED** | **0** |

40 条断点只有两个时间簇，全部是**死球重开起始边界的 beat 被抑制**造成的 cadence gap（不是位置瞬移）：

1. `t=110.1`（20 条 mover），前一条 beat `t=109.9`；中间 `t=110.0` 边界 `kind 1→4`
   （Highlight→RestartPrep），前驱事实 `Pass@109.0(result=out_sideline)`（界外球重开）。
2. `t=195.7`（19 条 mover + 1 条 main→mover），前一条 beat `t=195.3`；中间 `t=195.5` 边界
   `kind 0→4`（OpenPlay→RestartPrep），事件 `Foul@195.5(foul_hold)`（任意球重开）。

**连续性验证**（附录 A verify）：两簇均满足
`prev_beat.to == pos(抑制边界)`（距离 0.000000）、`next_beat.from == pos(下一边界)`（0.000000），
且 `delta == 抑制段内的连续位移`（0.064000m / 0.195520m）。即 player 只连续移动了被抑制段，
没有瞬移；缺的是 `t=110.0/195.5` 的那一条 beat。

**结论**：按本仓口径 **unexplained = 0**。两条属于合法断点白名单的「死球重开起始」，
但性质是 **beat-suppressed transition segment（表示 cadence gap）**，不是 §4.1 #1 的“位置跳变”。
建议冻结文本把该项显式写进白名单：transition 边界不产 beat 时，下一 beat 的 `from` =
上一 beat 的 `to` + 被抑制段的连续位移；否则 `from(N+1)==to(N)` 合同必然红（本扫描 40 条全属此类）。
0.195520m 正是调用方 0.19m 读数的同类现象（本仓内不可自证其 101/33490 精确口径）。

#### 7.A.3 旧口径 3,182 / 1,373,228 的定义差异

旧数来自 v1 addendum 前的 `s7_extra_scan`：seeds 1..=40 × 300s，只遍历 **mover 目的行**，
每行取上一 beat 同一 id 的 mover.to（或上一 beat main.x2/y2）作预期；因此：
- 不把 main 作为目的行（漏 main→main 与 mover→main 两类）；
- 只覆盖 mover 行（分母 1,373,228 是所有 mover 行，不是全表示对）；
- 不更新 last-known 以外的语义（见 B）。

本 addendum 在 seed42/300s 的全合同新数：**34,561 对 / 40 断点 / max 0.195520m**。
在 seed42 上旧口径等价数为 **34,753 mover 行 / 40 断点**（= mover→mover 39 + main→mover 1），
差异来自新增的 main→main（1,029 对）与 mover→main（49 对）——这两类在 seed42 断点为 0。
40-seed 全合同聚合数未重跑（时间盒）；旧 3,182/1,373,228 是 40-seed **mover-destination-only** 口径，
不能与 seed42 全合同数直接相除。

---

### 7.B last-known 全表示重算 + Highlight→Highlight 70 条定稿

**定义**：逐实体“最近一次已发表示的终点位置”；main 用 `x2/y2`，mover 用 `to_x/to_y`。
下一次表示起点：main 用 `x/y`，mover 用 `from_x/from_y`。**main 与 mover 都更新 last**。

#### 7.B.1 总量（seed42 / 300s）

| 口径 | 行数 | exact 断点 | >1e-9 | >1e-6 | >1e-3 | max |
|---|---|---|---|---|---|---|
| **全表示（main+mover）** | **35,890** | **252** | **252** | **246** | **43** | **0.195520m** |
| mover-only（旧分母口径） | 34,753 | — | — | 236 | — | 0.195520m |

旧读数 **286 / 100**（旧 max 0.1955m；精确值 0.195520m，归仓内预检可复算；
v1 `s7_extra_scan`）的差异解释：
1. 旧 `s7_extra_scan` 的 last-known **只被 mover 更新，不写 main 终点**。carrier 的 main 段结束后，
   last 仍停在进入 main 之前的旧位置，下一次 mover 重现时产生假断点（v1 里 8–13m 的“高亮交接跳”
   就是这类 stale-main bug；见 v1 报告 seed42 t=86.1 id=14 等）。
2. 本 addendum 修正为 main 也写 last：mover-only 同口径从 286 降到 **236**（>1e-6），
   全表示再加 main 目的行 1,137 行，>1e-6 为 **246**；max 始终 0.195520m（Foul 重开簇）。
3. 因此 v1 的 227 条 Highlight→Highlight 不是 227 条真实高亮缺口；修正 main 跟踪后，
   Highlight 上下文（当前拍仍在 Highlight）的断点实际为 **70** 条（下）。

#### 7.B.2 70 条 Highlight→Highlight 的逐条定性

分类使用引擎 `MOVER_EPS_MOVE_M = 1e-3m`，并区分“实际发了 beat 且省略实体”（真缺陷） vs
“被抑制边界 / 逐段 ≤ε 的合法省略”（cadence gap / sub-epsilon）。完整 70 条签名见附录 B。

| 类别 | 条数 |
|---|---|
| 高亮参与者，段位移 >ε（由 highlight 表示覆盖，`action=highlight`/事件锚点） | **11** |
| 非参与者、且实际发出的 beat 段内位移 >ε 却被省略（真表示缺口） | **0** |
| 非参与者、逐段 ≤ε 合法省略或位移发生在 beat 被抑制的边界 | **59** |
| **缺陷合计** | **0** |
| **合法签名合计** | **70** |

- 11 条参与者：next_from 与最近记录的高亮 t_end anchor 距离分布 `≤1e-6:1, ≤1e-2:3, ≤1e-1:8,
  ≤0.5m:11`（anchor 是 t_end 终点，beat 的 next.from 在段末，故不要求逐位相等；说明见附录 B）。
- 59 条非参与者：典型 max_seg=0.064m 的位移发生在 `t=104.0` 这类**中间 beat 之前**的段，
  而该位移已由上一条 beat 的 `to` 表示；中间 beat 段落内的位移均 ≤1e-3m，按 ε_move 合法省略。
  唯一>ε 的 110.0/195.5 抑制段已归入 A（死球重开 cadence gap），不重复计缺陷。
- **结论：缺陷数 0 / 合法签名数 70。** v1 的 227 是 stale-main 口径产物，不得作为缺陷清单使用；
  修正口径后没有可归因于 S7 触碰路径的 Highlight→Highlight 缺口。

---

### 7.C HEAD legacy D beat 基线（S7a anti-vacuity）

口径：`t ∈ D = {0.5, 1.0, …, 5399.5}`（decision 网格，t<5400）；统计其中 `dt=None` 的 beat，
按来源分类：ShotSetup drive（窗口外）、shot_window（`in_window=true`）、shot_expiry_flush、终场 drain、other。
seed 1..=8 全部跑满 5400s（未缩时）。逐 seed 预注册基线：

| seed | D beats | dt-bearing D beats | **legacy_D_beats_skipped** | drive | shot_window | flush | drain | other | non-D legacy |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 10,752 | 10,554 | **198** | 163 | 35 | 0 | 0 | 0 | 0 |
| 2 | 10,763 | 10,588 | **175** | 153 | 22 | 0 | 0 | 0 | 0 |
| 3 | 10,765 | 10,572 | **193** | 162 | 31 | 0 | 0 | 0 | 0 |
| 4 | 10,762 | 10,605 | **157** | 121 | 36 | 0 | 0 | 0 | 0 |
| 5 | 10,755 | 10,620 | **135** | 112 | 23 | 0 | 0 | 0 | 0 |
| 6 | 10,765 | 10,543 | **222** | 164 | 58 | 0 | 0 | 0 | 0 |
| 7 | 10,765 | 10,667 | **98** | 69 | 29 | 0 | 0 | 0 | 0 |
| 8 | 10,755 | 10,641 | **114** | 87 | 27 | 0 | 0 | 0 | 0 |
| **合计** | 86,082 | **84,790** | **1,292** | 1,031 | 261 | 0 | 0 | 0 | 0 |

- `legacy_D_beats_skipped` = 该 seed 在 D 上缺 dt、且不属于终场 drain 的 beat 数
  （= drive + shot_window + flush + other）；drain 在 t=5400（不属于 t<5400 的 D）单列，本批 8 seed 全 0。
- **所有 legacy 缺 dt beat 均为 ShotSetup 路径**（drive/window），flush/drain/other 全 0；
  `non-D legacy = 0` ⇒ 缺 dt beat 全部落在 D 网格上。
- dt-bearing D beats 每 seed 10,543–10,667（合计 84,790），与 p16 快照 10,799 同量级；
  分字段阈值（`beats_at_D`、main/ball/mover anchor checks）可按此量级设下限，不会空转。
- 这 1,292 行是 S7a **必须显式 skip/allow** 的 HEAD legacy 基线；S7b 目标 `n_missing_dt==0`。

---

### 7.D 两处事实修正（日志确认）

1. **195.3 边界不是 OpenPlay→RestartPrep**。
   - `t=195.3` 边界：`kind_entry=0, kind_post=0`（OpenPlay→OpenPlay），其 beat `dt=0.2`，
     `t+dt=195.5`。
   - `t=195.5` 边界：`kind_entry=0, kind_post=4`（OpenPlay→RestartPrep），事件
     `Foul@195.5(detail=foul_hold)`。
   - 因此预注册若写“195.3 边界 OpenPlay→RestartPrep”需改为：
     **195.3 的 dt 终点 195.5 是 OpenPlay→RestartPrep（Foul 触发）**；195.3 本身仍 OpenPlay。
2. **entry projection 的 seed5/seed7 5→1 确认是 ShotSetup→Highlight**：
   - seed5 `t=2550.0`：entry `kind_entry=5, kind_post=1`，`shot_setup=true, in_window=true`，
     同刻事件 `Shot subj=13 result=off_target`。
   - seed7 `t=3218.5`：entry `kind_entry=5, kind_post=1`，`shot_setup=true, in_window=true`，
     同刻事件 `Shot subj=13 result=saved`。
   ⇒ 两次都是 **射门事件（off_target/saved）把 ShotSetup 切到 ShotHighlight**，entry projection
   在该边界移动 pair (1,4)/(11,13) 各 0.0224–0.0250m。

---

### 7.E 结论摘要（冻结决策）

**已证明（本仓内可复现）**

1. seed42/300s adjacent 全合同：34,561 对，40 断点，max 0.195520m，**unexplained=0**；
   40 条全部是死球重开起始的 beat-suppressed transition segment，物理位置连续（逐位验证）。
2. last-known 全表示：35,890 行，252 exact 断点，max 0.195520m；修正 main 终点跟踪后
   Highlight→Highlight 实际 70 条，**缺陷 0 / 合法 70**；v1 的 227 条是 stale-main 口径产物。
3. HEAD legacy D 基线（8 seed 全 5400s）：`legacy_D_beats_skipped` =
   198/175/193/157/135/222/98/114（合计 **1,292**），全部来自 ShotSetup（drive 1,031 + window 261）；
   dt-bearing D beats 合计 84,790。
4. 事实修正：195.3=OpenPlay→OpenPlay（195.5 才是 Foul→RestartPrep）；
   seed5/7 的 5→1 = ShotSetup→Highlight（Shot off_target/saved）。

**未证明 / 限制**

1. 调用方原始 `101/33490/4/6/3.72m` 仍**本仓内不可自证**；A 的 0.195520m 与 40 条 cadence gap
   只是同类现象，不声明与调用方 101 条逐条对应。
2. A 的 40-seed 全合同聚合数未重跑；旧 3,182/1,373,228 仅能按定义解释，不能与新数直接换算。
3. 70 条 Highlight 合法签名中的“参与者锚点”只记录到 t_end anchor，next.from 是段末位置，
   不声称逐位相等；判定用的是“参与者由 highlight 表示覆盖”语义。
4. 未在 emit_segment 发射前重扫 Option 互斥（延续主报告限制）。

---

### 7.F 证据文件与完整签名列表

- `/tmp/s7-preflight/run14.log`：本 addendum 最终日志（A/B/C/D 汇总 + 全部签名）。
- `/tmp/s7-preflight/rundbg2.log`：beat 表示/中间拍省略的 debug 证据（5.0/31.3/103.9/112.1 四例）。
- 附录 A/B 的完整签名列表从 `run14.log` 原样摘录于下（seed=42，dur=300s）。

（附录列表见文末；所有调用方原始数字继续标 **本仓内不可自证**。）

### 附录 A：adjacent 全合同 40 条断点完整签名（seed=42, dur=300）

```text
[s7 addendum A-break] t=110.1 t_prev=109.9 id=1 prev_kind=mover next_kind=mover from_prev_to=(17.2687,1.6611)m next_from=(17.2493,1.7188)m delta=0.060909 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=2 prev_kind=mover next_kind=mover from_prev_to=(23.6078,12.0075)m next_from=(23.6089,11.9435)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=3 prev_kind=mover next_kind=mover from_prev_to=(20.9885,30.2493)m next_from=(20.9972,30.1859)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=4 prev_kind=mover next_kind=mover from_prev_to=(14.4729,7.4137)m next_from=(14.4574,7.3430)m delta=0.072305 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=5 prev_kind=mover next_kind=mover from_prev_to=(30.3144,20.1116)m next_from=(30.3690,20.0853)m delta=0.060599 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=6 prev_kind=mover next_kind=mover from_prev_to=(33.7407,26.8336)m next_from=(33.7574,26.7722)m delta=0.063643 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=7 prev_kind=mover next_kind=mover from_prev_to=(37.0502,34.7904)m next_from=(37.0700,34.7295)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=8 prev_kind=mover next_kind=mover from_prev_to=(30.8267,55.8171)m next_from=(30.8461,55.7561)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=9 prev_kind=mover next_kind=mover from_prev_to=(39.2988,1.7695)m next_from=(39.3628,1.7661)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=10 prev_kind=mover next_kind=mover from_prev_to=(42.9692,29.2034)m next_from=(42.9844,29.1373)m delta=0.067802 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=11 prev_kind=mover next_kind=mover from_prev_to=(24.1624,31.1036)m next_from=(24.1675,31.0398)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=12 prev_kind=mover next_kind=mover from_prev_to=(19.2690,2.7169)m next_from=(19.2590,2.6537)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=13 prev_kind=mover next_kind=mover from_prev_to=(30.3680,50.1562)m next_from=(30.4107,50.1085)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=14 prev_kind=mover next_kind=mover from_prev_to=(31.1106,37.5162)m next_from=(31.1252,37.4539)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=15 prev_kind=mover next_kind=mover from_prev_to=(28.1738,22.8905)m next_from=(28.1160,22.8630)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=16 prev_kind=mover next_kind=mover from_prev_to=(26.3539,20.6585)m next_from=(26.3911,20.6064)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=17 prev_kind=mover next_kind=mover from_prev_to=(52.3936,7.6307)m next_from=(52.4048,7.5628)m delta=0.068722 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=18 prev_kind=mover next_kind=mover from_prev_to=(49.5874,42.2132)m next_from=(49.6033,42.1512)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=19 prev_kind=mover next_kind=mover from_prev_to=(41.3941,13.7292)m next_from=(41.4040,13.6660)m delta=0.064000 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=110.1 t_prev=109.9 id=20 prev_kind=mover next_kind=mover from_prev_to=(44.9861,1.6858)m next_from=(45.0456,1.6862)m delta=0.059505 code=3 reason=dead_restart events=[] trans=[(110.0, 1, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=1 prev_kind=mover next_kind=mover from_prev_to=(20.1829,25.4468)m next_from=(20.2487,25.2911)m delta=0.169073 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=2 prev_kind=mover next_kind=mover from_prev_to=(20.7575,29.9778)m next_from=(20.6790,29.7988)m delta=0.195520 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=3 prev_kind=mover next_kind=mover from_prev_to=(20.0360,50.4736)m next_from=(19.9680,50.2985)m delta=0.187820 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=4 prev_kind=mover next_kind=mover from_prev_to=(13.2582,27.9917)m next_from=(13.1782,27.8217)m delta=0.187916 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=5 prev_kind=mover next_kind=mover from_prev_to=(24.6023,16.6183)m next_from=(24.4688,16.4861)m delta=0.187820 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=6 prev_kind=mover next_kind=mover from_prev_to=(31.4159,24.7397)m next_from=(31.3410,24.5598)m delta=0.194896 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=7 prev_kind=mover next_kind=mover from_prev_to=(33.5788,35.8882)m next_from=(33.5391,35.7046)m delta=0.187820 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=8 prev_kind=mover next_kind=mover from_prev_to=(29.5857,56.1693)m next_from=(29.5011,56.0016)m delta=0.187820 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=9 prev_kind=mover next_kind=mover from_prev_to=(38.0403,14.2669)m next_from=(37.8826,14.1687)m delta=0.185746 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=10 prev_kind=mover next_kind=mover from_prev_to=(42.2295,40.2606)m next_from=(42.0796,40.1497)m delta=0.186498 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=11 prev_kind=mover next_kind=mover from_prev_to=(22.1669,41.8420)m next_from=(22.0288,41.7152)m delta=0.187568 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=12 prev_kind=main next_kind=mover from_prev_to=(19.5507,24.4297)m next_from=(19.5558,24.4270)m delta=0.005800 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=13 prev_kind=mover next_kind=mover from_prev_to=(36.4650,57.4585)m next_from=(36.3728,57.2947)m delta=0.187938 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=14 prev_kind=mover next_kind=mover from_prev_to=(27.5715,36.6427)m next_from=(27.5352,36.4613)m delta=0.185003 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=15 prev_kind=mover next_kind=mover from_prev_to=(24.8199,22.5302)m next_from=(24.6993,22.3863)m delta=0.187820 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=16 prev_kind=mover next_kind=mover from_prev_to=(31.5679,13.3412)m next_from=(31.4628,13.1855)m delta=0.187820 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=17 prev_kind=mover next_kind=mover from_prev_to=(51.7169,27.5628)m next_from=(51.6402,27.3906)m delta=0.188556 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=18 prev_kind=mover next_kind=mover from_prev_to=(48.4861,53.5665)m next_from=(48.4247,53.3889)m delta=0.187820 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=19 prev_kind=mover next_kind=mover from_prev_to=(39.8156,31.1329)m next_from=(39.7318,30.9626)m delta=0.189884 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]
[s7 addendum A-break] t=195.7 t_prev=195.3 id=20 prev_kind=mover next_kind=mover from_prev_to=(43.0506,12.2974)m next_from=(42.9357,12.1489)m delta=0.187820 code=3 reason=dead_restart events=[Foul@195.5(foul_hold)] trans=[(195.5, 0, 4)]

# A verify（抑制边界连续性验证）
[s7 addendum A verify] prev_t=109.9 next_t=110.1 id=2 suppressed_boundary=110.0 prev_to=(23.6078,12.0075) pos_at_suppressed=(23.6078,12.0075) d(prev_to,pos_mid)=0.000000 next_from=(23.6089,11.9435) pos_at_next=(23.6089,11.9435) d(next_from,pos_next)=0.000000 d(pos_mid,pos_next)=0.064000 prev_nonbeat_event<=mid=Pass@109.0(out_sideline)
[s7 addendum A verify] prev_t=195.3 next_t=195.7 id=2 suppressed_boundary=195.5 prev_to=(20.7575,29.9778) pos_at_suppressed=(20.7575,29.9778) d(prev_to,pos_mid)=0.000000 next_from=(20.6790,29.7988) pos_at_next=(20.6790,29.7988) d(next_from,pos_next)=0.000000 d(pos_mid,pos_next)=0.195520 prev_nonbeat_event<=mid=Foul@195.5(foul_hold)
```

### 附录 B：Highlight→Highlight 70 条合法签名（defects=0）

```text
[s7 addendum B hl-legal] seed=42 t=5.5 prev_t=5.0 id=21 last_to=(95.4483,33.9943)m next_from=(95.4489,33.9949)m delta=0.000843 path=0.005203 max_seg=0.004360 max_omitted_beat_seg=0.000843 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@5.5]
[s7 addendum B hl-legal] seed=42 t=6.3 prev_t=5.5 id=19 last_to=(67.4579,34.6968)m next_from=(67.4586,34.6964)m delta=0.000756 path=0.012548 max_seg=0.011791 max_omitted_beat_seg=0.000756 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@5.5]
[s7 addendum B hl-legal] seed=42 t=32.0 prev_t=31.3 id=14 last_to=(43.9581,44.3421)m next_from=(43.9582,44.3419)m delta=0.000313 path=0.064877 max_seg=0.064564 max_omitted_beat_seg=0.000313 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@32.0]
[s7 addendum B hl-legal] seed=42 t=59.1 prev_t=58.9 id=4 last_to=(29.5495,52.4830)m next_from=(29.5493,52.4830)m delta=0.000168 path=0.064336 max_seg=0.064168 max_omitted_beat_seg=0.000168 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=74.0 prev_t=70.5 id=21 last_to=(97.7909,33.3688)m next_from=(97.7909,33.3688)m delta=0.000088 path=0.058251 max_seg=0.058163 max_omitted_beat_seg=0.000088 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@74.0]
[s7 addendum B hl-legal] seed=42 t=74.7 prev_t=74.0 id=5 last_to=(74.1460,19.1582)m next_from=(74.1460,19.1582)m delta=0.000017 path=0.005062 max_seg=0.005045 max_omitted_beat_seg=0.000017 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((73.69394270977294, 19.045206328980772)) prev_rep=mover next_rep=mover events=[Pass@74.0]
[s7 addendum B hl-legal] seed=42 t=74.7 prev_t=74.3 id=16 last_to=(73.7654,16.7617)m next_from=(73.7654,16.7617)m delta=0.000002 path=0.003013 max_seg=0.003011 max_omitted_beat_seg=0.000002 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=97.1 prev_t=96.9 id=2 last_to=(26.2773,13.2733)m next_from=(26.2769,13.2739)m delta=0.000771 path=0.025934 max_seg=0.025163 max_omitted_beat_seg=0.000771 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@97.0]
[s7 addendum B hl-legal] seed=42 t=97.3 prev_t=97.0 id=12 last_to=(24.4884,13.2783)m next_from=(24.4889,13.2781)m delta=0.000491 path=0.002757 max_seg=0.002266 max_omitted_beat_seg=0.000491 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((24.36246230277494, 13.311808789131582)) prev_rep=mover next_rep=mover events=[Pass@97.0]
[s7 addendum B hl-legal] seed=42 t=104.1 prev_t=103.9 id=2 last_to=(25.9920,34.0973)m next_from=(25.9921,34.0973)m delta=0.000044 path=0.064088 max_seg=0.064044 max_omitted_beat_seg=0.000044 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=104.1 prev_t=103.9 id=20 last_to=(46.1063,24.5854)m next_from=(46.1063,24.5853)m delta=0.000059 path=0.064059 max_seg=0.064000 max_omitted_beat_seg=0.000059 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=112.5 prev_t=109.9 id=0 last_to=(5.7874,31.4718)m next_from=(5.7852,31.4710)m delta=0.002358 path=0.124527 max_seg=0.122169 max_omitted_beat_seg=0.000000 participant=false net_gt_1e-3=true seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@112.5]
[s7 addendum B hl-legal] seed=42 t=112.5 prev_t=112.1 id=4 last_to=(20.6326,4.9953)m next_from=(20.6326,4.9954)m delta=0.000042 path=0.019327 max_seg=0.019285 max_omitted_beat_seg=0.000042 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@112.5]
[s7 addendum B hl-legal] seed=42 t=112.5 prev_t=111.7 id=17 last_to=(56.6892,5.1194)m next_from=(56.6890,5.1189)m delta=0.000552 path=0.082966 max_seg=0.082414 max_omitted_beat_seg=0.000552 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@112.5]
[s7 addendum B hl-legal] seed=42 t=123.5 prev_t=122.5 id=7 last_to=(53.2259,44.0265)m next_from=(53.2256,44.0266)m delta=0.000344 path=0.002478 max_seg=0.002134 max_omitted_beat_seg=0.000344 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@123.5]
[s7 addendum B hl-legal] seed=42 t=135.9 prev_t=135.3 id=15 last_to=(63.8060,27.2361)m next_from=(63.8055,27.2368)m delta=0.000899 path=0.094186 max_seg=0.093287 max_omitted_beat_seg=0.000899 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@135.5]
[s7 addendum B hl-legal] seed=42 t=136.1 prev_t=135.9 id=3 last_to=(53.0521,47.4473)m next_from=(53.0519,47.4472)m delta=0.000226 path=0.064452 max_seg=0.064226 max_omitted_beat_seg=0.000226 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=136.1 prev_t=135.9 id=6 last_to=(66.5536,20.3050)m next_from=(66.5536,20.3050)m delta=0.000045 path=0.064089 max_seg=0.064045 max_omitted_beat_seg=0.000045 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=136.1 prev_t=135.9 id=13 last_to=(70.1386,52.5570)m next_from=(70.1380,52.5568)m delta=0.000627 path=0.065253 max_seg=0.064627 max_omitted_beat_seg=0.000627 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=136.1 prev_t=135.9 id=14 last_to=(62.5964,31.5931)m next_from=(62.5964,31.5931)m delta=0.000012 path=0.063771 max_seg=0.063759 max_omitted_beat_seg=0.000012 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=136.1 prev_t=135.9 id=19 last_to=(73.5354,31.9098)m next_from=(73.5351,31.9097)m delta=0.000384 path=0.064768 max_seg=0.064384 max_omitted_beat_seg=0.000384 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=136.3 prev_t=135.9 id=15 last_to=(63.8061,27.2346)m next_from=(63.8061,27.2346)m delta=0.000053 path=0.002289 max_seg=0.002234 max_omitted_beat_seg=0.000042 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=146.3 prev_t=145.3 id=0 last_to=(18.9822,34.8116)m next_from=(18.9820,34.8119)m delta=0.000409 path=0.064776 max_seg=0.064367 max_omitted_beat_seg=0.000409 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Tackle@146.0]
[s7 addendum B hl-legal] seed=42 t=156.0 prev_t=155.1 id=0 last_to=(16.6435,34.4715)m next_from=(16.6435,34.4715)m delta=0.000009 path=0.148497 max_seg=0.148488 max_omitted_beat_seg=0.000009 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@156.0]
[s7 addendum B hl-legal] seed=42 t=156.0 prev_t=155.5 id=3 last_to=(46.9564,54.1725)m next_from=(46.9560,54.1722)m delta=0.000451 path=0.018983 max_seg=0.018532 max_omitted_beat_seg=0.000451 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@156.0]
[s7 addendum B hl-legal] seed=42 t=156.0 prev_t=155.3 id=13 last_to=(62.9187,64.0538)m next_from=(62.9188,64.0537)m delta=0.000155 path=0.062586 max_seg=0.062430 max_omitted_beat_seg=0.000155 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@156.0]
[s7 addendum B hl-legal] seed=42 t=156.0 prev_t=155.3 id=18 last_to=(72.4578,54.6478)m next_from=(72.4578,54.6478)m delta=0.000008 path=0.093260 max_seg=0.093252 max_omitted_beat_seg=0.000008 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@156.0]
[s7 addendum B hl-legal] seed=42 t=161.5 prev_t=161.1 id=20 last_to=(55.7534,1.6289)m next_from=(55.7534,1.6289)m delta=0.000029 path=0.005645 max_seg=0.005616 max_omitted_beat_seg=0.000029 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@161.5]
[s7 addendum B hl-legal] seed=42 t=162.1 prev_t=161.9 id=10 last_to=(53.9216,26.8219)m next_from=(53.9214,26.8219)m delta=0.000243 path=0.064485 max_seg=0.064243 max_omitted_beat_seg=0.000243 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=168.0 prev_t=167.7 id=13 last_to=(37.1432,61.8213)m next_from=(37.1422,61.8213)m delta=0.000985 path=0.004863 max_seg=0.003879 max_omitted_beat_seg=0.000985 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((37.129480664380004, 61.820728149489064)) prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=168.1 prev_t=167.9 id=19 last_to=(52.1151,38.9526)m next_from=(52.1151,38.9526)m delta=0.000053 path=0.064106 max_seg=0.064053 max_omitted_beat_seg=0.000053 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=182.1 prev_t=181.9 id=1 last_to=(16.0636,22.1551)m next_from=(16.0636,22.1551)m delta=0.000005 path=0.004735 max_seg=0.004730 max_omitted_beat_seg=0.000005 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=182.1 prev_t=181.9 id=4 last_to=(12.0607,22.0283)m next_from=(12.0608,22.0283)m delta=0.000150 path=0.064299 max_seg=0.064149 max_omitted_beat_seg=0.000150 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=182.1 prev_t=181.9 id=9 last_to=(35.9075,9.1739)m next_from=(35.9075,9.1739)m delta=0.000009 path=0.064018 max_seg=0.064009 max_omitted_beat_seg=0.000009 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=187.7 prev_t=187.3 id=2 last_to=(25.4972,56.0260)m next_from=(25.4973,56.0256)m delta=0.000387 path=0.167453 max_seg=0.167066 max_omitted_beat_seg=0.000387 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@187.5]
[s7 addendum B hl-legal] seed=42 t=188.1 prev_t=187.9 id=17 last_to=(52.4460,44.0000)m next_from=(52.4460,44.0000)m delta=0.000027 path=0.064054 max_seg=0.064027 max_omitted_beat_seg=0.000027 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=192.5 prev_t=189.5 id=21 last_to=(86.6873,35.4939)m next_from=(86.6873,35.4949)m delta=0.000973 path=0.064973 max_seg=0.064000 max_omitted_beat_seg=0.000973 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@192.5]
[s7 addendum B hl-legal] seed=42 t=201.0 prev_t=199.9 id=0 last_to=(4.8229,33.6021)m next_from=(4.8222,33.6028)m delta=0.000994 path=0.008297 max_seg=0.007242 max_omitted_beat_seg=0.000979 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@201.0]
[s7 addendum B hl-legal] seed=42 t=201.0 prev_t=194.5 id=21 last_to=(85.3295,33.6616)m next_from=(85.3295,33.6616)m delta=0.000038 path=0.064130 max_seg=0.064000 max_omitted_beat_seg=0.000070 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Foul@195.5,Pass@196.0,Pass@198.5,Pass@201.0]
[s7 addendum B hl-legal] seed=42 t=201.5 prev_t=200.9 id=2 last_to=(21.9751,25.6372)m next_from=(21.9747,25.6369)m delta=0.000534 path=0.068280 max_seg=0.067746 max_omitted_beat_seg=0.000534 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@201.0]
[s7 addendum B hl-legal] seed=42 t=202.0 prev_t=200.3 id=11 last_to=(18.6903,30.4660)m next_from=(18.6904,30.4665)m delta=0.000523 path=0.089372 max_seg=0.088849 max_omitted_beat_seg=0.000523 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((18.69038469152279, 30.46651343197459)) prev_rep=main next_rep=mover events=[Pass@201.0]
[s7 addendum B hl-legal] seed=42 t=207.1 prev_t=206.9 id=10 last_to=(33.1668,18.5494)m next_from=(33.1668,18.5494)m delta=0.000041 path=0.064082 max_seg=0.064041 max_omitted_beat_seg=0.000041 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=207.1 prev_t=206.9 id=17 last_to=(45.3976,6.8506)m next_from=(45.3975,6.8506)m delta=0.000040 path=0.064080 max_seg=0.064040 max_omitted_beat_seg=0.000040 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=228.0 prev_t=227.7 id=18 last_to=(44.8924,66.2872)m next_from=(44.8929,66.2872)m delta=0.000462 path=0.142003 max_seg=0.141541 max_omitted_beat_seg=0.000462 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@228.0]
[s7 addendum B hl-legal] seed=42 t=232.0 prev_t=231.7 id=14 last_to=(26.6445,38.3154)m next_from=(26.6446,38.3153)m delta=0.000152 path=0.014032 max_seg=0.013880 max_omitted_beat_seg=0.000152 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@232.0]
[s7 addendum B hl-legal] seed=42 t=232.0 prev_t=229.1 id=21 last_to=(84.7534,34.8502)m next_from=(84.7534,34.8502)m delta=0.000051 path=0.043042 max_seg=0.042644 max_omitted_beat_seg=0.000163 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@232.0]
[s7 addendum B hl-legal] seed=42 t=237.9 prev_t=236.7 id=12 last_to=(10.1459,18.2408)m next_from=(10.1461,18.2405)m delta=0.000406 path=0.002389 max_seg=0.001983 max_omitted_beat_seg=0.000403 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((10.08497874524382, 18.268972168076914)) prev_rep=main next_rep=mover events=[Pass@237.5]
[s7 addendum B hl-legal] seed=42 t=238.1 prev_t=237.9 id=1 last_to=(13.0860,14.9397)m next_from=(13.0854,14.9390)m delta=0.000934 path=0.065865 max_seg=0.064931 max_omitted_beat_seg=0.000934 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=238.1 prev_t=237.9 id=5 last_to=(10.5563,15.9111)m next_from=(10.5562,15.9111)m delta=0.000115 path=0.017249 max_seg=0.017134 max_omitted_beat_seg=0.000115 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=238.1 prev_t=237.9 id=19 last_to=(32.8011,14.7059)m next_from=(32.8012,14.7059)m delta=0.000020 path=0.064041 max_seg=0.064020 max_omitted_beat_seg=0.000020 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=240.1 prev_t=239.9 id=5 last_to=(10.4538,16.1055)m next_from=(10.4534,16.1059)m delta=0.000618 path=0.019147 max_seg=0.018529 max_omitted_beat_seg=0.000618 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=243.1 prev_t=242.9 id=1 last_to=(13.5289,22.0965)m next_from=(13.5285,22.0965)m delta=0.000383 path=0.064767 max_seg=0.064383 max_omitted_beat_seg=0.000383 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=243.1 prev_t=242.9 id=13 last_to=(21.7186,49.9034)m next_from=(21.7188,49.9032)m delta=0.000217 path=0.016965 max_seg=0.016748 max_omitted_beat_seg=0.000217 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((21.761994331922526, 49.8455124993097)) prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=248.1 prev_t=247.9 id=15 last_to=(15.1523,30.1012)m next_from=(15.1521,30.1021)m delta=0.000962 path=0.281807 max_seg=0.280846 max_omitted_beat_seg=0.000962 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((15.444495189351521, 30.034807118187306)) prev_rep=main next_rep=mover events=[Pass@248.0]
[s7 addendum B hl-legal] seed=42 t=254.1 prev_t=253.9 id=1 last_to=(10.2628,12.9023)m next_from=(10.2626,12.9026)m delta=0.000312 path=0.035948 max_seg=0.035636 max_omitted_beat_seg=0.000312 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=254.5 prev_t=253.7 id=13 last_to=(25.5217,54.0625)m next_from=(25.5220,54.0624)m delta=0.000330 path=0.070900 max_seg=0.070571 max_omitted_beat_seg=0.000330 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((25.517980739278023, 54.06302616898584)) prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=255.1 prev_t=254.9 id=1 last_to=(10.2307,12.9928)m next_from=(10.2305,12.9932)m delta=0.000423 path=0.018723 max_seg=0.018300 max_omitted_beat_seg=0.000423 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=255.5 prev_t=255.0 id=0 last_to=(5.1293,35.3325)m next_from=(5.1305,35.3328)m delta=0.001220 path=0.063084 max_seg=0.061864 max_omitted_beat_seg=0.000610 participant=false net_gt_1e-3=true seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=265.0 prev_t=264.3 id=21 last_to=(83.9999,34.0250)m next_from=(83.9998,34.0247)m delta=0.000272 path=0.002107 max_seg=0.001835 max_omitted_beat_seg=0.000272 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@265.0]
[s7 addendum B hl-legal] seed=42 t=265.1 prev_t=264.7 id=15 last_to=(13.4834,30.8938)m next_from=(13.4834,30.8936)m delta=0.000232 path=0.146364 max_seg=0.146132 max_omitted_beat_seg=0.000232 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((13.44350663450594, 30.886297660970303)) prev_rep=main next_rep=mover events=[Pass@265.0]
[s7 addendum B hl-legal] seed=42 t=281.1 prev_t=280.9 id=1 last_to=(9.5840,41.4782)m next_from=(9.5838,41.4782)m delta=0.000176 path=0.064351 max_seg=0.064176 max_omitted_beat_seg=0.000176 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=281.1 prev_t=280.9 id=10 last_to=(33.4325,65.2920)m next_from=(33.4324,65.2920)m delta=0.000061 path=0.064122 max_seg=0.064061 max_omitted_beat_seg=0.000061 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=281.1 prev_t=280.9 id=19 last_to=(33.5088,60.0889)m next_from=(33.5089,60.0889)m delta=0.000115 path=0.064230 max_seg=0.064115 max_omitted_beat_seg=0.000115 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=283.5 prev_t=281.1 id=0 last_to=(2.7741,35.6457)m next_from=(2.7735,35.6462)m delta=0.000844 path=0.013693 max_seg=0.012849 max_omitted_beat_seg=0.000844 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@283.5]
[s7 addendum B hl-legal] seed=42 t=283.5 prev_t=282.0 id=21 last_to=(83.2053,35.7776)m next_from=(83.2053,35.7781)m delta=0.000442 path=0.003674 max_seg=0.003232 max_omitted_beat_seg=0.000442 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@283.5]
[s7 addendum B hl-legal] seed=42 t=289.1 prev_t=288.9 id=16 last_to=(15.3431,28.3156)m next_from=(15.3432,28.3154)m delta=0.000280 path=0.298625 max_seg=0.298345 max_omitted_beat_seg=0.000280 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((15.362998694390347, 28.3125580332375)) prev_rep=main next_rep=mover events=[Pass@289.0]
[s7 addendum B hl-legal] seed=42 t=292.0 prev_t=291.3 id=8 last_to=(20.5172,49.9881)m next_from=(20.5173,49.9881)m delta=0.000132 path=0.020254 max_seg=0.020122 max_omitted_beat_seg=0.000132 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[Pass@292.0]
[s7 addendum B hl-legal] seed=42 t=293.0 prev_t=292.7 id=1 last_to=(11.1854,17.4784)m next_from=(11.1857,17.4786)m delta=0.000404 path=0.018815 max_seg=0.018412 max_omitted_beat_seg=0.000404 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=294.0 prev_t=293.7 id=1 last_to=(11.2473,17.5547)m next_from=(11.2480,17.5553)m delta=0.000954 path=0.021255 max_seg=0.020301 max_omitted_beat_seg=0.000954 participant=false net_gt_1e-3=false seg_gt_1e-3=true anchor=None prev_rep=mover next_rep=mover events=[]
[s7 addendum B hl-legal] seed=42 t=297.1 prev_t=296.9 id=13 last_to=(27.7387,53.0415)m next_from=(27.7394,53.0410)m delta=0.000885 path=0.288186 max_seg=0.287301 max_omitted_beat_seg=0.000885 participant=true net_gt_1e-3=false seg_gt_1e-3=true anchor=Some((27.739750500309285, 53.04688427550824)) prev_rep=main next_rep=mover events=[Pass@297.0]
```

### 附录 C：legacy D 基线逐 seed 行

```text
[s7 addendum C seed] seed=1 D_beats=10752 dt_D_beats=10554 legacy_D_beats_skipped=198 sources_drive=163 sources_shot_window=35 sources_shot_expiry_flush=0 sources_drain=0 sources_other=0 non_D_legacy=0
[s7 addendum C seed] seed=2 D_beats=10763 dt_D_beats=10588 legacy_D_beats_skipped=175 sources_drive=153 sources_shot_window=22 sources_shot_expiry_flush=0 sources_drain=0 sources_other=0 non_D_legacy=0
[s7 addendum C seed] seed=3 D_beats=10765 dt_D_beats=10572 legacy_D_beats_skipped=193 sources_drive=162 sources_shot_window=31 sources_shot_expiry_flush=0 sources_drain=0 sources_other=0 non_D_legacy=0
[s7 addendum C seed] seed=4 D_beats=10762 dt_D_beats=10605 legacy_D_beats_skipped=157 sources_drive=121 sources_shot_window=36 sources_shot_expiry_flush=0 sources_drain=0 sources_other=0 non_D_legacy=0
[s7 addendum C seed] seed=5 D_beats=10755 dt_D_beats=10620 legacy_D_beats_skipped=135 sources_drive=112 sources_shot_window=23 sources_shot_expiry_flush=0 sources_drain=0 sources_other=0 non_D_legacy=0
[s7 addendum C seed] seed=6 D_beats=10765 dt_D_beats=10543 legacy_D_beats_skipped=222 sources_drive=164 sources_shot_window=58 sources_shot_expiry_flush=0 sources_drain=0 sources_other=0 non_D_legacy=0
[s7 addendum C seed] seed=7 D_beats=10765 dt_D_beats=10667 legacy_D_beats_skipped=98 sources_drive=69 sources_shot_window=29 sources_shot_expiry_flush=0 sources_drain=0 sources_other=0 non_D_legacy=0
[s7 addendum C seed] seed=8 D_beats=10755 dt_D_beats=10641 legacy_D_beats_skipped=114 sources_drive=87 sources_shot_window=27 sources_shot_expiry_flush=0 sources_drain=0 sources_other=0 non_D_legacy=0
[s7 addendum C total] dt_D_beats=84790 legacy_drive=1031 legacy_shot_window=261 legacy_shot_expiry_flush=0 legacy_drain=0 legacy_other=0
```

### 附录 D：事实修正日志行

```text
[s7 addendum D entryproj] seed=5 t=2550.0 kind_entry=5 kind_post=1 mask=10000 carrier=13 drive=1 shot_setup=true in_window=true
[s7 addendum D entryproj-events] seed=5 t=2550.0 ["Shot subj=13 from=None to=None result=Some(\"off_target\") detail=None x2=Some(0.02) y2=Some(0.41000000000000003)"]
[s7 addendum D entryproj] seed=7 t=3218.5 kind_entry=5 kind_post=1 mask=10000 carrier=13 drive=1 shot_setup=true in_window=true
[s7 addendum D entryproj-events] seed=7 t=3218.5 ["Shot subj=13 from=None to=None result=Some(\"saved\") detail=None x2=Some(0.02) y2=Some(0.455)"]
[s7 addendum D bd195] t=195.3 kind_entry=0 kind_post=0 mask=10000 carrier=12 drive=0 shot_setup=false
[s7 addendum D bd195] t=195.5 kind_entry=0 kind_post=4 mask=10000 carrier=12 drive=0 shot_setup=false
[s7 addendum D ev195] t=195.5 Foul subj=1 detail=Some("foul_hold")
```
