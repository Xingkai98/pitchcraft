# S7b v15.1 probe freeze 签收（2026-12-14）

- **Design freeze**: `notes/s7b-prereg-v15.1.md` @ `d16b867`
  （sha `a6f93662…`；signoff `notes/s7b-prereg-v15.1-signoff.md`）。
- **Probe freeze**: `PROBE_COMMIT=7c8c7ce`，`FREEZE_COMMIT=c27f3c9`
  （ff 合入 `p1-c1a/2026-12-05`）。
  - `MANIFEST_SHA256=07cc89a5c8cfbb3f11c1bdafe5eedc59a7ea9dda694d71cd22b859c543306c38`
  - `PROBE_TREE_SHA256=391ac6ae174028e00f608755c1163ff17e966be652cca56f4852d32ac1e7a14b`
  - `FREEZE_JSON_SHA256=2635ca8f4670829126ee80ff35cfc1409f3f5c8565a19ed561658b9becf20673`
  - `DEFINITION_PATHS_SHA256=50ccecc9924958eaa1152a67254a98917b67e4c2e9a7033e0cd0a834a12c2761`
  - `FRESHNESS_V15_SHA256=c9047abe928e380137410d3c14c46562ba02a4b8db1e8a2683f94eef59d6b2cf`
  - `ANALYZER/GATES=752e78ff…`；`GATE_SELFTEST=bd1c7864…`；`SEEDS=4689de7b…`；
    `CANDIDATES=a6ae3a6c…`；`PATH_IDENTITY=1ceffe92…`；`RUNTIME=25e43b1a…`。
- **Tests**: 26 Rust probe passed / 0 failed（5 stage ignored）；133 Python assertions / 0 errors；
  22 s7b0a identity；`cargo check --lib`；stripped-source `9f7c0753…` 不变。
- **Freshness**: 6801–7200 main `2400 files / USE=0 / DEF112 / SR12`，independent
  `2401 / USE=0`，positive controls 6/6；`DEFINITION_PATHS` 32/32 匹配。
- **Reviews**: code **APPROVE**（narrow），evidence **PASS**；均确认
  `DEFINITION_PATHS`/MANIFEST/FREEZE chain 与 `PROBE_COMMIT..HEAD` 1 commit/3 files。

## Accepted non-blocking

1. Terminal selected-only 为程序性 guard：runner 允许 A″/C″，但 terminal test 要求
   恰好一个候选；coordinator 在 terminal stage 只传选中的候选。不改代码。
2. F4 timings（`IDENTITY_EVIDENCE.txt` 50.63/50.69s）与 `runtime_budget.baseline`
   保留为 [P2]/[P1] 标注；不影响 gate。
3. `schema.per_decision` 多出 drive-only `entry_by_distance/entry_by_ticks`；描述性
   字段，无消费者；改它会改 PROBE_TREE，故 waive。
4. Freshness hash 覆盖 `PROBE_COMMIT` 状态；最终 freeze docs 为 definition-only，
   HEAD rerun 仍 USE=0。

## Residual risk（不 waiver）

- 非 stage 短自测 seeds 1/3 出现真实 predicted hard pair infeasibility
  （`pair_post_m < 2.2`），analyzer STOP 正确；若 pilot 6881–6883 复发，即
  A″/C″ mechanism STOP，不得弱化/改分类。
- 200-seed terminal 3·SE 仍 ~50% power at threshold（pass=failure to reject）；
  已签收 sensitivity loss。

## Signed

Probe freeze **signed**（`MANIFEST_SHA256=07cc89a5…`）。Pilot 6881–6883 可在 fresh
worktree at `c27f3c9` 开始；结果移出 `PROBE_TREE`、单独 record。Calibration
6801–6840+6880 / selection 6901–6940 / extension 6941–6980 / terminal 7001–7200
在 pilot 与后续 stage gate 前不得运行。S6 仍 STOPPED。
