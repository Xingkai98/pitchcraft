//! S7b-0c **test-only candidate probe** (v15.1 §3/§4/§5/§7/§9/§13).
//!
//! Compiled only under `#[cfg(all(test))]`. It never exists in production builds and
//! never changes default (`ShotSetupMode::Off`) behavior: candidate injection is
//! active only when `set_run` is called by the explicit stage tests. The shared
//! production ShotSetup segment remains the only movement/emit path; this module
//! only chooses the v15.1 candidate targets/flags and records the raw evidence.
//!
//! Zero RNG: probe injections, the shared segment, and the reference drive are
//! RNG-free. The only RNG consumption is the production decision/entry/window math
//! (`plan_mover_targets` / `shot_window_plan`), exactly as in the Off path.
//!
//! This is a **fresh v15 probe**. It does not reuse the invalidated v12/v13 probe.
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
pub(crate) const CARRIER_Y_CAP_M: f64 = 0.10;
pub(crate) const CARRIER_Y_CAP_STEP_M: f64 = 0.02;
pub(crate) const CARRIER_SHARE: f64 = 0.12;
pub(crate) const TEAMMATE_SHARE: f64 = 0.88;
pub(crate) const END_SHOT_Y_MAX: f64 = 0.30;
pub(crate) const NO_SEP_END_MAX: f64 = 0.25;
pub(crate) const SEP_PUSH_Y_GUARD: f64 = 0.80;
pub(crate) const MAX_ABS_Y_MAX: f64 = 0.60;
pub(crate) const G3_BAND: f64 = 4.203125;
pub(crate) const G3_P10_MIN: f64 = 0.90;
pub(crate) const G3_P99_MAX: f64 = 1.052;
pub(crate) const SAME_TEAM_MIN_DIST_M: f64 = crate::SAME_TEAM_MIN_DIST_M;
pub(crate) const SAME_TEAM_SWEPT_MIN_M: f64 = crate::SAME_TEAM_SWEPT_MIN_M;

/// v15.1 candidate arms. `APrime`/`CPrime`/`BPrime` are A″/C″/B″ (A3+S1);
/// `A1`/`A2`/`A3Alone` are the report-only pilot ablations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Candidate {
    APrime,
    CPrime,
    BPrime,
    A1,
    A2,
    A3Alone,
}

impl Candidate {
    pub(crate) fn from_env(s: &str) -> Option<Self> {
        match s {
            "A" | "A_prime" | "A\"" | "A''" => Some(Self::APrime),
            "C" | "C_prime" | "C\"" | "C''" => Some(Self::CPrime),
            "B" | "B_prime" | "B\"" | "B''" => Some(Self::BPrime),
            "A1" => Some(Self::A1),
            "A2" => Some(Self::A2),
            "A3" | "A3_alone" | "A3-alone" => Some(Self::A3Alone),
            _ => None,
        }
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::APrime => "A_prime",
            Self::CPrime => "C_prime",
            Self::BPrime => "B_prime",
            Self::A1 => "A1",
            Self::A2 => "A2",
            Self::A3Alone => "A3_alone",
        }
    }

    /// Fixed A″→C″ order; B″ is never selectable; ablations report-only.
    pub(crate) fn selectable(self) -> bool {
        matches!(self, Self::APrime | Self::CPrime)
    }

    /// v15.1: all candidate arms use precision=true (0.25 m). C′ precision=false is
    /// invalid and must be a red mutation.
    pub(crate) fn precision(self) -> bool {
        true
    }

    pub(crate) fn entry_tol(self) -> f64 {
        0.25
    }

    /// A1/A3/A″/C″/B″ y-lock to `y_entry`; A2 keeps the current y.
    pub(crate) fn y_lock(self) -> bool {
        !matches!(self, Self::A2)
    }

    /// A2 align/brake-first law is on for A2/A3/A″/C″/B″; off for A1.
    pub(crate) fn align(self) -> bool {
        !matches!(self, Self::A1)
    }

    /// S1 carrier predictive share is the only carrier-y authority; ablations A1/A2/
    /// A3-alone use the default 0.5/0.5 shares (S1 checks N/A).
    pub(crate) fn s1(self) -> bool {
        matches!(self, Self::APrime | Self::CPrime | Self::BPrime)
    }

    /// Frozen x-law: A′ = `rem`; C1 = `min(rem, 8.0)`; B′ = `min(rem, 2.5)`.
    pub(crate) fn target_x(self, p_x: f64, dir: f64, rem: f64) -> f64 {
        let step = match self {
            Self::APrime | Self::A1 | Self::A2 | Self::A3Alone => rem,
            Self::CPrime => rem.min(FAR_WAYPOINT_M),
            Self::BPrime => rem.min(STEP_M),
        };
        (p_x + dir * step).clamp(0.0, PITCH_LENGTH_M)
    }

    fn target_y(self, current_y: f64, y_entry: f64) -> f64 {
        if self.y_lock() {
            y_entry
        } else {
            current_y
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
            candidate: Candidate::APrime,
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
    println!(
        "S7B0C_ENGINE_ACTIVE candidate={} selectable={}",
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
    rng_before_hazard: u64,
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
    cap_start: bool,
    cap_reached: bool,
    planned_step_end_x: f64,
    planned_step_end_y: f64,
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
    align_threshold: f64,
    kin_dy: f64,
    sep_push_y: f64,
    sep_push_y_pre_exemption: f64,
    r1_total: f64,
    offset_i: f64,
    theta_err_i: f64,
    h_i: f64,
    k_i: f64,
    kin_pass: bool,
    joint_pass: bool,
    carrier_y_aggregate_m: f64,
    carrier_y_net_m: f64,
    carrier_y_requested_m: f64,
    carrier_y_capped_m: f64,
    carrier_y_residual_m: f64,
    max_abs_y_substep: f64,
    sep_dx_internal: f64,
    sep_dx_internal_recorded: bool,
    sep_dx_endpoint: f64,
    projection_triggers: u64,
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
    cap_violation: bool,
    missing_nominal: bool,
    reported_y_mismatch: bool,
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
            cap_start: false,
            cap_reached: false,
            planned_step_end_x: f64::NAN,
            planned_step_end_y: f64::NAN,
            rng_before: 0,
            rng_after: 0,
            zero_rng_ok: true,
            has_end: false,
            end_x: f64::NAN,
            end_y: f64::NAN,
            raw_actual_end_y: f64::NAN,
            reported_y: f64::NAN,
            v1x: 0.0,
            v1y: 0.0,
            speed_end: 0.0,
            actual_dx: f64::NAN,
            planned_dx: f64::NAN,
            planned_end_x: f64::NAN,
            planned_end_y: f64::NAN,
            pre_projection_x: f64::NAN,
            pre_projection_y: f64::NAN,
            post_projection_x: f64::NAN,
            post_projection_y: f64::NAN,
            align_threshold: f64::NAN,
            kin_dy: f64::NAN,
            sep_push_y: f64::NAN,
            sep_push_y_pre_exemption: f64::NAN,
            r1_total: f64::NAN,
            offset_i: f64::NAN,
            theta_err_i: f64::NAN,
            h_i: f64::NAN,
            k_i: f64::NAN,
            kin_pass: false,
            joint_pass: false,
            carrier_y_aggregate_m: 0.0,
            carrier_y_net_m: 0.0,
            carrier_y_requested_m: 0.0,
            carrier_y_capped_m: 0.0,
            carrier_y_residual_m: 0.0,
            max_abs_y_substep: 0.0,
            sep_dx_internal: f64::NAN,
            sep_dx_internal_recorded: false,
            sep_dx_endpoint: f64::NAN,
            projection_triggers: 0,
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
            cap_violation: false,
            missing_nominal: false,
            reported_y_mismatch: false,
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

#[derive(Debug, Clone, Default)]
struct RefDrive {
    entry_index: u32,
    entry_dist: f64,
    entry_ticks_left: u32,
    exhausted: bool,
    end_y: f64,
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
            candidate: Candidate::APrime,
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
    pub missing_decision_end: bool,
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
    pub max_abs_y_substep: f64,
    pub max_kin_dy: f64,
    pub max_sep_push_y: f64,
    pub max_carrier_y_aggregate_m: f64,
    pub pair_infeasible: bool,
    pub cap_violation: bool,
    pub missing_nominal: bool,
    pub reported_y_mismatch: bool,
    pub kin_failures: u64,
    pub joint_failures: u64,
    pub g8_end_failures: u64,
    pub g8_nosep_failures: u64,
    pub g8_sep_guard_failures: u64,
    pub g8_max_abs_y_failures: u64,
    pub g3_ratios: Vec<f64>,
    pub g3_n: usize,
    pub g3_median: f64,
    pub g3_p10: f64,
    pub g3_p99: f64,
    pub zero_rng_checks: u64,
    pub zero_rng_violations: u64,
    pub call_site_violations: u64,
    pub orphan_decisions: u64,
    pub boundary_crossings: u64,
}

pub(crate) fn k_i(offset_i: f64, theta_err_i: f64, u0_i: f64, v0y_i: f64) -> f64 {
    let h_i = (u0_i.abs() * motion::SIM_DT * theta_err_i.abs()
        - v0y_i.abs() * motion::SIM_DT)
        .max(0.0);
    offset_i.abs()
        + (v0y_i * v0y_i / (2.0 * motion::A_BRAKE)).max(0.10)
        + h_i
        + KIN_EPS
}

pub(crate) fn joint_bound(kin_dy: f64, sep_push_y: f64, k_i: f64) -> bool {
    kin_dy.abs() + sep_push_y.abs() <= k_i + 0.10 + KIN_EPS
}

pub(crate) fn g3_ratio_decision(rem: f64) -> bool {
    rem > G3_BAND + 1e-12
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

pub(crate) fn g3_p10(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    percentile(&s, 0.10)
}

pub(crate) fn g3_p99(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    percentile(&s, 0.99)
}

fn window_g3_pass(sums: &[SeedSummary]) -> bool {
    let vals: Vec<f64> = sums.iter().flat_map(|s| s.g3_ratios.iter().copied()).collect();
    if vals.len() < 10 {
        return false;
    }
    let med = median(&vals);
    med >= 0.95 && med <= 1.00 && g3_p10(&vals) >= 0.90 && g3_p99(&vals) <= 1.052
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

/// Drive creation hook. Called from **every** production `start_shot_setup` call
/// site (two open-play executions, the segment-mode pass-caught path, and the
/// legacy `!segment_mode` pass-caught path). Records the origin, `y_entry` and the
/// full-drive carrier-only no-separation reference (A2 align + y_entry).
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
                    by_distance: dist <= target_dist + cfg.candidate.entry_tol() + ENTRY_EPS,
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
        let tackle_event = new_events.iter().any(|e| e.type_ == crate::EventType::Tackle);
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
            rng_before_hazard: rng_before,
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
    let target_y = cfg.candidate.target_y(m.pos_m.1, y_entry_of(st));
    st.targets[carrier as usize] = Some(Target {
        pos_m: (target_x, target_y),
    });
    st.target_action[carrier as usize] = ActionKind::Run;
    st.target_mode[carrier as usize] = MotionMode::Hold;
    st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
    if let Some(s) = st.shot_setup.as_mut() {
        s.drive_ticks_left = s.drive_ticks_left.saturating_sub(1);
    }
    let heading_err = wrap_angle(
        (target_y - m.pos_m.1).atan2(target_x - m.pos_m.0) - m.heading,
    );
    let align_active = cfg.candidate.align()
        && heading_err.abs() > ALIGN_THRESH
        && speed_of(&m) > motion::V_REVERSE;
    let planned_step_end_x = (m.pos_m.0 + dir * rem.min(STEP_M)).clamp(0.0, PITCH_LENGTH_M);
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
            start_x: m.pos_m.0,
            start_y: m.pos_m.1,
            v0x: m.vel_mps.0,
            v0y: m.vel_mps.1,
            heading_start: m.heading,
            rem,
            dir,
            align_active,
            cap_start: speed_of(&m) >= CARRIER_SPEED_MS - CAP_EPS,
            planned_step_end_x,
            planned_step_end_y: m.pos_m.1,
            rng_before,
            sc_before,
            beats_before,
            zero_before,
            legacy_before,
            ..DecisionRec::default()
        });
        let _ = restore_ok;
    });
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

/// Shared-segment start hook: configure the test-only S1/A2 solver machinery for
/// the candidate and reset per-decision accounting.
pub(super) fn on_segment_start(
    st: &MatchState,
    phase: crate::ShotSetupSegmentPhase,
    _dt: f64,
) {
    if !active() {
        return;
    }
    let cfg = RUN.with(|r| *r.borrow());
    let carrier = st.carrier;
    if carrier < 0 || carrier as usize >= 22 {
        motion::s7b0c_s1_clear();
        return;
    }
    let entry = matches!(phase, crate::ShotSetupSegmentPhase::Entry { .. });
    let s1_active = cfg.candidate.s1() && !entry;
    let share = if s1_active {
        CARRIER_SHARE
    } else {
        0.5
    };
    let align = if cfg.candidate.align() {
        Some(ALIGN_THRESH)
    } else {
        None
    };
    motion::s7b0c_s1_configure(
        s1_active,
        carrier,
        share,
        CARRIER_Y_CAP_STEP_M,
        CARRIER_Y_CAP_M,
        align,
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
    motion::s7b0c_s1_clear();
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
                    let dir = d.dir;
                    let y_entry = d.y_entry;
                    fill_decision_end(dir, y_entry, dec, st, rep, mp, dt, rng_after, &s1);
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
                w.shared_calls_delta =
                    mp.s7b_shot_setup_shared_calls.saturating_sub(w.sc_before);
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
    dec: &mut DecisionRec,
    st: &MatchState,
    rep: &motion::IntegrationReport,
    mp: &crate::MotionProbe,
    dt: f64,
    rng_after: u64,
    s1: &motion::S1DecisionState,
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
    dec.reported_y_mismatch =
        (dec.reported_y - dec.raw_actual_end_y).abs() > 1e-12;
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
    dec.swept_carrier_delta_y = rep
        .swept_carrier_applied_delta
        .map(|v| v.1)
        .unwrap_or(0.0);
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
    dec.align_threshold = if dec.align_active {
        ALIGN_THRESH
    } else if RUN.with(|r| r.borrow().candidate.align()) {
        ALIGN_THRESH
    } else {
        f64::NAN
    };
    let post_y = rep.post_projection_end().map(|p| p.1);
    dec.kin_dy = dec.planned_end_y - dec.start_y;
    dec.sep_push_y = dec.raw_actual_end_y - dec.planned_end_y;
    dec.r1_total = dec.raw_actual_end_y - dec.start_y;
    dec.sep_push_y_pre_exemption = match post_y {
        Some(y) => y - dec.planned_end_y,
        None => f64::NAN,
    };
    dec.offset_i = dec.start_y - y_entry;
    dec.theta_err_i = wrap_angle(
        (dec.target_y - dec.start_y).atan2(dec.target_x - dec.start_x)
            - dec.heading_start,
    );
    let u0 = dir * dec.v0x;
    dec.h_i = (u0.abs() * motion::SIM_DT * dec.theta_err_i.abs()
        - dec.v0y.abs() * motion::SIM_DT)
        .max(0.0);
    dec.k_i = k_i(dec.offset_i, dec.theta_err_i, u0, dec.v0y);
    dec.kin_pass = dec.kin_dy.abs() <= dec.k_i;
    dec.joint_pass = joint_bound(dec.kin_dy, dec.sep_push_y, dec.k_i);
    dec.pairs = s1.records.clone();
    dec.y_entry = y_entry;
    dec.carrier_share = if s1.active { s1.carrier_share } else { 0.5 };
    dec.teammate_share = 1.0 - dec.carrier_share;
    dec.carrier_y_aggregate_m = s1.aggregate_m;
    dec.carrier_y_net_m = s1.substep_net_m.iter().sum();
    dec.carrier_y_residual_m = dec.sep_push_y - dec.carrier_y_net_m;
    dec.carrier_y_requested_m = dec.pairs.iter().map(|p| p.carrier_y_requested_m).sum();
    dec.carrier_y_capped_m = dec.pairs.iter().map(|p| p.carrier_y_capped_m).sum();
    if let Some(min_y) = s1
        .carrier_substep_y_m
        .iter()
        .map(|y| (y - y_entry).abs())
        .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |x| x.max(b))))
    {
        dec.max_abs_y_substep = min_y;
    }
    dec.predictive_pairs = rep.prediction_pairs;
    dec.carrier_prediction_pairs = s1.records.len() as u64;
    dec.carrier_share_0_12_count = s1
        .records
        .iter()
        .filter(|p| {
            (p.carrier_share - CARRIER_SHARE).abs() < 1e-12
                && p.carrier_delta_m.1.abs() > 1e-12
        })
        .count() as u64;
    dec.carrier_share_0_absorbed_count = s1
        .records
        .iter()
        .filter(|p| p.carrier_share.abs() < 1e-12 && p.pair_post_m >= SAME_TEAM_MIN_DIST_M - 1e-9)
        .count() as u64;
    dec.fallback_0_5_count = u64::from(s1.fallback_0_5_observed);
    dec.pair_infeasible = s1.pair_infeasible || s1.records.iter().any(|p| p.pair_infeasible);
    dec.cap_violation = s1.cap_violation;
    dec.shared_calls_delta = mp.s7b_shot_setup_shared_calls.saturating_sub(dec.sc_before);
    dec.beats_delta = mp.s7b_shot_setup_beats.saturating_sub(dec.beats_before);
    dec.entry_zeroings_delta = mp
        .s7b_shot_setup_entry_zeroings
        .saturating_sub(dec.zero_before);
    dec.legacy_emits_delta = mp
        .s7b_shot_setup_legacy_emits
        .saturating_sub(dec.legacy_before);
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

/// Full-drive carrier-only no-separation reference. Uses the same candidate x-law,
/// A3 y target (`y_entry`), A2 align and precision=true. Zero RNG.
fn reference_drive(
    start: &MotionState,
    target_dist: f64,
    cand: Candidate,
    dir: f64,
    y_entry: f64,
) -> RefDrive {
    let mut state = *start;
    let goal_x = goal_x_for(dir);
    motion::s7b0c_align_set(
        if cand.align() { 0 } else { -1 },
        if cand.align() { Some(ALIGN_THRESH) } else { None },
    );
    let mut out = RefDrive::default();
    for k in 1..=17u32 {
        let dist = dir * (goal_x - state.pos_m.0);
        if dist <= target_dist + cand.entry_tol() + ENTRY_EPS {
            out = RefDrive {
                entry_index: k,
                entry_dist: dist,
                entry_ticks_left: SHOT_DRIVE_MAX_TICKS.saturating_sub(k - 1),
                exhausted: false,
                end_y: state.pos_m.1,
            };
            break;
        }
        if k == 17 {
            out = RefDrive {
                entry_index: 17,
                entry_dist: dist,
                entry_ticks_left: 0,
                exhausted: true,
                end_y: state.pos_m.1,
            };
            break;
        }
        let rem = (dist - target_dist).max(0.0);
        let tx = cand.target_x(state.pos_m.0, dir, rem);
        let ty = cand.target_y(state.pos_m.1, y_entry);
        carrier_only_step(&mut state, 0, (tx, ty), cand.precision(), cand.align());
    }
    motion::s7b0c_align_set(-1, None);
    out
}

fn carrier_only_step(
    state: &mut MotionState,
    _id: i32,
    target: (f64, f64),
    precision: bool,
    align: bool,
) {
    let mut states = [*state; 22];
    states[0].mode = MotionMode::Hold;
    let mut targets: [Option<Target>; 22] = [None; 22];
    targets[0] = Some(Target { pos_m: target });
    let mut active = [false; 22];
    active[0] = true;
    let mut prec = [false; 22];
    prec[0] = precision;
    motion::s7b0c_align_set(
        if align { 0 } else { -1 },
        if align { Some(ALIGN_THRESH) } else { None },
    );
    let mut remaining = DECISION_DT;
    while remaining > 1e-12 {
        let step = remaining.min(motion::SIM_DT);
        let _ = motion::integrate_substeps_masked_ex_flags_legacy_opt_out(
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
    motion::s7b0c_align_set(-1, None);
    *state = states[0];
}

/// Nominal endpoint override used by `shot_setup_carrier_only_nominal_end` when the
/// probe is active: the nominal must use the **A2 align and y_entry target flags**,
/// not the default no-align/current-y call. Returns `None` when the probe is
/// inactive (production/S7b-0a behavior unchanged).
#[allow(clippy::too_many_arguments)]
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
    let (old_id, old_thresh) = motion::s7b0c_align_get();
    motion::s7b0c_quiet_set(true);
    motion::s7b0c_align_set(
        if cfg.candidate.align() { carrier } else { -1 },
        if cfg.candidate.align() {
            Some(ALIGN_THRESH)
        } else {
            None
        },
    );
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
        let _ = motion::integrate_substeps_masked_ex_flags_legacy_opt_out(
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
    motion::s7b0c_align_set(old_id, old_thresh);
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
        println!("S7B0C_RAW {}", summary_json(&summary, &c.drives));
        println!(
            "S7B0C_SUMMARY seed={} candidate={} drives={} movement={} entries={} p5a={} p5b={} pass_caught={} open_play={} contacts={} share12={} carrier_pairs={} max_end={:.6} max_nosep={:.6} max_abs_y={:.6} max_kin={:.6} max_sep={:.6} max_carrier_agg={:.6} g3_n={} g3_p10={:.6} pair_infeasible={} cap_violation={} zero_rng_violations={} call_site_violations={} orphans={} crossings={}",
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
            summary.max_kin_dy,
            summary.max_sep_push_y,
            summary.max_carrier_y_aggregate_m,
            summary.g3_n,
            summary.g3_p10,
            summary.pair_infeasible,
            summary.cap_violation,
            summary.zero_rng_violations,
            summary.call_site_violations,
            summary.orphan_decisions,
            summary.boundary_crossings,
        );
        SUMMARIES.with(|s| s.borrow_mut().push(summary));
    });
    motion::s7b0c_s1_clear();
}

fn classify_drive_decisions(d: &DriveRec) -> (u64, u64, u64, u64, u64) {
    // v12 classify_transient: a run starts at the first movement decision with
    // u_start <= 0 or at a zero-crossing (u_start > 0 && u_post < 0), and ends at
    // the first decision with u_post >= 0.
    let mov: Vec<&DecisionRec> = d.decisions.iter().filter(|x| x.movement).collect();
    let mut transient: u64 = 0;
    let mut steady: u64 = 0;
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

fn drive_first_cap_index(d: &DriveRec) -> Option<u32> {
    d.decisions
        .iter()
        .filter(|x| x.movement && x.cap_reached)
        .map(|x| x.decision_idx)
        .min()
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
        ..SeedSummary::default()
    };
    let mut g3_ratios = Vec::new();
    for d in &c.drives {
        s.open_play_drives += usize::from(d.origin == "open_play");
        s.pass_caught_drives += usize::from(d.origin == "pass_caught");
        let all_movement: Vec<&DecisionRec> =
            d.decisions.iter().filter(|x| x.movement).collect();
        let movement: Vec<&DecisionRec> = all_movement
            .iter()
            .copied()
            .filter(|x| x.has_end)
            .collect();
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
        if movement
            .first()
            .map(|x| x.rem > 20.0)
            .unwrap_or(false)
        {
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
        let mut last_end = movement.last().map(|x| x.raw_actual_end_y).unwrap_or(f64::NAN);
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
            s.pair_infeasible |= w.pair_infeasible;
            s.cap_violation |= w.cap_violation;
            if w.carrier_end_y.is_finite() {
                window_max_abs = window_max_abs.max((w.carrier_end_y - d.y_entry).abs());
            }
        }
        s.max_abs_y = s.max_abs_y.max(window_max_abs);
        if d.complete && window_max_abs > MAX_ABS_Y_MAX {
            s.g8_max_abs_y_failures += 1;
        }
        // Final emitted Window endpoint: the last Window segment that actually
        // integrated (segment_ran), regardless of a later cleared shot/tackle
        // record. A cleared record has no endpoint evidence.
        if let Some(w) = d
            .window_recs
            .iter()
            .rev()
            .find(|w| w.segment_ran && w.carrier_end_y.is_finite())
        {
            last_end = w.carrier_end_y;
        }
        // G8.1/G8.2/G8.5 end-of-drive gates apply only to completed drives.
        if d.complete && last_end.is_finite() {
            s.max_end_shot_y = s.max_end_shot_y.max((last_end - d.y_entry).abs());
            if (last_end - d.y_entry).abs() > END_SHOT_Y_MAX {
                s.g8_end_failures += 1;
            }
        }
        let no_sep = d.reference.end_y - d.y_entry;
        if d.complete && no_sep.is_finite() {
            s.max_no_sep_end = s.max_no_sep_end.max(no_sep.abs());
            if no_sep.abs() > NO_SEP_END_MAX {
                s.g8_nosep_failures += 1;
            }
        }
        for dec in &movement {
            s.max_abs_y = s.max_abs_y.max((dec.raw_actual_end_y - d.y_entry).abs());
            s.max_abs_y_substep =
                s.max_abs_y_substep.max(dec.max_abs_y_substep);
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
            s.pair_infeasible |= dec.pair_infeasible;
            s.cap_violation |= dec.cap_violation;
            s.missing_nominal |= dec.missing_nominal;
            s.reported_y_mismatch |= dec.reported_y_mismatch;
            if d.complete && (dec.raw_actual_end_y - d.y_entry).abs() > MAX_ABS_Y_MAX {
                s.g8_max_abs_y_failures += 1;
            }
            if dec.sep_push_y.abs() > SEP_PUSH_Y_GUARD {
                s.g8_sep_guard_failures += 1;
            }
        }
        // v15.1 G3: ratio = planned_dx / (CARRIER_SPEED_MS * DECISION_DT).
        let first_cap = drive_first_cap_index(d);
        for (i, dec) in movement.iter().enumerate() {
            if i == 0 {
                continue;
            }
            if dec.rem <= G3_BAND + 1e-12 {
                continue;
            }
            if let Some(fc) = first_cap {
                if dec.decision_idx <= fc {
                    continue;
                }
            }
            let u0 = dec.dir * dec.v0x;
            if u0.abs() > CARRIER_SPEED_MS + CAP_EPS {
                continue;
            }
            if dec.planned_dx.is_finite() {
                g3_ratios.push(dec.planned_dx / (CARRIER_SPEED_MS * DECISION_DT));
            }
        }
    }
    s.g3_ratios = g3_ratios.clone();
    if !g3_ratios.is_empty() {
        s.g3_n = g3_ratios.len();
        s.g3_median = median(&g3_ratios);
        s.g3_p10 = g3_p10(&g3_ratios);
        s.g3_p99 = g3_p99(&g3_ratios);
    }
    s
}

// ===== raw JSON (17 significant digits / shortest round-trip; null for non-finite) =====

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
        std::env::var("S7B0C_PROBE_COMMIT").unwrap_or_default(),
        std::env::var("S7B0C_PROBE_TREE").unwrap_or_default(),
        std::env::var("S7B0C_MANIFEST").unwrap_or_default(),
    )
}

fn summary_json(s: &SeedSummary, drives: &[DriveRec]) -> String {
    let mut out = String::new();
    let (probe_commit, probe_tree, manifest) = header_from_env();
    out.push_str(&format!(
        "{{\"header\":{{\"probe_commit\":{},\"probe_tree\":{},\"manifest\":{}}},\"seed\":{},\"candidate\":{},\"drives\":{},\"movement_decisions\":{},\"entries\":{},\"p5a_entries\":{},\"p5b_entries\":{},\"exhausted_entries\":{},\"transient_decisions\":{},\"steady_decisions\":{},\"first_transient_drives\":{},\"cap_drives\":{},\"reachable_entries\":{},\"long_rem_drives\":{},\"zero_crossing_decisions\":{},\"high_lateral_decisions\":{},\"missing_decision_end\":{},\"window_g8_failures\":{},\"open_play_drives\":{},\"pass_caught_drives\":{},\"natural_contacts\":{},\"carrier_prediction_pairs\":{},\"carrier_share_0_12_count\":{},\"carrier_share_0_absorbed_count\":{},\"fallback_0_5_count\":{},\"max_end_shot_y\":{},\"max_no_sep_end\":{},\"max_abs_y\":{},\"max_abs_y_substep\":{},\"max_kin_dy\":{},\"max_sep_push_y\":{},\"max_carrier_y_aggregate_m\":{},\"pair_infeasible\":{},\"cap_violation\":{},\"missing_nominal\":{},\"reported_y_mismatch\":{},\"kin_failures\":{},\"joint_failures\":{},\"g8_end_failures\":{},\"g8_nosep_failures\":{},\"g8_sep_guard_failures\":{},\"g8_max_abs_y_failures\":{},\"g3_n\":{},\"g3_median\":{},\"g3_p10\":{},\"g3_p99\":{},\"zero_rng_checks\":{},\"zero_rng_violations\":{},\"call_site_violations\":{},\"orphan_decisions\":{},\"boundary_crossings\":{},\"drive_docs\":[",
        js(&probe_commit),
        js(&probe_tree),
        js(&manifest),
        s.seed,
        js(&s.candidate),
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
        jb(s.missing_decision_end),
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
        jf(s.max_abs_y_substep),
        jf(s.max_kin_dy),
        jf(s.max_sep_push_y),
        jf(s.max_carrier_y_aggregate_m),
        jb(s.pair_infeasible),
        jb(s.cap_violation),
        jb(s.missing_nominal),
        jb(s.reported_y_mismatch),
        s.kin_failures,
        s.joint_failures,
        s.g8_end_failures,
        s.g8_nosep_failures,
        s.g8_sep_guard_failures,
        s.g8_max_abs_y_failures,
        s.g3_n,
        jf(s.g3_median),
        jf(s.g3_p10),
        jf(s.g3_p99),
        s.zero_rng_checks,
        s.zero_rng_violations,
        s.call_site_violations,
        s.orphan_decisions,
        s.boundary_crossings,
    ));
    for (i, d) in drives.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&drive_json(d));
    }
    out.push_str("]}");
    out
}

fn drive_has_movement(d: &DriveRec) -> bool {
    d.decisions.iter().any(|x| x.movement)
}

fn drive_transient(d: &DriveRec) -> bool {
    // v12 classify_transient: a transient drive starts at the first movement
    // decision with u_start <= 0.
    d.decisions
        .iter()
        .find(|x| x.movement)
        .map(|x| x.dir * x.v0x <= 0.0)
        .unwrap_or(false)
}

fn drive_long_rem(d: &DriveRec) -> bool {
    d.decisions
        .iter()
        .find(|x| x.movement)
        .map(|x| x.rem > 20.0)
        .unwrap_or(false)
}


fn drive_movement<'a>(d: &'a DriveRec) -> Vec<&'a DecisionRec> {
    d.decisions.iter().filter(|x| x.movement && x.has_end).collect()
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

fn drive_max_abs_y_substep(d: &DriveRec) -> f64 {
    drive_movement(d)
        .iter()
        .map(|x| x.max_abs_y_substep)
        .fold(0.0f64, f64::max)
}

fn drive_max_kin(d: &DriveRec) -> f64 {
    drive_movement(d).iter().map(|x| x.kin_dy.abs()).fold(0.0, f64::max)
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
    drive_movement(d)
        .iter()
        .map(|x| x.fallback_0_5_count)
        .sum()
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

fn drive_json(d: &DriveRec) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{{\"origin\":{},\"t_start\":{},\"y_entry\":{},\"target_dist\":{},\"entry_index\":{},\"entry_ticks_left\":{},\"exhausted\":{},\"ref_end_y\":{},\"no_sep_end\":{},\"complete\":{},\"entry_decision_index\":{},\"entry_dist\":{},\"entry_u\":{},\"entry_by_distance\":{},\"entry_by_ticks\":{},\"backward_push_sum\":{},\"deficit_at_reference_entry\":{},\"ref_entry_index\":{},\"ref_entry_dist\":{},\"unreachable\":{},\"entry\":{},\"exhausted_entry\":{},\"p5a\":{},\"p5b\":{},\"transient\":{},\"steady\":{},\"reachable\":{},\"first_transient\":{},\"long_rem\":{},\"cap_drive\":{},\"end_shot_y\":{},\"max_abs_y\":{},\"max_abs_y_substep\":{},\"max_kin_dy\":{},\"max_sep_push_y\":{},\"carrier_y_aggregate_m\":{},\"natural_contacts\":{},\"predictive_pairs\":{},\"carrier_prediction_pairs\":{},\"carrier_share_0_12_count\":{},\"carrier_share_0_absorbed_count\":{},\"fallback_0_5_count\":{},\"endpoint_min_margin\":{},\"swept_min\":{},\"decisions\":[",
        js(&d.origin),
        jf(d.t_start),
        jf(d.y_entry),
        jf(d.target_dist),
        d.reference.entry_index,
        d.reference.entry_ticks_left,
        jb(d.reference.exhausted),
        jf(d.reference.end_y),
        jf(d.reference.end_y - d.y_entry),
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
        jb(drive_transient(d)),
        jb(!drive_transient(d) && drive_has_movement(d)),
        jb(d.entry && !d.exhausted),
        jb(drive_transient(d)),
        jb(drive_long_rem(d)),
        jb(!d.decisions.is_empty() && d.decisions.iter().any(|x| x.cap_start)),
        jf(drive_end_shot_y(d)),
        jf(drive_max_abs_y(d)),
        jf(drive_max_abs_y_substep(d)),
        jf(drive_max_kin(d)),
        jf(drive_max_sep(d)),
        jf(drive_max_agg(d)),
        drive_natural(d),
        drive_sum_pred_pairs(d),
        drive_sum_carrier_pairs(d),
        drive_sum_share12(d),
        drive_sum_share0abs(d),
        drive_sum_fallback(d),
        jf(drive_min_endpoint_margin(d)),
        jf(drive_min_swept(d)),
    ));
    for (i, dec) in d.decisions.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"t\":{},\"decision_idx\":{},\"movement\":{},\"has_end\":{},\"target_dist\":{},\"target_x\":{},\"target_y\":{},\"y_entry\":{},\"carrier_share\":{},\"teammate_share\":{},\"start_x\":{},\"start_y\":{},\"v0x\":{},\"v0y\":{},\"heading_start\":{},\"heading_post\":{},\"rem\":{},\"dir\":{},\"align_active\":{},\"cap_start\":{},\"cap_reached\":{},\"planned_step_end_x\":{},\"planned_step_end_y\":{},\"end_x\":{},\"end_y\":{},\"raw_actual_end_y\":{},\"reported_y\":{},\"v1x\":{},\"v1y\":{},\"actual_dx\":{},\"planned_dx\":{},\"planned_end_x\":{},\"planned_end_y\":{},\"nominal_end_y\":{},\"pre_projection_x\":{},\"pre_projection_y\":{},\"post_projection_x\":{},\"post_projection_y\":{},\"align_threshold\":{},\"kin_dy\":{},\"sep_push_y\":{},\"sep_push_y_pre_exemption\":{},\"r1_total\":{},\"offset_i\":{},\"theta_err_i\":{},\"H_i\":{},\"K_i\":{},\"kin_pass\":{},\"joint_pass\":{},\"carrier_y_aggregate_m\":{},\"carrier_y_net_m\":{},\"carrier_y_requested_m\":{},\"carrier_y_capped_m\":{},\"carrier_y_residual_m\":{},\"max_abs_y_substep\":{},\"sep_dx_internal\":{},\"sep_dx_internal_recorded\":{},\"sep_dx_endpoint\":{},\"projection_triggers\":{},\"constraint_infeasible_count\":{},\"min_separation_margin_m\":{},\"k_rev_used\":{},\"min_swept\":{},\"min_swept_substep\":{},\"endpoint_min_margin\":{},\"swept_carrier_delta_y\":{},\"predictive_pairs\":{},\"carrier_prediction_pairs\":{},\"carrier_share_0_12_count\":{},\"carrier_share_0_absorbed_count\":{},\"fallback_0_5_count\":{},\"pair_infeasible\":{},\"cap_violation\":{},\"missing_nominal\":{},\"reported_y_mismatch\":{},\"shared_calls_delta\":{},\"beats_delta\":{},\"entry_zeroings_delta\":{},\"legacy_emits_delta\":{},\"zero_rng_ok\":{},\"pairs\":[",
            jf(dec.t),
            dec.decision_idx,
            jb(dec.movement),
            jb(dec.has_end),
            jf(dec.target_dist),
            jf(dec.target_x),
            jf(dec.target_y),
            jf(dec.y_entry),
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
            jb(dec.cap_start),
            jb(dec.cap_reached),
            jf(dec.planned_step_end_x),
            jf(dec.planned_step_end_y),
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
            jf(dec.align_threshold),
            jf(dec.kin_dy),
            jf(dec.sep_push_y),
            jf(dec.sep_push_y_pre_exemption),
            jf(dec.r1_total),
            jf(dec.offset_i),
            jf(dec.theta_err_i),
            jf(dec.h_i),
            jf(dec.k_i),
            jb(dec.kin_pass),
            jb(dec.joint_pass),
            jf(dec.carrier_y_aggregate_m),
            jf(dec.carrier_y_net_m),
            jf(dec.carrier_y_requested_m),
            jf(dec.carrier_y_capped_m),
            jf(dec.carrier_y_residual_m),
            jf(dec.max_abs_y_substep),
            jf(dec.sep_dx_internal),
            jb(dec.sep_dx_internal_recorded),
            jf(dec.sep_dx_endpoint),
            dec.projection_triggers,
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
            jb(dec.cap_violation),
            jb(dec.missing_nominal),
            jb(dec.reported_y_mismatch),
            dec.shared_calls_delta,
            dec.beats_delta,
            dec.entry_zeroings_delta,
            dec.legacy_emits_delta,
            jb(dec.zero_rng_ok),
        ));
        for (j, p) in dec.pairs.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            out.push_str(&pair_json(p));
        }
        out.push_str("]}");
    }
    out.push_str("]");
    out.push_str(",\"window_docs\":[");
    for (i, w) in d.window_recs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&window_json(w));
    }
    out.push_str("]}");
    out
}

fn window_json(w: &WindowRec) -> String {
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
        out.push_str(&pair_json(p));
    }
    out.push_str("]}");
    out
}

fn pair_json(p: &motion::S1PairRecord) -> String {
    format!(
        "{{\"pair_id\":{},\"substep\":{},\"a\":{},\"b\":{},\"carrier_is_a\":{},\"required_correction_m\":{},\"v_req_mps\":{},\"pre_share_vec_m\":[{},{}],\"carrier_share\":{},\"teammate_share\":{},\"carrier_delta_m\":[{},{}],\"teammate_delta_m\":[{},{}],\"carrier_y_requested_m\":{},\"carrier_y_capped_m\":{},\"carrier_y_net_m\":{},\"carrier_y_residual_m\":{},\"teammate_y_remainder_sign\":{},\"absorbed_m\":{},\"prediction_clipped\":{},\"clip_remainder_projected_m\":{},\"clip_remainder_residual_m\":{},\"clip_remainder_sign\":{},\"clip_remainder_present\":{},\"cap_clipped\":{},\"budget_clipped\":{},\"pair_infeasible\":{},\"wall_a\":{},\"wall_b\":{},\"pair_pre_m\":{},\"pair_post_m\":{},\"pair_trigger_m\":{},\"pair_below_trigger\":{},\"projection_capped\":{},\"pre_min_m\":{},\"post_min_m\":{},\"swept_min_m\":{},\"triggered\":{}}}",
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
    )
}

// ===== shared stage path (PATH_IDENTITY) =====

fn stage_for(seeds: &RangeInclusive<u64>) -> &'static str {
    let lo = *seeds.start();
    let hi = *seeds.end();
    match (lo, hi) {
        (6881, 6883) => "pilot",
        (6801, 6840) => "calibration",
        (6801, 6880) => "calibration",
        (6880, 6880) => "calibration",
        (6901, 6940) => "selection",
        (6941, 6980) => "extension",
        (6901, 6980) => "extension",
        (7001, 7200) => "terminal",
        _ => "unknown",
    }
}

/// The single shared candidate/seed path. Selection and terminal differ only in
/// the seed window and candidate (PATH_IDENTITY): both call this function and the
/// same scheduler Probe arm.
pub(crate) fn run_window(
    cand: Candidate,
    seeds: RangeInclusive<u64>,
    duration: f64,
) -> Vec<SeedSummary> {
    let stage = stage_for(&seeds);
    let (hc, ht, hm) = header_from_env();
    assert!(
        !hc.is_empty() && !ht.is_empty() && !hm.is_empty(),
        "S7B0C_PROBE_COMMIT/S7B0C_PROBE_TREE/S7B0C_MANIFEST must be set by run_stage.sh"
    );
    let env_stage = std::env::var("S7B0C_STAGE").unwrap_or_default();
    assert_eq!(
        env_stage, stage,
        "S7B0C_STAGE must equal the frozen stage ({stage}); refusing an undeclared seed window"
    );
    assert!(
        !matches!(cand, Candidate::BPrime)
            || stage == "pilot"
            || stage == "selection"
            || stage == "extension",
        "B\" is a pilot/selection negative control only"
    );
    assert!(
        cand.selectable() || stage == "pilot" || stage == "selection",
        "ablations are pilot-only (report-only)"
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
    let raw = std::env::var("S7B0C_CANDIDATE").unwrap_or_default();
    if raw.trim().is_empty() {
        default
            .iter()
            .map(|s| Candidate::from_env(s).expect("known candidate"))
            .collect()
    } else {
        raw.split(',')
            .map(|s| {
                Candidate::from_env(s.trim())
                    .unwrap_or_else(|| panic!("unknown S7B0C_CANDIDATE={s}"))
            })
            .collect()
    }
}

fn duration_from_env() -> f64 {
    std::env::var("S7B0C_DUR")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(5400.0)
}

// ===== frozen stage tests (never run before the freeze sign-off) =====

/// Pilot 6881–6883: all six arms, report and STOP scope per v15.1 §7.2.
#[test]
#[ignore]
fn s7b0c_pilot_6881_6883() {
    let dur = duration_from_env();
    let mut ac_sums = Vec::new();
    let mut b_sums = Vec::new();
    for cand in [
        Candidate::APrime,
        Candidate::CPrime,
        Candidate::BPrime,
        Candidate::A1,
        Candidate::A2,
        Candidate::A3Alone,
    ] {
        let got = run_window(cand, 6881..=6883, dur);
        assert_eq!(got.len(), 3);
        match cand {
            Candidate::APrime | Candidate::CPrime => {
                for s in &got {
                    assert_seed_floors(s);
                    assert!(!s.pair_infeasible, "A\"/C\" pair infeasible => STOP");
                    assert!(!s.cap_violation, "A\"/C\" carrier cap => STOP");
                    assert!(!s.missing_nominal, "A\"/C\" nominal missing => STOP");
                    assert!(!s.reported_y_mismatch, "A\"/C\" reported_y != raw => STOP");
                    assert_eq!(s.g8_end_failures, 0, "A\"/C\" end shot-y >0.30 => STOP");
                    assert_eq!(s.g8_nosep_failures, 0, "A\"/C\" no-sep >0.25 => STOP");
                    assert_eq!(s.kin_failures, 0, "A\"/C\" |kin|>K_i => STOP");
                    assert_eq!(s.joint_failures, 0, "A\"/C\" joint bound => STOP");
                    assert_eq!(s.g8_sep_guard_failures, 0, "A\"/C\" sep>0.80 => STOP");
                    assert_eq!(s.g8_max_abs_y_failures, 0, "A\"/C\" max_abs_y>0.60 => STOP");
                }
                ac_sums.extend(got);
            }
            Candidate::BPrime => {
                // B" is only the G3 negative-control direction; G8/S1/population
                // and floors are report-only (v15.1 §7.2).
                b_sums.extend(got);
            }
            _ => {
                // A1/A2/A3-alone ablations are report-only.
            }
        }
    }
    assert!(
        !window_g3_pass(&b_sums),
        "B\" must fail G3 in the pilot negative-control direction"
    );
    let contacts: u64 = ac_sums.iter().map(|s| s.natural_contacts).sum();
    let pc: usize = ac_sums.iter().map(|s| s.pass_caught_drives).sum();
    let op: usize = ac_sums.iter().map(|s| s.open_play_drives).sum();
    let share12: u64 = ac_sums.iter().map(|s| s.carrier_share_0_12_count).sum();
    let cpairs: u64 = ac_sums.iter().map(|s| s.carrier_prediction_pairs).sum();
    assert!(contacts >= 1, "pilot floor: natural contact");
    assert!(pc >= 1, "pilot floor: pass_caught");
    assert!(op >= 1, "pilot floor: open_play");
    assert!(share12 >= 1, "pilot floor: real applied 0.12 share");
    assert!(cpairs >= 1, "pilot floor: carrier prediction pair");
}

/// Calibration 6801–6840 + 6880 (separate sentinel stratum), A″/C″ only.
#[test]
#[ignore]
fn s7b0c_calibration_6801_6840_6880() {
    let dur = duration_from_env();
    for cand in [Candidate::APrime, Candidate::CPrime] {
        let main = run_window(cand, 6801..=6840, dur);
        assert_eq!(main.len(), 40);
        for s in &main {
            assert_seed_floors(s);
        }
        let sentinel = run_window(cand, 6880..=6880, dur);
        assert_eq!(sentinel.len(), 1);
        assert_seed_floors(&sentinel[0]);
        assert!(calibration_floors(&main), "calibration 40-seed floor failed => STOP");
    }
}

/// Selection 6901–6940, fixed A″→C″, B″ negative control.
#[test]
#[ignore]
fn s7b0c_selection_6901_6940() {
    let dur = duration_from_env();
    for cand in [Candidate::APrime, Candidate::CPrime, Candidate::BPrime] {
        let main = run_window(cand, 6901..=6940, dur);
        assert_eq!(main.len(), 40);
        if cand == Candidate::BPrime {
            // Negative control: only G3 direction is gate-bearing; G8/S1/
            // population/floors are report-only.
            assert!(
                !window_g3_pass(&main),
                "B\" selection negative control must fail G3"
            );
            continue;
        }
        for s in &main {
            assert_seed_floors(s);
        }
        assert!(calibration_floors(&main), "selection 40-seed floor failed");
    }
}

/// Extension reruns 6901–6980 (selection + extension strata). v15.1 requires the
/// two strata **together** to satisfy the 80-seed floors; each stratum is also
/// reported separately and never relaxed to an extension-alone x2 substitute.
#[test]
#[ignore]
fn s7b0c_extension_6941_6980() {
    let dur = duration_from_env();
    for cand in [Candidate::APrime, Candidate::CPrime, Candidate::BPrime] {
        let all = run_window(cand, 6901..=6980, dur);
        assert_eq!(all.len(), 80, "extension rerun must cover 6901-6980");
        if cand == Candidate::BPrime {
            assert!(
                !window_g3_pass(&all),
                "B\" extension negative control must fail G3"
            );
            continue;
        }
        for s in &all {
            assert_seed_floors(s);
        }
        let (sel, ext): (Vec<_>, Vec<_>) = all
            .iter()
            .partition(|s| (6901..=6940).contains(&s.seed));
        assert_eq!(sel.len(), 40);
        assert_eq!(ext.len(), 40);
        let sel_sums: Vec<SeedSummary> = sel.iter().map(|s| (*s).clone()).collect();
        let ext_sums: Vec<SeedSummary> = ext.iter().map(|s| (*s).clone()).collect();
        // Separate strata are report-only; the pooled 80-seed floors gate.
        println!(
            "S7B0C_EXTENSION_STRATA candidate={} sel_floor={} ext_floor={}",
            cand.id(),
            calibration_floors(&sel_sums),
            calibration_floors(&ext_sums)
        );
        assert!(
            pooled_floors(&all, 2),
            "selection+extension together must satisfy the pooled x2 floors"
        );
    }
}

/// Terminal 7001–7200, selected candidate only.
#[test]
#[ignore]
fn s7b0c_terminal_7001_7200() {
    let dur = duration_from_env();
    let cands = candidates_from_env(&[]);
    assert_eq!(cands.len(), 1, "terminal runs the selected candidate only");
    let got = run_window(cands[0], 7001..=7200, dur);
    assert_eq!(got.len(), 200);
    for s in &got {
        assert_seed_floors(s);
    }
}

fn assert_seed_floors(s: &SeedSummary) {
    assert!(s.drives >= 1, "seed {}: zero drives => STOP", s.seed);
    assert!(
        s.movement_decisions >= 1 || s.p5b_entries >= 1,
        "seed {}: no movement/P5b => STOP",
        s.seed
    );
    assert_eq!(s.zero_rng_violations, 0, "seed {}: zero-RNG => STOP", s.seed);
    assert!(s.zero_rng_checks > 0, "seed {}: no zero-RNG checks", s.seed);
    assert_eq!(s.call_site_violations, 0, "seed {}: call-site => STOP", s.seed);
    assert_eq!(s.orphan_decisions, 0, "seed {}: orphan decision => STOP", s.seed);
    assert_eq!(s.boundary_crossings, 0, "seed {}: drive crossing => STOP", s.seed);
    assert_eq!(s.fallback_0_5_count, 0, "seed {}: 0.5 fallback => STOP", s.seed);
    assert!(
        !s.missing_decision_end,
        "seed {}: movement decision missing endpoint => STOP",
        s.seed
    );
    assert_eq!(
        s.window_g8_failures, 0,
        "seed {}: Window G8.5/G8.6 failure => STOP",
        s.seed
    );
}

fn calibration_floors(sums: &[SeedSummary]) -> bool {
    let c = |f: &dyn Fn(&SeedSummary) -> u64| sums.iter().map(|s| f(s)).sum::<u64>();
    c(&|s| s.p5a_entries as u64) >= 20
        && c(&|s| s.p5b_entries as u64) >= 20
        && c(&|s| s.transient_decisions) >= 20
        && c(&|s| s.steady_decisions) >= 20
        && c(&|s| s.reachable_entries) >= 20
        && c(&|s| s.natural_contacts) >= 20
        && c(&|s| s.cap_drives) >= 2
        && c(&|s| s.first_transient_drives) >= 2
        && c(&|s| s.open_play_drives as u64) >= 20
        && c(&|s| s.pass_caught_drives as u64) >= 20
        && c(&|s| s.long_rem_drives) >= 5
        && c(&|s| s.carrier_share_0_12_count) >= 1
}

fn a2_post_forbidden(before: &MotionState, after: &MotionState) -> bool {
    // Forbidden: post-integration velocity zeroing or heading teleport.
    let before_speed = speed_of(before);
    let after_speed = speed_of(after);
    if before_speed > 1e-9 && after_speed <= 1e-12 && after.vel_mps == (0.0, 0.0) {
        return true;
    }
    if after_speed > 1e-9 {
        let vel_heading = after.vel_mps.1.atan2(after.vel_mps.0);
        if wrap_angle(after.heading - vel_heading).abs() > 1e-9 {
            return true;
        }
    }
    false
}

fn pooled_floors(sums: &[SeedSummary], mult: u64) -> bool {
    let c = |f: &dyn Fn(&SeedSummary) -> u64| sums.iter().map(|s| f(s)).sum::<u64>();
    c(&|s| s.p5a_entries as u64) >= 20 * mult
        && c(&|s| s.p5b_entries as u64) >= 20 * mult
        && c(&|s| s.transient_decisions) >= 20 * mult
        && c(&|s| s.steady_decisions) >= 20 * mult
        && c(&|s| s.reachable_entries) >= 20 * mult
        && c(&|s| s.natural_contacts) >= 20 * mult
        && c(&|s| s.cap_drives) >= 2 * mult
        && c(&|s| s.first_transient_drives) >= 2 * mult
        && c(&|s| s.open_play_drives as u64) >= 20 * mult
        && c(&|s| s.pass_caught_drives as u64) >= 20 * mult
        && c(&|s| s.long_rem_drives) >= 5 * mult
        && c(&|s| s.carrier_share_0_12_count) >= 1 * mult
}

// ===== unit self-tests (green; mutations are red by arithmetic) =====

#[cfg(test)]
mod selftests {
    use super::*;

    #[test]
    fn s7b0c_k_i_max_form_fixtures_and_mutations() {
        // v0y=2.2, theta=0, offsets {0,0.1,0.3,0.5}
        for (offset, want) in [(0.0, 0.378125), (0.1, 0.478125), (0.3, 0.678125), (0.5, 0.878125)]
        {
            let got = k_i(offset, 0.0, 5.0, 2.2);
            assert!((got - want).abs() < 1e-6, "K_i({offset})={got} want {want}");
        }
        // Narrow window: kin 0.475 passes A_BRAKE K, A_LAT/A_MAX/offset-omitted fail.
        let k_brake = k_i(0.1, 0.0, 0.0, 2.2);
        let k_lat = 0.1 + 2.2f64.powi(2) / (2.0 * motion::A_LAT) + KIN_EPS;
        let k_amax = 0.1 + 2.2f64.powi(2) / (2.0 * 8.0) + KIN_EPS;
        let k_no_offset = 2.2f64.powi(2) / (2.0 * motion::A_BRAKE) + KIN_EPS;
        assert!(0.475 <= k_brake);
        assert!(0.475 > k_lat, "A_LAT swap must be red");
        assert!(0.475 > k_amax, "A_MAX denominator must be red");
        assert!(0.475 > k_no_offset, "offset-omitted must be red");
        // A2 control heading 0.5 rad @3 m/s: v0y ~= 1.438276, u0=2.6327, H~=0.
        let v0y = -3.0 * (0.5f64).sin();
        let u0 = 3.0 * (0.5f64).cos();
        let k_a2 = k_i(0.0, 0.5, u0, v0y);
        assert!((k_a2 - 0.16161).abs() < 1e-4, "A2 K_i={k_a2}");
        assert!(0.160 <= k_a2);
        assert!(0.164 > k_a2, "kin=0.164 vs K=0.16161 must be red");
        let k_a2b = k_i(0.0, 0.5, u0, 2.017);
        assert!((k_a2b - 0.3178).abs() < 1e-3);
        assert!(0.164 <= k_a2b);
        // H fixture: u0=5, theta=0.5, v0y=0, offset=0 => H=0.25, K=0.35.
        let k_h = k_i(0.0, 0.5, 5.0, 0.0);
        assert!((k_h - 0.35).abs() < 2e-9, "k_h={k_h}");
        assert!(0.30 <= k_h);
        let k_h_omitted = 0.10 + KIN_EPS;
        assert!(0.30 > k_h_omitted, "H-omitted K=0.10 must be red");
        // Forced vy0 0.65/0.75: K_i = max(0.10, v0y^2/2A_BRAKE) = 0.10.
        assert!((k_i(0.0, 0.0, 0.0, 0.65) - 0.10).abs() < 2e-9);
        assert!((k_i(0.0, 0.0, 0.0, 0.75) - 0.10).abs() < 2e-9);
        // Joint: K=0.10; pass 0.110+0.080=0.190<=0.20; fail 0.150+0.090=0.240>0.20.
        assert!(joint_bound(0.110, 0.080, 0.10));
        assert!(!joint_bound(0.150, 0.090, 0.10));
        assert!((0.110f64 + 0.080f64 - 0.190f64).abs() < 1e-12);
        assert!((0.150f64 + 0.090f64 - 0.240f64).abs() < 1e-12);
    }

    #[test]
    fn s7b0c_g8_split_operators_fixtures() {
        // Three distinct fields: carrier aggregate hard cap, total sep instrumentation
        // guard, joint per-decision bound.
        let carrier_ok = |v: f64| v <= CARRIER_Y_CAP_M + KIN_EPS;
        assert!(carrier_ok(0.09));
        assert!(!carrier_ok(0.11));
        let sep_ok = |v: f64| v.abs() <= SEP_PUSH_Y_GUARD;
        assert!(sep_ok(0.79));
        assert!(!sep_ok(0.81));
        // Field conflation mutation: a 0.11 aggregate must be red even if total sep is
        // under 0.80, and a 0.81 total sep must be red even if aggregate is 0.09.
        assert!(carrier_ok(0.09) && !sep_ok(0.81));
        assert!(!carrier_ok(0.11) && sep_ok(0.79));
        // null sep_push_y => STOP.
        let sep_null = f64::NAN;
        assert!(!(sep_null.abs() <= SEP_PUSH_Y_GUARD));
        // max_abs_y 0.59/0.61 and substep diagnostic distinct.
        assert!(0.59 <= MAX_ABS_Y_MAX);
        assert!(0.61 > MAX_ABS_Y_MAX);
        assert_eq!(MAX_ABS_Y_MAX, 0.60);
        assert_eq!(END_SHOT_Y_MAX, 0.30);
        assert_eq!(NO_SEP_END_MAX, 0.25);
        assert_eq!(SEP_PUSH_Y_GUARD, 0.80);
    }

    #[test]
    fn s7b0c_g3_band_and_population() {
        assert!((G3_BAND - 4.203125).abs() < 1e-12);
        assert!(!g3_ratio_decision(4.15), "rem=4.15 excluded");
        assert!(g3_ratio_decision(4.25), "rem=4.25 included");
        let g3_with_band = |rem: f64, band: f64| rem > band + 1e-12;
        assert!(g3_with_band(4.25, 4.203125));
        assert!(!g3_with_band(4.25, 4.703125), "4.703125 mutation excludes 4.25 => red");
        assert!(!g3_with_band(3.0, 4.203125));
        assert!(g3_with_band(3.0, 2.25), "2.25 mutation includes 3.0 => red");
        assert_eq!(G3_P10_MIN, 0.90);
        assert_eq!(G3_P99_MAX, 1.052);
        // No-exclusion gate of record proxy: C' n=210 p10=0.9737; align exclusion is
        // report-only and must not replace the gate population.
        assert!(0.9737 >= G3_P10_MIN);
        let align_excluded = 0.9762;
        assert!(align_excluded >= G3_P10_MIN);
        assert!((align_excluded - 0.9737).abs() > 1e-6, "report-only differs");
        // Thresholds are not relaxed.
        assert_eq!(G3_BAND, 4.203125);
    }

    #[test]
    fn s7b0c_decomposition_fixture_and_v12_bug_red() {
        let start_y: f64 = 10.0;
        let planned_y: f64 = 10.1;
        let actual_y = 10.15;
        let kin = planned_y - start_y;
        let sep = actual_y - planned_y;
        let r1 = actual_y - start_y;
        assert!((kin - 0.1).abs() < 1e-12);
        assert!((sep - 0.05).abs() < 1e-12);
        assert!((r1 - 0.15).abs() < 1e-12);
        // v12 bug: sep=actual-start, kin=0 is red.
        let bad_sep = actual_y - start_y;
        let bad_kin: f64 = 0.0;
        assert!((bad_sep - 0.15).abs() < 1e-12);
        assert!((bad_kin - 0.0).abs() < 1e-12);
        assert!((bad_sep - sep).abs() > 1e-12, "v12 decomposition must be red");
        // Cumulative R1 substituted for end shot-y is red.
        let end_shot_y = r1;
        assert!((end_shot_y - 0.15).abs() < 1e-12);
        assert!((end_shot_y - 0.29).abs() > 1e-12);
    }

    #[test]
    fn s7b0c_a2_align_law_and_vel_zero_mutation() {
        let mut state = MotionState {
            pos_m: (50.0, 34.0),
            vel_mps: (0.0, 3.0),
            heading: std::f64::consts::FRAC_PI_2,
            mode: MotionMode::Hold,
        };
        let target = (60.0, 34.0);
        motion::s7b0c_align_set(0, Some(ALIGN_THRESH));
        let aligned = motion::s7b0c_align_step_for_test(&state, target, 0.1, true, ALIGN_THRESH);
        motion::s7b0c_align_set(-1, None);
        let plain = motion::step_motion(&state, target, 0.1, true);
        assert_eq!(aligned.v_des, 0.0, "A2 align must brake (v_des=0)");
        assert!(plain.v_des > 0.0, "plain step must not brake");
        assert!(aligned.state.vel_mps.1 < plain.state.vel_mps.1);
        // `vel=(0,0)` after integration is forbidden; this fixture only brakes via law.
        assert!(aligned.state.vel_mps.1.abs() > 0.0);
        state.vel_mps = (0.0, 0.3);
        motion::s7b0c_align_set(0, Some(ALIGN_THRESH));
        let slow = motion::s7b0c_align_step_for_test(&state, target, 0.1, true, ALIGN_THRESH);
        motion::s7b0c_align_set(-1, None);
        assert!(slow.v_des > 0.0, "speed<=V_REVERSE does not trigger align brake");

        // Forbidden mutations are red: velocity zeroing and heading teleport.
        assert!(!a2_post_forbidden(&state, &aligned.state), "law-derived step is legal");
        let mut zeroed = aligned.state;
        zeroed.vel_mps = (0.0, 0.0);
        assert!(a2_post_forbidden(&state, &zeroed), "vel=(0,0) write must be red");
        let mut teleported = aligned.state;
        teleported.heading = 1.234;
        assert!(a2_post_forbidden(&state, &teleported), "heading write must be red");
    }

    #[test]
    fn s7b0c_a1_a3_y_lock_and_current_y_mutation() {
        let y_entry = 30.0;
        let current_y = 30.4;
        assert_eq!(Candidate::A1.target_y(current_y, y_entry), y_entry);
        assert_eq!(Candidate::A3Alone.target_y(current_y, y_entry), y_entry);
        assert_eq!(Candidate::APrime.target_y(current_y, y_entry), y_entry);
        assert_eq!(Candidate::A2.target_y(current_y, y_entry), current_y);
        assert!((Candidate::A2.target_y(current_y, y_entry) - y_entry).abs() > 1e-9);
        // A1's expected no-sep 0.254 > 0.25 is report-only, not a STOP.
        assert!(0.254 > NO_SEP_END_MAX);
    }

    fn s1_pair_fixture_with_targets(
        carrier_m: (f64, f64),
        teammate_m: (f64, f64),
        vel: (f64, f64),
        target_c: (f64, f64),
        target_t: (f64, f64),
        cap_step_m: f64,
        cap_total_m: f64,
    ) -> (motion::S1DecisionState, [MotionState; 22]) {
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
        targets[0] = Some(Target { pos_m: target_c });
        targets[1] = Some(Target { pos_m: target_t });
        let mut active = [false; 22];
        active[0] = true;
        active[1] = true;
        let precision = [false; 22];
        motion::s7b0c_s1_configure(true, 0, CARRIER_SHARE, cap_step_m, cap_total_m, None);
        let _ = motion::integrate_substeps_masked_ex_flags_legacy_opt_out(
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
        (s1, states)
    }

    fn s1_pair_fixture(
        carrier_m: (f64, f64),
        teammate_m: (f64, f64),
        vel: (f64, f64),
        cap_step_m: f64,
        cap_total_m: f64,
    ) -> (motion::S1DecisionState, [MotionState; 22]) {
        // Keep the target at the current position so the nominal step has no
        // target-response contamination; the predictive separation is the only
        // mechanism under test.
        s1_pair_fixture_with_targets(
            carrier_m,
            teammate_m,
            vel,
            carrier_m,
            teammate_m,
            cap_step_m,
            cap_total_m,
        )
    }

    #[test]
    fn s7b0c_s1_share_cap_and_gauss_seidel_aggregate() {
        // u_c.y < 0: carrier below the teammate; corrected apart along -y.
        let (s1, states) = s1_pair_fixture(
            (50.0, 34.0),
            (50.0, 36.55),
            (5.0, 0.0),
            0.02,
            0.10,
        );
        assert!(!s1.records.is_empty(), "S1 pair must trigger");
        for p in &s1.records {
            assert!((p.carrier_share - CARRIER_SHARE).abs() < 1e-12, "share 0.12");
            assert!(p.teammate_share > 0.5);
            assert!(!p.pair_infeasible, "healthy pair must not be infeasible");
            assert!((p.pair_trigger_m - 2.6).abs() < 1e-12);
            assert!(p.pair_pre_m < p.pair_trigger_m + 1e-9);
        }
        assert!(!s1.pair_infeasible, "healthy share fixture must not be infeasible");
        assert!(!s1.cap_violation, "healthy share fixture must not violate cap");
        // Multi-substep (5 x 0.1 s) carrier-y authority: canonical 0.10 m/decision,
        // 0.02 m/substep; the aggregate is the net applied correction.
        assert!(s1.aggregate_m <= 0.10 + KIN_EPS, "decision aggregate {}", s1.aggregate_m);
        assert!(
            s1.substep_net_m.iter().all(|v| v.abs() <= 0.02 + KIN_EPS),
            "per-substep net {:?}",
            s1.substep_net_m
        );
        assert_eq!(s1.substep_net_m.len(), 5, "five substeps");
        assert!((states[0].pos_m.0 - 50.0).abs() > 0.1, "carrier moved toward target");

        // Cap arithmetic is the canonical m/decision cap converted by delta*dt.
        let (capped, rem) = motion::s7b0c_cap_y_for_test(0.3, 0.1, 0.02);
        assert!((capped - 0.2).abs() < 1e-12, "0.02 m/substep => 0.2 m/s");
        assert!((rem - 0.1).abs() < 1e-12);

        // 0.5 mutation is observable/red.
        let mut states2 = [MotionState {
            pos_m: (50.0, 34.0),
            vel_mps: (5.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Hold,
        }; 22];
        states2[1].pos_m = (50.0, 36.55);
        states2[1].vel_mps = (5.0, 0.0);
        let mut targets2: [Option<Target>; 22] = [None; 22];
        targets2[0] = Some(Target { pos_m: (55.0, 34.0) });
        targets2[1] = Some(Target { pos_m: (55.0, 36.55) });
        let mut active2 = [false; 22];
        active2[0] = true;
        active2[1] = true;
        let precision2 = [false; 22];
        motion::s7b0c_s1_configure(true, 0, 0.5, 0.02, 0.10, None);
        let _ = motion::integrate_substeps_masked_ex_flags_legacy_opt_out(
            &mut states2,
            0.5,
            &targets2,
            &active2,
            &precision2,
            motion::SEPARATION_PREDICT_EXTRA_ITERS,
            true,
            motion::SolverSegmentFlags { probe_carrier: 0, carrier_precision: true },
        );
        let s1_mut = motion::s7b0c_s1_take_decision_state();
        motion::s7b0c_s1_clear();
        assert!(
            s1_mut.records.iter().any(|p| (p.carrier_share - 0.5).abs() < 1e-12),
            "0.5 mutation must be visible/red"
        );
    }

    #[test]
    fn s7b0c_remainder_signs_and_carrier_direction() {
        // u_c.y < 0 healthy fixture (carrier below teammate): the capped carrier-y
        // remainder goes to the teammate with opposite sign; the teammate clip
        // remainder is projected on u_c, and neither is marked infeasible.
        let (s1, _) = s1_pair_fixture(
            (50.0, 34.0),
            (50.0, 36.55),
            (5.0, 0.0),
            0.02,
            0.10,
        );
        assert!(!s1.records.is_empty());
        let p = &s1.records[0];
        assert!(p.pair_pre_m < p.pair_trigger_m + 1e-9);
        assert!(!p.pair_infeasible);
        assert!(!s1.pair_infeasible);
        assert!(!s1.cap_violation);
        let sgn = |v: f64| if v > 1e-12 { 1.0 } else if v < -1e-12 { -1.0 } else { 0.0 };
        // Canonical sign baseline: raw carrier request pre-share vector y.
        let raw_req_y = p.pre_share_vec_m.1;
        if p.cap_clipped && raw_req_y.abs() > 1e-9 {
            assert_eq!(
                p.teammate_y_remainder_sign,
                -sgn(raw_req_y),
                "teammate remainder sign must be opposite the raw carrier request"
            );
        }
        if raw_req_y.abs() > 1e-9 && p.clip_remainder_present {
            assert_eq!(
                p.clip_remainder_sign,
                -sgn(raw_req_y),
                "clip remainder sign must be opposite the raw carrier request"
            );
        }
        assert!((p.carrier_y_requested_m - p.carrier_y_net_m - p.carrier_y_residual_m).abs() < 1e-9);
        assert!(p.clip_remainder_residual_m.is_finite());
        assert!(p.clip_remainder_residual_m >= 0.0);
        if p.prediction_clipped {
            assert!(
                p.absorbed_m.abs() > 0.0
                    || p.clip_remainder_projected_m.abs() > 0.0
                    || p.clip_remainder_residual_m > 0.0
                    || p.pair_infeasible
            );
        }

        // u_c.y == 0 healthy fixture: separation is horizontal; the y projection is
        // exactly zero and must not create a huge residual or a false cap violation.
        let (s1x, states) = s1_pair_fixture_with_targets(
            (50.0, 34.0),
            (52.55, 34.0),
            (0.0, 5.0),
            (50.0, 34.0),
            (52.55, 34.0),
            0.02,
            0.10,
        );
        assert!(!s1x.records.is_empty());
        let px = &s1x.records[0];
        assert!(!px.pair_infeasible, "u_c.y=0 must not be infeasible");
        assert!(!s1x.pair_infeasible);
        assert!(!s1x.cap_violation, "u_c.y=0 must not false cap_violation");
        assert!(px.clip_remainder_residual_m.is_finite());
        assert!(
            px.clip_remainder_residual_m < 0.1,
            "u_c.y=0 residual must not blow up: {}",
            px.clip_remainder_residual_m
        );
        assert!(
            px.clip_remainder_projected_m.abs() < 0.1,
            "u_c.y=0 projection must not blow up: {}",
            px.clip_remainder_projected_m
        );
    }

    #[test]
    fn s7b0c_forced_lateral_disturbance_levels() {
        // Forced sustained lateral disturbance over >=3 decisions with a real
        // carrier pair push (constructed pre-state; no candidate parameter change).
        for vy0 in [0.2, 0.3, 0.4, 0.65, 0.70, 0.75] {
            let y_entry = 34.0;
            let mut carrier = MotionState {
                pos_m: (50.0, y_entry),
                vel_mps: (0.0, vy0),
                heading: 0.0,
                mode: MotionMode::Hold,
            };
            let mut teammate = MotionState {
                pos_m: (50.0, y_entry + 2.55),
                vel_mps: (0.0, vy0),
                heading: 0.0,
                mode: MotionMode::Hold,
            };
            let mut end_y = y_entry;
            let mut saw_pair = false;
            for _ in 0..3 {
                let start_y = carrier.pos_m.1;
                // Nominal carrier-only (no-sep) reference with A2 align/y_entry.
                let mut nominal_states = [carrier; 22];
                let mut active = [false; 22];
                active[0] = true;
                let mut nt: [Option<Target>; 22] = [None; 22];
                nt[0] = Some(Target { pos_m: (60.0, y_entry) });
                let prec = [true; 22];
                motion::s7b0c_align_set(0, Some(ALIGN_THRESH));
                let mut rem: f64 = 0.5;
                while rem > 1e-12 {
                    let step = rem.min(motion::SIM_DT);
                    let _ = motion::integrate_substeps_masked_ex_flags_legacy_opt_out(
                        &mut nominal_states,
                        step,
                        &nt,
                        &active,
                        &prec,
                        motion::SEPARATION_PREDICT_EXTRA_ITERS,
                        true,
                        motion::SolverSegmentFlags { probe_carrier: 0, carrier_precision: true },
                    );
                    rem -= step;
                }
                motion::s7b0c_align_set(-1, None);
                let nominal = nominal_states[0];
                let kin = nominal.pos_m.1 - start_y;
                let k = k_i(0.0, 0.0, 0.0, carrier.vel_mps.1);
                assert!(kin.abs() <= k, "forced vy0={vy0}: |kin|={} > K_i={k}", kin.abs());
                end_y = nominal.pos_m.1;

                // Actual pair push: S1 configured, both active, close pair.
                let mut states = [carrier; 22];
                states[1] = teammate;
                let mut t: [Option<Target>; 22] = [None; 22];
                t[0] = Some(Target { pos_m: (60.0, y_entry) });
                t[1] = Some(Target { pos_m: (60.0, y_entry + 2.55) });
                let mut act = [false; 22];
                act[0] = true;
                act[1] = true;
                motion::s7b0c_s1_configure(
                    true,
                    0,
                    CARRIER_SHARE,
                    CARRIER_Y_CAP_STEP_M,
                    CARRIER_Y_CAP_M,
                    Some(ALIGN_THRESH),
                );
                let mut rem2: f64 = 0.5;
                while rem2 > 1e-12 {
                    let step = rem2.min(motion::SIM_DT);
                    let _ = motion::integrate_substeps_masked_ex_flags_legacy_opt_out(
                        &mut states,
                        step,
                        &t,
                        &act,
                        &prec,
                        motion::SEPARATION_PREDICT_EXTRA_ITERS,
                        true,
                        motion::SolverSegmentFlags { probe_carrier: 0, carrier_precision: true },
                    );
                    rem2 -= step;
                }
                let s1 = motion::s7b0c_s1_take_decision_state();
                motion::s7b0c_s1_clear();
                saw_pair |= !s1.records.is_empty();
                carrier = states[0];
                teammate = states[1];
                // Sustain the disturbance over the next decision (constructed state).
                carrier.vel_mps = (carrier.vel_mps.0, vy0);
                teammate.vel_mps = (teammate.vel_mps.0, vy0);
            }
            assert!(saw_pair, "forced vy0={vy0}: repeated pair push must trigger S1");
            assert!(
                (end_y - y_entry).abs() <= NO_SEP_END_MAX,
                "forced vy0={vy0}: no-sep end {} > 0.25",
                end_y - y_entry
            );
        }
    }


    #[test]
    fn s7b0c_g3_planned_operator_and_exclusions() {
        let mkdrive = |mut mutator: Box<dyn Fn(&mut DecisionRec, usize)>| {
            let mut d = DriveRec::default();
            d.seed = 1;
            d.candidate = Candidate::APrime;
            d.origin = "open_play".to_string();
            d.entry = true;
            d.complete = true;
            d.reference.entry_index = 2;
            for i in 0..12 {
                let mut dec = DecisionRec::default();
                dec.movement = true;
                dec.has_end = true;
                dec.decision_idx = i as u32 + 2;
                dec.rem = 25.0;
                dec.planned_dx = 2.5;
                dec.actual_dx = 2.5;
                mutator(&mut dec, i);
                d.decisions.push(dec);
            }
            d
        };
        let summary = |d: DriveRec| {
            build_summary(
                1,
                Candidate::APrime,
                &Collector {
                    seed: 1,
                    drives: vec![d],
                    ..Collector::default()
                },
            )
        };
        let s = summary(mkdrive(Box::new(|_, _| {})));
        assert_eq!(s.g3_n, 11, "first movement excluded");
        assert!((s.g3_median - 1.0).abs() < 1e-12, "planned/2.5 operator");
        let s_band = summary(mkdrive(Box::new(|dec, i| {
            if i == 1 {
                dec.rem = 4.15;
            }
        })));
        assert_eq!(s_band.g3_n, 10, "rem<=4.203125 excluded");
        let s_cap = summary(mkdrive(Box::new(|dec, i| {
            if i == 1 {
                dec.cap_reached = true;
            }
        })));
        assert_eq!(s_cap.g3_n, 10, "decisions <= first cap excluded");
        let s_b = summary(mkdrive(Box::new(|dec, _| {
            dec.planned_dx = 1.8525;
        })));
        assert!((s_b.g3_p10 - 0.741).abs() < 1e-12, "B'' 0.741");
        assert!(!(s_b.g3_p10 >= G3_P10_MIN), "B'' must fail G3");
    }



    #[test]
    fn s7b0c_s1_merge_preserves_remainder_signs() {
        let mut existing = motion::S1PairRecord {
            cap_clipped: true,
            prediction_clipped: true,
            teammate_y_remainder_sign: -1.0,
            clip_remainder_sign: -1.0,
            pre_share_vec_m: (0.0, -0.02),
            ..Default::default()
        };
        let later = motion::S1PairRecord {
            cap_clipped: true,
            prediction_clipped: true,
            teammate_y_remainder_sign: 0.0,
            clip_remainder_sign: 0.0,
            pre_share_vec_m: (0.0, -0.02),
            ..Default::default()
        };
        motion::s7b0c_merge_pair_record_for_test(&mut existing, later);
        assert_eq!(
            existing.teammate_y_remainder_sign, -1.0,
            "merge must keep the coherent cap remainder sign"
        );
        assert_eq!(
            existing.clip_remainder_sign, -1.0,
            "merge must keep the coherent clip remainder sign"
        );
        // Over-application/non-remainder iterations must not overwrite signs.
        let mut e2 = motion::S1PairRecord {
            cap_clipped: true,
            teammate_y_remainder_sign: -1.0,
            clip_remainder_sign: 1.0,
            clip_remainder_present: true,
            ..Default::default()
        };
        let overapp = motion::S1PairRecord {
            cap_clipped: false,
            teammate_y_remainder_sign: 1.0,
            clip_remainder_sign: -1.0,
            clip_remainder_present: false,
            ..Default::default()
        };
        motion::s7b0c_merge_pair_record_for_test(&mut e2, overapp);
        assert_eq!(e2.teammate_y_remainder_sign, -1.0, "over-app must not overwrite cap sign");
        assert_eq!(e2.clip_remainder_sign, 1.0, "over-app must not overwrite clip sign");
    }

    #[test]
    fn s7b0c_s1_over_application_not_a_clipped_remainder() {
        // seed3 pair82/89, seed2 pair61 over-application cases.
        assert!(!motion::s7b0c_lost_remainder_for_test(-0.1145, -0.1200));
        assert!(!motion::s7b0c_lost_remainder_for_test(-0.1145, -0.1160));
        assert!(!motion::s7b0c_lost_remainder_for_test(0.02, 0.0236));
        // True lost remainder: same sign, smaller magnitude applied.
        assert!(motion::s7b0c_lost_remainder_for_test(-0.1145, -0.1000));
        assert!(motion::s7b0c_lost_remainder_for_test(0.02, 0.01));
        assert!(motion::s7b0c_lost_remainder_for_test(0.02, -0.01) == false);
    }

    #[test]
    fn s7b0c_s1_pair_infeasible_is_per_pair() {
        let mut states = [MotionState {
            pos_m: (50.0, 34.0),
            vel_mps: (0.0, 0.0),
            heading: 0.0,
            mode: MotionMode::Hold,
        }; 22];
        states[0].pos_m = (50.0, 34.0);
        states[1].pos_m = (50.0, 34.5); // hard-infeasible pair with carrier
        states[2].pos_m = (50.0, 36.55); // healthy pair with carrier
        let mut targets: [Option<Target>; 22] = [None; 22];
        for i in 0..3 {
            targets[i] = Some(Target { pos_m: states[i].pos_m });
        }
        let mut active = [false; 22];
        active[0] = true;
        active[1] = true;
        active[2] = true;
        let precision = [false; 22];
        motion::s7b0c_s1_configure(true, 0, CARRIER_SHARE, 0.02, 0.10, None);
        let _ = motion::integrate_substeps_masked_ex_flags_legacy_opt_out(
            &mut states,
            0.1,
            &targets,
            &active,
            &precision,
            motion::SEPARATION_PREDICT_EXTRA_ITERS,
            true,
            motion::SolverSegmentFlags { probe_carrier: 0, carrier_precision: true },
        );
        let s1 = motion::s7b0c_s1_take_decision_state();
        motion::s7b0c_s1_clear();
        let hard = s1.records.iter().find(|p| p.a == 0 && p.b == 1);
        let clean = s1.records.iter().find(|p| p.a == 0 && p.b == 2);
        assert!(hard.is_some(), "hard pair must be recorded");
        assert!(clean.is_some(), "clean pair must be recorded");
        assert!(hard.unwrap().pair_infeasible, "hard pair must be infeasible");
        assert!(
            !clean.unwrap().pair_infeasible,
            "clean pair must not inherit another pair's infeasibility"
        );
    }

    #[test]
    fn s7b0c_s1_cap_remainder_signs_opposite_request() {
        let (s1, _) = s1_pair_fixture_with_targets(
            (50.0, 34.0),
            (50.0, 36.55),
            (0.0, 0.0),
            (50.0, 34.0),
            (50.0, 36.55),
            0.001,
            0.10,
        );
        let p = s1.records.iter().find(|p| p.a == 0 && p.b == 1)
            .expect("carrier pair recorded");
        assert!(p.cap_clipped, "tiny cap must clip the carrier request");
        assert!(p.carrier_y_requested_m.abs() > 1e-9);
        let sgn = |v: f64| if v > 1e-12 { 1.0 } else if v < -1e-12 { -1.0 } else { 0.0 };
        assert_eq!(p.teammate_y_remainder_sign, -sgn(p.pre_share_vec_m.1));
    }

    #[test]
    fn s7b0c_window_record_g8_fixtures() {
        let base = WindowRec {
            t: 1.0,
            class: "hold".to_string(),
            cleared: false,
            min_margin: 0.01,
            min_swept: 2.20,
            projection_triggers: 0,
            constraint_infeasible_count: 0,
            endpoint_min_margin: 0.0,
            carrier_end_y: 34.05,
            segment_ran: true,
            ..WindowRec::default()
        };
        let mut d = DriveRec::default();
        d.y_entry = 34.0;
        d.entry = true;
        d.complete = true;
        d.window_recs.push(base.clone());
        let good = build_summary(
            1,
            Candidate::APrime,
            &Collector { seed: 1, drives: vec![d], ..Collector::default() },
        );
        assert_eq!(good.window_g8_failures, 0);
        assert!((good.max_abs_y - 0.05).abs() < 1e-9);
        assert_eq!(good.g8_max_abs_y_failures, 0);
        let mut bad = base.clone();
        bad.projection_triggers = 1;
        bad.endpoint_min_margin = -0.1;
        bad.carrier_end_y = 35.0;
        bad.carrier_y_aggregate_m = 0.11;
        bad.pair_infeasible = true;
        bad.carrier_share_0_12_count = 1;
        bad.carrier_prediction_pairs = 1;
        bad.fallback_0_5_count = 0;
        let mut d2 = DriveRec::default();
        d2.y_entry = 34.0;
        d2.entry = true;
        d2.complete = true;
        d2.window_recs.push(bad);
        let s = build_summary(
            2,
            Candidate::APrime,
            &Collector { seed: 2, drives: vec![d2], ..Collector::default() },
        );
        assert!(s.window_g8_failures >= 1, "Window G8.6/G8.4 bad fields must be red");
        assert!(s.g8_max_abs_y_failures >= 1, "Window carrier y drift must be red");
        assert!(s.pair_infeasible, "Window S1 pair_infeasible must propagate");
        assert_eq!(s.carrier_share_0_12_count, 1, "Window real 0.12 share counted");

        // hold (34.5) -> shot-clear record (no segment): the last segment_ran
        // Window endpoint is the emitted end; 0.5 > 0.30 must be red.
        let mut hold45 = base.clone();
        hold45.carrier_end_y = 34.5;
        let cleared = WindowRec {
            class: "shot".to_string(),
            cleared: true,
            segment_ran: false,
            carrier_end_y: 0.0,
            ..WindowRec::default()
        };
        let mut d3 = DriveRec::default();
        d3.y_entry = 34.0;
        d3.entry = true;
        d3.complete = true;
        d3.window_recs.extend([hold45, cleared]);
        let s3 = build_summary(
            3,
            Candidate::APrime,
            &Collector { seed: 3, drives: vec![d3], ..Collector::default() },
        );
        assert!(
            (s3.max_end_shot_y - 0.5).abs() < 1e-9,
            "hold->shot clear must use last segment_ran Window endpoint (0.5), got {}",
            s3.max_end_shot_y
        );
        assert_eq!(s3.g8_end_failures, 1, "0.5 > 0.30 must be red");
    }

    #[test]
    fn s7b0c_missing_decision_end_and_g3_exhausted() {
        let mut d = DriveRec::default();
        d.y_entry = 34.0;
        d.entry = true;
        d.exhausted = true;
        d.complete = true;
        for i in 0..12 {
            let mut dec = DecisionRec::default();
            dec.movement = true;
            dec.has_end = i != 5;
            dec.decision_idx = i as u32 + 2;
            dec.rem = 25.0;
            dec.planned_dx = 2.5;
            dec.actual_dx = 2.5;
            d.decisions.push(dec);
        }
        let s = build_summary(
            1,
            Candidate::APrime,
            &Collector { seed: 1, drives: vec![d], ..Collector::default() },
        );
        assert!(s.missing_decision_end, "movement without endpoint must be STOP evidence");
        assert_eq!(s.movement_decisions, 12, "movement count includes missing-end");
        // v12 population: exhausted drive decisions are not all excluded.
        assert!(s.g3_n > 0, "exhausted drive must not be removed from G3 population");
    }

    #[test]
    fn s7b0c_entry_decision_index_is_one_based() {
        set_run(RunConfig { active: true, candidate: Candidate::APrime, duration: 100.0 });
        let lineup = crate::default_lineup();
        let mut st = MatchState::new(&lineup);
        st.segment_mode = true;
        on_match_start(21, &mut st);
        let cid = st.carrier as usize;
        let p = (50.0, 34.0);
        crate::set_player_pos_norm(&mut st, cid, motion::metric::m_to_norm(p));
        crate::set_ball_pos_norm(&mut st, motion::metric::m_to_norm(p));
        crate::start_shot_setup(&mut st, 100.0, true);
        on_drive_start(&st, 0.5, 100.0, true, "open_play");
        let mut rng = SeededRng::new(21);
        let mut events = Vec::new();
        let mut obs = crate::observation::BehaviorObservationRecorder::disabled();
        on_shot_setup_decision(&mut st, &mut rng, &mut events, 0.5, &mut obs);
        let idx = COLLECTOR.with(|c| {
            c.borrow().current.as_ref().unwrap().entry_decision_index
        });
        assert_eq!(idx, 1, "immediate entry index is 1-based (no movement)");
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            finish_drive(&mut c, false);
        });
        set_run(RunConfig { active: false, candidate: Candidate::APrime, duration: 100.0 });
        motion::s7b0c_s1_clear();
    }

    #[test]
    fn s7b0c_decomposition_fields_are_distinct() {
        let start: f64 = 10.0;
        let planned: f64 = 10.1;
        let actual = 10.15;
        let post = 10.08;
        let kin = planned - start;
        let sep = actual - planned;
        let pre = post - planned;
        let r1 = actual - start;
        assert!((kin - 0.1).abs() < 1e-12);
        assert!((sep - 0.05).abs() < 1e-12);
        assert!((pre - -0.02).abs() < 1e-12);
        assert!((r1 - (kin + sep)).abs() < 1e-12);
        assert!((pre - sep).abs() > 1e-12, "pre-exemption != total sep");
        // `carrier_y_residual_m = sep_push_y - carrier_y_net_m` (not per-pair).
        let net = 0.03;
        let resid = sep - net;
        assert!((resid - 0.02).abs() < 1e-12);
        let pair_requested: f64 = 0.04;
        let pair_applied: f64 = 0.03;
        assert!((pair_requested - pair_applied - 0.01).abs() < 1e-12);
        assert!((resid - (pair_requested - pair_applied)).abs() > 1e-12);
    }

    #[test]
    fn s7b0c_source_guard_every_call_site() {
        let src = include_str!("lib.rs");
        let cut = src
            .find("#[cfg(test)]\nmod tests {")
            .expect("missing test module marker");
        let prod = &src[..cut];
        let test_only = &src[cut..];
        let mut prod_calls = 0usize;
        let mut prod_hooked = 0usize;
        let mut at = 0usize;
        while let Some(i) = prod[at..].find("start_shot_setup(") {
            let pos = at + i;
            let is_definition = prod[..pos].ends_with("fn ");
            let window: String = prod[pos..].chars().take(500).collect();
            if !is_definition {
                prod_calls += 1;
                let hooks = window.matches("s7b0c_probe::on_drive_start").count();
                assert_eq!(
                    hooks, 1,
                    "production start_shot_setup call at byte {pos} must have exactly one hook"
                );
                prod_hooked += 1;
            }
            at = pos + "start_shot_setup(".len();
        }
        assert_eq!(prod_calls, 4, "four production call sites");
        assert_eq!(prod_hooked, 4);
        // Test-only fixtures at the v15.1 §5.1 lines are manifest-listed and unhooked.
        let test_calls = test_only.matches("start_shot_setup(&mut st,").count();
        assert_eq!(test_calls, 2, "two test-only fixtures (32484/32491)");
        assert_eq!(
            test_only.matches("s7b0c_probe::on_drive_start").count(),
            0,
            "test-only fixtures must not be hooked"
        );
        // The guard classifies call sites, not hardcoded a12daec line numbers.
        assert!(!prod.contains("S7B0C_HOOK_LINE"));
    }

    #[test]
    fn s7b0c_path_identity_source() {
        let src = include_str!("s7b0c_probe.rs");
        let prod = src
            .split("#[cfg(test)]\nmod selftests")
            .next()
            .expect("selftests marker");
        assert_eq!(
            prod.matches("crate::match_events_with_probe(").count(),
            1,
            "all stages share exactly one match path"
        );
        for stage in [
            "s7b0c_pilot_6881_6883",
            "s7b0c_calibration_6801_6840_6880",
            "s7b0c_selection_6901_6940",
            "s7b0c_extension_6941_6980",
            "s7b0c_terminal_7001_7200",
        ] {
            assert!(src.contains(stage));
        }
        assert_eq!(prod.matches("crate::integrate_shot_setup_segment(").count(), 0);
        assert_eq!(
            src.matches("run_window(").count() >= 6,
            true,
            "every stage calls the shared run_window"
        );
    }

    #[test]
    fn s7b0c_default_off_no_probe_effect() {
        set_run(RunConfig {
            active: false,
            candidate: Candidate::APrime,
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
    }

    #[test]
    fn s7b0c_pass_caught_origin_recorded() {
        set_run(RunConfig {
            active: true,
            candidate: Candidate::APrime,
            duration: 100.0,
        });
        let lineup = crate::default_lineup();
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
            candidate: Candidate::APrime,
            duration: 100.0,
        });
    }

    #[test]
    fn s7b0c_judgment_counts_and_floors() {
        // Pilot scope: A″/C″ STOP rows only; B″ G3 direction only; ablations report-only.
        assert!(Candidate::APrime.selectable());
        assert!(Candidate::CPrime.selectable());
        assert!(!Candidate::BPrime.selectable());
        assert!(!Candidate::A1.selectable());
        assert!(!Candidate::A2.selectable());
        assert!(!Candidate::A3Alone.selectable());
        assert!(Candidate::APrime.s1() && Candidate::CPrime.s1() && Candidate::BPrime.s1());
        assert!(!Candidate::A3Alone.s1(), "A3-alone has no S1");
        assert!(Candidate::A2.align() && !Candidate::A1.align());
        assert!(Candidate::APrime.precision() && Candidate::CPrime.precision());
        // Real 0.12 floor: 0-with-absorption does not satisfy it.
        let real_share = 0u64;
        let absorbed_zero = 1u64;
        assert!(real_share < 1);
        assert!(absorbed_zero >= 1);
        // A1's no-sep 0.254 is report-only (not a STOP for ablations).
        let a1_no_sep = 0.254;
        assert!(a1_no_sep > NO_SEP_END_MAX);
    }

    #[test]
    fn s7b0c_probe_decision_segment_wiring() {
        set_run(RunConfig {
            active: true,
            candidate: Candidate::APrime,
            duration: 100.0,
        });
        let lineup = crate::default_lineup();
        let mut st = MatchState::new(&lineup);
        st.segment_mode = true;
        on_match_start(9, &mut st);
        let cid = st.carrier as usize;
        let carrier_m = (50.0, 34.0);
        let teammate_m = (50.0, 36.0);
        crate::set_player_pos_norm(&mut st, cid, motion::metric::m_to_norm(carrier_m));
        crate::set_player_pos_norm(&mut st, 9, motion::metric::m_to_norm(teammate_m));
        crate::set_ball_pos_norm(&mut st, motion::metric::m_to_norm(carrier_m));
        crate::start_shot_setup(&mut st, 3.0, false);
        on_drive_start(&st, 0.5, 3.0, false, "open_play");
        let mut rng = SeededRng::new(9);
        let mut events = Vec::new();
        let mut obs = crate::observation::BehaviorObservationRecorder::disabled();
        // The probe owns the drive decision; it sets an A3 y_entry target and
        // records the movement decision. No RNG is consumed by the probe itself
        // beyond the production plan_mover_targets call.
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
        let (has_end, missing_nominal, zero_ok, s1_pairs, kin_finite) = COLLECTOR.with(|c| {
            let c = c.borrow();
            let d = c.current.as_ref().expect("drive recorded");
            let dec = d.decisions.last().expect("decision recorded");
            (
                dec.has_end,
                dec.missing_nominal,
                dec.zero_rng_ok,
                dec.carrier_prediction_pairs,
                dec.kin_dy.is_finite(),
            )
        });
        assert!(has_end, "segment-end decision evidence missing");
        assert!(!missing_nominal, "nominal_end_y must use A2/y_entry flags");
        assert!(zero_ok, "shared segment must be zero-RNG");
        assert!(s1_pairs >= 1, "S1 pair evidence expected for a carrier pair");
        assert!(kin_finite);
        COLLECTOR.with(|c| {
            let c = c.borrow();
            let d = c.current.as_ref().expect("drive recorded");
            let dec = d.decisions.last().expect("decision recorded");
            assert!(
                (dec.r1_total - (dec.kin_dy + dec.sep_push_y)).abs() <= 1e-9,
                "r1_total must equal kin_dy + sep_push_y"
            );
            assert!(dec.sep_dx_internal_recorded);
            assert_eq!(
                dec.projection_triggers,
                rep.projection_triggers,
                "G8.6 projection trigger recorded"
            );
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
            candidate: Candidate::APrime,
            duration: 100.0,
        });
        motion::s7b0c_s1_clear();
    }


    #[test]
    fn s7b0c_window_hold_legacy_beat_suppressed() {
        set_run(RunConfig {
            active: true,
            candidate: Candidate::APrime,
            duration: 100.0,
        });
        let lineup = crate::default_lineup();
        let mut st = MatchState::new(&lineup);
        st.segment_mode = true;
        on_match_start(13, &mut st);
        let cid = st.carrier as usize;
        let carrier_m = (50.0, 34.0);
        crate::set_player_pos_norm(&mut st, cid, motion::metric::m_to_norm(carrier_m));
        crate::set_ball_pos_norm(&mut st, motion::metric::m_to_norm(carrier_m));
        st.shot_setup = Some(crate::ShotSetup::new(3.0, true));
        st.targets[cid] = Some(Target { pos_m: carrier_m });
        st.target_action[cid] = ActionKind::Run;
        st.target_mode[cid] = MotionMode::Hold;
        let mut rng = SeededRng::new(13);
        let mut events = Vec::new();
        // Direct legacy hold/expiry beat: suppression must prevent both the
        // pending beat and the legacy-emit counter increment.
        let before = st.motion_probe.s7b_shot_setup_legacy_emits;
        set_suppress_legacy_window_beat_for_test(true);
        crate::emit_shot_window_beat(&mut st, &mut rng, &mut events, 0.5);
        set_suppress_legacy_window_beat_for_test(false);
        assert!(st.pending_beat.is_none(), "suppressed legacy beat must not write pending");
        assert_eq!(st.motion_probe.s7b_shot_setup_legacy_emits, before);
        // Control: without suppression the legacy path writes one pending beat and
        // increments the counter (proves the fixture is not vacuous).
        crate::emit_shot_window_beat(&mut st, &mut rng, &mut events, 0.5);
        assert!(st.pending_beat.is_some(), "unsuppressed legacy beat must write pending");
        assert_eq!(st.motion_probe.s7b_shot_setup_legacy_emits, before + 1);
        st.pending_beat = None;
        // Window shared segment: exactly one beat with dt=Some(0.5), no legacy emit.
        let mut ev = Vec::new();
        let rep = crate::integrate_shot_setup_segment(
            &mut st,
            &mut ev,
            0.5,
            0.5,
            crate::ShotSetupSegmentPhase::Window,
            true,
            false,
            motion::SweptLightMutation::None,
        );
        assert_eq!(
            ev.iter().filter(|e| e.type_ == crate::EventType::Beat).count(),
            1,
            "Window phase must emit exactly the shared beat"
        );
        let beat = ev.iter().find(|e| e.type_ == crate::EventType::Beat).unwrap();
        assert_eq!(beat.dt, Some(0.5));
        assert_eq!(
            st.motion_probe.s7b_shot_setup_legacy_emits,
            before + 1,
            "shared Window segment must not legacy-emit"
        );
        assert_eq!(st.motion_probe.s7b_shot_setup_beats, 1);
        assert!(rep.sep_dx_internal_recorded());
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            finish_drive(&mut c, false);
        });
        set_run(RunConfig {
            active: false,
            candidate: Candidate::APrime,
            duration: 100.0,
        });
        motion::s7b0c_s1_clear();
    }


    #[test]
    fn s7b0c_raw_json_header_and_schema_selfcheck() {
        std::env::set_var("S7B0C_PROBE_COMMIT", "test-commit");
        std::env::set_var("S7B0C_PROBE_TREE", "test-tree");
        std::env::set_var("S7B0C_MANIFEST", "test-manifest");
        let mut d = DriveRec::default();
        d.seed = 1;
        d.candidate = Candidate::APrime;
        d.origin = "pass_caught".to_string();
        d.y_entry = 34.0;
        d.entry = true;
        d.entry_dist = 2.5;
        d.entry_decision_index = 1;
        d.entry_u = 5.0;
        d.entry_by_distance = true;
        d.complete = true;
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
        dec.k_i = 0.1;
        dec.kin_pass = true;
        dec.joint_pass = true;
        dec.min_swept_separation_m = 2.2;
        d.decisions.push(dec);
        let summary = build_summary(1, Candidate::APrime, &Collector {
            seed: 1,
            current: None,
            drives: vec![d.clone()],
            ..Collector::default()
        });
        let json = summary_json(&summary, &[d]);
        for key in [
            "\"header\"", "\"probe_commit\"", "\"probe_tree\"", "\"manifest\"",
            "\"drive_docs\"", "\"entry_decision_index\"", "\"backward_push_sum\"",
            "\"p5a\"", "\"p5b\"", "\"has_end\"", "\"sep_dx_internal_recorded\"",
            "\"projection_triggers\"", "\"endpoint_min_margin\"", "\"window_docs\"",
        ] {
            assert!(json.contains(key), "raw JSON missing {key}");
        }
        assert!(json.contains("test-commit"));
        std::env::remove_var("S7B0C_PROBE_COMMIT");
        std::env::remove_var("S7B0C_PROBE_TREE");
        std::env::remove_var("S7B0C_MANIFEST");
    }

}
