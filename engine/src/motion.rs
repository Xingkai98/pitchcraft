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

/// 预算比较的浮点容差（m/s）；硬门仍是 `|Δv| ≤ A_MAX·dt`。
const BUDGET_EPS: f64 = 1e-12;
/// decisecond 网格的浮点吸附容差（单位：格）。
const GRID_EPS: f64 = 1e-9;

/// 二维向量（米或 m/s）。
pub type Vec2 = (f64, f64);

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

/// 运动模式；速度上限只约束期望速度 `v_des`，不直接 clamp 瞬时速度（D4.4 第 4 步）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionMode {
    Run,
    Sprint,
    CloseDown,
    Chase,
    Keeper,
    Hold,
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

/// C1a S2a：规划目标。
///
/// 本切片仍沿用**归一化**坐标（`pos_norm`，决策层继续 `dist_norm`）；S2c 才迁移为米制
/// `pos_m`。目标在决策窗口内保持（D4.3/D4.4），子步不重算。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub pos_norm: (f64, f64),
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
    let mut boundary_reset = false;
    let mut infeasible = false;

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

/// C1a S2a：单个决策窗口内的目标保持积分（**零 RNG**，S3 才接线）。
///
/// 输入 `targets` 在子步之间只读——D4.3/D4.4 要求决策窗口内目标固定，子步不得重算目标、
/// 不得掷骰。`dt_total` 拆成若干 `SIM_DT` 子步 + 最后一个不足一步的部分步；每个子步按
/// id 升序调用 [`step_motion`]（分离/预算在 S5a 接入，本切片只做单球员步进）。
/// `None` 的球员不移动。
///
/// 目标仍是归一化坐标（S2a 口径），进入积分前按 `(105, 68)` 换算为米制。
pub fn integrate_substeps(
    states: &mut [MotionState; 22],
    dt_total: f64,
    targets: &[Option<Target>; 22],
) {
    let mut remaining = dt_total.max(0.0);
    while remaining > 1e-12 {
        let dt = remaining.min(SIM_DT);
        for id in 0..states.len() {
            if let Some(t) = targets[id] {
                let target_m = (
                    t.pos_norm.0 * PITCH_LENGTH_M,
                    t.pos_norm.1 * PITCH_WIDTH_M,
                );
                states[id] = step_motion(&states[id], target_m, dt, false).state;
            }
        }
        remaining -= dt;
    }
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
    use super::*;

    // ---- S1 切片流指纹（`notes/c1a-slice-streams.json`）----
    //
    // S1 的 8 seed 事件流 sha256 / 计数是 S2a「纯抽取、行为逐字节不变」的**权威对照**。
    // 用 `crate::simulate`（与 wasm 导出同一 `events_to_json` 串）在 Rust 侧复算；
    // wasm 只影响构建产物哈希，不影响流字节。
    const S1_STREAMS: [(u64, &str, usize, usize); 8] = [
        (1, "01fc5801a3975848c9ca40564f4bdc4fd897b930641e45cda6832bbc8bfdf91b", 11715, 10741),
        (2, "7e34a07b45149b31cdc659166154ab4a4432192eea706cd46dd9118e6563305c", 11724, 10749),
        (3, "b55a46e720e62732ffd0b80f5efe6a2691b0e3a8080c0ad80be5c61aa6268c1c", 11705, 10740),
        (4, "496a1371eae0192e55e73af523cbe7e674b9542b562d333028533cb99a2c45d7", 11713, 10735),
        (5, "bc15fc90c75dff953b1cc4b370faddc0c66b86412d5d38b416b3d662a9b648c2", 11734, 10743),
        (6, "7ed973f3f647677239c1408274a283e52dd7b7fa1d0b45fa396de7b4f818063c", 11732, 10742),
        (7, "813de9da86b8c93b66ea489dba7704f6509c47fe30d8817c843218acfa318eb5", 11691, 10727),
        (8, "718d27f2aa9fbe285c69b1d9fab9e1026275b029f45abf33f8dbf8c0f7c3b970", 11729, 10739),
    ];

    fn s1_config() -> crate::MatchConfig {
        crate::MatchConfig {
            match_duration_seconds: 5400.0,
            demo_mode: false,
            model_version: crate::MODEL_VERSION,
        }
    }

    /// 顶层事件数：JSON 数组里深度 0→1 的 `{` 个数。
    fn top_level_event_count(json: &str) -> usize {
        let mut depth = 0i32;
        let mut n = 0usize;
        for c in json.chars() {
            match c {
                '{' => {
                    if depth == 0 {
                        n += 1;
                    }
                    depth += 1;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        n
    }

    fn beat_count(json: &str) -> usize {
        json.matches("\"type\":\"beat\"").count()
    }

    #[test]
    fn stream_fingerprint_equals_s1() {
        for (stream, (seed, want_hash, want_events, want_beats)) in
            s1_streams().iter().zip(S1_STREAMS.iter())
        {
            let got_hash = sha256_hex(stream.as_bytes());
            let got_events = top_level_event_count(stream);
            let got_beats = beat_count(stream);
            assert_eq!(
                got_hash, *want_hash,
                "seed {seed}: S2a 事件流 sha256 与 S1 不同（行为不应变化）"
            );
            assert_eq!(got_events, *want_events, "seed {seed}: event_count 与 S1 不同");
            assert_eq!(got_beats, *want_beats, "seed {seed}: beat_count 与 S1 不同");
        }
    }

    // ---- 最小 SHA-256（零依赖；只用于测试对账，不进生产路径）----
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn sha256_hex(data: &[u8]) -> String {
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut msg = data.to_vec();
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());
        for chunk in msg.chunks_exact(64) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes([
                    chunk[4 * i],
                    chunk[4 * i + 1],
                    chunk[4 * i + 2],
                    chunk[4 * i + 3],
                ]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
                (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let t1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
            h[5] = h[5].wrapping_add(f);
            h[6] = h[6].wrapping_add(g);
            h[7] = h[7].wrapping_add(hh);
        }
        h.iter().map(|x| format!("{:08x}", x)).collect()
    }
    #[test]
    fn sha256_helper_matches_known_vector() {
        // FIPS 180-2 标准向量（防空转：测试自带哈希实现的正确性）。
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    // ---- S2a 抽取等价性 ----

    use crate::*;

    fn s1_streams() -> &'static [String] {
        static STREAMS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        STREAMS.get_or_init(|| {
            S1_STREAMS
                .iter()
                .map(|(seed, ..)| crate::simulate(*seed, s1_config()))
                .collect()
        })
    }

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

    fn assert_main_bits_eq(a: &MainAction, b: &MainAction, ctx: &str) {
        assert_eq!(a.subject, b.subject, "{ctx}: subject");
        for (x, y, field) in [
            (a.x, b.x, "x"),
            (a.y, b.y, "y"),
            (a.x2, b.x2, "x2"),
            (a.y2, b.y2, "y2"),
            (a.speed, b.speed, "speed"),
            (a.touch_freq, b.touch_freq, "touch_freq"),
        ] {
            assert_eq!(x.to_bits(), y.to_bits(), "{ctx}: {field} 不是逐位相等");
        }
    }

    fn assert_movers_bits_eq(a: &[Mover], b: &[Mover], ctx: &str) {
        assert_eq!(a.len(), b.len(), "{ctx}: mover 数量不同");
        for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
            assert_eq!(x.id, y.id, "{ctx}: mover[{i}].id");
            for (p, q, field) in [
                (x.from_x, y.from_x, "from_x"),
                (x.from_y, y.from_y, "from_y"),
                (x.to_x, y.to_x, "to_x"),
                (x.to_y, y.to_y, "to_y"),
                (x.speed, y.speed, "speed"),
            ] {
                assert_eq!(
                    p.to_bits(),
                    q.to_bits(),
                    "{ctx}: mover[{i}]({}) {field} 不是逐位相等",
                    x.id
                );
            }
            assert_eq!(x.action, y.action, "{ctx}: mover[{i}].action");
        }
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

    /// 旧 `compute_mover_candidates` 的**逐字参照**（S1 代码原文；只存在于 cfg(test)）。
    fn legacy_compute_mover_candidates(
        st: &mut MatchState,
        rng: &mut SeededRng,
        t: f64,
        excluded: &[i32],
    ) -> Vec<Mover> {
        let _ = rng;
        let dead_zone = norm_step(DEAD_ZONE_METERS);
        let (close_down_ids, close_down_target): (Vec<i32>, (f64, f64)) = if let Some(tr) = &st.transition {
            let target = match tr.source {
                TransitionSource::Tackle => st.ball_pos,
                TransitionSource::SaveCaught => attacking_forward(st, tr.attacking),
            };
            (pick_close_down_players(st, 1 - tr.attacking, target, 2), target)
        } else if OPEN_PRESS_N > 0 {
            let def_home = st.possession != 0;
            let ball_x = st.ball_pos.0;
            let in_own_half = if def_home { ball_x < 0.5 } else { ball_x > 0.5 };
            let gate_ok = match OPEN_PRESS_GATE {
                0 => true,
                1 => in_own_half,
                2 => {
                    if def_home { ball_x < 0.34 } else { ball_x > 0.66 }
                }
                _ => true,
            };
            if gate_ok && st.carrier >= 0 {
                let defender_team = if def_home { 0 } else { 1 };
                let t = st.pos[st.carrier as usize];
                (pick_close_down_players(st, defender_team, t, OPEN_PRESS_N), t)
            } else {
                (Vec::new(), st.ball_pos)
            }
        } else {
            (Vec::new(), st.ball_pos)
        };
        let goal_kick_anticipate: Option<(f64, f64)> = match &st.highlight {
            Some(h) => match h.outcome {
                HighlightOutcome::GoalKick { land, .. } => Some(land),
                _ => None,
            },
            None => None,
        };
        let mut anticipate_ids: Vec<i32> = Vec::new();
        if let Some(land) = goal_kick_anticipate {
            anticipate_ids.push(nearest_in_team(st, land, 0));
            anticipate_ids.push(nearest_in_team(st, land, 1));
            anticipate_ids.retain(|id| *id >= 0 && !excluded.contains(id));
        }
        let battle_def_chaser: Option<i32> = match &st.loose {
            Some(l) => l.battle.map(|(_, def)| def),
            None => None,
        };
        let corner_prep: bool = match &st.restart_prep {
            Some(r) => r.kind == RestartKind::Corner,
            None => false,
        };
        let mut targets: Vec<Option<(f64, f64)>> = vec![None; 22];
        let mut actions = vec!["run".to_string(); 22];
        for id in 0..22i32 {
            if excluded.contains(&id) || id == st.carrier { continue; }
            if st.sent_off[id as usize] { continue; }
            if id == 0 || id == 21 { continue; }
            if close_down_ids.contains(&id) {
                let stop = if st.transition.is_some() { CLOSE_DOWN_STOP_DIST } else { OPEN_PRESS_STOP_DIST };
                targets[id as usize] = Some(close_down_stop_d(st.pos[id as usize], close_down_target, stop));
                actions[id as usize] = "close_down".to_string();
            } else if anticipate_ids.contains(&id) {
                targets[id as usize] = Some(st.ball_pos);
                actions[id as usize] = "chase".to_string();
            } else if battle_def_chaser == Some(id) {
                targets[id as usize] = Some(st.ball_pos);
                actions[id as usize] = "chase".to_string();
            } else if corner_prep {
                targets[id as usize] = Some(corner_setup_target(st, id));
                actions[id as usize] = "run".to_string();
            } else {
                targets[id as usize] = Some(formation_target(st, id));
            }
        }
        b_layer_adjust_targets(st, &mut targets, &actions, excluded, &close_down_ids, t);
        b_lane_adjust_targets(st, &mut targets, &actions, excluded);
        for _ in 0..3 {
            for a in 0..22i32 {
                if targets[a as usize].is_none() { continue; }
                for b in a + 1..22i32 {
                    if targets[b as usize].is_none() { continue; }
                    if (a <= 10) != (b <= 10) { continue; }
                    let ta = targets[a as usize].unwrap();
                    let tb = targets[b as usize].unwrap();
                    if same_team_dist_m(ta, tb) < SAME_TEAM_MIN_DIST_M {
                        let (na, nb) = separate_pair_m(ta, tb, SAME_TEAM_MIN_DIST_M, true, true);
                        targets[a as usize] = Some(na);
                        targets[b as usize] = Some(nb);
                    }
                }
            }
        }
        let mut movers = Vec::new();
        for id in 0..22i32 {
            if excluded.contains(&id) || id == st.carrier { continue; }
            if st.sent_off[id as usize] { continue; }
            let from = st.pos[id as usize];
            let (target, action, speed) = if id == 0 || id == 21 {
                let own_goal_x = if id == 0 { 0.0 } else { 1.0 };
                let ball_line_m = (st.ball_pos.0 - own_goal_x).abs() * PITCH_LENGTH_M;
                let out_norm = keeper_line_dist_m(ball_line_m) / PITCH_LENGTH_M;
                let tx = if id == 0 { out_norm } else { 1.0 - out_norm };
                let ty = 0.5 + (st.ball_pos.1 - 0.5) * GK_TRACK_Y;
                ((tx, ty), "keeper_return".to_string(), GK_SPEED_MS)
            } else if let Some(ta) = targets[id as usize] {
                let near_ball = distance_meters(from, st.ball_pos) <= BALL_LOCAL_SPRINT_RADIUS_M;
                let spd = if actions[id as usize] == "close_down" {
                    RUN_SPEED_MS
                } else if near_ball {
                    BALL_LOCAL_SPRINT_MS
                } else {
                    RUN_SPEED_MS
                };
                (ta, actions[id as usize].clone(), spd)
            } else {
                continue;
            };
            let d = dist_norm(from, target);
            if d < dead_zone { continue; }
            let step = d.min(norm_step(speed * DECISION_DT));
            let (tox, toy) = move_toward(from, target, step);
            movers.push(Mover {
                id, from_x: from.0, from_y: from.1, to_x: tox, to_y: toy,
                speed, action,
            });
        }
        movers
    }

    /// S2a 的核心合同：planner 抽取不得改变 RNG 消费顺序/次数。
    ///
    /// (a) 全流仍与 S1 的 8 seed 哈希相同（顺序一变，事件流必变）；
    /// (b) 分支级：hold / transition / 普通 / 门将四类分支，新 planner 的 RNG 末态与旧
    ///     `carrier_move` 逐位相同（抽取次数与顺序的直接证据）。
    #[test]
    fn target_planner_rng_order_unchanged() {
        for (stream, (seed, want_hash, want_events, want_beats)) in
            s1_streams().iter().zip(S1_STREAMS.iter())
        {
            assert_eq!(
                sha256_hex(stream.as_bytes()),
                *want_hash,
                "seed {seed}: 全流与 S1 不同"
            );
            assert_eq!(top_level_event_count(stream), *want_events, "seed {seed}: event_count");
            assert_eq!(beat_count(stream), *want_beats, "seed {seed}: beat_count");
        }

        // (b) 分支级 RNG 末态。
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
            let legacy = legacy_carrier_move(&mut b, &mut rb);
            assert_eq!(ra.state(), rb.state(), "{name}: RNG 末态不同（抽取顺序/次数变了）");
            let adapter = {
                let max_step = norm_step(CARRIER_SPEED_MS * DECISION_DT);
                let d = dist_norm(ct.from, ct.target);
                let (x2f, y2f) = if d > max_step {
                    move_toward(ct.from, ct.target, max_step)
                } else {
                    ct.target
                };
                MainAction {
                    subject: ct.subject,
                    x: ct.from.0,
                    y: ct.from.1,
                    x2: x2f,
                    y2: y2f,
                    speed: ct.speed,
                    touch_freq: ct.touch_freq,
                }
            };
            assert_main_bits_eq(&adapter, &legacy, name);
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
            .find("pub fn integrate_substeps(")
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
                Some(Target { pos_norm: (0.8, 0.5) })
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

    /// 旧适配器等价：真实比赛 lockstep 采样 100 个 `MatchState` 点，新旧 mover/main
    /// 端点与 RNG 末态逐位相等。
    #[test]
    fn legacy_adapter_bit_identical_to_s1() {
        let mut st_a = base_state();
        let mut st_b = base_state();
        let mut rng_a = SeededRng::new(3);
        let mut rng_b = SeededRng::new(3);
        let mut ev_a = Vec::new();
        let mut ev_b = Vec::new();
        let mut obs_a = disabled_obs();
        let mut obs_b = disabled_obs();
        let mut checked = 0usize;
        let mut main_checked = 0usize;
        let mut sel = 1u64;
        let mut t = DECISION_DT;
        let mut idx = 0usize;
        while idx < 3000 && checked < 100 {
            sel = sel
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            if (sel >> 33) % 4 == 0 {
                let mut ra = rng_a.clone();
                let mut rb = rng_b.clone();
                // `carrier_move` 只在有持球者（carrier ≥ 0）时被生产路径调用；
                // -1（松散球/死球等）不是合法输入，跳过主端点比较。
                if st_a.carrier >= 0 {
                    let main_new = crate::carrier_move(&mut st_a, &mut ra);
                    let main_old = legacy_carrier_move(&mut st_b, &mut rb);
                    assert_main_bits_eq(
                        &main_new,
                        &main_old,
                        &format!("sample {checked} main"),
                    );
                    assert_eq!(ra.state(), rb.state(), "sample {checked}: carrier RNG 末态不同");
                    main_checked += 1;
                }
                let movers_new = crate::compute_mover_candidates(&mut st_a, &mut ra, t, &[]);
                let movers_old = legacy_compute_mover_candidates(&mut st_b, &mut rb, t, &[]);
                assert_movers_bits_eq(
                    &movers_new,
                    &movers_old,
                    &format!("sample {checked} movers"),
                );
                assert_eq!(ra.state(), rb.state(), "sample {checked}: movers RNG 末态不同");
                checked += 1;
            }
            crate::tick(&mut st_a, &mut rng_a, &mut ev_a, t, &mut obs_a);
            crate::tick(&mut st_b, &mut rng_b, &mut ev_b, t, &mut obs_b);
            t += DECISION_DT;
            idx += 1;
        }
        assert_eq!(checked, 100, "只采到 {checked} 个状态点");
        assert!(main_checked >= 30, "main 端点只比较了 {main_checked} 次");
        assert_eq!(rng_a.state(), rng_b.state(), "lockstep 比赛 RNG 末态不同");
        assert_eq!(ev_a.len(), ev_b.len(), "lockstep 事件条数不同");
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

    #[test]
    fn pos_m_bridge_is_one_way() {
        let src = include_str!("lib.rs");
        let prod = src.split("#[cfg(test)]").next().expect("源文件应有测试段");
        assert!(prod.contains("fn tick("), "源扫描定位错误（生产段里找不到 fn tick）");

        // 1) 定义恰 1 处；其余调用只允许 tick 包装器 + 两个 planner 入口。
        let def_at = prod
            .find("fn sync_pos_m_from_pos(")
            .expect("找不到桥定义");
        let def_name_at = def_at + "fn ".len();
        let occurrences: Vec<usize> = prod
            .match_indices("sync_pos_m_from_pos")
            .map(|(i, _)| i)
            .collect();
        assert!(occurrences.contains(&def_name_at), "桥定义定位错误");
        let call_sites: Vec<&str> = occurrences
            .iter()
            .filter(|&&i| i != def_name_at)
            .map(|&i| enclosing_fn_line(prod, i))
            .collect();
        for f in &call_sites {
            assert!(
                f.starts_with("fn tick(")
                    || f.starts_with("fn plan_carrier_target(")
                    || f.starts_with("fn plan_mover_targets("),
                "桥出现未允许的调用点：`{f}`"
            );
        }
        for want in [
            "fn tick(",
            "fn plan_carrier_target(",
            "fn plan_mover_targets(",
        ] {
            assert!(
                call_sites.iter().any(|f| f.starts_with(want)),
                "缺少 `{want}` 入口处的桥调用（planner 会读到陈旧 pos_m/ball_m）"
            );
        }

        // 2) 桥体内只读归一化源、只写米制镜像。
        let body = function_body(prod, "fn sync_pos_m_from_pos(");
        assert!(body.contains("st.pos_m["), "桥没有写 pos_m");
        assert!(body.contains("st.ball_m ="), "桥没有写 ball_m");
        for line in body.lines() {
            let l = line.trim();
            assert!(
                !(l.starts_with("st.pos[") && l.contains("] =")),
                "桥写入了 st.pos：`{l}`"
            );
            assert!(!l.starts_with("st.pos ="), "桥写入了 st.pos：`{l}`");
            assert!(!l.starts_with("st.ball_pos ="), "桥写入了 st.ball_pos：`{l}`");
            assert!(
                !(l.starts_with("st.ball_pos[") && l.contains("] =")),
                "桥写入了 st.ball_pos：`{l}`"
            );
        }
        assert!(body.contains("st.pos[id].0"), "桥没有读 pos");
        assert!(body.contains("st.ball_pos.0"), "桥没有读 ball_pos");

        // 3) 生产段所有 `st.pos_m`/`st.ball_m` 赋值必须**只在桥体内**
        //    （`MatchState::new` 的字段初始化 `pos_m: ...` 不是赋值，不会被计入）。
        let (sync_start, sync_end) = function_range(prod, "fn sync_pos_m_from_pos(");
        let mut mirror_writes = 0usize;
        let mut offset = 0usize;
        for line in prod.split_inclusive('\n') {
            if !line.trim_start().starts_with("//") {
                for name in ["st.pos_m", "st.ball_m"] {
                    if assignment_lhs_mentions(line, name) {
                        mirror_writes += 1;
                        assert!(
                            offset >= sync_start && offset < sync_end,
                            "`{name}` 在桥外被赋值：`{}`",
                            line.trim()
                        );
                    }
                }
            }
            offset += line.len();
        }
        assert!(mirror_writes >= 2, "pos_m/ball_m 源扫描没有命中——测试空转");

        // 4) 禁止反向写：任何对 `st.pos` / `st.ball_pos`（含 `[i].0`/`[i].1`）的赋值，
        //    右侧不得出现 `pos_m`/`ball_m`。
        for line in prod.lines() {
            let t = line.trim_start();
            if t.starts_with("//") {
                continue;
            }
            if let Some((lhs, rhs)) = assignment_parts(line) {
                let lt = lhs.trim_start();
                let writes_pos = lhs.contains("st.pos[")
                    || lt.starts_with("st.pos ")
                    || lt.starts_with("st.pos=");
                let writes_ball = lhs.contains("st.ball_pos[")
                    || lt.starts_with("st.ball_pos ")
                    || lt.starts_with("st.ball_pos=");
                if (writes_pos || writes_ball) && (rhs.contains("pos_m") || rhs.contains("ball_m"))
                {
                    panic!("反向写归一化状态：`{}`", line.trim());
                }
            }
        }

        // 5) 行为：桥只写 _m，不改归一化源（逐位）。
        let mut st = base_state();
        st.pos[7] = (0.31, 0.47);
        st.ball_pos = (0.66, 0.23);
        let pos_before = st.pos;
        let ball_before = st.ball_pos;
        crate::sync_pos_m_from_pos(&mut st);
        assert_eq!(st.pos, pos_before, "桥写回了 st.pos");
        assert_eq!(st.ball_pos, ball_before, "桥写回了 st.ball_pos");
        assert_bridge_eq(&st, "direct bridge");
    }

    /// High 修复：tick 内事件先改位置/球位、再调 planner 时，planner 入口必须刷新桥。
    #[test]
    fn planner_entry_refreshes_bridge() {
        let mut st = carrier_fixture(10, 0, None);
        st.pos[10] = (0.287, 0.613);
        st.pos[3] = (0.123, 0.877);
        st.ball_pos = (0.333, 0.444);
        let mut rng = SeededRng::new(7);
        let _ = plan_carrier_target(&mut st, &mut rng);
        assert_bridge_eq(&st, "plan_carrier_target 入口");

        let mut st = base_state();
        st.pos[5] = (0.17, 0.29);
        st.pos[16] = (0.83, 0.71);
        st.ball_pos = (0.71, 0.83);
        let mut rng = SeededRng::new(9);
        let _ = plan_mover_targets(&mut st, &mut rng, 10.0, &[]);
        assert_bridge_eq(&st, "plan_mover_targets 入口");
    }

    /// Medium 1：decision 起点整体清空三个目标数组。
    #[test]
    fn decision_start_resets_target_slots() {
        let mut st = base_state();
        for i in 0..22 {
            st.targets[i] = Some(Target {
                pos_norm: (0.9, 0.1),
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
    fn excluded_highlight_participant_target_cleared() {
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
            "1200 拍内没有高亮参与者——无法覆盖排除场景"
        );
        let t_end = st.highlight.as_ref().unwrap().t_end;
        assert!(t < t_end, "高亮已到 t_end（t={t}, t_end={t_end}）");
        for &id in &participants {
            if id >= 0 {
                st.targets[id as usize] = Some(Target {
                    pos_norm: (0.95, 0.05),
                });
                st.target_action[id as usize] = ActionKind::Dribble;
                st.target_mode[id as usize] = MotionMode::Hold;
            }
        }
        // 同一 t 再走一次高亮分支（t < t_end ⇒ 不 finalize），excluded = participants。
        crate::tick(&mut st, &mut rng, &mut events, t, &mut obs);
        for &id in &participants {
            if id >= 0 {
                assert!(
                    st.targets[id as usize].is_none(),
                    "高亮参与者 {id} 残留上一拍 target"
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
            pos_norm: (0.95, 0.05),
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
            pos_norm: (0.95, 0.05),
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
