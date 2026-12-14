//! 统一运动执行层（C1a S0）：**纯模块**，零 RNG，不读写 `MatchState`/`Event`。
//!
//! 合同：`openspec/changes/p1-motion-integration/design.md` D4.1–D4.4、
//! `notes/c1a-implementation-plan.md` §S0 与 §6.2。
//!
//! 本切片只建模块与纯函数，**不接入 `tick()`**；S1+ 再接线。
//!
//! 单位：位置/速度/加速度全部米制（D4.1）。`vel_mps` 是权威二维速度向量；
//! `speed = |vel|`，`heading` 仅在 `speed > V_EPS` 时由速度恢复，否则保留上一拍朝向。

// 常量已由 `lib.rs` 的 `pub use` 暴露；运动/调度函数在 S2–S3 接线前仍无生产调用点。
#![allow(dead_code)]

use crate::{
    BALL_LOCAL_SPRINT_MS, CARRIER_SPEED_MS, GK_SPEED_MS, PITCH_LENGTH_M, PITCH_WIDTH_M,
    RUN_SPEED_MS,
};
use std::f64::consts::FRAC_PI_2;

/// 仿真子步长（秒）：10 Hz 积分网格。
pub const SIM_DT: f64 = 0.1;
/// 决策/概率掷定间隔（秒）：2 Hz（原 2 Hz 决策拍常量，S1 更名后唯一来源）。
///
/// `lib.rs::TPF` 由本常量推导（`1.0 / DECISION_DT`），不得再手工写 2。
pub const DECISION_DT: f64 = 0.5;
/// beat 名义输出间隔（秒）：5 Hz；S3b 起启用（本切片仍按决策网格发 beat）。
pub const BEAT_DT: f64 = 0.2;
/// 相邻**已发** beat 的最大间隔（秒）：死球窗口静态锚点上界（design D2.3）。
pub const MAX_BEAT_GAP_S: f64 = 2.0;
/// 纵向加速曲线 `dv/dt = A0·(1 − v/S0)` 的 `A0`（m/s²，v1 钉死）。
pub const A0: f64 = 6.4;
/// 纵向加速曲线的特征速度 `S0`（m/s，v1 钉死；不变量 `S0 ≥ V_MAX`）。
pub const S0: f64 = 9.8;
/// 制动减速度（m/s²，v1 钉死；与 `A0` 下界同值）。
pub const A_BRAKE: f64 = 6.4;
/// 速度数值零点（m/s）：`speed ≤ V_EPS` 时保留上一 heading。
pub const V_EPS: f64 = 1e-3;
/// 朝向角速度硬上限（rad/s）。
pub const MAX_TURN_RATE: f64 = 4.0;
/// 侧向加速度（m/s²，工程初值，待标定）。
pub const A_LAT: f64 = 6.5;
/// 场地速度上限（m/s）。
pub const V_MAX: f64 = 9.5;
/// 权威**总向量**加速度预算（m/s²，budget first；见 D4.4 第 5/7/8 步）。
pub const A_MAX: f64 = 8.0;
/// 普通到达半径（m）。
pub const ARRIVE_RADIUS_M: f64 = 1.0;
/// 事件参与者精确到达半径（m）；SHALL ≤ `REACH_TOL_M`。
pub const PRECISION_ARRIVE_RADIUS_M: f64 = 0.25;
/// 可达性判据的位置容差（m）。
pub const REACH_TOL_M: f64 = 0.25;
/// 可达性判据的末速容差（m/s）。
pub const REACH_SPEED_TOL: f64 = 0.5;
/// 到达后的数值残余速度上限（m/s）。
pub const RESIDUAL_SPEED_MAX: f64 = 0.2;
/// 目标在身后时的反向门槛（m/s）：高于此值只制动、不转向。
pub const V_REVERSE: f64 = 0.5;
/// C1a S5b：可达性修复档 ①「延长时限」的**绝对上限**（秒，从高亮 `t_start` 起算）。
///
/// `design.md` D5.4 只写 `T_MAX` 未给数值；本切片取 **1.2s** 的工程值。推导与仓内复算
/// （零速起步、`MotionMode::Chase` 上限 `BALL_LOCAL_SPRINT_MS`=6.8 m/s，以及 `A0`/`S0`/
/// 10Hz 操作数）见 `openspec/changes/p1-motion-integration/notes/s5b-a-probe.md` §2；
/// probe 的掉头/回撤读数见同 note §3（本仓内不可自证，probe 未落盘）。**不是标定值**，
/// 只作修复上限；超过即 `highlight_infeasible`。不得用它放宽 `REACH_TOL_M` / 2.2m / A_MAX。
pub const HIGHLIGHT_T_MAX_S: f64 = 1.2;
/// C1a S5b：tackle 结算端点修复中**每侧从接触点外移的候选距离**（米）。
///
/// 取值依据见 `openspec/changes/p1-motion-integration/notes/s5b-a-probe.md` §2.1。
/// 最终端点间距由 `lib.rs::tackle_anchor_gap` 验证（既有测试硬门 = 0.9×
/// `TACKLE_SETTLE_GAP_NORM`）；本常量**不是间距保证**：`offset_in_pitch_m` 的场地钳制
/// 可能缩短实际外移距离。
pub const TACKLE_SETTLE_REPAIR_OFFSET_M: f64 = 3.4;

/// 预算比较的浮点容差（m/s）；硬门仍是 `|Δv| ≤ A_MAX·dt`。
const BUDGET_EPS: f64 = 1e-12;
/// decisecond 网格的浮点吸附容差（单位：格）。
const GRID_EPS: f64 = 1e-9;

/// C1a S5a：预测层视野**下限**（秒）。最近的接近时间超过它时，视野扩展到该时间。
pub const SEPARATION_HORIZON_S: f64 = 0.75;
/// C1a S5a：同队三层（目标/预测/投影）共用的最小间距（米）。
///
/// 与 `lib.rs::SAME_TEAM_MIN_DIST_M` 同值同源（后者是 protocol/detector 合同）；
/// 这里保留一个运动层别名，供纯函数/测试引用，不另设标定值。
pub const SEPARATION_MIN_DIST_M: f64 = crate::SAME_TEAM_MIN_DIST_M;
/// S5a：预测层横向修正增益（D4.5：按 `deficit / t_close` 的确定性比例修正，gain=1）。
const SEPARATION_PREDICT_GAIN: f64 = 1.0;
/// S5a：D4.5 的硬触发阈值 = `SEPARATION_MIN_DIST_M`（2.2m）。
const SEPARATION_PREDICT_TRIGGER_M: f64 = SEPARATION_MIN_DIST_M;
/// S5a **预注册提前量**（米，plan §S5a 审阅修订）：预测层检测/收敛门 =
/// `2.2m + 本余量`。ablation：严格 `2.2m` 触发 + gain=1 在 20-seed harness 上
/// seed3 产生 10 次投影（门将贴线，0.1s/0.08m 内来不及后验修正）；0.4m 提前量
/// 把 `projection_triggers` 降到 0/20。投影硬门仍是 2.2m；本余量不降低门。
const SEPARATION_PREDICT_TARGET_MARGIN_M: f64 = 0.4;
/// 只用于报告：**子步实际（投影后）同队间距余量** `d − 2.2m` 的窗口上界（米）。
/// 窗口外的 pair 余量至少为该值，统一 capping；窗口内 pair 在余量统计里精确更新。
const SEPARATION_MARGIN_MEASURE_M: f64 = 0.8;
/// S5a：投影层「超预算缩减」迭代上限（D4.4 第 7 步：≤3 次）。
const SEPARATION_PROJECTION_ITERS: usize = 3;
/// S5a：预测层 Gauss-Seidel 迭代上限。预测层不是「缩减」门（那 ≤3 次在投影层），
/// 但同样必须有界终止；8 轮足以让多 pair 冲突在预算内重分配。
const SEPARATION_PREDICT_ITERS: usize = 8;
/// **贴边 pair 专用预测提前量**（米）。普通 pair 仍用 0.4m（2.6m 检测/收敛门）；
/// `near_pitch_wall`（≤0.25m）pair 用 0.85m（3.05m）。
///
/// **时间线与 waiver（2026-12-08/09；W=0.85 是 waiver，不是预注册）**：
/// - S3b 冻结 A 配置 **W=0.60**；S3c 新路径先在若干窗看到墙边投影不可行，按预注册网格
///   `{0.60, 0.75}` 内的「wall 按失败 state」收紧到 **W=0.75**（三窗 0/200，
///   min margin 0.0233 / 0.0617 / 0.0488m）。
/// - Stage-2 的 D2.2 停滞计时边界修正改变流后，官方 601–800 窗出现 **1 次**墙边投影
///   不可行（seed 670 t=2821.4 pair (16,20)，墙钉住 + 缺口 0.0095m；该窗
///   `below_5cm=1/200`）。
/// - **W=0.85 超出预注册网格 `{0.60, 0.75}`**；系见 seed670 后经 **owner 批准的 waiver**。
///   正式门 = **0/200 + 子步实际 min margin>0**；**5cm 是未签收的软目标**，仅如实披露。
/// - 最终三窗 0/200：401–600 / 601–800 / 801–1000 min margin
///   **0.0500 / 0.0496 / 0.0537m**；601–800 **2/200 ≤5cm**（seed674 wall 0.0496；
///   seed792 non-wall 0.0499）——W 没有降低 ≤5cm 场次（**1→2/200**，且含非 wall seed792）。
/// - 新独立确认窗 **1001–1200**（冻结后最后未用窗，不用于调参）：**0/200**，
///   min margin **0.0380m**（seed1186 wall）；below_5cm **2/200**（seed1186 wall 0.0380；
///   seed1146 non-wall 0.0481）。
/// - 硬投影门仍是 2.2m，`A_MAX·dt` 与普通 0.4m 均未动。扫描日志
///   `/tmp/s3c_w085_windows.log`、`/tmp/s3c_window_1001_1200.log`（本仓内不可自证）。
const SEPARATION_WALL_TARGET_MARGIN_M: f64 = 0.85;
/// A：通用自适应额外收敛轮上限。只对 `d_min < 2.2 + 0.1m` 的 pair 再迭代，用于把
/// 贴边/低余量 pair 推离硬门；E=6 已冻结，不再调参。
pub(crate) const SEPARATION_PREDICT_EXTRA_ITERS: usize = 6;
/// A：额外轮的目标窗口（米）——只处理 `d_min < 2.2 + 0.1m` 的 pair。
const SEPARATION_PREDICT_EXTRA_WINDOW_M: f64 = 0.1;
/// S5a harness / S3b 开放比赛交接入场时的分离缓冲（米）。2Hz 切片的发射位置恰在 2.2m；
/// 10Hz 第一个子步从零速度起步时，起步加速度会占用大部分 `A_MAX·dt`，没有余量再分离。
/// 入场清理把 pair 推到 `2.2 + 0.05`：S5a 用于 harness 初始状态，S3b 在
/// `anchor_motion_for_open_play` 的生产交接点也调用一次（报告计入 `entry_*`，不改门限）。
const SEPARATION_ENTRY_CUSHION_M: f64 = 0.05;
/// S5a：`IntegrationReport.infeasible` 明细上限；计数不受上限影响。
const SEPARATION_INFEASIBLE_EXAMPLES_MAX: usize = 64;

/// 二维向量（米或 m/s）。
pub type Vec2 = (f64, f64);

/// S5a：分离约束不可行记录（D4.4 第 7 步 / D4.5 层 3）。
///
/// `step` = `integrate_substeps` 内的子步序号（从 0 起）；`pair` = `(小 id, 大 id)`；
/// `amount_m` = 该子步结束仍未满足的间距缺口 `SEPARATION_MIN_DIST_M − d`（米）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeparationInfeasible {
    pub step: usize,
    pub pair: (usize, usize),
    pub amount_m: f64,
}

/// S5a：`integrate_substeps` 的分离预算/投影报告。
///
/// 20-seed 门的判据是 `projection_triggers == 0`（预测层应在本子步内就避免 <2.2m；
/// 投影是防御网）。`prediction_*` 与 `projection_*` 只报告，不单独作门。
#[derive(Debug, Clone, Default)]
pub struct IntegrationReport {
    /// 预测层检测次数（视野内最近距离 `<2.2m + 预注册提前量 0.4m` 的 pair·子步）。
    /// 硬门/投影门仍是 `<2.2m`；提前量只用于预测提前量（ablation 见 plan §S5a）。
    pub prediction_pairs: u64,
    /// 预测层实际写入过非零横向偏置的 pair·子步次数。
    pub prediction_corrections: u64,
    /// 预测预算分配被缩减的次数（分离优先分配或官方 `apply_separation_correction` 裁剪）。
    pub prediction_clipped: u64,
    /// A 观测：额外收敛轮中实际处理过 pair 的轮数（`iter >= SEPARATION_PREDICT_ITERS`）。
    pub prediction_extra_rounds: u64,
    /// A 观测：iter0 使用贴边专用提前量触发（wall_near 且 d_min < 2.2 + W）的 pair 次数。
    pub prediction_wall_margin_triggers: u64,
    /// A 观测：使用贴边位置连线方向修正的 pair·轮次数。
    pub prediction_line_directions: u64,
    /// A 观测：额外轮内执行的 pair-scan 次数（active/target 过滤后）。
    pub prediction_extra_pair_scans: u64,
    /// 最大的预测横向偏置向量模（m/s，裁剪前请求值）。
    pub max_prediction_bias_mps: f64,
    /// 开放比赛子步实际（投影后）最小同队间距余量（米，`d − 2.2m`；窗口 capping
    /// 见 [`SEPARATION_MARGIN_MEASURE_M`]）。报告/门读数，不参与行为。
    pub min_separation_margin_m: f64,
    /// 上述最小余量对应的同队 pair（只报告）。
    pub min_separation_margin_pair: (usize, usize),
    /// 最小余量 pair 是否贴边（`near_pitch_wall`，只报告）。
    pub min_separation_margin_wall_near: bool,
    /// 贴边 pair 的最小间距余量（米；同窗口 capping，只报告）。
    pub min_wall_separation_margin_m: f64,
    /// 投影层触发次数：积分后仍 <2.2m 的 pair·迭代（**20-seed 目标 0**）。
    /// S5a 审阅修复：iter>0 的投影也计数，不再只记 iter==0。
    pub projection_triggers: u64,
    /// 其中 iter==0 的首次触发数。
    pub projection_first: u64,
    /// 其中 iter>0 的后续触发数（说明首次修正未收敛）。
    pub projection_later: u64,
    /// 触发明细（前 [`SEPARATION_INFEASIBLE_EXAMPLES_MAX`] 条；带 step/pair/触发时缺口）。
    pub projection_trigger_examples: Vec<SeparationInfeasible>,
    /// 投影层实际应用了非零位移修正的次数。
    pub projection_corrections: u64,
    /// 投影修正被 `apply_separation_correction` 按 `A_MAX·dt` 缩减的次数。
    pub projection_clipped: u64,
    /// 单次投影修正的最大位置变化（米）。
    pub max_projection_correction_m: f64,
    /// `constraint_infeasible` 次数（投影/预测仍不可行；S5a 2Hz 只报告）。
    pub constraint_infeasible_count: u64,
    /// D4.4 第 8 步的 `constraint_infeasible` 次数：位置越界后清零法向速度会使
    /// `|Δv_total| > A_MAX·dt`（目标/运动本身非法）。此类子步的预算不可能同时满足
    /// 合法出界约束，按 design 置 `constraint_infeasible`，**单独计数**（不得静默）。
    pub boundary_infeasible_count: u64,
    /// 不可行明细（前 [`SEPARATION_INFEASIBLE_EXAMPLES_MAX`] 条；带 step/pair/量）。
    pub infeasible: Vec<SeparationInfeasible>,

    // S7B0A_TEST_ONLY_BEGIN
    // ---- S7b-0a 测试专用读数（`#[cfg(all(test))]`：生产构建不存在） ----
    /// 本子步**投影前**的目标响应终点（probe carrier；米制）。S7b-0a 的
    /// `pre_projection_predicted_x/y` 来源；只有 `SolverSegmentFlags::probe_carrier`
    /// 合法时写入。
    #[cfg(all(test))]
    pub pre_projection_predicted_end: Option<Vec2>,
    /// 本子步**投影后**的实际终点（probe carrier；米制）。S7b-0a 的
    /// `post_projection_projected_x/y` 来源。
    #[cfg(all(test))]
    pub post_projection_projected_end: Option<Vec2>,
    /// 0.5 s emitted-beat 区间（decision start→end 线性插值）的最小同队间距（米）。
    /// 由段函数在全部子步后写入（`swept_light` 真路径与诊断共用）。
    #[cfg(all(test))]
    pub min_swept_separation_m: f64,
    /// 0.1 s 子步端点的最小同队间距（米，诊断；不得替代 0.5 s 区间门）。
    #[cfg(all(test))]
    pub min_swept_substep_m: f64,
    /// `sep_dx_internal` 的分解：分离修正沿 x 的累积位移（米，攻击投影前 / pitch-x）。
    #[cfg(all(test))]
    pub separation_push_dx: f64,
    /// `sep_dx_internal` 的分解残差：目标响应重分配/缩减 + 跨子步传播
    /// （米，pitch-x；段函数保证 `sep_dx_internal = separation_push_dx - reallocation_dx`；
    /// 分解字段只报告，定义字段仍是 `sep_dx_internal`）。
    #[cfg(all(test))]
    pub reallocation_dx: f64,
    /// 全段 `sep_dx_internal = predicted_precommit_x - planned_end_x`（米，攻击投影后）。
    #[cfg(all(test))]
    pub sep_dx_internal: f64,
    /// `sep_dx_endpoint = actual_dx - planned_dx`（米，攻击投影后；只作一致性诊断）。
    #[cfg(all(test))]
    pub sep_dx_endpoint: f64,
    /// `sep_dx_internal` 是否**真实记录**（gate 1/2 的 `null` STOP 的 `--lib` 等价物）。
    /// f64 无 null；S7b-0b analyzer 必须检查本 flag，false => STOP。
    #[cfg(all(test))]
    pub sep_dx_internal_recorded: bool,
    /// `carrier_precision` 是否真的传到了 solver 的 carrier 槽位（端到端 wiring）。
    #[cfg(all(test))]
    pub carrier_precision_applied: bool,
    /// 段末球位（= post-separation carrier，米制）。
    #[cfg(all(test))]
    pub ball_post: Option<Vec2>,
    /// 段末同队端点最小余量（米，`d - 2.2`）。
    #[cfg(all(test))]
    pub endpoint_min_separation_margin_m: f64,
    /// swept-light 是否被调用（即使无需修正；端到端 wiring 证据）。
    #[cfg(all(test))]
    pub swept_light_invoked: bool,
    /// swept-light 是否实际应用了修正。
    #[cfg(all(test))]
    pub swept_light_applied: bool,
    /// swept-light 实际观察到的份额（0.12 / 0.5；未应用为 0）。
    #[cfg(all(test))]
    pub swept_light_share: f64,
    /// swept-light 修正前的向量模（米；自然接触/正对照证据）。
    #[cfg(all(test))]
    pub swept_pre_share_correction_m: f64,
    /// swept-light 修正前的请求向量（米；最恶劣 pair 的最近点 a→b 方向 × 模）。
    #[cfg(all(test))]
    pub swept_pre_share_vec: Option<Vec2>,
    /// swept-light 实际应用后 carrier 的净位移（米）。
    #[cfg(all(test))]
    pub swept_carrier_applied_delta: Option<Vec2>,
    /// swept-light 是否观察到 0.5 fallback。
    #[cfg(all(test))]
    pub swept_fallback_0_5_observed: bool,
    /// swept-light 修正后 0.5 s 区间最小间距（米；与 `min_swept_separation_m` 同口径）。
    #[cfg(all(test))]
    pub swept_interval_min_m: f64,
    /// swept-light 修正后端点最小余量（米）。
    #[cfg(all(test))]
    pub swept_endpoint_min_margin_m: f64,
    // S7B0A_TEST_ONLY_END
}

// S7B0A_TEST_ONLY_BEGIN
#[cfg(all(test))]
impl IntegrationReport {
    /// S7b-0a 访问器：投影前预测终点（米）。
    pub fn pre_projection_end(&self) -> Option<Vec2> {
        self.pre_projection_predicted_end
    }
    /// S7b-0a 访问器：投影后实际终点（米）。
    pub fn post_projection_end(&self) -> Option<Vec2> {
        self.post_projection_projected_end
    }
    /// S7b-0a 访问器：0.5 s 区间最小同队间距（米）。
    pub fn min_swept_separation(&self) -> f64 {
        self.min_swept_separation_m
    }
    /// S7b-0a 访问器：`sep_dx_internal` 分解（分离修正 x 位移，米）。
    pub fn separation_push_dx(&self) -> f64 {
        self.separation_push_dx
    }
    /// S7b-0a 访问器：`sep_dx_internal` 分解残差（重分配 + 跨子步传播，米）。
    pub fn reallocation_dx(&self) -> f64 {
        self.reallocation_dx
    }
    /// S7b-0a 访问器：全段 `sep_dx_internal`（米，攻击投影后）。
    pub fn sep_dx_internal(&self) -> f64 {
        self.sep_dx_internal
    }
    /// S7b-0a 访问器：`sep_dx_internal` 是否真实记录（false => STOP）。
    pub fn sep_dx_internal_recorded(&self) -> bool {
        self.sep_dx_internal_recorded
    }
    /// S7b-0a 访问器：`carrier_precision` 是否真的到达 solver carrier 槽位。
    pub fn carrier_precision_applied(&self) -> bool {
        self.carrier_precision_applied
    }
    /// S7b-0a 访问器：`sep_dx_endpoint`（米）。
    pub fn sep_dx_endpoint(&self) -> f64 {
        self.sep_dx_endpoint
    }
    /// S7b-0a 访问器：段末球位（米）。
    pub fn ball_post(&self) -> Option<Vec2> {
        self.ball_post
    }
    /// S7b-0a 访问器：swept-light 是否被调用（wiring）。
    pub fn swept_light_invoked(&self) -> bool {
        self.swept_light_invoked
    }
    /// S7b-0a 访问器：v12 §12.1 的 gate-bearing 读数快照。
    ///
    /// 现有字段全部保留；本方法只是给 `--lib` probe 一个稳定的具名读取面。
    pub fn gate_bearing_snapshot(&self) -> S7bGateSnapshot {
        S7bGateSnapshot {
            projection_triggers: self.projection_triggers,
            constraint_infeasible_count: self.constraint_infeasible_count,
            min_separation_margin_m: self.min_separation_margin_m,
            min_wall_separation_margin_m: self.min_wall_separation_margin_m,
            prediction_pairs: self.prediction_pairs,
            prediction_corrections: self.prediction_corrections,
            prediction_clipped: self.prediction_clipped,
            prediction_extra_rounds: self.prediction_extra_rounds,
            prediction_line_directions: self.prediction_line_directions,
            prediction_wall_margin_triggers: self.prediction_wall_margin_triggers,
            prediction_extra_pair_scans: self.prediction_extra_pair_scans,
            max_prediction_bias_mps: self.max_prediction_bias_mps,
            projection_first: self.projection_first,
            projection_later: self.projection_later,
            projection_corrections: self.projection_corrections,
            projection_clipped: self.projection_clipped,
            max_projection_correction_m: self.max_projection_correction_m,
            boundary_infeasible_count: self.boundary_infeasible_count,
        }
    }
}

/// S7b-0a：v12 §12.1 gate-bearing 字段的具名快照（测试构建）。
#[cfg(all(test))]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct S7bGateSnapshot {
    pub projection_triggers: u64,
    pub constraint_infeasible_count: u64,
    pub min_separation_margin_m: f64,
    pub min_wall_separation_margin_m: f64,
    pub prediction_pairs: u64,
    pub prediction_corrections: u64,
    pub prediction_clipped: u64,
    pub prediction_extra_rounds: u64,
    pub prediction_line_directions: u64,
    pub prediction_wall_margin_triggers: u64,
    pub prediction_extra_pair_scans: u64,
    pub max_prediction_bias_mps: f64,
    pub projection_first: u64,
    pub projection_later: u64,
    pub projection_corrections: u64,
    pub projection_clipped: u64,
    pub max_projection_correction_m: f64,
    pub boundary_infeasible_count: u64,
}
// S7B0A_TEST_ONLY_END

/// S7b-0a：生产段/求解器的显式开关（全部默认关闭；Off/default 行为逐位不变）。
///
/// `probe_carrier` 只在测试构建的 Probe 注入里设为合法 id；生产调用方一律 `-1`。
/// `carrier_precision` 只为 Probe 的 carrier 槽位打开精确到达（0.25 m）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolverSegmentFlags {
    pub probe_carrier: i32,
    pub carrier_precision: bool,
}

impl Default for SolverSegmentFlags {
    fn default() -> Self {
        SolverSegmentFlags {
            // 默认无 probe carrier（`i32::default()` 是 0，会误记 0 号球员）。
            probe_carrier: -1,
            carrier_precision: false,
        }
    }
}

// S7B0C_TEST_ONLY_BEGIN
// ===================== S7b-0c S1 / A2 probe machinery (v15.1 §3) =====================
//
// This entire span is removed by the frozen marker-strip; it exists only under
// `#[cfg(all(test))]` and never in production builds. It implements the v15.1 S1
// carrier predictive share (0.12/0.88), the canonical m/decision cap (0.10 m, with
// its derived 0.02 m/substep value), the net-applied aggregate after Gauss-Seidel,
// the remainder sign/direction rules, and the A2 align/brake-first law. The probe
// module (`crate::s7b0c_probe`) configures it per candidate/decision.
#[cfg(all(test))]
const S7B0C_KIN_EPS: f64 = 1e-9;
/// v16.1 report-only pair materiality threshold (not an `unresolved` conjunct).
#[cfg(all(test))]
const MATERIAL_PAIR_RESIDUAL_M: f64 = 1e-6;
/// v16.1 analyzer filter on recorded projection displacement (counter unchanged).
#[cfg(all(test))]
const PROJECTION_EPS_M: f64 = 1e-12;

#[cfg(all(test))]
#[derive(Debug, Clone, Default)]
pub(crate) struct S1PairRecord {
    pub pair_id: u64,
    pub substep: usize,
    pub a: usize,
    pub b: usize,
    pub carrier_is_a: bool,
    pub carrier: i32,
    pub required_correction_m: f64,
    pub v_req_mps: f64,
    pub pre_share_vec_m: Vec2,
    pub carrier_share: f64,
    pub teammate_share: f64,
    pub carrier_delta_m: Vec2,
    pub teammate_delta_m: Vec2,
    pub carrier_y_requested_m: f64,
    pub carrier_y_capped_m: f64,
    pub carrier_y_net_m: f64,
    pub carrier_y_residual_m: f64,
    pub teammate_y_remainder_sign: f64,
    /// Carrier-cap remainder absorbed by the teammate (meters, signed).
    pub absorbed_m: f64,
    pub prediction_clipped: bool,
    pub clip_remainder_projected_m: f64,
    pub clip_remainder_residual_m: f64,
    pub clip_remainder_sign: f64,
    pub clip_remainder_present: bool,
    pub cap_clipped: bool,
    pub budget_clipped: bool,
    pub projection_capped: bool,
    pub pair_infeasible: bool,
    pub wall_a: bool,
    pub wall_b: bool,
    pub pair_pre_m: f64,
    pub pair_post_m: f64,
    pub pair_trigger_m: f64,
    pub pair_below_trigger: bool,
    pub pre_min_m: f64,
    pub post_min_m: f64,
    pub swept_min_m: f64,
    pub triggered: bool,
    // ---- v16.1 §4.6 pair semantics (predicted fields are never "actual") ----
    /// Unclamped closest-approach time from the pre-correction predicted state.
    pub pair_t_close_raw_s: f64,
    /// Remaining decision horizon at this substep (`DECISION_DT - substep*SIM_DT`).
    pub pair_horizon_s: f64,
    /// Predicted eventual closest distance at `t_close_raw` (pre-correction).
    pub pair_d_close_pred_m: f64,
    /// Predicted distance at `clamp(t_close_raw, 0, H_pair)` (pre-correction).
    pub pair_d_pred_in_horizon_m: f64,
    /// Minimum ACTUAL integrated same-team distance over the decision's substeps.
    pub pair_d_actual_min_m: f64,
    /// Predicted post-correction closest distance (finalize).
    pub pair_post_pred_m: f64,
    pub pair_within_horizon: bool,
    pub pair_unresolved: bool,
    pub pair_actual_hard: bool,
    pub pair_predicted_hard: bool,
    pub pair_future_predicted: bool,
    pub material_residual: bool,
    pub projection_epsilon: bool,
}

/// S7b-0c test-only S1 decision state snapshot (read by the probe after each
/// shared segment). All lengths/units are canonical: meters, meters/decision.
#[cfg(all(test))]
#[derive(Debug, Clone, Default)]
pub(crate) struct S1DecisionState {
    pub active: bool,
    pub carrier: i32,
    pub carrier_share: f64,
    pub cap_step_m: f64,
    pub cap_total_m: f64,
    pub aggregate_m: f64,
    pub substep_net_m: Vec<f64>,
    pub carrier_substep_y_m: Vec<f64>,
    pub records: Vec<S1PairRecord>,
    pub pair_infeasible: bool,
    pub cap_violation: bool,
    pub fallback_0_5_observed: bool,
    pub align_threshold: Option<f64>,
    /// Number of Gauss-Seidel pair merges in the decision (multi-iteration evidence).
    pub merge_count: u64,
    /// Final planned state per substep used by `s7b0c_s1_finalize_pairs`
    /// (test recomputation of the predicted fields).
    pub final_planned_by_substep: Vec<([Vec2; 22], [Vec2; 22])>,
}

#[cfg(all(test))]
#[derive(Debug, Clone)]
struct S1Runtime {
    active: bool,
    carrier: i32,
    carrier_share: f64,
    cap_step_m: f64,
    cap_total_m: f64,
    substep: usize,
    aggregate_m: f64,
    decision_step_applied_m: f64,
    step_applied_m: f64,
    step_requested_m: f64,
    step_capped_m: f64,
    nominal_vel_y: f64,
    records: Vec<S1PairRecord>,
    pair_counter: u64,
    pair_infeasible: bool,
    cap_violation: bool,
    fallback_0_5_observed: bool,
    carrier_substep_y_m: Vec<f64>,
    substep_net_m: Vec<f64>,
    align_threshold: Option<f64>,
    align_carrier: i32,
    // v16.1 M1-cap: cumulative drive-level carrier-y authority (0.30 m, M1-cap only).
    drive_cap_enabled: bool,
    drive_cap_m: f64,
    drive_net_m: f64,
    drive_cap_clipped: bool,
    drive_reroute_count: u64,
    merge_count: u64,
    final_planned_by_substep: Vec<([Vec2; 22], [Vec2; 22])>,
}

#[cfg(all(test))]
impl Default for S1Runtime {
    fn default() -> Self {
        S1Runtime {
            active: false,
            carrier: -1,
            carrier_share: 0.5,
            cap_step_m: 0.02,
            cap_total_m: 0.10,
            substep: 0,
            aggregate_m: 0.0,
            decision_step_applied_m: 0.0,
            step_applied_m: 0.0,
            step_requested_m: 0.0,
            step_capped_m: 0.0,
            nominal_vel_y: 0.0,
            records: Vec::new(),
            pair_counter: 0,
            pair_infeasible: false,
            cap_violation: false,
            fallback_0_5_observed: false,
            carrier_substep_y_m: Vec::new(),
            substep_net_m: Vec::new(),
            align_threshold: None,
            align_carrier: -1,
            drive_cap_enabled: false,
            drive_cap_m: 0.0,
            drive_net_m: 0.0,
            drive_cap_clipped: false,
            drive_reroute_count: 0,
            merge_count: 0,
            final_planned_by_substep: Vec::new(),
        }
    }
}

#[cfg(all(test))]
thread_local! {
    static S7B0C_S1: std::cell::RefCell<S1Runtime> =
        std::cell::RefCell::new(S1Runtime::default());
    /// Align-only config: (probe carrier id or -1, threshold radians).
    static S7B0C_ALIGN: std::cell::Cell<(i32, f64)> = std::cell::Cell::new((-1, 0.0));
    /// Quiet scope: nominal/reference integrations must not touch S1 accounting.
    static S7B0C_QUIET: std::cell::Cell<bool> = std::cell::Cell::new(false);
}

#[cfg(all(test))]
pub(crate) fn s7b0c_align_set(carrier: i32, thresh: Option<f64>) {
    let cfg = match thresh {
        Some(t) => (carrier, t),
        None => (-1, 0.0),
    };
    S7B0C_ALIGN.with(|c| c.set(cfg));
}

#[cfg(all(test))]
pub(crate) fn s7b0c_align_get() -> (i32, Option<f64>) {
    S7B0C_ALIGN.with(|c| {
        let (id, t) = c.get();
        (id, if id >= 0 { Some(t) } else { None })
    })
}

#[cfg(all(test))]
pub(crate) fn s7b0c_quiet_set(quiet: bool) {
    S7B0C_QUIET.with(|c| c.set(quiet));
}

#[cfg(all(test))]
fn s7b0c_quiet() -> bool {
    S7B0C_QUIET.with(|c| c.get())
}

/// Probe entry: configure S1/align for one shared decision segment and reset the
/// per-decision aggregate/records. `active=false` disables S1 (A1/A2/A3-alone and
/// every production/default path).
#[cfg(all(test))]
pub(crate) fn s7b0c_s1_configure(
    active: bool,
    carrier: i32,
    carrier_share: f64,
    cap_step_m: f64,
    cap_total_m: f64,
    align_threshold: Option<f64>,
) {
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        rt.active = active;
        rt.carrier = if active { carrier } else { -1 };
        rt.carrier_share = carrier_share;
        rt.cap_step_m = cap_step_m;
        rt.cap_total_m = cap_total_m;
        rt.substep = 0;
        rt.aggregate_m = 0.0;
        rt.decision_step_applied_m = 0.0;
        rt.step_applied_m = 0.0;
        rt.step_requested_m = 0.0;
        rt.step_capped_m = 0.0;
        rt.nominal_vel_y = 0.0;
        rt.records.clear();
        rt.pair_infeasible = false;
        rt.cap_violation = false;
        rt.fallback_0_5_observed = false;
        rt.carrier_substep_y_m.clear();
        rt.substep_net_m.clear();
        rt.merge_count = 0;
        rt.final_planned_by_substep.clear();
        rt.align_threshold = align_threshold;
        rt.align_carrier = if align_threshold.is_some() { carrier } else { -1 };
    });
    s7b0c_align_set(
        if align_threshold.is_some() && carrier >= 0 {
            carrier
        } else {
            -1
        },
        align_threshold,
    );
}

/// Probe entry: clear probe config after a segment (so identity/other tests are
/// never affected by a previous probe run).
#[cfg(all(test))]
pub(crate) fn s7b0c_s1_clear() {
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        rt.active = false;
        rt.carrier = -1;
        rt.align_threshold = None;
        rt.align_carrier = -1;
        rt.records.clear();
    });
    s7b0c_align_set(-1, None);
}

#[cfg(all(test))]
pub(crate) fn s7b0c_s1_take_decision_state() -> S1DecisionState {
    S7B0C_S1.with(|r| {
        let rt = r.borrow();
        S1DecisionState {
            active: rt.active,
            carrier: rt.carrier,
            carrier_share: rt.carrier_share,
            cap_step_m: rt.cap_step_m,
            cap_total_m: rt.cap_total_m,
            aggregate_m: rt.aggregate_m,
            substep_net_m: rt.substep_net_m.clone(),
            carrier_substep_y_m: rt.carrier_substep_y_m.clone(),
            records: rt.records.clone(),
            pair_infeasible: rt.pair_infeasible,
            cap_violation: rt.cap_violation,
            fallback_0_5_observed: rt.fallback_0_5_observed,
            align_threshold: s7b0c_align_get().1,
            merge_count: rt.merge_count,
            final_planned_by_substep: rt.final_planned_by_substep.clone(),
        }
    })
}

#[cfg(all(test))]
pub(crate) fn s7b0c_s1_budget_snapshot() -> (f64, f64, bool, bool) {
    S7B0C_S1.with(|r| {
        let rt = r.borrow();
        (
            rt.aggregate_m,
            rt.step_applied_m,
            rt.pair_infeasible,
            rt.cap_violation,
        )
    })
}

/// v16.1 M1-cap: arm/disarm the drive-level cumulative carrier-y cap. `reset=true`
/// starts a new drive. The per-decision 0.10 m cap and the total 0.80 m guard are
/// unchanged; this is an additional, M1-cap-only authority on the drive.
#[cfg(all(test))]
pub(crate) fn s7b0c_s1_set_drive_cap(cap_m: Option<f64>, reset: bool) {
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        match cap_m {
            Some(c) if c > 0.0 => {
                if !rt.drive_cap_enabled || (rt.drive_cap_m - c).abs() > 1e-15 {
                    rt.drive_net_m = 0.0;
                    rt.drive_cap_clipped = false;
                    rt.drive_reroute_count = 0;
                }
                rt.drive_cap_enabled = true;
                rt.drive_cap_m = c;
            }
            _ => {
                rt.drive_cap_enabled = false;
                rt.drive_cap_m = 0.0;
                rt.drive_net_m = 0.0;
                rt.drive_cap_clipped = false;
                rt.drive_reroute_count = 0;
            }
        }
        if reset {
            rt.drive_net_m = 0.0;
            rt.drive_cap_clipped = false;
            rt.drive_reroute_count = 0;
        }
    });
}

/// v16.1 M1-cap snapshot: (cumulative signed net y m, remaining m, clipped, reroutes).
#[cfg(all(test))]
pub(crate) fn s7b0c_s1_drive_snapshot() -> (f64, f64, bool, u64) {
    S7B0C_S1.with(|r| {
        let rt = r.borrow();
        let remaining = if rt.drive_cap_enabled {
            (rt.drive_cap_m - rt.drive_net_m.abs()).max(0.0)
        } else {
            f64::NAN
        };
        (
            rt.drive_net_m,
            remaining,
            rt.drive_cap_clipped,
            rt.drive_reroute_count,
        )
    })
}

#[cfg(all(test))]
fn s7b0c_s1_enabled() -> bool {
    S7B0C_S1.with(|r| r.borrow().active)
}

/// True when the probe carrier participates in this pair and S1 is active.
#[cfg(all(test))]
fn s7b0c_s1_should_handle(a: usize, b: usize) -> bool {
    S7B0C_S1.with(|r| {
        let rt = r.borrow();
        !s7b0c_quiet()
            && rt.active
            && rt.carrier >= 0
            && (rt.carrier as usize == a || rt.carrier as usize == b)
    })
}

#[cfg(all(test))]
fn s7b0c_s1_begin_substep(nominal: &[MotionState; 22]) {
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        if s7b0c_quiet() || !rt.active || rt.carrier < 0 || (rt.carrier as usize) >= 22 {
            return;
        }
        rt.nominal_vel_y = nominal[rt.carrier as usize].vel_mps.1;
        rt.step_applied_m = 0.0;
        rt.step_requested_m = 0.0;
        rt.step_capped_m = 0.0;
    });
}

#[cfg(all(test))]
fn s7b0c_s1_finalize_pairs(planned_pos: &[Vec2; 22], planned_vel: &[Vec2; 22]) {
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        if !rt.active {
            return;
        }
        rt.final_planned_by_substep.push((*planned_pos, *planned_vel));
        let substep = rt.substep;
        let mut substep_infeasible = false;
        for p in rt.records.iter_mut().filter(|p| p.substep == substep) {
            let (_, d_min_sq) = closest_approach_sq(
                planned_pos[p.a],
                planned_pos[p.b],
                planned_vel[p.a],
                planned_vel[p.b],
            );
            let d_min = d_min_sq.max(0.0).sqrt();
            p.pair_post_m = d_min;
            // §4.6 predicted fields are recomputed from the substep's FINAL
            // planned state after all Gauss-Seidel iterations. The per-iteration
            // values written by `s7b0c_s1_apply_pair` are provisional; using
            // them with the final state can miss a final predicted-hard pair.
            let rel_p = sub(planned_pos[p.b], planned_pos[p.a]);
            let rel_v = sub(planned_vel[p.b], planned_vel[p.a]);
            let vv = dot(rel_v, rel_v);
            let t_raw = if vv <= 1e-18 {
                0.0
            } else {
                -dot(rel_p, rel_v) / vv
            };
            let d_close = norm(add(rel_p, scale(rel_v, t_raw)));
            let h_pair = p.pair_horizon_s;
            let within = t_raw >= 0.0 && t_raw <= h_pair;
            let t_post = t_raw.clamp(0.0, h_pair);
            let d_post = norm(add(rel_p, scale(rel_v, t_post)));
            p.pair_t_close_raw_s = t_raw;
            p.pair_d_close_pred_m = d_close;
            p.pair_d_pred_in_horizon_m = d_post;
            p.pair_within_horizon = within;
            p.pair_future_predicted =
                t_raw > h_pair && d_close < crate::SAME_TEAM_MIN_DIST_M - 1e-9;
            p.pair_post_pred_m = d_post;
            p.post_min_m = d_min;
            p.swept_min_m = p.swept_min_m.min(d_min);
            p.pair_below_trigger = d_min + 1e-9 < p.pair_trigger_m;
            let hard_fail = d_min < crate::SAME_TEAM_MIN_DIST_M - 1e-9;
            p.pair_unresolved = d_post < crate::SAME_TEAM_MIN_DIST_M - 1e-9;
            p.pair_predicted_hard = within
                && d_post < crate::SAME_TEAM_MIN_DIST_M - 1e-9
                && p.pair_unresolved;
            let material_residual = p.clip_remainder_residual_m
                > 0.5 * p.required_correction_m.max(1e-6);
            let clipped_unmet = p.pair_below_trigger
                && (p.cap_clipped || p.projection_capped || material_residual);
            p.pair_infeasible |= hard_fail || clipped_unmet;
            substep_infeasible |= p.pair_infeasible;
        }
        rt.pair_infeasible |= substep_infeasible;
    });
}

#[cfg(all(test))]
fn s7b0c_s1_end_substep(
    planned_vel: &[Vec2; 22],
    _nominal: &[MotionState; 22],
    dt: f64,
) {
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        if s7b0c_quiet() {
            return;
        }
        if !rt.active || rt.carrier < 0 || (rt.carrier as usize) >= 22 {
            rt.substep += 1;
            return;
        }
        let cid = rt.carrier as usize;
        // Net applied after all Gauss-Seidel iterations: final planned velocity y minus
        // the pre-prediction nominal velocity y, converted with *dt.
        let net_m = (planned_vel[cid].1 - rt.nominal_vel_y) * dt;
        rt.step_applied_m = net_m.abs();
        rt.substep_net_m.push(net_m);
        rt.aggregate_m += net_m.abs();
        if rt.drive_cap_enabled {
            rt.drive_net_m += net_m;
        }
        if net_m.abs() > rt.cap_step_m + S7B0C_KIN_EPS {
            rt.cap_violation = true;
        }
        if rt.aggregate_m > rt.cap_total_m + S7B0C_KIN_EPS {
            rt.cap_violation = true;
        }
        if rt.step_applied_m > rt.cap_step_m + S7B0C_KIN_EPS {
            rt.cap_violation = true;
        }
        rt.decision_step_applied_m += rt.step_applied_m;
        rt.substep += 1;
    });
}

/// v16.1 §4.6: record the ACTUAL integrated same-team pair distance at this
/// substep (after projection), separately from the predicted closest approach.
/// The pair's `pair_d_actual_min_m` is the minimum over the decision's substeps.
#[cfg(all(test))]
fn s7b0c_s1_record_actual_pair_distances(states: &[MotionState; 22]) {
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        if s7b0c_quiet() || !rt.active {
            return;
        }
        // `plan_predictive_separation` increments `rt.substep` at its end, so the
        // records just produced for this substep carry `rt.substep - 1`.
        let mut substep = rt.substep.saturating_sub(1);
        if !rt.records.iter().any(|p| p.substep == substep) {
            substep = rt.substep;
        }
        for p in rt.records.iter_mut().filter(|p| p.substep == substep) {
            let d = dist(states[p.a].pos_m, states[p.b].pos_m);
            if d < p.pair_d_actual_min_m {
                p.pair_d_actual_min_m = d;
            }
            p.pair_actual_hard = p.pair_d_actual_min_m < crate::SAME_TEAM_MIN_DIST_M - 1e-9;
        }
    });
}

#[cfg(all(test))]
fn s7b0c_record_carrier_substep_y(probe_carrier: i32, states: &[MotionState; 22]) {
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        if s7b0c_quiet()
            || !rt.active
            || probe_carrier < 0
            || (probe_carrier as usize) >= states.len()
        {
            return;
        }
        rt.carrier_substep_y_m.push(states[probe_carrier as usize].pos_m.1);
    });
}


#[cfg(all(test))]
fn s7b0c_maybe_aligned_step(
    state: &MotionState,
    target: Vec2,
    dt: f64,
    precision_arrive: bool,
    is_probe_carrier: bool,
    step_out: StepOutcome,
) -> StepOutcome {
    if !is_probe_carrier {
        return step_out;
    }
    let thresh = S7B0C_ALIGN.with(|c| {
        let (cid, t) = c.get();
        if cid >= 0 {
            Some(t)
        } else {
            None
        }
    });
    match thresh {
        Some(t) => s7b0c_step_motion_aligned(state, target, dt, precision_arrive, t),
        None => step_out,
    }
}

#[cfg(all(test))]
pub(crate) fn s7b0c_cap_y_for_test(req_y_v: f64, dt: f64, cap_m: f64) -> (f64, f64) {
    let cap_v = if dt > 1e-12 { cap_m / dt } else { 0.0 };
    let capped = clamp(req_y_v, -cap_v, cap_v);
    (capped, req_y_v - capped)
}

#[cfg(all(test))]
pub(crate) fn s7b0c_align_step_for_test(
    state: &MotionState,
    target: Vec2,
    dt: f64,
    precision_arrive: bool,
    thresh: f64,
) -> StepOutcome {
    s7b0c_step_motion_aligned(state, target, dt, precision_arrive, thresh)
}

/// v16.1 test accessor: one M1 substep (stats are recorded when configured).
#[cfg(all(test))]
pub(crate) fn s7b0c_v16_step_m1_for_test(
    state: &MotionState,
    target: Vec2,
    dt: f64,
    precision_arrive: bool,
) -> StepOutcome {
    s7b0c_v16_step_m1(state, target, dt, precision_arrive, 0.15)
}

/// A2 align/brake-first: an exact copy of [`step_motion`] with one extra rule:
/// when `|theta_err| > ALIGN_THRESH` and `speed > V_REVERSE`, `v_des = 0` (brake in
/// place). Heading stays solver-derived; no position/velocity/heading write.
#[cfg(all(test))]
fn s7b0c_step_motion_aligned(
    state: &MotionState,
    target: Vec2,
    dt: f64,
    precision_arrive: bool,
    align_thresh: f64,
) -> StepOutcome {
    let vel_before = state.vel_mps;
    let speed = norm(vel_before);
    if !(dt > 0.0) {
        return StepOutcome {
            state: *state,
            v_des: 0.0,
            turn_allowed: true,
            accel_cmd: 0.0,
            motion_delta_v: (0.0, 0.0),
            motion_clipped: false,
            motion_clip_rate: 0.0,
            boundary_reset: false,
            constraint_infeasible: false,
        };
    }
    let d = dist(state.pos_m, target);
    let r = if precision_arrive {
        PRECISION_ARRIVE_RADIUS_M
    } else {
        ARRIVE_RADIUS_M
    };
    let mut v_des = if d <= r {
        0.0
    } else {
        (2.0 * A_BRAKE * (d - r))
            .sqrt()
            .min(state.mode.speed_cap())
            .min(V_MAX)
    };
    let dir = (target.1 - state.pos_m.1).atan2(target.0 - state.pos_m.0);
    let theta_err = wrap_angle(dir - state.heading);
    let mut turn_allowed = true;
    if theta_err.abs() > FRAC_PI_2 && speed > V_REVERSE {
        v_des = 0.0;
        turn_allowed = false;
    }
    // A2: align/brake-first before translating.
    if theta_err.abs() > align_thresh && speed > V_REVERSE {
        v_des = 0.0;
    }
    let mut heading = state.heading;
    if turn_allowed {
        let omega_max = MAX_TURN_RATE.min(A_LAT / speed.max(V_REVERSE));
        heading += clamp(theta_err, -omega_max * dt, omega_max * dt);
    }
    let accel_cmd = clamp(
        v_des - speed,
        -A_BRAKE * dt,
        A0 * (1.0 - speed / S0) * dt,
    );
    let speed_next = (speed + accel_cmd).max(0.0);
    let vel_cmd = (speed_next * heading.cos(), speed_next * heading.sin());
    let motion = budget_clip(sub(vel_cmd, vel_before), dt);
    let vel_after = add(vel_before, motion.dv);
    let speed_after = norm(vel_after);
    let heading_after = if speed_after > V_EPS {
        vel_after.1.atan2(vel_after.0)
    } else {
        heading
    };
    let pos_after = (
        state.pos_m.0 + vel_after.0 * dt,
        state.pos_m.1 + vel_after.1 * dt,
    );
    let boundary = resolve_boundary(pos_after, vel_after, vel_before, dt);
    let speed_final = norm(boundary.vel);
    let heading_final = if speed_final > V_EPS {
        boundary.vel.1.atan2(boundary.vel.0)
    } else {
        heading_after
    };
    StepOutcome {
        state: MotionState {
            pos_m: boundary.pos,
            vel_mps: boundary.vel,
            heading: heading_final,
            mode: state.mode,
        },
        v_des,
        turn_allowed,
        accel_cmd,
        motion_delta_v: motion.dv,
        motion_clipped: motion.clipped,
        motion_clip_rate: motion.clip_rate,
        boundary_reset: boundary.boundary_reset,
        constraint_infeasible: boundary.constraint_infeasible,
    }
}

/// One side of a pair through the existing prioritized-budget + official-gate path.
/// Returns (applied velocity delta, scaled, gate_clipped).
#[cfg(all(test))]
fn s7b0c_apply_side(
    id: usize,
    delta: Vec2,
    dt: f64,
    planned_pos: &mut [Vec2; 22],
    planned_vel: &mut [Vec2; 22],
    vel_before: &[Vec2; 22],
    report: &mut IntegrationReport,
) -> (Vec2, bool, bool) {
    let target_part = sub(planned_vel[id], vel_before[id]);
    let (new_delta, scaled) = prioritized_budget_delta(target_part, delta, A_MAX * dt);
    let gate = apply_separation_correction(vel_before[id], vel_before[id], new_delta, dt);
    if !gate.feasible {
        return ((0.0, 0.0), scaled, false);
    }
    if scaled || gate.clipped {
        report.prediction_clipped += 1;
    }
    let change = sub(gate.vel_final, planned_vel[id]);
    if norm(change) > 0.0 {
        planned_pos[id] = metric::clamp_to_pitch_m(add(planned_pos[id], scale(change, dt)));
        planned_vel[id] = gate.vel_final;
        report.prediction_corrections += 1;
    }
    (change, scaled, gate.clipped)
}

#[cfg(all(test))]
fn sign_of(v: f64) -> f64 {
    if v > 1e-12 {
        1.0
    } else if v < -1e-12 {
        -1.0
    } else {
        0.0
    }
}

#[cfg(all(test))]
fn unit_of(v: Vec2) -> Vec2 {
    let n = norm(v);
    if n > 1e-12 {
        scale(v, 1.0 / n)
    } else {
        (0.0, 0.0)
    }
}

/// Apply the v15.1 S1 pair law for a carrier-involving pair. Called instead of the
/// default `(0.5,0.5)` loop body when S1 is active, so no share is ever silently
/// overwritten by a later pair: the aggregate is the net applied correction after
/// Gauss-Seidel, and every cap/remainder is recorded per pair.
#[cfg(all(test))]
pub(crate) fn s7b0c_lost_remainder_for_test(requested_y: f64, applied_y: f64) -> bool {
    // True lost remainder: applied in the same direction, smaller magnitude
    // (or zero). Over-application past zero in the opposite direction is not lost.
    requested_y.abs() > 1e-9
        && applied_y.abs() < requested_y.abs() - 1e-12
        && applied_y * requested_y >= 0.0
}

#[cfg(all(test))]
pub(crate) fn s7b0c_merge_pair_record_for_test(
    existing: &mut S1PairRecord,
    record: S1PairRecord,
) {
    s7b0c_merge_pair_record(existing, record);
}

#[cfg(all(test))]
fn s7b0c_merge_pair_record(existing: &mut S1PairRecord, record: S1PairRecord) {
    existing.required_correction_m =
        existing.required_correction_m.max(record.required_correction_m);
    existing.carrier_y_requested_m =
        existing.carrier_y_requested_m.max(record.carrier_y_requested_m.abs());
    existing.carrier_y_capped_m =
        existing.carrier_y_capped_m.max(record.carrier_y_capped_m.abs());
    existing.carrier_y_net_m += record.carrier_y_net_m;
    existing.carrier_y_residual_m =
        existing.carrier_y_residual_m.max(record.carrier_y_residual_m);
    existing.clip_remainder_projected_m = existing
        .clip_remainder_projected_m
        .max(record.clip_remainder_projected_m.abs());
    existing.clip_remainder_residual_m = existing
        .clip_remainder_residual_m
        .max(record.clip_remainder_residual_m);
    existing.carrier_delta_m.0 += record.carrier_delta_m.0;
    existing.carrier_delta_m.1 += record.carrier_delta_m.1;
    existing.teammate_delta_m.0 += record.teammate_delta_m.0;
    existing.teammate_delta_m.1 += record.teammate_delta_m.1;
    existing.absorbed_m += record.absorbed_m;
    // Preserve the coherent remainder sign from the iteration that produced the
    // cap/clip remainder; later iterations may see a zero remainder.
    if record.cap_clipped && record.teammate_y_remainder_sign.abs() > 0.0 {
        existing.teammate_y_remainder_sign = record.teammate_y_remainder_sign;
    }
    if record.clip_remainder_present {
        existing.clip_remainder_sign = record.clip_remainder_sign;
        existing.clip_remainder_present = true;
    }
    existing.prediction_clipped |= record.prediction_clipped;
    existing.cap_clipped |= record.cap_clipped;
    existing.budget_clipped |= record.budget_clipped;
    existing.projection_capped |= record.projection_capped;
    existing.pair_infeasible |= record.pair_infeasible;
    existing.pair_post_m = record.pair_post_m;
    existing.pair_trigger_m = record.pair_trigger_m;
    existing.pair_below_trigger |= record.pair_below_trigger;
    existing.post_min_m = existing.post_min_m.min(record.post_min_m);
    existing.swept_min_m = existing.swept_min_m.min(record.swept_min_m);
    // Keep the latest predicted values; `s7b0c_s1_finalize_pairs` recomputes
    // them from the final planned state after the last Gauss-Seidel iteration.
    existing.pair_t_close_raw_s = record.pair_t_close_raw_s;
    existing.pair_d_close_pred_m = record.pair_d_close_pred_m;
    existing.pair_d_pred_in_horizon_m = record.pair_d_pred_in_horizon_m;
    existing.pair_within_horizon = record.pair_within_horizon;
    existing.pair_future_predicted = record.pair_future_predicted;
}

#[cfg(all(test))]
#[allow(clippy::too_many_arguments)]
fn s7b0c_s1_apply_pair(
    a: usize,
    b: usize,
    dir_a: Vec2,
    dir_b: Vec2,
    v_req: f64,
    dt: f64,
    wall_near: bool,
    movable_a: bool,
    movable_b: bool,
    fallback_share_a: f64,
    fallback_share_b: f64,
    pair_trigger_m: f64,
    d_min_sq: f64,
    planned_pos: &mut [Vec2; 22],
    planned_vel: &mut [Vec2; 22],
    vel_before: &[Vec2; 22],
    report: &mut IntegrationReport,
) {
    let (
        carrier,
        carrier_share,
        cap_step_m,
        cap_total_m,
        aggregate_m,
        nominal_vel_y,
        substep,
        mut cap_violation,
        drive_cap_enabled,
        drive_cap_m,
        drive_net_m,
    ) = S7B0C_S1.with(|r| {
        let rt = r.borrow();
        (
            rt.carrier,
            rt.carrier_share,
            rt.cap_step_m,
            rt.cap_total_m,
            rt.aggregate_m,
            rt.nominal_vel_y,
            rt.substep,
            rt.cap_violation,
            rt.drive_cap_enabled,
            rt.drive_cap_m,
            rt.drive_net_m,
        )
    });
    if carrier < 0 || (carrier as usize) >= 22 {
        return;
    }
    let cid = carrier as usize;
    let carrier_is_a = cid == a;
    let tid = if carrier_is_a { b } else { a };
    let (dir_c, dir_t) = if carrier_is_a {
        (dir_a, dir_b)
    } else {
        (dir_b, dir_a)
    };
    // Wall/frozen overrides keep the existing (1,0)/(0,1) rule; otherwise S1 sets
    // the carrier share 0.12 / teammate 0.88.
    let (share_c, share_t) = if movable_a && movable_b {
        (carrier_share, 1.0 - carrier_share)
    } else if carrier_is_a {
        (fallback_share_a, fallback_share_b)
    } else {
        (fallback_share_b, fallback_share_a)
    };
    let pre_a = planned_pos[a];
    let pre_b = planned_pos[b];
    let pair_pre_m = d_min_sq.max(0.0).sqrt();
    let required_correction_m = (pair_trigger_m - pair_pre_m).max(0.0);

    let requested_c = scale(dir_c, v_req * share_c);
    let mut requested_t = scale(dir_t, v_req * share_t);
    // Net-applied progress after Gauss-Seidel, not the sum of per-iteration
    // requests. The cap is enforced on the final net carrier-y authority.
    let current_net_m =
        (planned_vel[cid].1 - nominal_vel_y) * dt;
    let remaining_total_m =
        (cap_total_m - aggregate_m - current_net_m.abs()).max(0.0);
    let mut cap_m = (cap_step_m - current_net_m.abs()).min(remaining_total_m).max(0.0);
    // v16.1 M1-cap: additional cumulative drive-level authority (0.30 m).
    let drive_remaining_m = if drive_cap_enabled {
        (drive_cap_m - drive_net_m.abs()).max(0.0)
    } else {
        f64::INFINITY
    };
    cap_m = cap_m.min(drive_remaining_m);
    let cap_v = if dt > 1e-12 { cap_m / dt } else { 0.0 };
    let req_y_v = requested_c.1;
    let cap_y_v = clamp(req_y_v, -cap_v, cap_v);
    let rem_y_v = req_y_v - cap_y_v;
    let cap_clipped = (req_y_v - cap_y_v).abs() > 1e-12;
    let delta_c = (requested_c.0, cap_y_v);
    // Capped carrier-y remainder goes to the teammate with the opposite sign.
    requested_t.1 -= rem_y_v;
    let teammate_y_remainder_sign = sign_of(-rem_y_v);

    let (applied_c, scaled_c, gate_clipped_c) = s7b0c_apply_side(
        cid,
        delta_c,
        dt,
        planned_pos,
        planned_vel,
        vel_before,
        report,
    );
    let base_teammate_y_v = requested_t.1 + rem_y_v;
    let (applied_t, scaled_t, gate_clipped_t) = s7b0c_apply_side(
        tid,
        requested_t,
        dt,
        planned_pos,
        planned_vel,
        vel_before,
        report,
    );
    let absorbed_m = (applied_t.1 - base_teammate_y_v) * dt;
    // Teammate clip remainder: r_t = requested_y - applied_y (velocity). Reassign to
    // the carrier along the carrier separation direction u_c, within the aggregate cap.
    let r_t_v = requested_t.1 - applied_t.1;
    let mut projected_m = 0.0f64;
    let mut projected_capped_m = 0.0f64;
    let mut residual_m = 0.0f64;
    let mut applied_rem = (0.0, 0.0);
    let mut budget_clipped = scaled_c || scaled_t || gate_clipped_c || gate_clipped_t;
    let mut proj_capped = false;
    // Per-pair infeasibility only: never inherit an earlier pair's/ substep's
    // hard pair state into this clean pair record.
    let pair_infeasible = false;
    let u_c = unit_of(dir_c);
    // A clipped remainder exists only when the teammate received less correction
    // in its requested direction than requested (same sign). Gauss-Seidel
    // over-application (applied beyond requested) is not a clipped remainder and
    // must not be projected or write a clip sign.
    let clip_remainder_present = requested_t.1.abs() > 1e-9
        && applied_t.1.abs() < requested_t.1.abs() - 1e-12
        && applied_t.1 * requested_t.1 >= 0.0;
    if clip_remainder_present && u_c.1.abs() > 1e-9 {
        // Signed vector projection of the lost teammate y correction onto u_c.
        // No division by u_c.y: if u_c.y == 0 the projection is legitimately 0.
        let shortfall_vec = (0.0, r_t_v);
        let proj_v = dot(shortfall_vec, u_c);
        let own_used_m = cap_y_v.abs() * dt;
        let net_after_own_m = (current_net_m.abs() + cap_y_v.abs() * dt).min(cap_step_m);
        let remaining2_m = (cap_step_m - net_after_own_m)
            .min(
                cap_total_m
                    - aggregate_m
                    - net_after_own_m,
            )
            .max(0.0);
        let cap2_m = remaining2_m;
        let cap2_v = if dt > 1e-12 && u_c.1.abs() > 1e-12 {
            cap2_m / (dt * u_c.1.abs())
        } else {
            f64::INFINITY
        };
        let proj_cap_v = clamp(proj_v, -cap2_v, cap2_v);
        proj_capped = (proj_v - proj_cap_v).abs() > 1e-12;
        let delta_rem = scale(u_c, proj_cap_v);
        let requested_rem = scale(u_c, proj_v);
        let (applied_r, scaled_r, gate_clipped_r) = s7b0c_apply_side(
            cid,
            delta_rem,
            dt,
            planned_pos,
            planned_vel,
            vel_before,
            report,
        );
        budget_clipped |= scaled_r || gate_clipped_r || proj_capped;
        applied_rem = applied_r;
        projected_m = requested_rem.1 * dt;
        projected_capped_m = delta_rem.1 * dt;
        residual_m = norm(sub(requested_rem, applied_r)) * dt;
    }
    // pair_post_m / pair_below_trigger / pair_infeasible are finalized at the end
    // of the substep over all Gauss-Seidel iterations (see s7b0c_s1_finalize_pairs).
    let pair_post_m = pair_pre_m;
    let pair_below_trigger = false;
    let carrier_requested_m = req_y_v * dt + projected_m;
    let carrier_capped_m = cap_y_v * dt + projected_capped_m;
    let carrier_net_m = applied_c.1 * dt + applied_rem.1 * dt;
    let carrier_residual_m = carrier_requested_m - carrier_net_m;
    let prediction_clipped = cap_clipped || budget_clipped;
    // v16.1 §4.6 predicted semantics: raw unclamped t* and the in-horizon
    // predicted distance, kept separate from the actual integrated minimum.
    let pair_horizon_s = (DECISION_DT - substep as f64 * SIM_DT).max(0.0);
    let rel_p = sub(planned_pos[b], planned_pos[a]);
    let rel_v = sub(planned_vel[b], planned_vel[a]);
    let vv = dot(rel_v, rel_v);
    let pair_t_close_raw_s = if vv <= 1e-18 {
        0.0
    } else {
        -dot(rel_p, rel_v) / vv
    };
    let pair_d_close_pred_m = norm(add(rel_p, scale(rel_v, pair_t_close_raw_s)));
    let pair_within_horizon =
        pair_t_close_raw_s >= 0.0 && pair_t_close_raw_s <= pair_horizon_s;
    let t_clamped = pair_t_close_raw_s.clamp(0.0, pair_horizon_s);
    let pair_d_pred_in_horizon_m = norm(add(rel_p, scale(rel_v, t_clamped)));
    let pair_future_predicted = pair_t_close_raw_s > pair_horizon_s
        && pair_d_close_pred_m < crate::SAME_TEAM_MIN_DIST_M - 1e-9;
    let drive_cap_reroute = drive_cap_enabled
        && cap_m <= 1e-12
        && req_y_v.abs() > 1e-12;
    // Pair id is stable across Gauss-Seidel iterations of the same substep/pair.
    let pair_id = S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        // Carrier-y authority only: the teammate's applied y is not part of the cap.
        rt.step_requested_m += req_y_v.abs() * dt;
        if let Some(existing) = rt
            .records
            .iter()
            .find(|p| p.substep == substep && p.a == a && p.b == b)
        {
            existing.pair_id
        } else {
            let id = rt.pair_counter;
            rt.pair_counter += 1;
            id
        }
    });
    let record = S1PairRecord {
        pair_id,
        substep,
        a,
        b,
        carrier_is_a,
        carrier,
        required_correction_m,
        v_req_mps: v_req,
        pre_share_vec_m: scale(dir_c, v_req * dt),
        carrier_share: share_c,
        teammate_share: share_t,
        carrier_delta_m: (applied_c.0 * dt + applied_rem.0 * dt, carrier_net_m),
        teammate_delta_m: (applied_t.0 * dt, applied_t.1 * dt),
        carrier_y_requested_m: carrier_requested_m,
        carrier_y_capped_m: carrier_capped_m,
        carrier_y_net_m: carrier_net_m,
        carrier_y_residual_m: carrier_residual_m,
        teammate_y_remainder_sign,
        absorbed_m,
        prediction_clipped,
        clip_remainder_projected_m: projected_m,
        clip_remainder_residual_m: residual_m,
        // Sign of the teammate's truly lost y correction (clipped remainder),
        // opposite the raw carrier request. Over-application writes 0.
        clip_remainder_sign: if clip_remainder_present {
            sign_of(r_t_v)
        } else {
            0.0
        },
        clip_remainder_present,
        cap_clipped,
        budget_clipped,
        projection_capped: proj_capped,
        pair_infeasible,
        wall_a: near_pitch_wall(pre_a),
        wall_b: near_pitch_wall(pre_b),
        pair_pre_m,
        pair_post_m,
        pair_trigger_m,
        pair_below_trigger,
        pre_min_m: pair_pre_m,
        post_min_m: pair_post_m,
        swept_min_m: pair_pre_m.min(pair_post_m),
        triggered: true,
        pair_t_close_raw_s,
        pair_horizon_s,
        pair_d_close_pred_m,
        pair_d_pred_in_horizon_m,
        pair_d_actual_min_m: f64::INFINITY,
        pair_post_pred_m: f64::NAN,
        pair_within_horizon,
        pair_unresolved: false,
        pair_actual_hard: false,
        pair_predicted_hard: false,
        pair_future_predicted,
        material_residual: residual_m > MATERIAL_PAIR_RESIDUAL_M,
        projection_epsilon: projected_m.abs() <= PROJECTION_EPS_M
            && projected_capped_m.abs() <= PROJECTION_EPS_M,
    };
    S7B0C_S1.with(|r| {
        let mut rt = r.borrow_mut();
        if let Some(idx) = rt
            .records
            .iter()
            .position(|p| p.substep == substep && p.a == a && p.b == b)
        {
            let existing = &mut rt.records[idx];
            s7b0c_merge_pair_record(existing, record);
            rt.merge_count += 1;
        } else {
            rt.records.push(record);
        }
        // Decision-level infeasibility is set by finalize from per-pair records;
        // do not feed it back into later pair records.
        rt.cap_violation = cap_violation || rt.cap_violation;
        if rt.step_applied_m > rt.cap_step_m + S7B0C_KIN_EPS {
            rt.cap_violation = true;
        }
        if drive_cap_reroute {
            rt.drive_cap_clipped = true;
            rt.drive_reroute_count += 1;
        }
        let _ = wall_near;
    });
}

// ===================== v16.1 M1 two-phase align machinery =====================
//
// Inside the same S7B0C test-only span: stripped from production and never
// active unless the fresh v16.1 probe module configures it. M1: speed-independent
// `v_des=0` while `|theta_err| > ALIGN_THRESH`; Phase A brakes straight
// (`turn_allowed=false`), Phase B turns in place at `speed <= V_EPS`, Phase C
// translates with `turn_allowed=false`. `ALIGN_HYST=0`; chatter is counted.
#[cfg(all(test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum V16AlignMode {
    M1,
    /// M1-C control: v15.1 speed-gated align + turn-while-moving (`C_TURN_recorded`).
    LegacyA2,
}

#[cfg(all(test))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct V16DecisionStats {
    pub active: bool,
    /// 0 none, 1 Phase A, 2 Phase B, 3 Phase C (first substep).
    pub phase_first: u8,
    pub align_active: bool,
    pub align_transitions: u32,
    pub turn_phase_speed_max: f64,
    pub time_to_align_s: f64,
    pub v_des_first: f64,
    pub theta_err_first: f64,
    pub speed_start: f64,
    pub substeps: u32,
    pub phase_a_substeps: u32,
    pub phase_b_substeps: u32,
    pub phase_c_substeps: u32,
    pub heading_changes: u32,
    pub elapsed_s: f64,
    pub prev_aligning: i8,
}

#[cfg(all(test))]
impl Default for V16DecisionStats {
    fn default() -> Self {
        V16DecisionStats {
            active: false,
            phase_first: 0,
            align_active: false,
            align_transitions: 0,
            turn_phase_speed_max: 0.0,
            time_to_align_s: f64::NAN,
            v_des_first: 0.0,
            theta_err_first: 0.0,
            speed_start: 0.0,
            substeps: 0,
            phase_a_substeps: 0,
            phase_b_substeps: 0,
            phase_c_substeps: 0,
            heading_changes: 0,
            elapsed_s: 0.0,
            prev_aligning: -1,
        }
    }
}

#[cfg(all(test))]
#[derive(Debug, Clone, Copy)]
struct V16Runtime {
    active: bool,
    carrier: i32,
    mode: V16AlignMode,
    thresh: f64,
    omega: f64,
    record_stats: bool,
}

#[cfg(all(test))]
impl Default for V16Runtime {
    fn default() -> Self {
        V16Runtime {
            active: false,
            carrier: -1,
            mode: V16AlignMode::M1,
            thresh: 0.15,
            omega: MAX_TURN_RATE,
            record_stats: true,
        }
    }
}

#[cfg(all(test))]
thread_local! {
    static S7B0C_V16: std::cell::RefCell<V16Runtime> =
        std::cell::RefCell::new(V16Runtime::default());
    static S7B0C_V16_STATS: std::cell::RefCell<V16DecisionStats> =
        std::cell::RefCell::new(V16DecisionStats::default());
}

/// Configure M1/LegacyA2 for the probe carrier. `reset_stats=true` starts a new
/// decision (the shared segment start); nominal/reference replays pass `false`.
#[cfg(all(test))]
pub(crate) fn s7b0c_v16_configure(
    active: bool,
    carrier: i32,
    mode: V16AlignMode,
    thresh: f64,
    reset_stats: bool,
) {
    S7B0C_V16.with(|c| {
        *c.borrow_mut() = V16Runtime {
            active,
            carrier: if active { carrier } else { -1 },
            mode,
            thresh,
            omega: MAX_TURN_RATE,
            record_stats: true,
        };
    });
    if reset_stats {
        S7B0C_V16_STATS.with(|s| {
            *s.borrow_mut() = V16DecisionStats {
                active,
                ..V16DecisionStats::default()
            };
        });
    }
}

/// Quiet configuration for nominal/reference replays: does not touch the
/// decision stats. Always `active=true` with the requested carrier/mode.
#[cfg(all(test))]
pub(crate) fn s7b0c_v16_configure_quiet(
    carrier: i32,
    mode: V16AlignMode,
    thresh: f64,
) {
    S7B0C_V16.with(|c| {
        *c.borrow_mut() = V16Runtime {
            active: carrier >= 0,
            carrier,
            mode,
            thresh,
            omega: MAX_TURN_RATE,
            record_stats: false,
        };
    });
}

#[cfg(all(test))]
pub(crate) fn s7b0c_v16_clear() {
    S7B0C_V16.with(|c| *c.borrow_mut() = V16Runtime::default());
}

#[cfg(all(test))]
pub(crate) fn s7b0c_v16_take_stats() -> V16DecisionStats {
    S7B0C_V16_STATS.with(|s| *s.borrow())
}

#[cfg(all(test))]
fn s7b0c_v16_note_step(
    phase: u8,
    speed: f64,
    theta_err: f64,
    v_des: f64,
    heading_changed: bool,
    dt: f64,
) {
    let (record, mode) = S7B0C_V16.with(|c| {
        let rt = c.borrow();
        (rt.record_stats, rt.mode)
    });
    if !record {
        return;
    }
    S7B0C_V16_STATS.with(|s| {
        let mut st = s.borrow_mut();
        st.active = true;
        if st.phase_first == 0 {
            st.phase_first = phase;
            st.v_des_first = v_des;
            st.theta_err_first = theta_err;
            st.speed_start = speed;
        }
        let aligning = phase != 3;
        if st.prev_aligning >= 0 && (st.prev_aligning == 1) != aligning {
            st.align_transitions += 1;
        }
        st.prev_aligning = if aligning { 1 } else { 0 };
        st.align_active |= aligning;
        if phase == 3 && st.time_to_align_s.is_nan() {
            st.time_to_align_s = st.elapsed_s;
        }
        match phase {
            1 => st.phase_a_substeps += 1,
            2 => st.phase_b_substeps += 1,
            _ => st.phase_c_substeps += 1,
        }
        if heading_changed {
            st.heading_changes += 1;
            if mode == V16AlignMode::M1 && speed > st.turn_phase_speed_max {
                st.turn_phase_speed_max = speed;
            }
        }
        st.substeps += 1;
        st.elapsed_s += dt;
    });
}

#[cfg(all(test))]
fn s7b0c_v16_maybe_step(
    state: &MotionState,
    target: Vec2,
    dt: f64,
    precision_arrive: bool,
    is_probe_carrier: bool,
    step_out: StepOutcome,
) -> StepOutcome {
    if !is_probe_carrier {
        return step_out;
    }
    let rt = S7B0C_V16.with(|c| *c.borrow());
    if !rt.active {
        return step_out;
    }
    match rt.mode {
        V16AlignMode::M1 => s7b0c_v16_step_m1(state, target, dt, precision_arrive, rt.thresh),
        V16AlignMode::LegacyA2 => {
            let before_heading = state.heading;
            let speed = norm(state.vel_mps);
            let dir_ang = (target.1 - state.pos_m.1).atan2(target.0 - state.pos_m.0);
            let theta = wrap_angle(dir_ang - state.heading);
            let aligning = theta.abs() > rt.thresh && speed > V_REVERSE;
            let phase = if aligning {
                if speed > V_EPS {
                    1
                } else {
                    2
                }
            } else {
                3
            };
            let out = s7b0c_step_motion_aligned(state, target, dt, precision_arrive, rt.thresh);
            let heading_changed = (out.state.heading - before_heading).abs() > 1e-12;
            s7b0c_v16_note_step(phase, speed, theta, out.v_des, heading_changed, dt);
            out
        }
    }
}

/// M1 step law (§3.2). Velocity changes only through `accel_cmd`/budget; heading
/// changes only in Phase B (`speed <= V_EPS`). No post-integration write.
#[cfg(all(test))]
fn s7b0c_v16_step_m1(
    state: &MotionState,
    target: Vec2,
    dt: f64,
    precision_arrive: bool,
    align_thresh: f64,
) -> StepOutcome {
    let vel_before = state.vel_mps;
    let speed = norm(vel_before);
    if !(dt > 0.0) {
        return StepOutcome {
            state: *state,
            v_des: 0.0,
            turn_allowed: true,
            accel_cmd: 0.0,
            motion_delta_v: (0.0, 0.0),
            motion_clipped: false,
            motion_clip_rate: 0.0,
            boundary_reset: false,
            constraint_infeasible: false,
        };
    }
    let d = dist(state.pos_m, target);
    let r = if precision_arrive {
        PRECISION_ARRIVE_RADIUS_M
    } else {
        ARRIVE_RADIUS_M
    };
    let dir_ang = (target.1 - state.pos_m.1).atan2(target.0 - state.pos_m.0);
    let theta_err = wrap_angle(dir_ang - state.heading);
    let aligning = theta_err.abs() > align_thresh;
    // Arrival has no align requirement: v_des=0 and no turn (r2 §3.2 property 6).
    let at_arrival = d <= r;
    // Phase: A = aligning while moving, B = aligning in place, C = travel.
    let phase = if at_arrival {
        3
    } else if aligning {
        if speed > V_EPS {
            1
        } else {
            2
        }
    } else {
        3
    };
    let brake_dir = if speed > 1e-12 {
        vel_before.1.atan2(vel_before.0)
    } else {
        state.heading
    };
    let (v_des, turn_allowed, accel_cmd, heading, vel_dir) = match phase {
        1 => (
            0.0,
            false,
            clamp(-speed, -A_BRAKE * dt, 0.0),
            state.heading,
            brake_dir,
        ),
        2 => (
            0.0,
            true,
            clamp(-speed, -A_BRAKE * dt, 0.0),
            state.heading + clamp(theta_err, -MAX_TURN_RATE * dt, MAX_TURN_RATE * dt),
            state.heading,
        ),
        _ => {
            let v = if at_arrival {
                0.0
            } else {
                (2.0 * A_BRAKE * (d - r))
                    .sqrt()
                    .min(state.mode.speed_cap())
                    .min(V_MAX)
            };
            // "normal motion budget": accelerate/brake along the current velocity
            // direction (heading when stopped). The heading is held; the target
            // direction is within ALIGN_THRESH, so the lateral drift is bounded by
            // C_TRACK and the y-lock correction is the along-heading component.
            (
                v,
                false,
                clamp(v - speed, -A_BRAKE * dt, A0 * (1.0 - speed / S0) * dt),
                state.heading,
                brake_dir,
            )
        }
    };
    let speed_next = (speed + accel_cmd).max(0.0);
    let vel_cmd = (speed_next * vel_dir.cos(), speed_next * vel_dir.sin());
    let motion = budget_clip(sub(vel_cmd, vel_before), dt);
    let vel_after = add(vel_before, motion.dv);
    let pos_after = (
        state.pos_m.0 + vel_after.0 * dt,
        state.pos_m.1 + vel_after.1 * dt,
    );
    let boundary = resolve_boundary(pos_after, vel_after, vel_before, dt);
    let speed_final = norm(boundary.vel);
    // Phase B is the only law turn. A boundary reset is an external constraint
    // impulse: the velocity direction is authoritative there (G1 bit-replay), and
    // it is not counted as a law-induced turn. Any other heading change at speed is
    // counted so a Phase-C turn mutation is red, not vacuous.
    let heading_final = if phase == 2 {
        heading
    } else if boundary.boundary_reset && speed_final > V_EPS {
        boundary.vel.1.atan2(boundary.vel.0)
    } else {
        heading
    };
    let law_turn =
        !boundary.boundary_reset && (heading_final - state.heading).abs() > 1e-12;
    s7b0c_v16_note_step(phase, speed, theta_err, v_des, law_turn, dt);
    StepOutcome {
        state: MotionState {
            pos_m: boundary.pos,
            vel_mps: boundary.vel,
            heading: heading_final,
            mode: state.mode,
        },
        v_des,
        turn_allowed,
        accel_cmd,
        motion_delta_v: motion.dv,
        motion_clipped: motion.clipped,
        motion_clip_rate: motion.clip_rate,
        boundary_reset: boundary.boundary_reset,
        constraint_infeasible: boundary.constraint_infeasible,
    }
}
// S7B0C_TEST_ONLY_END
#[inline]
fn add(a: Vec2, b: Vec2) -> Vec2 {
    (a.0 + b.0, a.1 + b.1)
}

#[inline]
fn sub(a: Vec2, b: Vec2) -> Vec2 {
    (a.0 - b.0, a.1 - b.1)
}

#[inline]
fn scale(v: Vec2, s: f64) -> Vec2 {
    (v.0 * s, v.1 * s)
}

#[inline]
fn dot(a: Vec2, b: Vec2) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

#[inline]
fn norm(v: Vec2) -> f64 {
    dot(v, v).sqrt()
}

#[inline]
fn dist(a: Vec2, b: Vec2) -> f64 {
    norm(sub(a, b))
}

/// C1a S2c：米制度量原语（**归一化 → 米制的唯一换算点**，H1）。
///
/// 决策层的物理判定（距离/步长/同队间距）一律在本模块的米制空间完成；
/// 归一化只允许出现在边界（桥/发射）。`norm_to_m` 是全仓归一化目标转米制的唯一入口，
/// 任何新的 `x * 105` / `y * 68` 字面量换算都应改为调用这里（源扫描
/// `no_normalized_physics_in_planner` 守决策段不出现 `dist_norm`/`norm_step`）。
pub mod metric {
    use super::Vec2;
    use crate::{PITCH_LENGTH_M, PITCH_WIDTH_M};

    /// 归一化坐标 → 米制坐标。**唯一换算点**。
    #[inline]
    pub fn norm_to_m(x: f64, y: f64) -> Vec2 {
        (x * PITCH_LENGTH_M, y * PITCH_WIDTH_M)
    }

    /// 米制坐标 → 归一化坐标（只用于发射/兼容接口）。
    #[inline]
    pub fn m_to_norm(p: Vec2) -> Vec2 {
        (p.0 / PITCH_LENGTH_M, p.1 / PITCH_WIDTH_M)
    }

    /// 米制欧氏距离。
    #[inline]
    pub fn distance_m(a: Vec2, b: Vec2) -> f64 {
        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
    }

    /// 从 `from` 向 `to` 在米制空间移动 `step_m`；`step_m > len` 时**到点为止**（不过冲）。
    #[inline]
    pub fn move_toward_m(from: Vec2, to: Vec2, step_m: f64) -> Vec2 {
        let dx = to.0 - from.0;
        let dy = to.1 - from.1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-9 {
            return from;
        }
        let s = step_m.min(len);
        (from.0 + dx / len * s, from.1 + dy / len * s)
    }

    /// 米制点钳到场内 `[0, 105] × [0, 68]`。
    #[inline]
    pub fn clamp_to_pitch_m(p: Vec2) -> Vec2 {
        (
            p.0.clamp(0.0, PITCH_LENGTH_M),
            p.1.clamp(0.0, PITCH_WIDTH_M),
        )
    }

    /// 米制同队分离（与 ``crate::separate_pair_m`` 同一几何，但输入/输出都是米制，
    /// 不再经过归一化坐标；方向、份额、边界钳制逐条对应）。
    pub fn separate_pair_m(
        a: Vec2,
        b: Vec2,
        min_dist_m: f64,
        a_movable: bool,
        b_movable: bool,
    ) -> (Vec2, Vec2) {
        if !a_movable && !b_movable {
            return (a, b);
        }
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let d = (dx * dx + dy * dy).sqrt();
        if d >= min_dist_m {
            return (a, b);
        }
        let (ux, uy) = if d < 1e-9 { (1.0, 0.0) } else { (dx / d, dy / d) };
        let (a_share, b_share) = match (a_movable, b_movable) {
            (true, true) => (0.5, 0.5),
            (true, false) => (1.0, 0.0),
            (false, true) => (0.0, 1.0),
            (false, false) => unreachable!("已在函数头返回"),
        };
        let gap_m = min_dist_m - d;
        (
            clamp_to_pitch_m((
                a.0 - gap_m * a_share * ux,
                a.1 - gap_m * a_share * uy,
            )),
            clamp_to_pitch_m((
                b.0 + gap_m * b_share * ux,
                b.1 + gap_m * b_share * uy,
            )),
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::{DECISION_DT, PITCH_LENGTH_M, PITCH_WIDTH_M};

        #[test]
        fn norm_to_m_roundtrip() {
            let pts = [
                (0.0, 0.0),
                (1.0, 1.0),
                (0.5, 0.5),
                (0.02, 0.98),
                (0.123_456_789, 0.987_654_321),
                (0.84, 0.16),
            ];
            for (x, y) in pts {
                let m = norm_to_m(x, y);
                let back = m_to_norm(m);
                assert!(
                    (back.0 - x).abs() <= 1e-12 && (back.1 - y).abs() <= 1e-12,
                    "norm_to_m/m_to_norm 往返超差：({x},{y}) -> {m:?} -> {back:?}"
                );
            }
            // 米制边界：1.0 归一化 = 场地尺寸。
            assert_eq!(norm_to_m(1.0, 1.0), (PITCH_LENGTH_M, PITCH_WIDTH_M));
        }

        /// 固定 `pos` 下，新米制距离与旧 `distance_meters`（归一化入、米制出）一致：
        /// 证明 S2c 是换计算域，不是换尺子。
        #[test]
        fn metric_distance_matches_old_geometry() {
            let pairs = [
                ((0.3, 0.5), (0.5, 0.5)),
                ((0.5, 0.40), (0.5, 0.42)),
                ((0.1, 0.1), (0.9, 0.9)),
                ((0.0, 0.0), (1.0, 1.0)),
                ((0.72, 0.31), (0.18, 0.83)),
            ];
            for (a, b) in pairs {
                let old = crate::distance_meters(a, b);
                let new = distance_m(norm_to_m(a.0, a.1), norm_to_m(b.0, b.1));
                assert!(
                    (old - new).abs() <= 1e-9,
                    "米制距离与旧换算不一致：{a:?}->{b:?} old={old} new={new}"
                );
            }
        }

        fn fixture() -> crate::MatchState {
            let lineup = crate::default_lineup();
            let mut st = crate::MatchState::new(&lineup);
            // 把双方散开，避免所有目标被同队 repulsion 推到同一处。
            for id in 0..22usize {
                st.pos[id] = (
                    0.08 + (id % 11) as f64 * 0.07,
                    0.15 + (id / 11) as f64 * 0.25 + (id % 5) as f64 * 0.08,
                );
            }
            st.ball_pos = (0.42, 0.57);
            st.carrier = 8;
            st.possession = 0;
            st.ticks_since_meaningful_action = 9;
            crate::sync_pos_m_from_pos(&mut st);
            st
        }

        #[test]
        fn planner_targets_are_metric() {
            let mut st = fixture();
            let mut rng = crate::SeededRng::new(3);
            let planned = crate::plan_mover_targets(&mut st, &mut rng, DECISION_DT, &[]);
            let mut some = 0usize;
            let mut beyond_norm = 0usize;
            for (id, t) in planned.iter().enumerate() {
                if let Some(t) = t {
                    some += 1;
                    let (x, y) = t.pos_m;
                    assert!(
                        (-1e-9..=PITCH_LENGTH_M + 1e-9).contains(&x)
                            && (-1e-9..=PITCH_WIDTH_M + 1e-9).contains(&y),
                        "id {id} 目标越出场外：{t:?}"
                    );
                    if x > 1.5 || y > 1.5 {
                        beyond_norm += 1;
                    }
                }
            }
            assert!(some >= 15, "planner 产出的目标太少（{some}）——测试空转");
            assert!(
                beyond_norm >= 15,
                "plan_mover_targets 目标疑似仍是归一化坐标（仅 {beyond_norm}/{some} 超出 [0,1] 量级）"
            );

            // carrier 目标同样米制。
            st.carrier = 8;
            let ct = crate::plan_carrier_target(&mut st, &mut crate::SeededRng::new(4));
            assert!(
                (-1e-9..=PITCH_LENGTH_M + 1e-9).contains(&ct.from.0)
                    && (-1e-9..=PITCH_WIDTH_M + 1e-9).contains(&ct.from.1)
                    && (-1e-9..=PITCH_LENGTH_M + 1e-9).contains(&ct.target.0)
                    && (-1e-9..=PITCH_WIDTH_M + 1e-9).contains(&ct.target.1),
                "carrier 目标不在米制场内：from={:?} target={:?}",
                ct.from,
                ct.target
            );
            assert!(
                ct.from.0 > 1.5,
                "carrier from 疑似归一化：{:?}",
                ct.from
            );
        }

        /// `formation_target` 的**输入**已迁米制：只改 `st.ball_m`（不动 `st.ball_pos`）
        /// 必须改变输出；只改 `st.ball_pos`（不动 `st.ball_m`）必须不改变输出。
        #[test]
        fn formation_target_metric_input() {
            let mk = |ball_m: (f64, f64), ball_pos: (f64, f64)| {
                let lineup = crate::default_lineup();
                let mut st = crate::MatchState::new(&lineup);
                st.possession = 0;
                st.ticks_since_meaningful_action = 4;
                st.ball_m = ball_m;
                st.ball_pos = ball_pos;
                st
            };
            // 故意让 ball_pos 与 ball_m 不一致：formation_target 只能读 ball_m。
            let metric_a = mk((10.5, 34.0), (0.9, 0.9));
            let metric_b = mk((94.5, 60.0), (0.9, 0.9));
            let norm_only = mk((10.5, 34.0), (0.1, 0.1)); // 只改归一化球位

            let a = crate::formation_target(&metric_a, 5);
            let b = crate::formation_target(&metric_b, 5);
            let n = crate::formation_target(&norm_only, 5);
            assert_ne!(a, b, "formation_target 未读 ball_m（改米制球位输出不变）");
            assert_eq!(
                a, n,
                "formation_target 仍读 st.ball_pos（只改归一化球位输出变了）"
            );
        }

        /// 决策/规划段不得再出现归一化物理判定：`dist_norm`/`norm_step` 与
        /// `st.pos`/`st.ball_pos`（发射/JSON/旧测试之外）。米制源是 `st.pos_m`/`st.ball_m`。
        #[test]
        fn no_normalized_physics_in_planner() {
            let src = include_str!("lib.rs");
            let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
            let planner_fns = [
                "fn plan_carrier_target(",
                "fn plan_mover_targets(",
                "fn formation_target(",
                "fn corner_setup_target(",
                "fn close_down_stop_m(",
                "fn pick_close_down_players(",
                "fn attacking_forward_m(",
                "fn nearest_in_team(",
                "fn nearest_any(",
                "fn nearest_defender(",
                "fn nearest_teammate(",
                "fn second_nearest_defender_m(",
                "fn dist_to_goal_m(",
                "fn shot_angle_cos(",
                "fn goal_depth_ratio(",
                "fn forward_space_m(",
                "fn opportunity_geometry(",
                "fn pass_space_ahead(",
                "fn pass_score(",
                "fn carrier_pass_target(",
                "fn nearest_goal_side_defender_m(",
                "fn evaluate_open_play_carrier_action(",
                "fn goal_kick_land(",
                "fn shot_opportunity_features(",
                "fn advance_shot_setup(",
                "fn b_layer_adjust_targets(",
                "fn b_lane_adjust_targets(",
            ];
            for name in planner_fns {
                // 只看代码，不看注释（注释可以引用旧名做历史说明）。
                let body = strip_line_comments(fn_body(prod, name));
                for forbidden in ["dist_norm", "norm_step"] {
                    assert!(
                        !body.contains(forbidden),
                        "{name} 体内仍出现归一化物理判定 `{forbidden}`"
                    );
                }
                // 规划/决策几何不得读归一化 `st.pos`/`st.ball_pos`（米制源是
                // `st.pos_m`/`st.ball_m`，S3b 起由 motion 权威投影维护）。
                // 例外：advance_shot_setup 仍须把结果**写回**发射/兼容缓存 `st.ball_pos`
                // （S3c 前状态权威仍在 legacy 子状态）；只检查读取，不把写入算成违约。
                let read_src = if name == "fn advance_shot_setup(" {
                    body.lines()
                        .filter(|l| !l.contains("st.ball_pos ="))
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    body.clone()
                };
                assert!(
                    !has_token(&read_src, "st.pos") && !read_src.contains("st.ball_pos"),
                    "{name} 仍读归一化 `st.pos`/`st.ball_pos`（应读 st.pos_m/st.ball_m）"
                );
            }

            // S2c 显式延期白名单（S3b/S3c 由 motion 权威替换；不是 planner/决策几何双路径）：
            // 这些是纯 movement/advance 与跨队结算路径，仍按归一化协议坐标步进。
            // 断言它们**仍**含归一化物理判定，防止白名单陈旧（已迁走却忘记移出）。
            let deferred = [
                (
                    "fn advance_restart_prep(",
                    "重开准备期走位（角旗/出界点）仍是归一化步进；S3b/S3c 连续积分时替换",
                ),
                (
                    "fn advance_loose(",
                    "松散球滚动/追逐仍是归一化步进；S3b/S3c 由球运动权威替换",
                ),
                (
                    "fn advance_dead_ball(",
                    "死球/开球走位仍是归一化步进；S3b/S3c 由 motion 连续积分替换",
                ),
                (
                    "fn separate_target_points(",
                    "跨队抢断结算间距仍用 TACKLE_SETTLE_GAP_NORM 归一化契约；S5b/S3b 迁移",
                ),
            ];
            for (name, reason) in deferred {
                let body = strip_line_comments(fn_body(prod, name));
                assert!(
                    !reason.is_empty()
                        && (body.contains("dist_norm") || body.contains("norm_step")),
                    "延期白名单陈旧/无理由：{name} 已无归一化物理判定或理由为空——移出白名单"
                );
            }

            // integrator（motion.rs）不得有归一化物理判定。
            // 注意：本文件里 `#[cfg(test)]` 先出现在 metric 测试模块（在 integrator 之前），
            // 故从函数起点向后找**下一个** `#[cfg(test)]` 作为测试段边界。
            let motion_src = include_str!("motion.rs");
            let start = motion_src
                .find("\npub fn integrate_substeps(")
                .expect("找不到 integrate_substeps");
            let rest = &motion_src[start..];
            let end = rest.find("\n#[cfg(test)]").unwrap_or(rest.len());
            let body = &rest[..end];
            for forbidden in ["dist_norm", "norm_step", "pos_norm"] {
                assert!(
                    !body.contains(forbidden),
                    "integrate_substeps 仍出现 `{forbidden}`"
                );
            }
        }

        /// 去掉每行 `//` 之后的内容（行注释），保留代码做源扫描。
        fn strip_line_comments(src: &str) -> String {
            src.lines()
                .map(|line| line.split("//").next().unwrap_or(""))
                .collect::<Vec<_>>()
                .join("\n")
        }

        /// 源码里的标识符边界匹配：`st.pos` 命中但 `st.pos_m` / `st.possession` 不算。
        fn has_token(src: &str, token: &str) -> bool {
            let mut off = 0usize;
            while let Some(i) = src[off..].find(token) {
                let at = off + i;
                let next = src[at + token.len()..].chars().next();
                if !matches!(next, Some(c) if c == '_' || c.is_ascii_alphanumeric()) {
                    return true;
                }
                off = at + token.len();
            }
            false
        }

        fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
            let start = src.find(name).unwrap_or_else(|| panic!("找不到 {name}"));
            let rest = &src[start..];
            let open = rest.find('{').unwrap();
            let mut depth = 0i32;
            for (i, c) in rest[open..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            return &rest[..open + i + 1];
                        }
                    }
                    _ => {}
                }
            }
            rest
        }

        /// 每个 decision 之后，planner 读到的桥值必须等于 `st.pos/st.ball_pos × (105,68)`。
        /// 同时在无 decision 的间隔里不消费陈旧值：planner 入口会自行刷新（直接调用验证）。
        #[test]
        fn planner_pos_m_is_fresh_at_every_decision() {
            let lineup = crate::default_lineup();
            let mut st = crate::MatchState::new(&lineup);
            let mut rng = crate::SeededRng::new(2);
            let mut events = Vec::new();
            let mut obs = crate::observation::BehaviorObservationRecorder::disabled();
            let mut moved = false;
            let mut prev = st.pos;
            let mut t = DECISION_DT;
            for i in 0..300 {
                crate::tick(&mut st, &mut rng, &mut events, t, &mut obs);
                for id in 0..22usize {
                    let want = norm_to_m(st.pos[id].0, st.pos[id].1);
                    assert!(
                        (st.pos_m[id].0 - want.0).abs() <= 1e-12
                            && (st.pos_m[id].1 - want.1).abs() <= 1e-12,
                        "decision {i}: pos_m[{id}]={:?} != st.pos*scale={want:?}",
                        st.pos_m[id]
                    );
                }
                let want_ball = norm_to_m(st.ball_pos.0, st.ball_pos.1);
                assert!(
                    (st.ball_m.0 - want_ball.0).abs() <= 1e-12
                        && (st.ball_m.1 - want_ball.1).abs() <= 1e-12,
                    "decision {i}: ball_m={:?} != st.ball_pos*scale={want_ball:?}",
                    st.ball_m
                );
                if st.pos != prev {
                    moved = true;
                }
                prev = st.pos;
                t += DECISION_DT;
            }
            assert!(moved, "300 个 decision 位置从未变化——桥测试空转");

            // 无 decision 边界时：测试直写归一化源后，生产写入口（set_*_pos_norm）
            // 同步 motion 权威；planner 只读、不得改回。S3b 删除了 planner 入口镜像桥。
            crate::set_player_pos_norm(&mut st, 7, (0.123, 0.456));
            crate::set_ball_pos_norm(&mut st, (0.789, 0.321));
            let before_pos = st.pos;
            let before_ball = st.ball_pos;
            let mut rng = crate::SeededRng::new(9);
            let _ = crate::plan_mover_targets(&mut st, &mut rng, t, &[]);
            let want = norm_to_m(0.123, 0.456);
            assert!(
                (st.pos_m[7].0 - want.0).abs() <= 1e-12
                    && (st.pos_m[7].1 - want.1).abs() <= 1e-12,
                "写入口后 pos_m 未同步: {:?}",
                st.pos_m[7]
            );
            let want_ball = norm_to_m(0.789, 0.321);
            assert!(
                (st.ball_m.0 - want_ball.0).abs() <= 1e-12
                    && (st.ball_m.1 - want_ball.1).abs() <= 1e-12,
                "写入口后 ball_m 未同步: {:?}",
                st.ball_m
            );
            assert_eq!(st.pos, before_pos, "planner 改了归一化位置");
            assert_eq!(st.ball_pos, before_ball, "planner 改了归一化球位");
        }

        /// S2b→S2c 行为窗口：记录 8 seed 的流哈希/事件计数**变化清单**（不 accept golden）。
        #[test]
        fn s2c_stream_fingerprint_recorded() {
            let got = crate::tests::s2a_slice_under_test();
            let before = &crate::tests::S3A_STREAM_SHA256;
            assert_eq!(got.len(), before.len(), "切片 seed 数不一致");
            let mut changed = 0usize;
            for (g, &(seed, s3a_sha)) in got.iter().zip(before.iter()) {
                assert_eq!(g.seed, seed);
                let &(_, s3a_events, s3a_beats) = crate::tests::S3A_STREAM_COUNTS
                    .iter()
                    .find(|&&(s, _, _)| s == seed)
                    .expect("S3a 计数缺 seed");
                let same = g.stream_sha256 == s3a_sha;
                if !same {
                    changed += 1;
                }
                println!(
                    "[s2c stream] seed={} sha256={} events={} beats={} s3a_sha256={} \
                     changed={} d_events={} d_beats={} types={:?}",
                    seed,
                    g.stream_sha256,
                    g.events,
                    g.beats,
                    s3a_sha,
                    !same,
                    g.events as i64 - s3a_events as i64,
                    g.beats as i64 - s3a_beats as i64,
                    g.type_counts
                );
            }
            assert_eq!(
                changed,
                got.len(),
                "S2c 是行为变化窗口：应有 seed 流变化；若无变化，迁移未生效"
            );
        }

        /// **S5a 行为窗口**：记录 S2c → S5a 的 8 seed 全流哈希/计数变化清单（不 accept
        /// golden）。分离硬预算会改变分离几何，8/8 seed 预期全变；若有 seed 不变，说明
        /// 预算化未生效。
        #[test]
        fn s5a_stream_fingerprint_recorded() {
            let got = crate::tests::s2a_slice_under_test();
            let before = &crate::tests::S2C_STREAM_SHA256;
            assert_eq!(got.len(), before.len(), "切片 seed 数不一致");
            let mut changed = 0usize;
            for (g, &(seed, s2c_sha)) in got.iter().zip(before.iter()) {
                assert_eq!(g.seed, seed);
                let &(_, s2c_events, s2c_beats) = crate::tests::S2C_STREAM_COUNTS
                    .iter()
                    .find(|&&(s, _, _)| s == seed)
                    .expect("S2c 计数缺 seed");
                let same = g.stream_sha256 == s2c_sha;
                if !same {
                    changed += 1;
                }
                println!(
                    "[s5a stream] seed={} sha256={} events={} beats={} s2c_sha256={} \
                     changed={} d_events={} d_beats={} types={:?}",
                    seed,
                    g.stream_sha256,
                    g.events,
                    g.beats,
                    s2c_sha,
                    !same,
                    g.events as i64 - s2c_events as i64,
                    g.beats as i64 - s2c_beats as i64,
                    g.type_counts
                );
            }
            assert_eq!(
                changed,
                got.len(),
                "S5a 是行为变化窗口：应有 seed 流变化；若无变化，预算化未生效"
            );
        }

        /// **S5a 历史流指纹守卫（S3b 行为窗口后失效）**：8 seed 全流必须等于
        /// `S5A_STREAM_SHA256/COUNTS`。S3b 的 5Hz beat + 10Hz 积分按 plan §S5a
        /// 允许改流；新清单见 `s3b_stream_fingerprint_guard`（本切片不 accept golden）。
        #[test]
        #[ignore = "S3b 行为窗口：cadence/积分改变全流；新清单由 s3b_stream_fingerprint_guard 对照"]
        fn s5a_stream_fingerprint_guard() {
            let got = crate::tests::s2a_slice_under_test();
            assert_eq!(got.len(), crate::tests::S5A_STREAM_SHA256.len());
            for (g, &(seed, want)) in got.iter().zip(crate::tests::S5A_STREAM_SHA256.iter()) {
                assert_eq!(g.seed, seed);
                assert_eq!(g.stream_sha256, want, "seed {seed}: S5a 流指纹漂移");
                let &(_, want_events, want_beats) = crate::tests::S5A_STREAM_COUNTS
                    .iter()
                    .find(|&&(s, _, _)| s == seed)
                    .expect("S5a 计数缺 seed");
                assert_eq!(
                    (g.events, g.beats),
                    (want_events, want_beats),
                    "seed {seed}: S5a 事件/beat 计数漂移"
                );
            }
        }

        /// **S3c 之后的流指纹守卫**：8 seed 全流 sha256 + 计数必须等于
        /// `S3C_STREAM_SHA256/COUNTS`（全状态 10Hz 连续积分后的实测新流）。
        /// 任何后续未记录的变化都会红——不得静默漂移；golden 仍待 S8b 重基线。
        #[test]
        fn s3c_stream_fingerprint_guard() {
            let got = crate::tests::s2a_slice_under_test();
            assert_eq!(got.len(), crate::tests::S3C_STREAM_SHA256.len());
            for (g, &(seed, want)) in got.iter().zip(crate::tests::S3C_STREAM_SHA256.iter()) {
                assert_eq!(g.seed, seed);
                assert_eq!(
                    g.stream_sha256, want,
                    "seed {seed}: S3c 流指纹漂移（变更须先记录新清单）"
                );
                let &(_, want_events, want_beats) = crate::tests::S3C_STREAM_COUNTS
                    .iter()
                    .find(|&&(s, _, _)| s == seed)
                    .expect("S3c 计数缺 seed");
                assert_eq!(
                    (g.events, g.beats),
                    (want_events, want_beats),
                    "seed {seed}: S3c 事件/beat 计数漂移"
                );
            }
        }
    }
}

/// 无 panic 的钳制：常规区间正常钳制；`lo > hi`（空区间）时返回下界 `lo`。
///
/// 空区间只在 `speed > 2·S0 = 19.6 m/s` 时出现（`A0·(1−v/S0)·dt < −a_brake·dt`）；
/// 此时仍以 `−a_brake·dt` 为制动上限，符合 D4.4 第 4 步的区间语义。
#[inline]
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi.max(lo))
}

/// 角度差折回 `[-π, π]`。
#[inline]
fn wrap_angle(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

/// 把速度 `v` 相对基准 `base` 的变化量限制到 `max_dv`（S3b 边界-wall 路径用：
/// 墙清零法向速度是一次外部约束脉冲，但**提交的速度**仍须满足 D4.4 的
/// `|Δv_total| ≤ A_MAX·dt`；超出的部分留待后续子步继续衰减，不得靠「已标记
/// infeasible」把无预算速度直接写进运动状态）。
#[inline]
fn limit_velocity_delta(v: (f64, f64), base: (f64, f64), max_dv: f64) -> (f64, f64) {
    let dx = v.0 - base.0;
    let dy = v.1 - base.1;
    let n = (dx * dx + dy * dy).sqrt();
    if n > max_dv && n > 0.0 {
        (base.0 + dx / n * max_dv, base.1 + dy / n * max_dv)
    } else {
        v
    }
}

/// 运动模式；速度上限只约束期望速度 `v_des`，不直接 clamp 瞬时速度（D4.4 第 4 步）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionMode {
    Run,
    Sprint,
    CloseDown,
    Chase,
    Keeper,
    Hold,
    /// C1a S3c：重开走位/开球者快走（8 m/s，`lib.rs` 旧 legacy 步进的同一口径）。
    Restart,
}

impl MotionMode {
    /// 模式速度上限（m/s）：映射现有 `lib.rs` 常量，不是新增标定值。
    ///
    /// - `Run` / `CloseDown` → `RUN_SPEED_MS`（`CloseDown` 有 `lib.rs:4293-4294` 依据：
    ///   现有 close_down 执行者用该值）；
    /// - `Sprint` / `Chase` → `BALL_LOCAL_SPRINT_MS`（`Chase` 是近似映射）；
    /// - `Keeper` → `GK_SPEED_MS`；
    /// - `Hold`（带球/原地保持）→ `CARRIER_SPEED_MS`（近似映射）。
    ///
    /// `Chase` / `Hold` 与 D4.2 的“4.0 / 6.8 / 5.0 / 3.0 等”对位不完全唯一，
    /// **S1 接线前须复核**。
    pub fn speed_cap(self) -> f64 {
        match self {
            MotionMode::Run => RUN_SPEED_MS,
            MotionMode::Sprint => BALL_LOCAL_SPRINT_MS,
            MotionMode::CloseDown => RUN_SPEED_MS,
            MotionMode::Chase => BALL_LOCAL_SPRINT_MS,
            MotionMode::Keeper => GK_SPEED_MS,
            MotionMode::Hold => CARRIER_SPEED_MS,
            MotionMode::Restart => crate::RESTART_RUN_SPEED_MS,
        }
    }
}

/// 到达语义两分（D4.2）：settle 要求停下，impact 只要求位置可达且不超模式上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArriveMode {
    Settle,
    Impact,
}

/// 单球员运动状态（D4.3/D4.4）；`vel_mps` 为权威量。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionState {
    pub pos_m: Vec2,
    pub vel_mps: Vec2,
    pub heading: f64,
    pub mode: MotionMode,
}

impl MotionState {
    /// 当前速率（m/s）。
    pub fn speed(&self) -> f64 {
        norm(self.vel_mps)
    }
}

/// C1a 规划目标（S2c 起为**米制**）。
///
/// `pos_m` 是场内米制坐标（`x ∈ [0,105]`、`y ∈ [0,68]`）；旧归一化目标函数
/// （`formation_target` / `corner_setup_target`）的输出只在 planner 入口经
/// [`metric::norm_to_m`] 一次性换算。目标在决策窗口内保持（D4.3/D4.4），子步不重算。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub pos_m: Vec2,
}

/// 单步结果：新状态 + 报告量（裁剪率只报告、不作门）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepOutcome {
    /// 提交后的状态（位置已按米制边界钳制）。
    pub state: MotionState,
    /// 本步生效的期望速度（反向制动分支下为 0）。
    pub v_des: f64,
    /// 本步是否允许转向（`false` = 只制动，不转向）。
    pub turn_allowed: bool,
    /// 本步纵向加速度指令（已乘 `dt`，单位 m/s）。
    pub accel_cmd: f64,
    /// 第 5 步运动预算后的速度变化 `vel_after − vel_before`（分离前）。
    pub motion_delta_v: Vec2,
    /// 第 5 步是否发生比例裁剪。
    pub motion_clipped: bool,
    /// 裁剪率 = 1 − 实际/请求；未裁剪为 0。
    pub motion_clip_rate: f64,
    /// 第 8 步是否清零了指向边界外的法向速度。
    pub boundary_reset: bool,
    /// 本步是否不可行（边界法向速度超预算，或清零后重做总预算仍超）。
    pub constraint_infeasible: bool,
}

/// 边界处理结果（D4.4 第 8 步）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundaryOutcome {
    pub pos: Vec2,
    pub vel: Vec2,
    /// 始终清零越界法向分量后的速度（不改变 `vel` 的旧语义）。
    /// S3b 边界-wall 路径用它作为「清零→再分离」的速度基线；普通路径不使用。
    pub vel_cleared: Vec2,
    pub boundary_reset: bool,
    pub constraint_infeasible: bool,
}

/// 比例裁剪结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BudgetClip {
    pub dv: Vec2,
    pub clipped: bool,
    /// 裁剪率 = 1 − 实际/请求；未裁剪为 0。
    pub clip_rate: f64,
}

/// 分离修正预算校验结果（D4.4 第 7 步的 S0 入口）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeparationOutcome {
    pub vel_final: Vec2,
    pub applied_delta_v: Vec2,
    pub clipped: bool,
    /// 修正被缩减的比例 = 1 − 实际应用/请求。
    pub clip_rate: f64,
    /// `false` = 运动本身已超 `A_MAX·dt`（调用方违规或不可行）。
    pub feasible: bool,
}

/// 可达性结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReachOutcome {
    pub reachable: bool,
    pub end_state: MotionState,
    pub pos_err_m: f64,
    pub end_speed: f64,
    /// 完整 `SIM_DT` 步数（`floor(T/SIM_DT)`；**不是** ceil）。
    pub full_steps: usize,
    /// 最后不足一步的部分步长（0 表示无部分步）。
    pub remainder_dt: f64,
    /// 实际积分时长 = `full_steps·SIM_DT + remainder_dt`。
    pub integrated_s: f64,
}

/// 整数 decisecond 的向上取整（`ceil(t/SIM_DT)`，返回 decisecond 格数）。
///
/// 先用 `t/SIM_DT` 的近似整数吸附消除 `0.3/0.1 = 2.999…` 类浮点噪声，
/// 再对真正的非网格值向上取整。例：`0.3 → 3`、`0.4 → 4`、`0.41 → 5`、`0.475 → 5`。
pub fn grid_ceil_i(t: f64) -> i64 {
    let ds = t / SIM_DT;
    let nearest = ds.round();
    if (ds - nearest).abs() <= GRID_EPS {
        nearest as i64
    } else {
        ds.ceil() as i64
    }
}

/// `ceil(t/SIM_DT)` 的秒值；用整数 decisecond 计算，网格值可精确复现。
///
/// 返回 `decisecond / 10.0`（十进制精确），而不是 `decisecond · 0.1`（会引入
/// `0.30000000000000004` 一类噪声）。
pub fn grid_ceil(t: f64) -> f64 {
    grid_ceil_i(t) as f64 / 10.0
}

/// 整数 decisecond 的向下取整（`floor(t/SIM_DT)`，返回 decisecond 格数）。
fn grid_floor_i(t: f64) -> i64 {
    let ds = t / SIM_DT;
    let nearest = ds.round();
    if (ds - nearest).abs() <= GRID_EPS {
        nearest as i64
    } else {
        ds.floor() as i64
    }
}

/// 调度段边界：返回**严格大于** `s` 的下一个边界（秒）。
///
/// 候选为 `next_beat` / `next_decision` / `next_event` 与终场 `dur` 的最小值
/// （design D2.3：`S = sort(B ∪ D ∪ E)`，段终点取最近者）。
///
/// - 非有限候选（`f64::INFINITY` / `NaN`）表示该轨道当前不排程，跳过；
/// - 候选 ≤ `s` 视为**已消费**（防陈旧候选产生 `dt ≤ 0`），不会回退；
/// - 网格候选先转整数 decisecond 比较（`0.5+0.2k` 的浮点噪声不会切出 0.099… 段）；
/// - `dur` 允许非 0.1 网格：终场最后一段 `dt = dur − s ∈ (0, 0.2]`（D2.3）。
///
/// **前置条件**：`s` 必须在 0.1s 网格上（初始 `0.5` 或本函数自己的返回值）。
/// 非网格 `s` 只做防御性向上取整；它可能吞掉同一 decisecond 内的候选，不得依赖。
/// 调用约定 `s < dur`（终场后不得再排程）；满足时返回值恒 `> s`。
pub fn next_boundary(s: f64, dur: f64, next_beat: f64, next_decision: f64, next_event: f64) -> f64 {
    assert!(s.is_finite(), "next_boundary: s must be finite, got {s}");
    assert!(dur.is_finite(), "next_boundary: dur must be finite, got {dur}");
    assert!(s < dur, "next_boundary called at/after terminal: s={s}, dur={dur}");
    let s_grid = s / SIM_DT;
    debug_assert!(
        (s_grid - s_grid.round()).abs() <= GRID_EPS,
        "next_boundary: s must lie on the 0.1s grid, got {s}"
    );

    let s_ds = grid_ceil_i(s);
    let mut best_ds = i64::MAX;
    for cand in [next_beat, next_decision, next_event] {
        if !cand.is_finite() {
            continue;
        }
        let cand_ds = grid_ceil_i(cand);
        if cand_ds > s_ds {
            best_ds = best_ds.min(cand_ds);
        }
    }
    let best = if best_ds == i64::MAX {
        f64::INFINITY
    } else {
        // 用整数 decisecond 还原十进制精确值（0.7 而非 0.7000000000000001）。
        best_ds as f64 / 10.0
    };
    if dur < best { dur } else { best }
}

/// 死球窗口内下一条静态锚点 beat 的时刻（design D2.3）。
///
/// 约束对象是**相邻已发 beat** 的 gap；窗口内名义 beat 被跳过后，若窗口 > 2.0s，
/// 必须至少每 `MAX_BEAT_GAP_S` 发一条静态 `ball` beat。`last_emitted_beat_t` 取上一条
/// **实际发射**的 beat（不是死球前最后一条名义边界）。
pub fn dead_ball_beat_anchor(last_emitted_beat_t: f64) -> f64 {
    last_emitted_beat_t + MAX_BEAT_GAP_S
}

/// 该段是否发 beat（design D2.3 的显式例外）。
///
/// - 重开准备（RestartPrep）的「判定段」是「判定 → 准备」的一次性边界，不产 beat；
/// - 死球窗口内跳过名义 beat 的段不产 beat；
/// - 死球窗口内的 2s 静态锚点段仍发一条静态 `ball` beat（`static_anchor=true`）。
pub fn segment_emits_beat(
    restart_prep_decision_segment: bool,
    dead_ball: bool,
    static_anchor: bool,
) -> bool {
    !restart_prep_decision_segment && (!dead_ball || static_anchor)
}

/// 比例裁剪 `|dv| ≤ A_MAX·dt`（D4.4 第 5 步）。
///
/// 超预算时保持方向、按 `A_MAX·dt/|dv|` 缩放；返回是否裁剪与裁剪率供报告。
pub fn budget_clip(dv: Vec2, dt: f64) -> BudgetClip {
    let len = norm(dv);
    let budget = A_MAX * dt.max(0.0);
    if len <= budget + BUDGET_EPS {
        BudgetClip {
            dv,
            clipped: false,
            clip_rate: 0.0,
        }
    } else {
        // len > budget ≥ 0 ⇒ len > 0，除法安全。
        let s = budget / len;
        BudgetClip {
            dv: scale(dv, s),
            clipped: true,
            clip_rate: 1.0 - s,
        }
    }
}

/// 第 8 步：米制边界 `[0,105]×[0,68]` 与清零后总预算重检。
///
/// - 指向边界外的法向速度 `> A_MAX·dt` → `constraint_infeasible`（不清零）；
/// - 否则清零该法向分量、记 `boundary_reset`，并重做
///   `|vel_final − vel_before| ≤ A_MAX·dt`；仍超 → `constraint_infeasible`。
pub fn resolve_boundary(
    pos_after: Vec2,
    vel_after: Vec2,
    vel_before: Vec2,
    dt: f64,
) -> BoundaryOutcome {
    let budget = A_MAX * dt.max(0.0);
    let pos = (
        pos_after.0.clamp(0.0, PITCH_LENGTH_M),
        pos_after.1.clamp(0.0, PITCH_WIDTH_M),
    );
    let (mut vx, mut vy) = vel_after;
    // 边界-wall 的清零速度（无论法向分量是否超预算都清零；普通 `vel` 语义保持不变）。
    let mut vcx = vx;
    let mut vcy = vy;
    let mut boundary_reset = false;
    let mut infeasible = false;
    if pos_after.0 >= PITCH_LENGTH_M && vcx > 0.0 { vcx = 0.0; }
    if pos_after.0 <= 0.0 && vcx < 0.0 { vcx = 0.0; }
    if pos_after.1 >= PITCH_WIDTH_M && vcy > 0.0 { vcy = 0.0; }
    if pos_after.1 <= 0.0 && vcy < 0.0 { vcy = 0.0; }

    // x 方向：只处理「位置已到/越过边界」且「速度仍指向场外」的分量。
    if pos_after.0 >= PITCH_LENGTH_M && vx > 0.0 {
        if vx > budget + BUDGET_EPS {
            infeasible = true;
        } else {
            vx = 0.0;
            boundary_reset = true;
        }
    } else if pos_after.0 <= 0.0 && vx < 0.0 {
        if -vx > budget + BUDGET_EPS {
            infeasible = true;
        } else {
            vx = 0.0;
            boundary_reset = true;
        }
    }

    // y 方向同理。
    if pos_after.1 >= PITCH_WIDTH_M && vy > 0.0 {
        if vy > budget + BUDGET_EPS {
            infeasible = true;
        } else {
            vy = 0.0;
            boundary_reset = true;
        }
    } else if pos_after.1 <= 0.0 && vy < 0.0 {
        if -vy > budget + BUDGET_EPS {
            infeasible = true;
        } else {
            vy = 0.0;
            boundary_reset = true;
        }
    }

    // 清零会改变「相对 vel_before 的总向量」，必须重做一次总预算检查。
    if boundary_reset && !infeasible {
        let vel = (vx, vy);
        if norm(sub(vel, vel_before)) > budget + BUDGET_EPS {
            infeasible = true;
        }
    }

    BoundaryOutcome {
        pos,
        vel: (vx, vy),
        vel_cleared: (vcx, vcy),
        boundary_reset,
        constraint_infeasible: infeasible,
    }
}

/// D4.4 九步单步算法（本切片单球员、无分离）。
///
/// 顺序固定：期望速度 → 反向/制动 → 朝向 → 速度指令 → 运动预算 →
/// 位置 →（分离入口见 [`apply_separation_correction`]）→ 边界/重预算 → 提交。
/// 纯函数：同一输入逐位同输出，不掷骰、不读状态机。
pub fn step_motion(
    state: &MotionState,
    target: Vec2,
    dt: f64,
    precision_arrive: bool,
) -> StepOutcome {
    let vel_before = state.vel_mps;
    let speed = norm(vel_before);

    if !(dt > 0.0) {
        // 内部调用保证 dt > 0；防御性返回原状态，避免除零/NaN。
        return StepOutcome {
            state: *state,
            v_des: 0.0,
            turn_allowed: true,
            accel_cmd: 0.0,
            motion_delta_v: (0.0, 0.0),
            motion_clipped: false,
            motion_clip_rate: 0.0,
            boundary_reset: false,
            constraint_infeasible: false,
        };
    }

    // 1. 期望速度：到目标距离 d，到达半径 R 由普通/精确模式决定。
    let d = dist(state.pos_m, target);
    let r = if precision_arrive {
        PRECISION_ARRIVE_RADIUS_M
    } else {
        ARRIVE_RADIUS_M
    };
    let mut v_des = if d <= r {
        0.0
    } else {
        (2.0 * A_BRAKE * (d - r))
            .sqrt()
            .min(state.mode.speed_cap())
            .min(V_MAX)
    };

    // 2. 反向判定：目标在身后且仍有速度 → 只制动、不转向（禁止瞬时反向）。
    let dir = (target.1 - state.pos_m.1).atan2(target.0 - state.pos_m.0);
    let theta_err = wrap_angle(dir - state.heading);
    let mut turn_allowed = true;
    if theta_err.abs() > FRAC_PI_2 && speed > V_REVERSE {
        v_des = 0.0;
        turn_allowed = false;
    }

    // 3. 朝向更新：一阶限速；低速时 a_lat/max(speed,V_REVERSE) 更大，但受 MAX_TURN_RATE 封顶。
    let mut heading = state.heading;
    if turn_allowed {
        let omega_max = MAX_TURN_RATE.min(A_LAT / speed.max(V_REVERSE));
        heading += clamp(theta_err, -omega_max * dt, omega_max * dt);
    }

    // 4. 速度指令：纵向加速度受制动与 A0 曲线双向限制；模式上限只改 v_des。
    let accel_cmd = clamp(
        v_des - speed,
        -A_BRAKE * dt,
        A0 * (1.0 - speed / S0) * dt,
    );
    let speed_next = (speed + accel_cmd).max(0.0);
    let vel_cmd = (speed_next * heading.cos(), speed_next * heading.sin());

    // 5. 运动预算（budget first）：加速 + 转向的全部向量变化共用 A_MAX·dt。
    let motion = budget_clip(sub(vel_cmd, vel_before), dt);
    let vel_after = add(vel_before, motion.dv);
    let speed_after = norm(vel_after);
    let heading_after = if speed_after > V_EPS {
        vel_after.1.atan2(vel_after.0)
    } else {
        heading
    };

    // 6. 位置更新：半隐式 Euler，向量直接乘 dt。
    let pos_after = (
        state.pos_m.0 + vel_after.0 * dt,
        state.pos_m.1 + vel_after.1 * dt,
    );

    // 7. 分离：本切片不执行；接线前只提供预算校验入口（见 apply_separation_correction）。

    // 8. 米制边界 + 清零后总预算重检。
    let boundary = resolve_boundary(pos_after, vel_after, vel_before, dt);
    let speed_final = norm(boundary.vel);
    let heading_final = if speed_final > V_EPS {
        boundary.vel.1.atan2(boundary.vel.0)
    } else {
        heading_after
    };

    // 9. 提交（段边界发 beat 是上层职责；子步不发射）。
    StepOutcome {
        state: MotionState {
            pos_m: boundary.pos,
            vel_mps: boundary.vel,
            heading: heading_final,
            mode: state.mode,
        },
        v_des,
        turn_allowed,
        accel_cmd,
        motion_delta_v: motion.dv,
        motion_clipped: motion.clipped,
        motion_clip_rate: motion.clip_rate,
        boundary_reset: boundary.boundary_reset,
        constraint_infeasible: boundary.constraint_infeasible,
    }
}

/// 第 7 步分离入口（S0 只做预算校验，不执行分离/间距求解）。
///
/// `vel_after` 是第 5 步运动预算后的速度，`delta_v = Δpos_sep/dt` 是请求的分离修正。
/// 若 `|vel_after + delta_v − vel_before| > A_MAX·dt`，按比例**缩小分离修正**
/// （纵向/转向分量不动），返回实际应用量与裁剪率；运动本身已超预算时 `feasible=false`。
pub fn apply_separation_correction(
    vel_before: Vec2,
    vel_after: Vec2,
    delta_v: Vec2,
    dt: f64,
) -> SeparationOutcome {
    let budget = A_MAX * dt.max(0.0);
    let motion = sub(vel_after, vel_before);
    if norm(motion) > budget + BUDGET_EPS {
        // 运动阶段已违规：不再叠加分离修正。
        return SeparationOutcome {
            vel_final: vel_after,
            applied_delta_v: (0.0, 0.0),
            clipped: false,
            clip_rate: 0.0,
            feasible: false,
        };
    }

    let candidate = add(motion, delta_v);
    if norm(candidate) <= budget + BUDGET_EPS {
        return SeparationOutcome {
            vel_final: add(vel_after, delta_v),
            applied_delta_v: delta_v,
            clipped: false,
            clip_rate: 0.0,
            feasible: true,
        };
    }

    // 求 s ∈ [0,1] 使 |motion + s·delta_v| = budget：
    //   a·s² + 2b·s + c = 0，a=delta·delta，b=motion·delta，c=|motion|²−budget²。
    // 因 |motion| ≤ budget ⇒ c ≤ 0 ⇒ 两根异号，取正根。
    let a = dot(delta_v, delta_v);
    if a <= f64::EPSILON {
        return SeparationOutcome {
            vel_final: vel_after,
            applied_delta_v: (0.0, 0.0),
            clipped: false,
            clip_rate: 0.0,
            feasible: true,
        };
    }
    let b = dot(motion, delta_v);
    let c = dot(motion, motion) - budget * budget;
    let disc = (b * b - a * c).max(0.0);
    let s = ((-b + disc.sqrt()) / a).clamp(0.0, 1.0);

    SeparationOutcome {
        vel_final: add(vel_after, scale(delta_v, s)),
        applied_delta_v: scale(delta_v, s),
        clipped: s < 1.0 - BUDGET_EPS,
        clip_rate: (1.0 - s).max(0.0),
        feasible: true,
    }
}

/// 可达性（D4.4 第 0 步语义 + D5.4）：用**真实 T** 积分，
/// `n = floor(T/SIM_DT)` 个完整步 + 余数部分步（**不用 ceil**）。
///
/// - 参与者按 `PRECISION_ARRIVE_RADIUS_M` 精确到达；
/// - `Settle`：末速 ≤ `REACH_SPEED_TOL`；
/// - `Impact`：只要求位置可达且末速 ≤ 模式上限（不要求停）。
///
/// 纯函数零 RNG：相同输入逐位同输出。
pub fn reachable(
    pos: Vec2,
    vel: Vec2,
    end: Vec2,
    t: f64,
    mode: MotionMode,
    arrive: ArriveMode,
) -> ReachOutcome {
    let speed = norm(vel);
    // 静止时朝向取「面向终点」的最佳情况（没有历史 heading 输入）。
    let heading = if speed > V_EPS {
        vel.1.atan2(vel.0)
    } else {
        (end.1 - pos.1).atan2(end.0 - pos.0)
    };
    let mut state = MotionState {
        pos_m: pos,
        vel_mps: vel,
        heading,
        mode,
    };

    // 真实 T 拆分：完整步 floor，余数单独一步；负 T 按 0 处理。
    let full_steps = grid_floor_i(t).max(0) as usize;
    let mut remainder_dt = t - full_steps as f64 * SIM_DT;
    if remainder_dt <= GRID_EPS {
        remainder_dt = 0.0;
    }

    for _ in 0..full_steps {
        state = step_motion(&state, end, SIM_DT, true).state;
    }
    if remainder_dt > 0.0 {
        state = step_motion(&state, end, remainder_dt, true).state;
    }

    let pos_err_m = dist(state.pos_m, end);
    let end_speed = state.speed();
    let velocity_ok = match arrive {
        ArriveMode::Settle => end_speed <= REACH_SPEED_TOL + BUDGET_EPS,
        ArriveMode::Impact => end_speed <= mode.speed_cap() + BUDGET_EPS,
    };
    ReachOutcome {
        reachable: pos_err_m <= REACH_TOL_M + BUDGET_EPS && velocity_ok,
        end_state: state,
        pos_err_m,
        end_speed,
        full_steps,
        remainder_dt,
        integrated_s: full_steps as f64 * SIM_DT + remainder_dt,
    }
}

/// C1a S2a → S5a：单个决策窗口内的目标保持积分（**零 RNG**，S5a 起带三层分离）。
///
/// 输入 `targets` 在子步之间只读——D4.3/D4.4 要求决策窗口内目标固定，子步不得重算目标、
/// 不得掷骰。`dt_total` 拆成若干 `SIM_DT` 子步 + 最后一个不足一步的部分步；每个子步：
///
/// 1. **层 2（预测）**：按 `pos_m/vel_mps/targets` 预测同队 pair 在
///    `horizon=max(0.75s, 到最近接近时间)` 内的最近距离；D4.5 硬阈值为 `<2.2m`，
///    S5a 预注册 0.4m 提前量（检测/收敛门 `2.6m`，ablation 见常量注释），沿相对速度的
///    确定性垂线调整 `v_des`（计入第 5 步 `A_MAX·dt` 总预算）。投影门仍是硬 `2.2m`。
/// 2. 按 id 升序提交层 2 规划的终点/速度。
/// 3. **层 3（投影，防御网）**：积分后仍 `< 2.2m` 的 pair 经
///    [`apply_separation_correction`] 按 `A_MAX·dt` 投影，超预算缩减至多 3 次；仍不可行
///    记 `constraint_infeasible`（带 step/pair/量）。
///
/// `None` 的球员不移动，只作为静止约束参与预测/投影。返回 [`IntegrationReport`] 供
/// S5a 的 `projection_trigger_zero_over_20_seeds_harness` 与 S3b 的实际调度复用。
///
/// S2c 起 `Target.pos_m` 已是米制，直接进入积分器（不再做归一化换算）。
pub fn integrate_substeps(
    states: &mut [MotionState; 22],
    dt_total: f64,
    targets: &[Option<Target>; 22],
) -> IntegrationReport {
    let active = [true; 22];
    integrate_substeps_masked(states, dt_total, targets, &active)
}

/// [`integrate_substeps`] 的掩码形态：`active[id] == false` 的球员（罚下/冻结）不移动、
/// 也不参与同队预测/投影约束。S5a 的 20-seed harness 用它排除罚下球员。
pub fn integrate_substeps_masked(
    states: &mut [MotionState; 22],
    dt_total: f64,
    targets: &[Option<Target>; 22],
    active: &[bool; 22],
) -> IntegrationReport {
    let precision = [false; 22];
    integrate_substeps_masked_ex(
        states,
        dt_total,
        targets,
        active,
        &precision,
        SEPARATION_PREDICT_EXTRA_ITERS,
        false,
    )
}

/// [`integrate_substeps_masked`] 的精确到达掩码形态（C1a S3c）。
///
/// `precision[id] == true` 的球员用 `PRECISION_ARRIVE_RADIUS_M`（0.25m）到达语义，其余
/// 仍用 `ARRIVE_RADIUS_M`（1.0m）。S3c 的高亮参与者 / 松散球追逐者 / 重开走位者需要真正
/// 走到事件锚点或拾取半径内，不能用 1m 到达半径提前停住。预算/预测/投影路径完全不变。
pub fn integrate_substeps_masked_ex(
    states: &mut [MotionState; 22],
    dt_total: f64,
    targets: &[Option<Target>; 22],
    active: &[bool; 22],
    precision: &[bool; 22],
    extra_iters: usize,
    wall_tangent_fix: bool,
) -> IntegrationReport {
    integrate_substeps_masked_ex_flags(
        states,
        dt_total,
        targets,
        active,
        precision,
        extra_iters,
        wall_tangent_fix,
        SolverSegmentFlags::default(),
    )
}

/// [`integrate_substeps_masked_ex`] 的 S7b-0a 开关形态。
///
/// `SolverSegmentFlags::default()` 与旧调用逐位等价；`carrier_precision=true` 只为
/// `probe_carrier` 槽位打开精确到达。`probe_carrier` 合法时额外写入测试读数
/// （投影前/后终点、`sep_dx_internal` 分解）；生产调用方 `probe_carrier=-1`，不写。
pub fn integrate_substeps_masked_ex_flags(
    states: &mut [MotionState; 22],
    dt_total: f64,
    targets: &[Option<Target>; 22],
    active: &[bool; 22],
    precision: &[bool; 22],
    extra_iters: usize,
    wall_tangent_fix: bool,
    flags: SolverSegmentFlags,
) -> IntegrationReport {
    let mut precision_local = *precision;
    let carrier_precision_applied = flags.carrier_precision
        && flags.probe_carrier >= 0
        && (flags.probe_carrier as usize) < states.len();
    if carrier_precision_applied {
        precision_local[flags.probe_carrier as usize] = true;
    }
    let precision: &[bool; 22] = &precision_local;
    let mut report = IntegrationReport::default();
    #[cfg(all(test))]
    {
        report.carrier_precision_applied = carrier_precision_applied;
    }
    // 余量读数的 capping 初值：窗口外 pair 的余量不小于此值；窗口内 pair 会更新。
    report.min_separation_margin_m = SEPARATION_MARGIN_MEASURE_M;
    report.min_wall_separation_margin_m = SEPARATION_MARGIN_MEASURE_M;
    let mut remaining = dt_total.max(0.0);
    let mut step = 0usize;
    while remaining > 1e-12 {
        let dt = remaining.min(SIM_DT);

        let mut vel_before = [(0.0, 0.0); 22];
        // S3b 边界-wall 路径：名义子步若被边界判为不可行（清零法向分量后仍超
        // `A_MAX·dt`），则预测输入使用**清零后的可执行轨迹**，分离预算基线也取清零后速度
        // （wall impulse 是外部约束，单独计入 boundary_infeasible）。普通路径完全不变。
        let mut sep_baseline = [(0.0, 0.0); 22];
        let mut wall_cleared = [false; 22];
        let mut nominal = *states;
        for id in 0..states.len() {
            if !active[id] {
                continue;
            }
            vel_before[id] = states[id].vel_mps;
            sep_baseline[id] = vel_before[id];
            if let Some(t) = targets[id] {
                // 名义子步：目标响应（零预测偏置），作为层 2 的起点。
                let step_out = step_motion(&states[id], t.pos_m, dt, precision[id]);
                // S7B0C_TEST_ONLY_BEGIN
                #[cfg(all(test))]
                let step_out = s7b0c_maybe_aligned_step(
                    &states[id],
                    t.pos_m,
                    dt,
                    precision[id],
                    flags.probe_carrier >= 0 && id == flags.probe_carrier as usize,
                    step_out,
                );
                #[cfg(all(test))]
                let step_out = s7b0c_v16_maybe_step(
                    &states[id],
                    t.pos_m,
                    dt,
                    precision[id],
                    flags.probe_carrier >= 0 && id == flags.probe_carrier as usize,
                    step_out,
                );
                // S7B0C_TEST_ONLY_END
                let nominal_state = step_out.state;
                nominal[id] = nominal_state;
                let nb = resolve_boundary(
                    nominal_state.pos_m,
                    nominal_state.vel_mps,
                    vel_before[id],
                    dt,
                );
                // D4.4#8 不可行可能在 `step_motion` 内部就已发生（边界清零后重预算仍超）；
                // 之前的接线只取 `.state`、丢掉了 `constraint_infeasible`，导致这种
                // 子步既未计入 boundary_infeasible，也拿不到清零后的分离基线
                // （seed1 t=214.3 id4：before vy=-1.006 → after vy=0，净 Δv=1.008）。
                if step_out.constraint_infeasible || nb.constraint_infeasible {
                    // 预测层必须看到钳到墙内、法向清零的可执行轨迹；分离预算基线取清零后速度。
                    nominal[id].pos_m = nb.pos;
                    nominal[id].vel_mps = nb.vel_cleared;
                    sep_baseline[id] = nb.vel_cleared;
                    wall_cleared[id] = true;
                    report.boundary_infeasible_count += 1;
                }
            }
        }
        // 层 2 预测：从（边界-wall 已钳制的）名义子步出发，在 horizon 内做
        // Gauss-Seidel 分离规划；修正计入 `sep_baseline` 的速度预算。
        let (predicted_pos, predicted_vel) = plan_predictive_separation(
            &nominal,
            &sep_baseline,
            targets,
            active,
            dt,
            extra_iters,
            wall_tangent_fix,
            &mut report,
        );
        // S7b-0a：层 2 预测对 probe carrier 的**直接** x 位移（本子步）。
        // `sep_dx_internal - separation_push_dx` 是跨子步传播/目标响应重分配残差
        // （段函数写入 `reallocation_dx`；分解字段只报告）。
        // S7B0A_TEST_ONLY_BEGIN
        #[cfg(all(test))]
        if flags.probe_carrier >= 0 && (flags.probe_carrier as usize) < states.len() {
            let cid = flags.probe_carrier as usize;
            report.separation_push_dx += predicted_pos[cid].0 - nominal[cid].pos_m.0;
        }
        // S7B0A_TEST_ONLY_END
        for id in 0..states.len() {
            if !active[id] {
                continue;
            }
            if targets[id].is_some() {
                // 直接提交层 2 规划终点（仍过第 8 步边界/重预算），避免「名义速度 + 偏置」
                // 再次经历非线性预算裁剪造成的计划/实际不一致。
                let boundary = resolve_boundary(
                    predicted_pos[id],
                    predicted_vel[id],
                    sep_baseline[id],
                    dt,
                );
                if boundary.constraint_infeasible {
                    // D4.4#8：位置越界 + 清零法向速度后总预算仍超——design 规定置
                    // `constraint_infeasible`（不静默）。单独计数，供 S3b 实际调度审计。
                    report.boundary_infeasible_count += 1;
                }
                // wall 路径：最终仍不可行时提交清零速度，避免球员带着外向速度贴边
                // （下一子步会重复被墙拒绝，分离层也无法工作）。普通路径语义不变。
                let final_vel = if wall_cleared[id] && boundary.constraint_infeasible {
                    boundary.vel_cleared
                } else {
                    boundary.vel
                };
                // 墙清零是外部约束脉冲，但**提交速度**仍须遵守子步硬预算
                // `|Δv| ≤ A_MAX·dt`。超出的法向分量留在下一子步继续衰减，
                // 避免把 1.397 m/s 这类超预算速度直接写进 mover/事件（审阅 High）。
                let final_vel = if wall_cleared[id] {
                    limit_velocity_delta(final_vel, vel_before[id], A_MAX * dt)
                } else {
                    final_vel
                };
                let speed = norm(final_vel);
                let heading = if speed > V_EPS {
                    final_vel.1.atan2(final_vel.0)
                } else {
                    states[id].heading
                };
                states[id] = MotionState {
                    pos_m: boundary.pos,
                    vel_mps: final_vel,
                    heading,
                    mode: states[id].mode,
                };
            }
        }

        // S7b-0a：投影前目标响应终点（probe carrier；测试构建）。层 2 提交后的实际状态
        // 就是「预测的 pre-commit 终点」；投影层之后记录 post-projection 终点。
        // S7B0A_TEST_ONLY_BEGIN
        #[cfg(all(test))]
        let pre_projection_end = if flags.probe_carrier >= 0
            && (flags.probe_carrier as usize) < states.len()
        {
            Some(states[flags.probe_carrier as usize].pos_m)
        } else {
            None
        };
        // S7B0A_TEST_ONLY_END

        project_same_team(
            states,
            targets,
            active,
            &sep_baseline,
            &wall_cleared,
            dt,
            step,
            SEPARATION_MIN_DIST_M,
            &mut report,
        );

        // S7B0A_TEST_ONLY_BEGIN
        #[cfg(all(test))]
        if let Some(pre) = pre_projection_end {
            report.pre_projection_predicted_end = Some(pre);
            report.post_projection_projected_end =
                Some(states[flags.probe_carrier as usize].pos_m);
        }
        // S7B0A_TEST_ONLY_END

        // S7B0C_TEST_ONLY_BEGIN
        #[cfg(all(test))]
        {
            s7b0c_s1_record_actual_pair_distances(states);
            s7b0c_record_carrier_substep_y(flags.probe_carrier, states);
        }
        // S7B0C_TEST_ONLY_END
        // 实际（投影后）同队最小间距余量：`d − 2.2m`。这是 0/200 门的真实余量读数；
        // 预测层的 `d_min` 会因轨迹交叉接近 0，不能当作该余量。
        let measure_m = SEPARATION_MIN_DIST_M + SEPARATION_MARGIN_MEASURE_M;
        for (team_start, team_end) in [(0usize, 11usize), (11usize, 22usize)] {
            for a in team_start..team_end {
                if !active[a] {
                    continue;
                }
                for b in a + 1..team_end {
                    if !active[b] {
                        continue;
                    }
                    let d = dist(states[a].pos_m, states[b].pos_m);
                    if d > measure_m {
                        continue;
                    }
                    let margin = d - SEPARATION_MIN_DIST_M;
                    let wall = near_pitch_wall(states[a].pos_m) || near_pitch_wall(states[b].pos_m);
                    if margin < report.min_separation_margin_m {
                        report.min_separation_margin_m = margin;
                        report.min_separation_margin_pair = (a, b);
                        report.min_separation_margin_wall_near = wall;
                    }
                    if wall && margin < report.min_wall_separation_margin_m {
                        report.min_wall_separation_margin_m = margin;
                    }
                }
            }
        }

        remaining -= dt;
        step += 1;
    }
    report
}

/// 预测层的**分离优先预算分配**：给定球员从 `vel_before` 出发的目标响应向量 `t`
/// 与本次分离修正 `s`，在 `|Δv_total| ≤ A_MAX·dt` 内优先保留 `s`，按需缩小 `t`。
///
/// 为什么不能直接 `apply_separation_correction(vel_before, planned, s)`：名义目标响应
/// 可能已占用大部分预算（起步加速 0.64/0.8 m/s），叠加式裁剪只给分离留下 0.16 m/s，
/// 会在状态切换后的第一个子步放过一次真实接近。D4.4 第 5 步的预算本意是**总向量**
/// 上限，不是「目标响应优先」；预测层在冲突时让出目标方向分量是允许的（速度更小）。
///
/// 返回 `(最终 Δv, 是否发生预算缩放)`。
// S7B0A_TEST_ONLY_BEGIN
/// S7b-0a 测试访问器：直接单测 `prioritized_budget_delta` 的非零 `s` 收缩。
#[cfg(all(test))]
pub fn prioritized_budget_delta_for_test(t: Vec2, s: Vec2, budget: f64) -> (Vec2, bool) {
    prioritized_budget_delta(t, s, budget)
}

/// S7b-0a 测试访问器：向量模。
#[cfg(all(test))]
pub fn norm_for_test(v: Vec2) -> f64 {
    norm(v)
}
// S7B0A_TEST_ONLY_END

fn prioritized_budget_delta(t: Vec2, s: Vec2, budget: f64) -> (Vec2, bool) {
    let s_len = norm(s);
    if s_len > budget {
        return (scale(s, budget / s_len), true);
    }
    if norm(add(t, s)) <= budget {
        return (add(t, s), false);
    }
    let a = dot(t, t);
    if a <= 1e-12 {
        return (s, true);
    }
    let b = 2.0 * dot(t, s);
    let c = dot(s, s) - budget * budget;
    let disc = (b * b - 4.0 * a * c).max(0.0);
    let alpha = ((-b + disc.sqrt()) / (2.0 * a)).clamp(0.0, 1.0);
    (add(scale(t, alpha), s), true)
}

/// 预测层（D4.5 层 2）：从名义子步结果出发，对每个同队 pair 在
/// `horizon = max(0.75s, 到最近接近时间)` 内求最近距离；D4.5 硬阈值为 `<2.2m`，
/// S5a 预注册 0.4m 提前量（检测/收敛门 2.6m），沿**预测相对速度的确定性垂线**调整
/// 速度（增益 1），修正经 [`apply_separation_correction`] 计入 `A_MAX·dt` 总预算。
/// 投影硬门仍是 2.2m；提前量不降低门，只让修正早发生（ablation 见 plan §S5a）。
///
/// 用 Gauss-Seidel 迭代（上限 [`SEPARATION_PREDICT_ITERS`]）：每轮用更新后的预测位置/
/// 速度重算，避免「多 pair 各自加偏置」把球员推入第三个队友（基础版偏置叠加实测会造成
/// 冲突）。返回层 2 规划的本子步终点/速度；层 3 投影只作防御网。
fn plan_predictive_separation(
    nominal: &[MotionState; 22],
    vel_before: &[Vec2; 22],
    targets: &[Option<Target>; 22],
    active: &[bool; 22],
    dt: f64,
    extra_iters: usize,
    wall_tangent_fix: bool,
    report: &mut IntegrationReport,
) -> ([Vec2; 22], [Vec2; 22]) {
    let mut planned_pos = [(0.0, 0.0); 22];
    let mut planned_vel = [(0.0, 0.0); 22];
    for id in 0..22usize {
        planned_pos[id] = nominal[id].pos_m;
        planned_vel[id] = nominal[id].vel_mps;
    }
    // S7B0C_TEST_ONLY_BEGIN
    #[cfg(all(test))]
    s7b0c_s1_begin_substep(nominal);
    // S7B0C_TEST_ONLY_END
    // 预注册的预测**提前量**：检测门不是硬 2.2m，而是 2.2m + margin（见 plan §S5a
    // 预注册条目）；硬投影门仍是 2.2m。margin 的作用是让 10Hz 离散步进在到达硬门
    // 前就有足够时间改变速度（严格 2.2m 触发的 ablation 见 note）。
    let trigger_m = SEPARATION_PREDICT_TRIGGER_M + SEPARATION_PREDICT_TARGET_MARGIN_M;
    let dt_pos = dt.max(1e-12);
    for iter in 0..SEPARATION_PREDICT_ITERS + extra_iters {
        let extra_round = iter >= SEPARATION_PREDICT_ITERS;
        let mut extra_round_scanned = false;
        let mut changed = false;
        // 直接遍历同队 pair（[0,11) / [11,22)），跳过跨队检查；pair 顺序与旧
        // `a in 0..22, b in a+1..22` + 同队过滤逐位一致（主队 pair 先、客队 pair 后）。
        for (team_start, team_end) in [(0usize, 11usize), (11usize, 22usize)] {
            for a in team_start..team_end {
                if !active[a] {
                    continue;
                }
                for b in a + 1..team_end {
                    if !active[b] {
                        continue;
                    }
                    // 两人都没有目标（纯静止约束）时预测层无事可做，交给投影层记录残留。
                    if targets[a].is_none() && targets[b].is_none() {
                        continue;
                    }
                    if extra_round {
                        report.prediction_extra_pair_scans += 1;
                        extra_round_scanned = true;
                    }
                    let (t_close, d_min_sq) = closest_approach_sq(
                        planned_pos[a],
                        planned_pos[b],
                        planned_vel[a],
                        planned_vel[b],
                    );
                    let wall_near = near_pitch_wall(planned_pos[a]) || near_pitch_wall(planned_pos[b]);
                    // A：贴边 pair 用 2.2+W（W=0.85）检测/收敛门；普通 pair 仍 2.2+0.40。
                    let pair_trigger_m = if wall_near {
                        SEPARATION_MIN_DIST_M + SEPARATION_WALL_TARGET_MARGIN_M
                    } else {
                        trigger_m
                    };
                    // 触发门 `d_min >= pair_trigger − 1e-9` 的平方等价形式（保持原容差）。
                    let trigger_lo = pair_trigger_m - 1e-9;
                    if d_min_sq >= trigger_lo * trigger_lo {
                        continue;
                    }
                    // A：额外轮只处理硬门附近的 pair（d_min < 2.2+0.1m），避免远 pair 改流。
                    if extra_round {
                        let safety_lo =
                            SEPARATION_MIN_DIST_M + SEPARATION_PREDICT_EXTRA_WINDOW_M - 1e-9;
                        if d_min_sq >= safety_lo * safety_lo {
                            continue;
                        }
                    }
                    let d_min = d_min_sq.sqrt();
                    if iter == 0 {
                        report.prediction_pairs += 1;
                        if wall_near {
                            report.prediction_wall_margin_triggers += 1;
                        }
                    }
                    let r = sub(planned_pos[b], planned_pos[a]);
                    let relative_v = sub(planned_vel[b], planned_vel[a]);
                    let normal = separation_side_normal(r, relative_v, a, b);
                    // S3b 边界盲区修复：默认仍沿相对速度的**侧向垂线**分离（D4.5 原语义），
                    // 并按球场边界分配预算（贴墙且方向指向场外的球员不分配份额）。
                    // 但 pair 已违反硬门且**至少一人贴边**时，侧向垂线可能与位置连线近乎
                    // 正交（贴边 pair 的典型几何），预算无法转化为距离增益；此时改用
                    // **位置连线**方向。硬门 2.2m / A_MAX·dt / 0.4m 提前量均不变。
                    let rn = norm(r);
                    // 贴边 pair 的位置连线方向 always（S3b A 配置），仍只改层 2 方向选择，
                    // 不改硬门/预算/普通 0.4m 提前量。
                    let (mut dir_a, mut dir_b) = if wall_near && rn > 1e-9 {
                        report.prediction_line_directions += 1;
                        let u = scale(r, 1.0 / rn);
                        (scale(u, -1.0), u)
                    } else {
                        (scale(normal, -1.0), normal)
                    };
                    // C1a S3c：贴墙球员的分离方向若指向场外，
                    // 改用沿墙切向中远离对方的方向（否则该侧预算全部被 clamp 丢掉）。
                    if wall_tangent_fix && wall_near {
                        if near_pitch_wall(planned_pos[a])
                            && direction_hits_wall(planned_pos[a], dir_a)
                        {
                            dir_a = wall_tangent_dir(planned_pos[a], planned_pos[b]);
                        }
                        if near_pitch_wall(planned_pos[b])
                            && direction_hits_wall(planned_pos[b], dir_b)
                        {
                            dir_b = wall_tangent_dir(planned_pos[b], planned_pos[a]);
                        }
                    }
                    // 边界感知份额：贴墙且方向指向场外的球员不能移动，预算全给另一人，
                    // 避免「一半预算被 clamp 丢掉」导致层 2 计划仍 <2.2m。
                    let feasible_a = !direction_hits_wall(planned_pos[a], dir_a);
                    let feasible_b = !direction_hits_wall(planned_pos[b], dir_b);
                    let movable_a = targets[a].is_some() && feasible_a;
                    let movable_b = targets[b].is_some() && feasible_b;
                    let (share_a, share_b) = match (movable_a, movable_b) {
                        (true, true) => (0.5, 0.5),
                        (true, false) => (1.0, 0.0),
                        (false, true) => (0.0, 1.0),
                        (false, false) => continue,
                    };
                    let deficit = pair_trigger_m - d_min;
                    // 最近接近时刻已过去（t_close=0）时按一个子步计算所需横向速度。
                    let t_eff = t_close.max(dt_pos);
                    let v_req = (deficit / t_eff * SEPARATION_PREDICT_GAIN).min(V_MAX);
                    report.max_prediction_bias_mps = report.max_prediction_bias_mps.max(v_req);
                    // S7B0C_TEST_ONLY_BEGIN
                    #[cfg(all(test))]
                    if s7b0c_s1_should_handle(a, b) {
                        s7b0c_s1_apply_pair(
                            a,
                            b,
                            dir_a,
                            dir_b,
                            v_req,
                            dt,
                            wall_near,
                            movable_a,
                            movable_b,
                            share_a,
                            share_b,
                            pair_trigger_m,
                            d_min_sq,
                            &mut planned_pos,
                            &mut planned_vel,
                            vel_before,
                            report,
                        );
                        changed = true;
                        continue;
                    }
                    // S7B0C_TEST_ONLY_END
                    for (id, dir, share) in [(a, dir_a, share_a), (b, dir_b, share_b)] {
                        if share <= 0.0 {
                            continue;
                        }
                        let delta = scale(dir, v_req * share);
                        // 分离优先：在 A_MAX·dt 内保留 delta，必要时缩小目标响应分量；
                        // 最终仍由 `apply_separation_correction` 做官方预算判定（硬门口径）。
                        let target_part = sub(planned_vel[id], vel_before[id]);
                        let (new_delta, scaled) =
                            prioritized_budget_delta(target_part, delta, A_MAX * dt);
                        // 官方硬门：`|Δv_total| = |new_delta| ≤ A_MAX·dt`。分离优先解已把
                        // 「目标响应 + 分离修正」合成为一个总向量，故以 `vel_before` 为基准
                        // 交给 `apply_separation_correction` 判定（它按总向量裁剪）。
                        let gate = apply_separation_correction(
                            vel_before[id],
                            vel_before[id],
                            new_delta,
                            dt,
                        );
                        if !gate.feasible {
                            continue;
                        }
                        if scaled || gate.clipped {
                            report.prediction_clipped += 1;
                        }
                        let new_vel = gate.vel_final;
                        let change = sub(new_vel, planned_vel[id]);
                        if norm(change) > 0.0 {
                            planned_pos[id] = metric::clamp_to_pitch_m(add(
                                planned_pos[id],
                                scale(change, dt),
                            ));
                            planned_vel[id] = new_vel;
                            report.prediction_corrections += 1;
                            changed = true;
                        }
                    }
                }
            }
        }
        if extra_round && extra_round_scanned {
            report.prediction_extra_rounds += 1;
        }
        if !changed {
            break;
        }
    }
    // S7B0C_TEST_ONLY_BEGIN
    #[cfg(all(test))]
    s7b0c_s1_finalize_pairs(&planned_pos, &planned_vel);
    #[cfg(all(test))]
    s7b0c_s1_end_substep(&planned_vel, nominal, dt);
    // S7B0C_TEST_ONLY_END
    (planned_pos, planned_vel)
}

/// S5a harness / S3b 交接点的**入场清理**：从 2Hz 切片继承的状态可能带 `<2.2m` 残留
/// （S5a 的 `constraint_infeasible` 只报告、不阻断）。进入 10Hz 前用同一层 3 硬预算把
/// 这些**既有**违规清一次；返回的报告由调用方作为 `entry_*` 单独统计，**不计入**
/// `projection_triggers`（后者只衡量预测层在开放比赛内的表现）。
///
/// S5a harness 与 S3b 的开放比赛交接（`anchor_motion_for_open_play`）共用本函数；
/// 生产路径只在交接点调用一次，报告计入 `entry_*`，**不计入** `projection_triggers`。
pub fn project_entry_separation(
    states: &mut [MotionState; 22],
    targets: &[Option<Target>; 22],
    active: &[bool; 22],
    dt: f64,
) -> IntegrationReport {
    let mut report = IntegrationReport::default();
    let vel_before: [Vec2; 22] = std::array::from_fn(|i| states[i].vel_mps);
    // 入场缓冲：把 pair 推到 2.2m + 5cm，给第一个子步的起步加速/转向留余量。
    let no_wall = [false; 22];
    project_same_team(
        states,
        targets,
        active,
        &vel_before,
        &no_wall,
        dt,
        0,
        SEPARATION_MIN_DIST_M + SEPARATION_ENTRY_CUSHION_M,
        &mut report,
    );
    report
}

/// S7b-0a：legacy swept-light 的 carrier 份额（与 `lib.rs::SWEPT_LIGHT_SHARE` 同值）。
pub const SWEPT_LIGHT_SHARE: f64 = 0.12;
/// S7b-0a：拍内扫掠阈值（与 `lib.rs::SAME_TEAM_SWEPT_MIN_M` 同值同源：2.2 − 0.06）。
pub const SAME_TEAM_SWEPT_MIN_M: f64 = crate::SAME_TEAM_MIN_DIST_M - 0.06;
/// 拍内扫掠侧向推移的几何上限（米；与 legacy 同值，只防极端几何）。
const SAME_TEAM_SWEPT_PUSH_CAP_M: f64 = crate::SAME_TEAM_MIN_DIST_M * 3.0;
/// 同队分离迭代上限（与 legacy 同值）。
const SAME_TEAM_SEPARATION_MAX_ROUNDS: usize = 12;

/// S7b-0a：swept-light 的测试注入变异（正对照/变异矩阵用；生产永不设置）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SweptLightMutation {
    /// 正常 legacy 语义：carrier 承担 0.12，队友 0.88；失败时回退 0.5/0.5。
    #[default]
    None,
    /// 0.12→0（carrier 份额 0，队友 1.0）：正对照必须因此变红（记录份额 ≠ 0.12/0.5）。
    ZeroShare,
    /// 完全省略 swept-light 修正：0.5 s 区间门必须因此变红。
    Omit,
}

/// S7b-0a：一次 legacy swept-light 段修正的读数。
#[derive(Debug, Clone, Copy, Default)]
pub struct SweptLightOutcome {
    /// 是否实际修改了任何终点位置。
    pub applied: bool,
    /// 实际取得最优轨迹的份额（0.12 或 0.5；未应用/单侧可动时为 0 或 1）。
    pub share: f64,
    /// 修正前（按份额分摊前）**carrier pair** 所需侧推向量模（米；自然接触证据）。
    /// 非 carrier pair 不写入本字段。
    pub pre_share_correction_m: f64,
    /// 修正前 **carrier** 的请求侧推向量（米；方向 = carrier 实际 push 方向）。
    /// 无 carrier pair（或 carrier=-1）时为 0。`worst_pair` 仍是全 pair 的诊断，
    /// 两者不是同一语义。
    pub pre_share_vec: Vec2,
    /// carrier 的段末位置 − 段首位置（米；applied swept 修正的净位移）。
    pub carrier_applied_delta: Vec2,
    /// 是否观察到 0.5 fallback 份额（v12 “control must observe ≥1 0.5 decision”）。
    pub fallback_0_5_observed: bool,
    /// 修正后 0.5 s 区间（start→end 线性插值）最小同队间距（米）。
    pub min_swept_m: f64,
    /// 0.1 s 子步端点最小同队间距（米；诊断，由调用方传入）。
    pub min_swept_substep_m: f64,
    /// 修正后同队端点最小余量（米，`d − 2.2`）。
    pub endpoint_min_margin_m: f64,
    /// 最恶劣 pair（只报告）。
    pub worst_pair: (usize, usize),
    /// 预算缩减次数（只报告）。
    pub clipped: u64,
}

#[inline]
fn metric_pos(p: Vec2) -> Vec2 {
    p
}

#[inline]
fn pitch_clamp_m(p: Vec2) -> Vec2 {
    metric::clamp_to_pitch_m(p)
}

/// 该米制位置沿 `dir` 是否被球场边界挡住（贴边且方向指向场外）。
fn direction_hits_wall_m(pos: Vec2, dir: Vec2) -> bool {
    const WALL_EPS: f64 = 1e-9;
    (pos.0 <= WALL_EPS && dir.0 < -WALL_EPS)
        || (pos.0 >= PITCH_LENGTH_M - WALL_EPS && dir.0 > WALL_EPS)
        || (pos.1 <= WALL_EPS && dir.1 < -WALL_EPS)
        || (pos.1 >= PITCH_WIDTH_M - WALL_EPS && dir.1 > WALL_EPS)
}

/// 两条米制线性轨迹（start→end）的最近距离与最近点参数 `sk ∈ [0,1]`。
pub fn trajectory_min_separation_m(
    a0: Vec2,
    a1: Vec2,
    b0: Vec2,
    b1: Vec2,
) -> (f64, f64) {
    let r0 = sub(a0, b0);
    let r1 = sub(a1, b1);
    let d = sub(r1, r0);
    let vv = dot(d, d);
    let sk = if vv < 1e-12 {
        0.0
    } else {
        (-dot(r0, d) / vv).clamp(0.0, 1.0)
    };
    let r = add(r0, scale(d, sk));
    (norm(r), sk)
}

/// 当前状态（子步端点）的同队最小间距（米）与 pair。
pub fn min_same_team_separation_m(
    states: &[MotionState; 22],
    active: &[bool; 22],
) -> (f64, (usize, usize)) {
    let mut best = (f64::INFINITY, (0usize, 0usize));
    for (team_start, team_end) in [(0usize, 11usize), (11usize, 22usize)] {
        for a in team_start..team_end {
            if !active[a] {
                continue;
            }
            for b in a + 1..team_end {
                if !active[b] {
                    continue;
                }
                let d = dist(states[a].pos_m, states[b].pos_m);
                if d < best.0 {
                    best = (d, (a, b));
                }
            }
        }
    }
    best
}

/// 段 start→end 线性轨迹（0.5 s emitted-beat 区间）的同队最小间距（米）与 pair。
pub fn min_swept_separation_segment_m(
    start: &[MotionState; 22],
    end: &[MotionState; 22],
    active: &[bool; 22],
) -> (f64, (usize, usize)) {
    let mut best = (f64::INFINITY, (0usize, 0usize));
    for (team_start, team_end) in [(0usize, 11usize), (11usize, 22usize)] {
        for a in team_start..team_end {
            if !active[a] {
                continue;
            }
            for b in a + 1..team_end {
                if !active[b] {
                    continue;
                }
                let (dmin, _) = trajectory_min_separation_m(
                    start[a].pos_m,
                    end[a].pos_m,
                    start[b].pos_m,
                    end[b].pos_m,
                );
                if dmin < best.0 {
                    best = (dmin, (a, b));
                }
            }
        }
    }
    best
}

/// 单名球员的分离位置预算（米；`A_MAX·dt²`，与 legacy `SeparationPushBudget` 同口径）。
struct SweptBudget {
    dt: f64,
    used: [Vec2; 22],
    clipped: u64,
}

impl SweptBudget {
    fn new(dt: f64) -> Self {
        SweptBudget {
            dt: dt.max(0.0),
            used: [(0.0, 0.0); 22],
            clipped: 0,
        }
    }
    fn remaining_m(&self, id: usize) -> f64 {
        let budget = A_MAX * self.dt * self.dt;
        (budget - norm(self.used[id])).max(0.0)
    }
    /// 请求把 `id` 从 `from` 推到 `to`（米制），返回预算内可达位置。
    fn push(&mut self, id: usize, from: Vec2, to: Vec2) -> Vec2 {
        if self.dt <= 0.0 || from == to {
            return from;
        }
        let desired = sub(to, from);
        let total = add(self.used[id], desired);
        let dt = self.dt;
        let outcome = apply_separation_correction(
            (0.0, 0.0),
            (0.0, 0.0),
            (total.0 / dt, total.1 / dt),
            dt,
        );
        if outcome.clipped {
            self.clipped += 1;
        }
        let applied_total = scale(outcome.applied_delta_v, dt);
        let additional = sub(applied_total, self.used[id]);
        self.used[id] = applied_total;
        add(from, additional)
    }
}

/// S7b-0a：把 legacy `sweep_pair_lateral` 的**两档份额循环**搬到连续段的
/// start→end 0.5 s 区间（米制）。
///
/// 语义逐条对应 `lib.rs::separate_same_team_m_tallied` 的 sweep 路径：
/// - 端点分离仍按 2.2 m（每轮先做端点、再做拍内扫掠；共享 `A_MAX·dt²` 预算）；
/// - 起点已 < 2.14 m 的 pair 本拍无解，跳过（起点不可动）；
/// - carrier 侧承担 `SWEPT_LIGHT_SHARE=0.12`，队友 0.88；若 0.12 达不到 2.14 m，
///   回退到 0.5/0.5 再试，取轨迹最优者；
/// - 墙边且推移方向指向场外的球员不承担份额；
/// - 推移上限 `SAME_TEAM_SWEPT_PUSH_CAP_M`、pair 内 8 轮、全局 12 轮。
///
/// `mutation` 仅供 S7b-0a 正对照/变异测试；生产传 `None`。
#[allow(clippy::too_many_arguments)]
pub fn apply_legacy_swept_light_segment(
    start: &[MotionState; 22],
    end: &mut [MotionState; 22],
    targets: &[Option<Target>; 22],
    active: &[bool; 22],
    carrier: i32,
    dt: f64,
    substep_min_m: f64,
    mutation: SweptLightMutation,
) -> SweptLightOutcome {
    let start_pos: [Vec2; 22] = std::array::from_fn(|i| metric_pos(start[i].pos_m));
    let mut pos: [Vec2; 22] = std::array::from_fn(|i| metric_pos(end[i].pos_m));
    let mut outcome = SweptLightOutcome {
        min_swept_substep_m: substep_min_m,
        ..Default::default()
    };
    if !active.iter().any(|&a| a) || mutation == SweptLightMutation::Omit {
        let (dmin, pair) = min_swept_separation_segment_m(start, end, active);
        let (ep, _) = min_endpoint_separation_m(&pos, active);
        outcome.min_swept_m = dmin;
        outcome.worst_pair = pair;
        outcome.endpoint_min_margin_m = ep - crate::SAME_TEAM_MIN_DIST_M;
        return outcome;
    }
    let mut budget = SweptBudget::new(dt);
    let mut touched = false;
    let mut share_recorded = false;
    for _ in 0..SAME_TEAM_SEPARATION_MAX_ROUNDS {
        let mut changed = false;
        for (team_start, team_end) in [(0usize, 11usize), (11usize, 22usize)] {
            for a in team_start..team_end {
                if !active[a] {
                    continue;
                }
                for b in a + 1..team_end {
                    if !active[b] {
                        continue;
                    }
                    // ---- 端点分离（2.2 m；与 legacy 同） ----
                    let d_end = dist(pos[a], pos[b]);
                    if d_end < crate::SAME_TEAM_MIN_DIST_M - 1e-9 {
                        let u = if d_end < 1e-9 {
                            (1.0, 0.0)
                        } else {
                            scale(sub(pos[b], pos[a]), 1.0 / d_end)
                        };
                        let pa = pos[a];
                        let pb = pos[b];
                        let a_movable =
                            targets[a].is_some() && budget.remaining_m(a) > 1e-9;
                        let b_movable =
                            targets[b].is_some() && budget.remaining_m(b) > 1e-9;
                        if !a_movable && !b_movable {
                            continue;
                        }
                        let (sa, sb) = match (a_movable, b_movable) {
                            (true, true) => (0.5, 0.5),
                            (true, false) => (1.0, 0.0),
                            (false, true) => (0.0, 1.0),
                            (false, false) => unreachable!(),
                        };
                        let gap = crate::SAME_TEAM_MIN_DIST_M - d_end;
                        if a_movable {
                            let want = pitch_clamp_m(add(pa, scale(u, -gap * sa)));
                            let got = budget.push(a, pa, want);
                            if got != pa {
                                pos[a] = got;
                                changed = true;
                            }
                        }
                        if b_movable {
                            let want = pitch_clamp_m(add(pb, scale(u, gap * sb)));
                            let got = budget.push(b, pb, want);
                            if got != pb {
                                pos[b] = got;
                                changed = true;
                            }
                        }
                    }
                    // ---- 拍内扫掠（0.5 s 区间；legacy 两档份额） ----
                    if dist(start_pos[a], start_pos[b]) < SAME_TEAM_SWEPT_MIN_M {
                        continue;
                    }
                    let (dmin0, _) =
                        trajectory_min_separation_m(start_pos[a], pos[a], start_pos[b], pos[b]);
                    if dmin0 >= SAME_TEAM_SWEPT_MIN_M {
                        continue;
                    }
                    let (_, sk0) =
                        trajectory_min_separation_m(start_pos[a], pos[a], start_pos[b], pos[b]);
                    if sk0 < 1e-9 {
                        continue;
                    }
                    // 最近点调整方向（与 legacy 相同：沿当前最近点的相对位置连线）。
                    let r0 = sub(start_pos[a], start_pos[b]);
                    let r1 = sub(pos[a], pos[b]);
                    let d = sub(r1, r0);
                    let sk = sk0;
                    let r = add(r0, scale(d, sk));
                    let u = if norm(r) < 1e-9 {
                        let l = norm(d);
                        if l < 1e-12 {
                            (1.0, 0.0)
                        } else {
                            (-d.1 / l, d.0 / l)
                        }
                    } else {
                        scale(r, 1.0 / norm(r))
                    };
                    // 实际推移方向（与下面的 `nca=ca+u*la` / `ncb=cb-u*lb` 一致）：
                    // a 沿 +u、b 沿 -u。wall feasibility 必须检查**实际**方向。
                    let dir_a = u;
                    let dir_b = scale(u, -1.0);
                    let a_feasible = !direction_hits_wall_m(pos[a], dir_a);
                    let b_feasible = !direction_hits_wall_m(pos[b], dir_b);
                    let a_movable = targets[a].is_some()
                        && a_feasible
                        && budget.remaining_m(a) > 1e-9;
                    let b_movable = targets[b].is_some()
                        && b_feasible
                        && budget.remaining_m(b) > 1e-9;
                    if !a_movable && !b_movable {
                        continue;
                    }
                    let gap = SAME_TEAM_SWEPT_MIN_M - dmin0;
                    let required = gap / sk;
                    // carrier-specific pre-share vector（方向 = carrier 实际 push）。
                    if (carrier == a as i32 || carrier == b as i32)
                        && required > outcome.pre_share_correction_m
                    {
                        outcome.pre_share_correction_m = required;
                        let carrier_dir = if carrier == a as i32 {
                            u
                        } else {
                            scale(u, -1.0)
                        };
                        outcome.pre_share_vec = scale(carrier_dir, required);
                    }
                    let share = if mutation == SweptLightMutation::ZeroShare {
                        0.0
                    } else {
                        SWEPT_LIGHT_SHARE
                    };
                    let base = match (a_movable, b_movable) {
                        (true, false) => (1.0, 0.0),
                        (false, true) => (0.0, 1.0),
                        (true, true) => {
                            if carrier == a as i32 {
                                (share, 1.0 - share)
                            } else if carrier == b as i32 {
                                (1.0 - share, share)
                            } else {
                                (0.5, 0.5)
                            }
                        }
                        (false, false) => continue,
                    };
                    let shares: [[f64; 2]; 2] = [
                        [base.0, base.1],
                        if a_movable && b_movable {
                            [0.5, 0.5]
                        } else {
                            [base.0, base.1]
                        },
                    ];
                    let mut best = (pos[a], pos[b]);
                    let mut best_dmin = -1.0f64;
                    let mut best_share = base.0.max(base.1);
                    for [wa, wb] in shares {
                        let (mut ca, mut cb) = (pos[a], pos[b]);
                        for _ in 0..8 {
                            let (dmin, sk) = trajectory_min_separation_m(
                                start_pos[a], ca, start_pos[b], cb,
                            );
                            if dmin >= SAME_TEAM_SWEPT_MIN_M || sk < 1e-9 {
                                break;
                            }
                            let r0 = sub(start_pos[a], start_pos[b]);
                            let r1 = sub(ca, cb);
                            let d = sub(r1, r0);
                            let r = add(r0, scale(d, sk));
                            let u = if norm(r) < 1e-9 {
                                let l = norm(d);
                                if l < 1e-12 {
                                    (1.0, 0.0)
                                } else {
                                    (-d.1 / l, d.0 / l)
                                }
                            } else {
                                scale(r, 1.0 / norm(r))
                            };
                            let gap = SAME_TEAM_SWEPT_MIN_M - dmin;
                            let la = gap * wa / sk;
                            let lb = gap * wb / sk;
                            let nca = pitch_clamp_m(add(ca, scale(u, la)));
                            let ncb = pitch_clamp_m(add(cb, scale(u, -lb)));
                            if nca == ca && ncb == cb {
                                break;
                            }
                            if a_movable
                                && dist(nca, pos[a]) > SAME_TEAM_SWEPT_PUSH_CAP_M
                            {
                                break;
                            }
                            if b_movable
                                && dist(ncb, pos[b]) > SAME_TEAM_SWEPT_PUSH_CAP_M
                            {
                                break;
                            }
                            // 两档份额先在**纯几何**下求解（与 legacy `sweep_pair_lateral`
                            // 相同）；预算只在选定 best 后应用一次。
                            if nca == ca && ncb == cb {
                                break;
                            }
                            ca = nca;
                            cb = ncb;
                        }
                        let (dm, _) = trajectory_min_separation_m(
                            start_pos[a], ca, start_pos[b], cb,
                        );
                        if dm > best_dmin {
                            best_dmin = dm;
                            best = (ca, cb);
                            best_share = if carrier == a as i32 {
                                wa
                            } else if carrier == b as i32 {
                                wb
                            } else {
                                wa.max(wb)
                            };
                        }
                        if best_dmin >= SAME_TEAM_SWEPT_MIN_M {
                            break;
                        }
                    }
                    let applied_a = if a_movable {
                        budget.push(a, pos[a], best.0)
                    } else {
                        pos[a]
                    };
                    let applied_b = if b_movable {
                        budget.push(b, pos[b], best.1)
                    } else {
                        pos[b]
                    };
                    if applied_a != pos[a] || applied_b != pos[b] {
                        pos[a] = applied_a;
                        pos[b] = applied_b;
                        // 只记录**首个实际应用**的 carrier-pair 份额（0.12/0.5）；
                        // 单侧可动 pair 的 1.0 不覆盖该语义。
                        if !share_recorded
                            && a_movable
                            && b_movable
                            && (carrier == a as i32 || carrier == b as i32)
                        {
                            outcome.share = best_share;
                            share_recorded = true;
                        }
                        if best_share == 0.5
                            && a_movable
                            && b_movable
                            && (carrier == a as i32 || carrier == b as i32)
                        {
                            outcome.fallback_0_5_observed = true;
                        }
                        changed = true;
                    }
                }
            }
        }
        if changed {
            touched = true;
        } else {
            break;
        }
    }
    // 写回终点位置（只改位置；不改速度/朝向）。
    for id in 0..22usize {
        if active[id] {
            end[id].pos_m = pos[id];
        }
    }
    if carrier >= 0 && (carrier as usize) < 22 {
        outcome.carrier_applied_delta =
            sub(end[carrier as usize].pos_m, start_pos[carrier as usize]);
    }
    let (dmin, pair) = min_swept_separation_segment_m(start, end, active);
    let (ep, _) = min_endpoint_separation_m(&pos, active);
    outcome.applied = touched;
    outcome.min_swept_m = dmin;
    outcome.worst_pair = pair;
    outcome.endpoint_min_margin_m = ep - crate::SAME_TEAM_MIN_DIST_M;
    outcome.clipped = budget.clipped;
    outcome
}

fn min_endpoint_separation_m(pos: &[Vec2; 22], active: &[bool; 22]) -> (f64, (usize, usize)) {
    let mut best = (f64::INFINITY, (0usize, 0usize));
    for (team_start, team_end) in [(0usize, 11usize), (11usize, 22usize)] {
        for a in team_start..team_end {
            if !active[a] {
                continue;
            }
            for b in a + 1..team_end {
                if !active[b] {
                    continue;
                }
                let d = dist(pos[a], pos[b]);
                if d < best.0 {
                    best = (d, (a, b));
                }
            }
        }
    }
    best
}

/// 视野内最近接近：返回 `(最近接近时刻, 最近距离)`。
///
/// 视野 = `max(SEPARATION_HORIZON_S, 到最近接近时间)`（D4.5 层 2）：若相对速度会让
/// 两人在 0.75s 之后才最近，则视野扩展到该时刻；若最近时刻已过去或相对速度为零，
/// 取当前距离。
fn closest_approach(
    pos_a: Vec2,
    pos_b: Vec2,
    vel_a: Vec2,
    vel_b: Vec2,
) -> (f64, f64) {
    let (t, d_sq) = closest_approach_sq(pos_a, pos_b, vel_a, vel_b);
    (t, d_sq.sqrt())
}

/// [`closest_approach`] 的平方距离形态：预测层每子步对同队全部 pair 调用，
/// 先用平方距离与触发门比较，避免对远 pair 做无用的 sqrt（行为逐位等价：
/// 触发判定 `d_min >= trigger` ⇔ `d_min² >= trigger²`）。
fn closest_approach_sq(
    pos_a: Vec2,
    pos_b: Vec2,
    vel_a: Vec2,
    vel_b: Vec2,
) -> (f64, f64) {
    let r = sub(pos_b, pos_a);
    let relative_v = sub(vel_b, vel_a);
    let vv = dot(relative_v, relative_v);
    let rr = dot(r, r);
    if vv < 1e-12 {
        return (0.0, rr);
    }
    let proj = dot(r, relative_v);
    if proj >= 0.0 {
        // 不再相互接近：最近点就是当前时刻。
        return (0.0, rr);
    }
    let t_raw = -proj / vv;
    // t_raw > 0 且视野 = max(0.75, t_raw) ⇒ t_close = t_raw（绝对最近点）。
    let d_sq = (rr - proj * proj / vv).max(0.0);
    (t_raw, d_sq)
}

/// 预测视野：`max(0.75s, 到最近接近时间)`（D4.5 层 2）。
///
/// 单独成函数，供 `separation_prediction_horizon_075` 直接钉住下限/扩展规则。
fn separation_horizon(t_close_unclamped: f64) -> f64 {
    if t_close_unclamped > SEPARATION_HORIZON_S {
        t_close_unclamped
    } else {
        SEPARATION_HORIZON_S
    }
}

/// 分离选边（D4.5 层 2）：返回沿相对速度的垂线单位向量，指向「大 id 一侧」。
///
/// `(a,b)` 是按 id 升序的 pair（`a < b`）。叉积 `cross(r, vr)` 的符号决定垂线方向；
/// 叉积为零（正对穿）时用 `(a+b)%2` 确定性选边。相对速度为零时退化为沿位置连线。
fn separation_side_normal(r: Vec2, relative_v: Vec2, a: usize, b: usize) -> Vec2 {
    let vv = dot(relative_v, relative_v);
    if vv < 1e-12 {
        let rn = norm(r);
        if rn > 1e-9 {
            return (r.0 / rn, r.1 / rn);
        }
        return (1.0, 0.0);
    }
    let vlen = vv.sqrt();
    let perp = (-relative_v.1 / vlen, relative_v.0 / vlen);
    let cross = r.0 * relative_v.1 - r.1 * relative_v.0;
    if cross < 0.0 {
        perp
    } else if cross > 0.0 {
        (-perp.0, -perp.1)
    } else if (a + b) % 2 == 0 {
        perp
    } else {
        (-perp.0, -perp.1)
    }
}

/// 该位置沿 `dir` 方向是否被球场边界挡住（贴边且方向指向场外）。
/// 只用于预测层的**份额分配**：被墙挡住的球员不分配分离预算，预算全给另一人；
/// 硬门 2.2m / A_MAX·dt 预算不变。
fn direction_hits_wall(pos: Vec2, dir: Vec2) -> bool {
    const WALL_EPS: f64 = 1e-9;
    (pos.0 <= WALL_EPS && dir.0 < -WALL_EPS)
        || (pos.0 >= PITCH_LENGTH_M - WALL_EPS && dir.0 > WALL_EPS)
        || (pos.1 <= WALL_EPS && dir.1 < -WALL_EPS)
        || (pos.1 >= PITCH_WIDTH_M - WALL_EPS && dir.1 > WALL_EPS)
}

/// 位置是否贴近球场边界（预测层「贴边 pair」判据；只影响分离方向的选择）。
fn near_pitch_wall(pos: Vec2) -> bool {
    const NEAR_WALL_M: f64 = 0.25;
    pos.0 <= NEAR_WALL_M
        || pos.0 >= PITCH_LENGTH_M - NEAR_WALL_M
        || pos.1 <= NEAR_WALL_M
        || pos.1 >= PITCH_WIDTH_M - NEAR_WALL_M
}

/// C1a S3c 定向修（墙边 pair）：当贴墙 pair 的**位置连线**
/// 方向对贴墙球员指向场外（`direction_hits_wall`）时，改为沿墙切向中**远离对方**的方向。
///
/// 只改层 2 的分离方向选择；2.2m 硬门、`A_MAX·dt` 总预算、普通 pair 0.4m / 贴边 W
/// 提前量均不变。纯函数零 RNG。
fn wall_tangent_dir(pos: Vec2, other: Vec2) -> Vec2 {
    let away = sub(pos, other);
    let candidates: [Vec2; 4] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
    let mut best = (0.0, 0.0);
    let mut best_dot = f64::NEG_INFINITY;
    for c in candidates {
        if direction_hits_wall(pos, c) {
            continue;
        }
        let d = dot(c, away);
        if d > best_dot {
            best_dot = d;
            best = c;
        }
    }
    best
}

/// 投影层（D4.5 层 3，硬不变量防御网）：积分后仍 `< SEPARATION_MIN_DIST_M` 的同队 pair
/// 经 [`apply_separation_correction`] 按 `A_MAX·dt` 投影；每次 pair 内最多重试 3 次
/// （「超预算缩减 ≤3 次」），仍不可行记 `constraint_infeasible`（step/pair/量）。
fn project_same_team(
    states: &mut [MotionState; 22],
    targets: &[Option<Target>; 22],
    active: &[bool; 22],
    vel_before: &[Vec2; 22],
    wall_pinned: &[bool; 22],
    dt: f64,
    step: usize,
    min_dist_m: f64,
    report: &mut IntegrationReport,
) {
    let dt_pos = dt.max(1e-12);
    for iter in 0..SEPARATION_PROJECTION_ITERS {
        let mut changed = false;
        // 同上：直接遍历同队 pair，跳过跨队检查（pair 顺序与旧过滤逐位一致）。
        for (team_start, team_end) in [(0usize, 11usize), (11usize, 22usize)] {
            for a in team_start..team_end {
                if !active[a] {
                    continue;
                }
                for b in a + 1..team_end {
                    if !active[b] {
                        continue;
                    }
                    let pa = states[a].pos_m;
                    let pb = states[b].pos_m;
                    let d_now = dist(pa, pb);
                    if d_now >= min_dist_m - 1e-9 {
                        continue;
                    }
                    // 每次实际进入投影（任何迭代）都计数：iter>0 的修正/残留不能被漏掉。
                    report.projection_triggers += 1;
                    if iter == 0 {
                        report.projection_first += 1;
                        if report.projection_trigger_examples.len()
                            < SEPARATION_INFEASIBLE_EXAMPLES_MAX
                        {
                            report.projection_trigger_examples.push(SeparationInfeasible {
                                step,
                                pair: (a, b),
                                amount_m: min_dist_m - d_now,
                            });
                        }
                    } else {
                        report.projection_later += 1;
                    }
                    // C1a S3c 定向修（wall 防御网）：以下两类球员不能承担分离份额：
                    // ① 本子步被边界清零/重预算（`wall_pinned`），预算已交给墙脉冲；
                    // ② 贴墙且沿位置连线推开会让位置被 clamp 回墙内（份额被浪费）。
                    // 与预测层的 boundary-aware 份额同语义；2.2m/预算/提前量不变。
                    let ab = sub(pa, pb);
                    let ab_n = norm(ab);
                    let ba = scale(ab, -1.0);
                    let a_wall_blocked = near_pitch_wall(pa)
                        && direction_hits_wall(pa, if ab_n > 1e-9 { scale(ab, 1.0 / ab_n) } else { (1.0, 0.0) });
                    let b_wall_blocked = near_pitch_wall(pb)
                        && direction_hits_wall(pb, if ab_n > 1e-9 { scale(ba, 1.0 / ab_n) } else { (-1.0, 0.0) });
                    let a_movable = targets[a].is_some() && !wall_pinned[a] && !a_wall_blocked;
                    let b_movable = targets[b].is_some() && !wall_pinned[b] && !b_wall_blocked;
                    if !a_movable && !b_movable {
                        continue;
                    }
                    let (na, nb) = metric::separate_pair_m(
                        pa,
                        pb,
                        min_dist_m,
                        a_movable,
                        b_movable,
                    );
                    if a_movable {
                        let desired_v = scale(sub(na, pa), 1.0 / dt_pos);
                        let moved =
                            projection_push(states, a, desired_v, vel_before[a], dt, report);
                        if moved > 0.0 {
                            changed = true;
                            report.projection_corrections += 1;
                            report.max_projection_correction_m =
                                report.max_projection_correction_m.max(moved);
                        }
                    }
                    if b_movable {
                        let desired_v = scale(sub(nb, pb), 1.0 / dt_pos);
                        let moved =
                            projection_push(states, b, desired_v, vel_before[b], dt, report);
                        if moved > 0.0 {
                            changed = true;
                            report.projection_corrections += 1;
                            report.max_projection_correction_m =
                                report.max_projection_correction_m.max(moved);
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    // 3 次缩减后仍不可行的 pair：记录 `constraint_infeasible`（带 step/pair/量）。
    for (team_start, team_end) in [(0usize, 11usize), (11usize, 22usize)] {
        for a in team_start..team_end {
            if !active[a] {
                continue;
            }
            for b in a + 1..team_end {
                if !active[b] {
                    continue;
                }
                    let d = dist(states[a].pos_m, states[b].pos_m);
                    if d < min_dist_m - 1e-9 {
                        report.constraint_infeasible_count += 1;
                        if report.infeasible.len() < SEPARATION_INFEASIBLE_EXAMPLES_MAX {
                            report.infeasible.push(SeparationInfeasible {
                                step,
                                pair: (a, b),
                                amount_m: min_dist_m - d,
                            });
                        }
                    }
                }
            }
        }
}

/// 单名球员的投影修正：把 `desired_delta_v` 经 [`apply_separation_correction`] 叠加到
/// 运动后的速度上，返回实际应用的位置变化模（米）。`feasible=false` 时不做修正
/// （运动阶段已超预算，不允许再叠加分离修正）。
fn projection_push(
    states: &mut [MotionState; 22],
    id: usize,
    desired_delta_v: Vec2,
    vel_before: Vec2,
    dt: f64,
    report: &mut IntegrationReport,
) -> f64 {
    let out = apply_separation_correction(vel_before, states[id].vel_mps, desired_delta_v, dt);
    if !out.feasible {
        return 0.0;
    }
    if out.clipped {
        report.projection_clipped += 1;
    }
    let delta_pos = scale(out.applied_delta_v, dt);
    let len = norm(delta_pos);
    if len > 0.0 {
        states[id].pos_m = metric::clamp_to_pitch_m(add(states[id].pos_m, delta_pos));
        states[id].vel_mps = out.vel_final;
        let speed = norm(out.vel_final);
        if speed > V_EPS {
            states[id].heading = out.vel_final.1.atan2(out.vel_final.0);
        }
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    /// 数值例构造：speed=6、heading=0、目标方向 θ_err=0.2（D4.4）。
    fn numeric_example_state() -> (MotionState, Vec2) {
        let theta_err: f64 = 0.2;
        let target = (10.0 * theta_err.cos(), 10.0 * theta_err.sin());
        let state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (6.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Sprint,
        };
        (state, target)
    }

    #[test]
    fn v1_constants_are_pinned() {
        // D4.2 完整表（v1 钉死值）。
        assert_eq!(SIM_DT, 0.1);
        assert_eq!(A0, 6.4);
        assert_eq!(S0, 9.8);
        assert_eq!(A_BRAKE, 6.4);
        assert_eq!(V_EPS, 1e-3);
        assert_eq!(MAX_TURN_RATE, 4.0);
        assert_eq!(A_LAT, 6.5);
        assert_eq!(V_MAX, 9.5);
        assert_eq!(A_MAX, 8.0);
        assert_eq!(ARRIVE_RADIUS_M, 1.0);
        assert_eq!(PRECISION_ARRIVE_RADIUS_M, 0.25);
        assert_eq!(REACH_TOL_M, 0.25);
        assert_eq!(REACH_SPEED_TOL, 0.5);
        assert_eq!(RESIDUAL_SPEED_MAX, 0.2);
        assert_eq!(V_REVERSE, 0.5);

        // 关系不变量：精确到达半径不得超过可达容差。
        assert!(PRECISION_ARRIVE_RADIUS_M <= REACH_TOL_M);

        // 反例守护：数值一变即红（防「悄悄放宽常量」）。
        assert_ne!(A0, 7.8, "A0 v1 取文献区间下界 6.4，不是 7.8");
        assert_ne!(S0, 9.2, "S0 v1 钉死 9.8");
    }

    #[test]
    fn s0_ge_vmax() {
        assert!(S0 >= V_MAX, "S0={S0} 必须 ≥ V_MAX={V_MAX}");
        assert!(S0 - V_MAX > 0.0);
    }

    #[test]
    fn numeric_example_v1() {
        let (state, target) = numeric_example_state();
        let out = step_motion(&state, target, SIM_DT, false);
        let dv_len = norm(out.motion_delta_v);

        // 精确二维旋转值（design D4.4）：≈0.70790515。
        assert!(
            approx_eq(dv_len, 0.707_905_152_560_230_2, 1e-9),
            "|Δv| 应为精确二维值 ≈0.707905，实际 {dv_len}"
        );
        assert!(dv_len <= A_MAX * SIM_DT, "|Δv| 必须 ≤ A_MAX·dt");
        assert!(!out.motion_clipped, "数值例不应裁剪");
        assert_eq!(out.motion_clip_rate, 0.0);
        assert!(out.turn_allowed, "θ_err=0.2 必须允许转向");
        assert_eq!(out.v_des, BALL_LOCAL_SPRINT_MS, "Sprint 上限 6.8 应生效");

        // 反例：线性化近似 0.696 不得冒充精确验收值。
        assert!(
            (dv_len - 0.695_762_176_499_554_4).abs() > 1e-3,
            "实现疑似用了线性化 0.696"
        );

        // 纵向增量为 A0·(1−v/S0)·dt。
        let expected_dspeed = A0 * (1.0 - 6.0 / S0) * SIM_DT;
        assert!(
            approx_eq(out.state.speed() - 6.0, expected_dspeed, 1e-12),
            "纵向 Δspeed 应为 {expected_dspeed}，实际 {}",
            out.state.speed() - 6.0
        );
    }

    #[test]
    fn low_speed_large_turn_clipped_and_bounded() {
        // 先钉住角度条件，防止落到反向制动分支（θ_err>π/2 → |Δv| 只有 a_brake·dt）。
        let speed = 2.0;
        let theta_err: f64 = 1.0;
        let target = (30.0 * theta_err.cos(), 30.0 * theta_err.sin());
        let state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (speed, 0.0),
            heading: 0.0,
            mode: MotionMode::Sprint,
        };
        let dir = (target.1 - state.pos_m.1).atan2(target.0 - state.pos_m.0);
        let angle_err = wrap_angle(dir - state.heading);
        assert!(angle_err > 0.0 && angle_err < FRAC_PI_2);
        assert!(speed > V_REVERSE);

        let out = step_motion(&state, target, SIM_DT, false);
        assert!(out.turn_allowed, "θ_err∈(0,π/2) 且 turn_allowed");
        assert!(out.v_des > 0.0, "不得落到反向制动分支（v_des 被清零）");

        // v=2、θ_err=1.0 的合成指令 ≈0.886 > 0.8 ⇒ 必裁剪到预算且有限。
        let dv_len = norm(out.motion_delta_v);
        assert!(out.motion_clipped, "低速大转向必须触发预算裁剪");
        assert!(
            approx_eq(dv_len, A_MAX * SIM_DT, 1e-12),
            "裁剪后 |Δv| 应等于 A_MAX·dt=0.8，实际 {dv_len}"
        );
        // 裁剪率只报告；精确值 ≈0.09703（用于证据）。
        assert!(
            approx_eq(out.motion_clip_rate, 0.097_030_027_231_624_35, 1e-9),
            "裁剪率应为 ≈0.09703，实际 {}",
            out.motion_clip_rate
        );
        assert!(dv_len.is_finite());
        assert!(out.state.speed().is_finite() && out.state.pos_m.0.is_finite());
    }

    #[test]
    fn brake_distance_no_overshoot() {
        let target = (10.0, 0.0);
        let mut state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (6.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Sprint,
        };
        let mut max_x: f64 = 0.0;
        for _ in 0..100 {
            let out = step_motion(&state, target, SIM_DT, false);
            assert!(!out.constraint_infeasible);
            state = out.state;
            max_x = max_x.max(state.pos_m.0);
            if state.speed() <= RESIDUAL_SPEED_MAX {
                break;
            }
        }
        assert!(
            max_x <= target.0 + 1e-9,
            "制动曲线不应越过目标：max_x={max_x} target={}",
            target.0
        );
        let final_d = dist(state.pos_m, target);
        assert!(
            final_d <= ARRIVE_RADIUS_M + 1e-9,
            "应停在到达半径内，实际 d={final_d}"
        );
        assert!(state.speed() <= RESIDUAL_SPEED_MAX);
        assert!(state.pos_m.0 > 8.0, "应确实向目标移动过（防空转）");
    }

    #[test]
    fn reverse_brake_only_no_instant_turn() {
        let target = (-5.0, 0.0);
        let state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (2.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Sprint,
        };
        let dir = (target.1 - state.pos_m.1).atan2(target.0 - state.pos_m.0);
        let theta_err = wrap_angle(dir - state.heading);
        assert!(theta_err.abs() > FRAC_PI_2, "目标必须在身后");
        assert!(state.speed() > V_REVERSE);

        let out = step_motion(&state, target, SIM_DT, false);
        assert!(!out.turn_allowed, "反向制动步不得转向");
        assert_eq!(out.v_des, 0.0);
        assert_eq!(out.state.heading, 0.0, "禁止瞬时反向");
        assert!(
            approx_eq(out.state.speed(), 2.0 - A_BRAKE * SIM_DT, 1e-12),
            "只允许按 a_brake·dt 制动"
        );
        assert!(out.state.vel_mps.0 > 0.0, "不得一步翻到反向");

        // 速度降到 V_REVERSE 以下后，下一步必须重新允许转向。
        let mut st = state;
        let mut saw_turn_after_slow = false;
        for _ in 0..10 {
            let was_slow = st.speed() <= V_REVERSE;
            let out = step_motion(&st, target, SIM_DT, false);
            if was_slow {
                assert!(out.turn_allowed, "速度 ≤ V_REVERSE 后应允许转向");
                saw_turn_after_slow = true;
            } else {
                assert!(!out.turn_allowed, "速度 > V_REVERSE 时仍应只制动");
            }
            st = out.state;
        }
        assert!(saw_turn_after_slow, "减速到 V_REVERSE 以下后未观察到转向解禁");
    }

    #[test]
    fn max_turn_rate_cap_binds_at_low_speed() {
        // v=1.0 < a_lat/4 = 1.625 ⇒ a_lat/max(v,V_REVERSE)=6.5 比 MAX_TURN_RATE=4.0 更宽，
        // ω 必须由 MAX_TURN_RATE 封顶（Δθ=0.4），而不是 6.5/1·dt=0.65。
        let speed = 1.0;
        let desired_angle: f64 = 0.5;
        assert!(speed < A_LAT / MAX_TURN_RATE, "本用例要求 MAX_TURN_RATE 是更紧的界");
        assert!(A_LAT / speed > MAX_TURN_RATE);
        let target = (10.0 * desired_angle.cos(), 10.0 * desired_angle.sin());
        let state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (speed, 0.0),
            heading: 0.0,
            mode: MotionMode::Sprint,
        };
        let out = step_motion(&state, target, SIM_DT, false);
        assert!(out.turn_allowed);
        assert!(!out.motion_clipped, "本用例应只观测转向封顶，不做预算裁剪");
        assert!(
            approx_eq(out.state.heading, MAX_TURN_RATE * SIM_DT, 1e-12),
            "ω 应被 MAX_TURN_RATE 封顶到 4.0 rad/s ⇒ Δθ=0.4，实际 {}",
            out.state.heading
        );
        assert!(
            out.state.heading < desired_angle,
            "封顶后不得一步转到目标方向（反例：无封顶会得到 0.65）"
        );
    }

    #[test]
    fn heading_recovered_from_velocity_above_veps() {
        // 旧 heading=0、速度方向 0.9273 rad；本步只许转 0.13，但总预算把速度向量裁剪到
        // 原速度与指令之间 ⇒ 恢复出的 heading 必须来自裁剪后的 vel（≈0.769），
        // 而不是第 3 步的指令 heading（0.13）。
        let dir = 4.0f64.atan2(3.0);
        let target = (20.0 * dir.cos(), 20.0 * dir.sin());
        let state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (3.0, 4.0),
            heading: 0.0,
            mode: MotionMode::Sprint,
        };
        assert!(state.speed() > V_EPS);
        let out = step_motion(&state, target, SIM_DT, false);
        assert!(out.motion_clipped, "该构造必须触发裁剪，才能区分 vel 与指令 heading");
        let expected = out.state.vel_mps.1.atan2(out.state.vel_mps.0);
        assert!(
            approx_eq(out.state.heading, expected, 1e-12),
            "speed > V_EPS 时 heading 必须 = atan2(vel)，实际 {} vs {expected}",
            out.state.heading
        );
        let commanded = MAX_TURN_RATE.min(A_LAT / state.speed()) * SIM_DT;
        assert!(
            (out.state.heading - commanded).abs() > 0.1,
            "heading 不应等于第 3 步的指令朝向 {commanded}（反例：未从 vel 恢复）"
        );

        // speed ≤ V_EPS（边界值恰好等于）：保留上一 heading，不得用 atan2(0,0)=0。
        let slow_heading: f64 = 0.9;
        let slow_target = (0.5 * slow_heading.cos(), 0.5 * slow_heading.sin());
        let slow = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (V_EPS, 0.0),
            heading: slow_heading,
            mode: MotionMode::Run,
        };
        assert!(slow.speed() <= V_EPS);
        let slow_out = step_motion(&slow, slow_target, SIM_DT, false);
        assert_eq!(slow_out.state.speed(), 0.0);
        assert_eq!(
            slow_out.state.heading, slow_heading,
            "speed ≤ V_EPS 时必须保留旧 heading"
        );
    }

    #[test]
    fn heading_hold_below_veps() {
        let heading: f64 = 1.2;
        let target = (0.5 * heading.cos(), 0.5 * heading.sin());
        let state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (5e-4, 0.0),
            heading,
            mode: MotionMode::Run,
        };
        assert!(state.speed() <= V_EPS);

        let out = step_motion(&state, target, SIM_DT, false);
        assert_eq!(out.state.speed(), 0.0, "到达半径内应减速到 0");
        // 反例：若用 atan2(0,0)=0 恢复 heading，这里会变成 0。
        assert_eq!(out.state.heading, heading, "speed ≤ V_EPS 时必须保留上一 heading");
    }

    #[test]
    fn budget_includes_turn_not_just_a0() {
        // 数值例：纵向只增 0.248，但转向贡献使 |Δv|=0.7079 > A0·dt=0.64；仍 ≤ A_MAX·dt。
        let (state, target) = numeric_example_state();
        let out = step_motion(&state, target, SIM_DT, false);
        let dv_len = norm(out.motion_delta_v);
        assert!(
            dv_len > A0 * SIM_DT,
            "总向量预算必须包含转向：|Δv|={dv_len} 应 > A0·dt={}",
            A0 * SIM_DT
        );
        assert!(
            dv_len <= A_MAX * SIM_DT,
            "|Δv|={dv_len} 应 ≤ A_MAX·dt={}",
            A_MAX * SIM_DT
        );
        assert!(
            !out.motion_clipped,
            "若用 A0·dt 当预算会误裁本数值例（反例：A_MAX 才是总预算）"
        );
    }

    #[test]
    fn boundary_reset_rebudget() {
        // 位置 104.999 距边线 1mm；目标在身后 → 先制动，再触边界。
        let target = (100.0, 0.0);

        // A) 边界清零后总预算仍成立：0.7 → 0.06，清零后 |−0.7| ≤ 0.8。
        let state_a = MotionState {
            pos_m: (104.999, 0.0),
            vel_mps: (0.7, 0.0),
            heading: 0.0,
            mode: MotionMode::Sprint,
        };
        let out_a = step_motion(&state_a, target, SIM_DT, false);
        assert!(out_a.boundary_reset, "应记录 boundary_reset");
        assert!(!out_a.constraint_infeasible, "|−0.7| ≤ 0.8，重检应通过");
        assert_eq!(out_a.state.pos_m, (PITCH_LENGTH_M, 0.0));
        assert_eq!(out_a.state.vel_mps, (0.0, 0.0));

        // B) 边界清零后总预算超限：1.0 → 0.36，清零后 |−1.0| > 0.8 ⇒ 不可行。
        let state_b = MotionState {
            vel_mps: (1.0, 0.0),
            ..state_a
        };
        let out_b = step_motion(&state_b, target, SIM_DT, false);
        assert!(out_b.boundary_reset);
        assert!(
            out_b.constraint_infeasible,
            "清零后 |Δv|=1.0 > A_MAX·dt=0.8 必须置 constraint_infeasible（反例：跳过重检就漏报）"
        );

        // C) 法向速度本身 > A_MAX·dt：立即不可行，不清零。
        let state_c = MotionState {
            vel_mps: (2.0, 0.0),
            ..state_a
        };
        let out_c = step_motion(&state_c, target, SIM_DT, false);
        assert!(out_c.constraint_infeasible, "法向速度 > A_MAX·dt 应立即不可行");
        assert!(!out_c.boundary_reset);
        assert_eq!(out_c.state.pos_m, (PITCH_LENGTH_M, 0.0));
    }

    #[test]
    fn boundary_reset_rebudget_y_axis() {
        // 与 x 轴用例对照：上边线 y=68，目标在身后（−y）→ 先制动，再触边界。
        let target = (0.0, 60.0);

        // A) y 清零后总预算仍成立：0.7 → 0.06，清零后 |−0.7| ≤ 0.8。
        let state_a = MotionState {
            pos_m: (0.0, PITCH_WIDTH_M - 0.001),
            vel_mps: (0.0, 0.7),
            heading: FRAC_PI_2,
            mode: MotionMode::Sprint,
        };
        let out_a = step_motion(&state_a, target, SIM_DT, false);
        assert!(out_a.boundary_reset, "y 越界应记录 boundary_reset");
        assert!(!out_a.constraint_infeasible, "|−0.7| ≤ 0.8，重检应通过");
        assert_eq!(out_a.state.pos_m.1, PITCH_WIDTH_M);
        assert_eq!(out_a.state.vel_mps.1, 0.0);
        assert!(out_a.state.pos_m.0.abs() < 1e-12);
        assert!(out_a.state.vel_mps.0.abs() < 1e-12);

        // B) y 清零后总预算超限：1.0 → 0.36，清零后 |−1.0| > 0.8 ⇒ 不可行。
        let state_b = MotionState {
            vel_mps: (0.0, 1.0),
            ..state_a
        };
        let out_b = step_motion(&state_b, target, SIM_DT, false);
        assert!(out_b.boundary_reset);
        assert!(
            out_b.constraint_infeasible,
            "y 清零后 |Δv|=1.0 > 0.8 必须置 constraint_infeasible"
        );

        // C) y 法向速度本身 > A_MAX·dt：立即不可行，不清零。
        let state_c = MotionState {
            vel_mps: (0.0, 2.0),
            ..state_a
        };
        let out_c = step_motion(&state_c, target, SIM_DT, false);
        assert!(out_c.constraint_infeasible, "y 法向速度 > A_MAX·dt 应立即不可行");
        assert!(!out_c.boundary_reset);
        assert_eq!(out_c.state.pos_m.1, PITCH_WIDTH_M);
    }

    #[test]
    fn arrive_normal_vs_precision() {
        let target = (0.5, 0.0);
        let state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (0.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Run,
        };
        assert!(PRECISION_ARRIVE_RADIUS_M < ARRIVE_RADIUS_M);

        let normal = step_motion(&state, target, SIM_DT, false);
        assert_eq!(normal.v_des, 0.0, "0.5m 在普通到达半径 1.0m 内");
        assert_eq!(normal.state.pos_m, (0.0, 0.0));
        assert_eq!(normal.state.speed(), 0.0);

        let precision = step_motion(&state, target, SIM_DT, true);
        assert!(precision.v_des > 0.0, "0.5m 在精确到达半径 0.25m 外");
        assert!(
            precision.state.pos_m.0 > 0.0,
            "精确模式应开始向目标移动（反例：误用普通半径会原地不动）"
        );
        assert!(approx_eq(precision.state.pos_m.0, 0.064, 1e-12));
        assert!(approx_eq(precision.state.speed(), 0.64, 1e-12));
    }

    #[test]
    #[allow(non_snake_case)] // 计划钉死的测试名含 `T`。
    fn reachable_real_T_0475_not_ceil() {
        let out = reachable(
            (0.0, 0.0),
            (0.0, 0.0),
            (0.5, 0.0),
            0.475,
            MotionMode::Run,
            ArriveMode::Settle,
        );
        assert_eq!(out.full_steps, 4, "floor(0.475/0.1)=4，不得用 ceil");
        assert!(
            approx_eq(out.remainder_dt, 0.075, 1e-12),
            "余数步应为 0.075，实际 {}",
            out.remainder_dt
        );
        assert!(
            approx_eq(out.integrated_s, 0.475, 1e-12),
            "真实 T=0.475 应被完整积分，实际 {}",
            out.integrated_s
        );
        assert!(
            out.integrated_s < 0.5,
            "反例：ceil 实现会积到 0.5（full_steps=5）"
        );
        assert!(out.reachable, "0.475s 内应可 settle 到 0.5m 处");
        assert!(out.pos_err_m <= REACH_TOL_M);
        assert!(out.end_speed <= REACH_SPEED_TOL);
    }

    #[test]
    fn reachable_remainder_step_changes_result() {
        // 构造余数步决定成败的用例：T=0.55 ⇒ 5×0.1 + 0.05。
        // 只积 5 个整步时 pos_err≈0.3214 > 0.25（不可达）；补上 0.05 余数步后
        // pos_err≈0.2479 ≤ 0.25（可达）。⇒ dt_rem 真被积分，不只是报告字段。
        let start = (0.0, 0.0);
        let target = (1.10, 0.0);
        let full_only = reachable(start, (0.0, 0.0), target, 0.5, MotionMode::Run, ArriveMode::Impact);
        let with_rem = reachable(start, (0.0, 0.0), target, 0.55, MotionMode::Run, ArriveMode::Impact);

        assert_eq!(full_only.full_steps, 5);
        assert_eq!(full_only.remainder_dt, 0.0);
        assert_eq!(with_rem.full_steps, 5);
        assert!(approx_eq(with_rem.remainder_dt, 0.05, 1e-12));
        assert!(
            full_only.pos_err_m > REACH_TOL_M,
            "5 整步后应超出容差，实际 {}",
            full_only.pos_err_m
        );
        assert!(
            with_rem.pos_err_m <= REACH_TOL_M,
            "补余数步后应进入容差，实际 {}",
            with_rem.pos_err_m
        );
        assert!(!full_only.reachable);
        assert!(with_rem.reachable, "余数步把不可达翻成可达");

        // 参考积分器：显式 5×0.1 + 1×0.05，终点必须与 reachable 逐位一致。
        let mut st = MotionState {
            pos_m: start,
            vel_mps: (0.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Run,
        };
        for _ in 0..5 {
            st = step_motion(&st, target, SIM_DT, true).state;
        }
        let after_full = st;
        assert_eq!(full_only.end_state, after_full, "5 整步端点必须逐位一致");
        st = step_motion(&st, target, with_rem.remainder_dt, true).state;
        assert_eq!(with_rem.end_state, st, "含余数步的端点必须与参考积分器逐位一致");
        assert_ne!(with_rem.end_state, after_full, "余数步必须改变状态");
        assert!(
            approx_eq(with_rem.end_state.pos_m.0, 0.852_120_017_546_879_3, 1e-9),
            "手算参考 x≈0.852120，实际 {}",
            with_rem.end_state.pos_m.0
        );
        assert!(
            approx_eq(with_rem.end_speed, 1.470_459_978_204_817_8, 1e-9),
            "手算参考末速≈1.470460，实际 {}",
            with_rem.end_speed
        );
    }

    #[test]
    fn reachable_settle_vs_impact() {
        // 6 m/s 冲过 0.3m 处的点：末速 5.68 > 0.5 ⇒ Settle 不可达；
        // 但位置差 0.016 ≤ 0.25 且 ≤ Sprint 上限 6.8 ⇒ Impact 可达。
        let args = (
            (0.0, 0.0),
            (6.0, 0.0),
            (0.3, 0.0),
            0.05,
            MotionMode::Sprint,
        );
        let settle = reachable(args.0, args.1, args.2, args.3, args.4, ArriveMode::Settle);
        let impact = reachable(args.0, args.1, args.2, args.3, args.4, ArriveMode::Impact);
        assert!(!settle.reachable, "末速过高，Settle 必须失败");
        assert!(impact.reachable, "位置可达且末速 ≤ 模式上限，Impact 应通过");
        assert!(impact.pos_err_m <= REACH_TOL_M);
        assert!(settle.end_speed > REACH_SPEED_TOL);
        assert!(impact.end_speed <= MotionMode::Sprint.speed_cap());

        // 同一场景换成 Run（cap=4.0）：末速 5.68 超 cap ⇒ Impact 也不可达。
        let impact_run = reachable(
            args.0,
            args.1,
            args.2,
            args.3,
            MotionMode::Run,
            ArriveMode::Impact,
        );
        assert!(
            !impact_run.reachable,
            "Impact 的 v_end 还须 ≤ 模式上限（Run=4.0）"
        );
    }

    #[test]
    fn reachable_zero_rng() {
        // ⚠️ 同输入两次相等只证明**确定性**，不是「零 RNG」的证明；
        // 零 RNG 是结构性的：本模块生产段没有 RNG 参数、没有 `use crate::rng`。
        let a = reachable(
            (0.0, 0.0),
            (3.0, 0.5),
            (5.0, 1.0),
            0.475,
            MotionMode::Sprint,
            ArriveMode::Impact,
        );
        let b = reachable(
            (0.0, 0.0),
            (3.0, 0.5),
            (5.0, 1.0),
            0.475,
            MotionMode::Sprint,
            ArriveMode::Impact,
        );
        assert_eq!(a, b, "同一输入必须逐位同输出（确定性）");
        assert_eq!(a.full_steps, 4);
        assert!(a.end_state.pos_m.0.is_finite());

        // 独立手算轨迹（静止直行 3 步，θ_err=0，Run cap 不先于 A0 曲线生效）：
        //   v1 = A0·dt = 0.64
        //   v2 = v1 + A0·(1−v1/S0)·dt
        //   v3 = v2 + A0·(1−v2/S0)·dt
        // 期望 p3 = 0.36755458558933785、v3 = 1.7973417742607247。
        let out = reachable(
            (0.0, 0.0),
            (0.0, 0.0),
            (10.0, 0.0),
            0.3,
            MotionMode::Run,
            ArriveMode::Impact,
        );
        assert_eq!(out.full_steps, 3);
        assert_eq!(out.remainder_dt, 0.0);
        assert!(
            approx_eq(out.end_state.pos_m.0, 0.367_554_585_589_337_85, 1e-12),
            "手算 p3 不符，实际 {}",
            out.end_state.pos_m.0
        );
        assert!(
            approx_eq(out.end_speed, 1.797_341_774_260_724_7, 1e-12),
            "手算 v3 不符，实际 {}",
            out.end_speed
        );
        // 目标 10m 远，3 步不可能到 ⇒ 可达性为 false（防「恒真通过」）。
        assert!(!out.reachable);
    }

    #[test]
    fn grid_ceil_exact_and_non_grid() {
        // 网格值：整数 decisecond 精确，且秒值精确（不出现 0.30000000000000004）。
        assert_eq!(grid_ceil_i(0.0), 0);
        assert_eq!(grid_ceil_i(0.1), 1);
        assert_eq!(grid_ceil_i(0.3), 3);
        assert_eq!(grid_ceil_i(0.4), 4);
        assert_eq!(grid_ceil_i(0.5), 5);
        assert_eq!(grid_ceil_i(1.0), 10);
        assert_eq!(grid_ceil(0.3), 0.3);
        assert_eq!(grid_ceil(1.0), 1.0);
        assert_eq!(grid_ceil(0.0), 0.0);

        // 非网格值：一律向上，不得 floor。
        assert_eq!(grid_ceil_i(0.41), 5);
        assert_eq!(grid_ceil_i(0.475), 5);
        assert_eq!(grid_ceil_i(0.01), 1);
        assert_eq!(grid_ceil(0.41), 0.5);
        assert_eq!(grid_ceil(0.475), 0.5);

        // 反例：非网格值若被误算成 floor/round 会得到 4。
        assert_ne!(grid_ceil_i(0.41), 4);
        assert_ne!(grid_ceil_i(0.475), 4);
    }

    #[test]
    fn clamp_lo_wins_when_interval_empty() {
        // 空区间（lo > hi）必须返回 lo；旧实现 min(hi) 会返回 hi。
        assert_eq!(clamp(5.0, 10.0, 0.0), 10.0);
        assert_eq!(clamp(-5.0, -0.64, -0.99265), -0.64);

        // speed > 2·S0 = 19.6 时 A0 曲线上限越过 a_brake 下限；制动仍以 a_brake·dt 为界。
        let state = MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (25.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Sprint,
        };
        assert!(state.speed() > 2.0 * S0);
        let out = step_motion(&state, (10.0, 0.0), SIM_DT, false);
        assert!(
            approx_eq(out.accel_cmd, -A_BRAKE * SIM_DT, 1e-12),
            "空区间应返回 a_brake 下限，实际 accel_cmd={}",
            out.accel_cmd
        );
        assert!(out.state.speed() < state.speed());
    }

    #[test]
    fn budget_clip_proportional_and_bounded() {
        // 不裁剪：|dv|=0.5 ≤ 0.8。
        let no_clip = budget_clip((0.3, 0.4), SIM_DT);
        assert!(!no_clip.clipped);
        assert_eq!(no_clip.dv, (0.3, 0.4));
        assert_eq!(no_clip.clip_rate, 0.0);

        // 裁剪：|dv|=1.0 → 0.8，方向不变，比例 0.8。
        let clip = budget_clip((0.6, 0.8), SIM_DT);
        assert!(clip.clipped);
        assert!(approx_eq(norm(clip.dv), A_MAX * SIM_DT, 1e-12));
        assert!(approx_eq(clip.dv.0, 0.48, 1e-12));
        assert!(approx_eq(clip.dv.1, 0.64, 1e-12));
        assert!(approx_eq(clip.clip_rate, 0.2, 1e-12));

        // 零向量不得产生 NaN/裁剪。
        let zero = budget_clip((0.0, 0.0), SIM_DT);
        assert!(!zero.clipped);
        assert_eq!(zero.dv, (0.0, 0.0));
        assert_eq!(zero.clip_rate, 0.0);
    }

    #[test]
    fn separation_correction_respects_total_budget() {
        // 不裁剪：|0.7+0.05| = 0.75 ≤ 0.8。
        let full = apply_separation_correction((0.0, 0.0), (0.7, 0.0), (0.05, 0.0), SIM_DT);
        assert!(full.feasible);
        assert!(!full.clipped);
        assert_eq!(full.applied_delta_v, (0.05, 0.0));
        assert_eq!(full.vel_final, (0.75, 0.0));

        // 裁剪：|0.7+0.2| = 0.9 > 0.8 ⇒ 分离修正缩到一半，总向量恰好 0.8。
        let clipped = apply_separation_correction((0.0, 0.0), (0.7, 0.0), (0.2, 0.0), SIM_DT);
        assert!(clipped.feasible);
        assert!(clipped.clipped);
        assert!(
            approx_eq(norm(sub(clipped.vel_final, (0.0, 0.0))), A_MAX * SIM_DT, 1e-12),
            "总向量应被压到 A_MAX·dt"
        );
        assert!(approx_eq(clipped.applied_delta_v.0, 0.1, 1e-12));
        assert!(approx_eq(clipped.clip_rate, 0.5, 1e-9));

        // 运动本身超预算 ⇒ feasible=false（不得静默叠加分离）。
        let bad = apply_separation_correction((0.0, 0.0), (1.0, 0.0), (0.0, 0.0), SIM_DT);
        assert!(!bad.feasible);
        assert_eq!(bad.applied_delta_v, (0.0, 0.0));
    }

    #[test]
    fn separation_side_choice_deterministic() {
        // 选边规则（D4.5 层 2）：(小 id, 大 id) 的 r×vr 符号决定垂线方向。
        let vr = (-1.0, 0.0);
        // cross = 2·0 − 1·(−1) = +1 > 0 ⇒ n = −perp = (0, +1)。
        let up = separation_side_normal((2.0, 1.0), vr, 1, 2);
        assert!(approx_eq(up.0, 0.0, 1e-12) && approx_eq(up.1, 1.0, 1e-12));
        // 镜像 r ⇒ cross < 0 ⇒ n = perp = (0, −1)。
        let down = separation_side_normal((2.0, -1.0), vr, 1, 2);
        assert!(approx_eq(down.0, 0.0, 1e-12) && approx_eq(down.1, -1.0, 1e-12));
        // 逐位可复现。
        let again = separation_side_normal((2.0, 1.0), vr, 1, 2);
        assert_eq!(again.0.to_bits(), up.0.to_bits());
        assert_eq!(again.1.to_bits(), up.1.to_bits());

        // 叉积为零（正对穿）⇒ 用 (a+b)%2 选边；同一几何不同 id 应取相反侧。
        let odd = separation_side_normal((2.0, 0.0), vr, 1, 2); // 3 odd
        let even = separation_side_normal((2.0, 0.0), vr, 2, 4); // 6 even
        assert_eq!(odd, (0.0, 1.0));
        assert_eq!(even, (0.0, -1.0));

        // 相对速度为零 ⇒ 退化为沿位置连线（from 小 id 指向大 id）。
        assert_eq!(
            separation_side_normal((2.0, 0.0), (0.0, 0.0), 1, 2),
            (1.0, 0.0)
        );
    }

    #[test]
    fn separation_prediction_horizon_075() {
        // D4.5 层 2：horizon = max(0.75s, 到最近接近时间)。
        assert_eq!(SEPARATION_HORIZON_S, 0.75);
        assert_eq!(separation_horizon(0.2), 0.75, "短于 0.75s 用下限");
        assert_eq!(separation_horizon(0.75), 0.75, "恰等于下限不缩短");
        assert_eq!(separation_horizon(-3.0), 0.75, "已在远离用下限");
        assert_eq!(separation_horizon(1.25), 1.25, "晚于下限则扩展到最近接近时间");

        // 0.5s 后最近（d_min=0）：视野 0.75s 覆盖它。
        let (t, d) = closest_approach((0.0, 0.0), (3.0, 0.0), (0.0, 0.0), (-6.0, 0.0));
        assert!(approx_eq(t, 0.5, 1e-12));
        assert!(approx_eq(d, 0.0, 1e-12));

        // 1.25s 后最近（>0.75s）：视野扩展到 1.25s，仍须报告 d_min=0。
        let (t, d) = closest_approach((0.0, 0.0), (10.0, 0.0), (0.0, 0.0), (-8.0, 0.0));
        assert!(approx_eq(t, 1.25, 1e-12), "视野未扩展到最近接近时间（t={t}）");
        assert!(approx_eq(d, 0.0, 1e-12));

        // 已在远离（最近时刻为负）⇒ 取当前距离，不虚构未来接近。
        let (t, d) = closest_approach((0.0, 0.0), (3.0, 0.0), (-1.0, 0.0), (0.0, 0.0));
        assert!(approx_eq(t, 0.0, 1e-12));
        assert!(approx_eq(d, 3.0, 1e-12));
    }

    #[test]
    fn separation_projection_counts_later_iterations() {
        // S5a 审阅修复：iter>0 的投影修正不得漏计。构造 2.0m pair（0.1s 预算 0.08m），
        // 第一次投影后仍 <2.2m，第二轮/第三轮必须记入 projection_later。
        let mut states = [MotionState {
            pos_m: (0.0, 0.0),
            vel_mps: (0.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Run,
        }; 22];
        for i in 0..22usize {
            states[i].pos_m = (100.0 + i as f64, 100.0); // 其他人远离
        }
        states[1].pos_m = (10.0, 10.0);
        states[2].pos_m = (12.0, 10.0); // 相距 2.0m
        let mut targets = [None; 22];
        targets[1] = Some(Target { pos_m: (10.0, 10.0) });
        targets[2] = Some(Target { pos_m: (12.0, 10.0) });
        let active = [true; 22];
        let vel_before = [(0.0, 0.0); 22];
        let no_wall = [false; 22];
        let mut report = IntegrationReport::default();
        project_same_team(
            &mut states,
            &targets,
            &active,
            &vel_before,
            &no_wall,
            SIM_DT,
            0,
            SEPARATION_MIN_DIST_M,
            &mut report,
        );
        assert!(
            report.projection_triggers >= 2,
            "2.0m pair 在 0.08m/步预算下应至少触发两次投影（{report:?}）"
        );
        assert!(report.projection_first >= 1, "首次投影应记 first（{report:?}）");
        assert!(
            report.projection_later >= 1,
            "iter>0 的投影必须记入 projection_later（{report:?}）"
        );
        assert!(
            report.projection_corrections > 0,
            "投影修正应计数（{report:?}）"
        );
    }

    // ==== C1a S1：时间常量与纯段调度边界 ====

    #[test]
    fn s1_time_constants_pinned() {
        assert_eq!(SIM_DT, 0.1, "SIM_DT 是 10Hz 整数子步");
        assert_eq!(DECISION_DT, 0.5, "DECISION_DT 是 2Hz 决策拍");
        assert_eq!(BEAT_DT, 0.2, "BEAT_DT 是 5Hz 名义 beat 网格");
        assert_eq!(MAX_BEAT_GAP_S, 2.0, "死球窗口相邻已发 beat gap 上界");
    }

    /// design D2.3 的 0–1s 表：段终点 = min(beat, decision, event, dur)。
    /// 变异「把 min 改成 max」会返回下一条 decision（1.0/1.5），本表立刻红。
    #[test]
    fn scheduler_boundary_table_0_1s() {
        let inf = f64::INFINITY;
        let dur = 90.0;
        // (s, next_beat, next_decision, next_event, want_t, want_dt)
        let table = [
            (0.5, 0.7, 1.0, inf, 0.7, 0.2),
            (0.7, 0.9, 1.0, inf, 0.9, 0.2),
            (0.9, 1.1, 1.0, inf, 1.0, 0.1),
            (1.0, 1.1, 1.5, inf, 1.1, 0.1),
            (1.1, 1.3, 1.5, inf, 1.3, 0.2),
            (1.3, 1.5, 1.5, inf, 1.5, 0.2),
            (1.5, 1.7, 2.0, inf, 1.7, 0.2),
            // 非 beat/decision 网格的事件也切段（D2.3 的 E 集合）。
            (1.0, 1.5, 2.0, 1.1, 1.1, 0.1),
        ];
        for (s, nb, nd, ne, want_t, want_dt) in table {
            let got = next_boundary(s, dur, nb, nd, ne);
            assert!(
                approx_eq(got, want_t, 1e-12),
                "s={s}: next_boundary={got}，期望 {want_t}"
            );
            assert!(
                approx_eq(got - s, want_dt, 1e-12),
                "s={s}: dt={}，期望 {want_dt}",
                got - s
            );
            assert!(got > s, "s={s}: dt 必须 > 0");
        }
    }

    /// 终场 `dur=1.55`：末段允许非 0.1/0.2 网格的短 dt（D2.3）。
    #[test]
    fn scheduler_terminal_short_dt() {
        let inf = f64::INFINITY;
        let dur = 1.55;
        // 1.3 → 1.5 仍是整段（decision 与 beat 网格重合），最后只剩 0.05s。
        let t = next_boundary(1.3, dur, 1.5, 1.5, inf);
        assert!(approx_eq(t, 1.5, 1e-12));
        assert!(approx_eq(t - 1.3, 0.2, 1e-12));

        let t = next_boundary(1.5, dur, 1.7, 2.0, inf);
        assert!(approx_eq(t, 1.55, 1e-12), "终场边界必须精确等于 dur");
        assert!(approx_eq(t - 1.5, 0.05, 1e-12), "末段 dt=0.05");

        // dur 比所有候选都早 ⇒ dur 胜出（不得越过终场）。
        let t = next_boundary(2.0, 2.05, 2.2, 2.5, inf);
        assert!(approx_eq(t, 2.05, 1e-12));
    }

    /// 死球窗口：名义 beat 跳过，但相邻**已发** beat gap ≤ 2.0s（D2.3 例）。
    ///
    /// 3s 死球（10.0 开始、13.0 重开）⇒ 已发 beat 必须是 10.0 / 12.0 / 13.0。
    /// 变异：`MAX_BEAT_GAP_S` 改成 3.0 ⇒ beats=[10,13] gap=3 ⇒ 红；
    /// 死球抑制失效 ⇒ beats 多出 0.5s 名义拍 ⇒ 精确序列断言红。
    #[test]
    fn scheduler_dead_ball_gap_bound() {
        let inf = f64::INFINITY;
        let dur = 100.0;
        let dead_ball_start = 10.0;
        let restart_t = 13.0;

        let mut s = dead_ball_start;
        let mut last_emitted = dead_ball_start;
        let mut beats = vec![dead_ball_start];
        let mut static_anchors = 0usize;
        let mut next_decision = 10.5;

        while s < restart_t - 1e-12 {
            let dead_ball = s < restart_t - 1e-12;
            let anchor = dead_ball_beat_anchor(last_emitted);
            let next_beat = if dead_ball { anchor } else { inf };
            let next = next_boundary(s, dur, next_beat, next_decision, restart_t);
            assert!(next > s, "dt 必须 > 0（s={s}）");

            let static_anchor = dead_ball && approx_eq(s, anchor, 1e-9);
            if s > dead_ball_start + 1e-9
                && segment_emits_beat(false, dead_ball, static_anchor)
            {
                beats.push(s);
                last_emitted = s;
                if static_anchor {
                    static_anchors += 1;
                }
            }
            s = next;
            if next_decision <= s + 1e-9 {
                next_decision += DECISION_DT;
            }
        }
        // 重开事件是段边界，新段起点发 beat。
        beats.push(restart_t);

        assert_eq!(static_anchors, 1, "3s 死球窗口恰需一条 2s 静态锚点");
        assert_eq!(beats.len(), 3, "死球窗口只发 开始/静态锚点/重开 三条 beat: {beats:?}");
        for (got, want) in beats.iter().zip([10.0, 12.0, 13.0]) {
            assert!(approx_eq(*got, want, 1e-9), "beats={beats:?}");
        }
        for w in beats.windows(2) {
            let gap = w[1] - w[0];
            assert!(
                gap > 0.0 && gap <= MAX_BEAT_GAP_S + 1e-9,
                "相邻已发 beat gap {gap} 必须 ∈ (0, 2.0]（{} → {}）",
                w[0],
                w[1]
            );
        }
    }

    /// 重开准备判定段是显式例外：它不产 beat，但其后准备段恢复；死球同理。
    #[test]
    fn scheduler_restart_decision_no_beat() {
        let inf = f64::INFINITY;
        // 判定边界 20.0 起的一次性「判定 → 准备」段：不发 beat。
        assert!(
            !segment_emits_beat(true, false, false),
            "重开准备判定段 SHALL NOT 产 beat"
        );
        // 后续准备段/开放段恢复。
        assert!(segment_emits_beat(false, false, false));
        // 死球窗口：名义段抑制，2s 静态锚点段仍发。
        assert!(!segment_emits_beat(false, true, false));
        assert!(segment_emits_beat(false, true, true));

        // 例外只影响发射，不影响排程：判定段仍由 next_boundary 推进。
        let next = next_boundary(20.0, 5400.0, 20.5, 20.5, inf);
        assert!(approx_eq(next, 20.5, 1e-12));
    }

    /// 防 `dt == 0`：陈旧候选（≤ s）必须跳过；全陈旧时退回 `dur`，调用约定保证 `s < dur`。
    #[test]
    fn scheduler_no_zero_or_negative_dt() {
        let inf = f64::INFINITY;
        // 三个候选都等于 s：不得返回 s（否则调度死循环）。
        let got = next_boundary(0.5, 1.55, 0.5, 0.5, 0.5);
        assert!(approx_eq(got, 1.55, 1e-12), "全陈旧候选应退回 dur，实得 {got}");
        assert!(got > 0.5, "dt 必须 > 0");

        // 相等/倒退混合：跳过 ≤ s，取 1.1。
        let got = next_boundary(1.0, 90.0, 0.9, 1.0, 1.1);
        assert!(approx_eq(got, 1.1, 1e-12));

        // NaN / ∞ 不是边界候选。
        let got = next_boundary(2.0, 90.0, f64::NAN, inf, 2.5);
        assert!(approx_eq(got, 2.5, 1e-12));

        // 浮点累加的 beat 网格（0.5+0.2k）必须还原成整数 decisecond。
        // 断言用**位相等**：若 next_boundary 直接返回原始候选（0.8999999999999999），
        // 1e-12 容差会假绿；只有精确归一化到 9/10 才通过。
        let nb = 0.5 + BEAT_DT + BEAT_DT; // 0.8999999999999999（≠ 0.9 的位模式）
        assert_ne!(nb.to_bits(), 0.9f64.to_bits(), "用例必须真正含浮点噪声");
        let got = next_boundary(0.7, 90.0, nb, 1.0, inf);
        assert_eq!(
            got.to_bits(),
            0.9f64.to_bits(),
            "整数 decisecond 应把 {nb:?} 还原为精确 0.9，实得 {got:?}"
        );
    }

    /// 调用约定是 `s < dur`；终场后继续排程是调度器 bug，必须响亮失败。
    #[test]
    #[should_panic(expected = "terminal")]
    fn scheduler_rejects_call_at_terminal() {
        let _ = next_boundary(1.55, 1.55, 1.7, 2.0, f64::INFINITY);
    }
}

/// C1a S2a：target planner 抽取的等价性测试。
///
/// 测试名以 `motion::target` 为前缀（本模块路径），验收命令
/// `cargo test --lib motion::target` 只跑本组。
#[cfg(test)]
mod target {
    use super::metric::norm_to_m;
    use super::*;

    // ---- 切片流指纹 ----
    //
    // S2a 的「与 S1 逐字节相同」、S3a 的「与 S2a 多重集相同」都在 **S2c 行为窗口**
    // 有意失效（决策几何迁米制）。S2c 不再 assert 旧切片相等；逐 seed 的流哈希/计数
    // 变化清单由 `motion::metric::tests::s2c_stream_fingerprint_recorded` 记录（不 accept
    // golden）。本模块只保留**与距离口径无关**的 RNG 消费顺序合同。

    // ---- S2a 抽取的 RNG 消费顺序（S2c 仍必须保持）----

    use crate::*;

    fn disabled_obs() -> observation::BehaviorObservationRecorder {
        observation::BehaviorObservationRecorder::disabled()
    }

    fn base_state() -> MatchState {
        MatchState::new(&default_lineup())
    }

    /// carrier 分支夹具：`ticks` 控制 liveness 档位，`transition_attacking` 控制 transition 分支。
    fn carrier_fixture(carrier: i32, ticks: u32, transition_attacking: Option<u32>) -> MatchState {
        let mut st = base_state();
        st.carrier = carrier;
        st.possession = if carrier >= 11 { 1 } else { 0 };
        st.pos[carrier as usize] = (0.4, 0.5);
        st.ball_pos = (0.42, 0.52);
        // 测试直接写归一化位置 → 同步 motion 权威（生产路径由 set_*_pos_norm 完成）。
        crate::sync_pos_m_from_pos(&mut st);
        st.ticks_since_meaningful_action = ticks;
        if let Some(att) = transition_attacking {
            st.transition = Some(Transition {
                ticks_left: 10,
                attacking: att,
                source: TransitionSource::Tackle,
            });
        }
        st
    }

    fn first_roll(seed: u64) -> u64 {
        let mut r = SeededRng::new(seed);
        r.next_u64() % 100
    }

    /// 旧 `carrier_move` 的**逐字参照**（S1 代码原文；只存在于 cfg(test)）。
    /// 用于证明新 planner + 适配器与其逐位等价（含 RNG 消费次数/顺序）。
    fn legacy_carrier_move(st: &mut MatchState, rng: &mut SeededRng) -> MainAction {
        let p = st.pos[st.carrier as usize];
        let home = st.possession == 0;
        let is_gk = st.carrier == 0 || st.carrier == 21;
        let in_transition = st.transition.as_ref().map_or(false, |tr| tr.attacking == st.possession);
        let forward_pp = forward_intent_pp(&liveness_profile(st.ticks_since_meaningful_action));
        st.opportunity_tally.liveness_forward_intent_pp_max =
            st.opportunity_tally.liveness_forward_intent_pp_max.max(forward_pp);
        let hold_pp = CARRIER_HOLD_PP.saturating_sub(forward_pp);
        let roll = rng.next_u64() % 100;
        let wob = DECISION_DT;
        let (x2, y2) = if is_gk || (!in_transition && roll < hold_pp) {
            let ox = ((rng.next_u64() % 21) as f64 / 1000.0 - 0.01) * wob;
            let oy = ((rng.next_u64() % 21) as f64 / 1000.0 - 0.01) * wob;
            (clamp01(p.0 + ox), clamp01(p.1 + oy))
        } else if in_transition {
            let dir = if home { 1.0 } else { -1.0 };
            let x = p.0 + dir * 0.05;
            let y = clamp01(p.1 + ((rng.next_u64() % 21) as f64 / 1000.0 - 0.01) * wob);
            (clamp01(x), y)
        } else {
            let dir = if home { 1.0 } else { -1.0 };
            let x = p.0 + dir * 0.03;
            let y = clamp01(p.1 + ((rng.next_u64() % 21) as f64 / 1000.0 - 0.01) * wob);
            (clamp01(x), y)
        };
        let max_step = norm_step(CARRIER_SPEED_MS * DECISION_DT);
        let d = dist_norm(p, (x2, y2));
        let (x2f, y2f) = if d > max_step { move_toward(p, (x2, y2), max_step) } else { (x2, y2) };
        MainAction { subject: st.carrier, x: p.0, y: p.1, x2: x2f, y2: y2f, speed: CARRIER_SPEED_MS, touch_freq: 1.5 }
    }

    /// S2c 仍必须保持的合同：planner 抽取不得改变 RNG 消费顺序/次数。
    ///
    /// 行为/端点等价已由 S2c 行为窗口取代（决策几何迁米制），不再 assert 与 S1 逐位相同；
    /// 这里只对 hold / transition / 普通 / 门将四类分支比较 RNG 末态（抽取次数与顺序的
    /// 直接证据），并确认 planner 目标是合法米制点。
    #[test]
    fn target_planner_rng_order_unchanged() {
        let hold_seed = (1u64..)
            .find(|s| first_roll(*s) < CARRIER_HOLD_PP)
            .expect("找不到 roll<hold_pp 的种子（hold 分支无法构造）");
        let cases: [(&str, i32, u32, Option<u32>, u64); 4] = [
            ("hold", 10, 0, None, hold_seed),
            ("normal", 10, 500, None, 7),
            ("transition", 10, 0, Some(0), 9),
            ("gk", 0, 0, None, 11),
        ];
        for (name, carrier, ticks, transition, seed) in cases {
            let mut a = carrier_fixture(carrier, ticks, transition);
            let mut b = carrier_fixture(carrier, ticks, transition);
            let mut ra = SeededRng::new(seed);
            let mut rb = SeededRng::new(seed);
            let ct = plan_carrier_target(&mut a, &mut ra);
            // 旧参照只为 RNG 消费顺序存在（S2c 后端点不再要求逐位相等）。
            let _legacy = legacy_carrier_move(&mut b, &mut rb);
            assert_eq!(ra.state(), rb.state(), "{name}: RNG 末态不同（抽取顺序/次数变了）");
            assert!(
                (0.0..=PITCH_LENGTH_M).contains(&ct.target.0)
                    && (0.0..=PITCH_WIDTH_M).contains(&ct.target.1)
                    && ct.from.0 > 1.0,
                "{name}: planner 目标不是合法米制点：from={:?} target={:?}",
                ct.from,
                ct.target
            );
        }
    }

    /// 10 个子步内目标保持、RNG 不前进；且积分确实推动了位置（非空转）。
    #[test]
    fn targets_hold_across_substeps() {
        let mut st = base_state();
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        let mut obs = disabled_obs();
        let mut t = DECISION_DT;
        while t < 300.0 && !st.targets.iter().any(|x| x.is_some()) {
            crate::tick(&mut st, &mut rng, &mut events, t, &mut obs);
            t += DECISION_DT;
        }
        assert!(
            st.targets.iter().any(|x| x.is_some()),
            "300s 内 planner 没有产出任何目标——无法验证目标保持"
        );
        let targets_before_all: [Option<Target>; 22] = st.targets;
        let mut states: [MotionState; 22] = std::array::from_fn(|i| MotionState {
            pos_m: st.pos_m[i],
            vel_mps: (0.0, 0.0),
            heading: 0.0,
            mode: st.target_mode[i],
        });
        let pos_before = states.map(|s| s.pos_m);
        let rng_before = rng.state();
        for step in 0..10 {
            // 调用前后都从**状态本身**取快照（不是把同一个局部数组传进去再和自己比）。
            let snapshot_before = st.targets;
            integrate_substeps(&mut states, SIM_DT, &st.targets);
            assert_eq!(st.targets, snapshot_before, "第 {step} 子步改写了 st.targets");
            assert_eq!(
                st.targets, targets_before_all,
                "第 {step} 子步后目标偏离 10 子步起点（子步必须目标保持）"
            );
            assert_eq!(rng.state(), rng_before, "第 {step} 子步后 RNG 前进（子步不得掷骰）");
        }
        assert!(
            (0..22).any(|i| states[i].pos_m != pos_before[i]),
            "10 子步内没有任何球员移动——积分测试空转"
        );
    }

    /// `integrate_substeps` 零 RNG 的**有限范围**证据：
    /// (a) 函数体源码没有 RNG 符号（本文件文本扫描）；(b) 调用前后外部 RNG 状态不变。
    ///
    /// 本测试**不**证明函数内部没有 RNG（除非在函数内放测试钩子）——那需要运行时观测。
    /// 内部零 RNG 的最终证据留给 S3 scheduler 的逐 decision RNG 状态对照。
    #[test]
    fn zero_rng_integration() {
        let src = include_str!("motion.rs");
        let start = src
            .find("\npub fn integrate_substeps(")
            .expect("找不到 integrate_substeps");
        let rest = &src[start..];
        let end = rest.find("\n#[cfg(test)]").unwrap_or(rest.len());
        let body = &rest[..end];
        for forbidden in ["rng", "next_u64", "next_u32", "next_f64"] {
            assert!(
                !body.contains(forbidden),
                "integrate_substeps 体内出现 `{forbidden}`——子步必须零 RNG"
            );
        }

        let targets: [Option<Target>; 22] = std::array::from_fn(|i| {
            if i == 0 {
                Some(Target { pos_m: norm_to_m(0.8, 0.5) })
            } else {
                None
            }
        });
        let mut states: [MotionState; 22] = std::array::from_fn(|_| MotionState {
            pos_m: (10.5, 34.0),
            vel_mps: (0.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Run,
        });
        let mut rng = SeededRng::new(5);
        let before = rng.state();
        let x_before = states[0].pos_m.0;
        for _ in 0..10 {
            integrate_substeps(&mut states, SIM_DT, &targets);
            assert_eq!(rng.state(), before, "integrate_substeps 改变了外部 RNG 状态");
        }
        assert!(
            states[0].pos_m.0 > x_before,
            "积分没有向目标推进（空转）：{} -> {}",
            x_before,
            states[0].pos_m.0
        );
    }

    // ---- A1 单向桥 ----

    fn assert_bridge_eq(st: &MatchState, ctx: &str) {
        for id in 0..22usize {
            let want = (st.pos[id].0 * PITCH_LENGTH_M, st.pos[id].1 * PITCH_WIDTH_M);
            assert!(
                (st.pos_m[id].0 - want.0).abs() <= 1e-12
                    && (st.pos_m[id].1 - want.1).abs() <= 1e-12,
                "{ctx}: pos_m[{id}]={:?} != pos*scale={want:?}",
                st.pos_m[id]
            );
        }
        let want_ball = (st.ball_pos.0 * PITCH_LENGTH_M, st.ball_pos.1 * PITCH_WIDTH_M);
        assert!(
            (st.ball_m.0 - want_ball.0).abs() <= 1e-12
                && (st.ball_m.1 - want_ball.1).abs() <= 1e-12,
            "{ctx}: ball_m={:?} != ball_pos*scale={want_ball:?}",
            st.ball_m
        );
    }

    fn run_bridge_ticks(seed: u64, ticks: usize, check: impl Fn(&MatchState, usize)) {
        let mut st = base_state();
        let mut rng = SeededRng::new(seed);
        let mut events = Vec::new();
        let mut obs = disabled_obs();
        let mut t = DECISION_DT;
        let mut moved = false;
        let mut prev = st.pos;
        for i in 0..ticks {
            crate::tick(&mut st, &mut rng, &mut events, t, &mut obs);
            if st.pos != prev {
                moved = true;
            }
            prev = st.pos;
            check(&st, i);
            t += DECISION_DT;
        }
        assert!(moved, "整段比赛位置从未变化——桥测试空转");
        assert!(events.iter().any(|e| e.type_ == EventType::Beat), "没有 beat 事件——测试空转");
    }

    #[test]
    fn pos_m_bridge_matches_pos_after_decision() {
        run_bridge_ticks(2, 400, |st, i| assert_bridge_eq(st, &format!("tick {i} (pos_m)")));
    }

    #[test]
    fn ball_m_bridge_matches_ball_pos_after_decision() {
        run_bridge_ticks(4, 400, |st, i| assert_bridge_eq(st, &format!("tick {i} (ball_m)")));
    }

    /// 取源码里 `name` 的第一次出现并截出其函数体（花括号配平）。
    fn function_body<'a>(src: &'a str, name: &str) -> &'a str {
        let start = src.find(name).unwrap_or_else(|| panic!("找不到 {name}"));
        let rest = &src[start..];
        let open = rest.find('{').unwrap();
        let mut depth = 0i32;
        for (i, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &rest[..open + i + 1];
                    }
                }
                _ => {}
            }
        }
        rest
    }

    /// `src[at..]` 所在的顶层函数行（如 `fn tick(`）。
    fn enclosing_fn_line(src: &str, at: usize) -> &str {
        let before = &src[..at];
        let k = before.rfind("\nfn ").expect("找不到所属函数");
        before[k + 1..].lines().next().unwrap_or("")
    }

    /// 函数名第一次出现处的 `(start, end)` 字节范围（花括号配平）。
    fn function_range(src: &str, name: &str) -> (usize, usize) {
        let start = src.find(name).unwrap_or_else(|| panic!("找不到 {name}"));
        let rest = &src[start..];
        let open = rest.find('{').unwrap();
        let mut depth = 0i32;
        for (i, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return (start, start + open + i + 1);
                    }
                }
                _ => {}
            }
        }
        (start, src.len())
    }

    /// 该行是否把 `name`（如 `st.pos_m`/`st.ball_m`）放在赋值左侧。
    fn assignment_lhs_mentions(line: &str, name: &str) -> bool {
        let Some(i) = line.find(name) else {
            return false;
        };
        let after = line[i + name.len()..].trim_start();
        if after.starts_with("==") {
            return false;
        }
        if after.starts_with('=') {
            return true;
        }
        if let Some(j) = after.find(']') {
            if after.starts_with('[') {
                let tail = after[j + 1..].trim_start();
                return !tail.starts_with("==") && tail.starts_with('=');
            }
        }
        false
    }

    /// 按第一个非比较 `=` 拆出 (lhs, rhs)。
    fn assignment_parts(line: &str) -> Option<(&str, &str)> {
        let b = line.as_bytes();
        for i in 0..b.len() {
            if b[i] != b'=' {
                continue;
            }
            let prev = if i > 0 { b[i - 1] } else { b' ' };
            let next = b.get(i + 1).copied().unwrap_or(b' ');
            if next == b'='
                || next == b'>'
                || prev == b'='
                || prev == b'!'
                || prev == b'<'
                || prev == b'>'
            {
                continue;
            }
            return Some((&line[..i], &line[i + 1..]));
        }
        None
    }

    /// C1a S3b：生产段零 A1 桥引用（motion 权威替换）。
    ///
    /// - 不再有 `sync_pos_m_from_pos` 定义/调用（它只在 cfg(test) 下为旧测试保留）；
    /// - 不再有 `pos_m = st.pos` / `ball_m = st.ball_pos` 的镜像赋值；
    /// - planner 入口（`plan_carrier_target`/`plan_mover_targets`）与 scheduler 不调用桥；
    /// - 反向覆盖：生产段确实存在 motion 权威写入/投影函数（防空转）。
    #[test]
    fn zero_pos_m_bridge_references() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
        // 只看代码，不看注释（历史说明允许引用旧名）。
        let code: String = prod
            .lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            !code.contains("sync_pos_m_from_pos"),
            "生产段仍出现 A1 桥 `sync_pos_m_from_pos`（S3b 必须删除）"
        );
        // 反向镜像检测：`pos_m = st.pos` / `ball_m = st.ball_pos` 的直接赋值。
        // ⚠ 不能用裸 `st.pos` 子串（S4 的合法 `shadow.pos_m = st.pos_m;` 会被误判）：
        // 命中后看紧随的字符，`_` 开头（`st.pos_m` / `st.ball_pos_motion`）不算镜像。
        let contains_mirror = |lhs: &str, rhs: &str| -> bool {
            let needle = format!("{lhs} = {rhs}");
            let mut from = 0usize;
            while let Some(i) = code[from..].find(&needle) {
                let j = from + i + needle.len();
                let next = code[j..].chars().next().unwrap_or(' ');
                if next != '_' {
                    return true;
                }
                from = j;
            }
            false
        };
        for (lhs, rhs) in [("pos_m", "st.pos"), ("ball_m", "st.ball_pos")] {
            assert!(
                !contains_mirror(lhs, rhs),
                "生产段仍出现反向镜像 `{lhs} = {rhs}`（motion 权威下不允许；`{rhs}_*` 不算）"
            );
        }
        for name in [
            "fn tick(",
            "fn match_events(",
            "fn match_events_with_probe(",
            "fn plan_carrier_target(",
            "fn plan_mover_targets(",
        ] {
            let body = function_body(prod, name);
            assert!(
                !body.contains("sync_pos_m_from_pos"),
                "`{name}` 仍调用 A1 桥"
            );
        }

        // 反向覆盖：motion 权威的写入/投影路径必须存在且使用 m_to_norm。
        for needed in [
            "fn set_player_pos_norm(",
            "fn set_ball_pos_norm(",
            "fn project_open_play_motion(",
            "fn anchor_motion_for_open_play(",
        ] {
            assert!(prod.contains(needed), "缺少 motion 权威路径 `{needed}`");
        }
        let proj = function_body(prod, "fn project_open_play_motion(");
        assert!(
            proj.contains("m_to_norm("),
            "`project_open_play_motion` 未用 m_to_norm 投影"
        );
        assert!(
            prod.contains("st.pos_m["),
            "生产段没有任何米制位置读取——源扫描空转？"
        );
    }

    /// C1a S3b：planner 直接读 motion 权威（无入口镜像桥）。
    ///
    /// 直接把已知位置写进 `motion[pos_m]`（**不写 `st.pos`**），planner 必须读到它；
    /// 同时 planner 不得写归一化位置。这是 `zero_pos_m_bridge_references` 的行为侧反证。
    #[test]
    fn planner_reads_motion_authority() {
        let mut st = carrier_fixture(10, 0, None);
        let c_m = norm_to_m(0.287, 0.613);
        let teammate_m = norm_to_m(0.123, 0.877);
        st.motion[10].pos_m = c_m;
        st.pos_m[10] = c_m;
        st.motion[3].pos_m = teammate_m;
        st.pos_m[3] = teammate_m;
        let ball_m = norm_to_m(0.333, 0.444);
        st.ball_motion.pos_m = ball_m;
        st.ball_m = ball_m;
        let pos_before = st.pos;

        let mut rng = SeededRng::new(7);
        let ct = plan_carrier_target(&mut st, &mut rng);
        assert_eq!(
            ct.from, c_m,
            "plan_carrier_target 未读 motion 权威 pos_m（from={:?}）",
            ct.from
        );
        assert_eq!(st.pos, pos_before, "planner 改了归一化位置 st.pos");

        let mut rng = SeededRng::new(9);
        let planned = plan_mover_targets(&mut st, &mut rng, 10.0, &[]);
        assert!(
            planned[3].is_some(),
            "plan_mover_targets 未给已知队友产目标（测试空转）"
        );
        assert_eq!(st.pos, pos_before, "plan_mover_targets 改了归一化位置 st.pos");
        assert_eq!(
            st.motion[3].pos_m, teammate_m,
            "planner 改了 motion 权威位置（应只读）"
        );
    }

    /// Medium 1：decision 起点整体清空三个目标数组。
    #[test]
    fn decision_start_resets_target_slots() {
        let mut st = base_state();
        for i in 0..22 {
            st.targets[i] = Some(Target {
                pos_m: norm_to_m(0.9, 0.1),
            });
            st.target_action[i] = ActionKind::Dribble;
            st.target_mode[i] = MotionMode::Hold;
        }
        crate::reset_targets(&mut st);
        for i in 0..22 {
            assert!(st.targets[i].is_none(), "targets[{i}] 未清空");
            assert_eq!(
                st.target_action[i],
                ActionKind::Run,
                "target_action[{i}] 未复位"
            );
            assert_eq!(st.target_mode[i], MotionMode::Run, "target_mode[{i}] 未复位");
        }
    }

    /// Medium 1（排除）：高亮参与者在下一拍 planner 中被排除，不得保留上一拍目标。
    #[test]
    fn highlight_participant_target_refreshed_not_frozen() {
        let mut st = base_state();
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        let mut obs = disabled_obs();
        let mut t = DECISION_DT;
        let mut participants: Vec<i32> = Vec::new();
        for _ in 0..1200 {
            crate::tick(&mut st, &mut rng, &mut events, t, &mut obs);
            if let Some(h) = st.highlight.as_ref() {
                if !h.participants.is_empty() {
                    participants = h.participants.iter().map(|(id, _)| *id).collect();
                    break;
                }
            }
            t += DECISION_DT;
        }
        assert!(
            !participants.is_empty(),
            "1200 拍内没有高亮参与者——无法覆盖高亮参与者场景"
        );
        let t_end = st.highlight.as_ref().unwrap().t_end;
        assert!(t < t_end, "高亮已到 t_end（t={t}, t_end={t_end}）");
        for &id in &participants {
            if id >= 0 {
                st.targets[id as usize] = Some(Target {
                    pos_m: norm_to_m(0.95, 0.05),
                });
                st.target_action[id as usize] = ActionKind::Dribble;
                st.target_mode[id as usize] = MotionMode::Hold;
            }
        }
        // C1a S3c：高亮参与者不再被排除出目标规划（不再冻结）；同一 t 再走一拍，
        // 参与者目标应被**刷新**为当前队形/hold 目标（不是残留清空）。
        crate::tick(&mut st, &mut rng, &mut events, t, &mut obs);
        for &id in &participants {
            if id >= 0 && !st.sent_off[id as usize] {
                assert!(
                    st.targets[id as usize].is_some(),
                    "高亮参与者 {id} 的目标被清空（S3c 参与者应继续目标规划/连续积分）"
                );
            }
        }
    }

    /// Medium 1（换 carrier）：旧 carrier 的 dribble 目标不得留到新 decision。
    #[test]
    fn carrier_switch_replans_old_carrier_target() {
        let mut st = base_state();
        st.carrier = 11;
        st.possession = 1;
        st.transition = Some(Transition {
            ticks_left: 10,
            attacking: 1,
            source: TransitionSource::Tackle,
        });
        let sentinel = Target {
            pos_m: norm_to_m(0.95, 0.05),
        };
        st.targets[10] = Some(sentinel);
        st.target_action[10] = ActionKind::Dribble;
        st.target_mode[10] = MotionMode::Hold;
        let mut rng = SeededRng::new(5);
        let mut events = Vec::new();
        let mut obs = disabled_obs();
        crate::tick(&mut st, &mut rng, &mut events, DECISION_DT, &mut obs);
        assert_ne!(
            st.target_action[10],
            ActionKind::Dribble,
            "旧 carrier 的 dribble 目标未刷新"
        );
        assert_ne!(
            st.targets[10],
            Some(sentinel),
            "旧 carrier 保留了上一拍哨兵目标"
        );
    }

    /// Medium 1（罚下）：罚下球员不产目标，下一拍必须为 None（不是上一拍残留）。
    #[test]
    fn sent_off_player_target_cleared_each_decision() {
        let mut st = base_state();
        st.sent_off[7] = true;
        st.targets[7] = Some(Target {
            pos_m: norm_to_m(0.95, 0.05),
        });
        st.target_action[7] = ActionKind::Dribble;
        st.target_mode[7] = MotionMode::Hold;
        let mut rng = SeededRng::new(1);
        let mut events = Vec::new();
        let mut obs = disabled_obs();
        crate::tick(&mut st, &mut rng, &mut events, DECISION_DT, &mut obs);
        assert!(st.targets[7].is_none(), "罚下球员残留上一拍 target");
        assert_eq!(
            st.target_action[7],
            ActionKind::Run,
            "罚下球员动作未复位"
        );
    }
}
