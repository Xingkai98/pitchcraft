# Phase 0 收尾（P1 / 任务 2.8、2.10、2.13、1.10）

日期：2026-12-05
分支：`p1-c1a/2026-12-05`，HEAD `8dc5057`（`8dc50572f13fa65cac84ef47010338f9502d1af1`）
性质：**本机实测与现状盘点**。本文只记录已跑过的命令/读数；没跑的一律写「未测/待补」，
不把 C1a/C1b 的读数提前写成 Phase 0 的结论。

## 0. 本次收尾的机器证据

### 0.1 环境与构建

| 项 | 值 |
|---|---|
| CPU / RAM | 4 vCPU（Intel Xeon Platinum，本机虚拟化）/ 7.4 GiB |
| OS / kernel | Linux 6.8.0-147-generic |
| Rust | 1.100.1（`20ddd0171 2026-11-25`） |
| Node | v22.23.5 |
| wasm 构建 | `cargo build --release --target wasm32-unknown-unknown`，9.31 s |
| `viewer/engine.wasm` sha256 | `caf97f03bdf23e14a6ffd22f54d13554a458a36a7238ad3d7f006a7f1c795795` |
| `engine/src/lib.rs` sha256 | `cde28b684da0986fffb1d899ddf1eb73aac8baea342ac5549aa82f7ab856771c` |

**与 2026-11-23 基线的同一性**：`engine/src/lib.rs` 与 `de239d1`（v11 基线树）的差异全部在
`#[cfg(test)] mod tests` 内（Phase 0-B 的夹具/角球测试改动；`git diff de239d1 -- engine/src/lib.rs`
的生产段为空）。工具链从 1.97.1 换到 1.100.1 后 wasm **构建哈希**变为 `caf97f03…`（不等于
基线记录的 `f6a9f9ec…`），但行为同一性有两条独立证据：

- `tools/visual-review/motion-census.mjs` 用现 wasm 重跑 frozen 24 窗：12/12 seed 的
  `eventShaBySeed` 与 `notes/motion-census-v11-frozen24.json` **逐位相同**，`summary` 完全相同，
  `highlightFramesRemoved=0`（`/tmp/p1-motion-census-current.json`，2026-12-05，154.29 s）。
  重复一次（`/tmp/p1-motion-census-current-2.json`，113.95 s，与 cargo test 并行）仍 summary/
  事件哈希相同；耗时差来自并行负载，不是数据差。
- `viewer/e2e-v2.mjs` exit 0（2026-12-05 复跑墙钟 153.37 s）：`11737 事件 |
  {beat:10743, main:7180, movers:10743, loose:640, pass:913, shot:24, tackle:28, goal:1} |
  无顶层 dribble | config 生效 | 无 snap(4 seed: 球 0.0161, 球员 0.0301)`。

⇒ 本次 ratchet/p18/e2e 读数可视为 v11 行为；**wasm 构建哈希随工具链变化，不得当行为身份**
（与 CLAUDE.md 的「读流哈希/基线 fingerprint」规则一致）。

### 0.2 P18 canary（2.5 前置产物）

命令（tracked 树干净时）：

```bash
cd engine && P18_SOURCE_COMMIT=$(git rev-parse HEAD) \
  cargo test --release --test p18_behavior_gates -- --ignored --nocapture p18_canary
```

结果：**exit 0**；`1 passed; 0 failed; 7 filtered out`；测试执行 8.44 s，墙钟 22.22 s。
产物 `engine/target/p18-gates/canary.json`（15,744 B，
sha256 `d2ea90859e00fb17405f7a160d0ca0e4b37b6d3656049d7a97c8c7f6d2196568`），provenance：
`source_commit=8dc50572f13fa65cac84ef47010338f9502d1af1`（== HEAD）、`model_version=11`、
`engine_source_fingerprint=fnv1a64:91dd5a509e4aa463`、`caliber_version=p18-engine-v1`、
seeds 1..=30、5400 s/场。

### 0.3 改动前 ratchet（2.5）

```bash
node tools/ratchet.mjs save openspec/changes/p1-motion-integration/notes/ratchet-before.json
```

**exit 0**，墙钟 77.66 s。产物 `notes/ratchet-before.json`
（**1,698 B，sha256 `dfced1ad8b7c4c8661a082bd39bf32d78f6f4904eea624b96b47e6f42f937832`**）。
provenance 行：`commit=8dc5057 wasm=caf97f03 lib=cde28b68 realGames=2 node=v22.23.5`。
全部指标（`value` / `real`）：

| id | 方向 | value | real | 口径 |
|---|---|---:|---:|---|
| `lf.disp` | band | 16.360 | 13.46 | like-football · 5 seed · Metrica |
| `lf.lat` | band | 0.430 | 0.43 | like-football · 5 seed · Metrica |
| `lf.mix` | band | 0.800 | 0.80 | like-football · 5 seed · Metrica |
| `lf.hd` | band | 24.790 | 18.31 | like-football · 5 seed · SkillCorner **primary**（band 锚用 allPoints 25.82，见下注） |
| `lf.ad` | band | 24.350 | 18.45 | 同上（band 锚 25.63） |
| `lf.spread` | band | 15.500 | 12.76 | 同上（band 锚 14.78） |
| `lf.gap` | band | 6.620 | 5.24 | 同上（band 锚 6.88） |
| `lf.ballDist` | band | 15.190 | 14.97 | 同上（结构锚 ~15m） |
| `lf.distance` | report | 0.153 | — | 报告项 |
| `p38.hd` | band | 24.726 | 23.385 | check-criteria · 10 seed · Metrica |
| `p38.spread` | band | 15.444 | 13.41 | 同上 |
| `p38.gap` | band | 6.628 | 6.54 | 同上 |
| `p38.latSd` | band | 7.877 | 7.015 | 同上（噪声容差 0.8） |
| `p38.swarm` | band | 0.610 | 0.451 | 同上 |
| `p38.fault` | band | 3.880 | 2.45 | 同上 |
| `p38.balance` | band | 1.104 | 0.84 | 同上 |
| `p38.shotsReg` | higher | 25.100 | — | 单边下界（真实参照 16.51，噪声容差 1.8） |
| `p18.a1` | lower | 26.9994 | 10.1814 | p18 canary 30 seed · 真实 A-League |
| `p18.a2` | lower | 5.5955 | 3.201 | 同上 |
| `p18.b4` | lower | 0.9272 | 0.5609 | 同上 |
| `p18.a3` | report | 4.956 | 3.1081 | 护栏（工具恒判过），仅对照 |
| `p18.c1` | report | 0.1397 | 0.0749 | 护栏（分母不可比），仅对照 |

**M2 口径澄清（2026-12-05 审阅）**：`lf.hd/ad/spread/gap` 的 `real` 列
18.31/18.45/12.76/5.24 是 like-football 输出的 SkillCorner **primary（跳过外推点）**
均值；`tools/ratchet.mjs` 的 band 锚用的是 **allPoints** 25.82/25.63/14.78/6.88
（`viewer/data/benchmark-baseline.json` `datasets.skillcorner.perMetricAllPoints`；
±25% 即 band `[19.4,32.3]/[19.2,32.0]/[11.1,18.5]/[5.2,8.6]`）。**两列不可混用**；
本次不改工具。

### 0.4 测试基线

| 套件 | 命令 | 结果 | 耗时 |
|---|---|---|---|
| 引擎默认（debug） | `cd engine && cargo test` | **exit 0；362 passed / 0 failed / 21 ignored**（全套完成） | 墙钟 **3751.64 s（62 m 31.64 s）**；编译 1 m 46 s（见 §1.2） |
| viewer 单测 | `cd viewer && node --test *.test.js` | **401 pass / 0 fail / 0 skipped**，exit 0 | 52.97 s |
| tools 单测 | `node --test tools/*.test.mjs` | **537 pass / 0 fail / 0 skipped**，exit 0 | 318.99 s |

⚠ viewer/tools 单测与默认 `cargo test` **并行**跑（4 vCPU 机器，load ~8），这两行的耗时是
并行下的上界，不是隔离基准；e2e 复跑的 153.37 s 同样受并行影响。viewer 套件复跑一次为
**19.88 s、仍 401 pass**，印证 52.97 s 是并行上界而非稳定耗时。

## 1. 任务 2.8：测试成本实测（v11 现状）

### 1.1 已有实测（2026-11-23，`notes/phase0-perf-smoke.md`）

| 项 | v11 实测 | 备注 |
|---|---:|---|
| `cargo test --release --test realism` | 259.26 s 执行 / 4 m 19.72 s 墙钟 | 8 passed / 0 failed / 9 ignored |
| `cargo test --release`（全 target） | 9 m 23.33 s | 全绿；修复后 `cargo test --release --tests` 8 m 11.35 s |
| L1 200 场 + 主客 600 场（release，`--ignored l1_`） | 667.67 s 执行 / 11 m 10.93 s 墙钟 | 本机；C1 的 ≤2× 门据此换算 |
| wasm `simulate` 90 min（seed 42） | 909.1 ms | 硬门 ≤10 s 的 v11 分母 |
| wasm `simulate` 5 min（seed 42） | 72.4 ms | — |
| 事件流 JSON 90 min / 5 min | 16,473,143 B / 904,162 B | 3×/5× 体积门的分母 |
| `createGame` 90 min / 5 min | 848.9 ms / 71.6 ms | — |
| viewer 加载合计 90 min / 5 min | 2,028.0 ms / 154.3 ms | simulate+parse+createGame |
| seek+读帧 p95 90 min / 5 min | 0.0886 ms / 0.1474 ms | 门 ≤50 ms |
| Node RSS 90 min 档后 / 峰值 VmHWM | 354.0 MiB / 363.5 MiB | 内存门 ≤2× 的分母 |

⚠ 上表是 **2026-11-23 另一台低功耗机器**的实测（Celeron N5105 @2.0 GHz、kernel 6.18.15、
Node 22.22.2、Rust 1.97.1；`phase0-perf-smoke.md` §0），本次收尾机是 Xeon 虚拟化 4 vCPU /
kernel 6.8。**C1a 的 2× L1 / 10 s simulate 门必须在同一台机器上与对应分母成对测**；
跨机型直接套 2× 会混入硬件差。本次 debug 默认套件与 §1.1 的 release 读数不可直接做倍数比较。

### 1.2 本次新增（debug 默认套件）

2026-12-05 本机（与 viewer/tools 单测并行）：**`cargo test`（debug）exit 0，
362 passed / 0 failed / 21 ignored，墙钟 3751.64 s（62 m 31.64 s）**；编译 1 m 46 s。
超过 30 min 后继续跑完（任务书允许记录进度、不杀进程；实际未杀，最终完成）。
逐 test binary：

| test binary | 结果 | 耗时 |
|---|---|---:|
| lib unittests | 209 passed / 0 failed / 1 ignored | 1319.22 s |
| p124_intent_observations | 35 passed / 0 failed / 2 ignored | 568.16 s |
| p15_behavior_observation | 11 passed / 0 failed / 1 ignored | 162.08 s |
| p16_spatial_features | 36 passed / 0 failed / 2 ignored | 200.16 s |
| p17a_behavior_chain_baseline | 24 passed / 0 failed / 2 ignored | 52.40 s |
| p17b_diagnosis_report | 33 passed / 0 failed / 2 ignored | 259.10 s |
| p18_behavior_gates | 6 passed / 0 failed / 2 ignored | 4.09 s |
| realism | 8 passed / 0 failed / 9 ignored | 1078.90 s |
| doc-tests | 0 | 0.00 s |

这是 D7.5 表中「`cargo test` 默认（debug）」列的第一份本机实测，仍**不是** CI 机型数据。
注意：这里的 p124 是默认（非 `--ignored`）套件；2.8 要的 **p124 debug 30 seed × 5400 s
（`--ignored p124_canary`）仍是另一条未测命令**。

### 1.3 仍缺测（不勾 2.8 的原因）

- **p124 debug 30 seed × 5400 s（`--ignored p124_canary`）**：未测；默认套件的 p124
  非 ignored 部分已测（35 pass / 568.16 s），**不能代替** 30-seed 产物门。
- **spacing-sweep**：未测（#170 旧值 10m49s 是 1Hz/v9，不可比）。
- **C1 的「活体 5× + 规划」**：v11 没有运动子步/前视规划，**必须等 C1a**；Phase 0 不提前判。
- **Canvas 光栅帧耗时**：未测；现有 seek 读数只是 viewer 读状态，不含 `renderFrame(t)` 光栅。
- 单次测量有约 5–10% 波动（`phase0-perf-smoke.md` §1.4 的本会话观察，未落独立产物）。

⇒ 2.8 完成 **v11 release/wasm/viewer 分母 + 本次 debug 默认套件（362 pass / 0 fail）**，
缺 p124 30-seed 产物门、spacing-sweep、C1 活体读数、Canvas 光栅。`tasks.md` 2.8 **保持未勾**。
（Phase 0 只允许改 notes/tasks，故未直接编辑 `design.md` 的 D7.5 表；实测值以本 note 为准，
C1a 前由设计/实现 PR 回填，避免在 Phase 0 改设计正文。）

### 1.4 补跑 release L1（2026-12-05，为 2.9 逐 seed 边界取证）

命令：`cargo test --release --test realism -- --ignored l1_ --nocapture --test-threads=1`
（日志 `/tmp/p1-l1-release.log`）。目的：检查能否取得逐 seed 读数。运行进程的 exe inode
时间 **10:49:26**，早于并发 C1a S0 的 `engine/src` 改动（10:54:18），故仍是 v11 行为。

**结果：exit 101；`FAILED. 3 passed; 2 failed; 0 ignored; 12 filtered out; 837.82 s`
（墙钟 844.17 s）。**
- 通过：`l1_fouls_and_cards`（`[fouls] 23.18/2.98/0.09`）、`l1_pass_completion_rate`、
  `l1_tackle_dilution_and_slot_mix`（`[corners] max=18 ≤26，均值 8.29/场` ⇒ T9/T10 绿）。
- 失败：`l1_shot_result_distributions`（禁区内 goal 0.062 ∉ [0.10,0.20] = S3）、
  `l1_home_away_goal_asymmetry`（主队进球 0.808 ∉ [0.85,1.60] = H2）。
- **没有逐 seed 输出**（只有聚合行）；`run_many` 的 `Vec<MatchStats>` 未打印。
- 2026-12-05 owner 授权“仅改测试输出”后，已在 `engine/tests/realism.rs` 增加逐 seed
  `println!`（未改断言/RNG/参数），并补跑带逐 seed 的 L1：
  **exit 101，3 passed / 2 failed / 1320.32 s（墙钟 1324.02 s）**；红清单与上表一致
  （S3/H2；T9/T10 绿），共 2987 条 `L1_SEED_METRIC` 行。日志 `/tmp/p1-l1-seed.log`；
  逐 seed 数据 `notes/l1-seed-metrics-2026-12-05.json`；边界/算法见
  `notes/preregistered-metrics.md` §11.3 与 `notes/l1-non-degradation-boundaries.json`。
  L3 逐 seed 另跑：**exit 101，0 passed / 1 failed / 318.16 s**；`sot=0.4938`（L3-2 红）、
  `conv=0.0597`（L3-3 红），400 条逐 seed 行（`/tmp/p1-l3-seed.log`）。旧的无打印运行
  只作历史证据。

## 2. 任务 2.10：前视规划 smoke（不做，转 C1b 前置）

**为什么现在不做**：2.10 的对象是 `CommittedPlan` 的 22 人前视规划、候选拒绝/重试、计划缓存、
执行复用率。按 D1.3/G3-Q5，**C1a 不建全状态 `CommittedPlan` 缓存**；这些量在 C1a 里不存在，
Phase 0 没有可测对象。把 C1a 的 live 前视端点冒充「规划 smoke」会违反同一性。

**预注册预算（D7.5 表，C1b 首个 smoke 必须逐项实测）**：

| 规划量 | 预算/门 | 超限处置 |
|---|---|---|
| 规划次数/场 | 每个高亮候选 1 次；follow-on 链 ≤3 | 减少候选/合并，不得回退「先写锚点再推」 |
| 平均视野 | ≤1.0 s（典型 pass/shot） | 优化缓存/提前终止不必要候选 |
| 最大视野 | ≤ `PLAN_HORIZON`（约 12.5 s） | 拒绝该候选或调整落点/时间 |
| 候选拒绝率 / 重试 | ≤5% / 每候选 ≤2 次 | 停止设计并定位，不得静默放宽 |
| 计划缓存内存 | ≤64 MB | 分块/只缓存必要字段 |
| 计划执行复用率 | ≥95% | 过低说明规划浪费，需修正候选策略 |
| 计划相关测试时长 | 默认套件 ≤45 min / nightly ≤90 min | 分片到 nightly，但 smoke 必须保留 |

**状态**：未测。作为 **C1b 的前置门**记录；C1a 不判。`tasks.md` 2.10 保持未勾。

## 3. 任务 2.13：性能门（不做，待 C1a）

**为什么现在不做**：D13 #12 的硬门是「Phase 0 用 **1 seed release + wasm** 实测『活体 5× +
规划』」；规划属 C1b，且 C1a 尚未实现。Phase 0 只有 v11 分母，**不提前判 C1 是否达标**。

**已预注册的硬门与 v11 分母**：

| 门 | 阈值 | v11 分母/依据 | 状态 |
|---|---|---|---|
| L1（release，200+600 场） | **≤2× v11** | 墙钟 670.93 s ⇒ **≤1341.9 s（22 m 22 s）**（`phase0-perf-smoke.md` §1.3） | 待 C1a |
| wasm 90 min `simulate` | **≤10 s** | 909.1 ms（11.0× 余量） | 待 C1a |
| JSON 体积（90 min） | 正常 ≤3× / 密集 ≤5× v11 | 16,473,143 B ⇒ ≤49.4 MB / ≤82.4 MB | 待 C1a |
| viewer 90 min 峰值内存 | ≤2× v11 | 363.5 MiB ⇒ ≤727.0 MiB | 待 C1a |
| viewer 5 min / 90 min 加载 | 目标 ≤1 s / ≤10 s | 154.3 ms / 2,028.0 ms | 待 C1a |
| seek | ≤50 ms | p95 0.0886 ms（90 min） | 待 C1a |
| 帧耗时 | ≤16 ms（60fps） | seek+读状态 p95 0.0886 ms（不含 Canvas 光栅） | 待 C1a |

超预算只允许**保真度不变**的优化（目标缓存/邻居表/预分配/只对可能冲突的 pair 做预测）；
不得「少算 22 人」「先写锚点再让分离推位置」「把全部验证移 nightly 掩盖」；不达标停在 Phase 0。
`tasks.md` 2.13 保持未勾。

### 3.1 design 时序修订（**2026-12-05 owner 已批准**）

审阅 M1：design D7.5 / D13 #12 原写「Phase 0 SHALL 实测『活体 5×+规划』」，但 D1.3/G3-Q5
规定 C1a 不建全状态 `CommittedPlan`；`tasks.md` 2.13 也写「待 C1a」。二者冲突。
**owner 已于 2026-12-05 批准修订**，design D7.5/D12/D13 已同步：

1. **2.13 性能硬门移到 C1a（实施计划 S8b）执行**：C1a 实测「运动子步 5× + live 前视端点」
   的 release+wasm 成本；L1 ≤2× v11、wasm 90min simulate ≤10 s 的阈值不变。
2. **2.10 前视规划 smoke 归 C1b 前置**：规划次数/视野/拒绝重试/缓存内存/执行复用率
   只在 C1b 的 `CommittedPlan` 存在后测；C1a 不测、也不拿 live 端点冒充。
3. Phase 0 **不判**这两项；不得写成「Phase 0 已完成 2.13/2.10」，也不得把硬门提前判绿。
4. **状态：已批准、待 C1a/C1b 执行；不再是 Phase 0 阻塞。**

## 4. 任务 1.10：非阻塞残余的处置建议

Phase 0 的行为零变化约束（只写 notes 与 tasks）下**不做**这些收尾；它们需要 engine 测试 /
spec / viewer 测试改动，转 C1a/C1b 实现时按序收紧。逐条：

| ID | 残余 | 为什么现在不做 | 建议落地 |
|---|---|---|---|
| R6-M1 | D2.2 的 1.7 接续对账表把非 decision 点写成 decision/snapshot | 属设计文本与调度器接线；Phase 0 不改实现 | C1a 实现调度器时同步修 D2.2 表/伪代码并加接线守卫 |
| R6-M2 | 重试成功场景缺少「能改变可行性的确定性 attempt 序列」夹具 | 属 `CommittedPlan` 重试；C1a 不建 plan | C1b 首个 plan 测试补 attempt=0 拒绝 → attempt=1 修复档成功 → attempt=2 拒绝 |
| R6-M3 | RNG 三路守卫未区分 live 冻结对象与影子游标 | 属 C1b 的 RNG checkpoint 接线 | C1b 加对象级断言：覆盖内正式 RNG 不消耗、live 保持 `cp_commit`/`cp_end` 可区分 |
| R6-L1 | D5.4/tasks 摘要仍用 `P_end` 描述有效覆盖/交还 | 纯文档；但需与 C1a 代码同一批改 | 统一改为 `P_eff = min(P_end,dur)`，避免实现期歧义 |
| R9-M1 | `save_t=1.43 → P_save=1.5` 同刻 decision 场景未测 | C1a 才实现 save 调度/状态提交 | C1a 加 1.43 扑救锚点、1.5 同刻 decision 的边界测试（与 6.20 同批） |
| R9-L1 | viewer 段内采样断言缺 | Phase 0 不改 viewer | C1a 视觉门前补「段内采样」断言（D6.1 时间线） |

## 5. 未决风险与阻断项（必须带到 C1a 决策）

1. **SkillCorner tracking 实体（D7.4；owner 已授权下载，2026-12-05 进行中）**：
   20 场合计 1,823,448,331 B；截至 2026-12-05 11:04 仅 ~106 MB、0 场完成（6 个 `.part`
   并发写 `/dev/shm/pitch-skillcorner/tracking`）。完成前
   `node tools/fetch-tracking-data.mjs --check` 仍报「tracking 实体 0/0 场完整」。因此
   `benchmark-baseline.json` 的 SkillCorner 侧**不能离线重生成**；且 SkillCorner 在
   `tools/benchmark-baseline.mjs` 中是 `primary: true`，缺 `skillcorner-*.json` 时
   `generateBaseline` 会**直接抛 `MISSING_REAL_HINT`**（硬阻断）。2026-12-05 实测
   `node tools/benchmark-baseline.mjs --out /tmp/p1-benchmark-baseline.json` → **exit 1**，
   报「数据集 skillcorner 没有任何帧序列文件」，未生成输出。D7.4 要求数据不可用则停在
   Phase 0；**在实体落盘前，不进入需要重生成该基线的实现步骤**。
2. **2.9 逐指标非恶化边界（2026-12-05 已完成，不再是阻塞）**：
   `notes/l1-baseline-main.json` 只有聚合读数/raw_dump；owner 授权**仅改测试输出**后，
   在 `engine/tests/realism.rs` 增加逐 seed `println!`（未改断言/RNG/模拟参数），补跑
   L1/L3 并落盘 10 条既有红的边界（算法/表见 `notes/preregistered-metrics.md` §11.3；
   机器可读 `notes/l1-non-degradation-boundaries.json`；逐 seed
   `notes/l1-seed-metrics-2026-12-05.json`）。2.9 已勾。
3. **L1 seed 口径（2026-12-05 owner 已裁决，不再是阻塞）**：401–600 为 L1 门；
   201–320 为 L1 留出（不参与调参）；321–440 保留给盲测 engine seed。design D9.1 已同步修订。
4. **v11 分母缺项**：路径效率/回环、低速转向、`jitterRatio`、残余漂移、beat-endpoint 加速度
   的 v11 分母均未落盘（现有 motion-census 无这些量或口径不同）。C1a 前补测，否则「不退化」
   无法判定。
5. **p124 30-seed ignored / spacing-sweep 未测**：2.8 的余项（默认 debug 套件的 p124
   非 ignored 部分已测：35 pass / 568.16 s；不是 30 seed × 5400 s 的产物门）；
   C1a 的测试成本门不能拿 v11 的 release 读数代替。
6. **wasm 构建哈希随工具链变化**：本次 `caf97f03…` ≠ 基线 `f6a9f9ec…`；行为同一性已用
   12/12 事件流哈希 + summary 证明。记录/比较请用流哈希或 `engineFingerprint`，不要用构建哈希。
7. **采样波动**：性能读数是单次本机测量（5–10% 波动），低功耗/虚拟化机型比 CI 更保守；
   跨机型比较需同时看机型代理。
8. **既有 L1 红（重锚前基线，不是本次引入）**：`notes/l1-baseline-main.json`
   （`source_commit=8653455`，2026-11-23）的测试函数级红 S3 / H2 / L3-2；同源 dump 红
   S4/S5/S6/S7/S10/S12/T10/L3-3。其中 **T9/T10 已在 2.1 角球带重锚后转绿**（T10 是
   `≤26` 的护栏；旧值 `≤15` 属重锚前基线）。C1 对照时按 `notes/l1-bands.md` 的预注册
   非恶化门处理。本次补跑 release L1（§1.4）复现 **S3/H2 两红**；T9/T10 绿；
   L3-2/L3-3 在单独的 L3 run 中确认（L3-2 0.494 红；L3-3 0.0597 红）。

## 6. 是否可交棒 C1a（Phase 0 关闭判定）

**结论：Phase 0 的文档/机器证据已落盘，但尚不具备「无保留交棒 C1a 实现」的条件。**
按严重度排序的关闭前置：

1. **SkillCorner tracking 实体**（D7.4 硬阻断）：落盘 20 场 1.82 GB，或由用户/设计显式豁免
   `benchmark-baseline.json` 的重生成；否则 C1 行为变更后无法完成 D7.3 的基线重生成。
2. **v11 分母缺项**：路径效率/回环、低速转向、`jitterRatio`、残余漂移、beat-endpoint 加速度；
   否则「不退化」门无对照。
3. **2.8 余项**：p124 30-seed ignored 产物门、spacing-sweep、Canvas 光栅帧耗时
   （默认 debug 套件已完成；可与 C1a 早期并行补余项）。

已可交棒的部分：v11 行为身份（12/12 事件流 + e2e + p18）、改动前 ratchet、viewer/tools
单测基线、**2.4 指标口径 + 2.9 数值边界**、Metrica 离线复算、1.10 残余的逐条处置建议。
**已批准、待 C1a/C1b 执行**：2.13 性能门（C1a S8b）、2.10 规划 smoke（C1b 前置）；
**已裁决**：L1 seed 口径（401–600 门 / 201–320 留出 / 321–440 盲测）；viewer 最小兼容
为 C1a 已定前置。
**C1a 前置已定**：viewer 最小兼容（S8a）是 C1a 的必需前置，不再是待定项
（见 `notes/c1a-implementation-plan.md` §S8a）。

## 7. 改动文件

### 7.1 本任务改动

- `openspec/changes/p1-motion-integration/design.md`：D5.4 finalize 网格允许项、
  D7.5/D8/D9.1/D12/D13 修订与 owner 批准记录。
- `openspec/changes/p1-motion-integration/specs/match-engine/spec.md`、
  `specs/event-stream-protocol/spec.md`、`specs/pitch-viewer/spec.md`：finalize 对账容差
  与场景同步。
- `openspec/changes/p1-motion-integration/tasks.md`：2.4/2.5/2.7/2.9 勾选与备注、
  2.8/2.10/2.13/1.10 说明、3.11/3.18 验收措辞。
- `notes/baseline-data.md`、`notes/preregistered-metrics.md`、`notes/phase0-closeout.md`。
- `notes/ratchet-before.json`（2.5，生成）、`notes/l1-seed-metrics-2026-12-05.json`、
  `notes/l1-non-degradation-boundaries.json`（2.9，生成）。
- `engine/tests/realism.rs`：**仅新增逐 seed `println!`**（`print_l1_seed_metric` + 3 个
  测试函数内的输出循环；未改断言/RNG/模拟参数）。该文件另有并发 C1a 的
  `TICK_SECONDS→DECISION_DT` 重命名（见 §7.2），不是本任务。

### 7.2 并发 C1a S0/S1 改动（非本任务）

- `engine/src/lib.rs`（`mod motion;`）、`engine/src/motion.rs`（新）。
- `engine/tests/realism.rs`（`TICK_SECONDS→DECISION_DT` 重命名）；`engine/tests/p124/report.rs`、
  `p124_intent_observations.rs`、`p16/report.rs`、`p16_spatial_features.rs`、
  `p17a/report.rs`、`p17b/evidence.rs`、`p17b/report.rs`、`p17b_diagnosis_report.rs`、
  `p18_behavior_gates.rs`（`ENGINE_SOURCES` 加 `motion.rs` 等）。
- `tools/visual-review/motion-census.mjs`、`tools/visual-review/render-ablation.mjs`、
  `viewer/interpretation.test.js`。
- `notes/c1a-implementation-plan.md`、`notes/c1a-slice-streams.json`（非本任务创建；仅登记，
  未修改）。

本任务未 commit、未 push、未删数据、未下载 SkillCorner 实体（下载为 coordinator 执行）。
本次 Phase 0 证据均在上述并发改动前生成（P18 canary 01:45、ratchet 01:47、默认 debug
套件 01:47–02:49、L1 release 二进制 10:49:26）；L1 运行进程的 exe 显示 `(deleted)`，
未被后续重建替换，仍是 v11 行为。
