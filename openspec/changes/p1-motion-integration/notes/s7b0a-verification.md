# S7b-0a 验证记录（行为保持重构，2026-12-14）

- **Branch/commit**: `s7b-0a/2026-12-14` @ `2c31bfc`（`4358097` + review fixes），
  ff 合入 `p1-c1a/2026-12-05`。
- **Base**: `fcd1e88`（engine byte-identical to `S7A_FINAL_SHA=a777521`）。
- **Diff**: `engine/src/lib.rs` +2722、`engine/src/motion.rs` +797、
  `notes/probes/s7b0-v12/base-identity-reproduction.md` +219。

## Identity

- **22 个 `s7b0a_*` tests pass / 0 fail / 70.66 s**（release）。
- 默认构建事件流与 base 逐字节一致：8 S3C seeds + seed42/300s +
  seed401/5400s（event/beat counts、stream sha、decision-RNG sha）。
- zero-ShotSetup、5 个非 ShotSetup kind、close-pair、all-active steady、
  ShotSetup Off 的 base pins 全部一致。
- `ShotSetupMode::Off` 默认；Probe 仅 test-only；`carrier_precision`/
  `swept_light` default-off；无 public API/serialization 变化。
- Source guards（`movers_epsilon_1e_3`、`scheduler_no_internal_beat_event_calls`、
  `p15`/`p31`、entry-projection、frozen-line）与 `cargo check --lib` 绿。
- 全量默认套件未完成（既有 200/300-seed 重窗）；identity + guards 单独跑。

## Reviews

- Identity/evidence audit: **PASS**（base fingerprints 独立复算一致；weak-test
  residuals 记录）。
- Code review: **APPROVE**（after blockers fixed）。
- 修复的 blocker：wall feasibility 符号（share=0 正确）、§8.7 positive control
  （0.12 时 R1=-0.0479 ≤0.10/0.30、无豁免 -0.1996>0.10、min_swept=2.14）、
  `sep_dx_internal_recorded` 真实 null+STOP、端到端 wiring/endpoint stage、
  carrier-specific pre-share、probe entry distance-first、base fixture 入库。

## Registered STOP risk（不 waiver）

- 0.5 fallback 在 `A_MAX·dt²=2 m` 预算下无法满足：carrier `R1=1.82>0.30`、
  `min_swept=1.31<2.14`（`s7b0a_swept_light_0_5_control_stop` 显式断言）。
- 因此 **protection ON 不能由 0.5 control 认证**；若 S7b-0b calibration 触发
  0.5 fallback，必须 STOP/redesign 或 protection OFF，不得 waiver。
- 12 % share 的 positive control 通过（R1/pre-share/min_swept）。

## Residual risks

- 多 carrier-pair segment 的 share 字段可能被后一个 pair 覆盖；S7b-0b 多 pair
  门需 per-pair 记录。
- `SweptLightOutcome.share` 文档/`IntegrationReport.swept_pre_share_vec` doc
  的 “worst pair” 残留。
- `carrier=b` 分支与部分 doc 未覆盖；`STRIPPED_SOURCE_SHA256` 仅 supplementary。
- Probe 自然 `EnterShotWindow` 仍可能留 `in_window=false`（S7b-0b 逻辑）。
