# S5b.2 预注册草案（v3 冻结）：tackle 计划时长 / 接触交点 / 端点分离 / 0.027 门恢复

- 状态：**DRAFT v3 — FROZEN（冻结日期 2026-12-11；不实施、不改仓库）**
- 目标树：`/root/code/pitchcraft`，分支 `p1-c1a/2026-12-05`，HEAD `a8670c5`
  （S5b-a2：lookahead D 门控 + pass-only 修复 + tackle repair 回退 HEAD）
- 关联：`openspec/changes/p1-motion-integration/tasks.md` 6.25/6.26/6.27/6.28；
  `design.md` D5.4/D6.1；`specs/match-engine/spec.md`「高亮参与者的可达性检查与修复」；
  `specs/pitch-viewer/spec.md`；`specs/event-stream-protocol/spec.md`。
- 本草案只定义 S5b.2 的判据、算法、协议/viewer 改动、预注册窗口与停止线；不写实现、
  不改仓库、不跑测试。
- 建议落盘文件名：`openspec/changes/p1-motion-integration/notes/s5b2-tackle-prereg.md`。
- **冻结声明**：探针读数来自外部日志（`/tmp/s5b2_probe_ext_1_80.log`、
  `/tmp/s5b2_probe_ext_401_600.log`，**本仓内不可自证**）；实现树与探针路径相同才逐位
  一致，确定性成立不等于跨树逐位相同。最终门以**实现树重测**为准，探针读数只作基线与
  可行性证据。

## v3 修订摘要（按协调者裁决 + 扩展探针）

1. **准入用 B**：`actual-heading 交点 + actual-heading 目标可达 + written_endpoints_ok +
   gap≥0.029 + v_end≤mode_cap+1e-9`，零 RNG。B 是唯一准入口径；A/A′ 只作探针对照。
2. **计划时长**：`T' ∈ {0.5,0.6,…,1.2}s`（0.1s 网格）；主计划在 `T'` 与端点候选间选择，
   时长选择计入主计划，**不是 repair**（0.5s 单侧 0.8804m、相对 1.761m，0.027 门需
   2.835m(x)/1.836m(y)；固定 0.5s 的 B 通过率为 **0%**，见 §1.6）。
3. **端点方案/距离**：`scheme 0R/0/1/2/3`；固定 `d =
   [1.2,1.6,2.0,2.4,2.8,3.2,3.4,4.0,4.4,4.8]` m；主计划 `T'` 升序 → scheme 序 →
   `d` 升序，首个全通过即主计划。
4. **fallback**：主计划失败后 `MoveEnd`（改交点/端点，`T'` 可在集合内重选）→
   `Infeasible`；**ExtendT 不再是独立档**；三态 `Primary / MoveEnd / Infeasible`。
5. **P1/P2**：逐类型 200-seed 合计；`P1=P/C≥0.95`（success/fail 各一，all-tackle 报告）；
   `P2=F/C≤0.05`，`F` = fallback attempts（**含 Infeasible**；`rejects⊂attempts`，不再
   加一次）；逐 seed 报 `C/F/R`，`C≥20 且 F/C>10%` 停查；`C=0` panic；fail 覆盖下限；
   不用 1801–2000。探针 B 基线 **98.51/98.79%**、no-solution **0.087%**，最终以
   实现树重测为准。
6. **事件/协议**：tackle 事件增加 **`duration = t_end − t`**（字段名 `duration`）；
   0.1s 网格；新流必写；viewer 缺失时回退 `tackleSeconds=0.5` 仅兼容旧 fixture；
   `tackleSecondsMax=1.2`；`game.js` 无逻辑改动。
7. **覆盖/确认**：`C_success/C_fail ≥200` 且 `C_fail>0` 的 seed 数 ≥100；
   独立确认窗 4001–4200 仅在需要一次确认时预注册，用后污染。
8. **固定门**：0.027 恢复且判据不变；A 五窗/digest 重锚；L1 F2 401–600 仅作后续
   标定基线（[16,30] 不 waiver）。
9. **实施顺序**：engine（plan-time `T'`/交点/端点/事件 duration）→ viewer
   （config/interpretation/buildTimeline/tests）→ 去 ignore+五窗 → S8b 重锚；
   每步验收见 §8。
10. **冻结日期 2026-12-11**；探针读数与实现树可能有小差，最终门以实现树重测为准。

---

## 1. 问题与证据链

### 1.1 当前 HEAD 的 tackle 行为（a2 收窄）

a2 已把 V5 的 tackle repair 接线**整体回退 HEAD**：事件 `x2/y2` 写 `victim_pos`，
`subject_end/carrier_end` 写前视锚点，不移动接触点/端点、不拒绝发射、不产生
`highlight_settle_repairs` 计数；`tackle_stream_participants_not_overlapping` 恢复
`#[ignore = "S4 事件端点间距；S5b.2 可达性/修复迁移（不得静默删）"]`，**0.027m 判据不动**。
出处：`/root/code/pitchcraft/engine/src/lib.rs:15918`（ignore 与测试本体）、
`design.md` D5.4「S5b-a 范围（2026-12-11，收窄为 a2）」、`tasks.md` 6.25/6.26。

因此，当前 tackle 端点的 0.027m 门是**已知红且被移交**，不是已修复；S5b.2 必须按可达性/
修复机制恢复，不能删除测试或放宽判据（`tasks.md` 6.25）。

### 1.2 S4.1 遗留读数（仓内 note）

`tackle_stream_participants_not_overlapping` 在 S4 最终流上 seed1 subject/carrier 端点
间距 **0.0194m < 0.027m**；独立构建的 base S4 同样红 ⇒ 属 S4 事件端点几何
（tackle 0.5s 直接位移回放），不是 S4.1 引入。出处：
`/root/code/pitchcraft/openspec/changes/p1-motion-integration/notes/s4.1-predictive-separation-prereg.md`
§7.9/§7.10.1；`tasks.md` 6.25。

### 1.3 0.5s 时长不够：可复算的几何下界

按 `notes/s5b-a-probe.md` §2.2 的同一积分器复算（`A0=6.4`、`S0=9.8`、`SIM_DT=0.1`、
`MotionMode::Chase` 上限 `BALL_LOCAL_SPRINT_MS=6.8`，半隐式 Euler：

```python
A0, S0, dt, cap = 6.4, 9.8, 0.1, 6.8
for T in (0.5, 0.6, 1.0, 1.1, 1.2):
    v, x = 0.0, 0.0
    full = int(T / dt + 1e-9)
    rem = T - full * dt
    for _ in range(full):
        v = max(v + min(cap - v, A0 * (1 - v / S0) * dt), 0.0)
        x += v * dt
    if rem > 1e-9:
        v = max(v + min(cap - v, A0 * (1 - v / S0) * rem), 0.0)
        x += v * rem
    print(T, round(x, 4), round(v, 4))
```

| T (s) | 零速起步净位移 (m) | 末速 (m/s) |
|---:|---:|---:|
| 0.5 | 0.8804 | 2.8085 |
| 0.6 | 1.2069 | 3.2650 |
| 1.0 | 2.9127 | 4.8121 |
| 1.1 | 3.4265 | 5.1378 |
| 1.2 | 3.9707 | 5.4423 |

（0.5/0.6 行为本算式新增；1.0/1.1/1.2 行与 `notes/s5b-a-probe.md` §2.2 一致。）

两人相向零速起步、各走 0.8804m ⇒ 0.5s 内相对关闭最多 **1.761m**（2×0.8804，四舍五入）。
0.027 门（`0.9 × TACKLE_SETTLE_GAP_NORM`）在 x 向需 `0.027×105=2.835m`、y 向需
`0.027×68=1.836m`。因此**共点/近接触在 0.5s 内不可能达到 0.027 门**（x/y 两向都不够）；
把 0.5s 当作唯一主计划时长，会把合法的 T'>0.5s 选择错误计入 repair（V5 的 99.8% 形态）。
这正是 v2 把时长选择纳入主计划的几何依据。

### 1.4 V5 旧 tackle repair 被审阅判 BLOCK（外部记录，本仓内不可自证）

以下四条是 V5 审阅/会话读数与结论；除已登记到 `tasks.md` 6.27 的 99.8%/5.55% 外，
**本仓内不可自证**（V5 审阅记录/会话读数未落盘）：

1. **分母误导**：99.8%（8029/8048）是 settle 端点修正，不是 reachability repair；
   初版可达性失败仅 19/8048（0.24%）。若全算进 5% 门，tackle-inclusive 总率 **5.55% > 5%**。
   仓内登记：`tasks.md` 6.27「必须披露（不得隐去）」明确记录 99.8% 与 5.55%，并标注
   二者本仓内不可自证。
2. **修复顺序缺档 ①**：旧实现从未先试「原目标延长 T」，直接进入移点/端点修正。
3. **修复标签错**：`moved=true` 仍返回 `ExtendT`，三态不互斥，审计无法区分延长与移点。
4. **事件字段错**：`x2/y2` 仍写 `victim_pos`，未写 spec 要求的双方可达集交点；
   `outcome.contact` 也未同步。

### 1.5 B2/B3/B4 审阅结论（外部记录，本仓内不可自证）

B2/B3/B4 三轮审阅（会话/外部审阅记录，未入库）的汇总结论是：**旧 V5 tackle repair
不得作为 S5b.2 基础**。具体为：① settle 端点修正不得冒充可达性 repair；② 修复顺序必须
先延长 T、后移点；③ `ExtendT` 只在 targets 未变时返回；④ 事件 `x2/y2` 与
`outcome.contact` 必须是双方可达集的确定性交点。仓内对应锚点：
`design.md` D5.4 tackle 行（交点目标、S5b.2 才恢复 0.027 门）、`tasks.md` 6.27
（99.8% 披露与重新定义分子/分母的要求）、
`notes/s5b-a-stream-digests.md` §5/§8（V5 收窄与 tackle 回退的真实记录）。

> 结论：S5b.2 不是「把 V5 重新接上」，而是**重新定义主计划**：把规范要求的时长选择、
> 端点外移与接触交点纳入主计划，只把「移动接触点/端点 / 拒绝」计入 fallback。
> 这样既恢复 0.027m 门，也不再让 99.8% 的合法时长/端点选择污染 5% 分母。

### 1.6 扩展探针实测（外部日志，本仓内不可自证）

探针：seeds 1–80 / 401–600，候选 **3349 / 8094**（合计 11443）。
原始日志：`/tmp/s5b2_probe_ext_1_80.log`、`/tmp/s5b2_probe_ext_401_600.log`
（**外部记录，本仓内不可自证**；实现树重测才作最终门）。

| 口径 | T'≤0.9 | T'≤1.1 | T'≤1.2 | 说明 |
|---|---:|---:|---:|---|
| A：`written_endpoints_ok`+gap≥0.029+v_end≤cap，best-case | 97.6% / 97.8% | — | 99.91% / 99.93% | 只作对照 |
| A′：A + actual-heading 目标可达 | 68.1% / 68.2% | 97.6% / 98.0% | 99.46% / 99.67% | 只作对照 |
| **B：A′ + actual-heading 交点** | **62.9% / 63.6%** | **95.5% / 96.3%** | **98.51% / 98.79%** | **准入采用** |

（表内为 seeds 1–80 / 401–600 两组读数。）

其他读数：

- **固定 0.5s**：A 通过率 0.66% / 0.93%；A′/B **0%**；0.5s 最大 gap A 0.0366/0.0388
  （scheme1 少数），B 0.0319/0.0328。
- **B 的最小 T'**：median **0.9s**，mean **0.927 / 0.949s**；T'=1.2 处 **100/204 个**
  （3.0% / 2.5%）；1.3–1.5 仅 138 个 ⇒ **1.2s 上限足够**。
- **残余 no-solution**：A 1/11443；A′/B **10/11443（0.087%）**；其中 9 个是
  actual-heading/边线，1 个真 gap。B 下 401–600 no-solution **5/8094（0.062%）**。
- **scheme 使用（B）**：0R 22–24%、0 27–29%、1 35–36%、2 8–9%、3 4%。
- **d 峰值**：1.6 / 1.2 / 2.0 / 2.4；**1.2–4.8 足够**。
- A′→B 交点差异 **0 候选**；B 相对 A′ 的唯一额外严格性是 actual-heading 目标可达。

**裁决**：准入用 **B**；T' 网格 **0.5–1.2s（0.1）**；scheme **0R/0/1/2/3**；
`d = [1.2,1.6,2.0,2.4,2.8,3.2,3.4,4.0,4.4,4.8]`；主计划 T' 升序 → scheme 序 →
d 升序，首个全通过；P1/P2 以实现树重测为准，探针 B 基线 98.5–98.8%、no-solution 0.087%。

---

## 2. 目标与硬判据

### 2.1 术语、计数与恒等式（先定义，避免事后改口径）

- **候选 C**：每个进入 tackle emit 入口的 tackle 决策，含 success 与 fail。
  `note_highlight_candidate` 恰调用一次。
- **主计划 P**：在 `T' ∈ {0.5,0.6,…,1.2}s` 与端点候选间选择满足全部检查的组合；
  **时长选择、端点外移、接触交点都属于主计划**，不是 repair。
- **fallback F**：主计划失败后进入 `MoveEnd → Infeasible` 的候选；`F` = fallback
  attempts（**含 Infeasible**，`rejects⊂attempts`，不再加一次）。为审计拆分：
  `F = E + M + R`：
  - `M` = MoveEnd 成功（改交点/端点，`T'` 可在集合内重选）；
  - `R` = Infeasible（不发射，`R ⊂ F`）；
  - `E` = 未分类 fallback 残差，**必须为 0**（恒等式守卫）。
- **恒等式**：`C = P + F`；`F = E + M + R`；`E = 0`；`R ⊂ F` 不得与 F 相加双计。
  （协调者口径中的 `F=attempts+Infeasible` 按「attempts 已含 Infeasible、不双计」实现为
  `F = attempts`，`R` 是 F 的子集。）
- **report-only 计数**：
  - `X` = 主计划使用了 `T'>0.5s` 的候选（`X ⊆ P`，`0 ≤ X ≤ P`）；
  - `Y` = 主计划使用了端点外移的候选（`Y ⊆ P`，`0 ≤ Y ≤ P`）；
  - `Z` = best-case 对照与 actual-heading 准入不一致的候选（差值计数，见 §3.2）。
  `X/Y/Z` 都不进入 F 分子。
- **分母**：该类型全部候选（success / fail / all-tackle），逐 seed 报 `C/F/R`；
  不允许只用「已发射事件」或「成功事件」作分母。
- **不用 1801–2000**：若需独立确认，预注册全新窗（建议 4001–4200）跑一次，用后即污染，
  不得再当 holdout；401–600 不得用于调 S5b.2 参数。

### 2.2 硬判据

| ID | 判据 | 分子/分母与口径 | 停止线 |
|---|---|---|---|
| P1 | **主计划可行率 ≥95%** | 逐类型 200-seed **合计**：`P/C ≥0.95`，success/fail 各一；all-tackle 报告；探针 B 基线 98.51/98.79%，最终以实现树重测为准 | 任一类型 <95% ⇒ 停止 |
| P2 | **fallback 总率 ≤5%** | 逐类型 200-seed **合计**：`F/C ≤0.05`；`F` = fallback attempts（含 Infeasible，`rejects⊂attempts` 不双计）；另报 `M/C`、`R/C`、`E=0`；探针 no-solution 0.087%，最终以实现树重测为准 | 任一类型 >5% 或 `E≠0` ⇒ 停止 |
| P3 | **端点间距 ≥0.029** | 每个已发射 tackle 的 `tackle_anchor_gap`；JSON 4 位小数解析后另测 ≥0.027 | 任一事件 <0.029 ⇒ 停止；不得只靠 JSON round 过关 |
| P4 | **恢复 0.027 门** | `tackle_stream_participants_not_overlapping` 去掉 `#[ignore]`，判据仍为 `d ≥ 0.9 × TACKLE_SETTLE_GAP_NORM` | 红即停止；不得删除/放宽测试 |
| P5 | **A 五窗** | 401–600 / 601–800 / 801–1000 / 1001–1200 / 1601–1800，每窗 200 seed：0 投影、0 分离不可行、子步 `min_margin > -1e-9`；digest/accepted 重锚 | 任一窗红 ⇒ 停止 |
| P6 | **pass-only rate 不回归** | 沿用 a2：逐 seed repair ≤5%、reject ≤5%；另报总量对 a2 的差 | 任一 seed >5% 或总量比 a2 差 >1pp ⇒ 停止定位 |
| P7 | **p53 / p31 / l2 / 子步预算** | `p53_same_team_spacing_ge_2m`、`p53_same_team_spacing_holds_between_anchors`、p31 系列、`l2_cross_event_invariants`、`l2_sent_off_kickoff_seeds`、`s4_1r_stage2_base_red_holdout_2001_2600`；`|Δv| ≤ A_MAX·SIM_DT`、`d ≥ 2.2m` 不放宽 | 任一红 ⇒ 停止 |
| P8 | **零 RNG** | 接触交点扫描、端点候选、`live_lookahead`、MoveEnd/Infeasible 决策均不消费 RNG；候选 result 不重抽 | 任何规划 RNG 消耗 ⇒ 停止 |
| P9 | **不改常量/不 waiver** | 不改概率/评分常量；不放宽 0.027、0.029、2.2m、0.25m、A_MAX、5%；不事后改分母 | 需要放宽任一物理门/阈值 ⇒ 停止报告，不 waiver |
| P10 | **S3C / digest 重锚** | 8-seed 全流 sha256 + events/beats 重录；A 五窗 digest 重录；post-hoc 变更单列 | 未重锚、静默替换旧 pin 或 pin 后红流 ⇒ 停止 |
| P11 | **L1 F2 只作后续标定基线** | 401–600，200 场，report-only；[16,30] **不 waiver**；标定在 S5b.2 之后单开（`tasks.md` 6.28） | 不得在本片宣称 F2 绿或改行为常量 |
| P12 | **duration 协议/viewer 一致** | 事件 `duration = t_end − t`；viewer `highlightEndTime = t + duration`；`tackleSeconds` 为默认/回退、`tackleSecondsMax` 为上限；viewer 测试绿 | duration 缺失/越界/与 t_end 不一致，或 viewer 仍用固定 0.5 ⇒ 停止 |

**逐 seed 停查（不是 P1/P2 硬门）**：逐类型逐 seed 报 `C_s/F_s/R_s`；
若 `C_s ≥20 且 F_s/C_s >10%` ⇒ 停止定位（检查长尾 seed）。

**覆盖下限**：`C=0` 的聚合类型 ⇒ `panic!("no_candidates")`；
`C_success ≥200` 且 `C_fail ≥200`（200-seed 合计）；`C_fail>0` 的 seed 数 ≥100；
低于任一 ⇒ 停止（不得用 success 摊薄 fail 或让 0/0 绿）。

> A 窗的仓库口径是 `min_margin > -1e-9`（`MIN_MARGIN_EPS=1e-9` 只吸收 `d − 2.2m` 的
> IEEE-754 减法噪声；物理门仍是 `d ≥ 2.2m`），即 a2 note 的「0/200 + 子步 min>0」
> 语义；EPS 不是物理容差，任何 `margin < -1e-9` 仍失败
> （`notes/s5b-a-stream-digests.md` §4.1）。

---

## 3. 算法细节（确定性、可复现、零 RNG）

> 本节中的扫描分辨率（256 等分）、二分次数（24）、数值 epsilon（可达 `1e-7`、
> 二分精度 `1e-9`、距离平局 `1e-12 m²`）和固定 `d` 阶梯均为**确定性工程初值/裁定值**，
> 不是实测常量；批准后不得用 401–600 调参。0.029/0.027/0.25/2.2/A_MAX 等门仍按
> §2 与附录 A 的仓内出处，不放宽。

### 3.1 入口状态与回滚快照

tackle 入口仍按 D5.4 的顺序：先确定 result/success（消费既有 success roll），
在 lookahead 前提交 possession/transition 等前视纯输入闭包，再做规划。

但 S5b.2 的 `Infeasible` 会**不发射事件**，因此必须在提交前保存快照、在 Infeasible 时回滚：

- **必须回滚**：`possession`、`transition`（不发射事件就不能改变控球/转换）；
- **建议回滚，按 `cp_commit` 语义裁决**：`tackle_cooldown[def_id]`、`last_contact_pair`、
  `contact_age_ticks`（若保留，必须在测试/报告中说明「拒绝的候选仍触发冷却」）；
- 不写 `st.highlight`、不写 `st.pos`、不发事件、不发 beat movers。

RNG 只保留入口已有的 success roll；规划与回滚**不重抽、不补偿**。回滚字段清单需在实现
测试中逐项断言（见 §7）。

### 3.2 接触点：双方可达集在起点连线上的确定性交点

输入：`def_id`（subject）、`victim`（carrier）、`t_start = t`、`T'`（当前候选时长，
见 §3.3）、`mode = MotionMode::Chase`、`arrive = ArriveMode::Impact`。

1. **起点口径**：优先使用与 `live_lookahead` 一致的**入口后状态**（零速 + 入口分离后的
   `shadow.pos_m`）；若 `R_actual` 从 `st.pos_m` 起步，必须显式记录入口分离造成的差异，
   并最终以 `live_lookahead` 端点对账为准。
2. **线段**：`p_s = start(def)`、`p_c = start(victim)`（米制）；
   `q(u) = p_s + u · (p_c − p_s)`，**`u ∈ [0,1]`，禁止外推**。
   退化 `|p_c − p_s| < 1e-9` 时：取接触点 `p_c`，轴向 `+x`，跳过区间搜索。
3. **准入谓词（B）**：`R_actual_i(u,T')` = 零速起步 + **保留 `st.motion[id].heading`** +
   真实 `T'`（`floor(T'/SIM_DT)` 整步 + 余数步）+ 同一 `step_motion`；要求
   `|pos_end − q(u)| ≤ REACH_TOL_M + 1e-7` 且 **`v_end ≤ mode.speed_cap() + 1e-9`**。
   分离不在单参与者谓词里重复实现，由最终 `live_lookahead`（含分离）对账。
   **交点本身必须由 `R_actual` 双方同时通过**（B 口径）；best-case
   `participant_end_reachable` 只作探针对照（A/A′），不参与准入。
   `best-case` 与 `actual` 的差异可作 report-only（`Z`），不得静默用一种冒充另一种。
   最终：`written_endpoints_ok` + `tackle_anchor_gap ≥0.029`（见 §3.3/§3.5）。
   不得用 ceil(T'/SIM_DT) 多给时间。
4. **区间扫描**：
   - `u` 取 **256 等分**（含 0、1），标记 `R_actual_s(u) ∧ R_actual_c(u)`；
   - 对每个 true 连续段两端各做 **24 次二分**（24 次后 u 区间宽 ≈ `(1/256)/2^24
     ≈ 2.3e-10 < 1e-9，足够）；
   - `EPS_REACH = 1e-7 m`（可达比较数值余量，不是物理容差）；`U_EPS = 1e-9`（二分精度，
     不是 1e-9 归一化可达容差）；区间宽度 < `1e-6` 视为空；
   - 保留所有不连续区间，不假设单峰。
5. **选择**：取所有**实际可达**交区间中离原接触点 `c0 = victim_pos` 最近的点；
   `u* = clamp(u_c0, 区间)`；若多个点等距（平方距离差 ≤1e-12 m²），**取较大 `u`**。
   交点 `I(T') = q(u*)`（归一化）；`u_c0` 由 `c0` 投影到线段得到（`c0 = p_c` 时为 1）。
6. **无交点**：若在某个 `T'` 无交区间，该 `T'` 候选不可行；主计划继续试下一个 `T'`。
   若 `T' ∈ {0.5..1.2}` 全部无交区间 ⇒ 主计划失败，进入 MoveEnd；MoveEnd 也失败 ⇒
   `Infeasible`。
7. **数值**：交点与区间只依赖 f64 确定性运算；无 RNG、无 HashMap 迭代、无排序不稳定性。
   最终含分离的端点仍由 `live_lookahead` 产生，交点本身不叠加分离。

### 3.3 计划时长与端点候选

**时长集合**：`T' ∈ {0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2}` 秒（0.1s 网格，
绝对时长，相对 `t_start`；上限 = `HIGHLIGHT_T_MAX_S=1.2`）。主计划按 `T'` **升序**尝试。

**为什么 0.5s 经常不可行**：见 §1.3；0.5s 零速单方位移 0.8804m，双侧相对 1.761m，
小于 0.027 门所需的 1.836m(y)/2.835m(x)。因此主计划必须允许 `T'>0.5s`；
`T'>0.5s` 是合法计划选择，不是 repair（`X` report-only）。

**端点方案（按结果语义分组）**：

| 方案 | subject 目标 | carrier 目标 | 用途 |
|---|---|---|---|
| 0R（结果感知，主） | success: `I`；fail: `offset(I, −â, d)` | success: `offset(I, +â, d)`；fail: `I` | 保持现有 success「被抢者被推走 + 抢断者停在接触点」/ fail「防守者回撤 + 被抢者仍控球」语义；只让一方外移 |
| 0（双侧对称，备选） | `offset(I, +â, d)` | `offset(I, −â, d)` | 规范「两侧外移」的直译；fallback/备选 |
| 1 | 各自当前 heading 前推 `d` | 各自当前 heading 前推 `d` | fallback（避免 180° 掉头） |
| 2 | subject 沿 heading 前推 `d` | `I` | fallback（追身抢断常见几何） |
| 3 | `p_s`（防守者起点） | carrier 沿 heading 前推 `d` | fallback |

说明：`â = unit(p_c − p_s)` 指向被抢者原位置一侧。方案 0R 的方向与现有
`tackle_settle_points` 的 success/fail 语义一致（success：carrier 沿 `+â` 被推走、
subject 停在接触点；fail：subject 沿 `−â` 回撤、carrier 停在接触点）。方案 0 复用现有
`tackle_repair_targets`/`tackle_scheme_targets` 的 scheme 0 双侧对称方向（subject `+â`、
carrier `−â`），它不保留上述结果语义，故只作 fallback/备选。方案 1–3 复用现有
`tackle_scheme_targets` 的 1–3 语义；新增 0R 不改变现有 helper 的文档表与单测。
`offset(I, dir, d)` 表示先把 `I` 转米制、用 `offset_in_pitch_m` 沿 `dir` 外推 `d`、再转回归一化。

**外移距离候选（固定阶梯）**：

`d = [1.2, 1.6, 2.0, 2.4, 2.8, 3.2, 3.4, 4.0, 4.4, 4.8]` m（升序、确定性）。
探针 B 的 d 峰值为 1.6 / 1.2 / 2.0 / 2.4，1.2–4.8 足够；`3.4` 保留现有
`TACKLE_SETTLE_REPAIR_OFFSET_M` 作候选。每个 `T'`/scheme 按该阶梯逐档尝试；
gap 不足或不可达的档自然跳过，最终仍用 `tackle_anchor_gap` 验证。

0.5s 的几何下界仍成立：单侧最大位移 0.880m，而 0.027 门沿 x 向需 2.835m；
即使把 d 取到 4.8m，0.5s 也到不了 ≥0.029 的 gap。探针固定 0.5s 的 B 通过率为 **0%**，
与 §1.3 一致；因此 T'>0.5 必须作为主计划选项。

**主计划选择规则**：

1. `T'` 升序（0.5 → 1.2，最短可行优先）；
2. 每个 `T'` 内方案顺序 `0R, 0, 1, 2, 3`；
3. 每个方案内 `d` 升序；
4. 对每个候选，要求：
   - 双方 `R_actual` 可达（真实 `T'`、Impact、实际 heading、零速入口）；
   - `ends`（`live_lookahead` 含分离）的 `v_end ≤ mode_cap + 1e-9`；
   - `live_lookahead` 后 `written_endpoints_ok(st, &intent, &ends, t_start + T')`；
   - `tackle_anchor_gap(&intent.plans, &ends) ≥ 0.029`；
5. 第一个全部满足的组合即主计划；**不记 repair**；若 `T'>0.5` 计 `X`，
   若用了端点外移计 `Y`（report-only）。

### 3.4 fallback：MoveEnd → Infeasible（无独立 ExtendT）

主计划失败后：

1. **MoveEnd**：改接触点/端点，`T'` 可在 `{0.5..1.2}` 内重选。
   - 对每个 `T'` 重算接触交点 `I(T')`（同 §3.2，最近 `c0`，实际可达）；若 `T'` 无交点，跳过。
   - 对每个 `I(T')`，尝试方案 `0R, 0, 1, 2, 3` × 固定 `d` 阶梯（同 §3.3）：
     - `R_actual` + `v_end ≤ mode_cap+1e-9` + `written_endpoints_ok` +
       `tackle_anchor_gap ≥0.029`；
     - 记录实际总移动：`|I(T') − I(T0)| + subject_move + carrier_move`（米制，clamp 后；
       `subject_move/carrier_move` 统一按「target 到 `I(T')` 的米制距离」计）。
   - 选择实际总移动最小的组合；平局按 `T'` 升序 → 方案顺序（0R 先）→ `d` 升序。
   - 接受后记 `MoveEnd`；事件 `x2/y2 = I(T')`、`outcome.contact = I(T')`；
     `subject_end/carrier_end` 由 `live_lookahead` 产生。
2. **Infeasible**：全部 MoveEnd 失败 ⇒ 回滚 §3.1 快照，不发射事件/高亮，不写端点。
3. **ExtendT 不再是独立档**：时长已在主计划 `T'` 集合内选择；`ExtendT` 字段删除，
   或仅保留为 `X = primary with T'>0.5` 的 report-only 计数，绝不进入 F。

**三态计数（测试必须钉住）**：

- `Primary`：主计划成功（可含 `T'>0.5`，不记 repair）；
- `MoveEnd`：主计划失败且移点成功；
- `Infeasible`：不发射，状态回滚；
- 不允许 `moved=true` 仍返回 `Primary` 但不改 targets；不允许 `MoveEnd` 时 targets 未变；
- `C=P+F`、`F=E+M+R`、`E=0`。

### 3.5 事件写出字段

以 `contact = I(T')` 为准：

| 字段 | 写入值 |
|---|---|
| `x/y` | `def_pos`（防守者实际起点，保留） |
| `x2/y2` | **接触交点 `contact`**（不是 `victim_pos`） |
| `duration` | **计划时长 `T'`（秒）**，`= t_end − t`，0.1s 网格，`0.5 ≤ T' ≤1.2` |
| `result` | 既有 success/fail 判定，不改概率 |
| `loose_x/y` | success：`deflect_point(def_pos, contact, TACKLE_DEFLECT_DISTANCE, def_id, victim)` 重算；fail：不适用 |
| `carrier_from_x/y` | **实际起点 `victim_pos`**（保留，便于 viewer 演「带球中被抢」） |
| `subject_end_x/y` | `ends.anchor(def_id)`（`live_lookahead` 含分离结果，在 `t+duration`） |
| `carrier_end_x/y` | `ends.anchor(victim)`（同上） |
| `outcome.contact` | **接触交点 `contact`**（success/fail 都同步） |
| `intent.ball_end` | success = 重算后的 loose；fail = contact（`outcome_ball_end`） |

其他约束：

- Engine 侧 `Event` 增加 `duration: Option<f64>`（仅 tackle 写；JSON `{:.4}`；
  `Event::default` 为 None）；协议解析与事件流断言同步；
- `possession`/`transition` 在 success 时保持现有语义；`Infeasible` 时回滚，不改变控球；
- `st.highlight` 用 `Highlight::from_ends(&intent, &ends, outcome, None)`；
- finalize 仍用 `outcome.contact` 驱动球位、用 `ends` 锚点驱动参与者位置；
- finalize 网格 `P_end = ceil(t_end/SIM_DT)·SIM_DT`，`t_end = t + duration`；
- `subject_end/carrier_end` 与交点不是同一个量：交点是接触点，端点是分离后的积分位置；
- 0.027 测试读事件 JSON 的 `subject_end_x/y` 与 `carrier_end_x/y`，因此必须保证
  JSON 4 位小数序列化后仍 ≥0.027。

### 3.6 确定性、零 RNG 与平局规则

- 规划全程不传 `rng`；`live_lookahead` 本身零 RNG；候选扫描/二分/排序均确定性。
- 平局顺序：`T'` 升序 → 方案顺序 `0R, 0, 1, 2, 3` → `d` 升序 → `u` **较大**；
  不依赖 HashMap 迭代、浮点排序或浮点相等以外的隐式顺序。
- **id 规则**：tackle 固定一对参与者，`subject = def_id`、`carrier = victim`，平局不交换
  角色；若未来出现多 pair 候选，按 `(subject_id, carrier_id)` 升序作为最终平局键。
- 每个候选只评估一次；`Infeasible` 不重抽 candidate result。
- 规划前后用 RNG 状态探针断言：除入口已有的 success roll 外，规划阶段零消耗。

### 3.7 计数、恒等式与披露（防止再次出现 99.8% 分母误导）

每个 tackle 候选记录：

- `C[tackle]`：全部候选（success + fail）；
- `P[tackle]`：主计划成功；
- `F[tackle]`：进入 fallback 的候选；
- `M[tackle]`：MoveEnd 成功（`M ⊆ F`）；
- `R[tackle]`：Infeasible（`R ⊆ F`）；
- `E[tackle]`：未分类 fallback 残差（必须 0）；
- `X[tackle]`：主计划使用 `T'>0.5`（report-only，`X ⊆ P`）；
- `Y[tackle]`：主计划使用端点外移（report-only，`Y ⊆ P`）；
- `Z[tackle]`：best-case 对照与 actual-heading 准入差异（report-only）；
- 不再使用 `highlight_settle_repairs` 作为分母；若保留字段，只能作历史兼容，
  测试必须断言它不进入 F。

**恒等式（每个类型/seed）**：

1. `C = P + F`；
2. `F = E + M + R`；
3. `E = 0`；
4. `0 ≤ X ≤ P`、`0 ≤ Y ≤ P`、`0 ≤ Z ≤ C`。

**必须同时报告四组数**：

1. 主计划可行率（P1）；
2. 时长延长使用率 `X/P`（report-only；>0.5s 是合法主计划选择，不是 repair）；
3. 端点外移使用率 `Y/P`（report-only；这正是 V5 的 99.8% 在新口径下的去向）；
4. fallback 总率 `F/C`（P2），拆分 `M/C`、`R/C`、`E=0`、success/fail/all-tackle、逐 seed。

不得用第 2/3 组数掩盖第 4 组数，也不得把第 2/3 组数重新塞回 F 分子。

### 3.8 复用 helper 与改动边界

| helper/常量 | S5b.2 用法 | 改动边界 |
|---|---|---|
| `tackle_scheme_targets`（scheme 0–3） | fallback MoveEnd 的 0/1/2/3 候选；0 为双侧对称 | 语义与文档表不变；既有单测保留 |
| `tackle_repair_targets` | scheme 0 的双方外移实现 | 保留；仅作为 fallback 0 的底层 |
| `tackle_anchor_gap` | 最终端点间距（归一化） | 不改口径；≥0.029 硬门 |
| `written_endpoints_ok` | 发射前准入（真实 T + impact 语义） | 不改判据；tackle 另加 B 口径（actual-heading 交点/目标 + `mode_cap`） |
| `predict_participant_end` | 廉价端点预测/`pos_err`（保留 heading） | 可能需要增加返回 `v_end`/实际可达的兄弟函数；不改现有签名语义 |
| `participant_end_reachable` | 仅探针 A/A′ 对照（best-case） | 不改现有 pass/shot 调用；**不参与 B 准入** |
| `offset_in_pitch_m` | 沿接触轴/heading 外移 + 场地钳制 | 保留 best-effort 语义；最终仍用 `tackle_anchor_gap` 验证 |
| `TACKLE_SETTLE_REPAIR_OFFSET_M=3.4` | 固定 `d` 阶梯中的一档 | 保留 |
| `TACKLE_SETTLE_GAP_NORM=0.03` | 0.027 门（`0.9×`） | **不改**；0.029 是预注册余量门 |
| `HIGHLIGHT_T_MAX_S=1.2` | 主计划 `T'` 上限 | 保留；事件 duration 上限 |
| `motion::reachable` / `integrate_substeps_masked_ex` | 同一积分器/分离 solver | 不改；零 RNG 契约保持 |
| `live_lookahead` | `subject_end/carrier_end` 的唯一来源 | 不改其零 RNG/刷新语义 |
| `tackle_settle_points` / `tackle_settle_endpoints_separated` | 纯函数与单测 | 保留；事件路径可不再调用，但不得删除 0.027 覆盖 |
| `deflect_point` / `outcome_ball_end` | success loose 按交点重算 | 保留函数；入参 contact 改为交点 |
| `note_highlight_repair` / `MotionProbe` | 三态计数 + `X/Y/Z` report-only | 新增 tackle 字段/断言；不把时长/端点选择计入 F |

---

## 4. 协议与 viewer 改动

### 4.1 事件字段推荐：`duration`

**推荐**：tackle 事件增加 `duration`（秒，f64），语义为**计划时长** `T' = t_end − t`，
写在事件上；`t` 不变。取值 `{0.5,0.6,…,1.2}`（0.1s 网格，容差 1e-9），JSON 4 位小数。
`subject_end/carrier_end` 是 `t + duration` 时刻的连续积分位置；finalize 网格
`P_end = ceil((t+duration)/SIM_DT)·SIM_DT`。

推荐 `duration` 而不是 `t_end` 的理由：

- `t` 已在事件上，`duration` 是相对量，seek/重排/重锚时不会与绝对时钟漂移；
- 与 `beat.dt` 同语义，viewer 直接 `t + duration`；`t_end` 需要再做一次减法；
- 若用 `t_end`，仍需要 duration 供 `interpretTackle` 的接触上限/逼近上限使用，
  等于多一个冗余字段；若保留两者，必须断言 `t_end = t + duration`。

若协调者选 `t_end`：语义为绝对秒，必须满足 `t_end = t + duration` 且与 finalize 网格
一致；viewer 仍按 `t_end − t` 求时长；协议必须校验两者一致。

**兼容性（v3 冻结）**：
- 新流 tackle 事件**必须**携带 `duration`（0.1s 网格，`0.5 ≤ duration ≤1.2`）；
- 严格协议解析缺失 `duration` ⇒ 报错；
- viewer 的 `interpretTackle`/`highlightEndTime` 仅在合成/旧 fixture 缺字段时回退
  `config.interpretation.tackleSeconds=0.5`，并打 warning；新流不得静默回退；
- 字段名固定为 `duration`；若未来改用 `t_end`，必须单开协议变更并校验
  `t_end = t + duration`。

### 4.2 Viewer 文件 / 函数

| 文件 | 改动 |
|---|---|
| `viewer/config.js` | D6.1 迁移：`interpretation.beatSeconds=0.2`、`interpretation.tackleSeconds=0.5`（默认/回退）、`interpretation.tackleSecondsMax=1.2`（校验上限）、`interpretation.highlightSeconds=0.5`；删除/退役 `tickSeconds` 的 tackle 用法 |
| `viewer/interpretation.js` | 新增 `tackleDuration(e)`：优先 `e.duration`，否则 `e.t_end − e.t`，否则 `config.interpretation.tackleSeconds`；`interpretTackle`（约 157 行起）用 `dur` 替换 `config.interpretation.tickSeconds`：逼近上限 `0.6×dur`、接触上限 `t0+dur−0.05`、终点 `t0+dur`、退化锚点；`highlightEndTime`（约 349 行）tackle 分支返回 `e.t + tackleDuration(e)`；`buildTimeline`（约 426 行）逻辑不变，active highlight 窗口经 `highlightEndTime` 自动用事件时长 |
| `viewer/protocol.js` | `validateBaseEvent` 的 tackle 分支增加 `duration` 校验：有限数、`0.5 ≤ duration ≤ 1.2`、0.1s 网格（1e-9）；若选 `t_end` 则校验 `t_end = t + duration`；缺失/越界抛错 |
| `viewer/game.js` | **逻辑不改**：`buildGameIndex`/`_eventEnds`/`_highlightEnd` 都从 timeline 锚点推导，事件时长经 `interpretation.js` 自动生效；仅按缓存规则同步 import `?v=` |
| `viewer/index.html` / `viewer/app.js` | 按 CLAUDE.md 缓存规则同步 `?v=` 链：`game.js → interpretation.js`；若 `game.js` 内容变化，再同步 `app.js → game.js` 与 `index.html → app.js` |
| `viewer/engine.wasm` | 引擎改动后重建 wasm；`app.js` 已有 `?v=${Date.now()}` 自动 cache-busting |

**D6.1 语义更新**：`tackleSeconds=0.5` 从「固定高亮时长」改为「默认/回退时长」；
新增 `tackleSecondsMax=1.2` 作为协议/viewer 校验上限；实际时长以事件 `duration` 为准。
若希望只保留一个配置键，可用 `tackleSeconds: { default: 0.5, max: 1.2 }`；本草案采用
两个平铺键，语义等价。`game.js` 不使用固定 0.5，无需改。

**范围控制**：本片只替换 **tackle 路径**的 `tickSeconds` 用法（`interpretTackle` /
`highlightEndTime`）；`interpretation.js` 中其他动画铺满整拍的 `tickSeconds` 用法按
D6.1 的既有迁移另行处理，不在 S5b.2 内顺手扩面。若 D6.1 迁移尚未完成，S5b.2 至少
保证 tackle 事件 duration 生效，其他路径不回归。

### 4.3 Viewer 测试

| 文件 | 测试/断言 |
|---|---|
| `viewer/interpretation.test.js` | 现有 tackle 测试把 `TICK` 改为事件 `duration`；新增 `duration=0.5` 与 `duration=1.1`：`interpretEvent` 无锚点晚于 `t+duration`；防守者/被铲者在 `t+duration` 到位；`buildTimeline` 在 `t+duration` 的 beat 不被高亮窗口排除；`highlightEndTime` 缺 duration 时回退 `tackleSeconds`；`tackleSeconds`/`tackleSecondsMax` 与引擎 `DECISION_DT`/`HIGHLIGHT_T_MAX_S` 同步 |
| `viewer/protocol.test.js` | tackle `duration` 合法 0.5/1.1/1.2；缺失/NaN/字符串/<0.5/>1.2/非 0.1 网格抛错；若选 `t_end`，校验一致性 |
| `viewer/game.test.js` | `_eventEnds`/`_highlightEnd` 对 duration=1.1 的 tackle 覆盖到 `t+1.1`；seek 到 `t+0.6` 仍在该高亮窗口 |
| `viewer/app.test.js` | 若 app 集成流变化，补一条 duration=1.1 的回放/窗口断言（按实际需要） |

### 4.4 协议/spec 改动清单（草案阶段只列，不落仓库）

| 文件 | 改动 |
|---|---|
| `openspec/changes/p1-motion-integration/specs/event-stream-protocol/spec.md` | 新增 Requirement「tackle 计划时长」：tackle 事件 SHALL 携带 `duration`（或一致的 `t_end`）；`duration = t_end − t`，0.1s 网格，`0.5 ≤ duration ≤1.2`；`subject_end/carrier_end` 在 `t+duration`；finalize 网格 `ceil(t_end/SIM_DT)`；事件排序/高亮驱动不变。新增 scenario：`t=10.0, duration=1.1` 高亮到 11.1，期间禁 main/ball，11.1 后首段接力 |
| `openspec/changes/p1-motion-integration/specs/pitch-viewer/spec.md` | 修改「tackle 0.5s 跨 3 段」为「tackle 时长由事件 duration 决定；0.5 为默认/回退」；新增 1.1s 跨段 scenario；`highlightEndTime`/`interpretTackle`/`buildTimeline` 用事件时长；`tackleSeconds=0.5`、`tackleSecondsMax=1.2`；`game.js` 无需改 |
| `openspec/changes/p1-motion-integration/specs/match-engine/spec.md` | D5.4 tackle 行/「抢断接触点（S5b.2）」scenario：主计划在 `T' 0.5–1.2` 与端点候选间选择；duration 写入事件；接触点=双方可达集交点；写 `x2/y2`/`subject_end`/`carrier_end`/`outcome.contact`；无交点 infeasible；0.027 门恢复 |
| `openspec/changes/p1-motion-integration/design.md` | D6.1：`tackleSeconds` 默认/回退 0.5，新增 `tackleSecondsMax=1.2`；`highlightEndTime` 用事件 duration；`game.js` 不改；D5.4：tackle 时长是计划参数，不是 repair |
| `openspec/changes/p1-motion-integration/tasks.md` | 6.27 范围/判据更新：时长进主计划、P1/P2 统计口径、duration 协议/viewer；6.28 不变 |

---

## 5. 预注册种子/窗口

| 用途 | 种子/窗口 | 次数 | 说明 |
|---|---|---|---|
| **探针（已完成；外部日志）** | 1–80 与 401–600 | 3349 / 8094 候选 | B 通过率 98.51/98.79%；固定 0.5s B 0%；no-solution 0.087%；最小 T' median 0.9；d/scheme 分布见 §1.6；**本仓内不可自证**，实现树重测为准 |
| **0.027 端点门**（主） | seeds 1–29（现行 `for seed in 1..30u64`） | 29 场 | 测试本体不改；去 ignore 后先跑；便宜、先拦截 |
| 0.027 端点门（扩展，报告） | 1–200 或 A 五窗 | 200/窗 | 可选；不得替换主跑，不得挑 seed |
| **A 五窗** | 401–600、601–800、801–1000、1001–1200、1601–1800 | 5 × 200 | 0 投影 + 0 分离不可行 + `min_margin > -1e-9`；digest/accepted 重锚 |
| **tackle P1/P2** | 401–600 | 200 | 逐类型 200-seed 合计：`P/C≥0.95`、`F/C≤0.05`；逐 seed 报 `C/F/R`；`C≥20 且 F/C>10%` 停查 |
| **pass-only 回归** | 401–600 | 200 | 同一 rate 测试；逐 seed ≤5%；对 a2 1.32%/0.66% 报差 |
| **L1 F2（后续基线）** | 401–600 | 200 场 | report-only；[16,30] 不 waiver；标定在 S5b.2 之后单开 |
| **S3C 全流** | seeds 1–8 | 8 | record + guard；sha256/events/beats 重录 |
| **独立确认（仅在需要时）** | 4001–4200 | 200 | 预注册全新窗，跑一次；用后污染，不再当 holdout；**不用 1801–2000** |
| 调参/开发 | 不设（401–600 禁调参） | — | 若必须改参数，先停、另立预注册；不得用 401–600 调 S5b.2 |

补充规则：

- 401–600 同时是 A 窗与 P1/P2/F2 窗：只作**测量/确认**，不作调参；一旦因该窗读数改参数，
  该窗按 post-hoc 处理，并换用新开发窗/新确认窗复测。
- A 窗 accepted cap 当前为 401=2、601=2（已是 post-hoc）、801=1、1001=0、1601=0；
  S5b.2 出现新 accepted 时**不得静默升 cap**，必须 post-hoc 登记并停止充当独立确认窗；
  accepted 超 cap 直接红/停止。
- 0.027 主跑必须先于昂贵跑；若 0.027 或 P1/P2 红，不进入 A 五窗全量。
- **探针不改变行为**：已完成（外部日志）；B 基线 98.51/98.79%，固定 0.5s B 0%，
  no-solution 0.087%。若实现树重测无法达到 `P/C≥0.95`，停止，不放宽门（见 §6）。

---

## 6. 停止线（Stop-line）

出现以下任一情况，**停止报告，不 waiver、不改概率/评分常量、不事后改分母**：

1. 任一类型 `P/C <95%`（200-seed 合计）。
2. 任一类型 `F/C >5%`，或 `E≠0`，或 `C≠P+F`、`F≠E+M+R`。
3. 逐 seed 停查红：`C_s≥20 且 F_s/C_s>10%`。
4. `C=0` 的聚合类型；`C_success<200` 或 `C_fail<200`；`C_fail>0` 的 seed 数 <100。
5. 0.027 端点门红；或任一已发射 tackle 的归一化端点间距 <0.029。
6. A 五窗任一红：投影 >0、分离不可行 >0、子步 `min_margin < -1e-9`。
7. P53 / p31 / l2 / 子步预算 / stage2 任一红。
8. pass-only repair/reject 任一 seed >5%，或总量比 a2 差 >1pp（回归）。
9. 回滚字段不平衡（Infeasible 后 possession/transition 等快照未逐项恢复）。
10. S3C/窗口 digest 未重锚、静默替换旧 pin，或 pin 后 guard 红流。
11. 事件 `duration` 缺失/越界/与 `t_end` 不一致；viewer 仍用固定 0.5；或 `tackleSeconds`
    默认/上限与事件 duration 冲突。
12. 任何物理门/阈值需要放宽：0.027、0.029、2.2m、0.25m、A_MAX、5%、[16,30]；
    或需要改概率/评分常量；或试图用 401–600 调参。
13. 规划阶段出现 RNG 消耗；或 `Primary/MoveEnd/Infeasible` 三态不互斥；或 `ExtendT`
    重新作为 fallback 档出现（违反 v2 裁决）。
14. 实现树重测显示 `T'∈{0.5..1.2}` + 固定 `d` 阶梯仍无法达到 P1≥95%；
    或 `v_end ≤ mode_cap+1e-9` 的严格准入导致 P1<95%（不得放宽 cap）。
15. 事件 `duration` 的 0.5–1.2 范围与 `t_end`/finalize 网格不一致，或 viewer 的
    `tackleSeconds` 默认/上限与协议常量漂移。

---

## 7. 测试计划

### 7.1 新增/修改的引擎测试

| 测试 | 种子/规模 | 断言 |
|---|---|---|
| `tackle_contact_intersection_is_deterministic` | 构造几何 + 若干 seed | `u∈[0,1]` 禁外推；双方实际 heading 可达交点；同输入同输出；无交点返回 None；零 RNG |
| `tackle_contact_intersection_prefers_nearest_to_original` | 多区间构造 | 选离 `victim_pos` 最近点；平局取**较大 u**；`EPS_REACH=1e-7`、`U_EPS=1e-9` |
| `tackle_contact_uses_actual_heading` | 构造 + rate 跑 | 交点由 `R_actual` 双方同时通过（B）；best-case 只作 `Z` 对照；不得用预筛冒充准入 |
| `tackle_primary_selects_shortest_feasible_duration` | 构造 + 多 seed | `T'` 升序；首个全部通过即主计划；`T'>0.5` 不记 repair，计 `X` |
| `tackle_primary_plan_feasible_rate_ge_95` | 401–600，200 seed | 逐类型 200-seed 合计 `P/C≥95%`；all-tackle 另报；分母=全部候选 |
| `tackle_fallback_repair_reject_le_5pct` | 401–600，200 seed | `F/C≤5%` 逐类型合计；`F=E+M+R`；`M/C`、`R/C`、`E=0` |
| `tackle_counter_identities` | 全量 rate 跑 | `C=P+F`、`F=E+M+R`、`E=0`、`0≤X≤P`、`0≤Y≤P`、`0≤Z≤C` |
| `tackle_endpoint_offset_and_duration_not_counted_as_repair` | 全量 rate 跑 | `X`、`Y` 可 >0，但 `F` 不含它们；`highlight_settle_repairs` 不参与 F |
| `tackle_tristate_primary_move_infeasible` | 构造不可达/可移点 | 三态恰一；MoveEnd 至少一个 target/交点变；Infeasible 不发射；无 `ExtendT` fallback |
| `tackle_move_end_writes_intersection` | 构造需移点几何 | `x2/y2 = 新交点`；`outcome.contact = 新交点`；端点来自 lookahead |
| `tackle_no_intersection_infeasible` | 构造无交点 | 不发射事件/高亮；possession/transition 必须回滚；cooldown/last_contact_pair 按 §3.1 裁决断言；无 RNG |
| `tackle_event_writes_duration_and_intersection` | 多 seed | `duration = t_end−t`，0.5–1.2、0.1 网格；`x2/y2`/`outcome.contact`=交点；`carrier_from`=实际起点；success 的 loose 按交点重算 |
| `tackle_endpoint_gap_ge_0_029_after_json` | 1–29（独立）+ 401–600（复用 rate 跑的事件流） | 事件 JSON（4 位小数）解析后 `subject_end`/`carrier_end` 间距 ≥0.029；同时 ≥0.027 |
| `tackle_v_end_le_mode_cap` | 构造 + rate 跑 | 准入的 `v_end ≤ mode_cap+1e-9`；`written_endpoints_ok` 仍必须通过 |
| `tackle_fixed_d_ladder` | 构造 | `d=[1.2,1.6,2.0,2.4,2.8,3.2,3.4,4.0,4.4,4.8]` 升序；gap 不足/不可达档跳过；不是动态 `D_i` |
| `tackle_stream_participants_not_overlapping` | **seeds 1–29** | **去掉 `#[ignore]`**；判据仍 `d ≥ 0.9 × TACKLE_SETTLE_GAP_NORM`；`seen > 0`；测试本体不删 |
| `tackle_plan_zero_rng` | 构造 | 规划前后 RNG 状态一致（除入口 success roll） |
| `tackle_scheme_targets_match_documented_table` | 既有 | 保留；新增 0R 的结果感知目标单测，不改变 0–3 表 |
| `tackle_anchor_gap_helper` | 构造 | `tackle_anchor_gap` 与事件字段同源；`None` 处理 |
| `tackle_coverage_floor` | 401–600 | `C_success≥200`、`C_fail≥200`、`C_fail>0` 的 seed 数 ≥100；否则 panic/停止 |

### 7.2 回归门

| 门 | 命令/测试 | 判据 |
|---|---|---|
| 0.027 端点 | `cargo test --release --lib tackle_stream_participants_not_overlapping -- --nocapture` | 绿；**判据不变** |
| tackle rate | `S5B_SEED_START=401 S5B_SEED_END=600 cargo test --release --lib repair_rate_and_reject_rate_within_budget -- --nocapture --test-threads=1`（S5b.2 扩展 tackle 断言） | P1/P2 + 恒等式；pass-only 仍 ≤5% |
| A 五窗 | `s3b_actual_10hz_projection_zero_over_official_*`（5 个） | 0 投影 / 0 分离不可行 / min > -1e-9；digest/accepted 重锚 |
| p53 | `p53_same_team_spacing_ge_2m`、`p53_same_team_spacing_holds_between_anchors` | 绿；2.2m 不放宽 |
| p31 | p31 系列 | 绿；上限门不借 S5b.2 放宽 |
| l2 | `l2_cross_event_invariants`、`l2_sent_off_kickoff_seeds` | 绿；样本若需重锚按既有规则 |
| 子步/stage2 | `s4_1r_stage2_base_red_holdout_2001_2600` | 600 seed；proj=0/sep_inf=0；min > -1e-9；digest 重锚 |
| S3C | `s5a_stream_fingerprint_recorded` + `s3c_stream_fingerprint_guard` | 8/8 重录；pin 后 guard 绿 |
| 默认套件 | release lib + integration | 除既有预期红（如 `gm_canary`）外全绿；不新增红 |
| viewer | `node --test viewer/interpretation.test.js viewer/protocol.test.js viewer/game.test.js` | duration 0.5/1.1；`highlightEndTime`；beat 排除窗口；协议校验 |

### 7.3 验收顺序（建议）

1. 探针（401–600，只读）→ 记录 0.5s/T' 可达性；若 P1 前提不成立，停止。
2. 0.027 单测 + 新增交点/duration/三态单测（分钟级）。
3. tackle rate 401–600（P1/P2 + 恒等式 + 覆盖下限）。
4. viewer 单元测试（duration 协议/interpretation/buildTimeline）。
5. S3C 8-seed 重录 + guard。
6. A 五窗记录 → 确认硬门 → 重 pin digest → 复跑绿。
7. 默认 lib / integration / L1 F2（report-only）。
8. 独立审阅闭环（High 收敛到 0）后才算完成。

---

## 8. 实施步骤与成本（4 核 2 路）

### 8.1 分步清单与每步验收

| 步骤 | 估计 | 内容 | 验收 |
|---|---:|---|---|
| **0. 探针（已完成）** | 0.5 开发日已消耗 | 1–80 / 401–600 外部日志：A/A′/B、固定 0.5s、最小 T'、scheme/d、no-solution；见 §1.6 | 读数已落盘（外部、本仓内不可自证）；实现树重测为准；不改行为/不调参 |
| **1. Engine** | 2–3 开发日 | plan-time `T'`（0.5–1.2）、B 口径 actual-heading 交点/目标准入、固定 `d` 阶梯、scheme 0R/0/1/2/3、MoveEnd/Infeasible、事件 `duration`、回滚、恒等式计数、单测 | 单测 + P1/P2 + 恒等式 + 0.027 绿 |
| **2. Viewer/协议** | 0.5–1 开发日 | `config.js`、`interpretation.js`（`interpretTackle`/`highlightEndTime`/`buildTimeline`）、`protocol.js`、测试；`game.js` 逻辑不改，仅 `?v=` | `interpretation.test.js`/`protocol.test.js`/`game.test.js` 绿；duration 0.5/1.1；beat 窗口；协议校验 |
| **3. 去 ignore + 五窗** | 1 开发日 | 0.027 去 ignore、A 五窗记录/重 pin、S3C 重录、accepted cap post-hoc 登记 | 0.027 绿；A 五窗 0 投影/0 分离不可行/min>-1e-9；digest pin 后 guard 绿；cap 变更单列 |
| **4. S8b 重锚** | 1–2 开发日 | golden/L1/benchmark/perf 重锚；`engineFingerprint` 更新；视觉门 Go 后执行 | S8b 既有门绿；重锚清单/读数落盘；不静默改判据 |
| **合计** | **5–7.5 开发日**（探针 0.5d 已完成；**剩余 4.5–7d**） | 不含审阅等待 | 每步独立验收；任一步红即停 |

### 8.2 重验证墙钟（4 核，2 路并行）

| 阶段 | 估计 | 依据/备注 |
|---|---:|---|
| release 构建 | 10–20 min | 工程估计 |
| 0.027 主跑（29 seed） | 5–10 min | 由 rate 跑 1281s/200 seed ≈6.4s/seed 外推（`notes/s5b-a-stream-digests.md` §2，日志本仓内不可自证）；tackle 规划可能 2–3× |
| A 五窗（记录 + 重 pin + 复跑绿） | 2.5–4 h wall | 单窗 1512–1514s；3 窗并行 1776s；5 窗并行 2723s（note §2，外部日志） |
| tackle rate 401–600 | 25–40 min | 基线 1281.14s（note §2）；+交点/actual-heading 检查 |
| L1 F2 401–600 | 36–50 min | 基线 2163.97s（note §2）；report-only |
| S3C record + guard | 3–5 min | 70.71s + 76.05s（note §2） |
| viewer 测试 | 1–3 min | `node --test` 三个文件 |
| 默认 lib | 80–110 min | 基线 4852.76s（note §7，外部日志） |
| integration（7 target） | 65–90 min | 基线 wall ≈3877s（note §7，外部日志） |
| p53/p31/l2/定向复跑 | 5–20 min | 工程估计 |
| **重验证合计（2 路并行）** | **6–8 h wall** | 两条 lane，每 lane `--test-threads=2`；不含审阅等待 |
| 串行最坏 | 12–14 h | 含一次 A 窗/全量复跑；工程估计 |

> 墙钟基线来自 `notes/s5b-a-stream-digests.md` §2/§7 记录的 `/tmp` 日志，
> **日志本仓内不可自证**；其余为工程估计，不是承诺。4 核上不要同时跑
> `--test-threads=5` 的窗口跑与 lib 全量（a2 曾并行，时间读数受争用影响）。

---

## 9. 待裁决点（0 个，v3 冻结）

v3 已把协调者裁决全部落定：B 准入、`T' 0.5–1.2`、scheme 0R/0/1/2/3、固定 `d` 阶梯、
`duration` 字段、P1≥95%/P2≤5%、覆盖下限、0.027 恢复、A 五窗/digest、L1 F2 基线、
实施顺序与冻结日期。**无剩余待裁决点。**

唯一需要在实现时按文字口径固定的记号：P2 的 `F` 按「fallback attempts 已含
Infeasible、`rejects⊂attempts` 不双计」实现为 `F = attempts`，审计恒等式用
`F = E + M + R`、`E = 0`；协调者口径中的 `F=attempts+Infeasible` 不按算术相加解释。
若实现审阅发现该解释与协调者原意不同，只改分母符号说明，不改变 5% 门与分子集合。

---

## 附录 A：数字出处（仓内可核 / 外部标注）

| 数字/事实 | 出处 | 状态 |
|---|---|---|
| HEAD `a8670c5`、分支 `p1-c1a/2026-12-05` | `git rev-parse` / `git branch` | 仓内可核 |
| `TACKLE_SETTLE_GAP_NORM = 0.03`、硬门 `0.9× = 0.027` | `/root/code/pitchcraft/engine/src/lib.rs:408`；测试 `:15918`；`notes/s5b-a-probe.md` §2.1 | 仓内可核 |
| seed1 端点间距 `0.0194m < 0.027m`；base S4 同红 | `notes/s4.1-predictive-separation-prereg.md` §7.9/§7.10.1；`tasks.md` 6.25 | 仓内 note 记录 |
| 0.5s 净位移 `0.8804m`、0.6s `1.2069m`、1.0s `2.9127m`、1.1s `3.4265m`、1.2s `3.9707m` | 同 `notes/s5b-a-probe.md` §2.2 复算脚本（`A0=6.4`、`S0=9.8`、`SIM_DT=0.1`、cap=6.8）；1.0/1.1/1.2 与 note 表一致 | 仓内可复算 |
| 探针 A/A′/B 表、1–80 / 401–600 读数、scheme/d/no-solution | `/tmp/s5b2_probe_ext_1_80.log`、`/tmp/s5b2_probe_ext_401_600.log`；§1.6 | **外部，本仓内不可自证**；实现树重测为准 |
| `2×0.8804 ≈1.761m`；`0.027×105=2.835m`；`0.027×68=1.836m` | 同上算式 + `PITCH_LENGTH_M=105`/`PITCH_WIDTH_M=68`（`engine/src/lib.rs:345–346`） | 仓内可复算 |
| V5 `99.8%`、`5.55%` | `tasks.md` 6.27（明确标注本仓内不可自证） | **外部，本仓内不可自证** |
| V5 `8029/8048`、`19/8048 (0.24%)`、旧实现四问题 | V5 审阅记录/会话读数 | **外部，本仓内不可自证** |
| B2/B3/B4 审阅结论 | 外部审阅记录 | **外部，本仓内不可自证**；仓内锚点见 design D5.4、tasks 6.27、note §5/§8 |
| `DECISION_DT = 0.5` | `/root/code/pitchcraft/engine/src/motion.rs:25`；`design.md` D6.1 | 仓内可核 |
| `HIGHLIGHT_T_MAX_S = 1.2` | `engine/src/motion.rs:65`；`notes/s5b-a-probe.md` §2.2 | 仓内可核 |
| `TACKLE_SETTLE_REPAIR_OFFSET_M = 3.4` | `engine/src/motion.rs:72`；`notes/s5b-a-probe.md` §2.1 | 仓内可核 |
| `REACH_TOL_M=0.25`、`REACH_SPEED_TOL=0.5`、`PRECISION_ARRIVE_RADIUS_M=0.25` | `engine/src/motion.rs:49–53` | 仓内可核 |
| `PITCH_LENGTH_M=105`、`PITCH_WIDTH_M=68` | `engine/src/lib.rs:345–346`；`notes/s5b-a-probe.md` §2.1 | 仓内可核 |
| `A_MAX=8.0`、`SIM_DT=0.1`、`SAME_TEAM_MIN_DIST_M=2.2` | `engine/src/motion.rs:21/45`；`engine/src/lib.rs:993` | 仓内可核 |
| 0.029 门、95%/5% 骨架、0.027 恢复 | `tasks.md` 6.27 | 仓内可核 |
| A 五窗读数/min margin/accepted 现状 | `notes/s5b-a-stream-digests.md` §1 | 仓内 note 记录 |
| pass a2 `1.32% / 0.66%`、最差 seed `2.25% / 1.37%` | `notes/s5b-a-stream-digests.md` §4 | 仓内 note 记录；日志本仓内不可自证 |
| L1 F2 a2 `34.13`、S4 `33.67`、V5 `31.45` | `notes/s5b-a-stream-digests.md` §6；`tasks.md` 6.28 | 仓内 note 记录；日志本仓内不可自证 |
| 测试墙钟 1512/1514/1776/2723/1281/2164/4853/3877s | `notes/s5b-a-stream-digests.md` §2/§7 | 仓内 note 记录；`/tmp` 日志本仓内不可自证 |
| `tackle_stream_participants_not_overlapping` seeds 1–29 | `engine/src/lib.rs:15918–15922` | 仓内可核 |
| rate 测试默认 401–600 | `engine/src/lib.rs:16000–16008` | 仓内可核 |
| viewer `tickSeconds`/`highlightEndTime`/`interpretTackle`/`buildTimeline` | `/root/code/pitchcraft/viewer/config.js`、`viewer/interpretation.js:157/349/426` | 仓内可核 |

## 附录 B：建议命令（实现后执行；本草案不执行）

```bash
# 0.027 端点门（去 ignore 后）
cd /root/code/pitchcraft/engine
cargo test --release --lib tackle_stream_participants_not_overlapping -- --nocapture

# tackle + pass-only rate（401–600）
S5B_SEED_START=401 S5B_SEED_END=600 \
  cargo test --release --lib repair_rate_and_reject_rate_within_budget \
  -- --nocapture --test-threads=1

# A 五窗（逐窗记录；digest 红后重 pin 再复跑）
cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_401_600 -- --nocapture
cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_601_800 -- --nocapture
cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_801_1000 -- --nocapture
cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_1001_1200 -- --nocapture
cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_1601_1800 -- --nocapture

# S3C 8-seed 重录 + guard
cargo test --release --lib s5a_stream_fingerprint_recorded -- --nocapture
cargo test --release --lib s3c_stream_fingerprint_guard -- --nocapture

# L1 F2（report-only，后续标定基线；[16,30] 不 waiver）
cargo test --release --test realism -- --ignored l1_fouls_and_cards \
  --nocapture --test-threads=1

# p53 / l2 / stage2 定向
cargo test --release --lib p53_same_team_spacing_ge_2m -- --nocapture
cargo test --release --lib p53_same_team_spacing_holds_between_anchors -- --nocapture
cargo test --release --test realism l2_cross_event_invariants -- --nocapture
cargo test --release --lib s4_1r_stage2_base_red_holdout_2001_2600 -- --nocapture

# viewer duration 协议/演绎
cd /root/code/pitchcraft
node --test viewer/interpretation.test.js viewer/protocol.test.js viewer/game.test.js
```

## 附录 C：回滚点与不予宣称

- 回滚点：a2 HEAD `a8670c5`（本地 checkpoint，不 push、不最终验收）。
- S5b.2 未完成前，不得宣称：tackle 可达性修复完成、0.027 门已恢复、接触点已是交点、
  99.8% 已被解释为 fallback 率、L1 F2 已绿、viewer duration 已上线。
- 若 S5b.2 停止，保留本预注册与读数，不删除 0.027 测试、不放宽判据、不改分母。
