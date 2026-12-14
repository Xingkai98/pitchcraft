//! S7b-0c **fresh v16.1 test-only candidate probe** (prereg v16.1-r2 §3/§4/§5/§7/§9).
//!
//! Compiled only under `#[cfg(all(test))]`. It never exists in production builds and
//! never changes default (`ShotSetupMode::Off`) behavior: candidate injection is
//! active only when `set_run` is called by the explicit stage tests. The shared
//! production ShotSetup segment remains the only movement/emit path; this module
//! only chooses the v16.1 candidate targets/flags (M1 two-phase align, C_TRACK K_i,
//! S1 0.12/0.88, M1-damp/M1-cap) and records the raw evidence.
//!
//! This is a **fresh v16.1 probe**. The frozen v15.1 probe source
//! (`engine/src/s7b0c_probe.rs`) and the `notes/probes/s7b0-v15*` trees are not
//! modified. Zero RNG: probe injection, the shared segment, and the reference
//! replay are RNG-free; the only RNG consumption is the production decision/window
//! math, exactly as in the Off path.
#![allow(dead_code)]

use std::cell::RefCell;
use std::ops::RangeInclusive;

use crate::motion::{self, MotionMode, MotionState, Target};
use crate::{
    ActionKind, MatchState, SeededRng, CARRIER_SPEED_MS, DECISION_DT, PITCH_LENGTH_M,
    SHOT_DRIVE_MAX_TICKS,
};

pub(crate) const ENTRY_EPS: f64 = 1e-9;
pub(crate) const CAP_EPS: f64 = 1e-6;
pub(crate) const KIN_EPS: f64 = 1e-9;
pub(crate) const STEP_M: f64 = CARRIER_SPEED_MS * DECISION_DT; // 2.5 m/decision
pub(crate) const FAR_WAYPOINT_M: f64 = 8.0;
pub(crate) const ALIGN_THRESH: f64 = 0.15;
pub(crate) const ALIGN_HYST: f64 = 0.0;
pub(crate) const OMEGA_ALIGN: f64 = 4.0;
pub(crate) const C_DISC: f64 = motion::A_LAT * motion::SIM_DT * motion::SIM_DT; // 0.065
pub(crate) const C_TURN: f64 = 0.0;
/// Carried G1 turn allowance (m); recorded by M1-C for attribution only.
pub(crate) const D_TURN: f64 = std::f64::consts::PI * 0.5 / 4.0; // 0.392699
pub(crate) const CARRIER_Y_CAP_M: f64 = 0.10;
pub(crate) const CARRIER_Y_CAP_STEP_M: f64 = CARRIER_Y_CAP_M * motion::SIM_DT / DECISION_DT; // 0.02
pub(crate) const DRIVE_CARRIER_Y_CAP_M: f64 = 0.30;
pub(crate) const CARRIER_SHARE: f64 = 0.12;
pub(crate) const TEAMMATE_SHARE: f64 = 0.88;
pub(crate) const END_SHOT_Y_MAX: f64 = 0.30;
pub(crate) const NO_SEP_END_MAX: f64 = 0.25;
pub(crate) const SEP_PUSH_Y_GUARD: f64 = 0.80;
pub(crate) const MAX_ABS_Y_MAX: f64 = 0.60;
pub(crate) const MAX_ABS_Y_NO_SEP_DIAG: f64 = 0.30;
pub(crate) const Y_SEP_ALLOW_M: f64 = 0.165;
pub(crate) const G3_BAND: f64 = 4.203125;
pub(crate) const G3_P10_MIN: f64 = 0.90;
pub(crate) const G3_P99_MAX: f64 = 1.052;
pub(crate) const G3_MEDIAN_LO: f64 = 0.95;
pub(crate) const G3_MEDIAN_HI: f64 = 1.00;
pub(crate) const G3_PER_SEED_REVIEW_MEDIAN: f64 = 0.80;
pub(crate) const PROJECTION_EPS_M: f64 = 1e-12;
pub(crate) const MATERIAL_PAIR_RESIDUAL_M: f64 = 1e-6;
pub(crate) const SAME_TEAM_MIN_DIST_M: f64 = crate::SAME_TEAM_MIN_DIST_M;
pub(crate) const SAME_TEAM_SWEPT_MIN_M: f64 = crate::SAME_TEAM_SWEPT_MIN_M;
pub(crate) const FORCED_VY0_LEVELS: [f64; 6] = [0.2, 0.3, 0.4, 0.65, 0.70, 0.75];

/// v16.1 seven collected arms (§3.3/§3.4/§3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Candidate {
    A16,
    C16,
    B16,
    M1S0,
    M1C,
    M1Damp,
    M1Cap,
}

impl Candidate {
    pub(crate) fn from_env(s: &str) -> Option<Self> {
        match s {
            "A16" | "A" | "A_prime" => Some(Self::A16),
            "C16" | "C" | "C_prime" => Some(Self::C16),
            "B16" | "B" | "B_prime" => Some(Self::B16),
            "M1_s0" | "M1-s0" | "M1S0" | "M1_s0_alone" => Some(Self::M1S0),
            "M1_C" | "M1-C" | "M1C" => Some(Self::M1C),
            "M1_damp" | "M1-damp" | "M1Damp" => Some(Self::M1Damp),
            "M1_cap" | "M1-cap" | "M1Cap" => Some(Self::M1Cap),
            _ => None,
        }
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::A16 => "A16",
            Self::C16 => "C16",
            Self::B16 => "B16",
            Self::M1S0 => "M1_s0",
            Self::M1C => "M1_C",
            Self::M1Damp => "M1_damp",
            Self::M1Cap => "M1_cap",
        }
    }

    pub(crate) fn all() -> [Candidate; 7] {
        [
            Self::A16,
            Self::C16,
            Self::B16,
            Self::M1S0,
            Self::M1C,
            Self::M1Damp,
            Self::M1Cap,
        ]
    }

    pub(crate) fn selectable(self) -> bool {
        matches!(self, Self::A16 | Self::C16)
    }

    /// B16 is the negative control and is never selectable.
    pub(crate) fn negative_control(self) -> bool {
        matches!(self, Self::B16)
    }

    /// All v16.1 candidates use precision=true (0.25 m arrive radius).
    pub(crate) fn precision(self) -> bool {
        true
    }

    pub(crate) fn entry_tol(self) -> f64 {
        0.25
    }

    /// The y target is always absolute `y_entry` in v16.1.
    pub(crate) fn y_lock(self) -> bool {
        true
    }

    pub(crate) fn align_mode(self) -> motion::V16AlignMode {
        match self {
            Self::M1C => motion::V16AlignMode::LegacyA2,
            _ => motion::V16AlignMode::M1,
        }
    }

    /// S1 carrier predictive share (0.12/0.88). M1-s0 is the 0.5/0.5 control.
    pub(crate) fn s1(self) -> bool {
        !matches!(self, Self::M1S0)
    }

    pub(crate) fn damp(self) -> bool {
        matches!(self, Self::M1Damp)
    }

    pub(crate) fn drive_cap(self) -> Option<f64> {
        match self {
            Self::M1Cap => Some(DRIVE_CARRIER_Y_CAP_M),
            _ => None,
        }
    }

    /// Frozen x-law: A16 = `rem`; C16 = `min(rem, 8.0)`; B16 = `min(rem, 2.5)`.
    pub(crate) fn target_x(self, p_x: f64, dir: f64, rem: f64) -> f64 {
        let step = match self {
            Self::C16 => rem.min(FAR_WAYPOINT_M),
            Self::B16 => rem.min(STEP_M),
            _ => rem,
        };
        (p_x + dir * step).clamp(0.0, PITCH_LENGTH_M)
    }

    /// M1-damp target selection: `y_entry + clamp(0.25*(y-y_entry), ±0.10)`.
    /// All other arms target absolute `y_entry`.
    pub(crate) fn target_y(self, current_y: f64, y_entry: f64) -> f64 {
        if self.damp() {
            y_entry + (0.25 * (current_y - y_entry)).clamp(-0.10, 0.10)
        } else {
            y_entry
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RunConfig {
    pub(crate) active: bool,
    pub(crate) candidate: Candidate,
    pub(crate) duration: f64,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig {
            active: false,
            candidate: Candidate::A16,
            duration: 5400.0,
        }
    }
}

thread_local! {
    static RUN: RefCell<RunConfig> = RefCell::new(RunConfig::default());
    static SUPPRESS_LEGACY_BEAT: std::cell::Cell<bool> = std::cell::Cell::new(false);
    static COLLECTOR: RefCell<Collector> = RefCell::new(Collector::default());
    static SUMMARIES: RefCell<Vec<SeedSummary>> = RefCell::new(Vec::new());
}

pub(super) fn active() -> bool {
    RUN.with(|r| r.borrow().active)
}

pub(super) fn suppress_legacy_window_beat() -> bool {
    SUPPRESS_LEGACY_BEAT.with(|s| s.get())
}

#[cfg(test)]
pub(super) fn set_suppress_legacy_window_beat_for_test(v: bool) {
    SUPPRESS_LEGACY_BEAT.with(|s| s.set(v));
}

pub(super) fn set_run(cfg: RunConfig) {
    RUN.with(|r| *r.borrow_mut() = cfg);
    SUMMARIES.with(|s| s.borrow_mut().clear());
    COLLECTOR.with(|c| *c.borrow_mut() = Collector::default());
    motion::s7b0c_s1_clear();
    motion::s7b0c_v16_clear();
    println!(
        "S7B0C_V16_ENGINE_ACTIVE candidate={} selectable={}",
        cfg.candidate.id(),
        cfg.candidate.selectable()
    );
}

pub(crate) fn take_summaries() -> Vec<SeedSummary> {
    SUMMARIES.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

// ===== record types =====

#[derive(Debug, Clone, Default)]
struct EntryRec {
    t: f64,
    by_distance: bool,
    by_ticks: bool,
    exhausted: bool,
    rng_before: u64,
    rng_after: u64,
    zero_rng_ok: bool,
    sc_before: u64,
    beats_before: u64,
    zero_before: u64,
    legacy_before: u64,
    shared_calls_delta: u64,
    beats_delta: u64,
    zeroings_delta: u64,
    legacy_emits_delta: u64,
}

#[derive(Debug, Clone, Default)]
struct WindowRec {
    t: f64,
    class: String,
    cleared: bool,
    rng_before_segment: u64,
    rng_after_segment: u64,
    zero_rng_ok: bool,
    shared_calls_delta: u64,
    beats_delta: u64,
    legacy_emits_delta: u64,
    min_margin: f64,
    min_swept: f64,
    projection_triggers: u64,
    constraint_infeasible_count: u64,
    endpoint_min_margin: f64,
    carrier_end_y: f64,
    segment_ran: bool,
    carrier_y_aggregate_m: f64,
    carrier_y_net_m: f64,
    carrier_share_0_12_count: u64,
    carrier_share_0_absorbed_count: u64,
    carrier_prediction_pairs: u64,
    pair_infeasible: bool,
    cap_violation: bool,
    fallback_0_5_count: u64,
    pairs: Vec<motion::S1PairRecord>,
    sc_before: u64,
    beats_before: u64,
    legacy_before: u64,
}

#[derive(Debug, Clone)]
struct DecisionRec {
    t: f64,
    decision_idx: u32,
    movement: bool,
    target_dist: f64,
    target_x: f64,
    target_y: f64,
    y_entry: f64,
    damp_offset_m: f64,
    damp_clipped: bool,
    carrier_share: f64,
    teammate_share: f64,
    start_x: f64,
    start_y: f64,
    v0x: f64,
    v0y: f64,
    heading_start: f64,
    heading_post: f64,
    rem: f64,
    dir: f64,
    align_active: bool,
    align_threshold: f64,
    align_hysteresis: f64,
    phase: String,
    phase_a_substeps: u32,
    phase_b_substeps: u32,
    phase_c_substeps: u32,
    heading_changes: u32,
    align_only: bool,
    align_transitions: u32,
    turn_phase_speed_max: f64,
    time_to_align_s: f64,
    v_des: f64,
    speed_start: f64,
    theta_err: f64,
    cap_start: bool,
    cap_reached: bool,
    rng_before: u64,
    rng_after: u64,
    zero_rng_ok: bool,
    has_end: bool,
    end_x: f64,
    end_y: f64,
    raw_actual_end_y: f64,
    reported_y: f64,
    v1x: f64,
    v1y: f64,
    speed_end: f64,
    actual_dx: f64,
    planned_dx: f64,
    planned_end_x: f64,
    planned_end_y: f64,
    pre_projection_x: f64,
    pre_projection_y: f64,
    post_projection_x: f64,
    post_projection_y: f64,
    kin_dy: f64,
    sep_push_y: f64,
    sep_push_y_total: f64,
    sep_push_y_pre_exemption: f64,
    r1_total: f64,
    offset_i: f64,
    c_track: f64,
    c_turn_recorded: f64,
    v_cap: f64,
    k_i: f64,
    kin_pass: bool,
    joint_pass: bool,
    carrier_y_aggregate_m: f64,
    carrier_y_net_m: f64,
    carrier_y_requested_m: f64,
    carrier_y_capped_m: f64,
    carrier_y_residual_m: f64,
    carrier_y_layer_m: f64,
    teammate_y_layer_m: f64,
    other_player_y_m: f64,
    max_abs_y_substep: f64,
    sep_dx_internal: f64,
    sep_dx_internal_recorded: bool,
    sep_dx_endpoint: f64,
    projection_triggers: u64,
    projection_epsilon_count: u64,
    constraint_infeasible_count: u64,
    min_separation_margin_m: f64,
    k_rev_used: bool,
    entry_by_distance: bool,
    entry_by_ticks: bool,
    min_swept_separation_m: f64,
    min_swept_substep_m: f64,
    endpoint_min_margin_m: f64,
    swept_carrier_delta_y: f64,
    predictive_pairs: u64,
    carrier_prediction_pairs: u64,
    carrier_share_0_12_count: u64,
    carrier_share_0_absorbed_count: u64,
    fallback_0_5_count: u64,
    pair_infeasible: bool,
    pair_infeasible_actual: bool,
    pair_infeasible_predicted: bool,
    cap_violation: bool,
    missing_nominal: bool,
    reported_y_mismatch: bool,
    coordinate_restore_detected: bool,
    pair_rows: u64,
    pair_decision_rows: u64,
    unique_pairs: u64,
    actual_hard: u64,
    predicted_hard: u64,
    future_predicted: u64,
    t_raw: f64,
    h_pair: f64,
    drive_carrier_y_aggregate_m: f64,
    drive_cap_clipped: bool,
    drive_carrier_y_remaining_m: f64,
    drive_cap_reroute_count: u64,
    ref_beat_y: f64,
    shared_calls_delta: u64,
    beats_delta: u64,
    entry_zeroings_delta: u64,
    legacy_emits_delta: u64,
    sc_before: u64,
    beats_before: u64,
    zero_before: u64,
    legacy_before: u64,
    pairs: Vec<motion::S1PairRecord>,
}

impl Default for DecisionRec {
    fn default() -> Self {
        DecisionRec {
            t: 0.0,
            decision_idx: 0,
            movement: false,
            target_dist: 0.0,
            target_x: f64::NAN,
            target_y: f64::NAN,
            y_entry: f64::NAN,
            damp_offset_m: 0.0,
            damp_clipped: false,
            carrier_share: 0.5,
            teammate_share: 0.5,
            start_x: f64::NAN,
            start_y: f64::NAN,
            v0x: 0.0,
            v0y: 0.0,
            heading_start: 0.0,
            heading_post: f64::NAN,
            rem: 0.0,
            dir: 1.0,
            align_active: false,
            align_threshold: f64::NAN,
            align_hysteresis: ALIGN_HYST,
            phase: String::new(),
            phase_a_substeps: 0,
            phase_b_substeps: 0,
            phase_c_substeps: 0,
            heading_changes: 0,
            align_only: false,
            align_transitions: 0,
            turn_phase_speed_max: 0.0,
            time_to_align_s: f64::NAN,
            v_des: f64::NAN,
            speed_start: f64::NAN,
            theta_err: f64::NAN,
            cap_start: false,
            cap_reached: false,
            rng_before: 0,
            rng_after: 0,
            zero_rng_ok: true,
            has_end: false,
            end_x: f64::NAN,
            end_y: f64::NAN,
            raw_actual_end_y: f64::NAN,
            reported_y: f64::NAN,
            v1x: f64::NAN,
            v1y: f64::NAN,
            speed_end: f64::NAN,
            actual_dx: f64::NAN,
            planned_dx: f64::NAN,
            planned_end_x: f64::NAN,
            planned_end_y: f64::NAN,
            pre_projection_x: f64::NAN,
            pre_projection_y: f64::NAN,
            post_projection_x: f64::NAN,
            post_projection_y: f64::NAN,
            kin_dy: f64::NAN,
            sep_push_y: f64::NAN,
            sep_push_y_total: f64::NAN,
            sep_push_y_pre_exemption: f64::NAN,
            r1_total: f64::NAN,
            offset_i: f64::NAN,
            c_track: f64::NAN,
            c_turn_recorded: 0.0,
            v_cap: f64::NAN,
            k_i: f64::NAN,
            kin_pass: false,
            joint_pass: false,
            carrier_y_aggregate_m: 0.0,
            carrier_y_net_m: 0.0,
            carrier_y_requested_m: 0.0,
            carrier_y_capped_m: 0.0,
            carrier_y_residual_m: 0.0,
            carrier_y_layer_m: 0.0,
            teammate_y_layer_m: 0.0,
            other_player_y_m: 0.0,
            max_abs_y_substep: 0.0,
            sep_dx_internal: f64::NAN,
            sep_dx_internal_recorded: false,
            sep_dx_endpoint: f64::NAN,
            projection_triggers: 0,
            projection_epsilon_count: 0,
            constraint_infeasible_count: 0,
            min_separation_margin_m: 0.0,
            k_rev_used: false,
            entry_by_distance: false,
            entry_by_ticks: false,
            min_swept_separation_m: 0.0,
            min_swept_substep_m: 0.0,
            endpoint_min_margin_m: 0.0,
            swept_carrier_delta_y: 0.0,
            predictive_pairs: 0,
            carrier_prediction_pairs: 0,
            carrier_share_0_12_count: 0,
            carrier_share_0_absorbed_count: 0,
            fallback_0_5_count: 0,
            pair_infeasible: false,
            pair_infeasible_actual: false,
            pair_infeasible_predicted: false,
            cap_violation: false,
            missing_nominal: false,
            reported_y_mismatch: false,
            coordinate_restore_detected: false,
            pair_rows: 0,
            pair_decision_rows: 0,
            unique_pairs: 0,
            actual_hard: 0,
            predicted_hard: 0,
            future_predicted: 0,
            t_raw: f64::NAN,
            h_pair: f64::NAN,
            drive_carrier_y_aggregate_m: 0.0,
            drive_cap_clipped: false,
            drive_carrier_y_remaining_m: f64::NAN,
            drive_cap_reroute_count: 0,
            ref_beat_y: f64::NAN,
            shared_calls_delta: 0,
            beats_delta: 0,
            entry_zeroings_delta: 0,
            legacy_emits_delta: 0,
            sc_before: 0,
            beats_before: 0,
            zero_before: 0,
            legacy_before: 0,
            pairs: Vec::new(),
        }
    }
}

/// Carrier-only no-separation reference: per-beat `ref_beat_y` at the same 0.5 s
/// emitted beats with the M1 align/y_entry flags (§4.1/§5.5).
#[derive(Debug, Clone, Default)]
pub(crate) struct RefDrive {
    pub entry_index: u32,
    pub entry_dist: f64,
    pub entry_ticks_left: u32,
    pub exhausted: bool,
    pub end_y: f64,
    pub beat_y: Vec<f64>,
    pub m1_flags: bool,
}

#[derive(Debug, Clone)]
struct DriveRec {
    seed: u64,
    candidate: Candidate,
    origin: String,
    t_start: f64,
    y_entry: f64,
    target_dist: f64,
    start_motion: MotionState,
    dir: f64,
    reference: RefDrive,
    decisions: Vec<DecisionRec>,
    entry_recs: Vec<EntryRec>,
    window_recs: Vec<WindowRec>,
    pairs: Vec<motion::S1PairRecord>,
    complete: bool,
    entry: bool,
    exhausted: bool,
    entry_decision_index: u32,
    entry_dist: f64,
    entry_u: f64,
    entry_by_distance: bool,
    entry_by_ticks: bool,
}

impl Default for DriveRec {
    fn default() -> Self {
        DriveRec {
            seed: 0,
            candidate: Candidate::A16,
            origin: String::new(),
            t_start: 0.0,
            y_entry: 0.0,
            target_dist: 0.0,
            start_motion: MotionState {
                pos_m: (0.0, 0.0),
                vel_mps: (0.0, 0.0),
                heading: 0.0,
                mode: MotionMode::Hold,
            },
            dir: 1.0,
            reference: RefDrive::default(),
            decisions: Vec::new(),
            entry_recs: Vec::new(),
            window_recs: Vec::new(),
            pairs: Vec::new(),
            complete: false,
            entry: false,
            exhausted: false,
            entry_decision_index: 0,
            entry_dist: f64::NAN,
            entry_u: 0.0,
            entry_by_distance: false,
            entry_by_ticks: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Collector {
    seed: u64,
    cfg: RunConfig,
    current: Option<DriveRec>,
    drives: Vec<DriveRec>,
    windows: Vec<WindowRec>,
    orphan_decisions: u64,
    boundary_crossings: u64,
    zero_rng_checks: u64,
    zero_rng_violations: u64,
    call_site_violations: u64,
}

// ===== gate helpers =====

/// v16.1 §4.2 K_i: `|offset| + |v0y|*v/(2*A_BRAKE) + C_TRACK + C_DISC + C_TURN`.
/// `v_cap` uses the downfield `rem` and the candidate speed cap (Hold = 5.0).
pub(crate) fn v_cap(rem: f64, speed_cap: f64) -> f64 {
    (2.0 * motion::A_BRAKE * rem.max(0.0))
        .sqrt()
        .min(speed_cap)
        .min(motion::V_MAX)
}

pub(crate) fn c_track(rem: f64, speed_cap: f64) -> f64 {
    v_cap(rem, speed_cap) * DECISION_DT * ALIGN_THRESH.sin()
}

pub(crate) fn k_i_v16(offset_i: f64, v0y_i: f64, v_i: f64, rem_i: f64, speed_cap: f64) -> f64 {
    offset_i.abs()
        + v0y_i.abs() * v_i / (2.0 * motion::A_BRAKE)
        + c_track(rem_i, speed_cap)
        + C_DISC
        + C_TURN
        + KIN_EPS
}

/// Joint bound uses the carrier-attributable aggregate, never total `sep_push_y`.
pub(crate) fn joint_bound(kin_dy: f64, carrier_y_aggregate_m: f64, k_i: f64) -> bool {
    kin_dy.abs() + carrier_y_aggregate_m.abs() <= k_i + CARRIER_Y_CAP_M + KIN_EPS
}

/// G3 population: exact 1-based entry/exhaustion predicate (§4.5).
/// `movement_idx0` is 0-based among movement decisions; `entry_decision_index` is
/// 1-based (#movement+1). Exhausted drives additionally exclude the last movement
/// decision (`decision_idx == entry_decision_index - 1`).
pub(crate) fn g3_eligible(
    movement_idx0: usize,
    decision_idx: u32,
    rem: f64,
    _cap_reached: bool,
    first_cap_idx: Option<u32>,
    u0: f64,
    exhausted: bool,
    entry_decision_index: u32,
) -> bool {
    if movement_idx0 == 0 {
        return false;
    }
    if !rem.is_finite() || rem <= G3_BAND + 1e-12 {
        return false;
    }
    if let Some(fc) = first_cap_idx {
        if decision_idx <= fc {
            return false;
        }
    }
    if u0.abs() > CARRIER_SPEED_MS + CAP_EPS {
        return false;
    }
    if exhausted && decision_idx == entry_decision_index.saturating_sub(1) {
        return false;
    }
    true
}

pub(crate) fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let k = (sorted.len() as f64 - 1.0) * p;
    let lo = k.floor() as usize;
    let hi = k.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        sorted[lo] + (sorted[hi] - sorted[lo]) * (k - lo as f64)
    }
}

pub(crate) fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    percentile(&s, 0.5)
}

pub(crate) fn p10(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    percentile(&s, 0.10)
}

pub(crate) fn p99(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    percentile(&s, 0.99)
}

/// G3 pooled gate (§4.5). Median band is a STOP, not report-only.
pub(crate) fn g3_pooled_pass(ratios: &[f64]) -> bool {
    if ratios.len() < 10 {
        return false;
    }
    let med = median(ratios);
    med >= G3_MEDIAN_LO
        && med <= G3_MEDIAN_HI
        && p10(ratios) >= G3_P10_MIN
        && p99(ratios) <= G3_P99_MAX
}

/// B16 must FAIL the band in the expected direction (median<0.95 or p10<0.90).
pub(crate) fn b16_direction_fail(ratios: &[f64]) -> bool {
    if ratios.len() < 10 {
        return false; // n<10 is inconclusive, handled as a separate STOP.
    }
    median(ratios) < G3_MEDIAN_LO || p10(ratios) < G3_P10_MIN
}

// ===== shared small helpers =====

fn dir_of(st: &MatchState) -> f64 {
    if st.possession == 0 {
        1.0
    } else {
        -1.0
    }
}

fn speed_of(m: &MotionState) -> f64 {
    (m.vel_mps.0 * m.vel_mps.0 + m.vel_mps.1 * m.vel_mps.1).sqrt()
}

fn sign_f64(v: f64) -> f64 {
    if v > 1e-12 {
        1.0
    } else if v < -1e-12 {
        -1.0
    } else {
        0.0
    }
}

/// Probe-side §4.6 remainder-sign evidence for decision and window pair records.
fn pair_sign_failure(p: &motion::S1PairRecord) -> bool {
    let raw_req_y = p.pre_share_vec_m.1;
    if raw_req_y.abs() <= 1e-9 {
        return false;
    }
    let want = -sign_f64(raw_req_y);
    if p.cap_clipped && sign_f64(p.teammate_y_remainder_sign) != want {
        return true;
    }
    if p.clip_remainder_present && sign_f64(p.clip_remainder_sign) != want {
        return true;
    }
    false
}

pub(crate) fn wrap_angle(mut a: f64) -> f64 {
    while a > std::f64::consts::PI {
        a -= 2.0 * std::f64::consts::PI;
    }
    while a < -std::f64::consts::PI {
        a += 2.0 * std::f64::consts::PI;
    }
    a
}

pub(crate) fn goal_x_for(dir: f64) -> f64 {
    if dir > 0.0 {
        PITCH_LENGTH_M
    } else {
        0.0
    }
}

fn set_static_carrier_target(st: &mut MatchState, carrier: i32, pos_m: (f64, f64)) {
    st.targets[carrier as usize] = Some(Target { pos_m });
    st.target_action[carrier as usize] = ActionKind::Run;
    st.target_mode[carrier as usize] = MotionMode::Hold;
}

fn y_entry_of(st: &MatchState) -> f64 {
    COLLECTOR.with(|c| {
        c.borrow()
            .current
            .as_ref()
            .map(|d| d.y_entry)
            .unwrap_or(st.motion[st.carrier as usize].pos_m.1)
    })
}

// ===== hooks =====

pub(super) fn on_match_start(seed: u64, st: &mut MatchState) {
    let cfg = RUN.with(|r| *r.borrow());
    COLLECTOR.with(|c| {
        *c.borrow_mut() = Collector {
            seed,
            cfg,
            ..Collector::default()
        };
    });
    if cfg.active {
        st.shot_setup_mode = crate::ShotSetupMode::Probe;
        st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
        st.shot_setup_probe_swept_light = false;
        st.shot_setup_probe_mutation = motion::SweptLightMutation::None;
    }
}

/// Drive creation hook (called at every production `start_shot_setup` site). Captures
/// `y_entry` once after entry-zeroing and freezes the full-drive carrier-only
/// per-beat reference with the M1 align/y_entry flags.
pub(super) fn on_drive_start(
    st: &MatchState,
    t: f64,
    target_dist: f64,
    already_in_range: bool,
    origin: &str,
) {
    if !active() {
        return;
    }
    let carrier = st.carrier;
    if carrier < 0 || carrier as usize >= 22 || st.sent_off[carrier as usize] {
        return;
    }
    let cfg = RUN.with(|r| *r.borrow());
    let m = st.motion[carrier as usize];
    let dir = dir_of(st);
    let y_entry = m.pos_m.1;
    let reference = reference_drive(&m, target_dist, cfg.candidate, dir, y_entry);
    motion::s7b0c_s1_set_drive_cap(cfg.candidate.drive_cap(), true);
    COLLECTOR.with(|cell| {
        let mut c = cell.borrow_mut();
        finish_drive(&mut c, false);
        let seed = c.seed;
        c.current = Some(DriveRec {
            seed,
            candidate: cfg.candidate,
            origin: origin.to_string(),
            t_start: t,
            y_entry,
            target_dist,
            start_motion: m,
            dir,
            reference,
            entry: already_in_range,
            ..DriveRec::default()
        });
    });
}

pub(super) fn on_shot_setup_decision(
    st: &mut MatchState,
    rng: &mut SeededRng,
    events: &mut Vec<crate::Event>,
    t: f64,
    obs: &mut crate::observation::BehaviorObservationRecorder,
) {
    if !active() {
        return;
    }
    let carrier = st.carrier;
    if carrier < 0 || carrier as usize >= 22 || st.sent_off[carrier as usize] {
        return;
    }
    let cfg = RUN.with(|r| *r.borrow());
    let Some(setup) = st.shot_setup.as_ref() else {
        return;
    };
    let target_dist = setup.target_dist;
    let ticks_left = setup.drive_ticks_left;
    let in_window = setup.in_window;
    let entry_pending = st.shot_setup_probe_entry_pending;
    let dist = crate::dist_to_goal_m(st, carrier);
    let m = st.motion[carrier as usize];
    let dir = dir_of(st);
    let rng_before = crate::rng_state_of(rng);
    let sc_before = st.motion_probe.s7b_shot_setup_shared_calls;
    let beats_before = st.motion_probe.s7b_shot_setup_beats;
    let zero_before = st.motion_probe.s7b_shot_setup_entry_zeroings;
    let legacy_before = st.motion_probe.s7b_shot_setup_legacy_emits;

    if entry_pending {
        if !in_window {
            crate::enter_shot_window(st, dist);
        }
        set_static_carrier_target(st, carrier, m.pos_m);
        st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            if let Some(d) = c.current.as_mut() {
                d.entry = true;
                d.entry_decision_index =
                    d.decisions.iter().filter(|x| x.movement).count() as u32 + 1;
                d.entry_dist = dist;
                d.entry_u = dir * m.vel_mps.0;
                d.entry_by_distance = dist <= target_dist + cfg.candidate.entry_tol() + ENTRY_EPS;
                d.entry_by_ticks = false;
                d.entry_recs.push(EntryRec {
                    t,
                    by_distance: d.entry_by_distance,
                    by_ticks: false,
                    exhausted: false,
                    rng_before,
                    sc_before,
                    beats_before,
                    zero_before,
                    legacy_before,
                    ..EntryRec::default()
                });
            } else {
                c.orphan_decisions += 1;
            }
        });
        return;
    }

    if in_window {
        set_static_carrier_target(st, carrier, m.pos_m);
        st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
        let events_before = events.len();
        SUPPRESS_LEGACY_BEAT.with(|s| s.set(true));
        crate::shot_window_plan(st, rng, events, t, obs);
        SUPPRESS_LEGACY_BEAT.with(|s| s.set(false));
        let rng_after_hazard = crate::rng_state_of(rng);
        let cleared = st.shot_setup.is_none();
        let new_events = &events[events_before..];
        let shot_event = new_events.iter().any(|e| e.type_ == crate::EventType::Shot);
        let tackle_event = new_events
            .iter()
            .any(|e| e.type_ == crate::EventType::Tackle);
        let foul_event = new_events.iter().any(|e| e.type_ == crate::EventType::Foul);
        let class = if shot_event {
            "shot"
        } else if tackle_event {
            "tackle"
        } else if foul_event {
            "foul"
        } else if cleared {
            "expiry"
        } else {
            "hold"
        };
        let window = WindowRec {
            t,
            class: class.to_string(),
            cleared,
            rng_before_segment: rng_after_hazard,
            rng_after_segment: rng_after_hazard,
            zero_rng_ok: rng_before == rng_after_hazard,
            sc_before,
            beats_before,
            legacy_before,
            ..WindowRec::default()
        };
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            if let Some(d) = c.current.as_mut() {
                d.window_recs.push(window.clone());
            }
            c.windows.push(window);
            if cleared {
                finish_drive(&mut c, true);
            }
        });
        return;
    }

    // Drive phase: distance predicate first; ticks only when the predicate is false.
    if dist <= target_dist + cfg.candidate.entry_tol() + ENTRY_EPS || ticks_left == 0 {
        let by_distance = dist <= target_dist + cfg.candidate.entry_tol() + ENTRY_EPS;
        let by_ticks = !by_distance && ticks_left == 0;
        crate::enter_shot_window(st, dist);
        st.shot_setup_probe_entry_pending = true;
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            if let Some(d) = c.current.as_mut() {
                d.entry = true;
                d.exhausted = by_ticks;
                d.entry_decision_index =
                    d.decisions.iter().filter(|x| x.movement).count() as u32 + 1;
                d.entry_dist = dist;
                d.entry_u = dir * m.vel_mps.0;
                d.entry_by_distance = by_distance;
                d.entry_by_ticks = by_ticks;
                d.entry_recs.push(EntryRec {
                    t,
                    by_distance,
                    by_ticks,
                    exhausted: by_ticks,
                    rng_before,
                    sc_before,
                    beats_before,
                    zero_before,
                    legacy_before,
                    ..EntryRec::default()
                });
            } else {
                c.orphan_decisions += 1;
            }
        });
        return;
    }

    // Drive movement decision.
    let rem = (dist - target_dist).max(0.0);
    let pre_norm = motion::metric::m_to_norm((m.pos_m.0 + dir * rem.min(STEP_M), m.pos_m.1));
    let restore_ok = plan_targets_with_ball_restore(st, rng, t, carrier, pre_norm);
    let target_x = cfg.candidate.target_x(m.pos_m.0, dir, rem);
    let y_entry = y_entry_of(st);
    let raw_damp = if cfg.candidate.damp() {
        0.25 * (m.pos_m.1 - y_entry)
    } else {
        0.0
    };
    let damp_offset_m = raw_damp.clamp(-0.10, 0.10);
    let damp_clipped = (raw_damp - damp_offset_m).abs() > 1e-12;
    let target_y = if cfg.candidate.damp() {
        y_entry + damp_offset_m
    } else {
        cfg.candidate.target_y(m.pos_m.1, y_entry)
    };
    st.targets[carrier as usize] = Some(Target {
        pos_m: (target_x, target_y),
    });
    st.target_action[carrier as usize] = ActionKind::Run;
    st.target_mode[carrier as usize] = MotionMode::Hold;
    st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
    if let Some(s) = st.shot_setup.as_mut() {
        s.drive_ticks_left = s.drive_ticks_left.saturating_sub(1);
    }
    let heading_err = wrap_angle((target_y - m.pos_m.1).atan2(target_x - m.pos_m.0) - m.heading);
    let align_active =
        cfg.candidate.align_mode() == motion::V16AlignMode::M1 && heading_err.abs() > ALIGN_THRESH;
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        if c.current.is_none() {
            c.orphan_decisions += 1;
            return;
        }
        let crossed = c
            .current
            .as_ref()
            .map(|d| !d.decisions.is_empty() && t + 1e-9 < d.decisions.last().unwrap().t)
            .unwrap_or(false);
        if crossed {
            c.boundary_crossings += 1;
        }
        let d = c.current.as_mut().unwrap();
        let idx = d.decisions.len() as u32 + 1;
        d.decisions.push(DecisionRec {
            t,
            decision_idx: idx,
            movement: true,
            target_dist,
            target_x,
            target_y,
            y_entry: d.y_entry,
            damp_offset_m,
            damp_clipped,
            start_x: m.pos_m.0,
            start_y: m.pos_m.1,
            v0x: m.vel_mps.0,
            v0y: m.vel_mps.1,
            heading_start: m.heading,
            rem,
            dir,
            align_active,
            cap_start: speed_of(&m) >= CARRIER_SPEED_MS - CAP_EPS,
            coordinate_restore_detected: !restore_ok,
            rng_before,
            sc_before,
            beats_before,
            zero_before,
            legacy_before,
            ..DecisionRec::default()
        });
    });
}

fn plan_targets_with_ball_restore(
    st: &mut MatchState,
    rng: &mut SeededRng,
    t: f64,
    carrier: i32,
    pre_norm: (f64, f64),
) -> bool {
    let saved = (st.ball_pos, st.ball_m, st.ball_motion);
    crate::set_ball_pos_norm(st, pre_norm);
    let _ = crate::plan_mover_targets(st, rng, t, &[carrier]);
    let ok = st.ball_pos == saved.0 && st.ball_m == saved.1 && st.ball_motion == saved.2;
    st.ball_pos = saved.0;
    st.ball_m = saved.1;
    st.ball_motion = saved.2;
    ok
}

pub(super) fn on_segment_start(st: &MatchState, phase: crate::ShotSetupSegmentPhase, _dt: f64) {
    if !active() {
        return;
    }
    let cfg = RUN.with(|r| *r.borrow());
    let carrier = st.carrier;
    motion::s7b0c_align_set(-1, None);
    if carrier < 0 || carrier as usize >= 22 {
        motion::s7b0c_s1_clear();
        motion::s7b0c_v16_clear();
        return;
    }
    let entry = matches!(phase, crate::ShotSetupSegmentPhase::Entry { .. });
    let s1_active = cfg.candidate.s1() && !entry;
    let share = if s1_active { CARRIER_SHARE } else { 0.5 };
    motion::s7b0c_s1_configure(
        s1_active,
        carrier,
        share,
        CARRIER_Y_CAP_STEP_M,
        CARRIER_Y_CAP_M,
        None,
    );
    motion::s7b0c_s1_set_drive_cap(cfg.candidate.drive_cap(), false);
    motion::s7b0c_v16_configure(
        true,
        carrier,
        cfg.candidate.align_mode(),
        ALIGN_THRESH,
        true,
    );
}

pub(super) fn on_segment_done(
    st: &MatchState,
    phase: crate::ShotSetupSegmentPhase,
    dt: f64,
    rng_after: u64,
) {
    if !active() {
        return;
    }
    let s1 = motion::s7b0c_s1_take_decision_state();
    let stats = motion::s7b0c_v16_take_stats();
    let drive_snapshot = motion::s7b0c_s1_drive_snapshot();
    motion::s7b0c_s1_clear();
    motion::s7b0c_v16_clear();
    let Some(rep) = st.motion_probe.s7b_last_shot_setup_report.as_ref() else {
        return;
    };
    let mp = &st.motion_probe;
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        match phase {
            crate::ShotSetupSegmentPhase::Drive => {
                let carrier = st.carrier;
                if carrier < 0 || carrier as usize >= 22 {
                    c.orphan_decisions += 1;
                    return;
                }
                if c.current.is_none() {
                    c.orphan_decisions += 1;
                    return;
                }
                let (zero_ok, call_violation, ran) = {
                    let d = c.current.as_mut().unwrap();
                    let Some(dec) = d.decisions.last_mut() else {
                        return;
                    };
                    if !dec.movement || dec.has_end {
                        return;
                    }
                    fill_decision_end(
                        d.dir,
                        d.y_entry,
                        &d.reference,
                        dec,
                        st,
                        rep,
                        mp,
                        dt,
                        rng_after,
                        &s1,
                        &stats,
                        drive_snapshot,
                    );
                    (
                        dec.zero_rng_ok,
                        dec.shared_calls_delta != 1
                            || dec.beats_delta != 1
                            || dec.entry_zeroings_delta != 0
                            || dec.legacy_emits_delta != 0,
                        true,
                    )
                };
                if ran {
                    c.zero_rng_checks += 1;
                    if !zero_ok {
                        c.zero_rng_violations += 1;
                    }
                    if call_violation {
                        c.call_site_violations += 1;
                    }
                }
            }
            crate::ShotSetupSegmentPhase::Entry { .. } => {
                if c.current.is_none() {
                    c.orphan_decisions += 1;
                    return;
                }
                let (zero_ok, call_violation) = {
                    let d = c.current.as_mut().unwrap();
                    let Some(chk) = d.entry_recs.last_mut() else {
                        return;
                    };
                    chk.rng_after = rng_after;
                    chk.zero_rng_ok = chk.rng_before == rng_after;
                    chk.zeroings_delta = mp
                        .s7b_shot_setup_entry_zeroings
                        .saturating_sub(chk.zero_before);
                    chk.shared_calls_delta =
                        mp.s7b_shot_setup_shared_calls.saturating_sub(chk.sc_before);
                    chk.beats_delta = mp.s7b_shot_setup_beats.saturating_sub(chk.beats_before);
                    chk.legacy_emits_delta = mp
                        .s7b_shot_setup_legacy_emits
                        .saturating_sub(chk.legacy_before);
                    (
                        chk.zero_rng_ok,
                        chk.shared_calls_delta != 1
                            || chk.beats_delta != 1
                            || chk.zeroings_delta != 1
                            || chk.legacy_emits_delta != 0,
                    )
                };
                c.zero_rng_checks += 1;
                if !zero_ok {
                    c.zero_rng_violations += 1;
                }
                if call_violation {
                    c.call_site_violations += 1;
                }
            }
            crate::ShotSetupSegmentPhase::Window => {
                let Some(mut w) = c.windows.pop() else {
                    return;
                };
                let carrier = st.carrier;
                w.rng_after_segment = rng_after;
                w.zero_rng_ok = w.rng_before_segment == rng_after;
                w.min_margin = rep.min_separation_margin_m;
                w.min_swept = rep.min_swept_separation_m;
                w.segment_ran = true;
                w.projection_triggers = rep.projection_triggers;
                w.constraint_infeasible_count = rep.constraint_infeasible_count;
                w.endpoint_min_margin = rep.endpoint_min_separation_margin_m;
                w.carrier_end_y = if carrier >= 0 && (carrier as usize) < 22 {
                    st.motion[carrier as usize].pos_m.1
                } else {
                    f64::NAN
                };
                w.carrier_y_aggregate_m = s1.aggregate_m;
                w.carrier_y_net_m = s1.substep_net_m.iter().sum();
                w.carrier_prediction_pairs = s1.records.len() as u64;
                w.carrier_share_0_12_count = s1
                    .records
                    .iter()
                    .filter(|p| {
                        (p.carrier_share - CARRIER_SHARE).abs() < 1e-12
                            && p.carrier_delta_m.1.abs() > 1e-12
                    })
                    .count() as u64;
                w.carrier_share_0_absorbed_count = s1
                    .records
                    .iter()
                    .filter(|p| {
                        p.carrier_share.abs() < 1e-12
                            && p.pair_post_m >= SAME_TEAM_MIN_DIST_M - 1e-9
                    })
                    .count() as u64;
                w.pair_infeasible =
                    s1.pair_infeasible || s1.records.iter().any(|p| p.pair_infeasible);
                w.cap_violation = s1.cap_violation;
                w.fallback_0_5_count = u64::from(s1.fallback_0_5_observed);
                w.pairs = s1.records.clone();
                w.shared_calls_delta = mp.s7b_shot_setup_shared_calls.saturating_sub(w.sc_before);
                w.beats_delta = mp.s7b_shot_setup_beats.saturating_sub(w.beats_before);
                w.legacy_emits_delta = mp
                    .s7b_shot_setup_legacy_emits
                    .saturating_sub(w.legacy_before);
                c.zero_rng_checks += 1;
                if !w.zero_rng_ok {
                    c.zero_rng_violations += 1;
                }
                if w.shared_calls_delta != 1 || w.beats_delta != 1 || w.legacy_emits_delta != 0 {
                    c.call_site_violations += 1;
                }
                if let Some(d) = c.current.as_mut() {
                    if let Some(last) = d.window_recs.last_mut() {
                        *last = w;
                    }
                }
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn fill_decision_end(
    dir: f64,
    y_entry: f64,
    reference: &RefDrive,
    dec: &mut DecisionRec,
    st: &MatchState,
    rep: &motion::IntegrationReport,
    mp: &crate::MotionProbe,
    dt: f64,
    rng_after: u64,
    s1: &motion::S1DecisionState,
    stats: &motion::V16DecisionStats,
    drive_snapshot: (f64, f64, bool, u64),
) {
    let carrier = st.carrier as usize;
    let m = st.motion[carrier];
    dec.has_end = true;
    dec.rng_after = rng_after;
    dec.zero_rng_ok = dec.rng_before == rng_after;
    dec.end_x = m.pos_m.0;
    dec.end_y = m.pos_m.1;
    dec.raw_actual_end_y = m.pos_m.1;
    dec.reported_y = st.pos_m[carrier].1;
    dec.reported_y_mismatch = (dec.reported_y - dec.raw_actual_end_y).abs() > 1e-12;
    dec.v1x = m.vel_mps.0;
    dec.v1y = m.vel_mps.1;
    dec.heading_post = m.heading;
    dec.actual_dx = dir * (dec.end_x - dec.start_x);
    dec.speed_end = speed_of(&m);
    dec.cap_reached = dec.speed_end >= CARRIER_SPEED_MS - CAP_EPS;
    dec.sep_dx_internal_recorded = rep.sep_dx_internal_recorded();
    dec.sep_dx_internal = if dec.sep_dx_internal_recorded {
        rep.sep_dx_internal()
    } else {
        f64::NAN
    };
    dec.sep_dx_endpoint = if dec.sep_dx_internal_recorded {
        rep.sep_dx_endpoint()
    } else {
        f64::NAN
    };
    dec.projection_triggers = rep.projection_triggers;
    dec.constraint_infeasible_count = rep.constraint_infeasible_count;
    dec.min_separation_margin_m = rep.min_separation_margin_m;
    dec.k_rev_used = false;
    dec.min_swept_separation_m = rep.min_swept_separation();
    dec.min_swept_substep_m = rep.min_swept_substep_m;
    dec.endpoint_min_margin_m = rep.endpoint_min_separation_margin_m;
    dec.swept_carrier_delta_y = rep.swept_carrier_applied_delta.map(|v| v.1).unwrap_or(0.0);
    if let Some(p) = mp.s7b0c_planned_end {
        dec.planned_end_x = p.0;
        dec.planned_end_y = p.1;
        dec.planned_dx = dir * (p.0 - dec.start_x);
    } else {
        dec.missing_nominal = true;
        dec.planned_end_x = f64::NAN;
        dec.planned_end_y = f64::NAN;
        dec.planned_dx = f64::NAN;
    }
    if let Some(p) = rep.pre_projection_end() {
        dec.pre_projection_x = p.0;
        dec.pre_projection_y = p.1;
    }
    if let Some(p) = rep.post_projection_end() {
        dec.post_projection_x = p.0;
        dec.post_projection_y = p.1;
    }
    dec.align_threshold = ALIGN_THRESH;
    dec.align_hysteresis = ALIGN_HYST;
    dec.phase = match stats.phase_first {
        1 => "A",
        2 => "B",
        3 => "C",
        _ => "",
    }
    .to_string();
    dec.align_active = stats.align_active;
    dec.phase_a_substeps = stats.phase_a_substeps;
    dec.phase_b_substeps = stats.phase_b_substeps;
    dec.phase_c_substeps = stats.phase_c_substeps;
    dec.heading_changes = stats.heading_changes;
    dec.align_only = stats.align_active && stats.phase_c_substeps == 0;
    dec.align_transitions = stats.align_transitions;
    dec.turn_phase_speed_max = stats.turn_phase_speed_max;
    dec.time_to_align_s = stats.time_to_align_s;
    dec.v_des = stats.v_des_first;
    dec.speed_start = stats.speed_start;
    dec.theta_err = stats.theta_err_first;
    let post_y = rep.post_projection_end().map(|p| p.1);
    dec.kin_dy = dec.planned_end_y - dec.start_y;
    dec.sep_push_y = dec.raw_actual_end_y - dec.planned_end_y;
    dec.sep_push_y_total = dec.sep_push_y;
    dec.r1_total = dec.raw_actual_end_y - dec.start_y;
    dec.sep_push_y_pre_exemption = match post_y {
        Some(y) => y - dec.planned_end_y,
        None => f64::NAN,
    };
    dec.offset_i = dec.start_y - y_entry;
    dec.v_cap = v_cap(dec.rem, MotionMode::Hold.speed_cap());
    dec.c_track = c_track(dec.rem, MotionMode::Hold.speed_cap());
    dec.c_turn_recorded =
        if RUN.with(|r| r.borrow().candidate) == Candidate::M1C && stats.heading_changes > 0 {
            D_TURN
        } else {
            0.0
        };
    let v_i = (dec.v0x * dec.v0x + dec.v0y * dec.v0y).sqrt();
    dec.k_i = k_i_v16(
        dec.offset_i,
        dec.v0y,
        v_i,
        dec.rem,
        MotionMode::Hold.speed_cap(),
    );
    dec.kin_pass = dec.kin_dy.abs() <= dec.k_i;
    dec.carrier_y_aggregate_m = s1.aggregate_m;
    dec.carrier_y_net_m = s1.substep_net_m.iter().sum();
    dec.carrier_y_residual_m = dec.sep_push_y - dec.carrier_y_net_m;
    dec.carrier_y_requested_m = s1.records.iter().map(|p| p.carrier_y_requested_m).sum();
    dec.carrier_y_capped_m = s1.records.iter().map(|p| p.carrier_y_capped_m).sum();
    dec.carrier_y_layer_m = dec.carrier_y_net_m;
    dec.teammate_y_layer_m = s1.records.iter().map(|p| p.teammate_delta_m.1).sum();
    dec.other_player_y_m = dec.sep_push_y - dec.carrier_y_layer_m - dec.teammate_y_layer_m;
    dec.joint_pass = joint_bound(dec.kin_dy, dec.carrier_y_aggregate_m, dec.k_i);
    if let Some(max_y) = s1
        .carrier_substep_y_m
        .iter()
        .map(|y| (y - y_entry).abs())
        .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |x| x.max(b))))
    {
        dec.max_abs_y_substep = max_y;
    }
    dec.pairs = s1.records.clone();
    dec.y_entry = y_entry;
    dec.carrier_share = if s1.active { s1.carrier_share } else { 0.5 };
    dec.teammate_share = 1.0 - dec.carrier_share;
    dec.predictive_pairs = rep.prediction_pairs;
    dec.carrier_prediction_pairs = s1.records.len() as u64;
    dec.carrier_share_0_12_count = s1
        .records
        .iter()
        .filter(|p| {
            (p.carrier_share - CARRIER_SHARE).abs() < 1e-12 && p.carrier_delta_m.1.abs() > 1e-12
        })
        .count() as u64;
    dec.carrier_share_0_absorbed_count = s1
        .records
        .iter()
        .filter(|p| p.carrier_share.abs() < 1e-12 && p.pair_post_m >= SAME_TEAM_MIN_DIST_M - 1e-9)
        .count() as u64;
    dec.fallback_0_5_count = u64::from(s1.fallback_0_5_observed);
    dec.pair_infeasible = s1.pair_infeasible || s1.records.iter().any(|p| p.pair_infeasible);
    dec.pair_rows = s1.records.len() as u64;
    let mut seen_decision = std::collections::BTreeSet::new();
    let mut seen_unique = std::collections::BTreeSet::new();
    for p in &s1.records {
        let (lo, hi) = if p.a < p.b { (p.a, p.b) } else { (p.b, p.a) };
        seen_decision.insert((lo, hi));
        seen_unique.insert((lo, hi));
        if p.pair_actual_hard {
            dec.actual_hard += 1;
        }
        if p.pair_predicted_hard {
            dec.predicted_hard += 1;
        }
        if p.pair_future_predicted {
            dec.future_predicted += 1;
        }
        if p.projection_epsilon {
            dec.projection_epsilon_count += 1;
        }
    }
    dec.pair_decision_rows = seen_decision.len() as u64;
    dec.unique_pairs = seen_unique.len() as u64;
    dec.pair_infeasible_actual = s1.records.iter().any(|p| p.pair_actual_hard);
    dec.pair_infeasible_predicted = s1.records.iter().any(|p| p.pair_predicted_hard);
    dec.actual_hard = s1.records.iter().filter(|p| p.pair_actual_hard).count() as u64;
    dec.predicted_hard = s1.records.iter().filter(|p| p.pair_predicted_hard).count() as u64;
    dec.future_predicted = s1
        .records
        .iter()
        .filter(|p| p.pair_future_predicted)
        .count() as u64;
    dec.t_raw = s1
        .records
        .iter()
        .map(|p| p.pair_t_close_raw_s)
        .fold(f64::NAN, |a, b| if a.is_nan() { b } else { a.max(b) });
    dec.h_pair = s1
        .records
        .iter()
        .map(|p| p.pair_horizon_s)
        .fold(f64::NAN, |a, b| if a.is_nan() { b } else { a.min(b) });
    dec.cap_violation = s1.cap_violation;
    dec.shared_calls_delta = mp.s7b_shot_setup_shared_calls.saturating_sub(dec.sc_before);
    dec.beats_delta = mp.s7b_shot_setup_beats.saturating_sub(dec.beats_before);
    dec.entry_zeroings_delta = mp
        .s7b_shot_setup_entry_zeroings
        .saturating_sub(dec.zero_before);
    dec.legacy_emits_delta = mp
        .s7b_shot_setup_legacy_emits
        .saturating_sub(dec.legacy_before);
    dec.drive_carrier_y_aggregate_m = drive_snapshot.0;
    dec.drive_cap_clipped = drive_snapshot.2;
    dec.drive_carrier_y_remaining_m = drive_snapshot.1;
    dec.drive_cap_reroute_count = drive_snapshot.3;
    // Per-beat carrier-only reference at the same 0.5 s beat (0-based movement
    // index). A missing/empty vector is STOP evidence; after the reference's own
    // entry, its end y is the legitimate beat value.
    let ref_idx = dec.decision_idx.saturating_sub(1) as usize;
    dec.ref_beat_y = if reference.beat_y.is_empty() {
        f64::NAN
    } else {
        reference
            .beat_y
            .get(ref_idx)
            .copied()
            .unwrap_or(reference.end_y)
    };
    let _ = dt;
}

fn finish_drive(c: &mut Collector, complete: bool) {
    let Some(mut d) = c.current.take() else {
        return;
    };
    d.complete = complete;
    d.pairs = d.decisions.iter().flat_map(|x| x.pairs.clone()).collect();
    c.drives.push(d);
}

fn carrier_only_step(
    state: &mut MotionState,
    target: (f64, f64),
    precision: bool,
    mode: motion::V16AlignMode,
) {
    let mut states = [*state; 22];
    states[0].mode = MotionMode::Hold;
    let mut targets: [Option<Target>; 22] = [None; 22];
    targets[0] = Some(Target { pos_m: target });
    let mut active = [false; 22];
    active[0] = true;
    let mut prec = [false; 22];
    prec[0] = precision;
    motion::s7b0c_v16_configure_quiet(0, mode, ALIGN_THRESH);
    let mut remaining = DECISION_DT;
    while remaining > 1e-12 {
        let step = remaining.min(motion::SIM_DT);
        let _ = motion::integrate_substeps_masked_ex_flags(
            &mut states,
            step,
            &targets,
            &active,
            &prec,
            motion::SEPARATION_PREDICT_EXTRA_ITERS,
            true,
            motion::SolverSegmentFlags {
                probe_carrier: 0,
                carrier_precision: precision,
            },
        );
        remaining -= step;
    }
    motion::s7b0c_v16_clear();
    *state = states[0];
}

/// Full-drive carrier-only no-separation reference. Same candidate x/y law,
/// precision, and M1 align/y_entry flags; records `ref_beat_y` at each 0.5 s beat.
pub(crate) fn reference_drive(
    start: &MotionState,
    target_dist: f64,
    cand: Candidate,
    dir: f64,
    y_entry: f64,
) -> RefDrive {
    let mut state = *start;
    let goal_x = goal_x_for(dir);
    motion::s7b0c_align_set(-1, None);
    motion::s7b0c_quiet_set(true);
    let mut out = RefDrive {
        m1_flags: cand.align_mode() == motion::V16AlignMode::M1,
        ..RefDrive::default()
    };
    for k in 1..=17u32 {
        let dist = dir * (goal_x - state.pos_m.0);
        if dist <= target_dist + cand.entry_tol() + ENTRY_EPS {
            out.entry_index = k;
            out.entry_dist = dist;
            out.entry_ticks_left = SHOT_DRIVE_MAX_TICKS.saturating_sub(k - 1);
            out.exhausted = false;
            out.end_y = state.pos_m.1;
            break;
        }
        if k == 17 {
            out.entry_index = 17;
            out.entry_dist = dist;
            out.entry_ticks_left = 0;
            out.exhausted = true;
            out.end_y = state.pos_m.1;
            break;
        }
        let rem = (dist - target_dist).max(0.0);
        let tx = cand.target_x(state.pos_m.0, dir, rem);
        let ty = cand.target_y(state.pos_m.1, y_entry);
        carrier_only_step(&mut state, (tx, ty), cand.precision(), cand.align_mode());
        out.beat_y.push(state.pos_m.1);
    }
    motion::s7b0c_quiet_set(false);
    motion::s7b0c_align_set(-1, None);
    motion::s7b0c_v16_clear();
    out
}

/// Nominal endpoint override used by `shot_setup_carrier_only_nominal_end` when the
/// v16 probe is active: the nominal must use the **M1 align and y_entry flags**.
pub(super) fn nominal_end_with_probe_flags(
    start: &[MotionState; 22],
    targets: &[Option<Target>; 22],
    carrier: i32,
    carrier_mode: MotionMode,
    carrier_precision: bool,
    dt: f64,
    phase: crate::ShotSetupSegmentPhase,
) -> Option<(f64, f64)> {
    if !active() {
        return None;
    }
    let cid = carrier as usize;
    if cid >= 22 {
        return None;
    }
    if matches!(phase, crate::ShotSetupSegmentPhase::Entry { .. }) || dt <= 1e-12 {
        return Some(start[cid].pos_m);
    }
    let target = targets[cid]?;
    let cfg = RUN.with(|r| *r.borrow());
    motion::s7b0c_quiet_set(true);
    motion::s7b0c_align_set(-1, None);
    motion::s7b0c_v16_configure_quiet(cid as i32, cfg.candidate.align_mode(), ALIGN_THRESH);
    let mut states = *start;
    states[cid].mode = carrier_mode;
    let mut active = [false; 22];
    active[cid] = true;
    let mut only = [None; 22];
    only[cid] = Some(target);
    let mut precision = [false; 22];
    precision[cid] = carrier_precision;
    let mut remaining = dt.max(0.0);
    while remaining > 1e-12 {
        let step = remaining.min(motion::SIM_DT);
        let _ = motion::integrate_substeps_masked_ex_flags(
            &mut states,
            step,
            &only,
            &active,
            &precision,
            motion::SEPARATION_PREDICT_EXTRA_ITERS,
            true,
            motion::SolverSegmentFlags {
                probe_carrier: carrier,
                carrier_precision,
            },
        );
        remaining -= step;
    }
    motion::s7b0c_quiet_set(false);
    motion::s7b0c_v16_clear();
    motion::s7b0c_align_set(-1, None);
    Some(states[cid].pos_m)
}

pub(super) fn on_match_end(seed: u64) {
    if !active() {
        return;
    }
    let cfg = RUN.with(|r| *r.borrow());
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        finish_drive(&mut c, false);
        let summary = build_summary(seed, cfg.candidate, &c);
        println!("S7B0C_V16_RAW {}", summary_json(&summary, &c.drives));
        println!(
            "S7B0C_V16_SUMMARY seed={} candidate={} drives={} movement={} entries={} p5a={} p5b={} pass_caught={} open_play={} contacts={} share12={} carrier_pairs={} max_end={:.6} max_nosep={:.6} max_abs_y={:.6} max_abs_y_no_sep={:.6} max_kin={:.6} max_sep={:.6} max_carrier_agg={:.6} g3_n={} g3_p10={:.6} pair_actual_hard={} pair_predicted_hard={} pair_future={} zero_rng_violations={} call_site_violations={}",
            summary.seed,
            summary.candidate,
            summary.drives,
            summary.movement_decisions,
            summary.entries,
            summary.p5a_entries,
            summary.p5b_entries,
            summary.pass_caught_drives,
            summary.open_play_drives,
            summary.natural_contacts,
            summary.carrier_share_0_12_count,
            summary.carrier_prediction_pairs,
            summary.max_end_shot_y,
            summary.max_no_sep_end,
            summary.max_abs_y,
            summary.max_abs_y_no_sep,
            summary.max_kin_dy,
            summary.max_sep_push_y,
            summary.max_carrier_y_aggregate_m,
            summary.g3_n,
            summary.g3_p10,
            summary.pair_actual_hard,
            summary.pair_predicted_hard,
            summary.pair_future_predicted,
            summary.zero_rng_violations,
            summary.call_site_violations,
        );
        SUMMARIES.with(|s| s.borrow_mut().push(summary));
    });
    motion::s7b0c_s1_clear();
    motion::s7b0c_v16_clear();
    motion::s7b0c_s1_set_drive_cap(None, false);
}

// ===== summary / gates =====

#[derive(Debug, Clone, Default)]
pub(crate) struct SeedSummary {
    pub seed: u64,
    pub candidate: String,
    pub drives: usize,
    pub movement_decisions: usize,
    pub entries: usize,
    pub p5a_entries: usize,
    pub p5b_entries: usize,
    pub exhausted_entries: usize,
    pub transient_decisions: u64,
    pub steady_decisions: u64,
    pub first_transient_drives: u64,
    pub cap_drives: u64,
    pub reachable_entries: u64,
    pub long_rem_drives: u64,
    pub zero_crossing_decisions: u64,
    pub high_lateral_decisions: u64,
    pub align_only_decisions: u64,
    pub drive_ticks_used: u64,
    pub drive_decisions: u64,
    pub entries_per_drive: f64,
    pub missing_decision_end: bool,
    pub missing_ref_beat: bool,
    pub window_g8_failures: u64,
    pub open_play_drives: usize,
    pub pass_caught_drives: usize,
    pub natural_contacts: u64,
    pub carrier_prediction_pairs: u64,
    pub carrier_share_0_12_count: u64,
    pub carrier_share_0_absorbed_count: u64,
    pub fallback_0_5_count: u64,
    pub max_end_shot_y: f64,
    pub max_no_sep_end: f64,
    pub max_abs_y: f64,
    pub max_abs_y_no_sep: f64,
    pub max_abs_y_minus_no_sep: f64,
    pub max_abs_y_substep: f64,
    pub max_kin_dy: f64,
    pub max_sep_push_y: f64,
    pub max_carrier_y_aggregate_m: f64,
    pub pair_infeasible: bool,
    pub pair_actual_hard: u64,
    pub pair_predicted_hard: u64,
    pub pair_future_predicted: u64,
    pub unique_pairs: u64,
    pub pair_rows: u64,
    pub pair_decision_rows: u64,
    pub trigger_only: u64,
    pub pair_post_pred_m: f64,
    pub window_pair_rows: u64,
    pub window_actual_hard: u64,
    pub window_predicted_hard: u64,
    pub window_future_predicted: u64,
    pub pair_sign_failures: u64,
    pub cap_violation: bool,
    pub missing_nominal: bool,
    pub reported_y_mismatch: bool,
    pub coordinate_restore_detected: bool,
    pub kin_failures: u64,
    pub joint_failures: u64,
    pub carrier_aggregate_failures: u64,
    pub sep_guard_failures: u64,
    pub g8_end_failures: u64,
    pub g8_nosep_failures: u64,
    pub g8_max_abs_y_failures: u64,
    pub g8_max_abs_y_no_sep_failures: u64,
    pub g8_max_abs_y_no_sep_diag_failures: u64,
    pub align_transition_failures: u64,
    pub turn_phase_failures: u64,
    pub g3_ratios: Vec<f64>,
    pub g3_n: usize,
    pub g3_median: f64,
    pub g3_p10: f64,
    pub g3_p99: f64,
    pub per_seed_median: f64,
    pub zero_rng_checks: u64,
    pub zero_rng_violations: u64,
    pub call_site_violations: u64,
    pub orphan_decisions: u64,
    pub boundary_crossings: u64,
    pub arms_collected: u64,
    pub raw_files: u64,
    pub forced_levels_collected: u64,
}

fn drive_movement<'a>(d: &'a DriveRec) -> Vec<&'a DecisionRec> {
    d.decisions
        .iter()
        .filter(|x| x.movement && x.has_end)
        .collect()
}

fn drive_first_cap_index(d: &DriveRec) -> Option<u32> {
    d.decisions
        .iter()
        .filter(|x| x.movement && x.cap_reached)
        .map(|x| x.decision_idx)
        .min()
}

fn classify_drive_decisions(d: &DriveRec) -> (u64, u64, u64, u64, u64) {
    let mov: Vec<&DecisionRec> = d.decisions.iter().filter(|x| x.movement).collect();
    let mut transient = 0u64;
    let mut steady = 0u64;
    let mut in_run = false;
    let mut zero_cross = 0u64;
    let mut high_lateral = 0u64;
    for x in &mov {
        let u0 = x.dir * x.v0x;
        let u1 = x.dir * x.v1x;
        if u0 > 0.0 && u1 < 0.0 {
            zero_cross += 1;
        }
        let starts = u0 <= 0.0;
        let crossing = u0 > 0.0 && u1 < 0.0;
        if !in_run && (starts || crossing) {
            in_run = true;
        }
        if in_run {
            transient += 1;
            if x.v1y.abs() >= 1.0 {
                high_lateral += 1;
            }
            if u1 >= 0.0 {
                in_run = false;
            }
        } else {
            steady += 1;
        }
    }
    let first_transient = mov
        .first()
        .map(|x| u64::from(x.dir * x.v0x <= 0.0))
        .unwrap_or(0);
    (transient, steady, first_transient, zero_cross, high_lateral)
}

fn build_summary(seed: u64, cand: Candidate, c: &Collector) -> SeedSummary {
    let mut s = SeedSummary {
        seed,
        candidate: cand.id().to_string(),
        drives: c.drives.len(),
        zero_rng_checks: c.zero_rng_checks,
        zero_rng_violations: c.zero_rng_violations,
        call_site_violations: c.call_site_violations,
        orphan_decisions: c.orphan_decisions,
        boundary_crossings: c.boundary_crossings,
        g3_median: f64::NAN,
        g3_p10: f64::NAN,
        g3_p99: f64::NAN,
        per_seed_median: f64::NAN,
        pair_post_pred_m: f64::NAN,
        ..SeedSummary::default()
    };
    let mut g3_ratios = Vec::new();
    let mut unique_pair_keys = std::collections::BTreeSet::new();
    for (drive_idx, d) in c.drives.iter().enumerate() {
        s.open_play_drives += usize::from(d.origin == "open_play");
        s.pass_caught_drives += usize::from(d.origin == "pass_caught");
        let all_movement: Vec<&DecisionRec> = d.decisions.iter().filter(|x| x.movement).collect();
        let movement: Vec<&DecisionRec> =
            all_movement.iter().copied().filter(|x| x.has_end).collect();
        s.movement_decisions += all_movement.len();
        if all_movement.iter().any(|x| !x.has_end) {
            s.missing_decision_end = true;
        }
        let (tr, st, first_tr, zc, hl) = classify_drive_decisions(d);
        s.transient_decisions += tr;
        s.steady_decisions += st;
        s.first_transient_drives += first_tr;
        s.zero_crossing_decisions += zc;
        s.high_lateral_decisions += hl;
        if movement.iter().any(|x| x.cap_reached) {
            s.cap_drives += 1;
        }
        if d.entry && !d.exhausted {
            s.reachable_entries += 1;
        }
        if movement.first().map(|x| x.rem > 20.0).unwrap_or(false) {
            s.long_rem_drives += 1;
        }
        if d.entry {
            s.entries += 1;
            if d.exhausted {
                s.exhausted_entries += 1;
            } else if movement.is_empty() {
                s.p5b_entries += 1;
            } else {
                s.p5a_entries += 1;
            }
        }
        let last_end = movement
            .last()
            .map(|x| x.raw_actual_end_y)
            .unwrap_or(f64::NAN);
        let mut window_max_abs = 0.0f64;
        for w in &d.window_recs {
            if !w.segment_ran {
                continue;
            }
            if w.projection_triggers != 0
                || w.constraint_infeasible_count != 0
                || !(w.endpoint_min_margin >= -1e-9)
                || !(w.min_swept >= SAME_TEAM_SWEPT_MIN_M - 1e-9)
                || !(w.min_margin > -1e-9)
                || w.carrier_y_aggregate_m.abs() > CARRIER_Y_CAP_M + KIN_EPS
            {
                s.window_g8_failures += 1;
            }
            s.carrier_share_0_12_count += w.carrier_share_0_12_count;
            s.carrier_share_0_absorbed_count += w.carrier_share_0_absorbed_count;
            s.carrier_prediction_pairs += w.carrier_prediction_pairs;
            s.fallback_0_5_count += w.fallback_0_5_count;
            // Window S1 pair records are part of the §4.6 STOP surface too; they
            // are counted into the seed pair/unique fields, not only aggregated.
            let mut window_pairs_seen = std::collections::BTreeSet::new();
            for p in &w.pairs {
                s.window_pair_rows += 1;
                s.pair_rows += 1;
                let (lo, hi) = if p.a < p.b { (p.a, p.b) } else { (p.b, p.a) };
                window_pairs_seen.insert((lo, hi));
                unique_pair_keys.insert((drive_idx, lo, hi));
                s.window_actual_hard += u64::from(p.pair_actual_hard);
                s.window_predicted_hard += u64::from(p.pair_predicted_hard);
                s.window_future_predicted += u64::from(p.pair_future_predicted);
                s.pair_sign_failures += u64::from(pair_sign_failure(p));
                s.pair_actual_hard += u64::from(p.pair_actual_hard);
                s.pair_predicted_hard += u64::from(p.pair_predicted_hard);
                s.pair_future_predicted += u64::from(p.pair_future_predicted);
                s.trigger_only += u64::from(
                    p.pair_infeasible && !p.pair_actual_hard && !p.pair_predicted_hard,
                );
                if p.pair_post_pred_m.is_finite()
                    && (!s.pair_post_pred_m.is_finite()
                        || p.pair_post_pred_m < s.pair_post_pred_m)
                {
                    s.pair_post_pred_m = p.pair_post_pred_m;
                }
            }
            s.pair_decision_rows += window_pairs_seen.len() as u64;
            s.cap_violation |= w.cap_violation;
            if w.carrier_end_y.is_finite() {
                window_max_abs = window_max_abs.max((w.carrier_end_y - d.y_entry).abs());
            }
        }
        s.max_abs_y = s.max_abs_y.max(window_max_abs);
        if window_max_abs > MAX_ABS_Y_MAX + KIN_EPS {
            s.g8_max_abs_y_failures += 1;
        }
        // G8.1 uses the last raw_actual_end_y (r2 §4.1); the Window endpoint
        // feeds only the 0.5 s path reading above.
        if d.complete && last_end.is_finite() {
            let end_y = (last_end - d.y_entry).abs();
            s.max_end_shot_y = s.max_end_shot_y.max(end_y);
            if end_y > END_SHOT_Y_MAX + KIN_EPS {
                s.g8_end_failures += 1;
            }
        }
        let no_sep = d.reference.end_y - d.y_entry;
        if no_sep.is_finite() {
            // G8.2 applies to every drive's recorded beats, not only completed
            // drives (§4.4/§7.2).
            s.max_no_sep_end = s.max_no_sep_end.max(no_sep.abs());
            if no_sep.abs() > NO_SEP_END_MAX + KIN_EPS {
                s.g8_nosep_failures += 1;
            }
        }
        // Per-beat carrier-only reference at the same 0.5 s beats.
        for dec in &movement {
            if !dec.ref_beat_y.is_finite() {
                s.missing_ref_beat = true;
                continue;
            }
            if dec.ref_beat_y.is_finite() {
                let v = (dec.ref_beat_y - d.y_entry).abs();
                s.max_abs_y_no_sep = s.max_abs_y_no_sep.max(v);
                if v > MAX_ABS_Y_MAX + KIN_EPS {
                    s.g8_max_abs_y_no_sep_failures += 1;
                }
                if v > MAX_ABS_Y_NO_SEP_DIAG + KIN_EPS {
                    s.g8_max_abs_y_no_sep_diag_failures += 1;
                }
            }
        }
        let mut seen_drive_pairs = std::collections::BTreeSet::new();
        for dec in &movement {
            s.max_abs_y = s.max_abs_y.max((dec.raw_actual_end_y - d.y_entry).abs());
            s.max_abs_y_substep = s.max_abs_y_substep.max(dec.max_abs_y_substep);
            s.max_kin_dy = s.max_kin_dy.max(dec.kin_dy.abs());
            s.max_sep_push_y = s.max_sep_push_y.max(dec.sep_push_y.abs());
            s.max_carrier_y_aggregate_m =
                s.max_carrier_y_aggregate_m.max(dec.carrier_y_aggregate_m);
            s.natural_contacts += u64::from(dec.sep_push_y_pre_exemption.abs() > 1e-9);
            s.carrier_prediction_pairs += dec.carrier_prediction_pairs;
            s.carrier_share_0_12_count += dec.carrier_share_0_12_count;
            s.carrier_share_0_absorbed_count += dec.carrier_share_0_absorbed_count;
            s.fallback_0_5_count += dec.fallback_0_5_count;
            s.kin_failures += u64::from(!dec.kin_pass);
            s.joint_failures += u64::from(!dec.joint_pass);
            s.carrier_aggregate_failures +=
                u64::from(dec.carrier_y_aggregate_m.abs() > CARRIER_Y_CAP_M + KIN_EPS);
            s.sep_guard_failures += u64::from(dec.sep_push_y.abs() > SEP_PUSH_Y_GUARD + KIN_EPS);
            // `dec.pair_infeasible` is the raw predicted-closest flag (report and
            // pairing evidence); the STOP field is set from actual/predicted-hard
            // unique semantics below.
            s.pair_actual_hard += dec.actual_hard;
            s.pair_predicted_hard += dec.predicted_hard;
            s.pair_future_predicted += dec.future_predicted;
            s.unique_pairs += dec.unique_pairs;
            s.pair_rows += dec.pair_rows;
            s.pair_decision_rows += dec.pair_decision_rows;
            for p in &dec.pairs {
                s.pair_sign_failures += u64::from(pair_sign_failure(p));
                s.trigger_only += u64::from(
                    p.pair_infeasible && !p.pair_actual_hard && !p.pair_predicted_hard,
                );
                if p.pair_post_pred_m.is_finite()
                    && (!s.pair_post_pred_m.is_finite()
                        || p.pair_post_pred_m < s.pair_post_pred_m)
                {
                    s.pair_post_pred_m = p.pair_post_pred_m;
                }
            }
            s.cap_violation |= dec.cap_violation;
            s.missing_nominal |= dec.missing_nominal;
            s.reported_y_mismatch |= dec.reported_y_mismatch;
            s.coordinate_restore_detected |= dec.coordinate_restore_detected;
            s.align_only_decisions += u64::from(dec.align_only);
            s.drive_ticks_used += 1;
            s.drive_decisions += 1;
            s.align_transition_failures += u64::from(dec.align_transitions > 4);
            s.turn_phase_failures += u64::from(dec.turn_phase_speed_max > motion::V_EPS + KIN_EPS);
            if (dec.raw_actual_end_y - d.y_entry).abs() > MAX_ABS_Y_MAX + KIN_EPS {
                s.g8_max_abs_y_failures += 1;
            }
            for p in &dec.pairs {
                let (lo, hi) = if p.a < p.b { (p.a, p.b) } else { (p.b, p.a) };
                seen_drive_pairs.insert((lo, hi));
            }
        }
        for (lo, hi) in seen_drive_pairs {
            unique_pair_keys.insert((drive_idx, lo, hi));
        }
        // G3 pooled population with the exact 1-based entry/exhaustion predicate.
        let first_cap = drive_first_cap_index(d);
        for (i, dec) in movement.iter().enumerate() {
            let u0 = dec.dir * dec.v0x;
            if !g3_eligible(
                i,
                dec.decision_idx,
                dec.rem,
                dec.cap_reached,
                first_cap,
                u0,
                d.exhausted,
                d.entry_decision_index,
            ) {
                continue;
            }
            if dec.planned_dx.is_finite() {
                g3_ratios.push(dec.planned_dx / (CARRIER_SPEED_MS * DECISION_DT));
            }
        }
    }
    s.unique_pairs = unique_pair_keys.len() as u64;
    s.pair_infeasible = s.pair_actual_hard > 0 || s.pair_predicted_hard > 0;
    if g3_ratios.is_empty() {
        s.g3_ratios = g3_ratios;
    } else {
        s.g3_median = median(&g3_ratios);
        s.g3_p10 = p10(&g3_ratios);
        s.g3_p99 = p99(&g3_ratios);
        s.per_seed_median = s.g3_median;
        s.g3_n = g3_ratios.len();
        s.g3_ratios = g3_ratios;
    }
    s.max_abs_y_minus_no_sep = s.max_abs_y - s.max_abs_y_no_sep;
    s.entries_per_drive = if s.drives > 0 {
        s.entries as f64 / s.drives as f64
    } else {
        f64::NAN
    };
    s
}

// ===== raw JSON (shortest round-trip; null for non-finite) =====

fn jf(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "null".to_string()
    }
}

fn jb(v: bool) -> &'static str {
    if v {
        "true"
    } else {
        "false"
    }
}

fn js(v: &str) -> String {
    let mut out = String::with_capacity(v.len() + 2);
    out.push('"');
    for ch in v.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn header_from_env() -> (String, String, String) {
    (
        std::env::var("S7B0C_V16_PROBE_COMMIT")
            .or_else(|_| std::env::var("S7B0C_PROBE_COMMIT"))
            .unwrap_or_default(),
        std::env::var("S7B0C_V16_PROBE_TREE")
            .or_else(|_| std::env::var("S7B0C_PROBE_TREE"))
            .unwrap_or_default(),
        std::env::var("S7B0C_V16_MANIFEST")
            .or_else(|_| std::env::var("S7B0C_MANIFEST"))
            .unwrap_or_default(),
    )
}

fn drive_has_movement(d: &DriveRec) -> bool {
    d.decisions.iter().any(|x| x.movement)
}

fn drive_movement_refs<'a>(d: &'a DriveRec) -> Vec<&'a DecisionRec> {
    d.decisions.iter().filter(|x| x.movement).collect()
}

fn drive_end_shot_y(d: &DriveRec) -> f64 {
    drive_movement(d)
        .last()
        .map(|x| x.raw_actual_end_y - d.y_entry)
        .unwrap_or(f64::NAN)
}

fn drive_max_abs_y(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .map(|x| (x.raw_actual_end_y - d.y_entry).abs())
        .fold(0.0f64, f64::max)
}

fn drive_max_abs_y_no_sep(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .filter(|x| x.ref_beat_y.is_finite())
        .map(|x| (x.ref_beat_y - d.y_entry).abs())
        .fold(0.0f64, f64::max)
}

fn drive_max_abs_y_substep(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .map(|x| x.max_abs_y_substep)
        .fold(0.0, f64::max)
}

fn drive_max_kin(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .map(|x| x.kin_dy.abs())
        .fold(0.0, f64::max)
}

fn drive_max_sep(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .map(|x| x.sep_push_y.abs())
        .fold(0.0, f64::max)
}

fn drive_max_agg(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .map(|x| x.carrier_y_aggregate_m)
        .fold(0.0, f64::max)
}

fn drive_sum_layer(d: &DriveRec, f: &dyn Fn(&DecisionRec) -> f64) -> f64 {
    drive_movement(d).iter().map(|x| f(x)).sum()
}

fn drive_natural(d: &DriveRec) -> u64 {
    drive_movement(d)
        .iter()
        .filter(|x| x.sep_push_y_pre_exemption.abs() > 1e-9)
        .count() as u64
}

fn drive_sum_pred_pairs(d: &DriveRec) -> u64 {
    drive_movement(d).iter().map(|x| x.predictive_pairs).sum()
}

fn drive_sum_carrier_pairs(d: &DriveRec) -> u64 {
    drive_movement(d)
        .iter()
        .map(|x| x.carrier_prediction_pairs)
        .sum()
}

fn drive_sum_share12(d: &DriveRec) -> u64 {
    drive_movement(d)
        .iter()
        .map(|x| x.carrier_share_0_12_count)
        .sum()
}

fn drive_sum_share0abs(d: &DriveRec) -> u64 {
    drive_movement(d)
        .iter()
        .map(|x| x.carrier_share_0_absorbed_count)
        .sum()
}

fn drive_sum_fallback(d: &DriveRec) -> u64 {
    drive_movement(d).iter().map(|x| x.fallback_0_5_count).sum()
}

fn drive_min_endpoint_margin(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .map(|x| x.endpoint_min_margin_m)
        .fold(f64::INFINITY, f64::min)
}

fn drive_min_swept(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .map(|x| x.min_swept_separation_m)
        .fold(f64::INFINITY, f64::min)
}

fn drive_backward_push_sum(d: &DriveRec) -> f64 {
    d.decisions
        .iter()
        .filter(|x| x.movement && x.has_end && x.sep_dx_internal.is_finite())
        .map(|x| (-x.sep_dx_internal).max(0.0))
        .sum()
}

fn drive_deficit_at_reference_entry(d: &DriveRec) -> f64 {
    d.decisions
        .iter()
        .filter(|x| x.movement && x.has_end && x.decision_idx <= d.reference.entry_index)
        .filter(|x| x.sep_dx_internal.is_finite())
        .map(|x| (-x.sep_dx_internal).max(0.0))
        .sum()
}

fn drive_entry_delay_s(d: &DriveRec) -> f64 {
    d.entry_recs
        .first()
        .map(|e| e.t - d.t_start)
        .unwrap_or(f64::NAN)
}

fn drive_unique_pairs(d: &DriveRec) -> u64 {
    let mut set = std::collections::BTreeSet::new();
    for p in &d.pairs {
        let (lo, hi) = if p.a < p.b { (p.a, p.b) } else { (p.b, p.a) };
        set.insert((lo, hi));
    }
    set.len() as u64
}

fn stage_of_seed(seed: u64) -> &'static str {
    match seed {
        6841..=6843 => "pilot",
        6801..=6840 => "calibration",
        6880 => "sentinel",
        6901..=6940 => "selection",
        6941..=6980 => "extension",
        7001..=7200 => "terminal",
        _ => "unknown",
    }
}

fn summary_json(s: &SeedSummary, drives: &[DriveRec]) -> String {
    let mut out = String::new();
    let (probe_commit, probe_tree, manifest) = header_from_env();
    let stage = std::env::var("S7B0C_V16_STAGE")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| stage_of_seed(s.seed).to_string());
    out.push_str(&format!(
        "{{\"header\":{{\"probe_commit\":{},\"probe_tree\":{},\"manifest\":{},\"schema\":\"v16.1\"}},\"seed\":{},\"candidate\":{},\"stage\":{},\"drives\":{},\"movement_decisions\":{},\"entries\":{},\"p5a_entries\":{},\"p5b_entries\":{},\"exhausted_entries\":{},\"transient_decisions\":{},\"steady_decisions\":{},\"first_transient_drives\":{},\"cap_drives\":{},\"reachable_entries\":{},\"long_rem_drives\":{},\"zero_crossing_decisions\":{},\"high_lateral_decisions\":{},\"align_only_decisions\":{},\"drive_ticks_used\":{},\"drive_decisions\":{},\"entries_per_drive\":{},\"missing_decision_end\":{},\"missing_ref_beat\":{},\"window_g8_failures\":{},\"open_play_drives\":{},\"pass_caught_drives\":{},\"natural_contacts\":{},\"carrier_prediction_pairs\":{},\"carrier_share_0_12_count\":{},\"carrier_share_0_absorbed_count\":{},\"fallback_0_5_count\":{},\"max_end_shot_y\":{},\"max_no_sep_end\":{},\"max_abs_y\":{},\"max_abs_y_no_sep\":{},\"max_abs_y_minus_no_sep\":{},\"max_abs_y_substep\":{},\"max_kin_dy\":{},\"max_sep_push_y\":{},\"max_carrier_y_aggregate_m\":{},\"pair_infeasible\":{},\"pair_actual_hard\":{},\"pair_predicted_hard\":{},\"pair_future_predicted\":{},\"unique_pairs\":{},\"pair_rows\":{},\"pair_decision_rows\":{},\"trigger_only\":{},\"pair_post_pred_m\":{},\"window_pair_rows\":{},\"window_actual_hard\":{},\"window_predicted_hard\":{},\"window_future_predicted\":{},\"pair_sign_failures\":{},\"cap_violation\":{},\"missing_nominal\":{},\"reported_y_mismatch\":{},\"coordinate_restore_detected\":{},\"kin_failures\":{},\"joint_failures\":{},\"carrier_aggregate_failures\":{},\"sep_guard_failures\":{},\"g8_end_failures\":{},\"g8_nosep_failures\":{},\"g8_max_abs_y_failures\":{},\"g8_max_abs_y_no_sep_failures\":{},\"g8_max_abs_y_no_sep_diag_failures\":{},\"align_transition_failures\":{},\"turn_phase_failures\":{},\"g3_n\":{},\"g3_median\":{},\"g3_p10\":{},\"g3_p99\":{},\"per_seed_median\":{},\"zero_rng_checks\":{},\"zero_rng_violations\":{},\"call_site_violations\":{},\"orphan_decisions\":{},\"boundary_crossings\":{},\"arms_collected\":{},\"raw_files\":{},\"forced_levels_collected\":{},\"drive_docs\":[",
        js(&probe_commit),
        js(&probe_tree),
        js(&manifest),
        s.seed,
        js(&s.candidate),
        js(&stage),
        s.drives,
        s.movement_decisions,
        s.entries,
        s.p5a_entries,
        s.p5b_entries,
        s.exhausted_entries,
        s.transient_decisions,
        s.steady_decisions,
        s.first_transient_drives,
        s.cap_drives,
        s.reachable_entries,
        s.long_rem_drives,
        s.zero_crossing_decisions,
        s.high_lateral_decisions,
        s.align_only_decisions,
        s.drive_ticks_used,
        s.drive_decisions,
        jf(s.entries_per_drive),
        jb(s.missing_decision_end),
        jb(s.missing_ref_beat),
        s.window_g8_failures,
        s.open_play_drives,
        s.pass_caught_drives,
        s.natural_contacts,
        s.carrier_prediction_pairs,
        s.carrier_share_0_12_count,
        s.carrier_share_0_absorbed_count,
        s.fallback_0_5_count,
        jf(s.max_end_shot_y),
        jf(s.max_no_sep_end),
        jf(s.max_abs_y),
        jf(s.max_abs_y_no_sep),
        jf(s.max_abs_y_minus_no_sep),
        jf(s.max_abs_y_substep),
        jf(s.max_kin_dy),
        jf(s.max_sep_push_y),
        jf(s.max_carrier_y_aggregate_m),
        jb(s.pair_infeasible),
        s.pair_actual_hard,
        s.pair_predicted_hard,
        s.pair_future_predicted,
        s.unique_pairs,
        s.pair_rows,
        s.pair_decision_rows,
        s.trigger_only,
        jf(s.pair_post_pred_m),
        s.window_pair_rows,
        s.window_actual_hard,
        s.window_predicted_hard,
        s.window_future_predicted,
        s.pair_sign_failures,
        jb(s.cap_violation),
        jb(s.missing_nominal),
        jb(s.reported_y_mismatch),
        jb(s.coordinate_restore_detected),
        s.kin_failures,
        s.joint_failures,
        s.carrier_aggregate_failures,
        s.sep_guard_failures,
        s.g8_end_failures,
        s.g8_nosep_failures,
        s.g8_max_abs_y_failures,
        s.g8_max_abs_y_no_sep_failures,
        s.g8_max_abs_y_no_sep_diag_failures,
        s.align_transition_failures,
        s.turn_phase_failures,
        s.g3_n,
        jf(s.g3_median),
        jf(s.g3_p10),
        jf(s.g3_p99),
        jf(s.per_seed_median),
        s.zero_rng_checks,
        s.zero_rng_violations,
        s.call_site_violations,
        s.orphan_decisions,
        s.boundary_crossings,
        s.arms_collected,
        s.raw_files,
        s.forced_levels_collected,
    ));
    for (i, d) in drives.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&drive_json(i, d));
    }
    out.push_str("]}");
    out
}

fn drive_json(drive_idx: usize, d: &DriveRec) -> String {
    let mut out = String::new();
    let max_no_sep = drive_max_abs_y_no_sep(d);
    let max_abs = drive_max_abs_y(d);
    out.push_str(&format!(
        "{{\"origin\":{},\"t_start\":{},\"y_entry\":{},\"target_dist\":{},\"candidate\":{},\"entry_index\":{},\"entry_ticks_left\":{},\"exhausted\":{},\"ref_end_y\":{},\"no_sep_end\":{},\"ref_beat_y\":[",
        js(&d.origin),
        jf(d.t_start),
        jf(d.y_entry),
        jf(d.target_dist),
        js(d.candidate.id()),
        d.reference.entry_index,
        d.reference.entry_ticks_left,
        jb(d.reference.exhausted),
        jf(d.reference.end_y),
        jf(d.reference.end_y - d.y_entry),
    ));
    for (i, y) in d.reference.beat_y.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&jf(*y));
    }
    out.push_str(&format!(
        "],\"ref_m1_flags\":{},\"complete\":{},\"entry_decision_index\":{},\"entry_dist\":{},\"entry_u\":{},\"entry_by_distance\":{},\"entry_by_ticks\":{},\"backward_push_sum\":{},\"deficit_at_reference_entry\":{},\"ref_entry_index\":{},\"ref_entry_dist\":{},\"unreachable\":{},\"entry\":{},\"exhausted_entry\":{},\"p5a\":{},\"p5b\":{},\"transient\":{},\"steady\":{},\"reachable\":{},\"first_transient\":{},\"long_rem\":{},\"cap_drive\":{},\"end_shot_y\":{},\"max_abs_y\":{},\"max_abs_y_no_sep\":{},\"max_abs_y_minus_no_sep\":{},\"max_abs_y_substep\":{},\"max_kin_dy\":{},\"max_sep_push_y_total\":{},\"carrier_y_aggregate_m\":{},\"carrier_y_layer_m\":{},\"teammate_y_layer_m\":{},\"other_player_y_m\":{},\"layer_sign_convention\":{},\"natural_contacts\":{},\"predictive_pairs\":{},\"carrier_prediction_pairs\":{},\"unique_pairs\":{},\"pair_infeasible_actual\":{},\"pair_infeasible_predicted\":{},\"drive_carrier_y_aggregate_m\":{},\"drive_cap_clipped\":{},\"drive_carrier_y_remaining_m\":{},\"drive_cap_reroute_count\":{},\"entry_delay_s\":{},\"decisions\":[",
        jb(d.reference.m1_flags),
        jb(d.complete),
        d.entry_decision_index,
        jf(d.entry_dist),
        jf(d.entry_u),
        jb(d.entry_by_distance),
        jb(d.entry_by_ticks),
        jf(drive_backward_push_sum(d)),
        jf(drive_deficit_at_reference_entry(d)),
        d.reference.entry_index,
        jf(d.reference.entry_dist),
        jb(!d.entry),
        jb(d.entry),
        jb(d.exhausted),
        jb(drive_has_movement(d) && d.entry && !d.exhausted),
        jb(!drive_has_movement(d) && d.entry && !d.exhausted),
        jb(drive_movement_refs(d)
            .first()
            .map(|x| x.dir * x.v0x <= 0.0)
            .unwrap_or(false)),
        jb(!drive_movement_refs(d)
            .first()
            .map(|x| x.dir * x.v0x <= 0.0)
            .unwrap_or(false)
            && drive_has_movement(d)),
        jb(d.entry && !d.exhausted),
        jb(drive_movement_refs(d)
            .first()
            .map(|x| x.dir * x.v0x <= 0.0)
            .unwrap_or(false)),
        jb(drive_movement(d)
            .first()
            .map(|x| x.rem > 20.0)
            .unwrap_or(false)),
        jb(!d.decisions.is_empty() && d.decisions.iter().any(|x| x.cap_start)),
        jf(drive_end_shot_y(d)),
        jf(max_abs),
        jf(max_no_sep),
        jf(max_abs - max_no_sep),
        jf(drive_max_abs_y_substep(d)),
        jf(drive_max_kin(d)),
        jf(drive_max_sep(d)),
        jf(drive_max_agg(d)),
        jf(drive_sum_layer(d, &|x| x.carrier_y_layer_m)),
        jf(drive_sum_layer(d, &|x| x.teammate_y_layer_m)),
        jf(drive_sum_layer(d, &|x| x.other_player_y_m)),
        js("carrier_y_layer_m=carrier_y_net_m;carrier_y_aggregate_m=unsigned;other=sep_push_y-carrier-teammate"),
        drive_natural(d),
        drive_sum_pred_pairs(d),
        drive_sum_carrier_pairs(d),
        drive_unique_pairs(d),
        jb(drive_movement(d).iter().any(|x| x.actual_hard > 0)),
        jb(drive_movement(d).iter().any(|x| x.predicted_hard > 0)),
        jf(drive_movement(d)
            .iter()
            .map(|x| x.drive_carrier_y_aggregate_m)
            .fold(0.0f64, |a, b| if a.abs() >= b.abs() { a } else { b })),
        jb(drive_movement(d).iter().any(|x| x.drive_cap_clipped)),
        jf(drive_movement(d)
            .last()
            .map(|x| x.drive_carrier_y_remaining_m)
            .unwrap_or(f64::NAN)),
        drive_movement(d)
            .iter()
            .map(|x| x.drive_cap_reroute_count)
            .max()
            .unwrap_or(0),
        jf(drive_entry_delay_s(d)),
    ));
    for (i, dec) in d.decisions.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&decision_json(drive_idx, dec));
    }
    out.push_str("],\"window_docs\":[");
    for (i, w) in d.window_recs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&window_json(drive_idx, i, w));
    }
    out.push_str("]}");
    out
}

fn decision_json(drive_idx: usize, dec: &DecisionRec) -> String {
    let mut out = format!(
        "{{\"t\":{},\"decision_idx\":{},\"movement\":{},\"has_end\":{},\"target_dist\":{},\"target_x\":{},\"target_y\":{},\"y_entry\":{},\"damp_offset_m\":{},\"damp_clipped\":{},\"carrier_share\":{},\"teammate_share\":{},\"start_x\":{},\"start_y\":{},\"v0x\":{},\"v0y\":{},\"heading_start\":{},\"heading_post\":{},\"rem\":{},\"dir\":{},\"align_active\":{},\"align_threshold\":{},\"align_hysteresis\":{},\"phase\":{},\"phase_a_substeps\":{},\"phase_b_substeps\":{},\"phase_c_substeps\":{},\"heading_changes\":{},\"align_only\":{},\"align_transitions\":{},\"turn_phase_speed_max\":{},\"time_to_align_s\":{},\"v_des\":{},\"speed_start\":{},\"theta_err\":{},\"cap_start\":{},\"cap_reached\":{},\"end_x\":{},\"end_y\":{},\"raw_actual_end_y\":{},\"reported_y\":{},\"v1x\":{},\"v1y\":{},\"actual_dx\":{},\"planned_dx\":{},\"planned_end_x\":{},\"planned_end_y\":{},\"nominal_end_y\":{},\"pre_projection_x\":{},\"pre_projection_y\":{},\"post_projection_x\":{},\"post_projection_y\":{},\"kin_dy\":{},\"sep_push_y\":{},\"sep_push_y_total\":{},\"sep_push_y_pre_exemption\":{},\"r1_total\":{},\"offset_i\":{},\"C_TRACK\":{},\"C_TURN_recorded\":{},\"v_cap\":{},\"K_i\":{},\"kin_pass\":{},\"joint_pass\":{},\"carrier_y_aggregate_m\":{},\"carrier_y_net_m\":{},\"carrier_y_requested_m\":{},\"carrier_y_capped_m\":{},\"carrier_y_residual_m\":{},\"carrier_y_layer_m\":{},\"teammate_y_layer_m\":{},\"other_player_y_m\":{},\"max_abs_y_substep\":{},\"sep_dx_internal\":{},\"sep_dx_internal_recorded\":{},\"sep_dx_endpoint\":{},\"projection_triggers\":{},\"projection_epsilon_count\":{},\"constraint_infeasible_count\":{},\"min_separation_margin_m\":{},\"k_rev_used\":{},\"min_swept\":{},\"min_swept_substep\":{},\"endpoint_min_margin\":{},\"swept_carrier_delta_y\":{},\"predictive_pairs\":{},\"carrier_prediction_pairs\":{},\"carrier_share_0_12_count\":{},\"carrier_share_0_absorbed_count\":{},\"fallback_0_5_count\":{},\"pair_infeasible\":{},\"pair_infeasible_actual\":{},\"pair_infeasible_predicted\":{},\"cap_violation\":{},\"missing_nominal\":{},\"reported_y_mismatch\":{},\"coordinate_restore_detected\":{},\"pair_rows\":{},\"pair_decision_rows\":{},\"unique_pairs\":{},\"actual_hard\":{},\"predicted_hard\":{},\"future_predicted\":{},\"t_raw\":{},\"H_pair\":{},\"drive_carrier_y_aggregate_m\":{},\"drive_cap_clipped\":{},\"drive_carrier_y_remaining_m\":{},\"drive_cap_reroute_count\":{},\"ref_beat_y\":{},\"shared_calls_delta\":{},\"beats_delta\":{},\"entry_zeroings_delta\":{},\"legacy_emits_delta\":{},\"zero_rng_ok\":{},\"pairs\":[",
        jf(dec.t),
        dec.decision_idx,
        jb(dec.movement),
        jb(dec.has_end),
        jf(dec.target_dist),
        jf(dec.target_x),
        jf(dec.target_y),
        jf(dec.y_entry),
        jf(dec.damp_offset_m),
        jb(dec.damp_clipped),
        jf(dec.carrier_share),
        jf(dec.teammate_share),
        jf(dec.start_x),
        jf(dec.start_y),
        jf(dec.v0x),
        jf(dec.v0y),
        jf(dec.heading_start),
        jf(dec.heading_post),
        jf(dec.rem),
        jf(dec.dir),
        jb(dec.align_active),
        jf(dec.align_threshold),
        jf(dec.align_hysteresis),
        js(&dec.phase),
        dec.phase_a_substeps,
        dec.phase_b_substeps,
        dec.phase_c_substeps,
        dec.heading_changes,
        jb(dec.align_only),
        dec.align_transitions,
        jf(dec.turn_phase_speed_max),
        jf(dec.time_to_align_s),
        jf(dec.v_des),
        jf(dec.speed_start),
        jf(dec.theta_err),
        jb(dec.cap_start),
        jb(dec.cap_reached),
        jf(dec.end_x),
        jf(dec.end_y),
        jf(dec.raw_actual_end_y),
        jf(dec.reported_y),
        jf(dec.v1x),
        jf(dec.v1y),
        jf(dec.actual_dx),
        jf(dec.planned_dx),
        jf(dec.planned_end_x),
        jf(dec.planned_end_y),
        jf(dec.planned_end_y),
        jf(dec.pre_projection_x),
        jf(dec.pre_projection_y),
        jf(dec.post_projection_x),
        jf(dec.post_projection_y),
        jf(dec.kin_dy),
        jf(dec.sep_push_y),
        jf(dec.sep_push_y_total),
        jf(dec.sep_push_y_pre_exemption),
        jf(dec.r1_total),
        jf(dec.offset_i),
        jf(dec.c_track),
        jf(dec.c_turn_recorded),
        jf(dec.v_cap),
        jf(dec.k_i),
        jb(dec.kin_pass),
        jb(dec.joint_pass),
        jf(dec.carrier_y_aggregate_m),
        jf(dec.carrier_y_net_m),
        jf(dec.carrier_y_requested_m),
        jf(dec.carrier_y_capped_m),
        jf(dec.carrier_y_residual_m),
        jf(dec.carrier_y_layer_m),
        jf(dec.teammate_y_layer_m),
        jf(dec.other_player_y_m),
        jf(dec.max_abs_y_substep),
        jf(dec.sep_dx_internal),
        jb(dec.sep_dx_internal_recorded),
        jf(dec.sep_dx_endpoint),
        dec.projection_triggers,
        dec.projection_epsilon_count,
        dec.constraint_infeasible_count,
        jf(dec.min_separation_margin_m),
        jb(dec.k_rev_used),
        jf(dec.min_swept_separation_m),
        jf(dec.min_swept_substep_m),
        jf(dec.endpoint_min_margin_m),
        jf(dec.swept_carrier_delta_y),
        dec.predictive_pairs,
        dec.carrier_prediction_pairs,
        dec.carrier_share_0_12_count,
        dec.carrier_share_0_absorbed_count,
        dec.fallback_0_5_count,
        jb(dec.pair_infeasible),
        jb(dec.pair_infeasible_actual),
        jb(dec.pair_infeasible_predicted),
        jb(dec.cap_violation),
        jb(dec.missing_nominal),
        jb(dec.reported_y_mismatch),
        jb(dec.coordinate_restore_detected),
        dec.pair_rows,
        dec.pair_decision_rows,
        dec.unique_pairs,
        dec.actual_hard,
        dec.predicted_hard,
        dec.future_predicted,
        jf(dec.t_raw),
        jf(dec.h_pair),
        jf(dec.drive_carrier_y_aggregate_m),
        jb(dec.drive_cap_clipped),
        jf(dec.drive_carrier_y_remaining_m),
        dec.drive_cap_reroute_count,
        jf(dec.ref_beat_y),
        dec.shared_calls_delta,
        dec.beats_delta,
        dec.entry_zeroings_delta,
        dec.legacy_emits_delta,
        jb(dec.zero_rng_ok),
    );
    for (j, p) in dec.pairs.iter().enumerate() {
        if j > 0 {
            out.push(',');
        }
        let (lo, hi) = if p.a < p.b { (p.a, p.b) } else { (p.b, p.a) };
        let decision_key = format!("{drive_idx}:{}:{lo}-{hi}", dec.decision_idx);
        let unique_key = format!("{drive_idx}:{lo}-{hi}");
        out.push_str(&pair_json(p, &decision_key, &unique_key));
    }
    out.push_str("]}");
    out
}

fn pair_json(p: &motion::S1PairRecord, decision_key: &str, unique_key: &str) -> String {
    format!(
        "{{\"pair_id\":{},\"substep\":{},\"a\":{},\"b\":{},\"carrier_is_a\":{},\"required_correction_m\":{},\"v_req_mps\":{},\"pre_share_vec_m\":[{},{}],\"carrier_share\":{},\"teammate_share\":{},\"carrier_delta_m\":[{},{}],\"teammate_delta_m\":[{},{}],\"carrier_y_requested_m\":{},\"carrier_y_capped_m\":{},\"carrier_y_net_m\":{},\"carrier_y_residual_m\":{},\"teammate_y_remainder_sign\":{},\"absorbed_m\":{},\"prediction_clipped\":{},\"clip_remainder_projected_m\":{},\"clip_remainder_residual_m\":{},\"clip_remainder_sign\":{},\"clip_remainder_present\":{},\"cap_clipped\":{},\"budget_clipped\":{},\"pair_infeasible\":{},\"wall_a\":{},\"wall_b\":{},\"pair_pre_m\":{},\"pair_post_m\":{},\"pair_trigger_m\":{},\"pair_below_trigger\":{},\"projection_capped\":{},\"pre_min_m\":{},\"post_min_m\":{},\"swept_min_m\":{},\"triggered\":{},\"pair_t_close_raw_s\":{},\"pair_horizon_s\":{},\"pair_d_close_pred_m\":{},\"pair_d_pred_in_horizon_m\":{},\"pair_d_actual_min_m\":{},\"pair_post_pred_m\":{},\"pair_within_horizon\":{},\"pair_unresolved\":{},\"pair_actual_hard\":{},\"pair_predicted_hard\":{},\"pair_future_predicted\":{},\"material_residual\":{},\"projection_epsilon\":{},\"pair_decision_key\":{},\"pair_unique_key\":{}}}",
        p.pair_id,
        p.substep,
        p.a,
        p.b,
        jb(p.carrier_is_a),
        jf(p.required_correction_m),
        jf(p.v_req_mps),
        jf(p.pre_share_vec_m.0),
        jf(p.pre_share_vec_m.1),
        jf(p.carrier_share),
        jf(p.teammate_share),
        jf(p.carrier_delta_m.0),
        jf(p.carrier_delta_m.1),
        jf(p.teammate_delta_m.0),
        jf(p.teammate_delta_m.1),
        jf(p.carrier_y_requested_m),
        jf(p.carrier_y_capped_m),
        jf(p.carrier_y_net_m),
        jf(p.carrier_y_residual_m),
        jf(p.teammate_y_remainder_sign),
        jf(p.absorbed_m),
        jb(p.prediction_clipped),
        jf(p.clip_remainder_projected_m),
        jf(p.clip_remainder_residual_m),
        jf(p.clip_remainder_sign),
        jb(p.clip_remainder_present),
        jb(p.cap_clipped),
        jb(p.budget_clipped),
        jb(p.pair_infeasible),
        jb(p.wall_a),
        jb(p.wall_b),
        jf(p.pair_pre_m),
        jf(p.pair_post_m),
        jf(p.pair_trigger_m),
        jb(p.pair_below_trigger),
        jb(p.projection_capped),
        jf(p.pre_min_m),
        jf(p.post_min_m),
        jf(p.swept_min_m),
        jb(p.triggered),
        jf(p.pair_t_close_raw_s),
        jf(p.pair_horizon_s),
        jf(p.pair_d_close_pred_m),
        jf(p.pair_d_pred_in_horizon_m),
        jf(p.pair_d_actual_min_m),
        jf(p.pair_post_pred_m),
        jb(p.pair_within_horizon),
        jb(p.pair_unresolved),
        jb(p.pair_actual_hard),
        jb(p.pair_predicted_hard),
        jb(p.pair_future_predicted),
        jb(p.material_residual),
        jb(p.projection_epsilon),
        js(decision_key),
        js(unique_key),
    )
}

fn window_json(drive_idx: usize, window_idx: usize, w: &WindowRec) -> String {
    let mut out = format!(
        "{{\"t\":{},\"class\":{},\"cleared\":{},\"zero_rng_ok\":{},\"min_margin\":{},\"min_swept\":{},\"projection_triggers\":{},\"constraint_infeasible_count\":{},\"endpoint_min_margin\":{},\"carrier_end_y\":{},\"segment_ran\":{},\"carrier_y_aggregate_m\":{},\"carrier_y_net_m\":{},\"carrier_share_0_12_count\":{},\"carrier_share_0_absorbed_count\":{},\"carrier_prediction_pairs\":{},\"pair_infeasible\":{},\"cap_violation\":{},\"fallback_0_5_count\":{},\"pairs\":[",
        jf(w.t),
        js(&w.class),
        jb(w.cleared),
        jb(w.zero_rng_ok),
        jf(w.min_margin),
        jf(w.min_swept),
        w.projection_triggers,
        w.constraint_infeasible_count,
        jf(w.endpoint_min_margin),
        jf(w.carrier_end_y),
        jb(w.segment_ran),
        jf(w.carrier_y_aggregate_m),
        jf(w.carrier_y_net_m),
        w.carrier_share_0_12_count,
        w.carrier_share_0_absorbed_count,
        w.carrier_prediction_pairs,
        jb(w.pair_infeasible),
        jb(w.cap_violation),
        w.fallback_0_5_count,
    );
    for (i, p) in w.pairs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let (lo, hi) = if p.a < p.b { (p.a, p.b) } else { (p.b, p.a) };
        let decision_key = format!("{drive_idx}:window{window_idx}:{lo}-{hi}");
        let unique_key = format!("{drive_idx}:{lo}-{hi}");
        out.push_str(&pair_json(p, &decision_key, &unique_key));
    }
    out.push_str("]}");
    out
}

// ===== shared stage path (PATH_IDENTITY) =====

fn stage_for(seeds: &RangeInclusive<u64>) -> &'static str {
    let lo = *seeds.start();
    let hi = *seeds.end();
    match (lo, hi) {
        (6841, 6843) | (6841, 6841) | (6842, 6842) | (6843, 6843) => "pilot",
        (6801, 6840) | (6801, 6880) | (6880, 6880) => "calibration",
        (6901, 6940) => "selection",
        (6941, 6980) | (6901, 6980) => "extension",
        (7001, 7200) => "terminal",
        _ => "unknown",
    }
}

fn inject_env_present() -> Option<String> {
    for (k, _) in std::env::vars() {
        if k.starts_with("S7B0C_TEST_INJECT_") {
            return Some(k);
        }
    }
    None
}

/// Single shared candidate/seed path; stages differ only in window/candidate.
pub(crate) fn run_window(
    cand: Candidate,
    seeds: RangeInclusive<u64>,
    duration: f64,
) -> Vec<SeedSummary> {
    let stage = stage_for(&seeds);
    let (hc, ht, hm) = header_from_env();
    assert!(
        !hc.is_empty() && !ht.is_empty() && !hm.is_empty(),
        "S7B0C_V16_PROBE_COMMIT/S7B0C_V16_PROBE_TREE/S7B0C_V16_MANIFEST must be set by run_stage.sh"
    );
    if let Some(k) = inject_env_present() {
        panic!("refused_env: {k} is set; stage runs must clear S7B0C_TEST_INJECT_*");
    }
    let env_stage = std::env::var("S7B0C_V16_STAGE")
        .or_else(|_| std::env::var("S7B0C_STAGE"))
        .unwrap_or_default();
    assert_eq!(
        env_stage, stage,
        "S7B0C_V16_STAGE must equal the frozen stage ({stage}); refusing an undeclared seed window"
    );
    let allowed = match stage {
        "pilot" => matches!(
            cand,
            Candidate::A16
                | Candidate::C16
                | Candidate::B16
                | Candidate::M1S0
                | Candidate::M1C
                | Candidate::M1Damp
                | Candidate::M1Cap
        ),
        "calibration" => matches!(cand, Candidate::A16 | Candidate::C16),
        "selection" | "extension" => {
            matches!(cand, Candidate::A16 | Candidate::C16 | Candidate::B16)
        }
        "terminal" => matches!(cand, Candidate::A16 | Candidate::C16),
        _ => false,
    };
    assert!(
        allowed,
        "candidate {} is not allowed in stage {stage}",
        cand.id()
    );
    assert!(
        !matches!(cand, Candidate::B16) || matches!(stage, "pilot" | "selection" | "extension"),
        "B16 is a pilot/selection/extension negative control only"
    );
    set_run(RunConfig {
        active: true,
        candidate: cand,
        duration,
    });
    let cfg = crate::MatchConfig {
        match_duration_seconds: duration,
        demo_mode: false,
        model_version: crate::MODEL_VERSION,
    };
    for seed in seeds {
        let mut obs = crate::observation::BehaviorObservationRecorder::disabled();
        let _ = crate::match_events_with_probe(seed, cfg, &mut obs, false, false);
    }
    take_summaries()
}

fn candidates_from_env(default: &[&str]) -> Vec<Candidate> {
    let raw = std::env::var("S7B0C_V16_CANDIDATE")
        .or_else(|_| std::env::var("S7B0C_CANDIDATE"))
        .unwrap_or_default();
    if raw.trim().is_empty() {
        default
            .iter()
            .map(|s| Candidate::from_env(s).expect("known candidate"))
            .collect()
    } else {
        raw.split(',')
            .map(|s| {
                Candidate::from_env(s.trim())
                    .unwrap_or_else(|| panic!("unknown S7B0C_V16_CANDIDATE={s}"))
            })
            .collect()
    }
}

fn duration_from_env() -> f64 {
    std::env::var("S7B0C_V16_DUR")
        .or_else(|_| std::env::var("S7B0C_DUR"))
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(5400.0)
}

// ===== gate evaluation (test-the-test injection is read only here) =====

#[derive(Debug, Clone, Default)]
pub(crate) struct GateReport {
    pub stops: Vec<String>,
    pub c_non_selectable: bool,
    pub b16_g3_fail: bool,
    pub collection_ok: bool,
    pub arms_collected: usize,
    pub raw_files: usize,
    pub forced_levels_collected: u64,
}

fn pooled_g3_for(arm_docs: &[(Candidate, SeedSummary)], cand: Candidate) -> Vec<f64> {
    arm_docs
        .iter()
        .filter(|(c, _)| *c == cand)
        .flat_map(|(_, s)| s.g3_ratios.iter().copied())
        .collect()
}

fn arm_failure_flags(s: &SeedSummary) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |cond: bool, name: &str| {
        if cond {
            out.push(name.to_string());
        }
    };
    push(s.g8_end_failures > 0, "G8.1_end_shot_y>0.30");
    push(s.g8_nosep_failures > 0, "G8.2_no_sep_end>0.25");
    push(s.kin_failures > 0, "G8.3_kin>K_i");
    push(
        s.carrier_aggregate_failures > 0,
        "G8.4_carrier_aggregate>0.10",
    );
    push(s.sep_guard_failures > 0, "G8.4_total_sep>0.80");
    push(s.joint_failures > 0, "G8.4_joint");
    push(s.g8_max_abs_y_failures > 0, "G8.5_actual>0.60");
    push(s.g8_max_abs_y_no_sep_failures > 0, "G8.5_reference>0.60");
    push(s.pair_actual_hard > 0, "S1_actual_pair<2.2");
    push(
        s.pair_predicted_hard > 0,
        "S1_predicted_in_horizon_unresolved",
    );
    push(s.pair_infeasible, "S1_pair_infeasible");
    push(s.cap_violation, "S1_carrier_cap");
    push(s.fallback_0_5_count > 0, "S1_0.5_fallback");
    push(s.pair_sign_failures > 0, "S1_remainder_sign");
    push(s.missing_nominal, "missing_nominal");
    push(s.missing_decision_end, "movement_decision_missing_endpoint");
    push(s.window_g8_failures > 0, "Window_G8.4/G8.6");
    push(s.missing_ref_beat, "missing_per_beat_carrier_reference");
    push(s.reported_y_mismatch, "reported_y!=raw");
    push(s.coordinate_restore_detected, "coordinate_restore_detected");
    push(s.align_transition_failures > 0, "M1_align_transitions>4");
    push(s.turn_phase_failures > 0, "M1_turn_speed>V_EPS");
    push(s.zero_rng_violations > 0, "zero_RNG");
    push(s.call_site_violations > 0, "shared_call_site");
    out
}

/// Evaluate the pilot gate set after collection. `arm_docs` must contain the seven
/// arms (three fixed seeds each); `forced_levels_collected` must be 6.
pub(crate) fn evaluate_pilot_gates(
    arm_docs: &[(Candidate, SeedSummary)],
    collection: (usize, usize, u64),
) -> GateReport {
    let mut report = GateReport {
        arms_collected: collection.0,
        raw_files: collection.1,
        forced_levels_collected: collection.2,
        ..GateReport::default()
    };
    report.collection_ok = collection.0 == 7 && collection.1 == 21 && collection.2 == 6;
    if !report.collection_ok {
        report.stops.push("collection_incomplete".to_string());
        return report;
    }
    let injected = std::env::var("S7B0C_TEST_INJECT_A16_FAIL").is_ok();
    let a16: Vec<_> = arm_docs
        .iter()
        .filter(|(c, _)| *c == Candidate::A16)
        .collect();
    let c16: Vec<_> = arm_docs
        .iter()
        .filter(|(c, _)| *c == Candidate::C16)
        .collect();
    for (cand, docs) in [(Candidate::A16, &a16), (Candidate::C16, &c16)] {
        let mut arm_stops = Vec::new();
        for (_, s) in docs.iter() {
            for f in arm_failure_flags(s) {
                arm_stops.push(format!("{}:seed{}:{}", cand.id(), s.seed, f));
            }
        }
        let ratios = pooled_g3_for(arm_docs, cand);
        if !g3_pooled_pass(&ratios) {
            arm_stops.push(format!(
                "{}:G3_pooled n={} median={:?} p10={:?} p99={:?}",
                cand.id(),
                ratios.len(),
                median(&ratios),
                p10(&ratios),
                p99(&ratios)
            ));
        }
        if cand == Candidate::A16 && injected {
            arm_stops.push("A16:injected_gate_failure".to_string());
        }
        if cand == Candidate::A16 {
            report.stops.extend(arm_stops);
        } else if !arm_stops.is_empty() {
            // C16-only failure is pre-declared non-selection, not a run-level STOP.
            report.c_non_selectable = true;
        }
    }
    // Pilot population floors (A16/C16): per-seed drives/movement-or-P5b and the
    // aggregate pass_caught/open_play/natural-contact/real-0.12/carrier-pair floors.
    let mut pass_caught = 0usize;
    let mut open_play = 0usize;
    let mut natural = 0u64;
    let mut real_share = 0u64;
    let mut carrier_pairs = 0u64;
    for (cand, docs) in [(Candidate::A16, &a16), (Candidate::C16, &c16)] {
        for (_, s) in docs.iter() {
            // Per-seed floors are STOP-bearing for A16 only; C16-only failure is
            // pre-declared non-selection, not a run-level STOP.
            if s.drives < 1 {
                if cand == Candidate::A16 {
                    report
                        .stops
                        .push(format!("{}:seed{}:zero_drives", cand.id(), s.seed));
                } else {
                    report.c_non_selectable = true;
                }
            }
            if s.movement_decisions < 1 && s.p5b_entries < 1 {
                if cand == Candidate::A16 {
                    report
                        .stops
                        .push(format!("{}:seed{}:no_movement_or_p5b", cand.id(), s.seed));
                } else {
                    report.c_non_selectable = true;
                }
            }
            pass_caught += s.pass_caught_drives;
            open_play += s.open_play_drives;
            natural += s.natural_contacts;
            real_share += s.carrier_share_0_12_count;
            carrier_pairs += s.carrier_prediction_pairs;
        }
    }
    if pass_caught < 1 {
        report.stops.push("pilot:pass_caught_floor".to_string());
    }
    if open_play < 1 {
        report.stops.push("pilot:open_play_floor".to_string());
    }
    if natural < 1 {
        report.stops.push("pilot:natural_contact_floor".to_string());
    }
    if real_share < 1 {
        report.stops.push("pilot:real_0_12_floor".to_string());
    }
    if carrier_pairs < 1 {
        report.stops.push("pilot:carrier_pair_floor".to_string());
    }
    let b_ratios = pooled_g3_for(arm_docs, Candidate::B16);
    if b_ratios.len() < 10 {
        report
            .stops
            .push("B16_inconclusive_n<10".to_string());
    } else {
        report.b16_g3_fail = b16_direction_fail(&b_ratios);
        if !report.b16_g3_fail {
            report
                .stops
                .push("B16_did_not_fail_G3_direction".to_string());
        }
    }
    report
}

// ===== forced controls (fixtures; not seed windows) =====

#[derive(Debug, Clone, Default)]
pub(crate) struct ForcedLevelRec {
    pub level: f64,
    pub decisions: u32,
    pub max_abs_y: f64,
    pub max_abs_y_no_sep: f64,
    pub end_shot_y: f64,
    pub no_sep_end: f64,
    pub max_kin_dy: f64,
    pub max_k_i: f64,
    pub max_sep_push_y: f64,
    pub max_carrier_y_aggregate_m: f64,
    pub other_player_y_m: f64,
    pub align_active: bool,
    pub carrier_pairs: u64,
    pub prediction_clipped: bool,
    pub absorb_ok: bool,
    pub max_abs_y_minus_no_sep: f64,
    pub turn_phase_speed_max: f64,
    pub v_des_zero_while_misaligned: bool,
    pub actual_hard: bool,
    pub predicted_hard: bool,
    pub pass: bool,
}

fn forced_level_json(r: &ForcedLevelRec) -> String {
    format!(
        "{{\"level\":{},\"decisions\":{},\"max_abs_y\":{},\"max_abs_y_no_sep\":{},\"end_shot_y\":{},\"no_sep_end\":{},\"max_kin_dy\":{},\"max_k_i\":{},\"max_sep_push_y\":{},\"max_carrier_y_aggregate_m\":{},\"other_player_y_m\":{},\"align_active\":{},\"carrier_pairs\":{},\"prediction_clipped\":{},\"absorb_ok\":{},\"max_abs_y_minus_no_sep\":{},\"turn_phase_speed_max\":{},\"v_des_zero_while_misaligned\":{},\"actual_hard\":{},\"predicted_hard\":{},\"pass\":{}}}",
        jf(r.level),
        r.decisions,
        jf(r.max_abs_y),
        jf(r.max_abs_y_no_sep),
        jf(r.end_shot_y),
        jf(r.no_sep_end),
        jf(r.max_kin_dy),
        jf(r.max_k_i),
        jf(r.max_sep_push_y),
        jf(r.max_carrier_y_aggregate_m),
        jf(r.other_player_y_m),
        jb(r.align_active),
        r.carrier_pairs,
        jb(r.prediction_clipped),
        jb(r.absorb_ok),
        jf(r.max_abs_y_minus_no_sep),
        jf(r.turn_phase_speed_max),
        jb(r.v_des_zero_while_misaligned),
        jb(r.actual_hard),
        jb(r.predicted_hard),
        jb(r.pass),
    )
}

fn nominal_carrier_only(start: &MotionState, target: (f64, f64)) -> MotionState {
    let mut state = *start;
    state.mode = MotionMode::Hold;
    let mut states = [state; 22];
    let mut targets: [Option<Target>; 22] = [None; 22];
    targets[0] = Some(Target { pos_m: target });
    let mut active = [false; 22];
    active[0] = true;
    let prec = [true; 22];
    motion::s7b0c_quiet_set(true);
    motion::s7b0c_align_set(-1, None);
    motion::s7b0c_v16_configure_quiet(0, motion::V16AlignMode::M1, ALIGN_THRESH);
    let mut remaining = DECISION_DT;
    while remaining > 1e-12 {
        let step = remaining.min(motion::SIM_DT);
        let _ = motion::integrate_substeps_masked_ex_flags(
            &mut states,
            step,
            &targets,
            &active,
            &prec,
            motion::SEPARATION_PREDICT_EXTRA_ITERS,
            true,
            motion::SolverSegmentFlags {
                probe_carrier: 0,
                carrier_precision: true,
            },
        );
        remaining -= step;
    }
    motion::s7b0c_quiet_set(false);
    motion::s7b0c_v16_clear();
    states[0]
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SweepRow {
    pub threshold: f64,
    pub hysteresis_requested: f64,
    pub hysteresis_applied: bool,
    pub phase_first: u8,
    pub v_des_first: f64,
    pub time_to_align_s: f64,
    pub align_active: bool,
}

/// M1-sweep probe-stage diagnostic (§3.3): thresholds {0.10,0.15,0.20} x
/// hysteresis labels {0,0.05,0.10}. The hysteresis values are recorded as
/// requested labels only; the frozen law fixes `ALIGN_HYST=0`, and this
/// diagnostic cannot change the frozen setting or use stage seeds.
pub(crate) fn run_m1_sweep_diagnostic() -> Vec<SweepRow> {
    let mut out = Vec::new();
    for threshold in [0.10, 0.15, 0.20] {
        for hysteresis_requested in [0.0, 0.05, 0.10] {
            let state = MotionState {
                pos_m: (50.0, 34.0),
                vel_mps: (3.0 * 0.5f64.cos(), 3.0 * 0.5f64.sin()),
                heading: 0.5,
                mode: MotionMode::Hold,
            };
            motion::s7b0c_v16_configure(true, 0, motion::V16AlignMode::M1, threshold, true);
            let mut states = [state; 22];
            let mut targets: [Option<Target>; 22] = [None; 22];
            targets[0] = Some(Target {
                pos_m: (60.0, 34.0),
            });
            let mut active = [false; 22];
            active[0] = true;
            let prec = [true; 22];
            let mut remaining = DECISION_DT;
            while remaining > 1e-12 {
                let step = remaining.min(motion::SIM_DT);
                let _ = motion::integrate_substeps_masked_ex_flags(
                    &mut states,
                    step,
                    &targets,
                    &active,
                    &prec,
                    motion::SEPARATION_PREDICT_EXTRA_ITERS,
                    true,
                    motion::SolverSegmentFlags {
                        probe_carrier: 0,
                        carrier_precision: true,
                    },
                );
                remaining -= step;
            }
            let stats = motion::s7b0c_v16_take_stats();
            motion::s7b0c_v16_clear();
            out.push(SweepRow {
                threshold,
                hysteresis_requested,
                hysteresis_applied: false,
                phase_first: stats.phase_first,
                v_des_first: stats.v_des_first,
                time_to_align_s: stats.time_to_align_s,
                align_active: stats.align_active,
            });
        }
    }
    out
}

/// Six forced lateral `vy0` levels, run once per pilot (and in probe self-tests,
/// which do not count toward `forced_levels_collected`).
pub(crate) fn run_forced_control() -> Vec<ForcedLevelRec> {
    let mut out = Vec::new();
    for vy0 in FORCED_VY0_LEVELS {
        let y_entry = 34.0;
        // Velocity-consistent heading with a forward component: the target ahead
        // is misaligned by atan(vy0/1.0) > ALIGN_THRESH, so the level exercises
        // Phase A (speed-independent v_des=0) rather than trivially starting
        // aligned. The lateral disturbance is still sustained over >=3 decisions.
        let fwd = 1.0;
        let heading = vy0.atan2(fwd);
        let mut carrier = MotionState {
            pos_m: (50.0, y_entry),
            vel_mps: (fwd, vy0),
            heading,
            mode: MotionMode::Hold,
        };
        let mut teammate = MotionState {
            pos_m: (50.0, y_entry + 2.55),
            vel_mps: (fwd, vy0),
            heading,
            mode: MotionMode::Hold,
        };
        let mut rec = ForcedLevelRec {
            level: vy0,
            v_des_zero_while_misaligned: true,
            absorb_ok: true,
            ..ForcedLevelRec::default()
        };
        // Full-drive carrier-only reference from the initial pre-state: the
        // forced disturbance is in the actual path only. This is the G8.2/
        // path-quality reference, not a per-decision re-anchor.
        let reference = reference_drive(&carrier, 0.0, Candidate::A16, 1.0, y_entry);
        rec.no_sep_end = reference.end_y - y_entry;
        rec.max_abs_y_no_sep = reference
            .beat_y
            .iter()
            .map(|y| (y - y_entry).abs())
            .fold(0.0f64, f64::max);
        // M1 is stop-turn-go: three disturbed decisions, then three settle
        // decisions without re-injection so the align/y-lock recovery is measured
        // while the disturbance itself is sustained over >=3 decisions.
        for decision in 0..6 {
            let start_y = carrier.pos_m.1;
            let speed = speed_of(&carrier);
            let nominal =
                nominal_carrier_only(&carrier, (carrier.pos_m.0 + STEP_M, y_entry));
            let kin = nominal.pos_m.1 - start_y;
            let k = k_i_v16(0.0, carrier.vel_mps.1, speed, 10.0, CARRIER_SPEED_MS);
            rec.max_kin_dy = rec.max_kin_dy.max(kin.abs());
            rec.max_k_i = if rec.max_k_i == 0.0 {
                k
            } else {
                rec.max_k_i.min(k)
            };

            let mut states = [carrier; 22];
            states[1] = teammate;
            let mut targets: [Option<Target>; 22] = [None; 22];
            targets[0] = Some(Target {
                pos_m: (carrier.pos_m.0 + STEP_M, y_entry),
            });
            targets[1] = Some(Target {
                pos_m: (teammate.pos_m.0 + STEP_M, y_entry + 2.55),
            });
            let mut active = [false; 22];
            active[0] = true;
            active[1] = true;
            let prec = [true; 22];
            motion::s7b0c_s1_configure(
                true,
                0,
                CARRIER_SHARE,
                CARRIER_Y_CAP_STEP_M,
                CARRIER_Y_CAP_M,
                None,
            );
            motion::s7b0c_v16_configure(true, 0, motion::V16AlignMode::M1, ALIGN_THRESH, true);
            let mut remaining = DECISION_DT;
            while remaining > 1e-12 {
                let step = remaining.min(motion::SIM_DT);
                let _ = motion::integrate_substeps_masked_ex_flags(
                    &mut states,
                    step,
                    &targets,
                    &active,
                    &prec,
                    motion::SEPARATION_PREDICT_EXTRA_ITERS,
                    true,
                    motion::SolverSegmentFlags {
                        probe_carrier: 0,
                        carrier_precision: true,
                    },
                );
                remaining -= step;
            }
            let s1 = motion::s7b0c_s1_take_decision_state();
            let stats = motion::s7b0c_v16_take_stats();
            motion::s7b0c_s1_clear();
            motion::s7b0c_v16_clear();
            let carrier_net: f64 = s1.substep_net_m.iter().sum();
            let teammate_sum: f64 = s1.records.iter().map(|p| p.teammate_delta_m.1).sum();
            let total_sep = states[0].pos_m.1 - nominal.pos_m.1;
            let other = total_sep - carrier_net - teammate_sum;
            rec.decisions += 1;
            rec.max_abs_y = rec.max_abs_y.max((states[0].pos_m.1 - y_entry).abs());
            rec.end_shot_y = states[0].pos_m.1 - y_entry;
            rec.max_sep_push_y = rec.max_sep_push_y.max(total_sep.abs());
            rec.max_carrier_y_aggregate_m = rec.max_carrier_y_aggregate_m.max(s1.aggregate_m);
            rec.other_player_y_m += other;
            rec.turn_phase_speed_max = rec.turn_phase_speed_max.max(stats.turn_phase_speed_max);
            if stats.theta_err_first.abs() > ALIGN_THRESH && stats.v_des_first.abs() > 1e-12 {
                rec.v_des_zero_while_misaligned = false;
            }
            rec.actual_hard |= s1.records.iter().any(|p| p.pair_actual_hard);
            rec.predicted_hard |= s1.records.iter().any(|p| p.pair_predicted_hard);
            rec.align_active |= stats.align_active;
            rec.carrier_pairs += s1.records.len() as u64;
            rec.prediction_clipped |= s1.records.iter().any(|p| p.prediction_clipped);
            rec.absorb_ok &= !s1.pair_infeasible
                && s1.records
                    .iter()
                    .all(|p| p.pair_post_pred_m >= SAME_TEAM_MIN_DIST_M - 1e-9);
            carrier = states[0];
            teammate = states[1];
            if decision < 3 {
                // Sustained disturbance for the first three decisions; the last
                // three are the no-reinjection recovery/measurement decisions.
                carrier.vel_mps = (carrier.vel_mps.0, vy0);
                teammate.vel_mps = (teammate.vel_mps.0, vy0);
            }
        }
        rec.max_abs_y_minus_no_sep = rec.max_abs_y - rec.max_abs_y_no_sep;
        rec.pass = rec.end_shot_y.abs() <= END_SHOT_Y_MAX + KIN_EPS
            && rec.no_sep_end.abs() <= NO_SEP_END_MAX + KIN_EPS
            && rec.max_kin_dy <= rec.max_k_i + KIN_EPS
            && rec.turn_phase_speed_max <= motion::V_EPS + KIN_EPS
            && rec.v_des_zero_while_misaligned
            && rec.max_sep_push_y <= SEP_PUSH_Y_GUARD + KIN_EPS
            && rec.max_carrier_y_aggregate_m <= CARRIER_Y_CAP_M + KIN_EPS
            && !rec.actual_hard
            && !rec.predicted_hard;
        println!("S7B0C_V16_FORCED_RAW {}", forced_level_json(&rec));
        out.push(rec);
    }
    out
}

/// Forced other-player contact fixture (M2 regression): 22 players present and
/// moving, actual S1 configuration. Reports the other-player layer and the total;
/// there is no no-S1 reference and no relative STOP.
#[derive(Debug, Clone, Default)]
pub(crate) struct OtherPlayerFixture {
    pub other_player_y_m: f64,
    pub total_sep_push_y: f64,
    pub max_abs_sep_push_y: f64,
    pub carrier_y_layer_m: f64,
    pub teammate_y_layer_m: f64,
    pub max_abs_y: f64,
    pub max_abs_y_no_sep: f64,
    pub max_abs_y_minus_no_sep: f64,
    pub carrier_y_aggregate_m: f64,
    pub max_kin_dy: f64,
    pub max_k_i: f64,
    pub joint_ok: bool,
    pub layers_ok: bool,
    pub path_ok: bool,
    pub relative_over_0165: bool,
    pub actual_hard: bool,
    pub min_actual_pair_m: f64,
    pub min_actual_pair_ids: (usize, usize),
    pub pair_rows: u64,
}

pub(crate) fn other_player_json(f: &OtherPlayerFixture) -> String {
    format!(
        "{{\"kind\":\"other_player\",\"other_player_y_m\":{},\"total_sep_push_y\":{},\"max_abs_sep_push_y\":{},\"carrier_y_layer_m\":{},\"teammate_y_layer_m\":{},\"max_abs_y\":{},\"max_abs_y_no_sep\":{},\"max_abs_y_minus_no_sep\":{},\"carrier_y_aggregate_m\":{},\"max_kin_dy\":{},\"max_k_i\":{},\"joint_ok\":{},\"layers_ok\":{},\"path_ok\":{},\"relative_over_0165\":{},\"actual_hard\":{},\"min_actual_pair_m\":{},\"pair_rows\":{}}}",
        jf(f.other_player_y_m),
        jf(f.total_sep_push_y),
        jf(f.max_abs_sep_push_y),
        jf(f.carrier_y_layer_m),
        jf(f.teammate_y_layer_m),
        jf(f.max_abs_y),
        jf(f.max_abs_y_no_sep),
        jf(f.max_abs_y_minus_no_sep),
        jf(f.carrier_y_aggregate_m),
        jf(f.max_kin_dy),
        jf(f.max_k_i),
        jb(f.joint_ok),
        jb(f.layers_ok),
        jb(f.path_ok),
        jb(f.relative_over_0165),
        jb(f.actual_hard),
        jf(f.min_actual_pair_m),
        f.pair_rows,
    )
}

pub(crate) fn forced_other_player_contact() -> OtherPlayerFixture {
    let y_entry = 34.0;
    let mut states = [MotionState {
        pos_m: (50.0, y_entry),
        vel_mps: (5.0, 0.0),
        heading: 0.0,
        mode: MotionMode::Hold,
    }; 22];
    // A legal same-team contact cluster around the carrier, all 22 players moving.
    let offsets = [
        (50.0, y_entry + 2.62),
        (50.0, y_entry - 2.62),
        (52.62, y_entry),
        (47.38, y_entry),
        (51.8, y_entry + 2.62),
        (48.2, y_entry - 2.62),
    ];
    for (i, off) in offsets.iter().enumerate() {
        states[i + 1].pos_m = *off;
        states[i + 1].vel_mps = (5.0, 0.0);
    }
    for i in 7..22 {
        states[i].pos_m = (40.0 + (i as f64) * 0.5, y_entry + ((i as f64) - 14.0) * 1.2);
        states[i].vel_mps = (5.0, 0.0);
    }
    let mut targets: [Option<Target>; 22] = [None; 22];
    for i in 0..22 {
        let (x, y) = states[i].pos_m;
        targets[i] = Some(Target {
            pos_m: (x + 2.5, y + if i == 0 { 0.0 } else { 0.0 }),
        });
    }
    let active = [true; 22];
    let prec = [true; 22];
    // Full-drive carrier-only reference from the initial pre-state; the fixture's
    // other-player reading is compared against this reference, not a per-decision
    // re-anchor (the design's carrier-only reference is a full-drive replay).
    let reference = reference_drive(&states[0], 0.0, Candidate::A16, 1.0, y_entry);
    let mut out = OtherPlayerFixture::default();
    let mut carrier = states[0];
    let mut start = states;
    for decision_idx in 0..3 {
        start[0] = carrier;
        let pre_carrier = start[0];
        let mut ts = targets;
        for i in 0..22 {
            let (x, y) = start[i].pos_m;
            // Carrier and teammates share the absolute y-lock target; one teammate
            // closes toward the carrier so the legal contact pushes the carrier
            // laterally through the layer-2/Gauss-Seidel/projection coupling.
            let ty = if i == 0 {
                y_entry
            } else if i == 1 {
                y - 1.2
            } else {
                y
            };
            ts[i] = Some(Target { pos_m: (x + 2.5, ty) });
        }
        motion::s7b0c_s1_configure(
            true,
            0,
            CARRIER_SHARE,
            CARRIER_Y_CAP_STEP_M,
            CARRIER_Y_CAP_M,
            None,
        );
        motion::s7b0c_v16_configure(true, 0, motion::V16AlignMode::M1, ALIGN_THRESH, true);
        let mut remaining = DECISION_DT;
        while remaining > 1e-12 {
            let step = remaining.min(motion::SIM_DT);
            let _ = motion::integrate_substeps_masked_ex_flags(
                &mut start,
                step,
                &ts,
                &active,
                &prec,
                motion::SEPARATION_PREDICT_EXTRA_ITERS,
                true,
                motion::SolverSegmentFlags {
                    probe_carrier: 0,
                    carrier_precision: true,
                },
            );
            remaining -= step;
        }
        let s1 = motion::s7b0c_s1_take_decision_state();
        let stats = motion::s7b0c_v16_take_stats();
        motion::s7b0c_s1_clear();
        motion::s7b0c_v16_clear();
        // §4.1 decomposition is from the pre-decision real state and the same
        // decision target (M1 y-lock), not from the post-integration state.
        let nominal_end = nominal_carrier_only(
            &pre_carrier,
            (pre_carrier.pos_m.0 + STEP_M, y_entry),
        );
        let carrier_net: f64 = s1.substep_net_m.iter().sum();
        let teammate_sum: f64 = s1.records.iter().map(|p| p.teammate_delta_m.1).sum();
        let total_sep = start[0].pos_m.1 - nominal_end.pos_m.1;
        let other = total_sep - carrier_net - teammate_sum;
        let k = k_i_v16(
            0.0,
            pre_carrier.vel_mps.1,
            speed_of(&pre_carrier),
            10.0,
            CARRIER_SPEED_MS,
        );
        out.other_player_y_m += other;
        out.total_sep_push_y += total_sep;
        out.max_abs_sep_push_y = out.max_abs_sep_push_y.max(total_sep.abs());
        out.carrier_y_layer_m += carrier_net;
        out.teammate_y_layer_m += teammate_sum;
        out.max_abs_y = out.max_abs_y.max((start[0].pos_m.1 - y_entry).abs());
        let ref_y = reference
            .beat_y
            .get(decision_idx)
            .copied()
            .unwrap_or(reference.end_y);
        out.max_abs_y_no_sep = out.max_abs_y_no_sep.max((ref_y - y_entry).abs());
        out.carrier_y_aggregate_m = out.carrier_y_aggregate_m.max(s1.aggregate_m);
        out.max_kin_dy = out
            .max_kin_dy
            .max((nominal_end.pos_m.1 - pre_carrier.pos_m.1).abs());
        out.max_k_i = if out.max_k_i == 0.0 {
            k
        } else {
            out.max_k_i.min(k)
        };
        out.actual_hard |= s1.records.iter().any(|p| p.pair_actual_hard);
        out.pair_rows += s1.records.len() as u64;
        for p in &s1.records {
            if p.pair_d_actual_min_m < out.min_actual_pair_m || out.min_actual_pair_m == 0.0 {
                out.min_actual_pair_m = p.pair_d_actual_min_m;
                out.min_actual_pair_ids = (p.a, p.b);
            }
        }
        let _ = stats;
        carrier = start[0];
    }
    out.max_abs_y_minus_no_sep = out.max_abs_y - out.max_abs_y_no_sep;
    out.layers_ok = out.carrier_y_aggregate_m <= CARRIER_Y_CAP_M + KIN_EPS
        && out.max_abs_sep_push_y <= SEP_PUSH_Y_GUARD + KIN_EPS
        && out.max_kin_dy.abs() + out.carrier_y_aggregate_m.abs()
            <= out.max_k_i + CARRIER_Y_CAP_M + KIN_EPS;
    out.joint_ok = out.layers_ok;
    out.path_ok =
        out.max_abs_y <= MAX_ABS_Y_MAX + KIN_EPS && out.max_abs_y_no_sep <= MAX_ABS_Y_MAX + KIN_EPS;
    out.relative_over_0165 = out.max_abs_y_minus_no_sep > Y_SEP_ALLOW_M;
    out
}

// ===== frozen stage tests (never run before the freeze sign-off) =====

/// Pilot 6841–6843, seven arms, collection-first: no assertion inside the arm
/// loop; a per-arm panic is recorded and does not abort the other arms. The six
/// forced lateral levels run once, after the three seeds, before gate evaluation.
#[test]
#[ignore]
fn s7b0c_v16_pilot_6841_6843() {
    let dur = duration_from_env();
    let mut arm_docs: Vec<(Candidate, SeedSummary)> = Vec::new();
    let mut panics: Vec<String> = Vec::new();
    let mut arms_seen = std::collections::BTreeSet::new();
    let mut raw_files = 0usize;
    for seed in [6841u64, 6842, 6843] {
        for arm in Candidate::all() {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_window(arm, seed..=seed, dur)
            }));
            match res {
                Ok(sums) => {
                    arms_seen.insert(arm.id());
                    raw_files += sums.len();
                    for s in sums {
                        arm_docs.push((arm, s));
                    }
                }
                Err(_) => panics.push(format!("{}:{}", arm.id(), seed)),
            }
        }
    }
    let t_forced_start = std::time::Instant::now();
    let forced = run_forced_control();
    let other = forced_other_player_contact();
    let t_forced_s = t_forced_start.elapsed().as_secs_f64();
    println!("S7B0C_V16_T_FORCED_S {:.6}", t_forced_s);
    println!("S7B0C_V16_OTHER_RAW {}", other_player_json(&other));
    assert!(
        other.layers_ok && other.path_ok && !other.actual_hard
            && other.other_player_y_m.abs() >= 0.20 - 1e-9,
        "forced other-player fixture invalid: {other:?}"
    );
    // Collection completeness is tested before any gate assert.
    assert_eq!(arms_seen.len(), 7, "arms_collected != 7");
    assert_eq!(raw_files, 21, "raw_files != 21");
    assert_eq!(forced.len(), 6, "forced_levels_collected != 6");
    assert!(panics.is_empty(), "arm panics after collection: {panics:?}");
    assert!(
        forced.iter().all(|f| f.pass),
        "forced lateral levels must pass the fixture gates"
    );
    let report = evaluate_pilot_gates(&arm_docs, (arms_seen.len(), raw_files, forced.len() as u64));
    assert!(
        report.stops.is_empty(),
        "pilot STOP after collection: {:?}",
        report.stops
    );
}

/// Calibration 6801–6840 + sentinel 6880 (A16/C16).
#[test]
#[ignore]
fn s7b0c_v16_calibration_6801_6840_6880() {
    let dur = duration_from_env();
    for cand in [Candidate::A16, Candidate::C16] {
        let main = run_window(cand, 6801..=6840, dur);
        assert_eq!(main.len(), 40);
        let sentinel = run_window(cand, 6880..=6880, dur);
        assert_eq!(sentinel.len(), 1);
    }
}

/// Selection 6901–6940 (A16 → C16, B16 negative control).
#[test]
#[ignore]
fn s7b0c_v16_selection_6901_6940() {
    let dur = duration_from_env();
    for cand in [Candidate::A16, Candidate::C16, Candidate::B16] {
        let main = run_window(cand, 6901..=6940, dur);
        assert_eq!(main.len(), 40);
    }
}

/// Extension 6941–6980 is selection-only: rerun 6901–6980 together; the two
/// strata are reported separately and satisfy the pooled x2 floors.
#[test]
#[ignore]
fn s7b0c_v16_extension_6941_6980() {
    let dur = duration_from_env();
    for cand in [Candidate::A16, Candidate::C16, Candidate::B16] {
        let all = run_window(cand, 6901..=6980, dur);
        assert_eq!(all.len(), 80, "extension rerun must cover 6901-6980");
        let (sel, ext): (Vec<_>, Vec<_>) =
            all.iter().partition(|s| (6901..=6940).contains(&s.seed));
        assert_eq!(sel.len(), 40);
        assert_eq!(ext.len(), 40);
    }
}

/// Terminal 7001–7200 (selected candidate only, passed via env).
#[test]
#[ignore]
fn s7b0c_v16_terminal_7001_7200() {
    let dur = duration_from_env();
    let cands = candidates_from_env(&[]);
    assert_eq!(cands.len(), 1, "terminal runs the selected candidate only");
    let got = run_window(cands[0], 7001..=7200, dur);
    assert_eq!(got.len(), 200);
}

// ===== unit self-tests / mutations =====

#[cfg(test)]
mod selftests {
    use super::*;

    /// Serializes selftests that mutate process-global environment variables.
    /// `cargo test` runs test functions on parallel threads and the probe header
    /// and injection switches are read through `std::env`, so writers must not
    /// interleave. Poisoning is recovered: a failing test still releases the
    /// serial guard for the remaining tests.
    static ENV_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn env_guard() -> std::sync::MutexGuard<'static, ()> {
        ENV_MUTEX
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn s7b0c_v16_k_i_c_track_full_fixture_table() {
        // Full r1 §4.2 fixture states; displayed K omits +KIN_EPS, margins >0.01.
        let sc = CARRIER_SPEED_MS;
        let cases: [(f64, f64, f64, f64, f64, f64); 10] = [
            (0.0, 2.2, 2.2, 0.1, 10.0, 0.916720331184),
            (1.732051, 1.0, 2.000000167, 0.0, 10.0, 0.594845344204),
            (0.0, 0.65, 0.65, 0.0, 10.0, 0.471603143684),
            (0.0, 0.75, 0.75, 0.0, 10.0, 0.482540643684),
            (1.732050807569, 1.0, 2.0, 0.0, 10.0, 0.594845331184),
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.065),
            (9.447221813845593, 1.0, 9.5, 0.0, 2.0, 1.180782831184),
            (5.0, 0.1, 5.000999900010, 0.0, 2.0, 0.477665642903),
            (
                4.989312361572114,
                -0.326744791333684,
                5.0,
                0.1,
                0.5,
                0.481660631274,
            ),
            (
                9.487969628403047,
                0.477945949351341,
                9.5,
                0.2,
                2.0,
                0.993320840468,
            ),
        ];
        for (v0x, v0y, v, offset, rem, want) in cases {
            let v_actual: f64 = (v0x * v0x + v0y * v0y).sqrt();
            assert!(
                (v_actual - v).abs() < 1e-9,
                "fixture v mismatch {v_actual} vs {v}"
            );
            let got = k_i_v16(offset, v0y, v, rem, sc);
            assert!(
                (got - (want + KIN_EPS)).abs() < 1e-9,
                "K_i({v0x},{v0y},{offset},{rem})={got} want {}",
                want + KIN_EPS
            );
        }
        // A_LAT swap is red: 2.2*2.2/(2*A_LAT) instead of A_BRAKE.
        let k_lat = 0.1 + 2.2 * 2.2 / (2.0 * motion::A_LAT) + c_track(10.0, sc) + C_DISC + KIN_EPS;
        assert!((k_lat - 0.910903023492).abs() < 1e-9);
        assert!(0.913 > k_lat && 0.913 <= k_i_v16(0.1, 2.2, 2.2, 10.0, sc));
        // A_MAX denominator mutation is not the v16 formula.
        let k_amax = 0.1 + 2.2 * 2.2 / (2.0 * 8.0) + c_track(10.0, sc) + C_DISC + KIN_EPS;
        assert!((k_amax - 0.841095331184).abs() < 1e-9);
        assert!(k_amax < k_i_v16(0.1, 2.2, 2.2, 10.0, sc));
        // C_DISC omission oracle: 0.851720331184 fails the kin=0.900 fixture.
        let k_no_disc = 0.1 + 2.2 * 2.2 / (2.0 * motion::A_BRAKE)
            + c_track(10.0, sc)
            + KIN_EPS;
        assert!((k_no_disc - (0.851720331184 + KIN_EPS)).abs() < 1e-9);
        assert!(0.900 > k_no_disc && 0.900 <= k_i_v16(0.1, 2.2, 2.2, 10.0, sc));
        // Exact joint boundary for the v0y=0.65 fixture: K+0.10=0.571603143684.
        let k_joint = k_i_v16(0.0, 0.65, 0.65, 10.0, sc) + CARRIER_Y_CAP_M;
        assert!((k_joint - (0.571603143684 + KIN_EPS)).abs() < 1e-9);
        assert!(joint_bound(0.45, 0.09, k_i_v16(0.0, 0.65, 0.65, 10.0, sc)));
        assert!(!joint_bound(0.50, 0.09, k_i_v16(0.0, 0.65, 0.65, 10.0, sc)));
        // C_TRACK from the [P1] constant + ALIGN_THRESH: 5*0.5*sin(0.15).
        assert!((c_track(10.0, sc) - 0.373595331184).abs() < 1e-9);
        assert!((c_track(0.0, sc)).abs() < 1e-12);
        // v_cap rem envelope.
        // `v_cap` is min(V_MAX, mode.speed_cap=5.0, sqrt(...)); at rem=7.050781
        // the sqrt term reaches V_MAX but the carrier speed cap remains 5.0.
        assert!((v_cap(7.050781, sc) - sc).abs() < 1e-12);
        assert!((v_cap(0.5, sc) - (12.8f64 * 0.5).sqrt()).abs() < 1e-12);
    }

    #[test]
    fn s7b0c_v16_g8_operators_and_layers() {
        // G8.1/G8.2 boundaries.
        assert!(0.29 <= END_SHOT_Y_MAX && 0.31 > END_SHOT_Y_MAX);
        assert!(0.24 <= NO_SEP_END_MAX && 0.26 > NO_SEP_END_MAX);
        // G8.5 hard path checks on actual and carrier-only reference.
        assert!(0.59 <= MAX_ABS_Y_MAX && 0.61 > MAX_ABS_Y_MAX);
        assert!(MAX_ABS_Y_NO_SEP_DIAG == 0.30);
        // 0.165 is a report threshold: the relative value has no pass/fail.
        let rel = 0.20;
        assert!(rel > Y_SEP_ALLOW_M);
        // G8.4 three distinct operators.
        let carrier_ok = |v: f64| v <= CARRIER_Y_CAP_M + KIN_EPS;
        let total_ok = |v: f64| v.abs() <= SEP_PUSH_Y_GUARD + KIN_EPS;
        assert!(carrier_ok(0.09) && !carrier_ok(0.11));
        assert!(total_ok(0.79) && !total_ok(0.81));
        assert!(joint_bound(0.45, 0.09, 0.4716));
        // Fabricated sum 0.59 with carrier 0.09 fails (K+0.10=0.571603).
        assert!(!joint_bound(0.50, 0.09, 0.471603143684));
        // 6882 drive 7 decision 1 closure (signed carrier net, unsigned aggregate).
        let total: f64 = -0.216415866;
        let carrier_net: f64 = 0.001992111;
        let teammate: f64 = -0.014608817;
        let aggregate: f64 = 0.013112626;
        let other = total - carrier_net - teammate;
        assert!((other - -0.203799160).abs() < 1e-9);
        assert!((aggregate - 0.013112626).abs() < 1e-12);
        // Feeding the total to the carrier gate is red.
        assert!(carrier_ok(aggregate) && !carrier_ok(total.abs()));
        // Using the unsigned aggregate as the signed layer gives other=-0.214920.
        let wrong_other = total - aggregate.abs() - teammate;
        assert!((wrong_other - -0.214920).abs() < 1e-6);
        assert!((wrong_other - other).abs() > 1e-3);
        // 1e-12 projection filter semantics (numeric, not trigger).
        assert!(1e-13 <= PROJECTION_EPS_M);
        assert!(1e-11 > PROJECTION_EPS_M);
        // Layer materiality is report-only; no MATERIAL_LAYER_RESIDUAL gate.
        assert!(MATERIAL_PAIR_RESIDUAL_M == 1e-6);
    }

    #[test]
    fn s7b0c_v16_g3_exact_predicate_and_pool() {
        // first movement excluded
        assert!(!g3_eligible(0, 2, 25.0, false, None, 5.0, false, 12));
        // rem <= band excluded; 4.25 included
        assert!(!g3_eligible(1, 3, 4.15, false, None, 5.0, false, 12));
        assert!(g3_eligible(1, 3, 4.25, false, None, 5.0, false, 12));
        // first-cap exclusion
        assert!(!g3_eligible(2, 4, 25.0, false, Some(4), 5.0, false, 12));
        assert!(g3_eligible(2, 5, 25.0, false, Some(4), 5.0, false, 12));
        // high-start exclusion
        assert!(!g3_eligible(1, 3, 25.0, false, None, 5.0 + 2e-6, false, 12));
        assert!(g3_eligible(
            1,
            3,
            25.0,
            false,
            None,
            5.0 + 0.5e-6,
            false,
            12
        ));
        // exhausted: last movement decision (entry_decision_index-1) excluded.
        assert!(!g3_eligible(9, 10, 25.0, false, None, 5.0, true, 11));
        assert!(g3_eligible(8, 9, 25.0, false, None, 5.0, true, 11));
        // Whole-drive exclusion is rejected: other movement decisions stay.
        assert!(g3_eligible(2, 3, 25.0, false, None, 5.0, true, 11));
        // pooled thresholds
        let ratios = [1.0; 10];
        assert!(g3_pooled_pass(&ratios));
        let bad = [0.741; 10];
        assert!(!g3_pooled_pass(&bad));
        assert!(b16_direction_fail(&bad));
        assert!(!b16_direction_fail(&ratios));
        // n<10 is inconclusive/not a pass.
        assert!(!g3_pooled_pass(&[1.0; 9]));
        // n<10 is inconclusive, not a direction pass: the caller emits a
        // separate STOP; the direction predicate itself is false.
        assert!(!b16_direction_fail(&[0.741; 9]));
        // per-seed review condition (wide 0.80), not a gate.
        assert!(0.79 < G3_PER_SEED_REVIEW_MEDIAN);
        assert!(0.81 > G3_PER_SEED_REVIEW_MEDIAN);
    }

    fn m1_step_once(
        pos: (f64, f64),
        vel: (f64, f64),
        heading: f64,
        target: (f64, f64),
        speed_cap: f64,
    ) -> (motion::StepOutcome, motion::V16DecisionStats) {
        let mut state = MotionState {
            pos_m: pos,
            vel_mps: vel,
            heading,
            mode: MotionMode::Hold,
        };
        let _ = speed_cap;
        motion::s7b0c_v16_configure(true, 0, motion::V16AlignMode::M1, ALIGN_THRESH, true);
        let mut states = [state; 22];
        states[0] = state;
        let mut targets: [Option<Target>; 22] = [None; 22];
        targets[0] = Some(Target { pos_m: target });
        let mut active = [false; 22];
        active[0] = true;
        let prec = [true; 22];
        let mut remaining = DECISION_DT;
        while remaining > 1e-12 {
            let step = remaining.min(motion::SIM_DT);
            let _ = motion::integrate_substeps_masked_ex_flags(
                &mut states,
                step,
                &targets,
                &active,
                &prec,
                motion::SEPARATION_PREDICT_EXTRA_ITERS,
                true,
                motion::SolverSegmentFlags {
                    probe_carrier: 0,
                    carrier_precision: true,
                },
            );
            remaining -= step;
        }
        let stats = motion::s7b0c_v16_take_stats();
        motion::s7b0c_v16_clear();
        state = states[0];
        let _ = state;
        // Record the last step for law checks via a fresh one-substep probe.
        motion::s7b0c_v16_configure(true, 0, motion::V16AlignMode::M1, ALIGN_THRESH, true);
        let out = motion::s7b0c_v16_step_m1_for_test(
            &MotionState {
                pos_m: pos,
                vel_mps: vel,
                heading,
                mode: MotionMode::Hold,
            },
            target,
            motion::SIM_DT,
            true,
        );
        motion::s7b0c_v16_clear();
        (out, stats)
    }

    #[test]
    fn s7b0c_v16_m1_phase_law() {
        // Misaligned at 3 m/s: Phase A, v_des=0 regardless of speed, no turn.
        let (out_a, stats_a) = m1_step_once(
            (50.0, 34.0),
            (3.0 * 0.5f64.cos(), 3.0 * 0.5f64.sin()),
            0.5,
            (60.0, 34.0),
            CARRIER_SPEED_MS,
        );
        assert_eq!(out_a.v_des, 0.0, "phase A v_des=0");
        assert!(!out_a.turn_allowed, "phase A no turn");
        assert!(
            speed_of(&out_a.state) > 0.0,
            "no velocity zeroing in Phase A"
        );
        assert!(
            (out_a.state.heading - 0.5).abs() < 1e-12,
            "Phase A holds the heading (brake straight)"
        );
        assert!(stats_a.phase_first == 1, "heading 0.5 @3 m/s is Phase A");
        assert!(stats_a.align_active);
        assert!(stats_a.turn_phase_speed_max <= motion::V_EPS + KIN_EPS);
        assert!(stats_a.align_transitions <= 4);
        // Misaligned at low speed: Phase B turns in place at speed <= V_EPS.
        let (out_b, stats_b) = m1_step_once(
            (50.0, 34.0),
            (5e-4 * 2.5f64.cos(), 5e-4 * 2.5f64.sin()),
            2.5,
            (60.0, 34.0),
            CARRIER_SPEED_MS,
        );
        assert_eq!(out_b.v_des, 0.0);
        assert!(out_b.turn_allowed, "phase B turn allowed");
        assert!(
            stats_b.phase_first == 2,
            "low-speed misalignment is Phase B"
        );
        assert!(stats_b.turn_phase_speed_max <= motion::V_EPS + KIN_EPS);
        assert!(stats_b.turn_phase_speed_max > 0.0, "phase B actually turns");
        // Aligned travel: Phase C, no explicit turn.
        let (out_c, stats_c) = m1_step_once(
            (50.0, 34.0),
            (3.0, 0.0),
            0.0,
            (60.0, 34.0),
            CARRIER_SPEED_MS,
        );
        assert!(out_c.v_des > 0.0, "phase C accelerates");
        assert!(!out_c.turn_allowed, "phase C no turn");
        assert!(stats_c.phase_first == 3);
        assert_eq!(stats_c.turn_phase_speed_max, 0.0);
        assert!(
            (out_c.state.heading - 0.0).abs() < 1e-12,
            "Phase C does not teleport the heading"
        );
        // Positive control #3: Phase C at 5 m/s with a target-direction error
        // within ALIGN_THRESH must hold the heading and command no turn.
        let target_err = (60.0, 34.0 + 10.0 * 0.1f64.tan());
        let (out_c2, stats_c2) =
            m1_step_once((50.0, 34.0), (5.0, 0.0), 0.0, target_err, CARRIER_SPEED_MS);
        assert!(stats_c2.phase_first == 3);
        assert!(!out_c2.turn_allowed);
        assert!(
            (out_c2.state.heading - 0.0).abs() < 1e-12,
            "Phase C must hold heading with a 0.1 rad target-direction error"
        );
        assert_eq!(stats_c2.turn_phase_speed_max, 0.0);
        // A speed>V_REVERSE-gated align mutation would not brake at 3 m/s with a
        // heading error; the M1 property is the speed-independent v_des=0 above.
        assert!(ALIGN_HYST == 0.0);
        assert!(OMEGA_ALIGN == 4.0);
    }

    #[test]
    fn s7b0c_v16_decomposition_and_layer_distinct_fields() {
        let start: f64 = 10.0;
        let nominal: f64 = 10.1;
        let actual: f64 = 10.15;
        let kin = nominal - start;
        let sep = actual - nominal;
        let r1 = actual - start;
        assert!((kin - 0.1).abs() < 1e-12);
        assert!((sep - 0.05).abs() < 1e-12);
        assert!((r1 - (kin + sep)).abs() < 1e-12);
        // v12 bug: sep=actual-start, kin=0 is red.
        assert!((actual - start - sep).abs() > 1e-12);
        // Signed layers and the unsigned aggregate are distinct.
        let carrier_layer: f64 = 0.001992;
        let teammate: f64 = -0.014609;
        let total: f64 = -0.216416;
        let other = total - carrier_layer - teammate;
        assert!((other - -0.203799).abs() < 1e-6);
        assert!((total.abs() - 0.013113).abs() > 0.1);
    }

    fn s1_fixture(
        carrier_m: (f64, f64),
        teammate_m: (f64, f64),
        vel: (f64, f64),
    ) -> motion::S1DecisionState {
        let mut states = [MotionState {
            pos_m: (50.0, 34.0),
            vel_mps: (0.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Hold,
        }; 22];
        states[0].pos_m = carrier_m;
        states[0].vel_mps = vel;
        states[1].pos_m = teammate_m;
        states[1].vel_mps = vel;
        let mut targets: [Option<Target>; 22] = [None; 22];
        targets[0] = Some(Target { pos_m: carrier_m });
        targets[1] = Some(Target { pos_m: teammate_m });
        let mut active = [false; 22];
        active[0] = true;
        active[1] = true;
        let precision = [false; 22];
        motion::s7b0c_s1_configure(
            true,
            0,
            CARRIER_SHARE,
            CARRIER_Y_CAP_STEP_M,
            CARRIER_Y_CAP_M,
            None,
        );
        let _ = motion::integrate_substeps_masked_ex_flags(
            &mut states,
            0.5,
            &targets,
            &active,
            &precision,
            motion::SEPARATION_PREDICT_EXTRA_ITERS,
            true,
            motion::SolverSegmentFlags {
                probe_carrier: 0,
                carrier_precision: true,
            },
        );
        let s1 = motion::s7b0c_s1_take_decision_state();
        motion::s7b0c_s1_clear();
        s1
    }

    #[test]
    fn s7b0c_v16_s1_actual_vs_predicted_and_unique_semantics() {
        let s1 = s1_fixture((50.0, 34.0), (50.0, 36.55), (5.0, 0.0));
        assert!(!s1.records.is_empty(), "carrier pair must trigger");
        for p in &s1.records {
            assert!(p.pair_t_close_raw_s.is_finite(), "raw t* is unclamped");
            assert!(
                !p.pair_within_horizon || p.pair_t_close_raw_s >= 0.0,
                "in-horizon implies t*>=0"
            );
            assert!(p.pair_horizon_s > 0.0 && p.pair_horizon_s <= DECISION_DT + 1e-12);
            assert!(p.pair_d_actual_min_m.is_finite(), "actual integrated min");
            assert!(p.pair_d_actual_min_m >= SAME_TEAM_MIN_DIST_M - 1e-9);
            assert!(!p.pair_actual_hard);
            assert!(p.pair_post_pred_m.is_finite());
            assert_eq!(
                p.pair_unresolved,
                p.pair_post_pred_m < SAME_TEAM_MIN_DIST_M - 1e-9
            );
            let predicted = p.pair_within_horizon
                && p.pair_d_pred_in_horizon_m < SAME_TEAM_MIN_DIST_M - 1e-9
                && p.pair_unresolved;
            assert_eq!(p.pair_predicted_hard, predicted);
            assert!(!p.material_residual || p.clip_remainder_residual_m > MATERIAL_PAIR_RESIDUAL_M);
        }
        // Actual hard pair: integrated positions 2.0 m apart.
        let hard = s1_fixture((50.0, 34.0), (50.0, 36.0), (0.0, 0.0));
        assert!(
            hard.records.iter().any(|p| p.pair_actual_hard),
            "2.0 m actual pair must be hard"
        );
        // Unique counting: pair rows >= decision rows >= unique pairs.
        let rows = hard.records.len();
        let decision_rows = {
            let mut s = std::collections::BTreeSet::new();
            for p in &hard.records {
                s.insert(if p.a < p.b { (p.a, p.b) } else { (p.b, p.a) });
            }
            s.len()
        };
        assert!(rows >= decision_rows && decision_rows >= 1);
        // Future predicted is report-only: a pair with closest approach beyond
        // the horizon is classified as future when distance <2.2.
        for p in &hard.records {
            if p.pair_t_close_raw_s > p.pair_horizon_s
                && p.pair_d_close_pred_m < SAME_TEAM_MIN_DIST_M - 1e-9
            {
                assert!(p.pair_future_predicted);
            }
        }
    }

    #[test]
    fn s7b0c_v16_s1_multiteration_finalize_recomputes_predicted() {
        // Three close same-team players around the carrier force multiple
        // Gauss-Seidel pair merges. The predicted t*/d_pred fields must be the
        // FINAL planned-state values, not the first iteration's.
        let mut states = [MotionState {
            pos_m: (50.0, 34.0),
            vel_mps: (5.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Hold,
        }; 22];
        states[1].pos_m = (50.0, 36.55);
        states[2].pos_m = (52.55, 34.0);
        states[3].pos_m = (48.0, 34.6);
        for i in 1..4 {
            states[i].vel_mps = (5.0, 0.0);
        }
        let mut targets: [Option<Target>; 22] = [None; 22];
        for i in 0..4 {
            targets[i] = Some(Target {
                pos_m: (states[i].pos_m.0 + 2.5, states[i].pos_m.1),
            });
        }
        let mut active = [false; 22];
        for i in 0..4 {
            active[i] = true;
        }
        let prec = [true; 22];
        motion::s7b0c_s1_configure(
            true,
            0,
            CARRIER_SHARE,
            CARRIER_Y_CAP_STEP_M,
            CARRIER_Y_CAP_M,
            None,
        );
        let _ = motion::integrate_substeps_masked_ex_flags(
            &mut states,
            DECISION_DT,
            &targets,
            &active,
            &prec,
            motion::SEPARATION_PREDICT_EXTRA_ITERS,
            true,
            motion::SolverSegmentFlags {
                probe_carrier: 0,
                carrier_precision: true,
            },
        );
        let s1 = motion::s7b0c_s1_take_decision_state();
        motion::s7b0c_s1_clear();
        assert!(s1.records.len() >= 3, "three carrier pairs expected");
        assert!(
            s1.merge_count > 0,
            "multi-iteration fixture must merge pair records"
        );
        for p in &s1.records {
            let (fin_pos, fin_vel) = s1
                .final_planned_by_substep
                .get(p.substep)
                .expect("final planned state for substep");
            let rel_p = (
                fin_pos[p.b].0 - fin_pos[p.a].0,
                fin_pos[p.b].1 - fin_pos[p.a].1,
            );
            let rel_v = (
                fin_vel[p.b].0 - fin_vel[p.a].0,
                fin_vel[p.b].1 - fin_vel[p.a].1,
            );
            let vv = rel_v.0 * rel_v.0 + rel_v.1 * rel_v.1;
            let t_raw = if vv <= 1e-18 {
                0.0
            } else {
                -(rel_p.0 * rel_v.0 + rel_p.1 * rel_v.1) / vv
            };
            let d_close = {
                let x = rel_p.0 + rel_v.0 * t_raw;
                let y = rel_p.1 + rel_v.1 * t_raw;
                (x * x + y * y).sqrt()
            };
            let t_post = t_raw.clamp(0.0, p.pair_horizon_s);
            let d_post = {
                let x = rel_p.0 + rel_v.0 * t_post;
                let y = rel_p.1 + rel_v.1 * t_post;
                (x * x + y * y).sqrt()
            };
            assert!((p.pair_t_close_raw_s - t_raw).abs() < 1e-12);
            assert!((p.pair_d_close_pred_m - d_close).abs() < 1e-12);
            assert!((p.pair_d_pred_in_horizon_m - d_post).abs() < 1e-12);
            assert_eq!(
                p.pair_within_horizon,
                t_raw >= 0.0 && t_raw <= p.pair_horizon_s
            );
        }
    }

    #[test]
    fn s7b0c_v16_window_rec_pair_gate_and_unique_keys() {
        fn window_with(pairs: Vec<motion::S1PairRecord>) -> WindowRec {
            WindowRec {
                t: 35.0,
                class: "hold".to_string(),
                cleared: false,
                rng_before_segment: 0,
                rng_after_segment: 0,
                zero_rng_ok: true,
                shared_calls_delta: 1,
                beats_delta: 1,
                legacy_emits_delta: 0,
                min_margin: 0.01,
                min_swept: 2.20,
                projection_triggers: 0,
                constraint_infeasible_count: 0,
                endpoint_min_margin: 0.0,
                carrier_end_y: 34.05,
                segment_ran: true,
                carrier_y_aggregate_m: 0.09,
                carrier_y_net_m: 0.0,
                carrier_share_0_12_count: 1,
                carrier_share_0_absorbed_count: 0,
                carrier_prediction_pairs: pairs.len() as u64,
                pair_infeasible: false,
                cap_violation: false,
                fallback_0_5_count: 0,
                pairs,
                ..WindowRec::default()
            }
        }
        let good = motion::S1PairRecord {
            a: 0,
            b: 1,
            pair_t_close_raw_s: 0.2,
            pair_horizon_s: 0.4,
            pair_d_close_pred_m: 2.6,
            pair_d_pred_in_horizon_m: 2.6,
            pair_d_actual_min_m: 2.6,
            pair_post_pred_m: 2.6,
            pair_within_horizon: true,
            pre_share_vec_m: (0.0, -0.02),
            carrier_share: CARRIER_SHARE,
            carrier_delta_m: (0.0, 0.001),
            ..Default::default()
        };
        let mut d_ok = DriveRec::default();
        d_ok.y_entry = 34.0;
        d_ok.entry = true;
        d_ok.complete = true;
        d_ok.window_recs.push(window_with(vec![good.clone()]));
        let s_ok = build_summary(
            1,
            Candidate::A16,
            &Collector {
                seed: 1,
                drives: vec![d_ok.clone()],
                ..Collector::default()
            },
        );
        assert_eq!(s_ok.window_pair_rows, 1);
        assert_eq!(s_ok.window_actual_hard, 0);
        assert_eq!(s_ok.window_predicted_hard, 0);
        assert_eq!(s_ok.pair_rows, 1);
        assert_eq!(s_ok.pair_decision_rows, 1);
        // Red window pair: actual/predicted hard must reach the seed counters.
        let mut bad = good.clone();
        bad.pair_actual_hard = true;
        bad.pair_predicted_hard = true;
        bad.pair_unresolved = true;
        bad.pair_infeasible = true;
        let mut d_bad = DriveRec::default();
        d_bad.y_entry = 34.0;
        d_bad.entry = true;
        d_bad.complete = true;
        d_bad.window_recs.push(window_with(vec![bad]));
        let s_bad = build_summary(
            2,
            Candidate::A16,
            &Collector {
                seed: 2,
                drives: vec![d_bad],
                ..Collector::default()
            },
        );
        assert_eq!(s_bad.window_pair_rows, 1);
        assert_eq!(s_bad.window_actual_hard, 1);
        assert_eq!(s_bad.window_predicted_hard, 1);
        assert!(s_bad.pair_actual_hard >= 1);
        assert!(s_bad.pair_predicted_hard >= 1);
        // Window remainder-sign red fixture (raw carrier request is -y).
        let mut signbad = good.clone();
        signbad.cap_clipped = true;
        signbad.teammate_y_remainder_sign = -1.0; // want +1
        let mut d_sign = DriveRec::default();
        d_sign.y_entry = 34.0;
        d_sign.entry = true;
        d_sign.complete = true;
        d_sign.window_recs.push(window_with(vec![signbad]));
        let s_sign = build_summary(
            3,
            Candidate::A16,
            &Collector {
                seed: 3,
                drives: vec![d_sign],
                ..Collector::default()
            },
        );
        assert_eq!(s_sign.pair_sign_failures, 1);
        // Window unique keys are drive-scoped, not the literal "window".
        let _env = env_guard();
        std::env::set_var("S7B0C_V16_PROBE_COMMIT", "c");
        std::env::set_var("S7B0C_V16_PROBE_TREE", "t");
        std::env::set_var("S7B0C_V16_MANIFEST", "m");
        let json = summary_json(&s_ok, &[d_ok]);
        assert!(
            json.contains("\"pair_decision_key\":\"0:window0:0-1\""),
            "window pair decision key must be unique: {json}"
        );
        assert!(
            json.contains("\"pair_unique_key\":\"0:0-1\""),
            "window pair unique key must be drive-scoped"
        );
        assert!(!json.contains("\"pair_decision_key\":\"window\""));
        std::env::remove_var("S7B0C_V16_PROBE_COMMIT");
        std::env::remove_var("S7B0C_V16_PROBE_TREE");
        std::env::remove_var("S7B0C_V16_MANIFEST");
    }

    #[test]
    fn s7b0c_v16_incomplete_drive_path_checks() {
        let mut d = DriveRec::default();
        d.y_entry = 34.0;
        d.entry = true;
        d.complete = false;
        d.reference.end_y = 34.40; // no_sep_end 0.40
        d.reference.beat_y = vec![34.90];
        let mut dec = DecisionRec::default();
        dec.movement = true;
        dec.has_end = true;
        dec.decision_idx = 2;
        dec.raw_actual_end_y = 34.90;
        dec.ref_beat_y = 34.90;
        dec.sep_push_y_pre_exemption = 0.0;
        dec.pair_rows = 0;
        dec.unique_pairs = 0;
        d.decisions.push(dec);
        let s = build_summary(
            1,
            Candidate::A16,
            &Collector {
                seed: 1,
                drives: vec![d],
                ..Collector::default()
            },
        );
        assert_eq!(s.g8_nosep_failures, 1, "no_sep applies to incomplete drives");
        assert!(
            s.g8_max_abs_y_failures >= 1,
            "actual path applies to incomplete drives"
        );
        assert!(
            s.g8_max_abs_y_no_sep_failures >= 1,
            "reference path applies to incomplete drives"
        );
        assert_eq!(s.g8_end_failures, 0, "G8.1 remains completed-drive only");
    }

    #[test]
    fn s7b0c_v16_reference_per_beat_and_mutation() {
        let start = MotionState {
            pos_m: (50.0, 34.0),
            vel_mps: (5.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Hold,
        };
        let r = reference_drive(&start, 20.0, Candidate::A16, 1.0, 34.0);
        assert!(r.m1_flags, "reference must carry M1 align/y_entry flags");
        assert!(!r.beat_y.is_empty(), "per-beat ref_beat_y required");
        assert!(r.beat_y.iter().all(|y| y.is_finite()));
        assert!(r.end_y.is_finite());
        // A default/current-y reference would re-anchor and miss y_entry; the M1
        // reference targets absolute y_entry. Trivial y here: the mutation check is
        // the explicit flags + per-beat vector, not a re-anchored scalar.
        let mut d = DecisionRec::default();
        d.movement = true;
        d.has_end = true;
        d.decision_idx = 1;
        d.ref_beat_y = r.beat_y.first().copied().unwrap_or(f64::NAN);
        assert!(d.ref_beat_y.is_finite());
        // Missing per-beat reference is STOP evidence.
        let mut dd = DriveRec::default();
        dd.y_entry = 34.0;
        dd.entry = true;
        dd.complete = true;
        let mut dec = DecisionRec::default();
        dec.movement = true;
        dec.has_end = true;
        dec.decision_idx = 1;
        dec.ref_beat_y = f64::NAN;
        dd.decisions.push(dec);
        let s = build_summary(
            1,
            Candidate::A16,
            &Collector {
                seed: 1,
                drives: vec![dd],
                ..Collector::default()
            },
        );
        assert!(s.missing_ref_beat, "missing per-beat reference must be red");
    }

    #[test]
    fn s7b0c_v16_collection_first_test_the_test_and_env_refusal() {
        let _env = env_guard();
        // Synthetic seven-arm (three seeds each) + six-level forced collection.
        let mut docs = Vec::new();
        for arm in Candidate::all() {
            for seed in [6841u64, 6842, 6843] {
                let mut s = SeedSummary {
                    seed,
                    candidate: arm.id().to_string(),
                    drives: 3,
                    movement_decisions: 3,
                    pass_caught_drives: 1,
                    open_play_drives: 1,
                    natural_contacts: 1,
                    carrier_share_0_12_count: 1,
                    carrier_prediction_pairs: 1,
                    ..SeedSummary::default()
                };
                let ratio = if matches!(arm, Candidate::B16) {
                    0.741
                } else {
                    1.0
                };
                s.g3_ratios = vec![ratio; 10];
                docs.push((arm, s));
            }
        }
        assert_eq!(docs.len(), 21);
        let forced: Vec<ForcedLevelRec> = FORCED_VY0_LEVELS
            .iter()
            .map(|v| ForcedLevelRec {
                level: *v,
                pass: true,
                ..ForcedLevelRec::default()
            })
            .collect();
        assert_eq!(forced.len(), 6);
        std::env::set_var("S7B0C_TEST_INJECT_A16_FAIL", "1");
        let report = evaluate_pilot_gates(&docs, (7, 21, forced.len() as u64));
        std::env::remove_var("S7B0C_TEST_INJECT_A16_FAIL");
        assert!(report.collection_ok);
        assert_eq!(report.arms_collected, 7);
        assert_eq!(report.raw_files, 21);
        assert_eq!(report.forced_levels_collected, 6);
        assert!(report.b16_g3_fail, "B16 must fail the G3 direction");
        assert!(
            report
                .stops
                .iter()
                .any(|s| s == "A16:injected_gate_failure"),
            "injected A16 gate failure must be caught at gate evaluation: {:?}",
            report.stops
        );
        // Without injection the synthetic collection passes.
        let clean = evaluate_pilot_gates(&docs, (7, 21, 6));
        assert!(clean.stops.is_empty(), "{:?}", clean.stops);
        // Incomplete collection is a collection STOP, never a mechanism pass.
        let incomplete = evaluate_pilot_gates(&docs, (6, 18, 6));
        assert!(!incomplete.collection_ok);
        assert!(incomplete
            .stops
            .contains(&"collection_incomplete".to_string()));
        // The injection env is read only by gate evaluation; it is refused at the
        // stage path before any seed could run.
        std::env::set_var("S7B0C_TEST_INJECT_A16_FAIL", "1");
        assert_eq!(
            inject_env_present().as_deref(),
            Some("S7B0C_TEST_INJECT_A16_FAIL")
        );
        std::env::remove_var("S7B0C_TEST_INJECT_A16_FAIL");
        assert!(inject_env_present().is_none());
    }

    #[test]
    fn s7b0c_v16_forced_lateral_and_other_player_fixtures() {
        let forced = run_forced_control();
        assert_eq!(forced.len(), 6);
        for f in &forced {
            assert!(f.max_kin_dy <= f.max_k_i + 1e-9, "vy0={}: kin>K", f.level);
            assert!(
                f.turn_phase_speed_max <= motion::V_EPS + 1e-9,
                "vy0={}: turn",
                f.level
            );
            assert!(
                f.v_des_zero_while_misaligned,
                "vy0={}: v_des while misaligned",
                f.level
            );
            assert!(f.max_sep_push_y <= SEP_PUSH_Y_GUARD + 1e-9);
            assert!(f.max_carrier_y_aggregate_m <= CARRIER_Y_CAP_M + 1e-9);
            assert!(!f.actual_hard && !f.predicted_hard);
        }
        let other = forced_other_player_contact();
        // The fixture reports the other-player layer/total; there is no no-S1
        // reference and no relative STOP.
        println!(
            "S7B0C_V16_OTHER_PLAYER other={:.6} total={:.6} rel={:.6} over_0165={} min_pair={:.6} ids={:?}",
            other.other_player_y_m,
            other.total_sep_push_y,
            other.max_abs_y_minus_no_sep,
            other.relative_over_0165,
            other.min_actual_pair_m,
            other.min_actual_pair_ids
        );
        assert!(other.other_player_y_m.is_finite());
        assert!(other.total_sep_push_y.is_finite());
        assert!(
            other.layers_ok,
            "G8.4 layers must hold on a legal contact: {other:?}"
        );
        assert!(
            other.path_ok,
            "0.60 path-quality checks must hold: {other:?}"
        );
        assert!(
            !other.actual_hard,
            "actual pair <2.2 is a true STOP: {other:?}"
        );
        assert!(
            other.other_player_y_m.abs() >= 0.20 - 1e-9,
            "forced other-player |push| must be >=0.20: {other:?}"
        );
        assert!(other.max_abs_sep_push_y <= SEP_PUSH_Y_GUARD + KIN_EPS);
        assert!(
            other.relative_over_0165,
            "the old carrier-only relative reading must exceed 0.165 (report-only): {other:?}"
        );
    }

    #[test]
    fn s7b0c_v16_source_guard_and_path_identity() {
        let src = include_str!("lib.rs");
        let cut = src
            .find("#[cfg(test)]\nmod tests {")
            .expect("missing test module marker");
        let prod = &src[..cut];
        let test_only = &src[cut..];
        let mut prod_calls = 0usize;
        let mut at = 0usize;
        while let Some(i) = prod[at..].find("start_shot_setup(") {
            let pos = at + i;
            let is_definition = prod[..pos].ends_with("fn ");
            if !is_definition {
                let window: String = prod[pos..].chars().take(700).collect();
                prod_calls += 1;
                assert_eq!(
                    window.matches("s7b0c_probe_v16::on_drive_start").count(),
                    1,
                    "production start_shot_setup call at byte {pos} must have exactly one v16 hook"
                );
            }
            at = pos + "start_shot_setup(".len();
        }
        assert_eq!(prod_calls, 4, "four production call sites");
        assert_eq!(
            test_only.matches("s7b0c_probe_v16::on_drive_start").count(),
            0,
            "test-only fixtures must not be v16-hooked"
        );
        let probe_src = include_str!("s7b0c_probe_v16.rs");
        let pre = probe_src
            .split("#[cfg(test)]\nmod selftests")
            .next()
            .expect("selftests marker");
        assert_eq!(
            pre.matches("crate::match_events_with_probe(").count(),
            1,
            "all stages share exactly one match path"
        );
        for stage in [
            "s7b0c_v16_pilot_6841_6843",
            "s7b0c_v16_calibration_6801_6840_6880",
            "s7b0c_v16_selection_6901_6940",
            "s7b0c_v16_terminal_7001_7200",
        ] {
            assert!(probe_src.contains(stage));
        }
        assert_eq!(
            pre.matches("crate::integrate_shot_setup_segment(").count(),
            0
        );
        assert!(pre.matches("run_window(").count() >= 5);
    }

    #[test]
    fn s7b0c_v16_default_off_and_pass_caught_origin() {
        set_run(RunConfig {
            active: false,
            candidate: Candidate::A16,
            duration: 5400.0,
        });
        let lineup = crate::default_lineup();
        let mut st = MatchState::new(&lineup);
        let before = st.shot_setup_mode;
        on_match_start(7, &mut st);
        assert_eq!(st.shot_setup_mode, before);
        assert_eq!(st.shot_setup_mode, crate::ShotSetupMode::Off);
        assert!(!st.shot_setup_probe_carrier_precision);
        assert!(!st.shot_setup_probe_swept_light);

        set_run(RunConfig {
            active: true,
            candidate: Candidate::A16,
            duration: 100.0,
        });
        let mut st = MatchState::new(&lineup);
        st.segment_mode = true;
        on_match_start(11, &mut st);
        let cid = st.carrier as usize;
        crate::set_player_pos_norm(&mut st, cid, (0.5, 0.5));
        crate::start_shot_setup(&mut st, 3.0, false);
        on_drive_start(&st, 0.5, 3.0, false, "pass_caught");
        let origin = COLLECTOR.with(|c| {
            c.borrow()
                .current
                .as_ref()
                .map(|d| d.origin.clone())
                .unwrap_or_default()
        });
        assert_eq!(origin, "pass_caught");
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            finish_drive(&mut c, false);
        });
        set_run(RunConfig {
            active: false,
            candidate: Candidate::A16,
            duration: 100.0,
        });
    }

    #[test]
    fn s7b0c_v16_a1_a2_fixture_mapping() {
        // Errata F4 mapping: A1 = y-lock only, no align; A2 = v15.1 speed-gated
        // align with the current-y target. Both are probe self-test/forced-control
        // fixtures, not stage arms.
        let y_entry = 34.0;
        let current_y = 34.4;
        assert_eq!(Candidate::A16.target_y(current_y, y_entry), y_entry);
        assert_eq!(Candidate::M1C.target_y(current_y, y_entry), y_entry);
        let state = MotionState {
            pos_m: (50.0, current_y),
            vel_mps: (3.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Hold,
        };
        // A1: no align law; a misaligned target does not brake.
        let a1_target = (60.0, y_entry);
        let plain = motion::step_motion(&state, a1_target, motion::SIM_DT, true);
        assert!(plain.v_des > 0.0, "A1 has no align/brake-first");
        // A2: legacy speed-gated align with current-y target brakes while misaligned.
        let a2_state = MotionState {
            pos_m: (50.0, current_y),
            vel_mps: (3.0, 0.0),
            heading: 0.5,
            mode: MotionMode::Hold,
        };
        let a2_target = (60.0, current_y);
        let a2 = motion::s7b0c_align_step_for_test(
            &a2_state,
            a2_target,
            motion::SIM_DT,
            true,
            ALIGN_THRESH,
        );
        assert_eq!(a2.v_des, 0.0, "A2 brakes while misaligned at speed>V_REVERSE");
        assert!(a2.state.vel_mps.0 < a2_state.vel_mps.0);
    }

    #[test]
    fn s7b0c_v16_m1_sweep_diagnostic() {
        // Probe-stage diagnostic only; it cannot change the frozen
        // ALIGN_THRESH=0.15 / ALIGN_HYST=0 settings or use stage seeds.
        let rows = run_m1_sweep_diagnostic();
        assert_eq!(rows.len(), 9);
        assert!(ALIGN_THRESH == 0.15 && ALIGN_HYST == 0.0);
        for r in &rows {
            assert!([0.10, 0.15, 0.20].contains(&r.threshold));
            assert!([0.0, 0.05, 0.10].contains(&r.hysteresis_requested));
            assert!(!r.hysteresis_applied);
            assert!(r.phase_first == 1 || r.phase_first == 3);
        }
    }

    #[test]
    fn s7b0c_v16_m1_cap_drive_level_authority() {
        // M1-cap: cumulative drive-level carrier-y authority (0.30 m); the
        // per-decision 0.10 m cap and the total 0.80 m guard are unchanged.
        motion::s7b0c_s1_set_drive_cap(Some(0.005), true);
        let mut snapshots = Vec::new();
        for _ in 0..3 {
            let _ = s1_fixture((50.0, 34.0), (50.0, 36.55), (5.0, 0.0));
            snapshots.push(motion::s7b0c_s1_drive_snapshot());
        }
        motion::s7b0c_s1_set_drive_cap(None, false);
        println!("M1_CAP_SNAPSHOTS {:?}", snapshots);
        for (net, remaining, _, _) in &snapshots {
            assert!(net.abs() <= 0.005 + KIN_EPS, "drive net {net} exceeds cap");
            assert!(*remaining >= -KIN_EPS);
        }
        let (net, _remaining, clipped, reroutes) = *snapshots.last().unwrap();
        assert!(net.abs() <= 0.005 + KIN_EPS);
        assert!(clipped || reroutes > 0, "after exhaustion requests reroute");
        let (_, rem_disabled, _, _) = motion::s7b0c_s1_drive_snapshot();
        assert!(rem_disabled.is_nan(), "drive cap disabled => NaN remaining");
        assert_eq!(Candidate::M1Cap.drive_cap(), Some(DRIVE_CARRIER_Y_CAP_M));
        assert!((D_TURN - 0.39269908169872414).abs() < 1e-12);
    }

    #[test]
    fn s7b0c_v16_probe_decision_segment_wiring_and_zero_rng() {
        set_run(RunConfig {
            active: true,
            candidate: Candidate::A16,
            duration: 100.0,
        });
        let lineup = crate::default_lineup();
        let mut st = MatchState::new(&lineup);
        st.segment_mode = true;
        on_match_start(9, &mut st);
        let cid = st.carrier as usize;
        let carrier_m = (50.0, 34.0);
        let teammate_m = (50.0, 36.55);
        crate::set_player_pos_norm(&mut st, cid, motion::metric::m_to_norm(carrier_m));
        crate::set_player_pos_norm(&mut st, 9, motion::metric::m_to_norm(teammate_m));
        crate::set_ball_pos_norm(&mut st, motion::metric::m_to_norm(carrier_m));
        crate::start_shot_setup(&mut st, 3.0, false);
        on_drive_start(&st, 0.5, 3.0, false, "open_play");
        let mut rng = SeededRng::new(9);
        let mut events = Vec::new();
        let mut obs = crate::observation::BehaviorObservationRecorder::disabled();
        on_shot_setup_decision(&mut st, &mut rng, &mut events, 0.5, &mut obs);
        let before = st.motion_probe.s7b_shot_setup_shared_calls;
        let rep = crate::integrate_shot_setup_segment(
            &mut st,
            &mut events,
            0.5,
            0.5,
            crate::ShotSetupSegmentPhase::Drive,
            true,
            false,
            motion::SweptLightMutation::None,
        );
        on_segment_done(
            &st,
            crate::ShotSetupSegmentPhase::Drive,
            0.5,
            crate::rng_state_of(&rng),
        );
        assert_eq!(
            st.motion_probe.s7b_shot_setup_shared_calls,
            before + 1,
            "one shared segment per decision"
        );
        assert!(rep.sep_dx_internal_recorded());
        COLLECTOR.with(|c| {
            let c = c.borrow();
            let d = c.current.as_ref().expect("drive recorded");
            let dec = d.decisions.last().expect("decision recorded");
            assert!(dec.has_end, "segment-end decision evidence missing");
            assert!(
                !dec.missing_nominal,
                "nominal_end_y must use M1/y_entry flags"
            );
            assert!(dec.zero_rng_ok, "shared segment must be zero-RNG");
            assert!(
                dec.ref_beat_y.is_finite(),
                "per-beat reference must be recorded"
            );
            assert!(dec.k_i.is_finite() && dec.c_track.is_finite());
            assert!(
                dec.carrier_prediction_pairs >= 1,
                "S1 pair evidence expected"
            );
            assert!(
                (dec.r1_total - (dec.kin_dy + dec.sep_push_y)).abs() <= 1e-9,
                "r1_total = kin_dy + sep_push_y"
            );
            assert_eq!(dec.align_hysteresis, ALIGN_HYST);
            assert!(dec.turn_phase_speed_max <= motion::V_EPS + KIN_EPS);
            assert_eq!(dec.projection_triggers, rep.projection_triggers);
            assert_eq!(
                dec.constraint_infeasible_count,
                rep.constraint_infeasible_count
            );
        });
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            finish_drive(&mut c, false);
        });
        set_run(RunConfig {
            active: false,
            candidate: Candidate::A16,
            duration: 100.0,
        });
        motion::s7b0c_s1_clear();
        motion::s7b0c_v16_clear();
    }

    #[test]
    fn s7b0c_v16_candidate_roles_and_raw_schema() {
        let _env = env_guard();
        assert!(Candidate::A16.selectable());
        assert!(Candidate::C16.selectable());
        assert!(!Candidate::B16.selectable() && Candidate::B16.negative_control());
        for c in [
            Candidate::M1S0,
            Candidate::M1C,
            Candidate::M1Damp,
            Candidate::M1Cap,
        ] {
            assert!(!c.selectable());
        }
        assert!(!Candidate::M1S0.s1(), "M1-s0 is the 0.5/0.5 control");
        assert_eq!(Candidate::M1Cap.drive_cap(), Some(DRIVE_CARRIER_Y_CAP_M));
        assert!(Candidate::M1C.align_mode() == motion::V16AlignMode::LegacyA2);
        assert!(Candidate::M1Damp.target_y(34.4, 34.0) > 34.0);
        assert!((Candidate::M1Damp.target_y(40.0, 34.0) - 34.10).abs() < 1e-12);
        assert!((Candidate::A16.target_x(50.0, 1.0, 3.0) - 53.0).abs() < 1e-12);
        assert!((Candidate::C16.target_x(50.0, 1.0, 30.0) - 58.0).abs() < 1e-12);
        assert!((Candidate::B16.target_x(50.0, 1.0, 30.0) - 52.5).abs() < 1e-12);

        std::env::set_var("S7B0C_V16_PROBE_COMMIT", "test-commit");
        std::env::set_var("S7B0C_V16_PROBE_TREE", "test-tree");
        std::env::set_var("S7B0C_V16_MANIFEST", "test-manifest");
        let mut d = DriveRec::default();
        d.seed = 1;
        d.candidate = Candidate::A16;
        d.origin = "pass_caught".to_string();
        d.y_entry = 34.0;
        d.entry = true;
        d.entry_dist = 2.5;
        d.entry_decision_index = 1;
        d.entry_u = 5.0;
        d.entry_by_distance = true;
        d.complete = true;
        d.reference.beat_y = vec![34.02];
        d.reference.end_y = 34.02;
        let mut dec = DecisionRec::default();
        dec.movement = true;
        dec.has_end = true;
        dec.decision_idx = 2;
        dec.start_x = 50.0;
        dec.start_y = 34.0;
        dec.target_x = 52.5;
        dec.target_y = 34.0;
        dec.end_x = 52.5;
        dec.raw_actual_end_y = 34.05;
        dec.reported_y = 34.05;
        dec.planned_dx = 2.5;
        dec.actual_dx = 2.5;
        dec.kin_dy = 0.0;
        dec.sep_push_y = 0.05;
        dec.sep_push_y_pre_exemption = 0.02;
        dec.sep_dx_internal_recorded = true;
        dec.sep_dx_internal = 0.0;
        dec.sep_dx_endpoint = 0.0;
        dec.k_i = 0.9;
        dec.kin_pass = true;
        dec.joint_pass = true;
        dec.min_swept_separation_m = 2.2;
        dec.ref_beat_y = 34.02;
        dec.pairs.push(motion::S1PairRecord {
            a: 0,
            b: 1,
            pair_t_close_raw_s: 0.2,
            pair_horizon_s: 0.4,
            pair_d_close_pred_m: 2.6,
            pair_d_pred_in_horizon_m: 2.6,
            pair_d_actual_min_m: 2.6,
            pair_post_pred_m: 2.6,
            pair_within_horizon: true,
            pair_unresolved: false,
            pair_actual_hard: false,
            pair_predicted_hard: false,
            pair_future_predicted: false,
            ..Default::default()
        });
        d.decisions.push(dec);
        let summary = build_summary(
            1,
            Candidate::A16,
            &Collector {
                seed: 1,
                current: None,
                drives: vec![d.clone()],
                ..Collector::default()
            },
        );
        let json = summary_json(&summary, &[d]);
        println!("S7B0C_V16_RAW {}", json);
        for key in [
            "\"header\"",
            "\"probe_commit\"",
            "\"probe_tree\"",
            "\"manifest\"",
            "\"drive_docs\"",
            "\"entry_decision_index\"",
            "\"backward_push_sum\"",
            "\"p5a\"",
            "\"p5b\"",
            "\"has_end\"",
            "\"sep_dx_internal_recorded\"",
            "\"projection_triggers\"",
            "\"endpoint_min_margin\"",
            "\"window_docs\"",
            "\"ref_beat_y\"",
            "\"max_abs_y_no_sep\"",
            "\"max_abs_y_minus_no_sep\"",
            "\"carrier_y_layer_m\"",
            "\"teammate_y_layer_m\"",
            "\"other_player_y_m\"",
            "\"layer_sign_convention\"",
            "\"phase\"",
            "\"align_hysteresis\"",
            "\"turn_phase_speed_max\"",
            "\"C_TRACK\"",
            "\"C_TURN_recorded\"",
            "\"pair_t_close_raw_s\"",
            "\"pair_horizon_s\"",
            "\"pair_d_actual_min_m\"",
            "\"pair_post_pred_m\"",
            "\"pair_unresolved\"",
            "\"pair_predicted_hard\"",
            "\"pair_future_predicted\"",
            "\"pair_decision_key\"",
            "\"pair_unique_key\"",
        ] {
            assert!(json.contains(key), "raw JSON missing {key}");
        }
        assert!(json.contains("test-commit"));
        std::env::remove_var("S7B0C_V16_PROBE_COMMIT");
        std::env::remove_var("S7B0C_V16_PROBE_TREE");
        std::env::remove_var("S7B0C_V16_MANIFEST");
    }

    #[test]
    fn s7b0c_v16_stage_mapping_covers_pilot_singletons() {
        // v16.1a harness regression: the frozen pilot runner calls
        // run_window(arm, seed..=seed, dur) per seed, so stage_for must map the
        // three singleton pilot ranges as well as the contiguous window. It must
        // not broaden to arbitrary single seeds, so the negative controls below
        // stay "unknown".
        let cases: [(RangeInclusive<u64>, &str); 16] = [
            (6841..=6841, "pilot"),
            (6842..=6842, "pilot"),
            (6843..=6843, "pilot"),
            (6841..=6843, "pilot"),
            (6801..=6840, "calibration"),
            (6880..=6880, "calibration"),
            (6901..=6940, "selection"),
            (6941..=6980, "extension"),
            (6901..=6980, "extension"),
            (7001..=7200, "terminal"),
            (6844..=6844, "unknown"),
            (6879..=6879, "unknown"),
            (6881..=6881, "unknown"),
            (6884..=6884, "unknown"),
            (6981..=6981, "unknown"),
            (7000..=7000, "unknown"),
        ];
        for (range, want) in cases {
            assert_eq!(stage_for(&range), want, "stage_for({range:?})");
        }
    }
}
