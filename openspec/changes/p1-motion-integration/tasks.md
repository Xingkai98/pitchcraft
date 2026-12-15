# Tasks: 引擎统一运动执行层（C1 运动学，#170）

> **设计批准前不写实现**（#170 硬要求）。批准 = 用户在 #170 评论「design 批准」或 PR approve；
> 批准链接写回 `design.md` 顶部。

## 1. 提案与设计（当前阶段）

- [x] 1.1 `proposal.md` / `design.md` / `specs/{match-engine,event-stream-protocol,pitch-viewer}/spec.md` / `tasks.md`
- [x] 1.2 `openspec validate p1-motion-integration --strict` → valid
- [x] 1.3 gpt-6.1-sol 零上下文审阅：**Round 10 = 0 High，可批准**（Round 1–9 + post-grill 见 `notes/review-gpt61-2026-11-21.md`；早期 Round 1–6 见 `design.md` D2.2/D2.3/D5.1/D5.4/D6/D8/D9）
- [x] 1.4 用户 **2026-11-23 正式批准 design**（会话；记录写回 `design.md` D12；#170 记录
  https://github.com/Xingkai98/pitchcraft/issues/170#issuecomment-7097790156）
- [x] 1.5 拍板 design D11 的 6 个决策（2026-11-21，全部按推荐；见 `design.md` D11）
- [x] 1.6 正式 spec delta 在**设计批准前**补全（H4）：`event-stream-protocol` 3 MODIFIED + 8 ADDED、`match-engine` 4 MODIFIED + 16 ADDED、`pitch-viewer` 3 MODIFIED + 4 ADDED；全部 MODIFIED 复制主 spec 全部 scenario
- [x] 1.7 归档合并自检：scenario 集合包含检查（D8.1）；`validate --strict` 只作门槛，不作语义批准
- [x] 1.8 M/L 修复：M1 成本预算（D7.5）、M2 运动学数值（D4.2）、M3 单步算法（D4.4）、M4 快照（D2.4）、M5 数据依赖（D7.4）、M6 fill 域（D5.3）、L1 措辞、L2 golden/研究门（D7.3）
- [x] 1.9 Round 2 修复：权威调度与 Trace C（R2-H1）、零位移状态首锚点（R2-H2）、参与者进入 movers + 真实 T/精确到达/finalize 连续（R2-H5）、turnsPerPlayer/等效性盲测/7 真实簇（R2-H6）、总向量预算 A_MAX + 米制边界（R2-N1）、M2 体积上界、M3 save 否决分母、L1/L2 转述（**M1 旧流选择后来被 G3-Q7 改为删除旧流**）
- [ ] 1.10 Phase 0/实现时收紧非阻塞残余：Round 6 的 M1/M2/M3/L1（1.7 对账表、重试成功夹具、RNG 守卫对象、P_eff 摘要）+ Round 9 的 M1/L1（`save_t=1.43→P_save=1.5` 同刻 decision、viewer 段内采样断言）；不阻塞 design 批准
  - 2026-12-05 Phase 0 收尾：**未做**（Phase 0 行为零变化，只允许 notes/tasks；这些需要 engine 测试/spec/viewer 改动）。逐条处置建议见 `notes/phase0-closeout.md` §4：R6-M1 随 C1a 调度器接线修；R6-M2/R6-M3 转 C1b `CommittedPlan` 测试；R6-L1 与 C1a 代码同批改 `P_eff` 措辞；R9-M1 与 6.20 同批；R9-L1 在 C1a 视觉门前补 viewer 段内采样断言。

## 2. Phase 0：前置（design 批准后先做）

> **落地粒度（G3-Q6）**：Phase 0 的每块（角球重锚 / 夹具 / 基线与预注册 / `ok_step`）
> SHALL 拆成**独立 PR**，每个 PR **行为零变化**并对照 main v11 验证；改门的 PR 单独列证据。
> 便于区分「门变严/重锚」与「运动导致破带」。

- [x] 2.1 角球带处置：按 D11 #4 **重锚到真实 ~10.27**，保留单场 max 护栏（不得删红门、不得降级为报告项）；证据落盘 `notes/`
- [x] 2.2 p53/p31/p6/p32 改为「显式构造场景 + 条件断言 + 多 seed 置信范围」夹具；保留契约
- [x] 2.1b **规范同步**（Phase 0-B 审阅 P0B-H1）：`specs/match-engine/spec.md` 补两条 MODIFIED——「射门与抢断的体量带」单场角球上界 `≤26`、「涌现频率带的经验体量守卫」角球派生带 `[6.68,13.86]`；`openspec validate --strict` 通过
- [x] 2.3 **权威 L1 基线**（H6）：在 main 同配置跑 200 场，落盘 `notes/l1-baseline-main.json`（`source_commit` + `engineFingerprint` + seed 列表 + 每条带读数 + 红清单）；历史「4 红」只作对照，不作权威
- [x] 2.4 预注册指标：条件 `turn120` **按 `conditional['0.5'].turnsPerPlayer`（Change 0 原口径：24s/121 帧，`turns/nPlayers`，不除窗长）**；另报 `turnsPerEffectivePair`（0.0000934 口径，不混用）；`staticFrac`、速度分位、加速度尾部、路径效率/回环率、低速转向、残余漂移、ballStatic（viewer 链 caveat）
  - 落地（2026-12-05）：`notes/preregistered-metrics.md` §1–§10（逐指标口径/阈值/存储合同）；v11 读数引 `notes/motion-census-v11.md` §3，真实锚标「Change 0，本仓不可自证」。未落盘的 v11 分母（路径效率/回环、低速转向、jitterRatio、残余漂移、beat-endpoint 加速度）在 §5–§8 标「未测/待补」。
- [x] 2.5 保存改动前 ratchet：`node tools/ratchet.mjs save .../notes/ratchet-before.json`
  - 落地（2026-12-05）：exit 0，墙钟 77.66 s；`notes/ratchet-before.json` 22 项指标；provenance `commit=8dc5057 wasm=caf97f03 lib=cde28b68 realGames=2 node=v22.23.5`。全表见 `notes/phase0-closeout.md` §0.3。
- [x] 2.6 重扫 `realism.rs:453` 的 `ok_step` 假绿分支，改成从 `BEAT_DT` / `DECISION_DT` 字面量推导
  - 落地（2026-11-23）：v11 还没有 `BEAT_DT` 常量，用 test-local `BEAT_INTERVAL_S=0.5`（单一锚）+ 精确 1×/2× 集合；C1 拆分常量时把该值同步到 `BEAT_DT`。定向变异（恒真）已证红
- [x] 2.7 **基线数据前置**（M5）：确认 Metrica 2 场 + SkillCorner 20 场的授权位置/文件身份/离线可用；缺数据则停在 Phase 0（D7.4）
  - 落地（2026-12-05/06）：`notes/baseline-data.md`。Metrica 2 场**已离线可用**（6 CSV 逐文件字节/sha256；转换产物 2 场 sha256 与重跑 `/tmp` 逐位相同）。SkillCorner **20/20 场完整并已落盘**于 `.scratch/tracking-data/skillcorner/tracking`，合计 **1,823,448,331 B**，逐场按 LFS 指针 **size+sha256** 校验；摘要 `/tmp/skillcorner-download-summary.json`（`n=20`、`failed=[]`、`bad=[]`）。`.scratch` 仍 gitignored；若清理/迁移导致丢失，按同一 fetch 命令重下并重新校验。
  - 完整重基线链路验证（2026-12-05）：转换 **20/20、0 失败，161.9 s，439,437 帧 / 425.0 MB**；`benchmark-baseline.mjs` **47.6 s**，产物 106,457 B；与入库基线 2,539 叶中 **2,537 逐位相同**，仅 wasm/source 指纹因当前 worktree S0/S1 改动不同，引擎指标零差异；把两字段恢复后逐字节一致。证据 `/tmp/{skillcorner-convert-timing,baseline-v11-regen,baseline-compare}.json`、`/tmp/baseline-compare-table.txt`；**S8b 可完整重生成，数据链路无阻塞**（详见 `notes/baseline-data.md` §2.5）。
- [ ] 2.8 **测试成本实测**（M1）：用 v11 同配置测 debug/release、p124、L1、spacing-sweep、5min/90min viewer（加载/seek/帧耗时、JSON 字节、峰值内存），替换 D7.5 的「估算」列
  - 第一刀（2026-11-23）：v11 分母已落盘 `notes/phase0-perf-smoke.md`（L1/release/realism、5min/90min viewer、JSON、RSS）；p124、spacing-sweep、C1「5×+规划」待后续
  - 第二刀（2026-12-05）：debug 默认套件 **exit 0，362 passed / 0 failed / 21 ignored，墙钟 3751.64 s（62 m 31.64 s，超过 30 min 后跑完、未杀进程）**；viewer/tools 单测基线 401 pass / 537 pass。**仍缺** p124 debug 30 seed 产物门（`--ignored p124_canary`）、spacing-sweep、C1 活体 5×+规划、Canvas 光栅帧耗时 ⇒ **不整项勾选**。逐 binary 读数见 `notes/phase0-closeout.md` §0.4/§1.2。
- [x] 2.9 **盲测/旧红预注册**（R3-M3/R5-M2）：冻结 source×seed 配对矩阵、裁判/重复窗处理、多向聚类 bootstrap、证据等级 A/B/C、扩样上限 140 clip、7 真实簇下限；在候选调参前冻结每个已有红的逐指标非恶化边界（来源=base 逐 seed 分布不确定度/预注册扰动块/领域容忍，见 D9.3）；**存储合同=JSON 0–1 比例/粒度 0.001、展示 0.1pp、向恶化侧 ceiling 到 0.001**；计数类每场次数/0.1
  - 已完成（2026-12-05）：`notes/preregistered-metrics.md` §11–§13 已冻结**来源规则**（`boundary=max(①,③)`、②验证①、单向非恶化、ceiling 合同）、§12 已冻结**盲测协议**（δ=0.15、CI 完全落入 [0.35,0.65]、7 真实簇、140 clip 上限、≥5 裁判、多向聚类 bootstrap、证据等级 A/B/C、无结论≠通过）、§10 存储合同；具体 match 分配见 §12。
  - **L1 seed 口径已由 owner 于 2026-12-05 裁决**：**401–600 为门**；**201–320 为 L1 留出**（不参与调参）；**321–440 保留给盲测 engine seed**。`design.md` D9.1 已同步修订并记录日期/理由；`preregistered-metrics.md` §12/§13 已同步。
  - 完成（2026-12-05）：`notes/l1-baseline-main.json` 只有聚合读数/`raw_dump`，**无逐 seed 向量**；owner 授权**仅改测试输出**后，在 `engine/tests/realism.rs` 增加逐 seed `println!`（未改断言/RNG/模拟参数），补跑 L1（exit 101，3 passed / 2 failed / 1320.32 s；S3/H2 红、T9/T10 绿）与 L3（exit 101，L3-2 红；L3-3 聚合 0.0597）。逐 seed 数据 `notes/l1-seed-metrics-2026-12-05.json`；边界/算法/红清单见 `notes/preregistered-metrics.md` §11.3 与 `notes/l1-non-degradation-boundaries.json`（10 条既有红全部落盘）。
- [ ] 2.10 **前视规划 smoke**（R4-M1；**归属 C1b 前置**；owner 2026-12-05 批准，见 `design.md` D12/D13）：1 seed 专测规划次数/平均与最大视野/候选拒绝与重试/缓存内存/执行复用率/计划段测试时长；超预算只优化或停止设计，不得回退「先写锚点再推位置」
  - 2026-12-05 **owner 已批准：归 C1b 前置**（C1a 按 D1.3 不建全状态 `CommittedPlan`，规划/拒绝/缓存/复用率在 C1a 不存在；Phase 0 无对象可测）。预算表与理由见 `notes/phase0-closeout.md` §2；C1b 首个 smoke 必须逐项实测。
- [x] 2.11 **移植 motion-census**（G1-Q4）：从 `p155-measurement-instrument/2026-11-19` 移植 `tools/visual-review/motion-census.mjs`；引擎侧过滤 `action:"highlight"`；在 v11 上复算并与 Change 0 对齐（不一致则停止说明，不静默换锚）；补口径守护测试
- [x] 2.12 **L1 带分类审计**（G3-Q9）：把每条带分为真实拟合/护栏/过时，落盘 `notes/l1-bands.md`；护栏按方向判、过时重标/退役但不删塌缩守卫；候选调参前冻结
- [ ] 2.13 **性能门**（G2-Q5；**归属 C1a S8b**；owner 2026-12-05 批准，见 `design.md` D12/D13）：C1a S8b 1 seed release+wasm 实测「活体 5×+规划」；硬门 L1 ≤2× v11、wasm 90min simulate ≤10s；超预算只允许保真度不变的优化，不达标停在 C1a
  - 第一刀（2026-11-23）：v11 分母（L1 11m11s、wasm 90min simulate 0.909s、viewer 加载/seek/RSS）已落盘 `notes/phase0-perf-smoke.md`；C1 的「5×+规划」须待 C1a，Phase 0 不提前判
  - 2026-12-05 **owner 已批准：移到 C1a S8b 执行**（规划属 C1b、运动子步属 C1a，Phase 0 无「活体 5×+规划」可测）。硬门与 v11 分母换算见 `notes/phase0-closeout.md` §3（L1 ≤1341.9 s、wasm 90min simulate ≤10 s）；不达标停在 C1a、只允许保真度不变优化。

## 3. 运动执行层（C1a → 视觉门/Go-No-Go → C1b）

> **C1a（先做）**：运动核心 + live scheduler + 参与者确定性前视终点，**不建全状态
> `CommittedPlan` 缓存**。C1a 通过视觉门后才做 C1b（D1.3）。

### C1a（先做）

- [ ] 3.1 新建 `engine/src/motion.rs`：`MotionState { pos_m, vel_mps, heading, mode }`
- [ ] 3.2 实现 `dv/dt = A0(1−v/S0)`、`|ω| ≤ a_lat/max(v,1)`、制动曲线/到达半径；按 D4.2 v1 常量钉死 `S0=9.8`、`a_brake=6.4`、`V_EPS=1e-3`、`MAX_TURN_RATE=4.0`，补 `S0≥V_MAX` 不变量与低速大转向裁剪有界单测；`A_MAX` 预算优先、裁剪率仅报告
- [ ] 3.3 删除「dead-zone 整拍冻结」；保留到达半径；速度/位置内部米制
- [ ] 3.4 确定性单步算法按 D4.4：期望速度 → 反向/制动（不转向）→ 朝向 → 速度指令 → **运动预算** → 位置（`pos += vel·dt`）→ 三层分离 → **总向量预算**；从最终 `vel` 恢复 speed/heading；子步零 RNG
- [ ] 3.5 三层分离（目标/预测/投影）；所有修正计入 `|Δv_total| ≤ A_MAX·SIM_DT`；边界清零后重做总预算；不可行置 `constraint_infeasible`（不静默推端点）
- [ ] 3.6 权威调度按 D2.2：上段终态 → finalize/事件 → decision → snapshot → 积分/缓存 → 发下一段 beat；段边界/`beat.dt` 按 D2.3
- [ ] 3.7 统一 carrier / 无球 / 高亮参与者 / 门将 / 重开走位 / 同队分离；**参与者进入 movers（action=highlight）**，事件锚点 = 连续积分（含分离）到 t_end 的位置（D5.4）
- [ ] 3.8 所有 `*_TICKS` 重新挂到 decision 拍；核 17 个换域常量（#170 清单 + v11 现状）
- [ ] 3.9 `p16` / `p124` 观测快照按 D2.4：边界状态（事件/decision 后），同 t 对 `beat.from`，不是窗口末态
- [ ] 3.10 新状态首段强制发 `main`/`ball`（状态键：球权/carrier id/controlled↔loose/mode/重开/save-caught），零位移也发（D5.1）
- [ ] 3.11 `reachable()` 用真实 T（整步 + 部分步，不用 ceil）；参与者用 `PRECISION_ARRIVE_RADIUS_M`；finalize 取连续积分结果（D5.4）；事件锚点（真实 `t_end`）与 finalize 网格端点之差 ≤ `max(REACH_TOL_M, v_end·dt_rem)`（`dt_rem∈[0,SIM_DT)`，采样网格允许项，不是投影；不放松 reachable 的真实 T 判据）
- [ ] 3.12 save 几何否决只在固定球路内：不改 off-target；三分母（全部 shot / 原 save / 尝试修复的 save）+ 逐 seed + ≤2% 原 save + L1 非恶化门（D5.4/D9.1）
- [ ] 3.14 四态驱动状态机（R3-H2）：`controlled`/`loose`/`highlight`/`restart`；高亮开始事件=首锚点、禁 main/ball；高亮结束后首个 controlled/loose 段强制 main/ball（D5.1）
- [ ] 3.18 扑救/到达语义（G2-Q2/Q4）：saved shot 调度 `t_end=save_t`、扑救点写 `save_x/save_y`、状态在 `P_end` 提交；`x2/y2` 仅 L2 门线投影；settle/impact 判据；save 否决只对原 save、三分母/≤2% 原 save；`save_t` 与 `P_end` 网格端点的对账容差 = `max(REACH_TOL_M, v_end·dt_rem)`（采样网格允许项，不是投影）
- [ ] 3.21 分离预算（G2-Q3）：先 A——预测视野 ≥0.75s（或到最近接近时间），投影触发预注册 20 seed 0 次、触发即停；B 作预注册应急（每 0.1s ≤2.2m + `separation_push`），不得静默放宽 A0/a_lat
- [ ] 3.22 save_t/P_end（R8-H1/R9-H1）：saved shot 调度 `t_end=save_t`；save_t 精确锚点；P_end=ceil(t_end/SIM_DT)·SIM_DT；save_t→P_end 门将零速保持在 save_x/save_y、球停扑救点、不发事件/decision；P_end 提交 save-caught/transition；`x2/y2` 仅 L2 投影、不产生第二终点；save_t 不切 beat 段

### 视觉门 + Go/No-Go（C1a 后）

- [ ] 3.19 **视觉门**（G3-Q4）：1 seed × 5min 回放 + trajectory/contact-sheet（开放/转换/长传/禁区/松散球/死球）→ 用户先看
- [ ] 3.20 **Go/No-Go**（G3-Q10）：用户看 5min 回放 + 24 窗指标 + L1 非恶化；No-Go = 停止、分支留档；触发条件在此点汇总由用户判；**硬前置（2026-12-12）**：官方 401–600 F2 ∈ [16,30] 且 T8 方向不红（tasks 6.29），未绿不得 Go。

### C1b（视觉门通过后）

- [ ] 3.13 事件提交协议（R3-H5）：候选只定意图 → 含分离的 22 人前视规划到 t_end（`PLAN_HORIZON`）→ 验证 → 原子提交事件+计划 → 执行核对；偏差置 `plan_divergence`，提交后不改已承诺锚点
- [ ] 3.15 唯一权威执行规则（R4-H1）：`CommittedPlan` 覆盖 `[t_c, P_eff=min(P_end,dur)]`，逐边界状态/decision/事件/RNG checkpoints；覆盖内只消费缓存、不调 `decision()`/不掷骰；逐边界核对；`P_eff` 用 `cp_end` 原子交还 live；偏差 `plan_divergence`
- [ ] 3.16 follow-on 计划链（R4-H1）：新高亮从 `P_eff` 起无重叠；`t<P_eff` 必须合并或拒绝；`MAX_PLAN_CHAIN=3` / `PLAN_CHAIN_MAX_S=30s` 超限 `highlight_infeasible`
- [ ] 3.17 交接边界（R5-H1）：A 边界事件/decision 一次 → B 同迭代接管首段（`start_marker`）→ C snapshot → D 缓存/live 推进；`P_end` decision 归 live、`cp_end` 在其前；`P_eff=min(P_end,dur)` 终场短 dt/无未来 decision；`plan_divergence` 三路核对（状态/事件账本/RNG）

## 4. 协议与 spec delta（实现）

- [x] 4.1 `event-stream-protocol`：beat 段合同、`dt`、稀疏 main/ball、新状态首段、重开准备期（设计阶段已写 delta）
- [x] 4.2 `match-engine`：L2 段边界/速度带、mover 位移、dead-zone、tackle/save 高亮、单步算法、总预算、可达性（设计阶段已写 delta）
- [x] 4.3 `pitch-viewer`：`beatSeconds`/`tackleSeconds`/`highlightSeconds`、参与者用 mover、只插值同一轨迹、T1/Catmull 默认关、缺 `dt` 报错（设计阶段已写 delta）
- [x] 4.4 MODIFIED requirements 复制主 spec 的全部 scenario（D8 清单已核对）
- [ ] 4.5 `MODEL_VERSION 11→12`；新建 `engine/tests/golden-v12/`；`golden_dir()` 加 `12 => "tests/golden-v12"`；`ACCEPT_GOLDEN=1` 重基线（已提交的树、干净工作树）
- [ ] 4.6 协议字段：第一阶段只发端点；`beat.dt` 为段长时序字段；若加 `vx/vy/heading`，bump 协议版本并补测试
- [ ] 4.7 填拍域 `FILL_FLIGHT_S=0.95×BEAT_DT`；速度带守卫（dist/FILL 不在 [10,25) 则不填）；finalize = 第一个 ≥ t_end 的 0.1s 网格步
- [ ] 4.8 终场末段 `dt = dur − t_last`（0<dt≤0.2，且 `t+dt≤dur`）；死球 gap 约束相邻已发 beat（允许空/movers-only）；链式 finalize **只保留一个终态 beat；finalize 非 beat 事件全保留**
- [ ] 4.9 旧流：**删除 v11 兼容路径**（G3-Q7 拍板）——缺 `dt` 直接报错；删除 `legacyBeatSeconds`、旧五段式兼容、旧序 tackle 回溯分支；若有仓外消费者再回退 B
- [ ] 4.10 扑救协议（G2-Q4）：`result=saved` 的 shot 增加 `save_x/save_y/save_t`；finalize 在 `save_t`；`x2/y2` 仍门线；L2 saved x2 语义不变；**S6 只加字段，不 bump；MODEL_VERSION 11→12 与 golden-v12 归 S8b（2026-12-12 裁决）**；S6 STOPPED 见 6.30 与 `notes/s6-save-stopped.md`

## 5. Viewer

- [ ] 5.1 `viewer/config.js`：`tickSeconds` → `beatSeconds=0.2` / `tackleSeconds=0.5` / `highlightSeconds=0.5`（删除旧键；**不保留 `legacyBeatSeconds`**，G3-Q7）
- [ ] 5.2 `interpretation.js:186/192/219/304/350` 逐点按 D6.1 归属切换；`game.js` 显式 `interpolation.smooth=false` / `textureAmpM=0`（不靠 0.5s 门槛）
- [ ] 5.3 稀疏 main/ball：`buildTimeline` 不补锚点、插值保持；`currentCarrier()` 向后扫描 + 失效事件停止（D6.2）
- [ ] 5.4 seek 重建：球用高亮锚点/`main`/`ball`，参与者用 mover；事件终点续接；**缺 `dt` 直接报错，删除 `legacyBeatSeconds` 与旧流回退**（G3-Q7）
- [ ] 5.5 缓存版本号 bump（`index.html` + app.js import specifier）
- [ ] 5.6 tackle 0.5s 跨 3 段的 viewer 断言（D6.1 时间线）
- [ ] 5.7 **参与者用 mover 端点**渲染（不合成事件直线）；事件锚点只作 `t_end` 对账；删除 `highlight_frozen_segs` 的显示线用途
- [ ] 5.8 内部间距 vs 显示间距两路断言：`st.pos` == mover 端点；viewer 插值后 `player_overlap` findings = 0
- [ ] 5.9 新状态首锚点的 seek 属性测试（save-caught 零速持球 / 原地拾取 / 新 loose 球静止）
- [ ] 5.10 `事件演绎遵循剧本` 迁移（R3-H5/G3-Q7）：人物用 `movers`、事件锚点只驱动球；**删除旧流五段式兼容**（缺 `dt` 报错）；6 个原 scenario 全覆盖
- [ ] 5.11 同步测试迁移（G2-Q8）：`interpretation.test.js` 改为 `beatSeconds↔BEAT_DT` / `tackleSeconds↔DECISION_DT`；新流停发事件派生球员锚点
- [ ] 5.12 `derive-audit-features` 改读 `beat.dt`（不再用 `tickSeconds` 铺 beat 时长）；补一条守卫测试
- [ ] 5.13 扑救演绎（R8-H1）：saved shot 用 save_t/save_x/save_y；save_t→P_end 保持；不把 x2/y2 门线当球终点、不闪回门线

## 6. 验证

- [ ] 6.1 `cargo test` 默认套件：迁移/重钉受影响的 golden、L2、p53/p31/p6/p32、p16/p124/p17b
- [ ] 6.2 `realism --ignored` L1 200 场：与 Phase 0 的权威基线逐条对照；**已有真实机制红**过预注册非恶化门；**新增破带失败**；角球带按 2.1 重锚；不得放宽真实带；不强迫修所有旧红
- [ ] 6.3 `ratchet diff`：无退化（有退化 exit 1；缺数据 exit 2）
- [ ] 6.4 `spacing-sweep`：player_overlap findings = 0；确定性/无 snap
- [ ] 6.5 `benchmark-baseline.json` 重生成；`engineFingerprint` 覆盖 `lib.rs` + `motion.rs` + wasm；哨兵绿
- [ ] 6.6 条件指标：`motion-census` frozen 24 窗（公开回归集），`turn120` **按 `conditional['0.5'].turnsPerPlayer`（24s/121 帧，不除窗长）**、另报 `turnsPerEffectivePair`；`staticFrac`、速度谱、加速度尾部、路径效率/回环、低速转向、残余漂移
- [ ] 6.7 视觉：trajectory + contact-sheet（开放/转换/长传/禁区/松散球/死球）
- [ ] 6.8 用户尺度：`viewer-match` seed42/5min + 90min 聚合
- [ ] 6.9 验收决策表（D9.1）：调参 seed 1–160 / 留出 321–440；真实 Metrica 1/1、SkillCorner 14/6；cluster bootstrap；最小有意义改善与不退化边界逐条
- [ ] 6.10 盲测：预注册等价边 **δ=0.15**；通过 = 95% CI **完全落入 [0.35,0.65]**；CI 完全在 0.5 任一侧且超界（含完全低于 0.5）= 失败；其他 = 无结论；**真实独立源只有 7 簇**，按 source match × seed/window 多向聚类，不承诺 72 独立真实源
- [ ] 6.11 独立审阅闭环：High 收敛到 0
- [ ] 6.12 save 否决统计：三分母（全部 shot / 原 save / 尝试修复的 save）+ 逐 seed + ≤2% 原 save + L1 射门结果非恶化
- [ ] 6.13 总向量预算：子步 `|Δv_total| ≤ A_MAX·SIM_DT` 的数值例与属性测试；米制边界 `[0,105]×[0,68]`
- [ ] 6.14 微位移/体积（G2-Q10）：`ε_move=1e-3 m/段`；`movers/beat` 报告量；核对 JSON 正常 ≤3×、密集 ≤5×
- [ ] 6.15 高亮期零事件决策（G2-Q6）：单测证明高亮内不评估机会/不掷事件 RNG；`plan_divergence` 状态核对标注为接线守卫
- [ ] 6.16 观察层 frozen 标签（G1-Q3）：`observe_state.frozen` 保留为活跃高亮参与者标签；p16 改断言（非空/仅高亮拍/少数拍），删「位置冻结」语义
- [ ] 6.17 旧流删除验收（G3-Q7）：缺 `dt` 报错；`legacyBeatSeconds`/旧五段式/旧序 tackle 回溯分支均为 0 引用；若发现仓外消费者再回退 B
- [ ] 6.18 加速度尾部（G3-Q8）：从**已发射 beat 端点**算主口径 + 内部子步对照口径；内部 p99 仅作构造不变量，不冒充现实指标
- [ ] 6.19 修复/拒绝率（G3-Q1）：逐事件类型/逐 seed 统计修复率与 `highlight_infeasible` 率，各 ≤5%；超预算停止定位
- [ ] 6.20 非网格 save_t（R8-H1/R9-H1）：save_t=1.03、P_end=1.1；1.03 扑救锚点、1.03–1.1 零速保持、1.1 状态提交；门线投影 1.08 **不产生额外边界**；`x2/y2` 仅 L2 投影（守护测试）；viewer 球/门将不闪回门线。**S6 STOPPED（2026-12-12）**：见 6.30 与 `notes/s6-save-stopped.md`；未 commit。
- [ ] 6.21 **p17b A2「同拍收束（零时长争抢）」口径 S8b 重标**（C1a S3c Stage-2 发现，2026-12-08）：全状态 10 Hz 连续积分 + 连续追逐后，零时长争抢从多数类降为稀有类；S3c 流上**无 seed/window 覆盖**旧判别基础。证据：`engine/tests/p17b_diagnosis_report.rs` 的 ignored 扫描 `s3c_scan_zero_duration_contest_windows`（逐 seed 争抢时长直方图 + invisible 计数；seed 1..=120）。受影响的两条默认测试已 `#[ignore]` 并注明原因：`instant_contest_uses_the_contest_duration_not_the_possession_duration`（旧前提「零时长占多数」）与 `instant_contest_covers_only_the_episode_closing_share_of_a2`（旧前提「零时长为最大单一类」）。S8b 按新分布重写 A2 口径解释（含 P17A 对照），并决定两条测试的替代判据；**不得**只把数值阈值放宽。
- [ ] 6.22 **p16 门球放大器占比 S8b 重标**（C1a S3c Stage-2 发现，2026-12-08/09）：全状态 10 Hz + D2.2 计数边界 + W=0.85 后，`goal_kick_amplifier_matches_the_pinned_share` 实测门球占重开比例 **0.268**，偏离记录带 `0.352±0.05`。该测试已 `#[ignore]`（“S3c 行为窗口，S8b 重标”，门/带不改；注释见 `engine/tests/p16_spatial_features.rs`）。S8b 用 C1a 最终流重算 100-seed 分布，复核 design §2.2 的放大器结论后更新常量/文档并恢复默认门；**不得**只放宽 ±0.05。
- [ ] 6.23 **W=0.85 waiver 与新独立窗确认（owner 批准；不改预注册）**：预注册网格 `{0.60,0.75}`；Stage-2 D2.2 计数边界改流后 601–800 因 seed670（墙钉住，缺口 0.0095m）红，**owner 见 seed670 后批准 W=0.85 waiver（超出网格）**。正式门 = **0/200 + 子步 min margin>0**；≤5cm 为**未签收软目标**，W 未降低该场次（601–800 1→2/200，含非 wall seed792；如实披露）。冻结后的新窗 **1001–1200 = 0/200，min 0.0380m**（该窗在 V5 出现 accepted=1 后按 post-hoc cap 0→1 记录、**不再计作独立确认窗**；a2 accepted=0、cap 回 0，但仍按**已用窗**记录，**不得用于调参**；若红须停，不再升 W）。完整时间线/读数见 `notes/s3c-stage2-recalibration.md` §1.3 与 `notes/c1a-slice-streams.json` 的 `s3c.guards.projection_gate`。测试：`s3b_actual_10hz_projection_zero_over_official_1001_1200`。
- [ ] 6.24 **p31 上限门测量窗口（单独 owner 确认，不与 6.23 打包）**：`p31_meaningful_action_resets_counter` 的上限断言由**全局墙钟 max_seen** 收窄为**护栏有作用对象的 carrier 窗口 max_open**；门值（38 = 三档 14 + 12s）与三档值不变，全局 max_seen 仅报告。理由：S3c 连续追逐 + 硬 2.2m 分离使无持球段可远超 12s，护栏在这些段无持球者可施压。读数：全局 max_seen 65（Stage-1 旧计数）/50（Stage-2a）/253（最终流）→ 旧判据必红；max_open 25/24 → 新判据绿；p31 21/21。owner 确认（经 coordinator 转达，2026-12-09）。详见 `notes/s3c-stage2-recalibration.md` §1.4。
- [x] 6.25 **tackle 事件端点间距门移交 S5b.2（不得静默删）**：`engine/src/lib.rs` 的 `tackle_stream_participants_not_overlapping` 在 S4 最终流上红（seed1 subject/carrier 端点间距 **0.0194m < 0.027m**）；独立构建的 base S4 同样红 ⇒ 属 S4 事件端点几何（tackle 0.5s 直接位移回放），不是 S4.1 引入。S5b-a 收窄后 tackle repair 回退 HEAD，该测试恢复 `#[ignore = ...]`；**0.027m 判据与测试本体不得删除/放宽**。**S5b.2 已按可达性/修复机制恢复该门并去掉 ignore（测试本体/判据不变，种子 1–29；实现树 release 绿）。** 证据与读数见 `notes/s4.1-predictive-separation-prereg.md` §7.9/§7.10 与 `notes/s5b2-verification.md`。
- [ ] 6.26 **S5b-a2 行为切片（2026-12-11）**：范围 = **lookahead 与 S4.1G 对齐（B1 决策门）+ pass 可达性修复/拒绝 + restart 回退 HEAD + shot check-only（B5）+ 出界 pass check 前移（B6）**；tackle repair/0.027/接触点交点移交 S5b.2（不实现、不宣称）。验收：A 五窗 0/200 + 子步 min > -1e-9（物理门 d ≥ 2.2m；digest/seed/accepted 见 `notes/s5b-a-stream-digests.md` §1）、**pass-only** rate 门（分母=pass；逐 seed；shot/restart report-only；tackle 0）、p53、端点门（0.027 仍 ignore）、p31/l2、S3C 8/8。**601 cap 0→2** 为 **post-hoc 重登记**（a2 改流后出现两个真实前置调整；同 note §1，不得静默升）；**1001–1200 a2 accepted=0 ⇒ cap=0**（V5 的 0→1 被取代，不是升高；accepted>0 会红并须重新预注册）。**shot repair 延至 S6**（S6 brief §6.13）。
- [x] 6.27 **S5b.2 预注册（tackle 计划时长/接触交点/端点间距；v3 冻结 2026-12-11）**：
  - **预注册文件（冻结）**：`notes/s5b2-tackle-prereg.md`（v3，0 待裁决；外部探针日志
    `/tmp/s5b2_probe_ext_*.log` 本仓内不可自证，最终以实现树重测为准）。
  - **范围（已实现）**：主计划在 `T' ∈ {0.5,…,1.2}s`（0.1 网格）与 scheme
    `0R/0/1/2/3` × 固定 `d=[1.2,1.6,2.0,2.4,2.8,3.2,3.4,4.0,4.4,4.8]m` 间按
    `T'` 升序 → scheme 序 → `d` 升序选首个全通过；接触点 = 双方 actual-heading
    可达集交点（`u∈[0,1]`，禁外推），写事件 `x2/y2`/`outcome.contact`；
    `subject_end/carrier_end` = `live_lookahead` 端点；事件 `duration = T'`。
    准入 = actual-heading 目标可达 + `written_endpoints_ok` + `tackle_anchor_gap ≥0.029`
    + `v_end ≤ mode_cap+1e-9`；主计划失败 → MoveEnd → Infeasible（回滚入口快照、
    不发射）；规划零 RNG。恢复 0.027 门（去 ignore，**判据不动**）。
  - **预注册判据**：P1 主计划可行率 `P/C ≥95%`（success/fail 逐类型 200-seed 合计）；
    P2 `F/C ≤5%`（`F=attempts` 含 Infeasible，`F=M+R`，`E=0`）；覆盖
    `C_success,C_fail ≥200`、`C_fail>0` 的 seed ≥100；端点间距 ≥0.029（JSON 4 位后
    ≥0.027）；A 五窗/S3C digest 重锚（post-hoc 单列）。
  - **必须披露（不得隐去）**：V5 实验候选的 tackle settle 修复覆盖 **99.8%** 与
    tackle-inclusive 总修复率 **5.55%** 的发现；二者**本仓内不可自证**（V5 审阅记录/
    会话读数，未落盘）。S5b.2 用 `X/P`（主计划 `T'>0.5`）与 `Y/P`（主计划端点外移）
    report-only 重新披露，不把它们塞回 fallback 分母。
  - **实现/读数（2026-12-11，实现树重测）**：success `C=4411 P=4364 F=47
    P1=0.9893 P2=0.0107`；fail `C=3768 P=3716 F=52 P1=0.9862 P2=0.0138`；
    all `C=8179 P=8080 F=99 P1=0.9879 P2=0.0121`；`M=0 R=F E=0`；已发射 8080 条
    tackle 最小 `tackle_anchor_gap=0.029000`；0.027 门去 ignore 后绿。逐 seed 停查仅
    seed 531 触发（边线贴死几何长尾；定位见 note §3.1）。探针参考
    `/root/code/pitchcraft-s5b2-probe/engine/src/tackle_probe.rs`（test-only）。
  - **A/S3C/stage2（2026-12-11）**：A 五窗 record+confirm 均绿（401 accepted=3，
    **post-hoc cap 2→3**；601/801 accepted=0 ⇒ cap 收紧 2→0、1→0；1001/1601
    accepted=0、cap=0；1001/1601 的负 margin 均在 `-1e-9` 内，物理门 d≥2.2m 未动）；
    S3C 8-seed sha256/counts 已重 pin 且 guard 绿；stage2 2001–2600 绿
    （accepted=1 seed2463 预测风险，base-red 2047/2236 转绿，min +4.441e-16）。
    L1 F2 33.16/场（report-only，仍 ∉[16,30]，不 waiver）。详见
    `notes/s5b2-verification.md`。
- [ ] 6.28 **L1 F2 预注册标定切片（S5b.2 之后单开）**：口径 401–600（200 seed，`cargo test --release --test realism -- --ignored l1_fouls_and_cards --nocapture --test-threads=1`）；门 **[16,30] 不 waiver**；当前读数 S3b 23.81（`notes/s3b-contact-calibration.md` §7.1）→ S3c 40.45（`/tmp/s3c_l1_fouls_7c452ab.log`，本仓内不可自证）→ S4 33.67（`/tmp/s5b_head_l1f2.log`，本仓内不可自证）→ V5 31.45（`/tmp/s5b_v5_l1f2.log`，本仓内不可自证）→ **S5b-a2 34.13**（`/tmp/s5b_a2_l1f2.log`，本仓内不可自证；比 S4 高 +0.46/场，不得宣称非恶化）。草案 `FOUL_PRESS_DIST_M` 预注册文件 `/tmp/s3c-foul-recalibration-prereg.md`，落盘后再引用；本切片不预设/不宣称未来标定目标。**标定时机（协调者决定）**：“按用户 2026-12-10 `/goal` 授权（后续选项由协调者按推荐决定），协调者决定：F2 标定在 S5b.2 之后执行；a2 仅本地 checkpoint commit（不 push、不作为最终验收）；最终 C1a 验收前官方 401–600 F2 必须回到 [16,30]，不得 waiver。”
  - **2026-12-12 STOPPED（T8 方向红）**：v1 5.9（F2 23.28）被 S5b.2 P1/P2 拦（seed439 重试循环，S5b.2b `6f4f8bb` 已修）；v2 6.1（F2 25.625）被 seed7 loose 死锁拦（BUG-0001 guard `3f0faff` 已修）；v3 6.1（holdout 4601–4800 F2 26.010、确认 4801–5000 F2 25.745）被 **T8 方向**拦（holdout 0.4679→0.4545，远离 0.52；5.9 0.4451 更差）。**不 commit 6.1/5.9、不 waiver、不改 T8 锚/带。** 污染窗 401–600/201–320/4201–4400/4401–4600/4601–4800/4801–5000；S6/S7 会改流，联合标定接续到 6.29。详见 `notes/f2-calibration-status.md`。
- [ ] 6.29 **L1 F2/T8 联合标定（S6/S7 之后、S8b 之前）**：新留出 **5001–5200**、一次性确认 **5201–5400**（冻结前复核未用）；401–600 只作最终官方门。杠杆按机制意见：低 `FOUL_PRESS_DIST_M`（5.9/6.0/6.1）× 小 `BASE_DEF_FOUL`（−0.30/−0.285/−0.27/−0.255）二维矩阵，1–80/1–160 筛；解冻 `BASE_DEF_FOUL` 需新预注册与协调者/owner 明确签收；无解转 shot engagement（−4.2→−4.1/−4.0）并查 S14/L3/S12。硬门：F2 两窗 [16,30]、T8 每窗对同窗 6.7 基线方向判、P1≥95%/P2≤5%、0.027、完整 A 五窗、pass-only、p53/p31/l2、S3C/digest、全量默认/realism（golden 预期）；任一红即停、不 waiver、不换候选重跑确认窗。**S8b 6.2/4.5 与 S9b 3.20 的硬前置。** 详见 `notes/f2-calibration-status.md`。
  - **2026-12-14 dependency（v16.1）**：6.29 is blocked by **S6 and S7**（errata §2.4，不是仅 S6）；S8a 阻塞于 S6，S8b/S9b 阻塞于 S6+6.29。S7b v16.1 design freeze 不解除 6.29/S8/S9。
- [ ] 6.30 **S6 前置：射门/扑救几何标定（C+A）**：S6 预注册在 5401–5600 触发 V/S=64.34%（>2%）与 D_anchor 309/161；根因是 saved 结果与门将几何独立采样 + solver/lookahead 锚点契约。恢复：**C 先决**（save_x/y=A_gk；审计实际 GK/球 vs A_gk；A_gk−S* 只作规划分叉、不计 2%；统一端点/分离契约）+ **A 主修**（saved 结果不变，y2 确定性映射到门将可达集，禁 rejection/保持 RNG 次数与比分/难度；落点偏中路）。B（门将速度）只 saved-scoped 备选。先 40/200-seed 只读探针 **5601–5800**（最小 5601–5700）：y2 10 档可达区间、GK reach vs flight、A_gk−S* 分位、veto 可消率；若可达门宽 <2m 或 <3 档 ⇒ 停、转联合 outcome 模型。硬门：V≤2%S、D_anchor=0、无额外 RNG、L1 S3/S4/S5/T8 不越恶化侧、A 五窗重 pin。**S6 的硬前置；6.30 未绿前 S6/S7 冻结、6.29 不作最终门。** 详见 `notes/s6-save-stopped.md`。
  - **2026-12-12 STOP（C+A 不可行）**：5601–5640 探针（294 saved）可达门宽 p50 0.0000m、可达档 p50 0；空集 70.7%；非空 p50 1.309m/2 档；A 仅消 51/181（28.2%）veto，71.8% 不可消；f_S6=0.6156 → S3'0.3724/S4'0.1938/S5'0.4338，f_A=0.4422 仍远离真实带。根因是门将模型（3m/s、入口零速、中位 flight 0.605s，70% saved 连门线任意点都不可达），不是 y2 采样。C 锚点契约保留。**下一路径 6.31 联合 outcome/门将预判模型**（新预注册/探针/意见）；S6 保持 STOPPED，6.31 未绿前不重开。
- [ ] 6.31 **S6 前置：联合 outcome/门将预判模型**（2026-12-12 开）：saved/goal 结果条件化到射门几何 × 门将可达状态（或 saved-scoped 门将预判 B），保持 saved 率/比分/难度；新预注册（窗口 5801–6000 或更后，冻结前复核未用）、探针（saved y2 可达区间、GK 预判 reach、veto 三分母、L1 S3/S4/S5 预测）、2–3 份意见、owner/协调者签收概率模型变更。硬门：V≤2%S、D_anchor 拆分为 `E_single`/`D_plan`(report-only)/`E_pin`/`E_ball`、无额外 RNG、L1 S3/S4/S5/T8 不越恶化侧、A 五窗重 pin；失败停止，不 waiver、不放宽 0.25/2%。**S6 的硬前置；6.31 未绿前 S6/S7 冻结、6.29 不作最终门。** 详见 `notes/s6-save-stopped.md` §6。
  - **2026-12-12 v3 实现 STOP**：6001–6200 校准 V/S=1.481% PASS；6201–6400 一次性确认 V/S=**2.035%**（3300>3244，差 0.035pp）FAIL；未重跑/未调参/未换窗；未 commit（部分 patch `/tmp/s6b-final.patch`，外部不可自证）。E_pin/E_ball/D_plan/hold 绿；target y2 top3 68.2%/H 2.71、header 59.6%/2.81；pooled 1.758% 仅报告。下一轮需小幅模型改进（10→20 档/连续可达目标；B1 沿可观测球路方向的横向预判，不得用 y2；或 B2 oracle 需签收）+ 新预注册/新确认窗 6401–6600。S3C/A/L1/全量/S9a 未跑。
  - **2026-12-12 6.31b 重放 STOP**：6001–6200 V0 1.481%；V1 1.314%（−0.17pp 噪声）、V2 0.775% 但诊断窗 1.655%（Wilson 上界 2.164%）、V3 1.378% 但门将横移 2686.8m/S9a 滑轨、V4 1.725% 更差、V5 0.915% 但 65.5% off-grid、V6 B2 上界 0.740% 仍剩 12 条物理不可达；V7 隔离 0/6 直接救援。**无合规 v4，v3 STOP 维持；6401–6800 不用于确认这些变体。** 下一轮只能重设计门将模型/飞行时间（header setup）或 A3 条件化 outcome（V=0、改非 saved 概率、需新预注册+签收）。详见 `notes/s6-save-stopped.md` §8 与 `/tmp/s631b-replay.md`（外部不可自证）。
  - **2026-12-13 v4（A3-M+P7 95）dev STOP**：6001–6200 A=3984/S_pre=1292/V=24/r=0.602%/V_geom=0；S3 0.133/S4 0.341/S5 0.526 全入带；但 **T9=6.015<7.0**、T8 0.4494、save_y 2 档/top3 100%。结构性：saved 反弹角球≈0.54×saved，S4 上沿 0.36 与 T9 下沿 6.68 不能同时满足。A3-F 需新增角球来源（封堵出界→角球等），属独立 change/签收；6401–6800 未用。S6 保持 STOPPED；先推进 S7 非 save 依赖部分。
  - **2026-12-14 owner authorization（v16.1）**：signed `notes/s7b-v16-owner-scope-fallback.md`（`OWNER_SCOPE_FALLBACK_V16_SHA256=245eb806…5c29f`）authorizes S7b non-save work while S6 is STOPPED; it does not lift the S6 freeze or unblock S8/S9/6.29. Unsigned/default ⇒ S7b STOPPED.
- [ ] 6.32 **S7 非 save 预注册冻结（2026-12-13）**：`notes/s7-prereg.md`（v4；D1=A `Restart{Dead}`、D2=A 两步 S7a/S7b、D3=A entry 整块前移 + 快照==`beat.from`；证据 `notes/s7-preflight.md`）。S7a = 四态/状态键 epoch/稀疏 main-ball/首锚点/movers/dt-bearing 门/快照 D 边界/p16-p124-p15 迁移/终场条件式；S7b = ShotSetup/shot_expiry_flush 连续化 + viewer 严格 dt + 行为重锚（失败回滚 S7a commit）。S7a 不动 viewer 默认、不声称全局 dt；S6 save-caught 继续冻结；S7 不 sync/archive delta spec。硬门/停止线/变异表见预注册 §7；preflight 基线：8/8 S3C sha、Option 259,845 边界、legacy D beats 1,292、非 beat digest 8 seed、adjacent 40/34,561（unexplained=0）、last-known 70 签名/0 缺陷。**Coordinator profile waiver（第三轮）**：字面 debug 全量默认套件未跑；替代证据 = release split + **20-test** debug 子集 + 无 `cfg(debug)` 行为分支 + 6 个 `debug_assert` 中 S7a 2 个由显式 probe/合成测试覆盖；**不称门绿**，coordinator 已签收（2026-12-14，profile waiver，非物理门放松）。**S7a 实现已合入**（`a777521`，2026-12-14 fast-forward，F6 waiver 签收含在内）；S7b 预注册见 6.33。

- [ ] 6.33 **S7b 预注册冻结（2026-12-14）**：`notes/s7b-prereg.md`（v5；base `S7A_FINAL_SHA=a777521`；修订记录 `notes/s7b-prereg-changelog.md`）。切片 = **S7b-0**（只读探针：A/C 可选、B 负对照；候选前 mask calibration；401–600 paired selection gate；harness/raw/baseline 入库 `notes/probes/s7b0/`）→ **S7b-engine**（ShotSetup/shot_expiry_flush 连续化 + expiry tail + P29/p16 重写 + 行为重锚；机制+re-anchor 两 commit 一个回滚单元）→ **S7b-viewer**（严格 dt + wiring/`?v=`，engine 之后、可独立回退）。OD-1=A（expiry 清状态+零 RNG OpenPlay tail）、OD-2=segment-start post-decision `in_window`、OD-3=decision-only 参考+prefix gate、OD-4=A/C 探针（B 负对照）、OD-5=`parseEvent` 非严格/`parseEventStream` 严格。S7b-0 manifest 须在 seed 1 前冻结：per-decision 聚合、calibration proxy 命名、baseline per-seed counts、A/C 注入方式。硬门/停止线/变异表见预注册；S7b 最终 L1 仍 report-only，401–600 paired 仅 S7b-0 选择门（coordinator 已签收限定修订）。
  - **2026-12-14 S7b-0 STOP（记录级修正；STOP 维持，但不称机制不可行）**：401–420 执行后无候选过门，按停止线 13 STOP；但执行**非严格 v5**：① gate 3/5 population 在 seed 后改（A2/A3）；literal frozen gate 3 **A p10 0.4254 n=1482、C p10 0.4491 n=1334 FAIL**，literal gate 5 **A 162/451、C 138/377 immediate FAIL**；② 首 seed 后测量路径改为 carrier-only nominal + legacy beat commit（598f75a/f89234c，因 gate 2 超限）并复用 A/B/C ID，manifest R1 all-active 算子被取代；③ mask 是 post-hoc carrier 坐标还原，非 legacy swept-light，mask-ON 同队 min margin −1.05m（mask-OFF calibration −0.0）、gate 8 空转 0/0；④ calibration 算子误标：1.448185/4.167817 是 post-commit actual y delta，A4 的 1.374/3.94 stale；⑤ 401–440 非授权扩展（anti-vacuity 已过），非预注册；⑥ 缺 zero-RNG `rng_state_of`、`s7b0_401_600_paired_selection_gate` 未实现（moot，记录为未实现）、run-tree sha256、coordinator 签收复述；⑦ 预注册头“仍未冻结”与 a8751f3/tasks 6.33 矛盾（已改状态头）。修正门物理（gate 4 `ticks==0 AND NOT entry_by_distance`；gate 1 velocity reversal bound；gate 2 last-approach exclusion）下 **A/C 过 gates 1/2/4**，故 STOP 是**门定义/原型问题**，不是机制不可行。**v6 下一步**：先冻结修正门定义 + 生产连续路径（S7b-engine 连续积分，非 carrier-only 原型）+ **新 ID/新窗** + 新独立零上下文意见；补齐缺失证据后再跑首 seed。详见 `notes/s7b0-stopped.md` 与 `notes/probes/s7b0/s7b0-report.md` §0 ERRATA。**6.33 不勾选。**

- [ ] 6.34 **S7b v12 预注册冻结（2026-12-14）**：`notes/s7b-prereg-v12.md`（sha `4134826a…`；base engine `a777521` / records `494eedc`；changelog `notes/s7b-prereg-v12-changelog.md`；签收 `notes/s7b-prereg-v12-signoff.md`）。v12 supersedes v5 S7b-0 strict execution。切片：**S7b-0a**（行为保持重构：`shot_setup_mode Off|Probe`、`carrier_precision`/`swept_light` default-off、共享生产段、12 项 identity、`--lib`）→ **S7b-0b**（calibration 7201–7220 → protection → terminal baseline 7301–7500 → 3·SE 签收 → selection 7221–7260 → terminal candidate）→ **S7b-engine**（ShotSetup/shot_expiry_flush 连续化 + expiry tail + P29/p16 + 行为重锚）→ **S7b-viewer**。硬门：gate 1 steady nominal-relative、gate 2 双向 `sep_dx_internal<=0.80` + 一致性、gate 4 `backward_push_sum`、gate 8 R1 total/0.5s swept/pre-share contact；STOP risks 见签收 note（gate-3 thin margins、gate-8 12%/0.5、fresh G1/G5a、SE>1.25×、runtime>6h）。无 candidate-selection seed 前必须完成 initial freeze/calibration/protection/terminal baseline/threshold；selection seed 后任何改动 ⇒ 新版本/IDs/全量。**6.34 不勾选；S7b-engine/viewer 未开始。**
  - **2026-12-14 S7b-0b calibration STOP（记录级；STOP 维持，不称机制不可行）**：7201–7220 已消耗（20 seed × A′/C′，off + protection ON，同一 frozen `PROBE_COMMIT`）；无 selection 7221–7260 / extension 7261–7300 / terminal 7301–7500 seed，无 post-seed probe/gate/analyzer/candidate 改动、无 waiver、无 protection 签收。Hashes：PROBE_COMMIT `eaa3474`（`eaa34742…`）、FREEZE `bc40469`、RESULTS `b4ba9d5`、PROBE_TREE `bc2f1ead…`、MANIFEST `c096356c…`、RESULTS_TREE `da2fc37b…`、`PROTECTION_DECISION` off `d6553669…` / on `9ba7569d…`、STOP report `20356527…`。三 STOP：① segment-mode pass_caught ShotSetup 创建路径未接 `on_drive_start`（`lib.rs:9484`；legacy 11846 被 `!segment_mode` 跳过）→ pass_caught=0、anti-vacuity floor 红；② protection ON 后 R1 仍 A′ 1.316411/1.971857、C′ 1.412741/4.732292 >0.10/0.30，0 个 0.12 share、无 0.5 fallback；③ gate 8 在 ON 下空转。R1 分解仪器缺陷（`sep_push_y` 用 start_y、`kin_dy=0`、pre_exemption 含 kinematic、`swept_carrier_delta` 记总位移）另记，不改 STOP；G1/G2/G3/G4 归 selection-stage risk。**v13 指针**：`notes/s7b0b-stopped.md`（mechanism-first：y-lock + align/brake-first + carrier share variants；gate-8 拆 end/kinematic/separation；fresh 6801–6840/6880、new IDs、pilot；不 probe-only rerun、不 descope）。详见 `notes/probes/s7b0-v12/CALIBRATION_STOP_ERRATA.md` 与 `notes/probes/s7b0-v12/harness/`。**6.34 仍不勾选。**

- [ ] 6.35 **“像真实足球”评价计划（2026-12-14）**：`notes/realism-evaluation-plan.md`（综合 3 份独立 lens；用户长期指令）。原则：versioned metric vector + hard invariants + blind human acceptance + real comparison；`like-football` 永远 report-only；report/ratchet/gate registry + 守卫测试；missing artifact = unverifiable。结构向量（ball travel/static、turn120/m、accel tails、event mix、formation）先 admission study（22 real vs ≥30 held-out seeds，AUC/permutation/LOO/zero-dist）再谈升门；双锚 Metrica/SC-allPoints 不混用。盲测 48 clips S9b screen、120 为 indistinguishability claim，3 裁判、60fps CFR、known-bad control、paired A/B。S9a=1 seed×5min 用户 Go/No-Go block S8b；S8b=200-seed L1+corpus；S9b=最终 Go/No-Go。已知 gap：P38 ratchet 7/7 vs panel P1/P3a/P5 红、panel 校准 stale、baseline 缺 provenance、无视频工具。**6.35 不勾选；S8a/S8b/S9a/S9b 落地时按此计划实现。**

- [ ] 6.36 **S7b v15.1 design freeze（2026-12-14）**：`notes/s7b-prereg-v15.1.md`（sha `a6f93662…`；base code `a12daec`/`5ee42ee`、engine behavior `a777521`；changelog `notes/s7b-prereg-v15.1-changelog.md`；签收 `notes/s7b-prereg-v15.1-signoff.md`）。v15.1 supersedes v12/v13/v14 作为 S7b active contract；v12 bytes 不变（annotated `84c00380…` 仅 pre-v15.1 快照）。三 lens PASS：mechanism/gate v15.1、process v15。设计：A″/A3+S1、C″/C1+precision=true、B″ 负对照；gate-8 拆 end shot-y 0.30 / no-sep 0.25 / K_i max-form / sep 0.80 guard / carrier agg 0.10 / max_abs_y 0.60；G3 band 4.203125、no-exclusion 0.9737 gate of record、C″ 重测；fresh pilot 6881–6883、calibration 6801–6840+6880、selection 6901–6940、extension 6941–6980、terminal 7001–7200、7201–7500 reserved。**Design freeze 只含设计 artifacts；probe freeze（fresh probe/hook/decomposition/analyzer/self-test/manifest/hashes）与 pilot 下一步。6.36 不勾选；S7b-engine/viewer 未开始。**

- [ ] 6.37 **S7b v15.1 probe freeze 签收 + pilot 6881–6883（2026-12-14）**：`notes/s7b0c-probe-freeze-signoff.md`；`PROBE_COMMIT=7c8c7ce`、`FREEZE_COMMIT=c27f3c9`、`MANIFEST=07cc89a5…`、`PROBE_TREE=391ac6ae…`；code APPROVE / evidence PASS；26 Rust/133 Python/22 identity；freshness 6801–7200 USE=0。Pilot 只在 fresh worktree at c27f3c9、结果移出 PROBE_TREE；STOP 只对 A″/C″ mechanism/G3/G8，A1/A2/A3-alone/ablations report-only，B″ 仅 G3 负对照方向。Residual：self-test seeds1/3 predicted hard pair infeasibility；pilot 复发即 mechanism STOP，不 waiver。**6.37 不勾选；calibration/selection/terminal 未开始。**

- [ ] 6.38 **S7b v15.1 pilot STOP（6881–6883，2026-12-14）**：`notes/s7b0c-pilot-stopped.md`；`notes/probes/s7b0-v15-results/pilot/`（`PILOT_DECISION_SHA256=de3c525c…`）。只跑 6881–6883/A″；冻结测试在 A″ assert 内 panic，C″/B″/ablations 未跑（pilot-test 缺陷）。A″ fail：G8.3 kin 13（worst 0.158）、G8.4 joint 7、G8.5 max_abs_y 0.753>0.60、S1 16 pair_infeasible、G3 per-seed 6882 p10=0.161（pooled 0.9996）；G8.1/G8.2/G8.4 agg/G8.6 pass。按 §7.3 run-level STOP；无 calibration/selection/terminal、无调参/waiver。6881–6883 consumed；下一步 2–3 意见→v16 机制/门/pilot-test 修订或 scope 决策。**6.38 不勾选。**
  - **2026-12-14 S7b v15.1 pilot STOP errata（独立意见 + 复算；STOP 维持，不构成机制归因）**：`notes/s7b0c-pilot-stopped-errata.md`；`RESULTS_TREE_SHA256=362a421f…`（17 files，sorted `relative_path \0 sha256(file) \n`，相对 `notes/probes/s7b0-v15-results/pilot/`）。纠正 S1：16 rows = 13 unique `(seed,a,b)`，14 rows/12 unique predicted `pair_post_m<2.2`；pid41 2.254663 / pid49 2.576674 仅 projection/cap-clip 触发；`pair_pre/post_m` 是 predicted closest approach（t_eff 2.496–55.856 s），非 actual；actual endpoint min margin 0.400、swept min 2.339958、proj 0，故撤回 “16 real hard pairs / material unabsorbed residual”。G3：6882 per-seed p10=0.161443 是 n=33 六条 pass_caught 决策（drive 7 dec2–7）百分位伪影；§4.4 gate of record 为 aggregate pooled n=112 p10=0.999587；per-seed report-only，analyzer 缺 entry/exhaustion exclusion。Pass-caught cluster：S1 16/16、G8.5 3/3、G8.3 9/13 为 pass_caught；G8.3 全 decision_idx=1；pass_caught first-movement |theta_err| median 2.293/max 3.128 rad；低速大 heading 16 decisions align_active=False。All-arms defect：冻结 test 在 A″/C″ loop 内 `s7b0c_probe.rs:2330` assert，C″/B″/A1/A2/A3-alone + forced lateral 未跑，runner 未到 analyzer，且无 A″/C″ G3 assertion；STOP valid 但 not attributable。G8.5：no-sep reference max 0.733/0.108/0.541（6881 drv12 / 6882 drv7 / 6883 drv6；independent recomputation），end-y -0.027/-0.011/-0.084；0.60 缺 derivation，v16 加 `no_sep_max_abs_y`。G8.4：sep 0.216416 vs carrier aggregate 0.013–0.056（6882 drv7 dec1 sep -0.216416/agg 0.013113/net 0.001992），joint 混算子，需 per-layer attribution。**Coordinator（2026-12-14）**：STOP 维持，记录非 decision-grade；bounded v16 一次机制迭代 = M1 two-phase align（speed-independent，未 align 不加速）+ K_i/max_abs/G3/S1 重推 + collection-first all-arms pilot + new windows/IDs；v16 fail → 预同意 fallback S7b-protocol-only（owner sign-off），不 S7a-only descope、不停车 S7b 去“做 S6”。S6 仍是 S8a/S8b/S9b/6.29 当前瓶颈；S7b 是 6.29 co-requisite。docs-only local；无 engine/seed 改动、无 push。**6.38 不勾选。**

- [ ] 6.39 **S7b v16.1 design freeze（2026-12-14）**：`notes/s7b-prereg-v16.1-r2.md`（`PREREG_V16_1_SHA256=23a2dcdac29abe6cabf699770941ba5a23cd18388dd03492391c66235e40e886`；base `684bc76`）；changelog `notes/s7b-prereg-v16.1-changelog.md`（`CHANGELOG_V16_1_SHA256=e4c26b0b…73a0b`）；errata r1 `notes/s7b-prereg-v16.1-freeze-errata.md`（`ERRATA_V16_SHA256=b31d8dd1…31c9`）/ r2 `notes/s7b-prereg-v16.1-freeze-errata-r2.md`（`ERRATA_R2_V16_SHA256=f169d9f5…cf99d`）；matrix `notes/s7b-v16.1-response-matrix.md`（`RESPONSE_MATRIX_V16_SHA256=ed754952…69fc8`）；signoff `notes/s7b-prereg-v16.1-signoff.md`；owner artifact `notes/s7b-v16-owner-scope-fallback.md`（`OWNER_SCOPE_FALLBACK_V16_SHA256=245eb806…5c29f`）；opinions `notes/probes/s7b0-v16/opinions/`（`OPINIONS_V16_SHA256=19c5cc92…2d68`）；freshness `notes/probes/s7b0-v16/run/{FRESHNESS_SCAN.txt,INDEPENDENT_SCAN.txt}`。r2 closures（mechanism/probe/process）all ACCEPT；design freeze only；probe freeze/pilot 6841–6843 next；selection/terminal locked；S6 STOPPED。**6.38 保持不勾选；6.39 不勾选（probe freeze/pilot 未开始）。**
  - **2026-12-14 freeze record / owner addendum / r2 closures（post-freeze docs）**：`notes/s7b-prereg-v16.1-freeze-record.md` records `V16_FREEZE_COMMIT=371ea98` and the freeze-packet review ACCEPT (review prompt `60fa975f…`; read-only scan artifacts `c7674e45…`/`9db876ed…`). Signed owner addendum `notes/s7b-v16-owner-scope-addendum.md`（`OWNER_SCOPE_ADDENDUM_V16_SHA256=9d21994a…8de705`；combined `OWNER_SCOPE_COMBINED_V16_SHA256=1b5fa1e1…358d51`）records that the r1 G8.5 relative gate is superseded by r2 hard 0.60 actual/carrier-only + hard G8.4 carrier/total layers within the same one-iteration scope; no physical threshold/mechanism change; authorization remains. r2 closures archived at `notes/probes/s7b0-v16/opinions/r2-closure-{mechanism,probe,process}.md`（`OPINIONS_R2_SHA256=e1e046c1…2fcded`；`OPINIONS_V16_SHA256=19c5cc92…2d68` unchanged）。Canonical r1 errata `b31d8dd1…` vs /tmp `89d84b6d…`；errata-r2 line pointers refer to /tmp r2（1850 lines；canonical r2 1878 lines）；no gate effect. The freeze record follow-up commit is this post-freeze docs commit；its hash is reported in the delivery.
- [x] 6.40 **S7b v16.1 STOP/fallback record（2026-12-14）**：v16.1a pilot（6841–6843，records commit `92cfd3e`）collection complete；A16 hard-gate FAIL（G8.1/G8.2/G8.5 actual/G3；G8.3/G8.4/G8.6/S1 pass）→ mechanism STOP（`notes/s7b-v16.1a-pilot-stopped.md` / `-analysis.md` / `-analysis.json` 三份小 docs 由 92cfd3e 原样拷入本分支；1M 行 raw results tree 仍在 `s7b0c-v16-records`）；无 v16.2、无 calibration/selection/terminal。
  **Signed owner addendum**（`notes/s7b-protocol-owner-addendum.md`，sha256 `95d90e1d…09d52`；原 owner artifact sha256 `245eb806…5c29f` 未改）授权 **S7b-protocol-only fallback** 并已实现/记录：机制/探针轴 `ShotSetupMode::Off` 生产默认（Probe test-only；probe/S1 模块与 hook 未触碰）；私有 `ShotSetupProtocol` 生产默认 `Continuous`，`LegacyReference` 仅测试/参考且逐位保留 `a777521`；连续 ShotSetup（legacy 等价 2.5m/decision 目标、球 save/pre-write/plan/restore、稀疏 main/锚点、零 RNG commit）+ scheduler `continuous_segment_dt` + expiry tail（OD-1=A）+ P29/p16/L2 重写。S7b-0a identity 重分为 (i) `s7b_legacy_reference_identity_matches_a777521`（独立冻结 a777521 副本）与 (ii) `s7b_default_stream_protocol_pin`。两原子 commit：protocol `e5ba1c4` + re-anchor commit（本文件/`notes/c1a-slice-streams.json` `s7b` 条目（保留 `s7a_s3c`）/`notes/s7b-verification.md`/pins；无生产逻辑改动），回滚单元 revert 两 commit 回到 `a777521`/`5ee42ee` 与 S7a 状态。**非 mechanism pass**；不声称 selection / terminal / non-inferiority / S6 / S8 / S9 / 6.29；物理阈值/band/seed/window/常量未改（A 1001–1200 预测接受测试 cap 按 addendum §4 显式 post-hoc 0→2 登记，非物理 cap、非静默）；engine-only（viewer/`interpretation.js` 未动）；golden 仍预期红（S8b）。**验证备注**：默认套件除 golden 预期红外，还有 base 预存 p16/p17a 指纹覆盖红两条，以及 S7b 连续协议流下 p31 两条既有测试红（`p31_meaningful_action_resets_counter` 的单-beat 假设失效、`p31_liveness_stages_reachable_and_pulls_back` max 34>30）与 `substep_budget_never_exceeds_amax`（max_dv 0.861238>0.8；motion 边界路径，未改物理/solver）；详见 `notes/s7b-verification.md` §7；未改阈值/seed/判据掩盖，addendum §6「only golden expected red」字面未满足，待 owner 决策。另 observation 2 / S4.1-G 5 / tackle seed439 pin / terminal drain seeds / l2_sent_off seeds 已按原判据「换样本，不换判据」重锚并复跑绿（§5.5）。**6.40 勾选仅表示 STOP/fallback 记录完成，不构成 mechanism pass。**
  **Addendum 4（2026-12-15，commit `ba460a7`，sha256 `b9d2cbf65166ae51cbca74f6270dc6c5502e56267d5915a1c2f94e64dc05bb56`）**：授权并实施 Continuous ShotSetup entry/drive→window heading anchor（生产 pre-integration handoff fix，只改 Continuous 分支 helper；LegacyReference/Probe 逐位不变；解 L2 seed-298 下游 keeper 违例，见 `notes/s7b-l2-seed298-stop.md`）；NB1 收紧 p31 open-play opportunity test-only counter（最终 max=11；旧全局诊断 34；阈值/门未改）；NB2 使 `default_commit_amax_policy` 在所有构建返回 Enforce，opt-out 仅显式 test/reference 调用点；NB3 加强策略转发/源码守卫并记录文本限制，Probe-only static Entry 文档化保留。STOP results-path errata 哈希 `b6c491bef4e2739680d0af54cda1dc658237ce0bc3b34b687aba484597398f93`；addendum 4 后最终流已重锚 S3C/seed401/默认 pin、stripped hash、A 窗、holdouts、L2 300 seed 与 fixture；Phase-1/preview 覆盖与扫描记录、最终套件结果、commit map 见 `notes/s7b-verification.md` / `notes/s7b-protocol-fallback-decision.md` / `notes/s7b-add4-holdout2001-stop.md`。**最终树结果（2026-12-15）：STOP**（addendum 4 §5.2 硬门失败）：`tests::s4_1r_stage2_base_red_holdout_2001_2600` FAILED（`predictive_triggers=3 predictive_accepted=0 predictive_failed=0 min_margin=+0.1086m @seed2244 base_red=[2047,2236] accepted_seeds=[]`；安全门与 base-red 转绿通过，pre-registered Stage-2 `accepted>0` 失败；所有触发为 state4 deferred；未改阈值/seed/window/test/waiver/机制，回 owner 裁决）。L2 300-seed PASS（`gk_violations=0`；max keeper actual 13.083m / target 12.554322m；shots>=66.4475m=0）；A 五窗/holdout1801/P29/P30/p15/p17b/p18/p124/legacy/default pin/strip/source guard/debug subset/fixtures/L1 paired report-only PASS；golden 预期红，p16/p17a base 预存例外；完整 release default split 覆盖全部 lib 默认测试 444 pass / 1 fail（holdout STOP；含 2 should-panic，总 445）。Phase-1 选 923+1569+1996；preview 重选 1569（5400s fixture；1800s 范围内无合格样本并已在注释记录，判据未放宽）；commits `676a252` heading、`a2801d1` NB1-NB3、`fce3de8` re-anchor + docs commit；ignored artifact gates 枚举 deferral dossier（verification §8.3）。**整体 STOP，fallback 未交付，不构成 mechanism pass/delivery；待 owner 裁决与 fresh independent review ACCEPT。**

## 7. 收尾

- [ ] 7.1 更新 #170 与本 change 的 design 批准记录
- [ ] 7.2 更新 #175 地图的 C1 状态
- [ ] 7.3 归档（滞后独立步骤，不在实现 PR 里顺手做）
