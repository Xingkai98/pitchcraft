# S7b 预注册 v5 changelog（v4 → v5，两路复核 13 条）

> 输入限制：两路复核原文未在本任务中提供；本 changelog 以 coordinator 的 **13 条编号修正** 为映射单位，
> 逐条落到 v5 章节，不臆造 reviewer 归属。
>
> - v4 = `/tmp/s7b-prereg-v4.md`，sha256 `09662cebd71214729d246e914b90381454a9bb0429301ef7680cf0474b789234`，633 行。
> - v5 = `/tmp/s7b-prereg-v5.md`，sha256 `8f92467bf52bcc3a2daeb027c1514aaae55432de20c3a4dead818f833493a2e5`，676 行。
> - **S7A_FINAL_SHA = `a7775211d65ee4d904fc9ca3d043b4ac1006aa70`**（2026-12-14，fast-forward，主树 clean），
>   不再是占位符。
> - 未改仓库；未跑长测试。

## 1. 13 条复核 → v5 章节

| # | 复核项 | v5 章节 | v5 变化 |
|---:|---|---|---|
| 1 | mask 两阶段 | §2.5、§2.3 gate 8 | 明确 calibration（候选前、同 20-seed、不选候选）用固定 legacy-equivalent 语义：target=`planned_step_end_m`（p+dir*min(rem,2.5)）、precision=true、无 mask、完整 mover planning/separation；算子 `predicted_pos.y - nominal.y`/cumulative_lateral/end_of_drive_drift；0.10/0.30 只决定 ON/OFF；ON 全候选 mask 重跑、OFF 接受损失不得后补；candidate run 在已决定模式超阈 ⇒ STOP/reopen；与 gate 8 统一 |
| 2 | B gate 3 空转 | §2.3 gate 3、§2.1 | ss population 冻结：总是排除前 0.5s；只有达 cap 的 drive 才排除 pre-cap 段；never-cap drive 用 0.5s 后段；每候选 ss 段 ≥10，否则 probe failure；B（never-cap）按此评估，`ss≈0.74` 失败可判定 |
| 3 | 200-seed 基线计数 | §2.6、§4.9、§9 | `l1_shot_result_distributions` 是 known-red，预期非零退出；只解析 `L1_SEED_METRIC`/counts 输出，不把断言失败当 probe 失败，不改断言；baseline 存 per-seed counts（box/arc/far shots、goal/saved/off、regular、n_goal_in_rect、goals，含零分母 seed）；聚合 `sum(num)/sum(den)`，不得 9-dp ratio 求和/相等 |
| 4 | entry_dist p95 定义 | §2.7 | 用 `entry_dist - target_dist`（arrival offset）p95；population=非 exhaustion entries、每候选、20-seed；raw entry_dist 只报告 |
| 5 | gate 1 豁免 | §2.3 gate 1 | 排除首个加速段；其余段 `actual_dx >= -0.05m`，或 heading error >30° 且记 turn-in-place（记录证据）；`actual_dx < -0.05m` 且非 turn-in-place/clamp：最后接近段只报告、其余段红；`actual_dx < -0.25m` 即使最后接近段也红 |
| 6 | RNG 参考边界 | §3.7、§4.7 | 改 decision-only 参考：复制 `advance_shot_setup`/`shot_window_plan`/`enter_shot_window` 纯决策数学+纯 decision helper，停在 emitter/execute_action_resolution 前；比较 RNG state + action plan + shot_setup/tally；full non-beat JSON 只用于 prefix gate（t_first_setup 前），之后用 decision-output 配对，不再声称全事件 JSON 相等；不复制 emitter 闭包 |
| 7 | formation target 位等 | §3.4、§4.11 | `s7b_ball_input_matches_legacy_reference` 在相同 pre-state + legacy-equal ball pre-write 下断言 `plan_mover_targets` target 数组逐位相等；formation delta 不再只报告；变异行同步 |
| 8 | S7b-0 commit/file scope | §0.2 | 写明 S7b-0 probe commit 文件范围：`engine/tests/realism.rs` 的 `#[ignore]` selection gate + `notes/probes/s7b0/` harness/preflight/baseline/raw data/note；与 mechanism/re-anchor 归属分开，不混 |
| 9 | 零测试守卫 | §2.6、§4.10 | selection gate 命令带 `-- --ignored --exact`；外层 harness 解析 `running 1 test`/`1 passed` 或非零 test count；0 tests/0 passed ⇒ harness failure，不只靠测试体断言；测试体另断言 200 seed/11 指标 |
| 10 | p16 mutation | §4.11 | 为 `s7b_shot_setup_d_beats_match_boundary_snapshot` 加“from 用 to/规划终点”变异行，不只删 from-check 计数 |
| 11 | ss 最小样本 | §2.3 gate 3 | 每候选 ss 段 ≥10，否则 probe failure，防 median/p10/p99 空转 |
| 12 | fixture M/R 推导 | §2.2、§2.3 gate 6、§4.4.1、§10 | M(v0=(4,0)) A/C=3/B=4、R(v0=(0,0)) A/B/C=4 由 probe harness `s7b0_fixture_entry_identity` 在候选前用冻结 integrator 方程复算并断言；不是声明 |
| 13 | known-red baseline 注 | §2.6 | 恢复“只解析 `L1_SEED_METRIC`/counts、expected nonzero exit、不改断言”规则；与第 3 条 per-seed counts/`sum(num)/sum(den)` 口径一致 |

## 2. v4 中不采纳/修正的建议

| v4 建议 | v5 处理与理由 |
|---|---|
| calibration pass 只写“no-mask 测算子” | **加严**；固定 legacy-equivalent 语义（planned_step_end_m/precision=true/无 mask/完整 planning+separation），阈值只决定 ON/OFF |
| ss 排除“完整加速相或到 cap 前 + 最后接近” | **修正**；冻结 population：总是排前 0.5s；cap-reaching 排 pre-cap；never-cap 用 0.5s 后；≥10 段 |
| baseline 用 9-dp ratio 求和/相等 | **不采纳**；改 per-seed counts + `sum(num)/sum(den)`；含零分母 seed |
| entry_dist p95 用 raw entry_dist | **修正**；用 arrival offset `entry_dist - target_dist`；raw 只报告 |
| gate 1 无首段排除、turn-in-place 无 30° 阈值 | **修正**；排首加速段；>30° heading error 记 turn-in-place；负向制动红/报告规则写死 |
| RNG 参考要求全事件 JSON 相等 | **不采纳**；full JSON 只 prefix；之后 decision-output 配对；不复制 emitter |
| formation delta 只报告 | **不采纳**；target 数组逐位相等 |
| S7b-0 commit 文件范围未写 | **补齐**；engine/tests 的 ignored gate + notes/probes/s7b0 数据，独立 commit |
| 零测试守卫只靠测试体 | **加严**；外层 harness 解析 test count/`1 passed`，`--exact` |
| p16 只删 from-check 计数 | **补齐**；加 from 用 to 变异行 |
| ss 无最小样本 | **补齐**；每候选 ≥10 段，否则 probe failure |
| M/R 只声明 | **补齐**；preflight identity 用 integrator 方程复算，候选前断言 |
| known-red baseline 规则丢失 | **恢复**；expected nonzero exit + 只解析输出 + 不改断言；与 counts 口径一致 |
| `S7A_FINAL_SHA` 占位 | **填入** `a7775211d65ee4d904fc9ca3d043b4ac1006aa70`；2026-12-14 fast-forward、主树 clean |

## 3. 测试/数据清单变化

- **S7b-0 probe commit**：`engine/tests/realism.rs` 的 `#[ignore]` `s7b0_401_600_paired_selection_gate`；
  `notes/probes/s7b0/` 的 harness、`s7b0_fixture_entry_identity`、seed list、S7a baseline JSON
  （per-seed counts）、raw JSON/CSV、note。独立于 mechanism/re-anchor。
- **新增/加严**：`s7b0_fixture_entry_identity`（M/R 复算）；selection gate 零测试 harness 守卫；
  p16 from 用 to mutation；ss ≥10 样本；formation target 逐位；decision-only RNG 参考。
- **保留**：L3 0.8421 绿 + 绝对/paired 双门；known-red 7 paired-only；非 known-red 3 绝对+paired；
  20-seed shot 距离/角度 report-only；entry_dist p95 选择；200-seed 11 项 paired 只终验选中候选。

## 4. 占位与待办

- `S7A_FINAL_SHA` 已定，不再占位；回滚目标同 SHA。
- S7b-0：A/C 硬门、B 负对照、M/R preflight、entry_dist p95 选择、200-seed 11 项 paired 终验、
  calibration/mask、anti-vacuity；[P4]。
- P3 参数/门值在跑 seed 前冻结；shot 距离/角度 20-seed report-only。
- p124/p15 pin 结果未定（p124 若产物编码 ShotSetup 时机则重生成；p15 预期不 repin）。
- 未跑长测试；没有仓库改动。
