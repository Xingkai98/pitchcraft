# 预注册指标与验收协议（P1 Phase 0 / 2.4 + 2.9）

日期：2026-12-05
分支：`p1-c1a/2026-12-05`，HEAD `8dc5057`
状态：**冻结口径**（在 C1a 候选调参之前；旧红非恶化边界见 §11.3，已数值化冻结）。
权威设计：`design.md` D7.1/D7.2/D9.1/D9.2/D9.3；本文件只做可执行化，不改阈值语义。

> 数字纪律：本文件的每个读数都注出处。v11 读数引 `notes/motion-census-v11.md` §3 与
> `notes/l1-baseline-main.json`；真实锚若来自 Change 0（分支
> `p155-measurement-instrument/2026-11-19`），标「本仓不可自证」。未落盘量写「未测/待补」。

## 0. 工具与窗口

- 指标工具：`tools/visual-review/motion-census.mjs`（Phase 0 / 2.11 已移植；引擎侧显式过滤
  `action:"highlight"`，真实 tracking 无 action 不受影响）。
- 引擎锚点：`notes/frozen-24-anchors.json`，**12 seed（1201–1237）× 2 anchor = 24 窗**；
  每窗 **24s @5Hz = 121 帧**。frozen 24 窗是**公开回归集**（已看过，不算留出）。
- 条件口径：只计相邻两步**双方步速都 ≥ 门限**的步对；主门限 `g=0.5 m/s`。
- 真实侧：Metrica 2 场（1 标定 + 1 留出）；SkillCorner 20 场（14 标定 + 6 留出，按整场分组）。
  Metrica 2 场当前**可**同口径复算；SkillCorner 20 场因 tracking 实体未落盘
  （见 `notes/baseline-data.md`），**暂不可复算**。

v11 参照读数（`notes/motion-census-v11.md` §3，24 窗等权）：

| 指标 | v11 读数 |
|---|---:|
| 旧 turn120（每球员/窗） | 5.8854 |
| 条件 `turn120` @0.5（`turnsPerPlayer`） | **0.82917** |
| `staticFrac[0.5]` | **0.23924** |
| `ballStaticFrac[0.5]` | **0.21597** |
| `turnsPerEffectivePair` @0.5 | **0.010014** |
| 有效步对 @0.5 | 1698.3 / 窗 |
| 速度 p50 / p90 / p99 | 3.660 / 5.879 / 7.309 m/s |
| 加速度 p95 / p99（该工具的 5Hz 帧口径） | 21.676 / 29.982 m/s² |
| 条件 `turn120` @0.3 / @1.0 | 0.9083 / 0.6917 |

## 1. 条件 `turn120`（主指标，硬门）

**定义（严格按 D9.1，不再除窗长）**

- 取 `conditional['0.5'].turnsPerPlayer`。
- 窗：**24s、5Hz、121 帧**。
- `turns` = 每球员相邻步转角 >120° 的次数之和（只计双方步速都 ≥0.5 m/s 的相邻步）。
- `nPlayers` = 窗内至少有一个连续步的球员数（`motion-census` 的 `perPlayer.length`）。
- **逐窗求 `turns / nPlayers` 再聚合**；**不除窗长、不改 12s 窗、不再除以秒数**。
- 0.829（v11）/ 0.0104（真实）可直接比较。

**真实锚**：`turnsPerPlayer = 0.0104`（Change 0 记录；本仓不可自证，引 `design.md` D9.1 与
`notes/grill-G3.md` 的同一读数）。

**判据**

- 通过门槛（G3-Q2 拍板）：`turnsPerPlayer` **≤ 10 × 真实 ≈ 0.104**。
- 目标：≤3× 真实（≈0.0312）；不达目标不自动失败，但必须在 PR 记录缺口与后续票。
- 同时要求：与 v11 的**配对差 95% CI 下界 > 0**（改善方向）。
- 留出 > 0.104 → **不验收**；只在训练 seed 改善 → **判失败**。
- 区间：按 seed / 源比赛聚类的 bootstrap（10k 次，95% 百分位）；配对差同法。

## 2. `turnsPerEffectivePair`（报告项，不作门）

- 定义：`turns / effectivePairs`，同一 24s/121 帧窗；`effectivePairs` = 相邻两步都 ≥ 门限的
  **步对**数（`motion-census` 的 `effectivePairs[g]`）。
- v11 @0.5 = **0.010014**（`notes/motion-census-v11.md` §3）。
- 真实锚：**0.0000934**（Change 0 的 `turnsPerEffectivePair` 口径；本仓不可自证，引 D9.1）。
- **独立报告，不与 0.0104 混用**：0.0104 是 `turnsPerPlayer` 的次数锚；0.010014 是引擎的
  `turnsPerEffectivePair`。两者量纲不同，不得互换或拿占比改善冒充主指标改善。
- 若以后要每秒率或 12s 窗，必须单列新指标并**同窗重算 base 与 real**，不得沿用 0.0104。

## 3. `staticFrac`（硬门）

- 定义：步速 <0.5 m/s 的球员步占比（frozen 口径；逐帧算再聚合）。
- v11 = **0.23924**；真实读数 = **0.0369**（Change 0 记录；本仓不可自证，引
  `notes/motion-census-v11.md` §4）。
- 判据（G3-Q2）：**≤ 3 × 真实 ≈ 0.12**（D9.1 的取整门；用 0.0369 精算为 0.1107，
  见 §11 已冻结口径）；目标 ≤2×；留出 >0.12 → 不验收。
- 防作弊审计：若 `staticFrac` 靠 0.5–1 m/s 漂移降低，由 §7 的 `jitterRatio` + D9.2 审计否决
  （不允许 0–1 m/s 漂移）。

## 4. 速度谱（不退化硬门）

- p50 / p90 / p99（m/s），**逐场算再平均**（不跨场拼接球员步）。
- v11：3.660 / 5.879 / 7.309 m/s（`notes/motion-census-v11.md` §3）。
- 判据：各分位 **≤ v11 + 10% 或落在真实带内**；否则回退。
- 真实带：Change 0 有同口径读数，但**未在本仓 notes 落盘**；C1a 前须用同一工具、同窗口
  重算真实侧，不得把 v11+10% 当唯一判据。

## 5. 加速度尾部（报告 + 软目标；双口径）

- **主口径（D9.1）**：从**已发射 beat 端点**算——`(to − from)/dt` 的段速度差 + 相邻段速度差；
  排除合法速度重置（kickoff / 死球重开 / save-caught / 进球回中圈 / `boundary_reset`）。
- **对照口径**：内部子步 p99，仅作构造不变量（恒受 `A_MAX` 约束，会空转），**不冒充现实指标**。
- 软目标（beat 口径）：≤ `A_MAX + 10%` = **8.8 m/s²**；超软目标只报告并定位，不直接判失败。
- 硬物理门是**每子步** `|Δv_total| ≤ A_MAX·SIM_DT`（A_MAX=8.0、SIM_DT=0.1 ⇒ 0.8 m/s），
  与这个经验软目标分开（D4.4/6.13）。
- 现有 v11 读数 21.676 / 29.982 m/s² 是 `motion-census` 的 5Hz 帧口径（§0），**不是** D9.1 的
  beat-endpoint 主口径。因此：
  - 在 C1a 前必须用同一 beat-endpoint 实现重算 v11 分母；
  - 不得把 21.676/29.982 直接当 C1 主口径的 v11 对照值（口径不同，见 §11）。

## 6. 路径效率 / 回环（不退化硬门）

- 5s 窗内：`效率 = 净位移 / 路径长度`；`回环率 = 效率 < 0.5 的窗占比`。
- 判据：效率 **不低于 v11 − 5%**；回环率 **不高于 v11 + 5pp**；恶化 → 失败（防大回环）。
- v11 读数：**未测/待补**（当前 `motion-census`/`motion-metrics` 未实现这两个量；Phase 0
  没有落盘分母）。C1a 前须先落盘 v11 分母。

## 7. 低速转向 / `jitterRatio`（不退化硬门）

- 低速转向：同一 `turnsPerPlayer` 口径（24s/121 帧、**不除窗长**），只计步速 ∈[0.5,1.5] m/s 的步；
  判据 **不高于 v11**。
- `jitterRatio`：速度 ∈[0.5,1.0] m/s **且** 1s 净位移 <0.5m 的占比；判据 **≤ 真实 + 5pp**。
- v11 的这两项：**未测/待补**（工具未实现；Phase 0 无分母）。真实侧 `jitterRatio` 也须同窗
  重算，不能拿其他窗口的转述。

## 8. 残余漂移（硬门）

- 定义：到达目标 1m 内后 1s 的净位移；`RESIDUAL_SPEED_MAX = 0.2 m/s`。
- 判据：到达目标 1m 内后净位移 **≤0.2 m/s**；超界 → 失败（防 0–1 m/s 微抖）。
- v11 读数：**未测/待补**（Phase 0 无落盘分母）；C1a 前补。

## 9. `ballStatic`（只报告，不作门）

- viewer 链读数；口径 caveat：不是引擎事件流的直接量，受 viewer 帧/插值链影响。
- v11 `ballStaticFrac[0.5] = 0.21597`；真实 = **0.0215**（Change 0 记录；本仓不可自证）。
- **只作报告项，不作成功/失败判据**（D9.1）。

## 10. 存储合同（R5-M2，硬约束）

- JSON 存 **0–1 比例**，粒度 **0.001**；展示层 `×100` 转 **0.1pp**。
- 比较/阈值全部在 **0–1 存储单位**里做；**不得**把 0.001 当 pp、也不得把 pp 当比例直接相加
  （那会差 100 倍）。
- 恶化侧边界按 **ceiling 到 0.001 网格**（保守、更宽的非恶化门），不做四舍五入到 1。
  例（D9.3）：`base=0.85`、`boundary=0.001`（=0.1pp）；指标上升为恶化 ⇒ 阈值 `0.851`；
  下降为恶化 ⇒ 阈值 `0.849`。
- 计数类：存**每场次数**，ceiling 到 **0.1/场**。
- 展示层只做 `×100`，不改变存储值。

## 11. 旧红非恶化边界（来源规则 + 已冻结边界）

**来源规则（先冻结，D9.3 / R4-M3）**：在候选运动调参**之前**，对每个既有红逐指标定义边界；
**不得用未来候选配对差**。边界取以下三者之一/其组合：

1. **① base 逐 seed 分布的采样不确定度**：200 场 seed 级 bootstrap 95% CI 半宽；
2. **② 独立预注册扰动/重复块**（如 seed 重排 / 窗口重切）测得的波动，用于验证 ① 不低估；
3. **③ 领域容忍幅度**（预先声明的业务可接受恶化）。

默认 `boundary = max(①, ③)`；② 用于验证 ①。候选侧只做**单向非恶化**检验
（上升为恶化的指标：候选 ≤ `base + boundary`；下降为恶化的指标：候选 ≥ `base − boundary`）。

**已有红的清单**（`notes/l1-baseline-main.json`，`source_commit=8653455`，**重锚前基线**；
另见 `notes/l1-bands.md` §7）：

- 门实际触达（重锚前）：S3、T9、H2、L3-2；T9 已在 2.1 重锚后转绿。
- 2.1 后测试函数级 3 红：`l1_shot_result_distributions`（S3）、`l1_home_away_goal_asymmetry`（H2）、
  `l3_shot_ratios`（L3-2）。
- 同源 dump 红（**重锚前**并集）：S3、S4、S5、S6、S7、S10、S12、T9、T10、H2、L3-2、L3-3；
  其中 dump-only 8 条：S4、S5、S6、S7、S10、S12、T10、L3-3。T9/T10 已在 2.1 重锚后转绿。
- 真实拟合带（不得用「旧红」解释）：S3、S6、S9、S12、S14、T2、F2、F3、L3-2、L3-3、L3-4；
  真实锚定（工程宽度）：T9；护栏 30 条；过时 H2/P2（`notes/l1-bands.md` §7）。

**已解决（2026-12-05）**：`notes/l1-baseline-main.json` 只存**聚合读数**（`bands` /
`raw_dump`），**没有逐 seed 向量**，因此 ① 无法从现有产物计算；② 也没有预注册扰动块。
owner 授权**仅改测试输出**后，逐 seed 数据与边界已落盘（§11.3），**10 条既有红数值
边界已冻结**；C1a 调参前须使用该表，不得再用「未测/待补」状态。

### 11.1 逐 seed 可恢复性核查（2026-12-05）

- `notes/l1-baseline-main.json` 的 `raw_dump` 键为 `seeds_l1`（字符串 `"401-600"`）、
  `seeds_ha`（`"401-1000"`），以及 `shot` / `tackle` / `pass` / `home_away` / `foul` / `l3`
  六组**聚合计数/比率**；`bands` 每条只有单个 `reading`。**没有逐 seed 数组**，无法反推
  per-seed 分布，① 无法计算。
- `engine/tests/realism.rs` 的 `run_many(n)` 返回 `Vec<MatchStats>`（每 seed 一项），但 L1
  测试只对它做 `sum()`/比率并 `println!` **聚合行**（如 `[corners]`、`[home-adv]`、`[fouls]`、
  `[l3]`），**不逐 seed 输出**。
- 2026-12-05 按指示补跑：
  `cargo test --release --test realism -- --ignored l1_ --nocapture --test-threads=1`
  （结果见 §11.2）。该命令本身只打印聚合行。
- **2026-12-05 owner 授权“仅改测试输出”**：已在 `engine/tests/realism.rs` 增加
  `L1_SEED_METRIC seed=<u64> metric=<name> value=<f64 9dp>` 的逐 seed `println!`；
  **未改任何断言、RNG、模拟参数、事件流**。补跑日志见 §11.3。
- 该打印改动只影响 `realism.rs` 文本；`engine/tests` 的产物门源指纹不包含
  `realism.rs`（P16/P17A/P17B/P18/P124 的 `*_SOURCES` 均无 `include_str!("realism.rs")`），
  本次**未重生成任何产物**。若未来把 `realism.rs` 纳入指纹，需单独记录。

### 11.2 2026-12-05 release L1 补跑结果（授权前，无逐 seed 输出）

`cargo test --release --test realism -- --ignored l1_ --nocapture --test-threads=1`
→ **exit 101**；`test result: FAILED. 3 passed; 2 failed; 0 ignored; 0 measured;
12 filtered out; finished in 837.82s`（墙钟 844.17 s）。日志 `/tmp/p1-l1-release.log`。

| test | 结果 | 聚合读数（仅此，无逐 seed） |
|---|---|---|
| `l1_fouls_and_cards` | ok | `[fouls] foul=23.18 yellow=2.98 red=0.09 free_kick=23.18` |
| `l1_pass_completion_rate` | ok | 无打印 |
| `l1_tackle_dilution_and_slot_mix` | ok | `[corners] max=18（护栏 26）均值=8.29/场` ⇒ **T9/T10 绿** |
| `l1_shot_result_distributions` | **FAILED** | `禁区内 goal 比例 0.062 ∉ [0.10,0.20]`（S3） |
| `l1_home_away_goal_asymmetry` | **FAILED** | `主队进球/场 0.808 ∉ [0.85,1.60]`（H2） |

`l3_shot_ratios`（L3-2）不在本 `l1_` filter 内，本次未跑。输出**没有逐 seed 行**；
`run_many` 返回的 `Vec<MatchStats>` 未被打印。

### 11.3 2026-12-05 授权后逐 seed 运行与边界

**授权范围**：owner 授权仅改 `engine/tests/realism.rs` 的**输出打印**；已新增
`L1_SEED_METRIC seed=<u64> metric=<name> value=<f64 9dp>`，**未改断言/RNG/模拟参数**。
**逐 seed 数据**：`notes/l1-seed-metrics-2026-12-05.json`（由日志解析）；
日志 `/tmp/p1-l1-seed.log`（L1）、`/tmp/p1-l3-seed.log`（L3）。
**边界算法（D9.3）**：逐个既有红，取逐场值（每 seed 一个）；① = seed 级 bootstrap
（10k 次、`mulberry32(20261205)`、95% percentile type-7）的半宽 `(p97.5−p2.5)/2`；
③ = 比例 0.001（0.1pp）/ 计数 0.1 每场（存储/报告最细粒度）；`boundary =
ceil(max(①,③), grid)`（恶化侧 ceiling）；阈值 = `base ± boundary`（↑恶化加、↓恶化减）。
base 取 `l1-baseline-main.json` 的权威聚合读数。① 用逐场比率等权 bootstrap，与门的
ratio-of-sums 口径略有差异，取该半宽作为保守不确定度。机器可读结果：
`notes/l1-non-degradation-boundaries.json`。

**运行树说明**：HEAD `8dc5057` + 并发 C1a S0 的 `mod motion`（未接线，不改变
`simulate` 行为）+ `realism.rs` 的 `TICK_SECONDS→DECISION_DT` 重命名（行为等价）+
本任务 `realism.rs` 的**输出打印**。新 run 的 S3/H2 红、T9/T10 绿与权威基线一致，
说明这些改动未改变 L1 行为。

**运行结果（2026-12-05）**：
- L1：`exit 101`，`3 passed / 2 failed / 1320.32 s`（墙钟 1324.02 s）；红 S3（禁区内 goal
  0.062）、H2（主队进球 0.808）；T9/T10 绿（`[corners] max=18 ≤26，均值 8.29/场`）；
  2987 条逐 seed 行（`/tmp/p1-l1-seed.log`）。
- L3：`exit 101`，`0 passed / 1 failed / 318.16 s`（墙钟 343.93 s）；`[L3] sot=0.4938
  conv=0.0597`，L3-2 射正率 0.494 ∉ [0.28,0.39]；L3-3 由同一聚合/逐 seed 读数为 0.0597
  （门在 L3-2 先红，未执行到 L3-3 断言）；400 条逐 seed 行（`/tmp/p1-l3-seed.log`）。

**边界表**（base 为权威基线聚合读数；① 为 seed 级 bootstrap 95% CI 半宽；
n = 非零分母/有效 seed 数；③ 比例 0.001 / 计数 0.1；boundary = ceiling(max(①,③))）：

| ID | 指标 | base | n | ① | ③ | boundary | 恶化方向/阈值 | 类别 |
|---|---|---:|---:|---:|---:|---:|---|---|
| S3 | `box_goal_r` | 0.061931 | 200 | 0.007609 | 0.001 | **0.008** | ↓ 0.054 | 真实拟合 |
| S4 | `box_saved_r` | 0.504250 | 200 | 0.018671 | 0.001 | **0.019** | ↑ 0.523 | 护栏/实现契约 |
| S5 | `box_off_r` | 0.433819 | 200 | 0.018182 | 0.001 | **0.019** | ↓ 0.415 | 护栏/实现契约 |
| S6 | `arc_goal_r` | 0.023873 | 199 | 0.008896 | 0.001 | **0.009** | ↓ 0.015 | 真实拟合（弱） |
| S7 | `arc_saved_r` | 0.319187 | 199 | 0.030466 | 0.001 | **0.031** | ↑ 0.350 | 护栏/实现契约 |
| S10 | `far_saved_r` | 0.205000 | 130 | 0.067308 | 0.001 | **0.068** | ↑ 0.273 | 护栏/实现契约 |
| S12 | `box_shot_share` | 0.712216 | 200 | 0.013295 | 0.001 | **0.014** | ↑ 0.726 | 真实拟合 |
| H2 | `home_goals_per_match` | 0.806667 | 600 | 0.072500 | 0.1 | **0.100** | ↓ 0.700 | 过时（重标前基线） |
| L3-2 | `shots_on_target_ratio` | 0.493815 | 200 | 0.014878 | 0.001 | **0.015** | ↑ 0.509 | 真实拟合 |
| L3-3 | `conversion_ratio` | 0.059690 | 200 | 0.006377 | 0.001 | **0.007** | ↓ 0.053 | 真实拟合 |

- n<200 的原因：S6/S7 有 1 个 seed 无禁区弧射门；S10 有 70 个 seed 无远射（分母 0，
  不打印）；这些 seed 的 0 分母比率不可定义，bootstrap 只用有效 seed。S10 的 n=130
  使 ① 偏宽（保守）。
- **既有红核对**：门触达红 = S3、H2、L3-2；同源 dump 红 = S4、S5、S6、S7、S10、S12、L3-3；
  **T9/T10 已绿**。与 `notes/l1-bands.md` 的重锚前红清单一致（L3-3 由 L3 聚合/逐 seed
  读数确认；门在 L3-2 先红未执行到它）。
- 阈值在 0–1 存储单位；比例 3 位小数（0.001），H2 1 位小数（0.1/场）。机器可读：
  `notes/l1-non-degradation-boundaries.json`；逐 seed：`notes/l1-seed-metrics-2026-12-05.json`。

**存储/门槛口径（2026-12-05 冻结）**：

- `staticFrac`：门取 D9.1/G3-Q2 的 **0.12**（≤3×真实 ≈0.12）；Change 0 真实读数
  0.0369×3 = **0.1107** 仅作对照，不替换门槛。JSON 按 **0.001** 粒度存 0–1 比例，
  展示 **0.1pp**；恶化侧 ceiling 到 0.001。
- `turnsPerEffectivePair`：**报告项，不作门**。JSON 存**原始 double/科学计数**，
  展示 **6 位**；§10 的 0.001 存储合同**只适用于作为门的 0–1 比例**，不适用于该
  报告项（0.0000934 不会被量化成 0.000/0.001）。

## 12. 样本划分与盲测预注册（R2-H6 / R3-M3 / G3-Q3）

**样本划分**

- 引擎调参 seed：**1–160**；引擎留出 seed：**321–440**。
- L1（2026-12-05 owner 修订）：**门 = seeds 401–600**（权威实测基线）；**L1 留出 =
  201–320**（不参与调参）；**321–440 保留给盲测 engine seed**（D9.3）。
- frozen 24 窗（1201–1237 × 2 anchor）：**公开回归集**，已看过，不算留出。
- 真实侧具体分配（2026-12-05 冻结）：
  - **Metrica**：`real-game-1.json`（Sample_Game_1）= **标定**；
    `real-game-2.json`（Sample_Game_2）= **留出**。
  - **SkillCorner**：按 match id 升序，前 14 场标定、后 6 场留出（整场分组；同一场的
    所有窗口只能整体落在一侧）：
    - 标定（14）：`1874553, 1886347, 1899585, 1925299, 1927964, 1953632, 1959846,
      1986691, 1996435, 1996436, 2006229, 2006363, 2007448, 2007721`
    - 留出（6）：`2010085, 2011166, 2013725, 2015213, 2016236, 2017461`
- 盲测 engine seed **仅 321–440**；调参 seed 1–160 不得进盲测。
- **重叠不构成泄漏（2026-12-05 明确）**：L1 门 seed **401–600 不是调参 seed**；盲测只用
  未参与调参的留出 seed。401–440 同时落在 L1 门与盲测 engine seed 池，但两者都是
  **未调参评估 seed**，不是训练/调参数据；调参 seed 1–160 不参与任何 L1 门或盲测。
  因此 401–440 的重叠不构成泄漏，不缩盲测池。

**配对/重复**

- 配对矩阵：`source match × engine seed/window`；每个 clip 是一个 **12s 窗**；同一窗不得在
  同一 clip 内重复使用；同一 source match 的所有 clip 聚为一簇。
- 裁判：**≥5 名零上下文裁判**；每名对每个 clip 评一次；顺序平衡；同一裁判不得重复评同一 clip；
  裁判评分按 clip 聚类，不把「clip × 裁判」当独立样本。

**统计**

- **多向聚类 bootstrap**（source match × engine seed/window），**10k 次**，95% 百分位。
- 报告独立真实簇数（**7** = Metrica 1 + SkillCorner 6 留出）、engine seed 数、有效样本、证据等级。
- 有效样本 = 独立真实源簇数 × engine seed/window 结构，不是 clip 数，也不是 clip × 裁判数。

**等价性判据**

- 预注册等价边 **δ = 0.15**；通过 = 准确率 95% CI **完全落入** `[0.5−δ, 0.5+δ] = [0.35, 0.65]`。
- CI 完全落在 0.5 任一侧且超出 `[0.35,0.65]`（**含完全低于 0.5 的反向可识别**）= **失败**。
- 其他（CI 跨 0.5 但太宽，或 clip <72）= **无结论**；按预注册上限扩到 **140 clip**。
- **无结论 = 不验收**，不能用指标过门替代；到 140 上限仍无结论 → 不验收。
- 不以「点估计接近 0.5」或「未拒绝差异」当通过。
- 负控：real-vs-real、engine-vs-engine；固定裁判媒介（同一 vision agent / 同一批次 /
  同一提示 / 随机顺序）；换媒介须重跑全部 clip，不得混批。
- 不承诺 72 个独立真实源：72 clip 是同一批源 × engine seed/window 的重复取样。

**证据等级**

- A = 7 簇、≥140 clip（每簇 ≥20）、CI 半宽 ≤0.15；
- B = 7 簇、70–139 clip、CI 半宽 ≤0.20；
- C = <70 clip 或 CI 半宽 >0.20 → **无结论**。
- 7 真实簇是**下限**：若 Phase 0 发现更多独立留出比赛，只能新增簇，不得把同一场切成多个「独立源」。

## 13. L1 与条件指标的联合验收（引用，不重抄）

- L1 带分类与门语义以 `notes/l1-bands.md` §0/§9 为准：真实拟合带破带=失败；护栏带按方向判
  （向真实锚移动=通过、远离=失败）；过时带 H2/P2 不在本 change 重标/退役；不得删除塌缩/爆炸守卫。
- L1 权威基线 = `notes/l1-baseline-main.json`（本机 2026-11-23 实测；L1 seeds **401–600** 共 200 场；
  主客 seeds 401–1000 共 600 场；release；90min/场）。
- **seed 口径已由 owner 于 2026-12-05 修订（不再是待决项）**：原 D9.1 L1 行写
  「1–200 为门；321–440 为留出」，与权威基线实际使用的 seeds **401–600** 冲突。现定：
  **401–600 为 L1 门**；**201–320 为 L1 留出**（不参与调参）；**321–440 保留给盲测
  engine seed**。design D9.1 已同步修订并记录日期/理由。
- 条件指标与 L1 一起看；只看 `turn120`/`staticFrac` 会被低速漂移/回环刷指标，必须同时过
  §6/§7/§8 的审计。

## 14. 冻结声明

本文件在 C1a 候选调参之前冻结：§1–§10 的口径、§11 的边界来源规则与 §11.3 的 **10 条
既有红数值边界**、§11 的 `staticFrac` 门/存储口径、`turnsPerEffectivePair` 报告存储口径、
§12 的盲测协议与具体 match/seed 划分。C1a 实现/调参不得在看到候选结果后改口径、
换锚、换窗口或降低等价边。仍未决：§4 的真实速度带、§5 的 v11 beat-endpoint 分母、
§6/§7/§8 的 v11 分母。
