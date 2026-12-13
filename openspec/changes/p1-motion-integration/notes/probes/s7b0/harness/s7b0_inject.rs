//! S7b-0 **deterministic candidate prototype injection** (probe tree only).
//!
//! This file is compiled only through `notes/probes/s7b0/injection/s7b0_candidate.patch`,
//! which is applied to a scratch worktree for probe runs and reverted before the probe
//! commit. It is never part of production `engine/src`.
//!
//! Selection is by environment variable so the same binary can run A/C/B/PROXY:
//! - `S7B0_CANDIDATE=A|C|B|PROXY` (unset = production baseline path)
//! - `S7B0_MASK=on|off` (gate-8 calibration result; ON restores carrier y to nominal)
//!
//! Everything here is deterministic and zero-RNG.

#![allow(dead_code)]

use crate::motion;

pub const STEP_M: f64 = 2.5;
pub const FAR_WAYPOINT_M: f64 = 8.0;
pub const ENTRY_TOL_A: f64 = 0.25;
pub const ENTRY_TOL_C: f64 = 1.0;
pub const ENTRY_TOL_B: f64 = 0.25;
pub const EXTRA_ITERS: usize = 6;
pub const WALL_TANGENT_FIX: bool = true;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Candidate {
    A,
    C,
    B,
    /// Fixed calibration proxy: 2.5m step target, precision=true, no mask.
    Proxy,
}

impl Candidate {
    pub fn from_env() -> Option<Self> {
        match std::env::var("S7B0_CANDIDATE").ok()?.as_str() {
            "A" => Some(Self::A),
            "C" => Some(Self::C),
            "B" => Some(Self::B),
            "PROXY" => Some(Self::Proxy),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::C => "C",
            Self::B => "B",
            Self::Proxy => "PROXY",
        }
    }

    /// Decision-side entry tolerance (frozen, metres). Proxy uses the A/B tolerance.
    pub fn entry_tol(self) -> f64 {
        match self {
            Self::A | Self::B | Self::Proxy => ENTRY_TOL_A,
            Self::C => ENTRY_TOL_C,
        }
    }

    /// Carrier precision arrival (0.25m) vs ordinary arrival (1.0m).
    pub fn precision(self) -> bool {
        match self {
            Self::A | Self::B | Self::Proxy => true,
            Self::C => false,
        }
    }

    /// Frozen target x (metres). `rem = max(dist_to_goal - target_dist, 0)`.
    pub fn target_x(self, p_x: f64, dir: f64, rem: f64) -> f64 {
        let step = match self {
            Self::A => rem,
            Self::C => rem.min(FAR_WAYPOINT_M),
            Self::B | Self::Proxy => rem.min(STEP_M),
        };
        (p_x + dir * step).clamp(0.0, crate::PITCH_LENGTH_M)
    }
}

pub fn mask_on_from_env() -> bool {
    matches!(
        std::env::var("S7B0_MASK").ok().as_deref(),
        Some("on") | Some("ON") | Some("true") | Some("1")
    )
}

/// `planned_step_end_m = p + dir*min(rem, 2.5)`, clamped.
pub fn planned_step_end_x(p_x: f64, dir: f64, rem: f64) -> f64 {
    (p_x + dir * rem.min(STEP_M)).clamp(0.0, crate::PITCH_LENGTH_M)
}

/// Carrier-only 0.5s integration used by the preflight identity recomputation and
/// the frozen `R16(v0)` value.
pub fn integrate_carrier_one_decision(state: &mut motion::MotionState, target_m: (f64, f64), precision: bool) {
    let mut states = [motion::MotionState {
        pos_m: state.pos_m,
        vel_mps: state.vel_mps,
        heading: state.heading,
        mode: motion::MotionMode::Hold,
    }; 22];
    let mut targets: [Option<motion::Target>; 22] = [None; 22];
    targets[0] = Some(motion::Target { pos_m: target_m });
    let mut active = [false; 22];
    active[0] = true;
    let mut prec = [false; 22];
    prec[0] = precision;
    for id in 0..22 {
        states[id].mode = motion::MotionMode::Hold;
    }
    let _ = motion::integrate_substeps_masked_ex(
        &mut states,
        crate::DECISION_DT,
        &targets,
        &active,
        &prec,
        EXTRA_ITERS,
        WALL_TANGENT_FIX,
    );
    *state = states[0];
}

/// Entry decision index (1-based checks) for a fixture drive. 17 = exhausted.
pub fn fixture_entry_decision(v0_x: f64, start_dist_m: f64, target_dist: f64, cand: Candidate) -> u32 {
    let goal_x = crate::PITCH_LENGTH_M;
    let mut state = motion::MotionState {
        pos_m: (goal_x - start_dist_m, crate::PITCH_WIDTH_M * 0.5),
        vel_mps: (v0_x, 0.0),
        heading: 0.0,
        mode: motion::MotionMode::Hold,
    };
    let dir = 1.0;
    for decision in 1..=crate::SHOT_DRIVE_MAX_TICKS {
        let dist = goal_x - state.pos_m.0;
        if dist <= target_dist + cand.entry_tol() || decision > crate::SHOT_DRIVE_MAX_TICKS {
            return decision;
        }
        let rem = (dist - target_dist).max(0.0);
        let tx = cand.target_x(state.pos_m.0, dir, rem);
        let ty = state.pos_m.1;
        integrate_carrier_one_decision(&mut state, (tx, ty), cand.precision());
    }
    crate::SHOT_DRIVE_MAX_TICKS + 1
}

/// Frozen `R16(v0)`: x displacement reachable in 16 decision windows (8.0s) with a
/// far target, actual start velocity and frozen integrator (boundary-clamped).
pub fn r16_x(start: &motion::MotionState, dir: f64) -> f64 {
    let mut state = *start;
    let far = (state.pos_m.0 + dir * 1000.0, state.pos_m.1);
    for _ in 0..crate::SHOT_DRIVE_MAX_TICKS {
        integrate_carrier_one_decision(&mut state, far, false);
    }
    (state.pos_m.0 - start.pos_m.0) * dir
}

/// Print the engine-side injection marker once per process. The selection-gate
/// external harness greps this line to prove the prototype was active.
pub fn marker_once(cand: Candidate, mask: bool) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        println!(
            "S7B0_ENGINE_ACTIVE candidate={} mask={}",
            cand.id(),
            if mask { "on" } else { "off" }
        );
    });
}
