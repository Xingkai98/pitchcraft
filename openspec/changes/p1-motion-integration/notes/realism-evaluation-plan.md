# “像真实足球”评价计划（2026-12-14）

> 用户长期指令：持续思考迭代“怎么样算像真实足球”的 evaluation，不要只盯数字/门。
> 本计划综合三份独立零上下文提案（结构指标 / 人眼盲测 / 流程门）：
> `/tmp/realism-eval-metrics.md` sha256 `871a45c7…`、
> `/tmp/realism-eval-visual.md` sha256 `1fad5aad…`、
> `/tmp/realism-eval-process.md` sha256 `599153b7…`（均为外部文件，本仓内不可自证 [P2]）。
> 状态：**accepted plan（docs）**；具体实现/门在 S8a/S8b/S9a/S9b 落地时另行预注册。

## 0. 原则

1. **不用单一标量**。评价 = versioned metric vector + hard invariants + blind human
   acceptance + real-match comparison。`like-football` 距离保持 report-only，永不作为优化目标。
2. **报告 / ratchet / 门三态登记**。每个指标显式标注状态与阈值出处；report 指标升门必须先刻画
   零分布/功效并走 prereg/changelog；加一条守卫测试：report 指标被当门、或阈值改动无出处 ⇒ 红。
3. **缺少产物 = 不可验证，不等于通过**。baseline/corpus/panel 缺失时只能报 unverifiable。
4. **图用于发现与验收，数值用于守护**。能被算出的结构量仍写成数值断言；图/视频负责
   “数字绿但画面没变”的盲区。

## 1. 结构指标（metric vector）

优先向量（首版）：
- **球**：ball travel / static fraction、球路曲率、传球/带球比例、球速谱。
- **球员运动纹理**：turn120/m、加速度尾部（p95/p99）、逐球员横向位移 sd、低速转向、
  残余漂移、路径效率/回环。
- **队形/空间**：q10–q90 纵深、宽度、compactness、centroid、line-breaking、压迫距离。
- **事件混合**：pass/shot/tackle/foul/restart/dead time/transition 频率与结果分布。

双锚政策：
- Metrica 用于 formation/spacing（fully observed）；SkillCorner allPoints 用于 replication/motion；
  SC-primary 只作 sensitivity check；**不混 primary/allPoints**；锚冲突时该指标不得当门。
- 逐场球场尺寸、0.2s 采样、控球代理等口径继续按 `viewer/match-metrics.js` 头部注释。

升门前的 admission study：
- 22 场真实 vs ≥30 个 held-out engine seeds；match-level AUC、permutation、LOO、
  zero-distribution、anti-gaming probes；跨数据集（Metrica / SC allPoints / SC-primary）。
- 任何新指标先 report；通过 admission 后才可能进入 ratchet/门。

硬不变量（每 slice 都测）：
- no teleport/NaN、continuity（from/to、beat/dt）、no open-play freeze/overlap、
  anti-stack/anti-collapse、坐标/事件 schema、viewer 采样/choppiness 保真。
- 这些是 veto，不参与标量平均。

## 2. 盲测/人眼

- **动作用 60fps CFR**；静态结构可用 5fps；motion slice 用 Metrica 原始 25fps，避免重采样泄漏。
- **S9b 预注册 48 clips 作为 screen**；任何“不可区分” claim 用 120 clips；报告 exact power/CI。
  （外部提案 [P2]：24 clips 在 true accuracy 0.65 时仅约 36% power，不能支撑 claim。）
- **3 个零上下文裁判**；中性命名、顺序/来源统计独立；same renderer both sides。
- **known-bad positive control** + **paired before/after A/B**：同时抓“assay 不敏感”和
  “数字绿画面没变”。
- rubric 行：整体像不像足球 + twitch/jitter、choppiness、bunching、rail/straight-line、
  ball teleport/pass arc、spacing、dead time、pressing shape、transitions。
- 每个用户 complaint → 命名 clip + rubric 行 + regression hash；飞书一次一个 claim、
  三个 clip、一个 decision question。

## 3. 流程/门

- **行为身份用 streamSha256**，不用 wasm build hash；8-seed sentinel
  `[42,1,7,99,123,2,20,23]`（外部审计称 seeds 2/20/23 曾出现行为差异 [P2]，需仓内复现后再当门）。
- **baseline provenance**：`generatedAt`、`sourceCommit`、`dataAsOf`、per-game hashes、
  calibration/holdout split tags；corpus 按 model version 冻结。
- **阶段预算**：exploration = 1 seed，report-only；slice acceptance = ratchet + “no new visible
  defect”；S9a = 1 seed × 5min 用户 Go/No-Go，block S8b；S8b = 200-seed L1 + full corpus
  rebaseline；S9b = 最终用户 Go/No-Go。
- **报告→门**：只有 admission study 通过且零分布/功效已知的指标才可 gate；like-football
  距离永远 report-only；硬不变量永远 veto。

## 4. 当前 gap（仓内/外部）

- P38 ratchet 7/7 绿，但 panel P1/P3a/P5 红（仓内 panel 记录）——标量/门与画面不一致的实例。
- `like-football` 8 行距离 0.153，但 ball travel 约 0.65–0.72× real（外部提案 [P2]，需仓内复现）。
- `hd 24.79` 对 Metrica/SC-allPoints 绿，但对 SC-primary +35% 红（外部 [P2]）。
- panel 校准停留在 `50b2c8a`（engine gap 19.2；当前 6.62），任何当前读数必须重建 wasm/re-run
  （外部 [P2]）。
- `viewer/data/benchmark-baseline.json` 缺 `generatedAt/sourceCommit/dataAsOf/per-game hashes`。
- 仓内没有视频盲测工具；24-clip 设计 power 不足。

## 5. 路线图

1. **立即**：baseline provenance 字段；metric registry + 守卫测试；视频盲测工具；重建 panel 校准。
2. **S8a**：viewer 采样/choppiness 不变量；48-clip screen；单帧/轨迹回归。
3. **S8b**：metric vector admission study；200-seed L1 + full corpus；ratchet/benchmark 重基线。
4. **S9a**：1 seed × 5min 用户 Go/No-Go；48 clips；known-bad control；飞书 1 claim/3 clips/1 question。
5. **S9b**：120-clip indistinguishability packet；metric vector + blind panel + hard invariants；
   最终 Go/No-Go。
6. **持续**：每个用户 complaint 转 clip/rubric/regression hash；每次 slice 后复核本计划；
   月度 real-data/corpus audit；新 failure mode 出现时迭代向量与 rubric。

## 6. 待决定

- 首版 metric vector 的最小集（提案优先级：ball travel/static、turn120/m、accel tails、
  event mix、formation）。
- 48 vs 120 clips 的预算/裁判数；S9a 是否也要 paired A/B。
- twitch 的 0.1s substep max vs 0.5s emitted-beat max 口径。
- admission study 的样本/功效（≥30 held-out seeds 是否足够）。
