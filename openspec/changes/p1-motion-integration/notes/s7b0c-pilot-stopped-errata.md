# S7b v15.1 pilot STOP errata + coordinator decision（2026-12-14）

> 状态：**STOP（run-level）维持**。本文件纠正并补充
> `notes/s7b0c-pilot-stopped.md`（commit `cd374fa`）中不准确的 S1/G3 表述，并记录
> coordinator 的 v16 决定。**不改 v15.1 冻结字节**（`notes/s7b-prereg-v15.1.md`,
> sha256 `a6f93662…` 不变），不改 gate/threshold/seed/candidate/probe/analyzer，
> 不跑新 seed，不改 `notes/probes/s7b0-v15-results/pilot/` 的任何字节。
>
> 依据：三份独立零上下文意见（mechanism/physics、pilot/probe design、process）+
> 对 frozen pilot raw/CSV 的独立复算；coordinator 于 2026-12-14 作出 §2 决定。

## 0. Summary

- **STOP 维持**：A″ 在 run-level 失败，按 v15.1 §7.2/§7.3 记录。
- **但该记录不是机制归因的 decision-grade 记录**：冻结 pilot test 在 A″ assert 内
  panic，C″/B″/A1/A2/A3-alone 与 forced lateral fixture 未跑（F4）。可归因的只有
  A″ 自身在已执行读数上的失败，不能归因到 S1 vs A3 vs align 的具体机制。
- 纠正 STOP note 的两处不准确表述：**“16 real hard pairs”** 与
  **“material unabsorbed residual”**；准确读数见 F1。
- 纠正 G3 叙述：6882 per-seed `p10=0.161443` 是 n=33 的小样本百分位伪影；
  v15.1 §4.4 的 **gate of record 是 aggregate**（pooled n=112 `p10=0.999587`），
  per-seed 不是 pilot gate（F2）。
- 后续 = **bounded v16（一次机制迭代）**，见 §2；若 v16 失败，按预同意 fallback
  到 S7b-protocol-only（owner sign-off），不 S7a-only descope，不把 S7b 停车去
  “做 S6”。

## 1. Independent findings and corrections

### F1 — S1：16 rows = 13 unique predicted pairs；14 rows / 12 unique 为 `pair_post_m<2.2`；2 rows 仅 clip-trigger

对 `pilot/raw/A_prime/seed-{6881,6882,6883}.json` 内全部
`pair_infeasible=true` 的 pair 记录复算：

- **16 rows = 13 unique `(seed,a,b)` pairs**（6881: 9 rows / 6 unique；
  6882: 3 / 3；6883: 4 / 4）。
- **14 rows / 12 unique** 的预测 `pair_post_m < 2.2 m`（硬预测不可行）。
- 另 **2 rows 不是 `post<2.2` 触发**，而是仅由 clip/projection 触发：
  - seed 6881 `pair_id=41`（`decision_idx=1`, a=2,b=10）：
    `pair_post_m=2.254662604584422`，`projection_capped=true`，
    `prediction_clipped=true`；
  - seed 6881 `pair_id=49`（`decision_idx=1`, a=4,b=10）：
    `pair_post_m=2.576673532335439`，`cap_clipped=true`，
    `prediction_clipped=true`。
  `pair_infeasible` 的判定是 `hard_fail`（`d_min < 2.2`）**或**
  `clipped_unmet`（`pair_below_trigger && (cap_clipped || projection_capped ||
  material_residual)`）；这 2 rows 属于后者（`engine/src/motion.rs:721`）。
  因此不能把这 2 rows 计入“真实 hard pair”。
- **`pair_pre_m` / `pair_post_m` 是 predicted closest-approach 距离，不是
  instantaneous 或 actual 距离**：`pair_pre_m` 来自 `closest_approach_sq`
  （`engine/src/motion.rs:1104`），`pair_post_m` 在同一 substep 的 S1 修正后重算
  预测最近接近距离（`motion.rs:1207`，`s7b0c_s1_finalize_pairs`）。这 16 rows 的
  `t_eff = required_correction_m / v_req_mps` 复算范围是 **2.496–55.856 s**
  （`motion.rs:2991-2992`），即预测的是数秒到数十秒后的最近接近，不是当前时刻。
- **Actual 几何没有违规**：endpoint min margin **0.400000 m**；
  0.5 s swept min **2.339958 m**（阈值 2.14）；`projection_triggers=0`；
  `constraint_infeasible_count=0`。
- **“material unabsorbed residual” 不成立**：16 rows 的
  `clip_remainder_residual_m` 最大 **0.032552 m**（seed 6883 `pair_id=501`），是
  预测修正的 clip/accounting remainder，不是实际/swept 分离违规；16 rows 全部
  来自 **pass_caught** drives。

**更正文本（替代 STOP note §1/§2 的旧句）**：把 “16 real hard pairs” 改为
“16 pair_infeasible rows = 13 unique `(seed,a,b)` predicted pairs；14 rows / 12
unique predicted `pair_post_m<2.2`；2 rows 仅 projection/cap-clip 触发”；把
“material unabsorbed residual” 改为 “prediction/clip accounting；actual endpoint
min margin 0.400、swept min 2.339958、projection 0，无 actual/swept 分离违规”。
S1 仍是 mechanism STOP 依据：16 rows 都 latch `pair_infeasible`（14 rows 由
predicted `post<2.2`，2 rows 由 clip-trigger），但不应表述为 16 个真实 hard pair
或实际 unabsorbed residual。

### F2 — G3：6882 per-seed `p10=0.161443` 是 n=33 百分位伪影；gate of record 是 aggregate

- 复算 frozen analyzer（`analyze_s7b0c.py`）的 `gate3`：
  - seed 6882：**n=33, p10=0.1614430839440013, median=0.9999596680,
    p99=0.9999910229**。
  - pooled：**n=112, p10=0.9995872832877687, median=0.9999596729, p99=1.0**。
  - align-excluded report-only：n=110, p10=0.9996245912172697（2 excluded）。
- 6882 的 6 个低值全部来自**同一个 pass_caught drive**（seed 6882 drive 7，
  decisions 2–7；ratio = `planned_dx/2.5`）：
  `-0.018015, 0.001569, 0.030431, 0.109844, 0.367840, 0.820800`。
  n=33 的 p10 落在第 4/5 个排序值之间，因此 `0.161443` 是**小样本百分位伪影**，
  不是 population shift，也不是机制不可行的证据。
- **v15.1 §4.4 的 gate of record 是 aggregate（pooled、无 align exclusion）**；
  per-seed G3 不是 pilot gate，应为 **report-only**。冻结 analyzer 的
  `pilot_scope` 对每个 seed doc 调 `gate3` 并产生
  `A_prime: G3 p10=0.161443…` STOP row，这是 analyzer/population 口径缺陷，
  不是 v15.1 的 aggregate gate。
- 另外，analyzer 的 `_g3_eligible` **缺少 §4.4 要求的 entry/exhaustion
  exclusion**：源码注释声称 “decision-level eligibility is handled above”，但
  实际没有 entry/exhaustion 谓词（`analyze_s7b0c.py:469-489`）。这是要在 v16
  修的 analyzer 缺陷；本 errata 不据此回溯改 gate。
- **更正**：STOP note/tasks 中把 6882 per-seed `p10=0.161` 列为 pilot STOP 依据
  的写法改为 **report-only artifact**；A″ 的 run-level STOP 仍由 G8.3
  (13 decisions)、G8.4 joint (7)、G8.5 (3 drives >0.60)、S1 (16
  `pair_infeasible` rows：14 hard predicted + 2 clip-trigger) 独立支撑，不依赖 G3。

### F3 — pass-caught clustering、first-movement heading、align_active

复算 raw：

- **S1**：16/16 rows 来自 `pass_caught` drives。
- **G8.5 >0.60**：3/3 drives 来自 `pass_caught`
  （6881 drive 12 = 0.679343；6882 drive 7 = 0.752993；6883 drive 6 = 0.688427）。
- **G8.3 kin fail**：13 decisions 中 **9/13 为 pass_caught**（其余 4 为
  open_play）；**13/13 全部 `decision_idx=1`**。
- **pass_caught first-movement |theta_err|**（15 个 pass_caught drives 的第一条
  movement decision）：**median 2.292726 rad，max 3.127711 rad**。
- **低速大 heading 用例**：复算中 speed ≤0.5 m/s 且 `|theta_err|>1.0 rad` 的
  decisions 共 16 条（其中 5 条为 first movement），**align_active 全部为
  False**（16/16）。`align_active` 的谓词含 `speed > V_REVERSE`，所以这些低速
  first-movement 用例正是 align 律不生效的区间。

**解释边界**：这组聚类把问题指向 **pass_caught 的 entry/first-movement 处理 +
align 的 speed gate**，而不是弥散的 separation 漂移；但 all-arms 未跑（F4），
所以这只是机制假设，不是已归因结论。

### F4 — all-arms 违规：A″ assert 在 arm loop 内，STOP valid 但 not attributable

- 冻结 pilot test `s7b0c_pilot_6881_6883` 在 A″/C″ arm loop **内部**断言：
  `engine/src/s7b0c_probe.rs:2330`
  `assert!(!s.pair_infeasible, "A\"/C\" pair infeasible => STOP")`。
  seed 6881 A″ 在此 panic，**没有 continuation path**，因此：
  - **C″/B″/A1/A2/A3-alone 未跑**；
  - **forced lateral fixture（`s7b0c_forced_lateral_disturbance_levels`）未跑**
    （它是独立 test，runner 只调用 `s7b0c_pilot_6881_6883`）。
- `run_stage.sh pilot` 只跑该 test；runner exit **101**，在
  `build_raw.py`/`analyze_s7b0c.py` 之前退出（`runner-exit.txt`）。离线
  extraction/scoring 是 **partial-arm（A″ only）supplementary**，不是 runner
  自己的 analysis。
- 冻结 pilot test **没有 A″/C″ G3 assertion**；只有 B″ 的 negative-control G3
  assertion（`s7b0c_probe.rs:2354`）。
- 这违反 v15.1 §7.2 “run all arms regardless of early failures”。因此：
  **STOP 对 A″ 在 run-level 有效，但记录不是机制归因的 decision-grade 记录**；
  不能声称 C″/B″/ablations 的读数，也不能把 STOP 归因到单一机制。

### F5 — G8.5：no-separation reference path；0.60 缺 derivation

独立 counterfactual 复算（**不在 frozen pilot result artifacts 中**）给出三条
>0.60 drive 的 **no-separation reference path max |y|**：

| seed | drive | origin | no-sep ref max | actual `max_abs_y` | `end_shot_y` | 判读 |
|---|---:|---|---:|---:|---:|---|
| 6881 | 12 | pass_caught | **0.733** | 0.679343 | -0.027175 | intrinsic A3 braking arc；no-sep 比 actual 更差 |
| 6882 | 7 | pass_caught | **0.108** | 0.752993 | -0.010782 | separation-dominated |
| 6883 | 6 | pass_caught | **0.541** | 0.688427 | -0.083607 | mixed |

- 三条 drive 的 end-y 都很小（-0.027 / -0.011 / -0.084），说明终点 shot-y
  门（G8.1）看不到中段路径漂移；这正是 G8.5 的用途。
- 但 **`max_abs_y<=0.60` 没有 written derivation**：§4.2 只钉了
  0.59 pass / 0.61 fail，§13 把它标为 [P3] setting，没有算式或机制来源。
  6881 的 no-sep reference 本身就是 0.733 >0.60，意味着**即使关掉 S1** 该
  drive 也会 fail G8.5；因此不能把 6881 的 G8.5 fail 全部归因于 separation。
- **v16 要求**：新增 `no_sep_max_abs_y` 要求（无分离 reference path 的
  max |y| 自身必须被约束/报告），并给出 0.60 的 derivation；否则 G8.5 会把
  intrinsic path curvature 与 separation 混在一起。

### F6 — G8.4：joint 混算子，需要 per-layer attribution

- `|sep_push_y|` 最大 **0.216416**（seed 6882 drive 7 decision 1），而三条
  >0.60 drive 的 `carrier_y_aggregate_m` 分别是 **0.013113 / 0.042729 /
  0.055754**（范围 **0.013–0.056**）。
- 精确读数（seed 6882 drive 7 dec 1）：`sep_push_y = -0.216416`，
  `carrier_y_aggregate_m = 0.013113`，`carrier_y_net_m = 0.001992`。
- G8.4 的三个算子不同：carrier hard 用 **net applied S1
  `carrier_y_aggregate_m`**；joint 用 **total `|kin_dy| + |sep_push_y|`**。
  因此 joint fail **不能**被读成 carrier aggregate 违规，也不能把所有 joint
  fail 都归因到 S1 carrier authority。
- **v16 要求**：joint/carrier/guard 的读数按层归因（carrier net vs total
  separation vs kinematic），不要用一个联合数字代替层间结论。

## 2. Coordinator decision（2026-12-14）

1. **STOP 维持**；该记录**不是机制归因的 decision-grade 记录**（F4）。
2. **Bounded v16（一次 mechanism iteration）**：
   - **M1 two-phase align**：speed-independent（align 未完成前不加速；
     不再用 `speed > V_REVERSE` 让低速 first-movement 绕过 align）。
   - 重新推导 **K_i / max_abs_y / G3 / S1** 的 operator/threshold/fixtures。
   - **collection-first all-arms pilot**：A″/C″/B″/A1/A2/A3-alone + forced
     lateral fixture 全部先跑、先收集，再评估 STOP；不再在 A″ loop 内 assert。
   - **new windows / new IDs**；不复用 6881–6883 的 pilot 读数。
3. **如果 v16 失败**：按预同意 fallback 到 **S7b-protocol-only**，需
   **owner sign-off**；**不**做 S7a-only descope；**不**把 S7b 停车去“做 S6”。
4. **S6 仍是当前瓶颈**，阻塞 S8a/S8b/S9b/6.29；**S7b 是 6.29 的
   co-requisite**，不是可无限期停车的可选项。

## 3. RESULTS_TREE_SHA256 and record provenance

- **`RESULTS_TREE_SHA256` =
  `362a421f08bada736b8c504027d6ce163a8a55dea3725d86b4813b3cafee0553`**
  （17 files under `notes/probes/s7b0-v15-results/pilot/`）。
- **Recipe**：`sha256(concat(sorted(relative_path + "\0" + sha256(file) + "\n")))`；
  `relative_path` 相对于 `notes/probes/s7b0-v15-results/pilot/`；排除
  `.git`、`target`、`node_modules`；包含 `HASHES.txt`。该 serialization 与
  v12 `RESULTS_RECORD.md` 的 `RESULTS_TREE_SHA256` 相同。
- `HASHES.txt` 的 16 个 record-file hashes 已逐字节复验，**0 mismatches**；
  `PILOT_DECISION_SHA256=de3c525c6d007e2dfb46bf17ac9081fd403e17a30e5fba5e1a6ed1d54d830ba8`
  不变。本 errata 文件位于 `pilot/` 之外，因此**不改变**该 tree hash。
- Frozen v15.1 bytes 未改（`notes/s7b-prereg-v15.1.md` sha256 prefix
  `a6f93662…`）；无 gate/seed/candidate/probe/analyzer 改动；无新 seed run。
- **record-only branch/commit 是 local，未 push**：main worktree
  `/root/code/pitchcraft` 的 STOP record commit `cd374fa`
  （branch `p1-c1a/2026-12-05`）与 dedicated record branch
  `s7b-pilot-record/2026-12-14` @ `979c588` 均未 push；本 errata 的
  docs-only commit 同样 local/unpushed。

## 4. Historical-record disposition

- `notes/s7b0c-pilot-stopped.md` 的 bytes 保留为历史记录；本 errata 取代其
  §1/§2 中关于 S1 的 “16 real hard pairs / material unabsorbed residual”
  表述，以及把 per-seed G3 `p10=0.161` 当作 pilot gate 的表述。
- `notes/probes/s7b0-v15-results/pilot/PILOT_DECISION.md`、`analysis.json` 与
  `HASHES.txt` 的 bytes 保留（frozen evidence，由 `RESULTS_TREE_SHA256` 覆盖）；
  本 errata 同样取代 `PILOT_DECISION.md` §3 S1 row 的
  “16 pair_infeasible ... material unabsorbed residuals” 与 per-seed G3 gate
  解读；不改写 evidence bytes，以免破坏 results tree。
- `tasks.md` 6.38 增加本 errata 的指针与纠正后的计数；**6.38 保持不勾选**。
- 除 `notes/s7b0c-pilot-stopped-errata.md` 与 `tasks.md` 6.38 外，本 docs-only
  change 不改任何文件；尤其不改 `notes/probes/s7b0-v15-results/pilot/`、
  不改 engine、不跑 seed、不 push。
