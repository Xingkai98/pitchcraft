# S5b.2b 预注册（冻结）：tackle Infeasible 重试循环 — 失败尝试按真实尝试计冷却

- 状态：**FROZEN（冻结日期 2026-12-11；冻结后不得改判据/字段清单/停止线）**
- 目标树：隔离 worktree `/root/code/pitchcraft-s5b2b`，detached at `76bad80`
  （S5b.2：tackle 计划时长/接触交点/端点方案 + 0.027 门恢复）。
- 父预注册：`notes/s5b2-tackle-prereg.md`（v3，冻结）。本片只改 S5b.2 §3.1 中
  「建议回滚，按 `cp_commit` 语义裁决」的冷却字段裁决；算法、概率/评分常量、物理门均不动。
- 本片**不 commit**；主树 `/root/code/pitchcraft`（HEAD `76bad80`，干净）不得改动。

## 1. 问题与证据链

### 1.1 现象（外部日志，本仓内不可自证）

F2 标定 `FOUL_PRESS_DIST_M=5.9` 时，401–600 的 S5b.2 rate 日志
`/tmp/f2cal_rate_401_600.log`（外部记录，**本仓内不可自证**）显示：

- `[S5b2 per-seed red] seed=439 result_idx=0 F/C=0.9638`（fail：`C=414 F=399 M=0 R=399`）；
- `[S5b2 per-seed red] seed=439 result_idx=1 F/C=0.9503`（success：`C=322 F=306 M=0 R=306`）；
- 合计 `C=736`、`F=705`；seed439 独占该窗 820 个拒绝中的 **705** 个；
- 剔除 seed439 后 5.9 的 `P1=98.59%`、`P2=1.41%`，全绿（外部读数，本仓内不可自证）。

日志中同一对 `def=4 / victim=12` 从 `t≈4391` 到终场（5400s）每 **2.0s** 被重复评估
（例：`t=5313.5, 5315.5, 5317.5, 5319.5, 5321.5 … 5399.5`）。入口几何固定：
`raw_def≈(0.0133, 0.6193)`、`raw_victim≈(0.0075, 0.6122)`（归一化；x≈0.7–1.4m、
y≈41.6–42.1m），双方 heading≈−2.5 rad，`inter_ts=8`，但
`gate[actual_s,actual_c,written,gap,cap]` 的 `written/gap/cap` 门拒绝全部组合。

### 1.2 根因（S5b.2 回滚字段过宽）

S5b.2 的 `Infeasible` 路径回滚 `possession/transition/tackle_cooldown/last_contact_pair/
contact_age_ticks`。回滚冷却使：

1. `tackle_cooldown[def_id]` 在 Infeasible 后归零 ⇒ 同一防守者下一 decision 立刻重新有资格；
2. `last_contact_pair/contact_age_ticks` 回滚 ⇒ `pair_cooldown_ratio` 不生效，同一对不承担冷却；
3. 门前贴死几何下 `score_tackle` 仍高于 `contain/jockey`（实测 `FOUL_PRESS_DIST_M=5.9`
   时 `~0.22 > 0.15`），于是同一对每 2s 重试、每 2s Infeasible，直到终场。

**这不是 S5b.2 规划算法错误**：交点/端点/准入门按预注册工作（`inter_ts=8`，被
`written/gap/cap` 拒绝）；错误只在「失败尝试没有留下任何冷却事实」。

### 1.3 主树（6.7）不复发

主树 `76bad80`（`FOUL_PRESS_DIST_M=6.7`）本片实测 seed439：`fail C=19 F=0`、
`success C=13 F=0`（日志 `/tmp/s5b2b_baseline_seed439.log`，本仓内不可自证）。
⇒ 循环是 **5.9 标定几何**触发；修复必须在 5.9 测量树做 seed439 定向验证，
主树 6.7 继续做全部标准门。5.9 只作**测量覆盖**，不改生产常量、不入 patch。

## 2. 决策（冻结）

### 2.1 回滚字段清单

`Infeasible` 时：

- **只回滚** `possession`、`transition`（不发射事件/高亮/movers）。
- **不回滚**、按失败尝试**提交**：
  - `tackle_cooldown[def_id] = TACKLE_COOLDOWN_TICKS`；
  - `last_contact_pair = Some((def_id, victim))`；
  - `contact_age_ticks = 0`。
- 不写 `st.highlight`、不写 `st.pos`、不发事件、不发 beat movers。
- 入口 success roll 仍只消费一次；规划仍零 RNG；不重抽/不补偿。

语义：**一次 Infeasible 是一次真实尝试，必须计冷却**。失败只否定「本次动作可发射」，
不否定「这次接触尝试发生过」。这与 S5b.2 的 `C`/`F` 计数口径一致（Infeasible 已计入
候选与 fallback attempts）。

### 2.2 备选（评估过，未采用）

| 备选 | 评估 | 裁决 |
|---|---|---|
| 只提交 `tackle_cooldown`，仍回滚 pair/age | pair 级冷却恰是「同一对不立即重复」的机制；只提交 defender 级会在 4s 后放行同一对，而 pair 级本可压到 6s；且语义上「接触对没变」比「没发生」更真实 | 不采用 |
| 全部回滚 + 连续失败计数/升级冷却 | 需要新状态与新行为分支，超出「失败按真实尝试计冷却」的最小修复；且会引入新的可调参数（违反本片不改常量的停止线） | 不采用；若主决策实测不达标，按停止线停止报告，不静默加机制 |

### 2.3 预期机制

在 seed439 的贴死几何（`score_tackle≈0.22`，`contain≈0.15`）：第一次 Infeasible 后
`tackle_cd_ratio`/`pair_cd_ratio` 使 `score_tackle` 下降到 `contain` 之下
（2s 后已衰减的惩罚 ≥ `0.5×0.60 + (2/3)×0.60 = 0.70` ⇒ 分数 ≈ −0.48），持球者侧改走
`contain/jockey` 并 `emit_beat_with_main_or_plan` 推进比赛 ⇒ 同对不再每 2s 重试。
**这是预期，不是断言**；最终以 §3 实测为准。

## 3. 验收（冻结）

### 3.1 seed439 定向（5.9 测量树，仅测量）

在 `/tmp` 内的 5.9 测量树（S5b.2b patch + 单行 `FOUL_PRESS_DIST_M=5.9`，不入 patch、
不入库）跑：

```
S5B_SEED_START=439 S5B_SEED_END=439 \
  cargo test --release --lib repair_rate_and_reject_rate_within_budget -- \
  --nocapture --test-threads=1
```

硬判据（全部满足）：

1. **有界**：合计 `C_439 ≤ 368`（≤ 基线 736 的 50%）且 `F_439 ≤ 352`（≤ 基线 705 的 50%）；
2. **不再每 2s 重试**：同一对 `(def=4, victim=12)` 连续 Infeasible 的最小间隔
   **≥ 6.0s**（`CONTACT_PAIR_COOLDOWN_TICKS × DECISION_DT = 12 × 0.5`），且
   「间隔 < 6.0s 的同对重试次数」= **0**；
3. 不出现新的同对循环（每 60s 窗口同对 Infeasible ≥ 10 次即视为循环，停止）；
4. 恒等式 `C=P+F`、`F=M+R`、`E=0` 逐 seed 仍成立；入口 success roll 仍只消费一次，
   规划零 RNG。

测量口径：`probe_run(439, 5400.0, false)` 的 `tackle_plan` 合计 + 新增的
report-only 同对 Infeasible 间隔读数（见 §4）。基线：`C=736 / F=705`
（`/tmp/f2cal_rate_401_600.log`，外部，本仓内不可自证）。

### 3.2 主树 6.7 标准门（全部在实现树重测）

| 门 | 判据 |
|---|---|
| build + 定向单测 | `cargo build --release`；`cargo test --release --lib` 的 tackle 单测（三态/回滚/交点/duration/零 RNG）全绿 |
| `repair_rate_and_reject_rate_within_budget` 401–600 | **P1≥95%、P2≤5%**（success/fail 各自 + all）；恒等式/覆盖下限不变；pass-only 仍逐 seed ≤5% |
| 0.027 端点门 | `tackle_stream_participants_not_overlapping` 绿；判据不变 |
| A 五窗 | 401–600 / 601–800 / 801–1000 / 1001–1200 / 1601–1800：0 投影、0 分离不可行、子步 `min_margin > -1e-9`；digest/accepted 按实现树重锚并登记（不静默升 cap） |
| S3C 8-seed | `s5a_stream_fingerprint_recorded` 重录 + `s3c_stream_fingerprint_guard` 绿；pin 后不得红流 |
| p53 / p31 / l2 | 全绿；2.2m、A_MAX、子步预算不放宽 |
| 样本重锚 | S4.1R/G/p15/p124/p16/p17a 等因流变化失效的样本按**换样本不换判据**重锚并登记 |
| 全量默认 lib + integration | 除既有预期红外全绿；`gm_canary_seeds` golden 漂移为 **S8b 预期红**（不 `ACCEPT_GOLDEN`） |
| 零 RNG / 常量 | 规划零 RNG；不改概率/评分常量；0.027/0.029/2.2m/0.25m/A_MAX/5% 全不放宽 |

## 4. 实现与测试清单（冻结）

1. `TackleEntrySnapshot` 缩减为 `possession/transition`；`Infeasible` 分支只恢复这两项；
   更新入口注释与 S5b.2 预注册 §3.1 的落地说明（note 层面记录，不改冻结父文档）。
2. `tackle_no_intersection_infeasible_rolls_back`：
   - possession/transition 逐项回滚；
   - `tackle_cooldown[def]==TACKLE_COOLDOWN_TICKS`、`last_contact_pair==Some((def,victim))`、
     `contact_age_ticks==0`（提交而非回滚，且证明不是「恰好相同」——入口预置不同值被覆盖）；
   - 无事件/高亮；RNG 只消费入口一次；三态计数不变。
3. `tackle_infeasible_success_rolls_back_possession_and_transition`：同上，覆盖
   `success=true` 通道；断言 possession/transition 回滚 + 冷却/接触对提交。
4. 新增 report-only 读数（不改行为）：`MotionProbe` 记录最近一次 Infeasible 的
   `(def_id, victim)` 与 `t`，以及同对连续 Infeasible 的最小间隔与
   「间隔 < `CONTACT_PAIR_COOLDOWN_TICKS × DECISION_DT` 的重试次数」。
5. 新增 `tackle_infeasible_retry_loop_seed439`（定向单测）：
   `probe_run(439, 5400.0, false)`，在 **6.7 主树**断言无同对 2s 循环基线
   （`F=0` 的既有事实）与读数自洽；5.9 测量树用同一读数与 §3.1 硬判据判 red/green。
   （同一测试在 5.9 测量树会直接覆盖 §3.1。）
6. 更新 rate 测试中「Infeasible 回滚 cooldown 使同一对重复评估」的旧注释为 S5b.2b 语义。

## 5. 预注册种子/窗口与污染

- seed439：定向复现/验证（5.9 测量树）；主树 6.7 只作对照。
- 401–600：**只测量**，不用于调参；本片不改任何概率/评分常量，不存在用该窗选参。
- 4001–4200 已被 S5b.2 扫描污染，继续不作为独立确认窗。
- 5.9 测量树是一次性覆盖，不改变 `FOUL_PRESS_DIST_M=6.7` 生产基线与 F2 标定结论。

## 6. 停止线（Stop-line）

出现任一情况，**停止报告**，不 waiver、不改常量/概率、不事后改分母：

1. seed439（5.9）合计 `C_439 > 368` 或 `F_439 > 352`；
2. 同一对连续 Infeasible 最小间隔 `< 6.0s`，或间隔 < 6.0s 的同对重试次数 > 0；
3. 出现新的同对循环（每 60s 窗口同对 Infeasible ≥ 10 次）；
4. 主树 6.7 的 P1/P2、0.027、A 五窗、pass-only、p53/p31/l2 任一红；
5. 需要放宽 0.027/0.029/2.2m/0.25m/A_MAX/5% 或修改概率/评分常量；
6. 规划阶段出现额外 RNG 消耗（入口 success roll 之外）；
7. S3C/A 窗 digest 未重锚、静默替换 pin，或 pin 后 guard 红流。

## 7. 数字出处

| 数字/事实 | 出处 | 状态 |
|---|---|---|
| seed439 `C=736 / F=705`、`F/C=0.9638/0.9503`、每 2s 重试、`def=4/victim=12` | `/tmp/f2cal_rate_401_600.log` | **外部，本仓内不可自证**；实现树 5.9 测量复测为准 |
| 剔除 seed439 后 5.9 `P1=98.59% / P2=1.41%` | 外部 F2 标定读数 | **外部，本仓内不可自证** |
| 6.7 主树 seed439 `fail C=19 F=0 / success C=13 F=0` | `/tmp/s5b2b_baseline_seed439.log`（本片实测，`76bad80`） | `/tmp` 日志，本仓内不可自证 |
| `TACKLE_COOLDOWN_TICKS=4×TPF`、`CONTACT_PAIR_COOLDOWN_TICKS=6×TPF`、`TPF=2`、`DECISION_DT=0.5` | `engine/src/lib.rs:487/491/727`；`engine/src/motion.rs` | 仓内可核 |
| `TACKLE_CD_PENALTY=0.60`、`TACKLE_PAIR_CD_PENALTY=0.60`、`BASE_DEF_TACKLE=−1.47`、`DEF_CONTACT_SCALE_M=2.5`、`DEF_APPROACH_SCALE_M=6.0` | `engine/src/lib.rs:496/501/577/587/589` | 仓内可核 |
| 0.027/0.029/2.2m/0.25m/A_MAX/5% 门 | `notes/s5b2-tackle-prereg.md` §2、`notes/s5b-a-stream-digests.md` | 仓内 note 记录 |

> 本预注册冻结后，实现/验证读数写入
> `notes/s5b2b-infeasible-retry-verification.md`；不改本文件的判据。

**Post-freeze citation fix（2026-12-11，不涉及判据）**：§7 常量行原写
`engine/src/lib.rs:501/577/580/587/589`；其中 `580` 是 `TACKLE_CLOSENESS_GAIN`，
`DEF_CONTACT_SCALE_M` 与 `DEF_APPROACH_SCALE_M` 的实际行号为 496/501。已更正为
`496/501/577/587/589`。判据、字段清单、停止线均未改动。

**Post-freeze evidence corrections（2026-12-11/12，不涉及判据）**：

1. §1.1 原写循环「从 t≈4391」；外部日志与实现树复现均显示首次 Infeasible 为
   `t=3991.5`，之后每 2.0s 至 `t=5399.5`（704 个间隔）。`4391` 系笔误，以
   **`3991.5`** 为准；循环次数/形态与 `C=736 / F=705` 的读数不变。
2. §1.1 原写「`written/gap/cap` 门拒绝全部组合」；该行实测
   `gate[actual_s,actual_c,written,gap,cap]=[254,121,0,25,0]` 显示 `written=cap=0`，
   主要拒绝项是 actual-heading（375/400 组合），另有 25 次 gap 拒绝。结论
   「全部组合未通过」不变，仅拒绝项描述更正。
