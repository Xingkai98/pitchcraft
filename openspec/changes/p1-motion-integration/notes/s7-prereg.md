# S7 非 save 依赖部分 预注册 v4（C1a）

> 状态：v4 DRAFT，已并入 v3 复核剩余 6 条 must-fix + addendum 预检证据（2026-12-13）。
> 基树：`/root/code/pitchcraft` HEAD `36c1c50`（含 viewfix `55ff81f`）。
> 预检证据（拟入库）：`openspec/changes/p1-motion-integration/notes/s7-preflight.md`
> （本地最终稿 `/tmp/s7-preflight-note-v2.md`；合并主报告 + addendum 全值）。
> 外部完整报告：`/tmp/s7-preflight-report.md` sha
> `dd45923cadefabbc29d8c621dc3342f79ca8e24db60fbd4c89ff819583d84f65`；
> addendum `/tmp/s7-preflight-addendum.md` sha
> `96dea9c888d5a5e4fbc89a59202ff4b8cf8d4bb6c92711968fdee04aec884ea1`（外部，本仓内不可自证）。
> 前置：S6（save 语义）**STOPPED**，见 `notes/s6-save-stopped.md`。
> 本切片不实现、不验收、不声称任何 S6 行为；save-caught epoch / 首锚点 / `P_end` 快照全部随 S6 解冻。
> 本预注册**不** sync/archive 任何 delta spec；§10 只给待 owner 落笔的规格措辞。

---

## 0. 裁决摘要与切片边界

- **D1 = A**：`Dead` 归 `Restart{Dead}`；`Restart` 含 `Prep`（首个准备段静止 `ball`）与
  `Dead`（事件锚定，无 `main`/`ball`）。冻结前先扫 S3C 种子的真实 Option 组合，确认互斥/优先级。
- **D2 = A（两步冻结）**：S7 最终必须迁移 `ShotSetup`/`shot_expiry_flush`，但拆为：
  - **S7a**：状态机/稀疏/快照/终场/dt-bearing 门；不动 `ShotSetup`/`shot_expiry_flush`；
    **不声称全局 dt 不变量**；自带 S3C/A 重 pin。
  - **S7b**：`ShotSetup`/`shot_expiry_flush` 连续化，独立成节、行为重锚；失败回滚到
    **S7a commit**，不是 `36c1c50`。
- **D3 = A**：entry separation 整块（速度清零 + `project_entry_separation` + `st.pos` 同步）
  与 `_` 分支的 `plan_segment_targets` 一起上移；`predictive_adjust_at_decision` 留在快照之后。
  快照合同改为 **快照 == `beat.from`**，不再同时声称 == 上段 `to`。

### 0.1 本切片做（S7a + S7b 合计）

1. `DriveState` 四态互斥（内部 `SegmentState` 仍是**六类**：OpenPlay/Highlight/Loose/
   RestartPrep/DeadBall/ShotSetup；不要写成五类）。
2. 状态键 + 失效 epoch；`movers`-only beat 不失效。
3. 稀疏 `main`/`ball`、新状态首段强制（零位移也发）、高亮期禁发、高亮结束首段强制。
4. 参与者 `movers`、`ε_move = 1e-3 m/段`。
5. `beat.dt`：S7a 只保证 **dt-bearing beat** 的 dt/边界/连续性；S7 完成定义才要求
   **所有生产 beat 都带 dt**（含 ShotSetup/shot-expiry，S7b）。
6. 快照在 D 边界（`process_boundary_events` + decision 后、下一段积分前），p16 对
   `beat.from`，p124 逐拍同 `t`/basis。
7. p16 `beat` 轴迁移；p15 终场源扫描迁移；终场无 `t ≥ dur` beat、末段短 dt。
8. viewer `protocol.js` 的 `beat.dt` 严格校验只在 **S7b** 接门；S7a 不改 protocol.js、
   **不需要 opt-out**（解析器原样），不声称新流严格（见 §9）。

### 0.2 本切片不做 / 不声称

- 不做 `save_x/save_y/save_t`、`save-caught` epoch、`P_end` 提交/快照；不启用 delta spec 的
  save 场景（`specs/event-stream-protocol/spec.md:160` 起）。
- HEAD **不存在** `first_anchor_save_caught` 测试；S7 **不新增、不声称、不写“保持 #[ignore]”**。
  S6 解冻时再建该测试。
- 不做 golden v12、L1 全量 200 场、ratchet、benchmark 重基线（S8b）；golden 仍为已登记预期红。
- 不新增/换用 L1 窗口或 S6 探针窗；不改概率常量、可达性阈值、`2.2m`、`0.25m`、`A_MAX`。
- 不引入 `vx/vy/heading`（D5.2）；`dt` 是段长字段。
- 不 sync/archive delta spec（§10 只写待落笔文本）。

---

## 1. 权威与不变量

### 1.1 时间与边界

- `SIM_DT=0.1`、`DECISION_DT=0.5`、`BEAT_DT=0.2`（`engine/src/motion.rs:21-27`；design D2.1
  `design.md:104-106`）。
- 段边界 `S = sort(B ∪ D ∪ E)`，`B={0.5+0.2k}`、`D={0.5+0.5m}`；主循环
  `while s < dur - 1e-12`（`engine/src/lib.rs:4218-4230`）。
- `beat.t` = 段起点，`beat.dt` = 段长（design D2.3 `design.md:282-288`；delta spec `:7`）。
- 同刻排序：非 beat 事件先，beat 最后；beat 描述事件/决策后的段（design D2.3 `:309-312`；
  delta spec `:21-25`）。
- `ε_move = 1e-3 m/段`（design D5.1 `:586-588`；`engine/src/lib.rs:803`）。
- 唯一段推进入口 `scheduler_advance`（`engine/src/lib.rs:4544-4798`）；唯一生产 beat 发射点
  `emit_segment`（`:8346-8358`）。S7 不得新增第二条 beat 发射路径。

### 1.2 S7a 不变量（只约束 dt-bearing beat）

对每条 `dt.is_some()` 的 beat：

```
0 < dt ≤ 0.2；非终场 dt ∈ {0.1, 0.2}；
beat.t + dt 是调度器段边界（可无 beat），且 beat.t + dt ≤ dur + 1e-9；
beat.t + dt ∈ { 下一条 beat 的 t,
                同刻切段非 beat 事件的 t,
                被抑制的重开判定段边界 t,
                dur }。
```

- **被抑制的重开判定段边界**：`start_corner` / `start_throw_in` 只写 `restart_prep`、
  **不 push 序列化事件**（`engine/src/lib.rs:11168-11198`）。该边界不产 beat，但上一条
  beat 的 `dt` 仍止于该 0.1s 网格。`beat_dt_matches_next_segment` 必须用测试探针记录的
  suppressed-boundary 列表核对**边界类型**，不能继续用“下一条事件落后 ≤0.2s 就算例外”。
- **终场条件式**：最后一条 beat 的 `t+dt` **不强制 == dur**。若 `dur-0.1` 的 finalize
  进入 RestartPrep，该判定段 suppress beat，最后 beat 可早于 dur；硬性要求仅是
  `t+dt ≤ dur`、无 `t≥dur` beat、恰好一条 `half_time` whistle（§6.1）。
- S7a 不声称“所有生产 beat 有 dt”：`ShotSetup`/`shot_expiry_flush` 仍有 legacy 无 dt beat，
  不在本不变量内。S7 完成定义（§4.3）才要求全局。

### 1.3 S7 完成不变量（S7b 后）

生产流中（`t ≥ dur` 除外）**每条** beat 都有 dt，且满足 §1.2 的边界/段长规则；
`legacy_beats == 0`；`shot_window_beats > 0`（防空转，见 §7.1）。

### 1.4 数字口径（三种，不得混写）

1. **仓内指针/公式可复算**：`0.1/0.5/0.2/1e-3/2.0/0.08/10799` 等；A 五窗/S3C 为当前仓内 pin；
   8 seed 非 beat digest 全值见 `notes/s7-preflight.md` §2；**0.195520m**（adjacent/last-known
   预检测量，精确值 `0.195520`）、34,561/40、35,890/252、70 条合法 Highlight 签名、
   `legacy_D_beats_skipped` 1,292、dt-bearing D beats 84,790 均来自预检/ addendum，
   属**仓内可复算**（note §7）。
2. **本仓内不可自证（调用方读数）**：`101/33490`、`4`、`6`、`3.72m`、调用方 `0.19m`
   的精确分母/案例。预检已复现类别/量级，但未逐位复现（§4.4、note §5/§7）。
   注意：**预检的 0.195520m 不是调用方的 0.19m**；不得把两者当同一读数。
3. **本预注册工程设定**：`0.0009/0.0011m`、`≥1.0s` 稳定段、highlight 活跃拍 `>=8`、
   p16 阈值 `beats_at_D>10000`、`main_anchor_checks>1000`、`ball_anchor_checks>100`、
   `mover_anchor_checks>1000` 等；这些不是实测值。`0.4s` 场景同时见 delta spec `:88`。

---

## 2. 状态机与字段

### 2.1 `DriveState` 四态（六类内部 SegmentState）

```rust
enum DriveState {
    Controlled { carrier: i32, mode: ControlMode }, // Dribble | Hold；ShotSetup 归此
    Loose,
    Highlight,
    Restart { kind: RestartKind },                  // Prep(kind) | Dead
}
```

内部调度仍保留六类 `SegmentState`（`engine/src/lib.rs:4862-4905`）：
`OpenPlay / Highlight / Loose / RestartPrep / DeadBall / ShotSetup`。`DriveState` 是发射/状态键
分类，不是替换内部物理类别。

映射（优先级固定；`carrier` **不是互斥 Option**，四个状态 Option 才是）：

| 条件（按优先级） | `DriveState` | 说明 |
|---|---|---|
| `highlight.is_some()` | `Highlight` | 优先；carrier 可同时 >=0（preflight 59,848 行），按此映射 |
| `loose.is_some()` | `Loose` | 球由 `ball` 表达 |
| `dead_ball.is_some()` | `Restart{Dead}` | 庆祝/kickoff 飞行；事件锚定，无 `main`/`ball`；carrier 可同时 >=0（48 行） |
| `restart_prep.is_some()` | `Restart{Prep(kind)}` | `kind ∈ {Corner, ThrowIn, FreeKick}`（`lib.rs:4031-4037`） |
| `shot_setup.is_some()`（且无更高优先级） | `Controlled{carrier, mode}` | 第五个状态位，单列；`in_window`→`Hold`，否则 `Dribble` |
| 仅 `carrier >= 0` | `Controlled{carrier, Dribble}` | 开放比赛 |
| 无 carrier、无四个状态 Option、无 shot_setup | **不变量失败** | 不得静默归 `OpenPlay` |

- **互斥口径（按 preflight 修正）**：四个状态 Option（highlight/loose/dead/restart_prep）
  两两互斥；**carrier 可与 highlight/dead 共存**并按上表优先级映射。不得把 carrier 算进
  “五 Option 互斥”而把 59,896 行合法共存误判为 overlap。
- `shot_setup` 单列为**第五个状态位**（preflight 的五 bit 直方图是四状态 Option+carrier，
  不含 shot_setup，两者口径不同）；归 `Controlled`。shot_setup 与四 Option 的共存需在
  S7a 实现时补扫描（作为独立 bit 的 histogram）。
- `ControlMode::Hold`：`shot_setup.in_window == true` 时 `Hold`，否则 `Dribble`；
  `save-caught` 将来归 `Hold`（S6，不实现）。
- `Dead` 归 `Restart`（D1-A）；`Restart{Prep}` 首准备段发静止 `ball`，`Restart{Dead}` 不发。
  delta spec `:78` 现写“restart（球停固定点）”不覆盖 Dead，§10 给改写文本；design D5.1
  的 restart 行也要补 Dead 子类（§10.1a）。
- 互斥断言：`scheduler_advance` 每边界、`emit_segment` 发射前各一次
  `debug_assert!(drive_state_invariants(st))`，**仅在 `segment_mode`/生产路径生效**
  （legacy 单测/合成 fixture 不炸；合成 fixture 另用扫描工具/单测检查）。
- **冻结前只读扫描（D1 前置，已跑）**：S3C 8 seed、259,845 个 `scheduler_advance` 入口：
  四状态 Option overlap=0；`carrier<0` 且四 Option 全 None=0；carrier 与 highlight/dead
  共存 59,896 行；DriveState 计数 Controlled/Dribble 170,499、Controlled/Hold 409、
  Loose 13,418、Highlight 67,068、Restart{Prep} 7,984、Restart{Dead} 467、invalid 0。
  证据：`notes/s7-preflight.md` §1。
  - **门用 seed1 整场 5400s**（Dead=59），要求四态与 Restart 的 Prep/Dead 子类均 >0；
    不得用 seed4/seed8（其 Dead 入口=0）做 Dead 覆盖。
  - `scheduler_advance` 入口扫描已由 preflight 证明；`emit_segment` 发射前的第二扫描点
    仍为 S7a implementation-time 断言（preflight 未扫）。
  - `shot_setup` 第五 bit 与四 Option 的共存直方图在 S7a 实现时补；若出现未解释共存，
    停止并回 design（不静默按优先级吞掉）。
- `drive_state_exclusive_invariant`：**seed1 整场 5400s**（Dead=59），要求
  Controlled/Loose/Highlight/Restart{Prep,Dead} 计数均 >0；四状态 Option overlap=0；
  carrier 与 highlight/dead 共存按优先级映射（不是 overlap）。缩短 MatchConfig 不足以证明
  四态覆盖；seed4/seed8 的 Dead=0 不能用于 Dead 覆盖。

### 2.2 状态键与两个“变化”

```rust
struct StateKey {
    possession: u8,
    drive: DriveKindKey,     // Controlled{carrier,mode} | Loose | Highlight | Restart{kind}
    save_caught_epoch: u64,  // S7 恒 0；S6 解冻才递增（预留，不验收）
}
```

- 键变化触发首段：球权、carrier id、`controlled ↔ loose`、mode（`Dribble ↔ Hold`）、
  重开 kind、save-caught（S6）。出处：delta spec `:132-134`。
- **拆两个概念，禁止混用**：
  - `handoff_changed`（现有语义）：`SegmentState` kind 变化或 highlight 被替换 → 触发
    速度清零 + entry separation + `st.pos` 同步（物理路径）；
  - `anchor_changed`（新）：`StateKey` 或 epoch 变化 → 只置 `anchor_pending`，不做位置投影。
  若把 `anchor_changed` 接到 `handoff_changed`，`shot_setup.in_window` 等 mode 变化会额外
  触发 entry separation，改变物理——禁止。
- `anchor_pending` 初始 `true`；由该状态第一个实际发射的 `main`/`ball` 消费；
  Highlight/Dead 不消费，由后继非高亮状态首段消费。
- `last_emit: Option<EmitState>`（key + epoch + 已发锚点）是唯一稀疏判据；
  `last_emitted` 继续写兼容旧路径，但**不再作判据**。单测篡改 `last_emitted` 不影响省略。
- `epoch` 只在已发射的 `pass`（含 `result="out"`，只 +1）、`shot`、`tackle`、`whistle`、
  `foul` 处递增；同时清空 `last_emit`。`movers`-only beat 不递增、不改 key。
  epoch 不序列化；不得为 viewer 私加线上字段。出处：design D5.1 `:607-610`；delta spec `:132-134`。

### 2.3 终态与 ShotSetup

- `Restart{Dead}`：无 `main`/`ball`；kickoff/whistle 事件本身是锚点；只发有位移的 `movers`。
- `Restart{Prep}`：见 §3。
- `shot_setup` 存在时归 `Controlled{carrier, mode}`；S7a 仍走 legacy 2Hz，S7b 连续化（§4.3）。
- 终场 `t ≥ dur` 不产 beat；finalize 可以链式跑到 `highlight == None`（§6）。

### 2.4 save-caught stub（不声称）

- `save_caught_epoch` 恒 0；`ControlMode::Hold` 只为 S6 预留，S7 不新增 save 转移。
- HEAD 无 `first_anchor_save_caught`；S7 不新增/不声称/不写“保持 ignore”。S6 解冻时再建。
- 若 S7 重构意外改变 saved shot 的 legacy finalize/球权路径，视为越界：停止并回退。

---

## 3. 稀疏 `main` / `ball` 与首锚点

### 3.1 发射矩阵

| 状态 | 进入状态首段（零位移也发） | 后续段（位移 > ε） | 稳定段 |
|---|---|---|---|
| `Controlled` | `main` | `main` | 省略 |
| `Loose` | `ball`（静止也发） | `ball` | 省略 |
| `Restart{Prep}` | 首个准备段静止 `ball` | 球固定，不再发 | 省略 |
| `Restart{Dead}` | 无 `main`/`ball`（事件锚点） | 无 | 无 |
| `Highlight` | 无 `main`/`ball`（事件=首锚点） | 无 | 无 |

- 判据：`|Δpos| > ε_move` 或 `anchor_changed`。出处：design D5.1 `:590-612`；delta spec `:76-112`。
- `Restart{Prep}` 只有**第一条**准备段发静止 `ball`；其后零位移省略。当前每段都发
  （`engine/src/lib.rs:8289-8308`），S7a 必须改。delta spec `:106`、`:219-225` 已覆盖旧
  主 spec（`openspec/specs/event-stream-protocol/spec.md:219-225`）的“每个准备 tick 都发”。
- **Dead 静态 ball 冲突（修正）**：change delta spec
  `openspec/changes/p1-motion-integration/specs/event-stream-protocol/spec.md:56/:62`
  要求 >2s 死球窗每 2s 发静态 `ball`，与 `Restart{Dead}` 不发 `main`/`ball` 及现有
  `s3c_dead_ball_static_anchor_gap_le_2s`（断言 dead 期无 main/ball）矛盾。S7 规格改为：
  **相邻已发 beat gap ≤ 2.0s**，窗口内 beat 可为空/movers-only，不再要求静态 ball；
  测试意图同批改为 gap 约束（测试名可改为 `s3c_dead_ball_adjacent_beat_gap_le_2s`）。
  §10 给文本。
- Highlight 开始清除旧 `main`；高亮结束后的首个 Controlled/Loose 段强制发；链式高亮继续
  Highlight，不插锚点。

### 3.2 当前实现差距（HEAD）

- Controlled 稀疏/首段已存在（`lib.rs:7127-7147`）；Loose 稀疏/首段已存在（`:8264-8288`）；
  Highlight 已禁 `main`/`ball`（`:8265-8266`）。
- RestartPrep 每段发静止 ball（`:8289-8308`）→ S7a 改首段强制、稳定省略。
- ShotSetup 每 decision 发一次 `main` 且无 dt（`emit_shot_window_beat` `:10124-10135`）→ S7b。

### 3.3 测试（防空转加强）

- `first_anchor_controlled_zero_displacement`：稳定段 **≥1.0s**（不是 0.4s），
  **恰好一条** `main`；首条 `main.x==x2 && main.y==y2`，且 carrier **不在 movers**。
- `first_anchor_loose_zero`：新 loose 立即静止；首条 `ball {x==x2,y==y2,loose:true}`，
  其后无 ball；≥1.0s 覆盖。
- `first_anchor_restart_static_ball`：准备期首段静止 ball；第二准备段起无 ball；
  ≥1.0s 或直到交付前的时间窗覆盖。
- `after_highlight_first_controlled_forces_main`：高亮 finalize 后零位移 Controlled 首段有
  `main {x==x2,y==y2}`，carrier 不在 movers。
- `highlight_start_event_is_anchor_no_main_ball`：至少 **8 个活跃高亮拍**；全无 `main`/`ball`；
  参与者有位移时在 movers 且 `action=="highlight"`。
- `sparse_stable_segment_omits_main_ball`：≥1.0s 零位移，main 只在首段。
- `movers_epsilon_1e-3`：`0.0009m` 省略、`0.0011m` 出现；**open-play 与 highlight 两条
  路径家族都测**（不能只测一条）。
- `movers_only_beat_does_not_invalidate_epoch`：epoch 不变、`last_emit` 不清。
- `invalidation_events_advance_epoch_once`：pass/shot/tackle/out/whistle/foul 各 +1。
- `state_key_mode_change_forces_anchor`：**推迟到 S7b**。S7a legacy ShotSetup 每 decision
  都发 main，测试会空转；S7b 连续化后再测 `in_window` false→true。

---

## 4. `movers` 与 `beat.dt`

### 4.1 `movers` 与连续性

- 只含位移 `> ε_move` 的未罚下球员；高亮参与者 `action:"highlight"`（design D5.1 `:583-590`、
  D5.4 `:767-773`；delta spec `:76-78`）。
- Controlled 下 carrier 不进 movers；Highlight 下旧 carrier/参与者可进。
- 被分离推动且位移 > ε 的球员必须出现；零位移保持上一位置。
- **adjacent 全合同（硬）**：同一实体相邻两次**已发表示**（beat N → beat N+1）满足
  `from(N+1) == to(N)`（米制、f64 逐位），或命中白名单第 0–7 类的确定性签名缺口
  （0 类为 beat-suppressed transition；1–7 类为既合法状态/事件断点）。
  表示 = `main` 或 `mover`；`main` 的 from=`x/y`、to=`x2/y2`；mover 的 from=`from_x/from_y`、
  to=`to_x/to_y`。覆盖 main→main / main→mover / mover→main / mover→mover 四类。
  - **seed42/300s 全合同**：34,561 对；精确断点 **40**；max **0.195520m**。
    四类：main→main 1,029/0 断点；main→mover 25/1；mover→main 49/0；mover→mover 33,458/39。
  - 40 条**全部**是 `dead_restart` 的 **beat-suppressed transition segment**：
    t=110.1（Pass@109.0 out_sideline→throw-in；110.0 边界 kind 1→4，20 movers）与
    t=195.7（Foul@195.5→free kick；195.5 边界 kind 0→4，20 行）。
    已逐条验证 `prev.to == pos(抑制边界)`（0.000000）、`next.from == pos(下一边界)`（0.000000），
    delta 是跨抑制段的连续位移（0.064000/0.195520m）。**unexplained=0**。
  - 旧 **3,182 / 1,373,228** 是 40 seed × 300s 的 **mover-destination-only** 口径
    （不把 main 作目的行，漏 main→main 与 mover→main）；seed42 旧等价为 34,753 个 mover 行 /
    40 断点。新全合同 seed42 是 **34,561 个相邻对**（不是 34,753 行相加；两者分母不同），
    其中含 1,078 个 main 相关对（1,029 main→main + 49 mover→main）、0 断点。
    **不得再用 3,182 当全合同基线**；40-seed 全合同聚合未重跑（时间盒）。
- **last-known 指标（非硬门，signed/ticketed）**：逐实体“最近一次已发表示终点”；
  **main 用 `x2/y2`，mover 用 `to_x/to_y`，main 与 mover 都更新 last**。下一次表示起点：
  main 用 `x/y`，mover 用 `from_x/from_y`。每个省略段允许 **≤ε 漂移**，或与引擎状态对账
  （`st.pos`/事件锚点，容差 `REACH_TOL_M`）。
  - **seed42/300s 全表示**：35,890 行；exact 断点 **252**（>1e-9 252；>1e-6 246；
    >1e-3 43）；max **0.195520m**。
  - 旧 286 / 100 是“只更新 mover 的 last、不写 main 终点”的 stale-main 口径产物
    （carrier main 段结束后 last 停在旧位置，造成 8–13m 伪影）；**不得再用**。
  - 修正后 Highlight→Highlight 实际 **70** 条：高亮参与者被高亮表示覆盖 **11** 条
    （每段位移 >ε，next_from 与 t_end anchor ≤0.5m）；非参与者 sub-ε/beat-gap 合法省略 **59** 条；
    **真实 mover 漏发缺陷 = 0** ⇒ **defects 0 / legal signatures 70**。
  - 若参与者在高亮期位移 >ε 却未发 mover，则该条是缺陷；59 条已逐条排除。
  - 调用方 101/33490 仍**本仓内不可自证**，不再与预检 100 做逐条对照。
- **合法断点白名单（更新）**：
  0. **beat-suppressed transition segment（新增类；seed42/300s adjacent 基线中唯一实测缺口类）**：
     签名 `(seed,t,entity,prev_kind,next_kind,prev_to,next_from,delta,event,transition_boundary)`；
     要求 `prev.to == 引擎在抑制边界的位` 逐位相等、`next.from == 引擎在下一边界的位` 逐位相等、
     `delta` 属于该抑制段内的连续位移。该类不是位置跳变，是表示 cadence gap。
  1. `kickoff`、死球重开（out/goal kick/corner/throw-in/free kick）位置跳变；
  2. `save-caught` 速度重置（无位置跳变，S6）；
  3. **高亮交接的 last-known 首次重现**：逐实体签名/ticket；不得写成“无位置跳变”总括；
  4. **scheduler `_` 分支任意 `state_changed`（Highlight/Loose/Restart/Dead 起始）**都可能调用
     `project_entry_separation`——不只在开放比赛交接入场。`entry_projection_triggers` 必须计数；
     S3C 自然样本只覆盖 5 个边界（0.0036–0.0250m），**Loose/Restart/Dead 起始投影必须用合成
     fixture 覆盖**；
  5. 红牌移除（实体此后不得出现）；
  6. 进球后回中圈（球到 (0.5,0.5)）；
  7. 终场无新段。
  出处：design D2.3 合法断点表 `:326-339`；代码事实 `engine/src/lib.rs:4714-4738`；
  预检 entry 样本见 `notes/s7-preflight.md` §3；全合同/签名见 note §7.A/B。
- 白名单项必须是**确定性签名**（seed,t,event,id,from/to,原因/票号），不得用“handoff 类”大范围豁免。
  S7a 改 beat 形状后须重录 adjacent 全合同（同口径），仍要求 unexplained=0；合法断点计数变化
  逐项登记，不得换 seed/窗口。

### 4.2 `beat.dt`（S7a 与 S7 完成分开写）

- S7a：只对 `dt.is_some()` 的 beat 断言 `0<dt≤0.2`、非终场 `{0.1,0.2}`、边界匹配 §1.2
  （`t+dt` 是 scheduler 边界，可无 beat；抑制边界合法）；legacy
  `ShotSetup`/`shot_expiry_flush` 的无 dt beat 允许存在，**不 claim 全局**。
- S7 完成（S7b 后）：所有生产 beat 带 dt；`legacy_beats==0`；`shot_window_beats>0`。
- `dt=0`/负值/0.4/0.5 一律实现错误。**生产者的 `dt=0.5` 非终场违例由
  `l2_cross_event_invariants`（`engine/tests/realism.rs:1711-1772` 的 `beat_dt_violations`）
  抓，不是 `l2_beat_gap_allowed_set_is_exact` 的 predicate 单测**（后者只测 helper 的允许集）。
- 当前生产无 dt 发射点（S7b 清零）：
  1. 终场排空 `emit_segment(..., dur, None)`（`lib.rs:4259`）；
  2. `shot_expiry_flush`（`:4641`）；
  3. `SegmentState::ShotSetup`（`:4697`）。
  其余 `emit_segment(...,None)` 只在 `!segment_mode` legacy 路径，不计生产；守卫只在
  `segment_mode`/生产路径断言，legacy fixture 不炸。

### 4.3 ShotSetup/shot_expiry 连续化（S7b，独立行为重锚）

S7b 必须显式钉死以下语义，逐项有测试/证据：

1. **carrier 目标**：`plan_mover_targets` 排除 carrier；carrier 只由 `main` 驱动，
   不得同时进入 movers；目标来源与 legacy `advance_shot_setup` 的 5m/decision 推进语义对账。
2. **ball 输入**：确认 legacy `emit_shot_window_beat` 在 `compute_mover_candidates` 前
   `set_ball_pos_norm(st, carrier_pos)`（`lib.rs:10124-10135`）是队形目标输入；迁移时明确
   “预写 ball”与“save/restore”哪一种，测试对账决策前后 `ball_pos`/`motion.ball_m`，不得
   因迁移改变队形目标或球位置输入。
3. **entry/exit motion_valid 与锚点**：进入 ShotSetup（OpenPlay→ShotSetup）与退出
   （ShotSetup→OpenPlay/Highlight/Loose）时的 `motion_valid`、`anchor_pending`、
   `anchor_motion_for_open_play` 调用点逐项钉死；退出首段即使零位移也发 `main`。
4. **提交相零 RNG**：目标/位置提交、积分、beat 发射零 RNG；`SeededRng` 状态前后相同。
5. **decision 相 RNG 顺序保持**：hazard/窗口计时/射门结果抽样顺序与 HEAD 相同；
   逐 seed 断言 RNG 消费序列（可用 `rng_state_of`）或事件结果序列。
6. **P29 window 生命周期**：`p29_window_not_shot_on_arrival`、
   `p29_window_arrival_enters_window_without_shooting`、`p29_window_tackle_cancels_without_shot`、
   `p29_window_commit_rate_falls_with_pressure` 在 S7b **需重写到连续路径**（不是只写“保持
   HEAD 语义/保持绿”）；四条都必须在新调度下重新表达 drive/window 两相。
7. **射门分布/L1 检查**：S7b 跑既有 401–600 窗口的射门结果分布作报告/非恶化对照；
   **不新开 L1 基线、不把 200 场 L1 变成 S7b 门**（完整 L1/ratchet 仍 S8b）。
8. **全量 `l2_cross_event_invariants`**（`realism.rs:1711`）通过；`n_open_play_beats>0`、
   `beat_dt_violations==0`。
9. **S7b 的快照合同**：ShotSetup 连续化后，其 D beat 也必须满足 `from == 同 t 快照`；
   p16 在 S7b 不再 skip legacy ShotSetup D beat。
10. S7b 失败回滚到 **S7a commit**；不得回滚到 `36c1c50` 后把 S7a 的已绿内容一起丢掉。

### 4.4 调用方读数与分类规则（本仓内不可自证）

调用方提供：HEAD 上 `101/33490` 个 `from/to` 不连续、`4` 条 beat 缺 `dt`、`6` 条端点不匹配，
以及一次 `3.72m` 的 shot→pass 跳变。以上调用方数字/案例**本仓内不可自证**；下列每条的
仓内预检测量（可复算）与调用方读数分列标注，不混算。预检分类如下
（全值/细目见 `notes/s7-preflight.md` §5；addendum A/B 全签名见 note §7）：

1. **缺 dt**：seed42/300s = **0 条**；seeds 1..=40 × 300s = **424 条 / 32 seed**，424/424 全部是
   legacy `SegmentState::ShotSetup`（首条 0→5，其余 5→5，0.5s 连续；无 drain/flush 实例）。
   调用方 4 条 @265..266.5 未精确复现；最接近 seed25（264.0–266.0 的 19 条 ShotSetup）。
   处理：不在 S7a 挂 bug；S7b ShotSetup 连续化后 `n_missing_dt==0`。
2. **dt/下拍不匹配**：seed42/300s 仅 **2 条**（109.9、195.3），`t+dt=110.0/195.5` 均为
   **合法无 beat 的抑制边界**，不是生产缺陷：
   - 109.9 终止于 110.0（Highlight→RestartPrep）；
   - **195.3 本身是 OpenPlay→OpenPlay**（dt=0.2 止于 195.5）；**195.5 才由 Foul 触发
     OpenPlay→RestartPrep**。
   调用方 6 条未精确复现。处理：重分类为合法抑制边界，**不挂 bug**；`beat_dt_matches_next_segment`
   用 suppressed-boundary 探针核对边界类型。
3. **`3.72m@268`**：seed42/300s 未复现；t∈[266.5,269.5] 是纯 OpenPlay（carrier=12，无
   Shot/Pass/Foul/Whistle，main 起点连续，最大 0.00091m；无 entry projection）。seed13 在
   t≈268 有 ShotSetup 缺 dt 序列，说明案例可能在 seed13/其它 harness。处理：保留为调用方
   读数（本仓内不可自证）；若在 S7 触碰路径复现 ⇒ STOP，否则不挂 bug。
4. **mover 不连续**：拆 adjacent / last-known 两个口径（§4.1）。
   - adjacent 全合同 seed42/300s：34,561 对 / **40 断点** / max 0.195520m；40/40 是
     `dead_restart` **beat-suppressed transition segment**，unexplained=0（详见 addendum A）。
     旧 3,182/1,373,228 是 40-seed mover-destination-only，不是全合同基线。
   - last-known 全表示 seed42/300s：35,890 行 / 252 exact 断点 / max 0.195520m；
     Highlight→Highlight 真实 70 条 = 11 参与者覆盖 + 59 sub-ε/beat-gap，**defects=0**。
     旧 286/100/227 是 stale-main 口径伪影，不得引用。
   - 调用方 101/33490 仍**本仓内不可自证**；预检 0.195520m 与调用方 0.19m 只是同类现象，
     不做逐条对照。处理：S7 触碰路径 unexplained adjacent=0；高亮 last-known 70 条全签名，
     0 缺陷；不挂 bug。

---

## 5. 观测快照（D3-A）

### 5.1 采样点与顺序

- `s ∈ D`、`s < dur`；在 `process_boundary_events` 与 `decision` 后、下一段积分前；
  条数 `ceil(DUR/DECISION_DT)-1`；`DUR=5400` ⇒ **10799**（p16 `DUR`：`p16_spatial_features.rs:86`；
  公式 `:372`）。首 `t=0.5`；终场不采样。
- p124 `intent_snapshots` 与 `state_snapshots` 同 `t`、同 basis、相邻 push；同一捕获点提交
  （design D2.4 `:383-384`；现有测试 `p124_intent_observations.rs:496-530`）。
- **D3-A 顺序**（`_` 分支与 OpenPlay 分支统一；含球位 save/restore）：
  1. A：边界事件；B：decision；
  2. 在 B 之后、pre-C 的 `plan_segment_targets` **之前**保存
     `ball_boundary = st.ball_pos`（边界球位，含 A 的 finalize 结果）；
  3. **pre-C**：`plan_segment_targets`（`_` 分支，可能通过
     `refresh_highlight_targets_at_decision` 写 `st.ball_pos`）+ 若 `handoff_changed`：
     速度清零 + `project_entry_separation` + `st.pos`/`st.pos_m` 同步（整块一起上移）；
     计划后保存 `ball_planned = st.ball_pos`（积分/队形要用的规划球位）；
  4. C：快照 + intent（同一捕获点），**snapshot.ball 用 `ball_boundary`**；
  5. D：先恢复 `st.ball_pos = ball_planned`，再 `predictive_adjust_at_decision`（留在快照
     之后）→ 积分 → beat。
  这样快照的位置 == `beat.from`；`snapshot.ball` 是边界球位（P16 合同,
  `lib.rs:4995`），不是规划终点。上段 `to` 只在合法 entry projection 断点不同（跨段连续性，
  与快照/from 无关）。
- **披露**：`refresh_highlight_targets_at_decision`（`lib.rs:6344-6350`）在**每个高亮 D** 都写
  `st.ball_pos = h.ball_end`，不只链式高亮。若不做 save/restore，plan 上移会让 snapshot.ball
  变成规划终点，违反 P16 边界球位合同。采用上述 save/restore 后，snapshot.ball 回到 HEAD
  边界球位语义；若任何 D 点仍出现值变化，按观测层重基线记录并在 PR 说明。
  加测试：高亮 D 的 `snapshot.ball == ball_boundary`（事件终点），且快照后
  `st.ball_pos == ball_planned`（积分/队形输入）。
- design D2.4/delta spec 文本改为“快照 == `beat.from`”，删除“同时 == 上段 `to`”的断言；
  §10 给待落笔文本。

### 5.2 p16 迁移

- `state_snapshots_are_per_tick_and_bit_identical`（当前 `#[ignore]`，`p16:360-432`）：
  取消 ignore；保留条数/值域/严格递增/首 t=0.5/frozen 语义；删除旧“每条 beat 在快照轴”
  断言（`:413-431`）。
  新轴规则：
  - `beat.t >= dur` ⇒ 红；
  - `beat.t ∈ D` 且 `< dur` ⇒ 同 t 快照必须存在；
  - **S7a 例外**：`beat.t ∈ D` 但 `dt.is_none()` 的 legacy ShotSetup/shot_expiry beat
    **跳过 from 对账并单独计数 `legacy_D_beats_skipped`**；计数必须等于预注册基线（非静默
    跳过，若为 0 需说明原因）。S7b 该例外清空。
  - `beat.t ∉ D` ⇒ 同 t 无快照，且落在相邻快照之间；**尾段例外**：
    `last_snapshot_t < beat.t < dur`。
- `state_snapshot_positions_match_the_beat_projection_bit_for_bit`（`p16:445-490`，
  当前 `#[ignore]` at `p16:446`）：**取消 `#[ignore]` 并重写**，不是沿用现有 `to` 比较。
  S7a 只对 **`dt.is_some()` 的 D beat**；比较 `main.x/y`、`mover.from_x/from_y`、
  `beat.ball.x/y` 与快照；逐位相等。S7b 迁移后 ShotSetup beat 也纳入（`from == 同 t 快照`）。
  S7a 另加具名 8-seed 测试 `s7a_legacy_d_beats_baseline_8seeds`：循环 seeds 1..=8 全场，
  断言 `legacy_D_beats_skipped` 逐 seed 等于预注册值 198/175/193/157/135/222/98/114。
- 防空转分字段计数（本预注册工程设定，写死数值）：
  - `beats_at_D > 10000`
  - `main_anchor_checks > 1000`
  - `ball_anchor_checks > 100`
  - `mover_anchor_checks > 1000`
  不能只用一个总数；S7a 另断言 `legacy_D_beats_skipped` 与**已钉住的 HEAD 基线**一致
  （`notes/s7-preflight.md` §7.C）：
  seeds 1..=8 = **198/175/193/157/135/222/98/114**（sum **1,292**）；来源
  ShotSetup drive **1,031** + shot_window **261**；flush/drain/other **0**；non-D legacy **0**。
  dt-bearing D beat 每 seed = 10,554/10,588/10,572/10,605/10,620/10,543/10,667/10,641
  （sum **84,790**）。`beats_at_D` 每 seed 10,752–10,765。以上是 anti-vacuity 基线，
  不得“实现时再记录”；若 S7a 后数值不等 ⇒ 停止（说明 beat 形状/调度器意外改流）。
- 新增 `p16_beat_axis_allow_non_decision`：0.7/0.9/1.1 等非 D beat 无快照且落在
  `0.5/1.0` 等相邻快照之间；不得要求所有 beat 在快照轴。
- `state_snapshot_frozen_marks_active_highlight_only` 保持：frozen 只是活跃高亮标签；
  保留“必有非空拍、只在活跃高亮拍非空、非空拍为少数”的防空转。
- **entry projection 定点测试**：构造/选取 `entry_projection_triggers>0` 的边界（S3C 自然
  样本 5 个边界/7 行；Loose/Restart/Dead 起始另造合成 fixture），断言快照位置 == 同 t
  `beat.from`（逐位）。D3 后 projection 在快照与 from 之前，因此这里**没有 entry projection
  白名单例外**；白名单只属于跨段 adjacent/last-known 连续性。
  事实补正：seed5 t=2550.0、seed7 t=3218.5 的 5→1 是 **ShotSetup→Highlight**，
  同 t 事件分别为 `Shot result=off_target` / `Shot result=saved`；不是 generic 状态切换。
- `s3c_entry_projection_is_handoff_only_sim_dt`（`lib.rs:23857`）在 D3 后仍须保持两次
  `SIM_DT` 调用语义；若实现改为单一调用，必须同批改测试并说明预算等价。

---

## 6. 终场

### 6.1 末段与 `t ≥ dur`

- 主循环 `while s < dur - 1e-12`；最后一段 `[s_last,dur]`，`0<dt=dur−s_last≤0.2`；
  非终场仍 `{0.1,0.2}`（design D2.3 `:369-371`；终场节 `design:361-370`；
  delta spec `:56`、`:70-74`）。
- **条件式末段**：最后一条 beat 的 `t+dt` **不强制 == dur**。若 `dur-0.1` 的 finalize
  进入 RestartPrep，该判定段 suppress beat，最后 beat 可早于 dur。硬性要求：
  no `t ≥ dur` beat；所有 beat `t+dt ≤ dur + ε`；恰好一条 `half_time` whistle；
  若最后 beat 结束点 < dur，该结束点必须是已记录的 suppressed boundary。
- `s3c_terminal_no_beats_after_dur_and_last_short_dt`（`lib.rs:23817-23854`）强化：
  `beat.t < dur - ε`；**必须同时覆盖两个 fixture 分支**：
  1. **dur-ending 分支**：无 suppress，最后 beat 以 `dt=dur−s_last` 结束（保留非名义短 dt
     防空转，例如 `dur=30.07`）；
  2. **suppress 分支**：`dur-0.1` 的 finalize 进入 RestartPrep，最后 beat 早于 dur；
     断言该 suppressed boundary 在探针列表且 `t+dt ≤ dur`。
  两分支都必须断言无 `t≥dur` beat、恰一条 `half_time`。不能只测一个分支让短 dt 防空转失真。
- 统一测试名：`s3c_terminal_no_beats_after_dur_and_last_short_dt`（不再另起
  `terminal_no_beats_at_or_after_dur` 同义测试）。

### 6.2 排空循环：只去重 beat，不去重非 beat 事件

现状（`lib.rs:4241-4278`）：`note_event_stream_compaction(drain_start)` →
`suspend_event_index_binding(true)` → `while st.highlight.is_some() { finalize_highlight(...);
emit_segment(...,dur,None) }` → 恢复 → **只按时间戳去重 `EventType::Beat`**（`:4262-4278`）
→ `whistle(half_time)`。

修正后的目标：

- **不得去重非 beat 事件**。HEAD 也只去重 `EventType::Beat`；“保留最后一条终态事件”会丢
  goal-kick Pass 等事实。delta spec 的“同一 dur 上只保留一个终态事件”改写为
  **“只保留一个终态 beat（末段 beat），不新增段”**；finalize 产生的非 beat 事件全部保留。
- `finalize_terminal_at_dur`：循环 `finalize_highlight` 到 `highlight==None`；每轮
  `st.pending_beat=None`（丢弃）；不 flush beat。终场 beat 全部来自主循环最后一段，
  不来自 drain。
- **先验证** drain 的 `emit_segment(...,dur,None)` 在 `segment_mode` 下是否 no-op：
  当前 `finalize_highlight` 的 `set_pending_beat` 调用在 `!segment_mode` 分支
  （如 `lib.rs:10787-10790`），但必须用测试/计数器确认 `segment_mode` 下 drain 期间
  `pending_beat` 始终 None；若不是，先修 guard，再删 emit。测试
  `terminal_drain_emit_segment_is_noop_in_segment_mode` 分两步：
  1. **删除前验证**：对 HEAD/当前段，用 seed 3/7/16/21/36/40 + 300s 复现 6 次 drain，
     断言 `drain_beats_emitted==0` 且每次 drain 调用时 pending 为 None；
  2. **删除后断言**：删除 `emit_segment(...,dur,None)` 后，同输入 `drain` 期 0 beat，
     且非 beat 事件序列不变。
  不能只做删除后断言（会空转）。8 个 S3C 5400s seed 不触发 drain（0 次），不能作样本。
- **exact-sequence fixture 逐结局**：goal / off_target / saved / out / corner / goal-kick /
  链式 PassCaught，各构造终场 `dur` 截断，断言（**saved 只覆盖 HEAD 既有 legacy outcome 的
  终场序列，不测 `save_t/P_end`，不声称 S6**）：
  - 比分与 possession 正确；
  - 非 beat 事件序列（类型、t、关键字段/顺序）与**预注册序列**完全一致；
  - 新高亮链（goal-kick Pass / corner Pass）不被丢。**corner Pass 断言按 HEAD 实际序列**：
    `PassOutOfPlay` 路径不 push pass；角球 delivery pass 在
    `advance_restart_prep_decision` 才发射；fixture 不得假设 finalize 即 push corner Pass；
  - `t≥dur` 无 beat；最后 beat `t+dt ≤ dur`（若以 dur 结束则 == dur；被 suppress 时可早于
    dur）；恰好一条 `half_time` whistle。
- 终场恰好一条 `whistle(detail=half_time)`；若链式产生 `kickoff_again` 转场哨，不得与
  `half_time` 形成同 t 双哨。
- **C1b 冲突登记**：`finalize_terminal_at_dur` 是 **C1a temporary**；design D2.2 的 C1b
  “P_eff=dur 终态缓存、循环退出后零 live finalize”会替换它。必须登记到 S7 PR/design 修订清单，
  不得让 C1b 误以为该 helper 永久保留。
- 顺序合同不变：边界登记早于暂停、暂停/恢复成对；任何 `t≥dur` beat 红。

### 6.3 p15 迁移

`p15_compaction_boundary_is_actually_registered`（`lib.rs:14545-14596`）新扫描判据：

1. `match_events_with_probe` 中 `note_event_stream_compaction(drain_start)` 在
   `finalize_terminal_at_dur(` 之前；
2. `suspend_event_index_binding(true)` 在调用前、`(false)` 在调用后；
3. `finalize_terminal_at_dur` 内固定点循环存在，且不含 `emit_segment`/`beat_event`；
4. 生产段不存在 `[drain_start,..)` 的 beat 时间戳去重（旧 `seen_t` 删除）。
行为侧 `drain_period_bindings_are_suspended_not_gap_reported`（seed 33）保持。
**实现约束**：生产段（`include_str!("lib.rs")` 的 split 前）不得出现 `#[cfg(test)]`
字面量；新 helper 的注释/字符串也不能带它，否则 p15/p31 源扫描会提前截断。

---

## 7. 测试、门与停止线

### 7.1 验收命令（S7a / S7b 分开）

**S7a（不动 ShotSetup/shot_expiry_flush、不改 viewer 默认）**

```bash
cd engine && cargo test                                   # 默认套件；仅 golden 预期红
cd engine && cargo test --test p16_spatial_features
cd engine && cargo test --test p124_intent_observations
cd engine && cargo test --test realism l2_beat_gap_allowed_set_is_exact
cd engine && cargo test --test realism l2_cross_event_invariants
cd engine && cargo test p15_compaction_boundary_is_actually_registered
cd engine && cargo test --test p15_behavior_observation
cd engine && cargo test --lib beat_dt_matches_next_segment
cd engine && cargo test --lib open_play_mover_continuity
cd engine && cargo test --lib s3c_terminal_no_beats_after_dur_and_last_short_dt
cd engine && cargo test --lib s3c_beat_order_events_before_beat_same_t
cd engine && cargo test --lib s3c_entry_projection_is_handoff_only_sim_dt
cd engine && cargo test --lib scheduler_no_internal_beat_event_calls
cd engine && cargo test --lib s7a_nonbeat_event_digest_matches_head
cd engine && cargo test --lib s7a_legacy_d_beats_baseline_8seeds
cd engine && cargo test --lib from_to_continuity_property
cd engine && cargo test --lib production_emit_segment_never_none_in_segment_mode
```

**S7b（ShotSetup 连续化 / 行为重锚 / viewer 严格 dt）**

```bash
cd engine && cargo test                                   # 默认套件；仅 golden 预期红
cd engine && cargo test --test realism l2_cross_event_invariants
cd engine && cargo test --lib all_production_beats_have_dt
cd engine && cargo test --lib beat_dt_matches_next_segment
cd engine && cargo test --lib open_play_mover_continuity
cd engine && cargo test --lib from_to_continuity_property
cd engine && cargo test --lib production_emit_segment_never_none_in_segment_mode
cd engine && cargo test --lib s3c_terminal_no_beats_after_dur_and_last_short_dt
cd engine && cargo test --lib p29_window_
cd engine && cargo test --test p16_spatial_features        # 不再 skip legacy D beat
cd engine && cargo test --test p15_behavior_observation
node --test viewer/protocol.test.js
```

- 默认套件：允许红仅限 `gm_*`/golden（S8b 重基线）；其它红即失败。PR 必须附默认套件
  失败清单，golden 红单独列。
- `s3c_shot_expiry_flushes_legacy_beat_not_overwritten`（`lib.rs:23939`）在 **S7b 退役**
  （删除或改写为新连续语义），不得留红。
- `beat_dt_matches_next_segment` 扩展：8 个 S3C seed、全场 5400s（不只 120s seed1）；
  用 suppressed-boundary 探针校验边界类型；S7a 只 checked dt-bearing beat；S7b 要求
  `legacy_beats==0`。
- `open_play_mover_continuity` 扩展：adjacent 硬合同 + last-known signed 指标分开；
  覆盖 Controlled/Loose/Highlight/Restart/Dead 起始与 entry projection；合成 fixture 覆盖
  Loose/Restart/Dead 起始 projection。
- P29 window lifecycle：§4.3 的四个测试在 S7b **重写到连续路径**后全绿。
- S7a 新门：
  - `s7a_nonbeat_event_digest_matches_head`：8 个 S3C seed，过滤 `EventType::Beat` 后
    序列化全流 sha256，与 preflight note §2 的 HEAD 全值逐 seed 一致。S7a 只允许 beat 形状
    与终场 beat 去重差异，**非 beat 事件不得变**；若变 ⇒ 停止。
  - `from_to_continuity_property`：adjacent **全合同四项转移**（main→main/main→mover/
    mover→main/mover→mover）+ last-known signed 指标；白名单第 0–7 类逐项签名
    （0 类 beat-suppressed transition 必须逐条满足 `prev.to/next.from == 引擎位置`；
    1–7 类为既合法状态/事件断点）；覆盖 state_changed entry projection；
    Highlight→Highlight 70 条全签名、defects=0；调用方 101/33490 不进门。
    基线见 `notes/s7-preflight.md` §7.A/B。
  - `production_emit_segment_never_none_in_segment_mode`：只在 `segment_mode`/生产路径
    断言；legacy fixture 不炸。S7a allowlist **仅** `ShotSetup`、`shot_expiry_flush`
    （终场 drain 的 emit 在 S7a 删除后不得留 allowlist）；要求 `None` 只出现在 allowlist
    且计数与预期相等。
- S7b 新门：
  - `all_production_beats_have_dt`：8 S3C seed 全场；`n_missing_dt==0`；`legacy_beats==0`；
    `shot_window_beats>0` 防空转；同时覆盖 drive 相与 window 保持相。口径：scheduler 的
    ShotSetup 分支用 test-only probe 分别计数 `shot_setup_drive_beats` /
    `shot_setup_window_beats`，两相都必须 >0。S7a 不接此门（编译 ignore 或不加）。
  - `production_emit_segment_never_none_in_segment_mode`：allowlist 清空、`n_none==0`。
- A 五窗/S3C 按 §8 重 pin 后复跑；不跑长测试的预注册阶段只记录命令与门，冻结实现时执行。

### 7.2 变异表（修正）

| 变异 | 必红测试 |
|---|---|
| 去掉首锚点强制 | `first_anchor_controlled_zero_displacement` / `_loose_zero` |
| 每段都发 main/ball | `sparse_stable_segment_omits_main_ball` |
| 高亮期发 main/ball | `highlight_start_event_is_anchor_no_main_ball` |
| 恢复旧“每条 beat 在 2Hz 快照轴” | `p16_beat_axis_allow_non_decision` |
| 快照仍对 `to` | **重写后的** `state_snapshot_positions_match_the_beat_projection_bit_for_bit` |
| 快照挪到积分后 | 同上 + entry-projection 定点测试 |
| 保留终场排空 beat | `s3c_terminal_no_beats_after_dur_and_last_short_dt`（强化名） |
| 只删排空循环不改 p15 顺序 | `p15_compaction_boundary_is_actually_registered` |
| 生产者非终场 dt=0.5 | `l2_cross_event_invariants`（不是 predicate 单测） |
| `ShotSetup` 仍缺 dt | **新写** `all_production_beats_have_dt`（S7b；8 seed、`shot_window_beats>0`） |
| mover 用 2m dead-zone | `movers_epsilon_1e-3`（两条路径） |
| 仍用 `last_emitted` 当稀疏判据 | `last_emitted_not_emission_criterion` |
| mode 变化不触发锚点 | `state_key_mode_change_forces_anchor`（S7b） |
| drain 去重非 beat 事件 | exact-sequence 逐结局 fixture |
| 改一条非 beat 事件（S7a） | `s7a_nonbeat_event_digest_matches_head` |
| 挪一个 mover/main `from`（相邻或 last-known 签名） | `from_to_continuity_property` |
| 重新引入一条 legacy 无 dt beat（S7b） | `all_production_beats_have_dt` |
| 在 segment_mode 加一条 `emit_segment(...,None)`（非 allowlist） | `production_emit_segment_never_none_in_segment_mode` |
| 造 DriveState Option overlap（如 highlight+loose） | `drive_state_exclusive_invariant`（seed1 整场） |
| 高亮 D 让 snapshot.ball 用规划终点 | 高亮 D 球位断言（snapshot ball == ball_boundary） |

### 7.3 停止线

1. 四状态 Option（highlight/loose/dead/restart_prep）overlap 非 0；`carrier<0` 且四 Option
   全 None 非 0；或 `shot_setup`（第五个状态位）出现未解释共存。carrier 与 highlight/dead 共存
   是设计允许，不算 overlap。
2. S7a：非 beat 事件 digest 与 HEAD（preflight note §2 全值）不一致；dt-bearing beat 的
   dt/边界/连续性任一红；legacy_D_beats_skipped 与预注册基线不符。
3. S7 完成：任一生产 beat 缺 dt、非终场 `dt ∉ {0.1,0.2}`、`dt ≤ 0`、`t ≥ dur` beat、
   或 `t+dt > dur + ε` beat。
4. 快照范围必须分阶段：
   - S7a：仅 **dt-bearing D beat** 判 `snapshot == beat.from`；legacy ShotSetup/shot_expiry
     D beat 跳过并计数 `legacy_D_beats_skipped`（基线 1,292），不得写无范围全称；
   - S7b：**全部 D beat**（含迁移后的 ShotSetup）判 `snapshot == beat.from`。
   **D3 后 entry projection 在快照与 from 之前，此处没有 projection 白名单例外**；
   白名单只属于跨段 adjacent/last-known 连续性。
5. p15 边界登记/暂停顺序丢失。
6. S7 触碰路径仍有**无解释 adjacent 违例（0–7 类白名单之外）**；last-known signed 指标与引擎状态对不上；
   `3.72m` 在 S7 触碰路径复现。注意 `6 条不匹配` 在预检中已重分类为合法抑制边界（2 条
   seed42/300s），不是 STOP 项；`101/33490` 未精确复现，按 §4.4 分类。
7. A 五窗安全读数（proj/sep_inf/min）变化或越门；accepted 超既有 cap 未 post-hoc 登记。
8. 改阈值/换 seed/窗口/waiver，或把门改成报告项。
9. S7b：RNG 顺序/消费量改变、P29 window 测试红、射门分布/L1 对照越界、S7b 无法原子回滚到 S7a。
10. S7a 的终场条件式不成立：最后 beat `t+dt > dur`、出现 `t≥dur` beat、或无 suppressed
    boundary 记录却让最后 beat 早于 dur；或 `half_time` 不是恰好一条。

### 7.4 回滚

- S7a 回滚点：`36c1c50`（S6 无 commit；S6 部分实现只在仓外 patch）。
- S7b 回滚点：**S7a commit**；S7b 失败不得回滚掉 S7a。
- 不 accept golden、不 bump `MODEL_VERSION`、不动 viewer saved 分支。

---

## 8. A 五窗 / S3C / digest / 样本

### 8.1 S7a

- 预检证据：`notes/s7-preflight.md`（拟入库最终稿；本地草稿
  `/tmp/s7-preflight-note-v2.md`）。HEAD 8/8 S3C
  全流 sha 与 pin 一致；Option 直方图、8 seed 非 beat digest 全值、entry 样例、drain no-op、
  异常分类均在其中。S7a 非 beat digest 门直接引该 note §2 全值，不引截断值。
- 必受影响：S3C 8-seed `S3C_STREAM_SHA256`/`S3C_STREAM_COUNTS`
  （`lib.rs:21656-21678`）与 A 五窗 `expected_digest`（401–600/601–800/801–1000/
  1001–1200/1601–1800；窗口定义见 `notes/s4.1G-stage2-3201-4000-prereg.md:109-110`）。
- S7a 记录新流 → 重 pin → 复跑绿。S7a 的**非 beat 事件 digest 必须与 HEAD 逐 seed 一致**
  （§7.1 新门）；只允许 beat 形状/数量与终场 beat 去重差异。
- A 五窗安全读数 `proj=0`、`sep_inf=0`、`min_margin > -1e-9`、accepted cap 不变；
  S7a 应与 HEAD 逐位相同，若不同 ⇒ 停止（说明 D3 或状态机意外改了物理）。
- S7a **不改 viewer/protocol.js、不 bump ?v=、不需要 opt-out、不声称新流严格 dt**；
  S7a 引擎流用原解析器原样解析（legacy ShotSetup 无 dt beat 仍按 HEAD 行为通过）。

### 8.2 S7b

- 行为重锚：S3C/A digest、counts、射门分布、L2 分布允许变化；必须单独记录、单独 commit、
  owner 签收。A 五窗硬门仍须全过；accepted 超 cap 必须 post-hoc 登记，不得静默升。
- 完整 L1 200 场/ratchet/benchmark 仍 S8b；S7b 只跑既有 401–600 窗口的射门分布检查与
  `l2_cross_event_invariants`，不新开 L1 基线。射门分布报告命令：
  `cargo test --release --test realism l1_shot_result_distributions -- --ignored --nocapture`
  （report-only，不作 S7b 门）。
- viewer `protocol.js` 严格 dt 与三处 `?v=` bump 在 **S7b** 落地（§9）；S7a 不动。

### 8.3 样本

- 不重选 seed、不新增窗口、不复用 S6 探针窗；S3C 8 seed 与 A 五窗样本固定。
- golden 仍预期红（S8b）；不得用“默认套件红”跳过其它默认门。
- 新 S3C 读数同步 `notes/c1a-slice-streams.json`（保留追溯）。

---

## 9. Viewer `protocol.js` dt 校验（S7b-only 门）

- **S7a**：不改 `viewer/protocol.js`，**不需要任何 opt-out**；解析器原样工作。S7a 不 bump
  `?v=`、不声称新流严格 dt。S7a 的引擎流仍有 legacy ShotSetup 无 dt beat，按 HEAD 原行为解析。
- **S7b**：只定义
  `parseEventStream(input, { requireBeatDt = true } = {})`；严格模式下 `dt` 缺失/非有限/
  `≤0`/`>0.2+1e-9` 直接抛错；出处 delta spec `:7`、`:30`。只提供
  `requireBeatDt` 布尔选项，不引入其它协议分支或自动版本推断。
  - 因 `createGame` 不能转发选项，`viewer/game.js:763` 的内部 parse 调用必须**硬编码**
    `{requireBeatDt:true}`；其余调用点逐点显式传参：
    | 调用点 | 流来源 | S7b 显式参数 |
    |---|---|---|
    | `viewer/game.js:763`（createGame 内） | 新引擎流 | `{requireBeatDt:true}`（硬编码） |
    | `viewer/visual-probe.js:42` | wasm 新引擎流 | `{requireBeatDt:true}` |
    | `viewer/e2e-v2.mjs:84` | 新引擎流 | `{requireBeatDt:true}` |
    | `tools/spacing-sweep-core.mjs:88` | wasm 新引擎流 | `{requireBeatDt:true}` |
    | `tools/visual-review/render-ablation.mjs:561/721` | wasm 新引擎流 | `{requireBeatDt:true}` |
    | `tools/fixtures/generate-real-audit-fixture.mjs:81` | wasm 新引擎流 | `{requireBeatDt:true}` |
    | `viewer/protocol.test.js` | 合成 strict 流 + 显式 legacy 样例 | `true` 与 `false` 两个用例 |
  - 旧捕获/fixture 不通过 `parseEventStream` 的默认路径放宽；若测试需要旧样例，只在
    `viewer/protocol.test.js` 显式传 `{requireBeatDt:false}` 并注释“旧样例”。
  - 生产调用不得靠默认值蒙混：每个上表调用点必须显式写出参数（即使等于默认）。
- **S7b** 改 `viewer/protocol.js` 后按 CLAUDE.md §4 同步每一处 import 的 `?v=`：
  `viewer/game.js:12`、`viewer/visual-probe.js:17`、`viewer/e2e-v2.mjs:5`（三处，不要漏）。
- `viewer/interpretation.js` 已由 `55ff81f` 用 `e.dt`（`:323-343`）；S7 不改其逻辑，
  fallback 只服务旧样例，S8a 删除。
- 跑 `node --test viewer/protocol.test.js` 只在 S7b；不跑全量 viewer（S8a/S9a）。

---

## 10. 待落笔的 spec/design 文本（不 sync/archive）

以下只写建议文本，S7 不执行 sync/archive；由 owner 在冻结前落到 change 的 delta spec/design。

1. **change delta spec `specs/event-stream-protocol/spec.md:78` Restart 措辞**：改为
   “`restart` 含 `Prep`（球停固定点；首个准备段静止 `ball`，其后稳定可省）与 `Dead`
   （事件锚定；无 `main`/`ball`，允许 movers-only beat）。”
1a. **design D5.1 restart 行**（`design.md:590-603`）：补 `Restart{Dead}` 子类：
   “Dead：事件锚定，无 `main`/`ball`；不要求静态 `ball`；相邻已发 beat gap ≤2.0s。”
2. **死球窗口（change delta spec `specs/event-stream-protocol/spec.md:56/:62`；
   design `design.md:361-370`）**：改为“约束对象是相邻已发 beat：`t` 差 ≤2.0s；死球窗口内
   beat 可为空或 movers-only，不再要求每 2s 静态 `ball`。”同步改 `s3c_dead_ball_*` 测试
   意图（改名 + 只判 gap）。
3. **快照（design D2.4，`design.md:374-384` / delta spec）**：改为“快照 == 同 t
   `beat.from`”；删除“同时 == 上段 `to`”的断言；`snapshot.ball` 用 save/restore 的边界球位
   （`ball_boundary`），不是规划终点 `h.ball_end`；entry projection 边界不再作为快照例外。
   `design.md:361-370` 是死球/终场节，不是快照节——不要混用。
4. **终场（design `:361-370` / delta spec `:56`）**：改为“同一 `dur` 上只保留
   一个**终态 beat**（末段 beat），不新增段；finalize 产生的非 beat 事件全部保留。
   最后 beat `t+dt ≤ dur`；若 `dur-0.1` finalize 进入 RestartPrep suppress beat，最后 beat
   可早于 dur。”
5. **C1a/C1b**：登记 `finalize_terminal_at_dur` 为 C1a temporary；C1b 的 P_eff 终态缓存
   会替换它（design D2.2 “循环退出后零 live finalize”）。

---

## 11. DoD（S7a / S7b 分开）

**S7a**

1. S7a 命令块（§7.1）+ 默认套件（除 golden 预期红）全绿；p16 只对 dt-bearing D beat，
   `s7a_legacy_d_beats_baseline_8seeds` 断言 `legacy_D_beats_skipped` =
   198/175/193/157/135/222/98/114（sum 1,292）与预注册基线一致；p124 同拍绿；
   p15 源扫描/行为绿。
2. S7a 非 beat 事件 digest 8 seed == `notes/s7-preflight.md` §2 全值；A 五窗安全读数逐位不变；
   S3C/A digest 重 pin 复跑；Option 直方图/四态 seed1 门通过（note §1）；
   adjacent 全合同 unexplained=0、last-known defects=0/legal 70（note §7）。
3. 终场无 `t≥dur` beat、`t+dt ≤ dur`、drain emit 两步验证（删除前 6 次/0 beat，删除后
   0 beat）、恰好一条 `half_time`；dur-ending 与 suppress 两分支 fixture 都绿。
4. S7a 不改 viewer/protocol.js、不需要 opt-out、不 bump `?v=`、不声称新流严格 dt；
   合成 fixture 覆盖 Loose/Restart/Dead 起始 entry projection。

**S7b**

5. S7b 命令块（§7.1）全绿；`all_production_beats_have_dt`（8 seed、`shot_window_beats>0`）
   绿；`legacy_beats==0`；P29 window 四测**已重写到连续路径**并绿。
6. ShotSetup beat 满足 `from == 同 t 快照`（p16 不再 skip legacy）；终场逐结局
   exact-sequence fixture 绿（corner 按 HEAD 实际 delivery pass 序列）；无非 beat 事件丢失。
7. viewer protocol 严格/legacy 两路测试绿；三处 `?v=` 已 bump；S7b 可原子回滚到 S7a。

**共同**

8. PR 写明 D1/D2/D3 采用情况、S7a/S7b 边界、C1a temporary 登记；不声称任何 S6 行为；
   不 sync/archive delta spec；所有调用方未复现读数标注“本仓内不可自证”。
