# S7a 实现与验证记录（C1a，2026-12-13）

> 预注册：`notes/s7-prereg.md` v4（冻结）；基线 HEAD `ed5e295`（代码同 `36c1c50`）。
> Worktree：`/root/code/pitchcraft-s7a`；branch `s7a/2026-12-13`。主树未改动、未 push。
> 本 note 只记录 **S7a**（不动 ShotSetup/shot_expiry_flush、不改 viewer、不声称 S6）。

## 1. 实现摘要（按预注册节）

- §2：`DriveState` 四态 + 优先级映射；`StateKey`（possession / drive / save_caught_epoch=0）
  + 内部 `drive_epoch`；`last_emit`（key+epoch）取代 `last_emitted` 作唯一稀疏判据；
  失效事件（pass/shot/tackle/whistle/foul 每个 +1）推进 epoch 并清 `last_emit`；
  movers-only beat 不推进。`handoff_changed`（kind 交接，物理路径）与 anchor（只置首段锚点）
  分离。
- §3：Controlled/Loose 首段零位移也发 `main`/`ball`；Restart{Prep} 只首个准备段发静止
  `ball`，其后省略；Highlight/Dead 不发 `main`/`ball`、不消费锚点；高亮结束后的首个
  Controlled/Loose 段强制锚点。
- §4：movers/main/ball 共用 `mover_moved_enough`（`ε_move=1e-3 m/段`）；open-play 与
  highlight 两条路径家族共用；S7a 只对 dt-bearing beat 声称 dt 合同。
- §5 D3-A：`ball_boundary` 在 pre-C 规划前保存；`_` 分支 `plan_segment_targets` 与交接点
  `project_entry_separation` 块上移到快照前；快照 + intent 同一捕获点且 `snapshot.ball` 用
  `ball_boundary`；`ball_planned` 在 `predictive_adjust_at_decision`/积分前恢复。
- §6：终场 `finalize_terminal_at_dur`（C1a temporary）只 finalize、不产 beat；旧 drain
  `emit_segment(...,dur,None)` 与时间戳去重删除；非 beat 事件全保留；dur-ending 与
  suppress 两分支都测。
- §10：Dead 子类、死球相邻 beat gap、快照 == `beat.from` + save/restore、终场单终态 beat、
  C1a temporary 已写入 change delta spec/design；未 sync/archive。

## 2. 门与结果

> 读数出处：仓内可复跑的命令见第一列；运行日志在 `/tmp/s7a-logs/*`（**本仓内不可自证**），
> 预注册基线值在 `notes/s7-preflight.md`（仓内）。测试自身 print 的读数可按第一列命令复现。

| 命令 | 结果 | 关键读数 |
|---|---|---|
| `cargo test --release --lib s7a_nonbeat_event_digest_matches_head` | PASS | 8 seed 非 beat digest == `notes/s7-preflight.md` §2 全值 |
| `cargo test --release --lib s7a_legacy_d_beats_baseline_8seeds` | PASS | legacy_D=198/175/193/157/135/222/98/114；dt-D=10554/10588/10572/10605/10620/10543/10667/10641 |
| `cargo test --release --lib production_emit_segment_never_none_in_segment_mode` | PASS（N1 后 20.67s） | **两口径并存**：① pending 来源 drive 163/153/162/121/112/164/69/87 + shot_window 35/22/31/36/23/58/29/27 = 1,292，flush/drain/other 0；② **emit 调用点** setup 193/173/190/151/132/211/93/109 + flush 5/2/3/6/3/11/5/5，callsite_other=0，sum=1,292（N1；调用点旧读数见 `/tmp/s7a-logs/f1_callsite.log`） |
| `cargo test --release --lib beat_dt_matches_next_segment` | PASS | 8×5400s；checked 258,010；suppressed 283（kind_after=4） |
| `cargo test --release --lib drive_state_exclusive_invariant` | PASS（8 seed） | seed1 checks 32,395、`counts[5]=59`（Dead）由测试 `[s7a drive-state]` print 给出（日志 `/tmp/s7a-logs/def_lib_skip.log`，本仓内不可自证）；overlap 0；invalid 0；coexist 0；emit 前第二扫描 invalid/coexist/无 carrier 均 0 |
| `cargo test --release --lib shot_setup_invariant_is_enforced_at_emit_scan` | PASS | 合成 shot_setup+loose / shot_setup 无 carrier **在 emit 扫描点**均报红（F3） |
| `cargo test --lib from_to_continuity_property` / `open_play_mover_continuity` / `continuity_red_card_break_is_class5_not_class1` / `continuity_class_signatures_are_narrow` | PASS（2/0 + 1/0 + 1/0） | adjacent 34,561 对 / 40 断点 / **class=[40,0,0,0,0,0,0,0]** / max **0.195520013**（断言 ±1e-6）/ unexplained 0；last-known 252 / hl_signed 70 / participant 11 / legal_omitted 59 / defects 0；**合成红牌断点归 class 5（先于普通 Foul class 1）、黄牌归 class 1、无事件 255、移除签名红/绿**；**class2 在 S7a 显式 unreachable（saved shot→255，gate 断言 class[2]==0）**；class3 要求 next 拍高亮起始事件+参与者；class6 要求 goal+中心 (0.5,0.5) kickoff；class7 要求 half_time whistle+末 beat。**自然 seed42/300s `red_cards=0`、class5=0**（print `[s7a adjacent red-card removals checked] 0`）；class5/3/6/7 覆盖来自合成 fixture，不是自然样本 |
| `cargo test --release --test p16_spatial_features` | PASS（35 passed / 0 failed / 4 ignored，F1–F9 后 697.63s） | 两条 S7a `#[ignore]` 已取消且逐位绿；`p16_beat_axis_allow_non_decision` 绿；seed1 legacy=198 / seed2 legacy=175；beats_at_D>10k、main>1k、ball>100、mover>1k |
| `cargo test --release --test p124_intent_observations` | PASS（35 passed / 0 failed / 2 ignored，F1–F9 后 clean-tree 2261.59s） | 同 t / 同 basis / 相邻 push；首跑唯一红为 worktree_dirty 翻转（见 §4） |
| `cargo test --release --test p15_behavior_observation` | PASS（12 passed / 0 failed / 2 ignored，F1–F9 后 1327.07s） | canary/终场/争抢/重开/gap 与 recorder on-off 全绿 |
| `cargo test --test realism l2_beat_gap_allowed_set_is_exact` | PASS | — |
| `cargo test --release --test realism l2_cross_event_invariants` | PASS（F1–F9 后 4847.69s） | 300 seed；`beat_dt_violations=0`、`n_open_play_beats>0`；M18 dt=0.5 变异在同测试 4.93s 红 |
| `cargo test --lib s3c_terminal_no_beats_after_dur_and_last_short_dt` | PASS | dur-ending（30.07）+ suppress（55.8；55.7 Highlight→RestartPrep）两分支 |
| `cargo test --lib terminal_drain_emit_segment_is_noop_in_segment_mode` | PASS | seeds 3/7/16/21/36/40：**drain calls=1、finalizes=1 each、pending_dropped=0（已断言）**；无 t≥dur beat（F5） |
| `cargo test --release --lib p6_restart_prep_ball_anchor` | PASS | 本次 restart 的连续 prep run=75（seed1）；首个 prep beat t=947.5，静止 loose ball（F6） |
| `cargo test --release --lib entry_projection_covers_open_play_state_changed` | PASS | 高亮 finalize → OpenPlay（非 decision）入口投影触发并推开过近对（F8） |
| `cargo test --lib p15_compaction_boundary_is_actually_registered` | PASS | 登记/暂停顺序 + helper 固定点循环 + seen_t 删除 |
| `cargo test --lib s3c_beat_order_events_before_beat_same_t` | PASS | — |
| `cargo test --lib s3c_entry_projection_is_handoff_only_sim_dt` | PASS | scheduler 1 个统一 pre-C 块（预算 A_MAX·SIM_DT²；原 2 分支合并，总数 6→5） |
| `cargo test --lib scheduler_no_internal_beat_event_calls` | PASS | — |
| `cargo test`（默认套件） | 见 §4 | 唯一红 `gm_canary_seeds`（golden，S8b 重基线） |

## 3. S3C 重 pin（before → after）

非 beat 事件 digest 8/8 与 HEAD 逐位相同（门 PASS）；事件/beat 计数不变；仅全流 sha 因 beat
形状变化重锚。旧值见 git 历史（`ed5e295`）`S3C_STREAM_SHA256`；新值写入
`engine/src/lib.rs` 与 `notes/c1a-slice-streams.json` 的 `s7a_s3c` 条目。

| seed | old sha256（HEAD `ed5e295`） | new sha256（S7a） |
|---:|---|---|
| 1 | `d0336700b14e471955ac616bfa64c6730176bc9da9a97d22f01ba0f6c47a0db2` | `2f751470b9be8a26c2efa4b3619f67e8fd66f3028787ba4925f7a5289d19a277` |
| 2 | `4479df829f8f2f91d67ee023944d0227f3090ec307cae48f0ddc3e4f725cfe2e` | `16017ebc18feca83f125b6f88e5f30fca80e4319f3499f829c3d4ae65df5c464` |
| 3 | `f80a12c62a069de8f18d6759cda3bce83d8827656b651828f883349baaa8db73` | `dc8cb3b3bb59a6ee229470ee57a6d28cee41c0d51a241deed242a2c6c3f546cc` |
| 4 | `e9d316ee8c6895703bd7d79771a8503fc574fd9577fd657a901b90fe756598a7` | `86cd39f80bd9333f7f4e9e45523544747eb345545ef486c4bb8c4f0c7aaec184` |
| 5 | `10cddc81573cc436873fc27795608dda0445d419c7321a583bba917ba1c518f2` | `4fb4da7f6beca50e27cb75ab8bf742f586ff0ad01b2785ad4680d778fcf4952d` |
| 6 | `3920e10403f152a7b2cbc534ed1b2185e2c8853d7d656b38f68683aeed863834` | `130a84989a4884d3e5338c7807f3b53c1af75ffeb53d0faca4671f6d98d8442f` |
| 7 | `4e0b978e8cc5a17cf1c97d9f779a8df90d515b77117e4c345fdd963f5f699177` | `18356bd4204268cd423018a479ffb2f1b69247d0f8731674a97997a21f51d0f1` |
| 8 | `8f9f211dd09f391399813ef662e59c18421af0edec46a601b3bd0a7f7909bea7` | `2ccbeaabe695c4695f4ea2cac5b4493d4a265f29fcd7dc0e053c27c6912af0c9` |

完整值见代码常量。A 五窗 expected_digest 的 before/after 见 §5。

## 4. 默认套件与 p124 复跑

**p124 首跑（release，默认并行）**：`34 passed; 1 failed; 2 ignored; finished in 3278.78s`，
唯一红 `identical_inputs_produce_byte_identical_output`。失败详情里两段 Markdown **逐字节
相同，只有 provenance 的 `| worktree_dirty |` 一行从 `false` 变 `true`**：
该测试在两次 `render_artifacts()` 之间会真跑 `git status --porcelain`，而本会话在两次
渲染之间编辑了未提交的 `notes/s7a-verification.md`。⇒ 是**工作树状态翻转**，不是 S7a
行为差异。单独复跑该测试（冻结输入）已 PASS（304.81s，`/tmp/s7a-logs/p124_single.log`）。
在**干净工作树**上复跑整个 p124 文件（不再并发写工作树）见下表。

**默认套件（release；按 target 拆跑）**。**工作树状态**：p124 首跑是在 **dirty 树**
（本 note 在两次渲染之间被编辑）上跑的，唯一红是 `worktree_dirty` 翻转；之后在**稳定
clean 树**上重跑 p124 全绿。其余 target 均在 clean 树上跑、无并发写。首轮全量 lib
（`cargo test --release --lib --no-fail-fast`）被 2h 工具上限中断，`/tmp/s7a-logs/def_lib.log`
共 **315 条终态：305 ok / 9 ignored / 1 failed（p6，旧断言）**；未完成的是 4 个重窗
（801/1601/1801/2001–2600，日志末尾为 running），随后在 final HEAD 上用「skip 套件 +
重窗单跑」补全（下表）。**release split 不是字面 debug 默认套件**；debug 等价性见 §7。

| target / 命令 | 结果 | 备注 |
|---|---|---|
| `cargo test --release --test p15_behavior_observation --no-fail-fast` | **PASS** 12/0/2，1327.07s | F1–F9 修复后 final 树复跑 |
| `cargo test --release --test p16_spatial_features --no-fail-fast` | **PASS** 35/0/4，697.63s | F1–F9 修复后 final 树复跑 |
| `cargo test --release --test p124_intent_observations --no-fail-fast` | **PASS** 35/0/2，2261.59s | F1–F9 修复后 clean 树复跑（首跑红线见上） |
| `cargo test --release --test p18_behavior_gates --no-fail-fast` | **PASS** 6/0/2，10.62s | F1–F9 修复后复跑 |
| `cargo test --release --test realism --no-fail-fast -- --skip l2_cross_event_invariants` | **6 passed / 1 failed（`gm_canary_seeds`，golden 预期红）/ 11 ignored**，93.41s | F1–F9 修复后复跑；`l2_cross` 在 final 树单跑 **PASS**（1/0，4847.69s；含 M18 dt=0.5 红证据） |
| `cargo test --release --test p17a_behavior_chain_baseline --no-fail-fast` | **PASS** 24/0/2，164.91s | F1–F9 修复后复跑 |
| `cargo test --release --test p17b_diagnosis_report --no-fail-fast` | **PASS** 30/0/7，523.66s | F1–F9 修复后复跑 |
| `cargo test --release --lib --no-fail-fast -- <7 个重窗 skip>` | **PASS** 370/0/14 ignored/7 filtered，4339.37s | F1–F9 修复后 final 树复跑；含全部 S7a 门、p6 与新增 F3/F8 测试 |
| 重窗单跑 A 五窗 401/601/801/1001/1601（F1–F9 后） | **1/0 each**，3036.62 / 1917.40 / 1960.45 / 1953.49 / 3026.95s | 9dp 安全读数与 §5 表相同、digest 不变、accepted cap 不变（F4 后复跑） |
| 重窗单跑 1801（F1–F9 前） | **1/0**，4169.76s | 额外安全窗；F3/F4 为不变量检查/等值 restore，l2 300 seed final 绿覆盖 |
| 重窗单跑 2001–2600（600 seed holdout，F1–F9 前） | **1/0**，4977.24s | `predictive_accepted=1`（seed2463），base_red=[2047,2236]；同上等价性；日志 `/tmp/s7a-logs/holdout_detached.log`（本仓内不可自证） |

**p6 迁移（默认套件暴露的新增必要迁移）**：`p6_restart_prep_ball_anchor` 原断言「角球
发球前 8 条事件内必有一条带 `loose:true` 的准备期 beat」。S7a 改为 Restart{Prep} 只有
**首个**准备段发静止 ball，seed1 的首个 prep beat 在发球前 75 条事件（t=947.5，球停
(1.0,1.0)），旧 8 条窗口内无球 → 红。**F6 修正后的迁移**不用「任意早期球拍兜底」：
从角球发球 pass 向前收集**紧邻的 `kind==4`（RestartPrep）连续 beat 运行**，取其中最早
一条 = 本次 restart 的首个已发准备段（判定段被 suppress），断言 `ball.loose:true` 且
`x==x2,y==y2`。seed1 实测 `prep_run=75, first_prep_t=947.5, ball=(1,1)`（测试 print；
复跑 `cargo test --release --lib p6_restart_prep_ball_anchor -- --nocapture` 可复现）。
仅测试体，无生产/阈值改动。默认套件除 `gm_canary_seeds`（golden，S8b 重基线）外无其它红。

另：变异 M12 暴露 `s3c_terminal...` 旧断言允许 `t == dur` beat（与 §7.3 的 `t ≥ dur`
停止线不符），已强化为 `t < dur − 1e-9`（两分支）；强化后单跑 PASS（0.06s）。该改动仅
测试体，skip 套件其余结果不受影响。

**match-engine delta spec 旧合同（第二轮）**：`specs/match-engine/spec.md:183/:189`
CommittedPlan 的 `last_emitted` 改为 `last_emit`（位置缓存兼容字段另注）；`:314/:338`
终场「一个终态事件」改为「一个终态 beat；finalize 非 beat 事件全保留」；`:366` 死球段
改为相邻已发 beat gap ≤2.0s、允许空/movers-only，末 beat 改为 `t+dt ≤ dur` 且可因
`dur−0.1` finalize→RestartPrep suppress 而早于 dur；`design.md:1086` 同步条件式。

## 5. A 五窗（before → after）

首轮（旧 expected_digest，仅 digest 断言红；安全读数在 summary 中）：
`cargo test --release --lib s3b_actual_10hz_projection_zero_over_official_{401_600,601_800,801_1000,1001_1200}`
与 `cargo test --release --lib s4_1_actual_10hz_projection_zero_over_official_1601_1800`。
**9dp 打印读数 before == after**（proj=0、sep_inf=0、min/seed/pair、accepted 与 HEAD 记录
一致）。**五窗全部补精确打印并逐位比对**（17 位十进制 + f64 bits；HEAD 与 S7a 在同一
源码位置各跑一次；五窗 HEAD/S7a 各一次、共 10 次运行均 PASS）：

| 窗口/seed | HEAD f64（bits） | S7a f64（bits） | 逐位 |
|---|---|---|---|
| 401–600 seed529 pair(0,4) | `1.06027697986438074e-1`（`3fbb24a197526920`） | 同左（`3fbb24a197526920`） | **相同** |
| 601–800 seed759 pair(16,19) | `1.02176271083171510e-1`（`3fba28395ebabd60`） | 同左（`3fba28395ebabd60`） | **相同** |
| 801–1000 seed900 pair(18,19) | `1.07738651632598881e-1`（`3fbb94c2a146f340`） | 同左（`3fbb94c2a146f340`） | **相同** |
| 1001–1200 seed1129 pair(0,4) | `-3.55271367880050093e-15`（`bcf0000000000000`） | 同左（`bcf0000000000000`） | **相同** |
| 1601–1800 seed1603 pair(18,19) | `-8.43769498715118971e-15`（`bd03000000000000`） | 同左（`bd03000000000000`） | **相同** |
| 1601–1800 seed1691 pair(2,4) | `-5.77315972805081401e-15`（`bcfa000000000000`） | 同左（`bcfa000000000000`） | **相同** |

五窗 HEAD/S7a bits **全部逐位相同**（含三个正余量与两个负余量），F3 闭环；门判据仍是
proj=0 / sep_inf=0 / min > −1e-9。非 beat digest 8/8 逐位相同。日志
`/tmp/s7a-logs/exact_{head,s7a}_{401,601,801,1001,1601}.log`（本仓内不可自证）。

| 窗口 | before digest（HEAD `ed5e295`） | after digest（S7a） | 安全读数（9dp 与 HEAD 相同；精确 bits 见本节表） | accepted |
|---|---|---|---|---|
| 401–600 | `d7f649537b359dcaf29f4b68e988812fa7b9aa4a28b7fa182469549942cab0bb` | `7912155e56968ed71a2cba3050175d3d92b2ee41e6c757673ff34bc4367ce36e` | proj=0 sep_inf=0；min=**1.06027697986438074e-1**（bits `3fbb24a197526920`）@seed529 pair(0,4)，**与 HEAD bits 相同** | 3（cap 3） |
| 601–800 | `3f42cc9c1b4dbaa6c906bb9b463a9c9004f02da7121876f85baee9dc1b2082e9` | `c1536024b88a8d0a2d0bbbe907d536abb2e7f8f4edb06eb37a9df621fd6ed2bb` | proj=0 sep_inf=0；min=**1.02176271083171510e-1**（bits `3fba28395ebabd60`）@seed759 pair(16,19)，**与 HEAD bits 相同** | 0（cap 0） |
| 801–1000 | `ef38c61d147f1188bba9f92f88bd7651ce8d6904fcbb46a7ba6f5ddcefaecbe8` | `b7c48664265d5dd87d19cac8dada02aeb17b6303fff0d939b32a77abf84af9a5` | proj=0 sep_inf=0；min=**1.07738651632598881e-1**（bits `3fbb94c2a146f340`）@seed900 pair(18,19)，**与 HEAD bits 相同** | 0（cap 0） |
| 1001–1200 | `8c07f674348296990c671a11c2d26f38eaf44d4886ea405fd313822fc09c8a55` | `fcaa92caf759cf8fc6e79dda4a035f9321afd120f543b0cd5a4ad716bfc37629` | proj=0 sep_inf=0；min=**-3.55271367880050093e-15**（bits `bcf0000000000000`）@seed1129 pair(0,4)，**与 HEAD bits 相同**（> -1e-9） | 0（cap 0） |
| 1601–1800 | `223b4ac0f0f43d20403d3119c09a28531a4fe184af2eae5062ddd209f14c44f6` | `10ad81ae97aff27ae9656b5b02d6730d2cf5dac30a38bcb4d3891fc4e0a18be9` | proj=0 sep_inf=0；min=**-8.43769498715118971e-15**（bits `bd03000000000000`）@seed1603、**-5.77315972805081401e-15**（bits `bcfa000000000000`）@seed1691，**均与 HEAD bits 相同**（> -1e-9）；2/200 ≤5cm | 0（cap 0） |

**F1–F9（含 F4 唯一 restore）后复跑 A 五窗**：401/601/801/1001/1601 全部 PASS
（3036.62 / 1917.40 / 1960.45 / 1953.49 / 3026.95s）；9dp 安全读数与上表相同、digest
不变、accepted cap 不变（日志 `/tmp/s7a-logs/fix_A*.log`，本仓内不可自证）。五窗另在
HEAD worktree 与 S7a final 上各跑一次 EXACT 打印（`exact_head_*.log` /
`exact_s7a_*.log`），bits 全部逐位相同（见上表）。

精确表覆盖全部五窗：1001/1601 的负余量已与 HEAD 逐位相同；401/601/801 的正余量已用
同一 `[label EXACT]` 打印在 HEAD/S7a 各跑一次（结果见上表/§5 精确行；若 bits 不同即
STOP）。不再使用「只确认 9dp、未重测精确位」的旧表述；门判据仍是 proj=0 / sep_inf=0 /
min > −1e-9。

以上 after digest 已重 pin 到 `engine/src/lib.rs`；重 pin 后的绿验证见 §4 默认套件
（五窗作为 lib 测试重跑）。日志 `/tmp/s7a-logs/after_A_*.log`、`/tmp/s7a-logs/heavy_*.log`
（本仓内不可自证）。

## 6. 变异证据（红 → 绿）

工作树：`/tmp/s7a-mut`（detached 于 `2b097ac`；**生产段**与 `47ef693` 逐字节相同）。
M1–M16 在该基线/其测试体迁移上构造；**M17/M18 在同步后的 F1–F9 final 源副本上构造**
（F3/F4 修复后的生产段）。2026-12-13 默认套件后主树新增两处**仅测试体**迁移（p6 稀疏锚、
终场 `t<dur` 强化）；M12 的红证据在变异树临时套用强化断言后构造。每条变异：应用 →
跑测试（红）→ 撤销 → 复跑（绿，或用同测试的 final 绿跑）。日志 `/tmp/s7a-logs/mut_*.log`。

| 变异 | 必红测试 | 结果 |
|---|---|---|
| M1 去掉首锚点强制（`moved \|\| anchor`→`moved`；RestartPrep `anchor`→`false`） | `first_anchor_` | `first_anchor_loose_zero` / `_restart_static_ball` **FAILED**，`_controlled...` ok；revert 后 3/3 ok |
| M2 每段都发 main/ball（三个 `if`→`true`） | `sparse_stable_segment_omits_main_ball` | **FAILED**；revert 后 ok |
| M3 mover 用 2m dead-zone（`MOVER_EPS_MOVE_M=2.0`） | `movers_epsilon_1e_3` | **FAILED**（0.01s）；revert 后 ok |
| M4 恢复终场 drain emit | `terminal_drain_emit_segment_is_noop_in_segment_mode` | **FAILED**（source scan，17.04s）；revert 后 ok（行为侧 drain 仍 0 beat，见 preflight §4） |
| M5 p15 顺序（`suspend(false)` 提前到 finalize 前） | `p15_compaction_boundary_is_actually_registered` | **FAILED**（0.00s，源扫描）；revert 后 ok |
| M6 高亮 D snapshot.ball 用规划终点（删 `ball_boundary` 赋值） | `highlight_d_snapshot_ball_is_boundary_not_planned_endpoint` | **FAILED**（0.00s）；revert 后 ok |
| M7 改一条非 beat 事件（final whistle `half_time`→`full_time`） | `s7a_nonbeat_event_digest_matches_head` | **FAILED**（5.84s）；revert 后 ok（40.48s，release） |
| M1b 去掉 open-play 首锚（`... \|\| anchor \|\| moved`→`moved`） | `first_anchor_controlled_zero_displacement` | **FAILED**（0.21s）；revert 后 ok |
| M8 高亮段发 ball（`Highlight => (None,None)`→带静止 ball） | `highlight_start_event_is_anchor_no_main_ball` | **FAILED**（0.23s，t=5.5 高亮拍携带 ball）；revert 后 ok |
| M9 快照轴每 beat（C 块 `if decided`→`if true`） | `p16_beat_axis_allow_non_decision`（release） | **FAILED**（2.69s，t=0.7 有同 t 快照）；revert 后 ok（2.70s） |
| M10 快照位置用规划终点（`st.pos`→`targets` 端点，即对 `to`） | `state_snapshot_positions_match_the_beat_projection_bit_for_bit`（release） | **FAILED**（2.72s，t=0.5 id=10 快照≠from）；revert 后 ok（2.77s） |
| M12 终场 drain beat（`dur+0.1`）+ 强化断言 `t<dur` | `s3c_terminal_no_beats_after_dur_and_last_short_dt` | **FAILED**（0.03s，t=30.17）；撤变异、保留强化断言后 ok（0.06s） |
| M13 Loose 稀疏判据读 `last_emitted` | `last_emitted_not_emission_criterion` | **FAILED**（0.00s）；revert 后 ok |
| M14 连续 mover `from_x + 0.01` | `from_to_continuity_property` | **FAILED**（0.24s）；revert 后 ok |
| M15 连续段 `emit_segment(...,None)`（非 allowlist 第三调用点） | `production_emit_segment_never_none_in_segment_mode` | **FAILED**（2.81s，**callsite_other=11410**，日志 `mut_M15_red.log`）；revert 后 ok（20.42s，`mut_M15_green.log`） |
| M16 `drive_state_option_overlap` 恒 +1 | `drive_state_exclusive_invariant` | **FAILED**（2.81s，"overlap 非 0"）；revert 后 ok（2.85s） |
| M17 删除快照后唯一 restore（F4） | `highlight_d_snapshot_ball_is_boundary_not_planned_endpoint` | **FAILED**（0.00s，predictive 入口球位仍是边界 (0.33,0.44)；`mut_M17_red.log`）；restore 后 ok（`mut_M17_green.log`） |
| M18 生产者非终场 `dt=0.5`（open-play `emit_segment(...,Some(0.5))`） | `l2_cross_event_invariants` | **FAILED**（4.93s，seed1 `beat_dt=Some(0.5)` gap=0.2；`mut_M18_red.log`）；revert 后 final 绿跑见 §4/l2 日志 |

**F1 归因修复（不是变异）**：旧探针按 **emit 调用点** 计数，seed1 得到 setup 193 +
flush 5（`/tmp/s7a-logs/f1_callsite.log`；flush>0 → 首版 `flush==0` 断言红）。改为按
**pending beat 来源**（drive / shot_window / flush / drain / other）后：drive 163 +
window 35 = 198，flush/drain/other 0；shot_expiry_flush 调用点只 flush shot_window 创建的
pending beat（归因佐证 5 条），不改变来源。逐 seed 8 值均与 preflight §7.C 相同（见 §2
表）。**N1** 保留/恢复**调用点** allowlist 断言（`callsite_other==0`、setup+flush=1,292），
与来源口径并存。

**F7 自然样本计数（seed42/300s）**：`class=[40,0,0,0,0,0,0,0]`、`red_cards=0`；
class 3/5/6/7 自然样本均为 0，覆盖来自合成 fixture（`continuity_class_signatures_are_narrow`
/ `continuity_red_card_break_is_class5_not_class1`）；class2 为 S6 专属，S7a 显式 unreachable，
gate 断言 `class[2]==0`。以上均按 residual 披露，不声称自然样本已覆盖。

未单独构造的两行：**「快照挪到积分后」**（结构性重排；其可观测形态 = 快照用段末/`to`，
已由 M10 与 entry-projection 定点测试覆盖）与 **「drain 去重非 beat 事件」**（S7a 已删除
去重；非 beat digest 8/8 与 HEAD 逐位相同 + p15 行为门覆盖）。S7b 专属行
（`all_production_beats_have_dt`、mode 变化、legacy 无 dt、ShotSetup dt）不在 S7a 变异范围。

## 7. debug / release 等价性与调试子集（F10）

预注册 §7.1 的字面默认套件命令是 **debug `cargo test`**。本轮 §4 的默认套件按 release
拆跑，**不把 release split 当作字面 debug 门**。等价性论证：

1. `engine/src` **没有** `cfg(debug_assertions)` / `cfg!(debug)` 行为分支（grep 0 命中）；
   debug/release 的差异只有 `debug_assert!`、整数溢出检查和优化级别。
2. `engine/src` 共 **6 个 `debug_assert!` 调用点**：`lib.rs:4786`、`:5675`、`:8800`、
   `:10795`、`:10961`、`motion.rs:1033`。其中 S7a 的 2 个 DriveState（`lib.rs:4786`
   scheduler 入口 + `:8800` `emit_segment` 前）已由 `drive_state_exclusive_invariant`
   （8 seed 显式 probe 计数）与 `shot_setup_invariant_is_enforced_at_emit_scan`（合成非法
   状态 + 源级钉住 emit 调用）覆盖；其余 **4 个**是既有 motion/tackle/pass 不变量，
   由各自既有测试覆盖，S7a 未改条件。
3. 引擎无并行、无熵源（`SeededRng` 显式种子），同一测试在 debug/release 产生相同事件流；
   差异仅是运行时间与 debug 断言。
4. **debug 子集实跑**（**不是全部门**）：覆盖 first_anchor（controlled/loose/restart）、
   sparse、movers ε、last_emitted、emit origin+callsite（F1/N1）、drive_state 8 seed、
   emit 前 shot_setup 扫描、highlight D 球位/predictive、terminal drain、p6 prep-run、
   continuity 0–7 类与红牌/class3-6-7 合成 fixture、entry projection、**beat_dt 8 seed**、
   **open_play_mover_continuity**。命令：
   `cargo test --lib -- first_anchor sparse_stable production_emit_segment drive_state_exclusive shot_setup_invariant highlight_d_snapshot terminal_drain p6_restart last_emitted movers_epsilon entry_projection_covers s3c_terminal s3c_entry_projection from_to_continuity continuity_red_card continuity_class beat_dt_matches_next_segment open_play_mover_continuity --nocapture`
   → **20 passed / 0 failed，221.87s**（日志 `/tmp/s7a-logs/debug_round3.log`，本仓内
   不可自证）。**未覆盖**：p16/p124/p15 集成门与 200/600-seed 重窗。
5. **未跑字面 debug 全量默认套件**：既有默认套件含 200-seed A 窗与 600-seed holdout
   （release 单窗 ~52min、holdout 4977s），debug 常为多倍；本轮时间盒内不可行。故
   「字面 debug 全量」是**未完成项**，按 **profile waiver** 由 coordinator 签收，不以
   release split 或 debug 子集冒充门绿。

**Coordinator 签收（2026-12-14）**：接受 F6 **profile waiver**——字面 debug 全量默认套件
未跑；替代证据为 release split 全覆盖 + 上述 20-test debug 子集 + 无 `cfg(debug)` 行为分支 +
S7a 的 2 个 `debug_assert!` 由显式 probe/合成测试覆盖。该签收只涉及验证 profile，不放宽任何
物理门/阈值/seed/窗口，也不把字面门写成绿色。
