# BUG-0001 fix note — Loose liveness guard（修 bug 优先：D=240 / 120s + 显式重锚）

日期：2026-12-12
基线：`/root/code/pitchcraft` HEAD `6f4f8bb9d089ade28fee418b504634f0fb008305`（干净）
实现树：隔离 worktree `/root/code/pitchcraft-looseguard`（detached at `6f4f8bb`；**未 commit**）
关联：`docs/bugs/BUG-0001-seed7-61-loose-chase-deadlock.md`
模板：工作区 bug 管理 10 项模板（状态 / 代码 tag / 复现资产 / 环境 / 现象 / 根因 /
最小复现 / 修复 / 回归门禁 / 验证记录）。

> **数字出处口径**：本 note 的实测数字来自本次实现树的 `/tmp` 日志与 release lib
> 测试输出（命令在下文可复现）；`/tmp` 日志**本仓内不可自证**。生产常量保持
> `FOUL_PRESS_DIST_M=6.7`；`6.1` 只经 test-only 线程本地覆盖注入。

## 0. 结论摘要

1. **60s 假设被证伪**：guard-off 自然 max-loose 扫描（A 五窗 + S3C 1–8 + 1–160，
   共 1160 seed）得到 **自然 max = 3757 decisions = 1878.5s**（seed1133，
   A 1001–1200）；正常 6.7 流中存在与 BUG-0001 同型的边线长停摆。
2. **路线切换为「修 bug 优先 + 低阈值 + 显式重锚」**：不再要求旧流哈希不变。
   采用 **D = 240 decisions = 120s**（备选 D=120 = 60s）。
   - seed7 @6.1：guard `t=972.00` 触发，**pass=944 / shot=17 / max gap 123s**，
     满足 pass≥700、无死锁。
   - S3C 8-seed 自然 max=220 <240 ⇒ **0 触发**，旧 `S3C_STREAM_SHA256/COUNTS`
     保持。
   - A 五窗中自然 >240 的 seed（424/762/968/1133/1728 等）会触发：
     这是修 bug 的**预期**流变化，按预注册纪律**显式重锚** A digest 与 accepted 样本。
3. **严格流中性阈值 3900（1950s）被否决**：它使 seed7 deadlock 持续 ≥1950s，
   post-guard pass=622 < 700，无法满足原质量门；因此不能同时「保旧流」与「修 seed7」。
4. 残余风险：
   - 根因是 `plan_predictive_separation` 的**无界时间最近接近**误触发；guard 只是
     安全网，不纠正位置偏差。
   - 强制拾取把球移到最近球员当前位置，**无距离上限**（seed7 @120s 观测约 2.6m；
     更长停摆时可能更远）；建议加 probe 与上限（§7）。
5. 60s/120 旧常量不再作为「正常流上界」；D=240 是产品选择，必须伴随 A 重锚。

## 1. 为什么需要这个 guard

诊断（`/tmp/seed7_61_diagnosis.md`）定位：seed7 @ `FOUL_PRESS_DIST_M=6.1` 在
`t=851.5` 边线 tackle success → loose 球停在 `(0.7603, 1.0)`；chaser 在 `t=854.5`
距球 **0.519m**（`PICKUP_RADIUS_METERS=0.5`，只差 19mm）越过；随后
`plan_predictive_separation` 对远距队友的无界时间最近接近误触发，沿边线给 chaser
`+x` 速度，把它钉在 `(1.0,1.0)` 角旗。`Loose` 状态没有 liveness 上限：
`LOOSE_MAX_TICKS` 只表示「球停止滚动后 hold」，且 S3c 段调度路径
（`roll_loose_ball_substep`）**不自增** `LooseBall.ticks`；球被 `clamp01` 夹在
`y=1.0` 不触发出界。结果 `t=851.5 → 5400` 非 beat 间隔 4548.5s，pass=162 / shot=0。

本切片实现**最小通用 liveness 收口**：不修 separation/追击冲突，只保证 **S3c
decision 路径**的 loose 状态最多持续 D（legacy 逐拍 `advance_loose` 不在 guard 范围；
生产一律走 segment 路径）。

## 2. 实现（`engine/src/lib.rs`）

- `LooseBall` 新增 `stale_ticks: u32`：`advance_loose_decision` 每个 decision 边界
  `saturating_add(1)`；成功拾取或进入其它状态时结构体被丢弃 ⇒ 自然清零。
- `LOOSE_LIVENESS_DECISIONS = 240`（120s；备选 120 = 60s）。
- `stale_ticks >= D` 时：
  1. `MotionProbe.loose_liveness_forces += 1`（只写/报告）；
  2. 用 `nearest_any(st, loose_pos)` 选最近球员——确定性：id 升序扫描、严格 `<`
     比较 ⇒ 平局取小 id；罚下球员排除；退化态回退门将（既有 total 语义）；
  3. **绕过 0.5m 半径检查与 battle 分支**，直接复用普通 pickup 分支：set
     carrier/possession、`set_ball_pos_norm(st, st.pos[chaser])`（球移到球员当前
     位置，**不瞬移球员**）、`plan_open_play_targets`、`obs.control_established`、
     `obs_bind_after_beat`。
- guard 选人本身**零 RNG**；普通 pickup 的 `plan_open_play_targets` 与一次合法
  拾取消耗同一 RNG 路径；battle 的 RNG 掷点被跳过（病态长停摆的 last-resort 收口）。
- 不改任何概率/评分常量、2.2m 硬门、`0.027`、`A_MAX` 或球/人连续积分预算。
- `MotionProbe` 新增**只写/报告** `loose_liveness_forces` / `max_loose_stale_ticks`
  （不参与决策）。

### 2.1 test-only 覆盖（生产构建不存在）

- `#[cfg(all(test))]` 线程本地 `Cell<Option<f64>>` 覆盖 `foul_press_dist_m()`
  （生产为 `const fn` 返回 `DEF_PRESS_SCALE_M` = `FOUL_PRESS_DIST_M` = 6.7，
  行为逐位等价）；
- `#[cfg(all(test))]` 线程本地 `Cell<Option<u32>>` 覆盖 `loose_liveness_limit()`
  （`u32::MAX` = 关闭 guard，用于自然 max 扫描与同源基线）。

线程本地避免 cargo test 并行线程互相污染。test-only 覆盖只存在于 lib 单测构建；
integration targets 与 WASM/生产构建看不到它们。

## 3. 自然 max-loose 扫描（guard OFF，report-only）

`bug0001_natural_max_loose_scan`：每个 seed 用 `loose_liveness_limit = u32::MAX`
跑满 5400s，记录 `max_loose_stale_ticks`（0.5s/decision）。两路执行
（`1–160 + 401–800` 与 `801–1200 + 1601–1800`）。

| 窗口 | n | max decisions | max 秒 | seed | >60s | >120s | >300s |
|---|---:|---:|---:|---:|---:|---:|---:|
| S3C 1–8 | 8 | 220 | 110.0 | 2 | 1 | 0 | 0 |
| 1–160 | 160 | 220 | 110.0 | 2 | 1 | 0 | 0 |
| A 401–600 | 200 | 296 | 148.0 | 424 | 2 | 1 | 0 |
| A 601–800 | 200 | 252 | 126.0 | 762 | 1 | 1 | 0 |
| A 801–1000 | 200 | 250 | 125.0 | 968 | 2 | 1 | 0 |
| A 1001–1200 | 200 | **3757** | **1878.5** | **1133** | 2 | 2 | 1 |
| A 1601–1800 | 200 | 841 | 420.5 | 1728 | 3 | 1 | 1 |

**总体自然 max = 3757 decisions = 1878.5s @ seed1133（A 1001–1200）**。
seed1133：`t=3202.0` tackle → 球贴右边线 `y≈0.99` → `t=5086.0` 才有下一条
非 beat（pass），非 beat 间隔 **1884s**。

## 4. 阈值选择

- **D=240（120s）**：seed7 @6.1 guard `t=972.00`，**pass=944 / shot=17 /
  max gap 123s** ⇒ 满足 pass≥700、无死锁。
- **S3C 8-seed** 自然 max=220 <240 ⇒ **0 触发**；旧 pin 保持，不重锚。
- **备选 D=120（60s）**：仅当 D=240 的 seed7 质量或 A 硬门失败时回退。
- **严格流中性 D=3900（1950s）被否决**：seed7 在该阈值下 pass=622 <700；
  D 必须 >自然 max 3757 才能保流，guard 最早 `t≈2730.5` 触发（这是
  「D 刚大于 3757」的下界，**不是 D=3900 实测**；D=3900 实测 `t=2802.0`），post-guard
  pass 上限约 635，**与 pass≥700 不可同时满足**。
- 60s 假设（“正常 loose 12–15s”）已被自然 max 扫描证伪；D=240 不是正常流上界，
  而是「修 bug 优先」的产品选择。

## 5. 显式重锚（A 五窗）

D=240 下会触发 guard 的 A 窗 seed（自然 max >240）：
`seed424`(296)、`seed762`(252)、`seed968`(250)、`seed1050`(291)、`seed1133`(3757)、
`seed1728`(841)。这些 seed 的事件流会变化，属于**预期修复效果**。

| 窗口 | old → new digest | accepted | min_margin | guard seed |
|---|---|---|---|---|
| A 401–600 | `29592c16…` → `d7f64953…cab0bb` | 3 → 3 | +0.106027698 @529 | 424 @1410 |
| A 601–800 | `e17b7190…` → `3f42cc9c…2082e9` | 0 → 0 | +0.102176271 @759 | 762 @832 |
| A 801–1000 | `ad9a7ea4…` → `ef38c61d…ecbe8` | 0 → 0 | +0.107738652 @900 | 968 @3415.5 |
| A 1001–1200 | `e24ead49…` → `8c07f674…c8a55` | 0 → 0 | −3.553e-15 @1129 (>−1e-9) | 1050@3296, 1133@3323 |
| A 1601–1800 | `feb9af67…` → `223b4ac0…4c44f6` | 0 → 0 | −8.438e-15 @1603 / −5.773e-15 @1691 (>−1e-9) | 1728 @5068 |

- **不要求旧 hash 不变**；重锚后 A 五窗硬门仍绿：
  `proj=0 / sep_inf=0 / min_margin > -1e-9`，且 accepted 不超过重锚后的登记上限。
- 若 guard 触发导致新的 `proj/sep_inf` 红，**停止报告，不放宽**。本片未出现该红。

## 6. 重锚后必须重跑的门

- S3C 8-seed guard（旧 pin，0 触发）；
- A 五窗（新 digest/accepts，均 0/200 + min > -1e-9）；
- rate 401–600（P1/P2）、0.027、p53 13/13、p31 21/21、l2、pass-only；
- 全量默认 lib + integration（golden 预期：基线树 seed1 已红，非本片引入）；
- seed7 @6.1（guard 触发、pass≥700）与 seed1820（guard-on/off 逐字节相同）。

已确认绿：S3C 8-seed（0 触发）、seed7（pass=944/shot=17/gap 123s）、seed1820
（逐字节相同）、rate 401–600（C=8180 P1=0.9884/P2=0.0116，pass-only
1.28%/0.65%）、0.027、**A 五窗 confirm 全部绿**（新 pin；915/907/935/938/1230s，
`proj=0/sep_inf=0/min>-1e-9`），**全量默认 lib 351 passed / 0 failed / 14 ignored /
7 filtered**（2075.36s，最终源码；含 p53 13/13、p31 21/21、新增 sent-off/battle
反证、S3C/rate/0.027），以及
integration：p124 35/0/2、p15 12/0/2、p16 32/0/6、p17a 24/0/2、p17b 30/0/7、
p18 6/0/2，realism 7 passed / 1 expected golden fail / 11 ignored（l2 4/4 绿）。
golden seed1 已红（基线树同红，非本片引入）。Node/viewer 门：`benchmark-baseline`
**预存红**（base `6f4f8bb` 同漂移；benchmark seeds 自然 max≤28，guard 未触发）；
`match-metrics`、`tracking-player`、`tracking-e2e`、`benchmark-compare`、
`benchmark-crossvalidation` 绿（skips 见 bug note §9.4）。最终结果见 bug note §9.4。

## 7. 残余风险与上限建议

1. **无界时间预测分离是根因**：`plan_predictive_separation` 仍会把远距 pair 的
   未来最近点当作当前违规；guard 只截断病态 Loose，不纠正位置偏差。建议独立
   change 修 separation horizon/贴边门与 loose 追击目标的冲突，并做全窗 liveness 扫描。
2. **强制拾取球位移无上限**：当前把球移到最近球员当前位置（球员不瞬移），
   seed7 @120s 观测约 2.6m；长停摆时最近球员可能更远。建议：
   - `MotionProbe` 记录 `forced_pickup_distance_m` 并对分布设报告/门；
   - 设上限（如 10m 或 `K×PICKUP_RADIUS_METERS`）：超限时优先取现有 chaser /
     上限内最近球员；或固定拾取点在球位并显式表达球—人位移，由下一段连续积分收口。
3. **A 重锚是行为变化**：按预注册纪律记录新旧 digest 与 accepted；不得把重锚
   当作「零 RNG 预演」证据。

## 8. 证据文件

| 文件 | 内容 |
|---|---|
| `/tmp/looseguard_scan_natural_p1.log` | 自然 max 扫描 1–160 + 401–800 |
| `/tmp/looseguard_scan_natural_p2.log` | 自然 max 扫描 801–1200 + 1601–1800 |
| `/tmp/aggregate_natural_scan.py` | 窗口聚合（max/top5/>60s/>120s/>300s） |
| `/tmp/looseguard_seed61_240_nits.log` | D=240 seed7 pass=944/shot=17/gap 123s；seed1820 绿（最终源码） |
| `/tmp/looseguard_s3c_240_nits.log` | S3C 8-seed 绿（0 触发；44.31s，最终源码） |
| `/tmp/looseguard_A{401_600,601_800,801_1000,1001_1200,1601_1800}_240_oldpin.log` | A 五窗重锚测量（old pin 失败摘要含新 digest） |
| `/tmp/looseguard_A{401_600,601_800,801_1000,1001_1200,1601_1800}_240_confirm.log` | 重锚后 A 五窗确认：**全绿**（915.17/907.34/934.95/938.27/1230.43s） |
| `/tmp/looseguard_rate_401_600_240.log` | rate 401–600 P1/P2 + pass-only（绿；534.22s） |
| `/tmp/looseguard_0027_240.log` | 0.027 端点门（绿；119.83s） |
| `/tmp/looseguard_full_lib_240_nits.log` | 全量默认 lib（最终源码）：351 passed / 0 failed / 14 ignored / 7 filtered（2075.36s；含 p31 21/21、p53 13/13、新增 sent-off/battle 反证） |
| `/tmp/looseguard_integration_240_p124.log`、`_p15.log`、`_realism.log`、`_p16.log`、`_p17a.log`、`_p17b.log`、`_p18.log` | integration：p124 35/0/2、p15 12/0/2、realism 7/1(golden 预期)/11、p16 32/0/6、p17a 24/0/2、p17b 30/0/7、p18 6/0/2 |

保留的 test-only env：`LOOSEGUARD_SCAN_START` / `LOOSEGUARD_SCAN_END` 仅用于
`bug0001_natural_max_loose_scan` 的自然 max 阈值证据（§3/§4）；其它调试 env
（`LOOSEGUARD_PROBE_SEED` / `LOOSEGUARD_DUMP_DIR`）已删除。
