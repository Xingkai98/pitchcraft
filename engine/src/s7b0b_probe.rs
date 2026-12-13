//! S7b-0b **test-only candidate probe** (v12 §5.2/§9/§12).
//!
//! Compiled only under `#[cfg(all(test))]`. It never exists in production builds and
//! never changes default (`ShotSetupMode::Off`) behavior: candidate injection is active
//! only when `set_run` is called by the `--lib` probe tests.
//!
//! The probe binds the frozen A'/C'/B' candidate physics (v12 §6) to the S7b-0a
//! shared production segment and records the v12 §12.1 raw evidence. It is deliberately
//! **not** a mechanism: the drive/window lifecycle follows the production ShotSetup
//! decision math, and the shared segment is the only movement/emit path.
//!
//! Zero RNG: candidate target selection, mover planning, segment integration and
//! emission are all RNG-free; `rng_state_of` is recorded before/after each drive
//! decision and each entry/window segment.

#![allow(dead_code)]

use std::cell::{Cell, RefCell};

use crate::motion::{self, MotionMode, MotionState, Target};
use crate::{ActionKind, MatchState, SeededRng, CARRIER_SPEED_MS, DECISION_DT, PITCH_LENGTH_M};

pub(crate) const ENTRY_EPS: f64 = 1e-9;
pub(crate) const CAP_EPS: f64 = 1e-6;
pub(crate) const STEP_M: f64 = 2.5;
pub(crate) const FAR_WAYPOINT_M: f64 = 8.0;

/// v12 §6 candidate IDs (ASCII filenames use A_prime / C_prime / B_prime).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Candidate {
    APrime,
    CPrime,
    BPrime,
}

impl Candidate {
    pub(crate) fn from_env(s: &str) -> Option<Self> {
        match s {
            "A" | "A_prime" | "A'" => Some(Self::APrime),
            "C" | "C_prime" | "C'" => Some(Self::CPrime),
            "B" | "B_prime" | "B'" => Some(Self::BPrime),
            _ => None,
        }
    }
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::APrime => "A_prime",
            Self::CPrime => "C_prime",
            Self::BPrime => "B_prime",
        }
    }
    pub(crate) fn selectable(self) -> bool {
        !matches!(self, Self::BPrime)
    }
    /// Frozen carrier arrival precision: A'/B' = 0.25 m, C' = 1.0 m.
    pub(crate) fn precision(self) -> bool {
        !matches!(self, Self::CPrime)
    }
    /// Frozen gate-5 entry tolerance.
    pub(crate) fn entry_tol(self) -> f64 {
        match self {
            Self::CPrime => 1.0,
            _ => 0.25,
        }
    }
    /// Frozen x-only target. `rem = max(dist_to_goal - target_dist, 0)`.
    pub(crate) fn target_x(self, p_x: f64, dir: f64, rem: f64) -> f64 {
        let step = match self {
            Self::APrime => rem,
            Self::CPrime => rem.min(FAR_WAYPOINT_M),
            Self::BPrime => rem.min(STEP_M),
        };
        (p_x + dir * step).clamp(0.0, PITCH_LENGTH_M)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RunConfig {
    pub(crate) active: bool,
    pub(crate) candidate: Candidate,
    pub(crate) protection: bool,
    pub(crate) duration: f64,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig {
            active: false,
            candidate: Candidate::APrime,
            protection: false,
            duration: 5400.0,
        }
    }
}

thread_local! {
    static RUN: RefCell<RunConfig> = RefCell::new(RunConfig::default());
    static SUPPRESS_LEGACY_BEAT: Cell<bool> = Cell::new(false);
    static COLLECTOR: RefCell<Collector> = RefCell::new(Collector::default());
    static SUMMARIES: RefCell<Vec<SeedSummary>> = RefCell::new(Vec::new());
}

pub(crate) fn active() -> bool {
    RUN.with(|r| r.borrow().active)
}

pub(crate) fn suppress_legacy_window_beat() -> bool {
    SUPPRESS_LEGACY_BEAT.with(|s| s.get())
}

pub(crate) fn set_run(cfg: RunConfig) {
    RUN.with(|r| *r.borrow_mut() = cfg);
    SUMMARIES.with(|s| s.borrow_mut().clear());
    println!(
        "S7B0B_ENGINE_ACTIVE candidate={} protection={}",
        cfg.candidate.id(),
        if cfg.protection { "on" } else { "off" }
    );
}

pub(crate) fn take_summaries() -> Vec<SeedSummary> {
    SUMMARIES.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// Called from `match_events_with_probe` for every match: resets the collector and
/// switches the newly created `MatchState` to the probe mode when the run is active.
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
        st.shot_setup_probe_swept_light = cfg.protection;
        st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
    }
}

fn goal_x_for(dir: f64) -> f64 {
    if dir > 0.0 {
        PITCH_LENGTH_M
    } else {
        0.0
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
    (m.vel_mps.0.powi(2) + m.vel_mps.1.powi(2)).sqrt()
}

fn norm_angle(mut a: f64) -> f64 {
    while a > std::f64::consts::PI {
        a -= 2.0 * std::f64::consts::PI;
    }
    while a < -std::f64::consts::PI {
        a += 2.0 * std::f64::consts::PI;
    }
    a
}

fn heading_of(m: &MotionState) -> f64 {
    m.heading
}

// ===== reference simulation (carrier-only, frozen integrator contract) =====

#[derive(Debug, Clone, Copy, Default)]
struct RefEntry {
    index: u32,
    dist: f64,
    ticks_left: u32,
    exhausted: bool,
}

fn carrier_only_step(state: &mut MotionState, target_x: f64, precision: bool) {
    let mut states = [*state; 22];
    states[0].mode = MotionMode::Hold;
    let mut targets: [Option<Target>; 22] = [None; 22];
    targets[0] = Some(Target {
        pos_m: (target_x, state.pos_m.1),
    });
    let mut active = [false; 22];
    active[0] = true;
    let mut prec = [false; 22];
    prec[0] = precision;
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
            motion::SolverSegmentFlags::default(),
        );
        remaining -= step;
    }
    *state = states[0];
}

fn reference_drive(start: &MotionState, target_dist: f64, cand: Candidate, dir: f64) -> RefEntry {
    let mut state = *start;
    let goal_x = goal_x_for(dir);
    for k in 1..=17u32 {
        let dist = dir * (goal_x - state.pos_m.0);
        if dist <= target_dist + cand.entry_tol() + ENTRY_EPS {
            return RefEntry {
                index: k,
                dist,
                ticks_left: 16u32.saturating_sub(k - 1),
                exhausted: false,
            };
        }
        if k == 17 {
            return RefEntry {
                index: 17,
                dist,
                ticks_left: 0,
                exhausted: true,
            };
        }
        let rem = (dist - target_dist).max(0.0);
        let tx = cand.target_x(state.pos_m.0, dir, rem);
        carrier_only_step(&mut state, tx, cand.precision());
    }
    unreachable!()
}

/// Report-only R16(v0): x displacement reachable in 16 decision windows.
fn r16_x(start: &MotionState, dir: f64) -> f64 {
    let mut state = *start;
    let far = state.pos_m.0 + dir * 1000.0;
    for _ in 0..16 {
        carrier_only_step(&mut state, far, false);
    }
    dir * (state.pos_m.0 - start.pos_m.0)
}

// ===== evidence records =====

#[derive(Debug, Clone)]
struct DecisionRec {
    t: f64,
    decision_idx: u32,
    phase: &'static str,
    movement: bool,
    target_dist: f64,
    target_x: f64,
    target_y: f64,
    start_x: f64,
    start_y: f64,
    v0x: f64,
    v0y: f64,
    heading_start: f64,
    rem: f64,
    planned_step_end_x: f64,
    planned_step_end_y: f64,
    cap_start: bool,
    rng_before: u64,
    has_end: bool,
    end_x: f64,
    end_y: f64,
    v1x: f64,
    v1y: f64,
    heading_post: f64,
    actual_dx: f64,
    actual_dy: f64,
    planned_dx: f64,
    planned_end_x: f64,
    planned_end_y: f64,
    predicted_precommit_x: f64,
    predicted_precommit_y: f64,
    pre_projection_x: f64,
    pre_projection_y: f64,
    post_projection_x: f64,
    post_projection_y: f64,
    raw_actual_end_x: f64,
    raw_actual_end_y: f64,
    reported_y: f64,
    sep_push_y: f64,
    sep_push_y_pre_exemption: f64,
    sweep_correction_pre_share_x: f64,
    sweep_correction_pre_share_y: f64,
    kin_dy: f64,
    sep_dx_internal: f64,
    sep_dx_endpoint: f64,
    separation_push_dx: f64,
    reallocation_dx: f64,
    speed_end: f64,
    cap_reached: bool,
    entry_by_distance: bool,
    entry_by_ticks: bool,
    entry_zeroing: u32,
    exhausted: bool,
    r1_total: f64,
    proj_triggers: u64,
    sep_infeasible: u64,
    min_margin: f64,
    min_wall_margin: f64,
    min_swept_separation_m: f64,
    min_swept_substep_m: f64,
    endpoint_min_margin: f64,
    swept_light: bool,
    swept_applied: bool,
    swept_share: f64,
    swept_fallback: bool,
    swept_pre_share_m: f64,
    swept_carrier_delta_y: f64,
    ball_before: (f64, f64),
    ball_prewrite: (f64, f64),
    ball_restore: (f64, f64),
    ball_restore_ok: bool,
    ball_post: (f64, f64),
    rng_after: u64,
    zero_rng_ok: bool,
    dt: f64,
    sc_before: u64,
    beats_before: u64,
    zero_before: u64,
    legacy_before: u64,
    shared_calls_delta: u64,
    beats_delta: u64,
    entry_zeroings_delta: u64,
    legacy_emits_delta: u64,
    report: Option<motion::IntegrationReport>,
}

impl Default for DecisionRec {
    fn default() -> Self {
        DecisionRec {
            t: 0.0,
            decision_idx: 0,
            phase: "drive",
            movement: true,
            target_dist: 0.0,
            target_x: 0.0,
            target_y: 0.0,
            start_x: 0.0,
            start_y: 0.0,
            v0x: 0.0,
            v0y: 0.0,
            heading_start: 0.0,
            rem: 0.0,
            planned_step_end_x: 0.0,
            planned_step_end_y: 0.0,
            cap_start: false,
            rng_before: 0,
            has_end: false,
            end_x: 0.0,
            end_y: 0.0,
            v1x: 0.0,
            v1y: 0.0,
            heading_post: 0.0,
            actual_dx: 0.0,
            actual_dy: 0.0,
            planned_dx: 0.0,
            planned_end_x: 0.0,
            planned_end_y: 0.0,
            predicted_precommit_x: f64::NAN,
            predicted_precommit_y: f64::NAN,
            pre_projection_x: f64::NAN,
            pre_projection_y: f64::NAN,
            post_projection_x: f64::NAN,
            post_projection_y: f64::NAN,
            raw_actual_end_x: 0.0,
            raw_actual_end_y: 0.0,
            reported_y: 0.0,
            sep_push_y: 0.0,
            sep_push_y_pre_exemption: 0.0,
            sweep_correction_pre_share_x: 0.0,
            sweep_correction_pre_share_y: 0.0,
            kin_dy: 0.0,
            sep_dx_internal: 0.0,
            sep_dx_endpoint: 0.0,
            separation_push_dx: 0.0,
            reallocation_dx: 0.0,
            speed_end: 0.0,
            cap_reached: false,
            entry_by_distance: false,
            entry_by_ticks: false,
            entry_zeroing: 0,
            exhausted: false,
            r1_total: 0.0,
            proj_triggers: 0,
            sep_infeasible: 0,
            min_margin: f64::INFINITY,
            min_wall_margin: f64::INFINITY,
            min_swept_separation_m: f64::INFINITY,
            min_swept_substep_m: f64::INFINITY,
            endpoint_min_margin: f64::INFINITY,
            swept_light: false,
            swept_applied: false,
            swept_share: 0.0,
            swept_fallback: false,
            swept_pre_share_m: 0.0,
            swept_carrier_delta_y: 0.0,
            ball_before: (0.0, 0.0),
            ball_prewrite: (0.0, 0.0),
            ball_restore: (0.0, 0.0),
            ball_restore_ok: false,
            ball_post: (0.0, 0.0),
            rng_after: 0,
            zero_rng_ok: false,
            dt: 0.0,
            sc_before: 0,
            beats_before: 0,
            zero_before: 0,
            legacy_before: 0,
            shared_calls_delta: 0,
            beats_delta: 0,
            entry_zeroings_delta: 0,
            legacy_emits_delta: 0,
            report: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct DriveRec {
    seed: u64,
    candidate: &'static str,
    drive_id: u32,
    origin: String,
    t_start: f64,
    target_dist: f64,
    start_dist: f64,
    start_rem: f64,
    start_vx: f64,
    start_vy: f64,
    dir: f64,
    r16: f64,
    ref_entry_index: u32,
    ref_entry_dist: f64,
    ref_ticks_left: u32,
    unreachable: bool,
    already_in_range: bool,
    decisions: Vec<DecisionRec>,
    entry: bool,
    entry_decision_index: u32,
    entry_dist: f64,
    entry_u: f64,
    entry_by_distance: bool,
    entry_by_ticks: bool,
    exhausted: bool,
    complete: bool,
    // aggregates
    cumulative_r1_abs: f64,
    cumulative_r1_sum: f64,
    end_r1_drift: f64,
    max_decision_r1: f64,
    cumulative_sep_push_abs: f64,
    cumulative_sep_push_pre_abs: f64,
    sep_dx_drive: f64,
    forward_push_sum: f64,
    net_drive: f64,
    backward_push_sum: f64,
    deficit_at_reference_entry: f64,
    min_swept: f64,
    min_swept_substep: f64,
    natural_contacts: u32,
    protection: bool,
}

#[derive(Debug, Clone, Default)]
struct WindowRec {
    seed: u64,
    candidate: &'static str,
    t: f64,
    window_decision_idx: u32,
    window_ticks_before: u32,
    window_ticks_after: u32,
    rng_before_hazard: u64,
    rng_before_segment: u64,
    rng_after_segment: u64,
    zero_rng_ok: bool,
    segment_ran: bool,
    cleared: bool,
    class: String,
    shot_event: bool,
    tackle_event: bool,
    foul_event: bool,
    min_margin: f64,
    min_swept: f64,
    sc_before: u64,
    beats_before: u64,
    zero_before: u64,
    legacy_before: u64,
    shared_calls_delta: u64,
    beats_delta: u64,
    legacy_emits_delta: u64,
    report: Option<motion::IntegrationReport>,
}

#[derive(Debug, Clone, Default)]
struct EntryCheck {
    seed: u64,
    candidate: &'static str,
    t: f64,
    entry_decision_index: u32,
    rng_before: u64,
    rng_after: u64,
    zero_rng_ok: bool,
    sc_before: u64,
    beats_before: u64,
    zero_before: u64,
    legacy_before: u64,
    zeroings_delta: u64,
    shared_calls_delta: u64,
    beats_delta: u64,
    legacy_emits_delta: u64,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SeedSummary {
    pub(crate) seed: u64,
    pub(crate) candidate: &'static str,
    pub(crate) protection: bool,
    pub(crate) drives: usize,
    pub(crate) movement_decisions: usize,
    pub(crate) entries: usize,
    pub(crate) p5a_entries: usize,
    pub(crate) p5b_entries: usize,
    pub(crate) exhausted_entries: usize,
    pub(crate) open_play_drives: usize,
    pub(crate) pass_caught_drives: usize,
    pub(crate) window_decisions: usize,
    pub(crate) zero_rng_checks: u64,
    pub(crate) zero_rng_violations: u64,
    pub(crate) call_site_violations: u64,
    pub(crate) natural_contacts: u32,
    pub(crate) max_decision_r1: f64,
    pub(crate) max_cumulative_r1: f64,
    pub(crate) min_swept: f64,
    pub(crate) min_endpoint_margin: f64,
    pub(crate) proj_triggers: u64,
    pub(crate) sep_infeasible: u64,
    pub(crate) min_margin: f64,
}

#[derive(Default)]
struct Collector {
    seed: u64,
    cfg: RunConfig,
    next_drive_id: u32,
    current: Option<DriveRec>,
    drives: Vec<DriveRec>,
    windows: Vec<WindowRec>,
    entry_checks: Vec<EntryCheck>,
    pending_check: Option<PendingCheck>,
    window_counter: u32,
    zero_rng_checks: u64,
    zero_rng_violations: u64,
    call_site_violations: u64,
}

enum PendingCheck {
    Entry(EntryCheck),
    Window(WindowRec),
}

// ===== helpers =====

fn metric_ball(st: &MatchState) -> (f64, f64) {
    (st.ball_m.0, st.ball_m.1)
}

fn save_ball(st: &MatchState) -> ((f64, f64), (f64, f64), motion::MotionState) {
    (st.ball_pos, st.ball_m, st.ball_motion)
}

fn restore_ball(
    st: &mut MatchState,
    saved: ((f64, f64), (f64, f64), motion::MotionState),
) -> bool {
    st.ball_pos = saved.0;
    st.ball_m = saved.1;
    st.ball_motion = saved.2;
    st.ball_pos == saved.0 && st.ball_m == saved.1 && st.ball_motion == saved.2
}

/// §5.2 steps 1–4: ball save → pre-write → `plan_mover_targets` (zero RNG) → restore.
#[allow(clippy::too_many_arguments)]
fn plan_targets_with_ball_restore(
    st: &mut MatchState,
    rng: &mut SeededRng,
    t: f64,
    carrier: i32,
    dir: f64,
    p_m: (f64, f64),
    rem: f64,
    window: bool,
) -> ((f64, f64), (f64, f64), (f64, f64), bool) {
    let before = save_ball(st);
    let pre = if window {
        st.pos[carrier as usize]
    } else {
        let step = rem.min(STEP_M);
        motion::metric::m_to_norm((p_m.0 + dir * step, p_m.1))
    };
    crate::set_ball_pos_norm(st, pre);
    let prewrite = st.ball_m;
    let _ = crate::plan_mover_targets(st, rng, t, &[carrier]);
    let ok = restore_ball(st, before);
    (before.1, prewrite, st.ball_m, ok)
}

fn finish_drive(c: &mut Collector, complete: bool) {
    let Some(mut d) = c.current.take() else {
        return;
    };
    d.complete = complete;
    let mut cum_abs = 0.0;
    let mut cum_sum = 0.0;
    let mut last_end_y = f64::NAN;
    let mut first_start_y = d.start_vx; // overwritten below
    let _ = first_start_y;
    first_start_y = d
        .decisions
        .first()
        .map(|x| x.start_y)
        .unwrap_or(f64::NAN);
    let mut cum_pre_abs = 0.0;
    let mut cum_sep_abs = 0.0;
    let mut sep_sum = 0.0;
    let mut fwd = 0.0;
    let mut back = 0.0;
    let mut deficit = 0.0;
    let mut max_dec = 0.0f64;
    let mut min_swept = f64::INFINITY;
    let mut min_sub = f64::INFINITY;
    let mut natural = 0u32;
    for dec in &d.decisions {
        if !dec.movement || !dec.has_end {
            continue;
        }
        cum_abs += dec.r1_total.abs();
        cum_sum += dec.r1_total;
        cum_pre_abs += dec.sep_push_y_pre_exemption.abs();
        cum_sep_abs += dec.sep_push_y.abs();
        sep_sum += dec.sep_dx_internal;
        fwd += dec.sep_dx_internal.max(0.0);
        back += (-dec.sep_dx_internal).max(0.0);
        if dec.decision_idx <= d.ref_entry_index {
            deficit += (-dec.sep_dx_internal).max(0.0);
        }
        max_dec = max_dec.max(dec.r1_total.abs());
        min_swept = min_swept.min(dec.min_swept_separation_m);
        min_sub = min_sub.min(dec.min_swept_substep_m);
        if dec.sep_push_y_pre_exemption.abs() > 1e-9 {
            natural += 1;
        }
        last_end_y = dec.raw_actual_end_y;
    }
    d.cumulative_r1_abs = cum_abs;
    d.cumulative_r1_sum = cum_sum;
    d.cumulative_sep_push_abs = cum_sep_abs;
    d.cumulative_sep_push_pre_abs = cum_pre_abs;
    d.max_decision_r1 = max_dec;
    d.end_r1_drift = if last_end_y.is_finite() && first_start_y.is_finite() {
        (last_end_y - first_start_y).abs()
    } else {
        0.0
    };
    d.sep_dx_drive = sep_sum;
    d.forward_push_sum = fwd;
    d.net_drive = sep_sum;
    d.backward_push_sum = back;
    d.deficit_at_reference_entry = deficit;
    d.min_swept = min_swept;
    d.min_swept_substep = min_sub;
    d.natural_contacts = natural;
    c.drives.push(d);
}

fn ensure_current(c: &mut Collector) {
    if c.current.is_none() {
        finish_drive(c, false);
    }
}

// ===== public hooks called by the engine =====

/// Drive creation hook (both `start_shot_setup` call sites).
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
    let m = st.motion[carrier as usize];
    let dir = dir_of(st);
    let dist = crate::dist_to_goal_m(st, carrier);
    let in_range = already_in_range
        || dist <= target_dist + RUN.with(|r| r.borrow().candidate.entry_tol()) + ENTRY_EPS;
    let refe = reference_drive(&m, target_dist, RUN.with(|r| r.borrow().candidate), dir);
    let r16 = r16_x(&m, dir);
    let prot = RUN.with(|r| r.borrow().protection);
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        finish_drive(&mut c, false);
        let cid = c.next_drive_id;
        c.next_drive_id += 1;
        let cand = c.cfg.candidate;
        let mut d = DriveRec {
            seed: c.seed,
            candidate: cand.id(),
            drive_id: cid,
            origin: origin.to_string(),
            t_start: t,
            target_dist,
            start_dist: dist,
            start_rem: (dist - target_dist).max(0.0),
            start_vx: m.vel_mps.0,
            start_vy: m.vel_mps.1,
            dir,
            r16,
            ref_entry_index: refe.index,
            ref_entry_dist: refe.dist,
            ref_ticks_left: refe.ticks_left,
            unreachable: refe.exhausted,
            already_in_range: in_range,
            entry: false,
            protection: prot,
            ..DriveRec::default()
        };
        if in_range {
            let mut dec = DecisionRec {
                t,
                decision_idx: 1,
                phase: "entry",
                movement: false,
                target_dist,
                target_x: m.pos_m.0,
                target_y: m.pos_m.1,
                start_x: m.pos_m.0,
                start_y: m.pos_m.1,
                v0x: m.vel_mps.0,
                v0y: m.vel_mps.1,
                heading_start: m.heading,
                rem: (dist - target_dist).max(0.0),
                entry_by_distance: dist
                    <= target_dist
                        + RUN.with(|r| r.borrow().candidate.entry_tol())
                        + ENTRY_EPS,
                entry_by_ticks: false,
                entry_zeroing: 1,
                exhausted: false,
                r1_total: 0.0,
                ..DecisionRec::default()
            };
            dec.has_end = true;
            dec.end_x = dec.start_x;
            dec.end_y = dec.start_y;
            dec.raw_actual_end_x = dec.start_x;
            dec.raw_actual_end_y = dec.start_y;
            dec.reported_y = dec.start_y;
            dec.zero_rng_ok = true;
            d.decisions.push(dec);
            d.entry = true;
            d.entry_decision_index = 1;
            d.entry_dist = dist;
            d.entry_u = dir * m.vel_mps.0;
            d.entry_by_distance = dist
                <= target_dist
                    + RUN.with(|r| r.borrow().candidate.entry_tol())
                    + ENTRY_EPS;
            d.complete = true;
            c.current = Some(d);
            finish_drive(&mut c, true);
        } else {
            c.current = Some(d);
        }
    });
}

/// ShotSetup decision hook (called from the Probe branch of `advance_shot_setup`).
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
    let Some(setup) = st.shot_setup.as_ref() else {
        return;
    };
    let target_dist = setup.target_dist;
    let in_window = setup.in_window;
    let window_ticks_before = setup.window_ticks;
    let ticks_left = setup.drive_ticks_left;
    let entry_pending = st.shot_setup_probe_entry_pending;
    let dir = dir_of(st);
    let m = st.motion[carrier as usize];
    let dist = crate::dist_to_goal_m(st, carrier);
    let cfg = RUN.with(|r| *r.borrow());
    let rng_before = crate::rng_state_of(rng);
    let sc_before = st.motion_probe.s7b_shot_setup_shared_calls;
    let beats_before = st.motion_probe.s7b_shot_setup_beats;
    let zero_before = st.motion_probe.s7b_shot_setup_entry_zeroings;
    let legacy_before = st.motion_probe.s7b_shot_setup_legacy_emits;

    // Entry segment scheduled at this boundary: static targets, no hazard.
    if entry_pending {
        if !in_window {
            // `CarrierExecution::EnterShotWindow` creates the setup with in_window=false;
            // entering the window here is the probe-equivalent of the legacy same-tick
            // transition (zero RNG, distance predicate first).
            crate::enter_shot_window(st, dist);
        }
        let _ = plan_targets_with_ball_restore(st, rng, t, carrier, dir, m.pos_m, 0.0, true);
        st.targets[carrier as usize] = Some(Target { pos_m: m.pos_m });
        st.target_action[carrier as usize] = ActionKind::Run;
        st.target_mode[carrier as usize] = MotionMode::Hold;
        st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
        st.shot_setup_probe_swept_light = cfg.protection;
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            let seed = c.seed;
            c.pending_check = Some(PendingCheck::Entry(EntryCheck {
                seed,
                candidate: cfg.candidate.id(),
                t,
                entry_decision_index: 1,
                rng_before,
                sc_before,
                beats_before,
                zero_before,
                legacy_before,
                ..EntryCheck::default()
            }));
        });
        return;
    }

    if in_window {
        // Window decision: production shot-window decision math/RNG, with the legacy
        // transition beat suppressed (the shared segment emits the single beat).
        let _ = plan_targets_with_ball_restore(st, rng, t, carrier, dir, m.pos_m, 0.0, true);
        st.targets[carrier as usize] = Some(Target { pos_m: m.pos_m });
        st.target_action[carrier as usize] = ActionKind::Run;
        st.target_mode[carrier as usize] = MotionMode::Hold;
        st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
        st.shot_setup_probe_swept_light = cfg.protection;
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
        let window_ticks_after = st
            .shot_setup
            .as_ref()
            .map(|s| s.window_ticks)
            .unwrap_or(window_ticks_before);
        let sc_after = st.motion_probe.s7b_shot_setup_shared_calls;
        let beats_after = st.motion_probe.s7b_shot_setup_beats;
        let zero_after = st.motion_probe.s7b_shot_setup_entry_zeroings;
        let legacy_after = st.motion_probe.s7b_shot_setup_legacy_emits;
        COLLECTOR.with(|c| {
            let mut c = c.borrow_mut();
            let seed = c.seed;
            let idx = c.window_counter;
            c.window_counter += 1;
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
            let w = WindowRec {
                seed,
                candidate: cfg.candidate.id(),
                t,
                window_decision_idx: idx,
                window_ticks_before,
                window_ticks_after,
                rng_before_hazard: rng_before,
                rng_before_segment: rng_after_hazard,
                rng_after_segment: rng_after_hazard,
                zero_rng_ok: true,
                segment_ran: !cleared,
                cleared,
                class: class.to_string(),
                shot_event,
                tackle_event,
                foul_event,
                min_margin: f64::INFINITY,
                min_swept: f64::INFINITY,
                sc_before: sc_after,
                beats_before: beats_after,
                zero_before: zero_after,
                legacy_before: legacy_after,
                ..WindowRec::default()
            };
            if !cleared {
                c.pending_check = Some(PendingCheck::Window(w));
            } else {
                c.windows.push(w);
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
        on_entry(st, rng, t, dist, by_distance, by_ticks, by_ticks);
        return;
    }

    // Drive movement decision.
    let (ball_before, ball_prewrite, ball_restore, restore_ok) =
        plan_targets_with_ball_restore(
            st,
            rng,
            t,
            carrier,
            dir,
            m.pos_m,
            (dist - target_dist).max(0.0),
            false,
        );
    let rem = (dist - target_dist).max(0.0);
    let target_x = cfg.candidate.target_x(m.pos_m.0, dir, rem);
    st.targets[carrier as usize] = Some(Target {
        pos_m: (target_x, m.pos_m.1),
    });
    st.target_action[carrier as usize] = ActionKind::Run;
    st.target_mode[carrier as usize] = MotionMode::Hold;
    st.shot_setup_probe_carrier_precision = cfg.candidate.precision();
    st.shot_setup_probe_swept_light = cfg.protection;
    if let Some(s) = st.shot_setup.as_mut() {
        s.drive_ticks_left = s.drive_ticks_left.saturating_sub(1);
    }
    let planned_step_end_x = (m.pos_m.0 + dir * rem.min(STEP_M)).clamp(0.0, PITCH_LENGTH_M);
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        let Some(d) = c.current.as_mut() else { return };
        let idx = d.decisions.len() as u32 + 1;
        d.decisions.push(DecisionRec {
            t,
            decision_idx: idx,
            phase: "drive",
            movement: true,
            target_dist,
            target_x,
            target_y: m.pos_m.1,
            start_x: m.pos_m.0,
            start_y: m.pos_m.1,
            v0x: m.vel_mps.0,
            v0y: m.vel_mps.1,
            heading_start: m.heading,
            rem,
            planned_step_end_x,
            planned_step_end_y: m.pos_m.1,
            cap_start: speed_of(&m) >= CARRIER_SPEED_MS - CAP_EPS,
            rng_before,
            ball_before,
            ball_prewrite,
            ball_restore,
            ball_restore_ok: restore_ok,
            sc_before,
            beats_before,
            zero_before,
            legacy_before,
            ..DecisionRec::default()
        });
    });
}

/// Entry resolution hook (distance predicate first; ticks only if the predicate is false).
pub(super) fn on_entry(
    st: &mut MatchState,
    rng: &SeededRng,
    t: f64,
    dist: f64,
    by_distance: bool,
    by_ticks: bool,
    exhausted: bool,
) {
    if !active() {
        return;
    }
    let carrier = st.carrier;
    if carrier < 0 || carrier as usize >= 22 {
        return;
    }
    let m = st.motion[carrier as usize];
    let target_dist = st.shot_setup.as_ref().map(|s| s.target_dist).unwrap_or(0.0);
    let rng_before = crate::rng_state_of(rng);
    let sc_before = st.motion_probe.s7b_shot_setup_shared_calls;
    let beats_before = st.motion_probe.s7b_shot_setup_beats;
    let zero_before = st.motion_probe.s7b_shot_setup_entry_zeroings;
    let legacy_before = st.motion_probe.s7b_shot_setup_legacy_emits;
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        let Some(d) = c.current.as_mut() else { return };
        let idx = d.decisions.len() as u32 + 1;
        let mut dec = DecisionRec {
            t,
            decision_idx: idx,
            phase: "entry",
            movement: false,
            target_dist,
            target_x: m.pos_m.0,
            target_y: m.pos_m.1,
            start_x: m.pos_m.0,
            start_y: m.pos_m.1,
            v0x: m.vel_mps.0,
            v0y: m.vel_mps.1,
            heading_start: m.heading,
            rem: (dist - target_dist).max(0.0),
            entry_by_distance: by_distance,
            entry_by_ticks: by_ticks,
            entry_zeroing: 1,
            exhausted,
            r1_total: 0.0,
            rng_before,
            ..DecisionRec::default()
        };
        dec.has_end = true;
        dec.end_x = dec.start_x;
        dec.end_y = dec.start_y;
        dec.raw_actual_end_x = dec.start_x;
        dec.raw_actual_end_y = dec.start_y;
        dec.reported_y = dec.start_y;
        d.decisions.push(dec);
        d.entry = true;
        d.entry_decision_index = idx;
        d.entry_dist = dist;
        d.entry_u = d.dir * m.vel_mps.0;
        d.entry_by_distance = by_distance;
        d.entry_by_ticks = by_ticks;
        d.exhausted = exhausted;
        let seed = c.seed;
        let cand = c.cfg.candidate.id();
        c.pending_check = Some(PendingCheck::Entry(EntryCheck {
            seed,
            candidate: cand,
            t,
            entry_decision_index: idx,
            rng_before,
            sc_before,
            beats_before,
            zero_before,
            legacy_before,
            ..EntryCheck::default()
        }));
        finish_drive(&mut c, true);
    });
}

/// Shared-segment completion hook (called from the scheduler Probe arm).
pub(super) fn on_segment_done(
    st: &MatchState,
    phase: crate::ShotSetupSegmentPhase,
    dt: f64,
    rng_after: u64,
) {
    if !active() {
        return;
    }
    let Some(rep) = st.motion_probe.s7b_last_shot_setup_report.as_ref() else {
        return;
    };
    let planned_end = st.motion_probe.s7b_shot_setup_planned_end;
    let mp = &st.motion_probe;
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        match phase {
            crate::ShotSetupSegmentPhase::Drive => {
                let (zero_ok, call_violation) = {
                    let Some(d) = c.current.as_mut() else { return };
                    let Some(dec) = d.decisions.last_mut() else { return };
                    if !dec.movement {
                        return;
                    }
                    fill_decision_end(st, rep, dec, dt, planned_end, rng_after, mp);
                    (
                        dec.zero_rng_ok,
                        dec.shared_calls_delta != 1
                            || dec.beats_delta != 1
                            || dec.entry_zeroings_delta != 0
                            || dec.legacy_emits_delta != 0,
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
            crate::ShotSetupSegmentPhase::Entry { .. } => {
                let Some(PendingCheck::Entry(mut chk)) = c.pending_check.take() else {
                    return;
                };
                chk.rng_after = rng_after;
                chk.zero_rng_ok = chk.rng_before == rng_after;
                chk.zeroings_delta =
                    mp.s7b_shot_setup_entry_zeroings.saturating_sub(chk.zero_before);
                chk.shared_calls_delta = mp.s7b_shot_setup_shared_calls.saturating_sub(chk.sc_before);
                chk.beats_delta = mp.s7b_shot_setup_beats.saturating_sub(chk.beats_before);
                chk.legacy_emits_delta =
                    mp.s7b_shot_setup_legacy_emits.saturating_sub(chk.legacy_before);
                c.zero_rng_checks += 1;
                if !chk.zero_rng_ok {
                    c.zero_rng_violations += 1;
                }
                if chk.shared_calls_delta != 1
                    || chk.beats_delta != 1
                    || chk.zeroings_delta != 1
                    || chk.legacy_emits_delta != 0
                {
                    c.call_site_violations += 1;
                }
                c.entry_checks.push(chk);
            }
            crate::ShotSetupSegmentPhase::Window => {
                let Some(PendingCheck::Window(mut w)) = c.pending_check.take() else {
                    return;
                };
                w.rng_after_segment = rng_after;
                w.zero_rng_ok = w.rng_before_segment == rng_after;
                w.min_margin = rep.min_separation_margin_m;
                w.min_swept = rep.min_swept_separation_m;
                w.shared_calls_delta = mp.s7b_shot_setup_shared_calls.saturating_sub(w.sc_before);
                w.beats_delta = mp.s7b_shot_setup_beats.saturating_sub(w.beats_before);
                w.legacy_emits_delta =
                    mp.s7b_shot_setup_legacy_emits.saturating_sub(w.legacy_before);
                w.report = Some(rep.clone());
                c.zero_rng_checks += 1;
                if !w.zero_rng_ok {
                    c.zero_rng_violations += 1;
                }
                if w.shared_calls_delta != 1
                    || w.beats_delta != 1
                    || w.legacy_emits_delta != 0
                {
                    c.call_site_violations += 1;
                }
                c.windows.push(w);
            }
        }
    });
}

fn fill_decision_end(
    st: &MatchState,
    rep: &motion::IntegrationReport,
    dec: &mut DecisionRec,
    dt: f64,
    planned_end: (f64, f64),
    rng_after: u64,
    mp: &crate::MotionProbe,
) {
    let carrier = st.carrier;
    if carrier < 0 || carrier as usize >= 22 {
        return;
    }
    let m = st.motion[carrier as usize];
    let dir = dir_of(st);
    dec.has_end = true;
    dec.dt = dt;
    dec.rng_after = rng_after;
    dec.zero_rng_ok = dec.rng_before == rng_after;
    dec.end_x = m.pos_m.0;
    dec.end_y = m.pos_m.1;
    dec.v1x = m.vel_mps.0;
    dec.v1y = m.vel_mps.1;
    dec.heading_post = heading_of(&m);
    dec.actual_dx = dir * (dec.end_x - dec.start_x);
    dec.actual_dy = dec.end_y - dec.start_y;
    dec.raw_actual_end_x = dec.end_x;
    dec.raw_actual_end_y = dec.end_y;
    dec.reported_y = st.pos_m[carrier as usize].1;
    dec.sep_push_y = dec.raw_actual_end_y - dec.start_y;
    dec.kin_dy = 0.0;
    dec.r1_total = dec.raw_actual_end_y - dec.start_y;
    dec.speed_end = speed_of(&m);
    dec.cap_reached = dec.speed_end >= CARRIER_SPEED_MS - CAP_EPS;
    dec.sep_dx_internal = rep.sep_dx_internal;
    dec.sep_dx_endpoint = rep.sep_dx_endpoint;
    dec.separation_push_dx = rep.separation_push_dx;
    dec.reallocation_dx = rep.reallocation_dx;
    dec.proj_triggers = rep.projection_triggers;
    dec.sep_infeasible = rep.constraint_infeasible_count;
    dec.min_margin = rep.min_separation_margin_m;
    dec.min_wall_margin = rep.min_wall_separation_margin_m;
    dec.min_swept_separation_m = rep.min_swept_separation_m;
    dec.min_swept_substep_m = rep.min_swept_substep_m;
    dec.endpoint_min_margin = rep.endpoint_min_separation_margin_m;
    dec.swept_light = rep.swept_light_invoked;
    dec.swept_applied = rep.swept_light_applied;
    dec.swept_share = rep.swept_light_share;
    dec.swept_fallback = rep.swept_fallback_0_5_observed;
    dec.swept_pre_share_m = rep.swept_pre_share_correction_m;
    if let Some(p) = rep.pre_projection_end() {
        dec.predicted_precommit_x = p.0;
        dec.predicted_precommit_y = p.1;
        dec.pre_projection_x = p.0;
        dec.pre_projection_y = p.1;
    }
    if let Some(p) = rep.post_projection_end() {
        dec.post_projection_x = p.0;
        dec.post_projection_y = p.1;
    }
    if planned_end.0.is_finite() {
        dec.planned_end_x = planned_end.0;
        dec.planned_end_y = planned_end.1;
        dec.planned_dx = dir * (dec.planned_end_x - dec.start_x);
    } else {
        dec.planned_dx = f64::NAN;
        dec.planned_end_x = f64::NAN;
        dec.planned_end_y = f64::NAN;
    }
    if let Some(v) = rep.swept_pre_share_vec {
        dec.sweep_correction_pre_share_x = v.0;
        dec.sweep_correction_pre_share_y = v.1;
    }
    // Pre-exemption separation component = the pre-sweep post-projection y minus
    // the x-only nominal endpoint y (v12 §8.7). `swept_pre_share_vec` is the
    // additional legacy swept request, not the whole separation component.
    if let Some(p) = rep.post_projection_end() {
        dec.sep_push_y_pre_exemption = p.1 - dec.start_y;
    } else {
        dec.sep_push_y_pre_exemption = dec.sep_push_y;
    }
    if let Some(delta) = rep.swept_carrier_applied_delta {
        dec.swept_carrier_delta_y = delta.1;
    }
    if let Some(b) = rep.ball_post() {
        dec.ball_post = (b.0, b.1);
    }
    dec.shared_calls_delta = mp.s7b_shot_setup_shared_calls.saturating_sub(dec.sc_before);
    dec.beats_delta = mp.s7b_shot_setup_beats.saturating_sub(dec.beats_before);
    dec.entry_zeroings_delta = mp
        .s7b_shot_setup_entry_zeroings
        .saturating_sub(dec.zero_before);
    dec.legacy_emits_delta = mp
        .s7b_shot_setup_legacy_emits
        .saturating_sub(dec.legacy_before);
    dec.report = Some(rep.clone());
}

/// Called at the end of `match_events_with_probe`: prints per-seed raw evidence and
/// stores the seed summary (the test asserts the per-seed floors afterwards).
pub(super) fn on_match_end(seed: u64) {
    if !active() {
        return;
    }
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        finish_drive(&mut c, false);
        let mut summary = SeedSummary {
            seed,
            candidate: c.cfg.candidate.id(),
            protection: c.cfg.protection,
            drives: c.drives.len(),
            movement_decisions: c
                .drives
                .iter()
                .map(|d| d.decisions.iter().filter(|x| x.movement).count())
                .sum(),
            entries: c.drives.iter().filter(|d| d.entry).count(),
            p5a_entries: c
                .drives
                .iter()
                .filter(|d| d.entry && !d.exhausted && d.decisions.iter().any(|x| x.movement))
                .count(),
            p5b_entries: c
                .drives
                .iter()
                .filter(|d| d.entry && !d.exhausted && !d.decisions.iter().any(|x| x.movement))
                .count(),
            exhausted_entries: c.drives.iter().filter(|d| d.exhausted).count(),
            open_play_drives: c.drives.iter().filter(|d| d.origin == "open_play").count(),
            pass_caught_drives: c.drives.iter().filter(|d| d.origin == "pass_caught").count(),
            window_decisions: c.windows.len(),
            zero_rng_checks: c.zero_rng_checks,
            zero_rng_violations: c.zero_rng_violations,
            call_site_violations: c.call_site_violations,
            natural_contacts: c.drives.iter().map(|d| d.natural_contacts).sum(),
            max_decision_r1: c
                .drives
                .iter()
                .map(|d| d.max_decision_r1)
                .fold(0.0, f64::max),
            max_cumulative_r1: c
                .drives
                .iter()
                .map(|d| d.cumulative_r1_abs.max(d.end_r1_drift))
                .fold(0.0, f64::max),
            min_swept: c
                .drives
                .iter()
                .map(|d| d.min_swept)
                .fold(f64::INFINITY, f64::min),
            min_endpoint_margin: c
                .drives
                .iter()
                .flat_map(|d| d.decisions.iter())
                .map(|x| x.endpoint_min_margin)
                .fold(f64::INFINITY, f64::min),
            proj_triggers: c.drives.iter().flat_map(|d| d.decisions.iter()).map(|x| x.proj_triggers).sum(),
            sep_infeasible: c.drives.iter().flat_map(|d| d.decisions.iter()).map(|x| x.sep_infeasible).sum(),
            min_margin: c
                .drives
                .iter()
                .flat_map(|d| d.decisions.iter())
                .map(|x| x.min_margin)
                .fold(f64::INFINITY, f64::min),
        };
        for d in &c.drives {
            println!("S7B0B_DRIVE_JSON {}", drive_json(d));
        }
        for w in &c.windows {
            println!("S7B0B_WINDOW_JSON {}", window_json(w));
        }
        for e in &c.entry_checks {
            println!("S7B0B_ENTRY_JSON {}", entry_json(e));
        }
        println!("S7B0B_SEED_SUMMARY {}", summary_json(&summary));
        SUMMARIES.with(|s| s.borrow_mut().push(summary.clone()));
        c.drives.clear();
        c.windows.clear();
        c.entry_checks.clear();
        c.current = None;
        c.next_drive_id = 0;
        c.window_counter = 0;
        c.zero_rng_checks = 0;
        c.zero_rng_violations = 0;
        c.call_site_violations = 0;
        c.pending_check = None;
        let _ = &mut summary;
    });
}

// ===== JSON serialization (shortest round-trip floats, no external deps) =====

fn jf(v: f64) -> String {
    if v.is_finite() {
        format!("{:?}", v)
    } else {
        "null".to_string()
    }
}

fn jb(v: bool) -> String {
    if v {
        "true".to_string()
    } else {
        "false".to_string()
    }
}

fn js(v: &str) -> String {
    let mut out = String::from("\"");
    for ch in v.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn report_json(rep: &motion::IntegrationReport) -> String {
    let snap = rep.gate_bearing_snapshot();
    format!(
        "{{\"projection_triggers\":{},\"constraint_infeasible_count\":{},\
         \"min_separation_margin_m\":{},\"min_wall_separation_margin_m\":{},\
         \"prediction_pairs\":{},\"prediction_corrections\":{},\"prediction_clipped\":{},\
         \"prediction_extra_rounds\":{},\"prediction_line_directions\":{},\
         \"prediction_wall_margin_triggers\":{},\"prediction_extra_pair_scans\":{},\
         \"max_prediction_bias_mps\":{},\"projection_first\":{},\"projection_later\":{},\
         \"projection_corrections\":{},\"projection_clipped\":{},\
         \"max_projection_correction_m\":{},\"boundary_infeasible_count\":{},\
         \"min_swept_separation_m\":{},\"min_swept_substep_m\":{},\
         \"sep_dx_internal\":{},\"sep_dx_endpoint\":{},\
         \"sep_dx_internal_recorded\":{},\"separation_push_dx\":{},\
         \"reallocation_dx\":{},\"ball_post\":[{},{}],\
         \"endpoint_min_separation_margin_m\":{},\"swept_light_invoked\":{},\
         \"swept_light_applied\":{},\"swept_light_share\":{},\
         \"swept_pre_share_correction_m\":{},\
         \"swept_fallback_0_5_observed\":{},\"swept_interval_min_m\":{},\
         \"swept_endpoint_min_margin_m\":{}}}",
        snap.projection_triggers,
        snap.constraint_infeasible_count,
        jf(snap.min_separation_margin_m),
        jf(snap.min_wall_separation_margin_m),
        snap.prediction_pairs,
        snap.prediction_corrections,
        snap.prediction_clipped,
        snap.prediction_extra_rounds,
        snap.prediction_line_directions,
        snap.prediction_wall_margin_triggers,
        snap.prediction_extra_pair_scans,
        jf(snap.max_prediction_bias_mps),
        snap.projection_first,
        snap.projection_later,
        snap.projection_corrections,
        snap.projection_clipped,
        jf(snap.max_projection_correction_m),
        snap.boundary_infeasible_count,
        jf(rep.min_swept_separation_m),
        jf(rep.min_swept_substep_m),
        jf(rep.sep_dx_internal),
        jf(rep.sep_dx_endpoint),
        jb(rep.sep_dx_internal_recorded),
        jf(rep.separation_push_dx),
        jf(rep.reallocation_dx),
        jf(rep.ball_post.map(|b| b.0).unwrap_or(f64::NAN)),
        jf(rep.ball_post.map(|b| b.1).unwrap_or(f64::NAN)),
        jf(rep.endpoint_min_separation_margin_m),
        jb(rep.swept_light_invoked),
        jb(rep.swept_light_applied),
        jf(rep.swept_light_share),
        jf(rep.swept_pre_share_correction_m),
        jb(rep.swept_fallback_0_5_observed),
        jf(rep.swept_interval_min_m),
        jf(rep.swept_endpoint_min_margin_m),
    )
}

fn decision_json(d: &DecisionRec, seed: u64, candidate: &str, drive_id: u32, dir: f64) -> String {
    let report = d
        .report
        .as_ref()
        .map(report_json)
        .unwrap_or_else(|| "null".to_string());
    format!(
        "{{\"seed\":{},\"candidate\":{},\"drive_id\":{},\"dir\":{},\
         \"t\":{},\"decision_idx\":{},\"phase\":{},\"movement\":{},\
         \"target_dist\":{},\"target_x\":{},\"target_y\":{},\
         \"start_x\":{},\"start_y\":{},\"v_start_x\":{},\"v_start_y\":{},\
         \"heading_start\":{},\"rem\":{},\"planned_step_end_x\":{},\
         \"planned_step_end_y\":{},\"cap_start\":{},\"rng_before\":{},\
         \"has_end\":{},\"end_x\":{},\"end_y\":{},\"v_post_x\":{},\"v_post_y\":{},\
         \"heading_post\":{},\"actual_dx\":{},\"actual_dy\":{},\
         \"planned_dx\":{},\"planned_end_x\":{},\"planned_end_y\":{},\
         \"predicted_precommit_x\":{},\"predicted_precommit_y\":{},\
         \"pre_projection_x\":{},\"pre_projection_y\":{},\
         \"post_projection_x\":{},\"post_projection_y\":{},\
         \"raw_actual_end_x\":{},\"raw_actual_end_y\":{},\"reported_y\":{},\
         \"sep_push_y\":{},\"sep_push_y_pre_exemption\":{},\
         \"sweep_correction_pre_share_x\":{},\"sweep_correction_pre_share_y\":{},\
         \"kin_dy\":{},\"sep_dx_internal\":{},\"sep_dx_endpoint\":{},\
         \"separation_push_dx\":{},\"reallocation_dx\":{},\
         \"speed_end\":{},\"cap_reached\":{},\"entry_by_distance\":{},\
         \"entry_by_ticks\":{},\"entry_zeroing\":{},\"exhausted\":{},\
         \"r1_total\":{},\"proj_triggers\":{},\"sep_infeasible\":{},\
         \"min_margin\":{},\"min_wall_margin\":{},\
         \"min_swept_separation_m\":{},\"min_swept_substep_m\":{},\
         \"endpoint_min_margin\":{},\"swept_light\":{},\"swept_applied\":{},\
         \"swept_share\":{},\"swept_fallback\":{},\"swept_pre_share_m\":{},\
         \"swept_carrier_delta_y\":{},\"ball_before\":[{},{}],\
         \"ball_prewrite\":[{},{}],\"ball_restore\":[{},{}],\
         \"ball_restore_ok\":{},\"ball_post\":[{},{}],\"rng_after\":{},\
         \"zero_rng_ok\":{},\"dt\":{},\"shared_calls_delta\":{},\
         \"beats_delta\":{},\"entry_zeroings_delta\":{},\
         \"legacy_emits_delta\":{},\"report\":{}}}",
        seed,
        js(candidate),
        drive_id,
        jf(dir),
        jf(d.t),
        d.decision_idx,
        js(d.phase),
        jb(d.movement),
        jf(d.target_dist),
        jf(d.target_x),
        jf(d.target_y),
        jf(d.start_x),
        jf(d.start_y),
        jf(d.v0x),
        jf(d.v0y),
        jf(d.heading_start),
        jf(d.rem),
        jf(d.planned_step_end_x),
        jf(d.planned_step_end_y),
        jb(d.cap_start),
        d.rng_before,
        jb(d.has_end),
        jf(d.end_x),
        jf(d.end_y),
        jf(d.v1x),
        jf(d.v1y),
        jf(d.heading_post),
        jf(d.actual_dx),
        jf(d.actual_dy),
        jf(d.planned_dx),
        jf(d.planned_end_x),
        jf(d.planned_end_y),
        jf(d.predicted_precommit_x),
        jf(d.predicted_precommit_y),
        jf(d.pre_projection_x),
        jf(d.pre_projection_y),
        jf(d.post_projection_x),
        jf(d.post_projection_y),
        jf(d.raw_actual_end_x),
        jf(d.raw_actual_end_y),
        jf(d.reported_y),
        jf(d.sep_push_y),
        jf(d.sep_push_y_pre_exemption),
        jf(d.sweep_correction_pre_share_x),
        jf(d.sweep_correction_pre_share_y),
        jf(d.kin_dy),
        jf(d.sep_dx_internal),
        jf(d.sep_dx_endpoint),
        jf(d.separation_push_dx),
        jf(d.reallocation_dx),
        jf(d.speed_end),
        jb(d.cap_reached),
        jb(d.entry_by_distance),
        jb(d.entry_by_ticks),
        d.entry_zeroing,
        jb(d.exhausted),
        jf(d.r1_total),
        d.proj_triggers,
        d.sep_infeasible,
        jf(d.min_margin),
        jf(d.min_wall_margin),
        jf(d.min_swept_separation_m),
        jf(d.min_swept_substep_m),
        jf(d.endpoint_min_margin),
        jb(d.swept_light),
        jb(d.swept_applied),
        jf(d.swept_share),
        jb(d.swept_fallback),
        jf(d.swept_pre_share_m),
        jf(d.swept_carrier_delta_y),
        jf(d.ball_before.0),
        jf(d.ball_before.1),
        jf(d.ball_prewrite.0),
        jf(d.ball_prewrite.1),
        jf(d.ball_restore.0),
        jf(d.ball_restore.1),
        jb(d.ball_restore_ok),
        jf(d.ball_post.0),
        jf(d.ball_post.1),
        d.rng_after,
        jb(d.zero_rng_ok),
        jf(d.dt),
        d.shared_calls_delta,
        d.beats_delta,
        d.entry_zeroings_delta,
        d.legacy_emits_delta,
        report,
    )
}

fn drive_json(d: &DriveRec) -> String {
    let decisions: Vec<String> = d
        .decisions
        .iter()
        .map(|x| decision_json(x, d.seed, d.candidate, d.drive_id, d.dir))
        .collect();
    format!(
        "{{\"seed\":{},\"candidate\":{},\"drive_id\":{},\"origin\":{},\
         \"t_start\":{},\"target_dist\":{},\"start_dist\":{},\"start_rem\":{},\
         \"start_vx\":{},\"start_vy\":{},\"dir\":{},\"r16\":{},\
         \"ref_entry_index\":{},\"ref_entry_dist\":{},\"ref_ticks_left\":{},\
         \"unreachable\":{},\"already_in_range\":{},\"entry\":{},\
         \"entry_decision_index\":{},\"entry_dist\":{},\"entry_u\":{},\
         \"entry_by_distance\":{},\"entry_by_ticks\":{},\"exhausted\":{},\
         \"complete\":{},\"protection\":{},\
         \"cumulative_r1_abs\":{},\"cumulative_r1_sum\":{},\"end_r1_drift\":{},\
         \"max_decision_r1\":{},\"cumulative_sep_push_abs\":{},\
         \"cumulative_sep_push_pre_abs\":{},\"sep_dx_drive\":{},\
         \"forward_push_sum\":{},\"net_drive\":{},\"backward_push_sum\":{},\
         \"deficit_at_reference_entry\":{},\"min_swept\":{},\
         \"min_swept_substep\":{},\"natural_contacts\":{},\
         \"decisions\":[{}]}}",
        d.seed,
        js(d.candidate),
        d.drive_id,
        js(&d.origin),
        jf(d.t_start),
        jf(d.target_dist),
        jf(d.start_dist),
        jf(d.start_rem),
        jf(d.start_vx),
        jf(d.start_vy),
        jf(d.dir),
        jf(d.r16),
        d.ref_entry_index,
        jf(d.ref_entry_dist),
        d.ref_ticks_left,
        jb(d.unreachable),
        jb(d.already_in_range),
        jb(d.entry),
        d.entry_decision_index,
        jf(d.entry_dist),
        jf(d.entry_u),
        jb(d.entry_by_distance),
        jb(d.entry_by_ticks),
        jb(d.exhausted),
        jb(d.complete),
        jb(d.protection),
        jf(d.cumulative_r1_abs),
        jf(d.cumulative_r1_sum),
        jf(d.end_r1_drift),
        jf(d.max_decision_r1),
        jf(d.cumulative_sep_push_abs),
        jf(d.cumulative_sep_push_pre_abs),
        jf(d.sep_dx_drive),
        jf(d.forward_push_sum),
        jf(d.net_drive),
        jf(d.backward_push_sum),
        jf(d.deficit_at_reference_entry),
        jf(d.min_swept),
        jf(d.min_swept_substep),
        d.natural_contacts,
        decisions.join(","),
    )
}

fn window_json(w: &WindowRec) -> String {
    let report = w
        .report
        .as_ref()
        .map(report_json)
        .unwrap_or_else(|| "null".to_string());
    format!(
        "{{\"seed\":{},\"candidate\":{},\"t\":{},\"window_decision_idx\":{},\
         \"window_ticks_before\":{},\"window_ticks_after\":{},\
         \"rng_before_hazard\":{},\"rng_after_segment\":{},\"zero_rng_ok\":{},\
         \"segment_ran\":{},\"cleared\":{},\"class\":{},\"shot_event\":{},\
         \"tackle_event\":{},\"foul_event\":{},\"min_margin\":{},\
         \"min_swept\":{},\"shared_calls_delta\":{},\"beats_delta\":{},\
         \"legacy_emits_delta\":{},\"report\":{}}}",
        w.seed,
        js(w.candidate),
        jf(w.t),
        w.window_decision_idx,
        w.window_ticks_before,
        w.window_ticks_after,
        w.rng_before_hazard,
        w.rng_after_segment,
        jb(w.zero_rng_ok),
        jb(w.segment_ran),
        jb(w.cleared),
        js(&w.class),
        jb(w.shot_event),
        jb(w.tackle_event),
        jb(w.foul_event),
        jf(w.min_margin),
        jf(w.min_swept),
        w.shared_calls_delta,
        w.beats_delta,
        w.legacy_emits_delta,
        report,
    )
}

fn entry_json(e: &EntryCheck) -> String {
    format!(
        "{{\"seed\":{},\"candidate\":{},\"t\":{},\"entry_decision_index\":{},\
         \"rng_before\":{},\"rng_after\":{},\"zero_rng_ok\":{},\
         \"zeroings_delta\":{},\"shared_calls_delta\":{},\"beats_delta\":{},\
         \"legacy_emits_delta\":{}}}",
        e.seed,
        js(e.candidate),
        jf(e.t),
        e.entry_decision_index,
        e.rng_before,
        e.rng_after,
        jb(e.zero_rng_ok),
        e.zeroings_delta,
        e.shared_calls_delta,
        e.beats_delta,
        e.legacy_emits_delta,
    )
}

fn summary_json(s: &SeedSummary) -> String {
    format!(
        "{{\"seed\":{},\"candidate\":{},\"protection\":{},\"drives\":{},\
         \"movement_decisions\":{},\"entries\":{},\"p5a_entries\":{},\
         \"p5b_entries\":{},\"exhausted_entries\":{},\"open_play_drives\":{},\
         \"pass_caught_drives\":{},\"window_decisions\":{},\"zero_rng_checks\":{},\
         \"zero_rng_violations\":{},\"call_site_violations\":{},\
         \"natural_contacts\":{},\"max_decision_r1\":{},\"max_cumulative_r1\":{},\
         \"min_swept\":{},\"min_endpoint_margin\":{},\"proj_triggers\":{},\
         \"sep_infeasible\":{},\"min_margin\":{}}}",
        s.seed,
        js(s.candidate),
        jb(s.protection),
        s.drives,
        s.movement_decisions,
        s.entries,
        s.p5a_entries,
        s.p5b_entries,
        s.exhausted_entries,
        s.open_play_drives,
        s.pass_caught_drives,
        s.window_decisions,
        s.zero_rng_checks,
        s.zero_rng_violations,
        s.call_site_violations,
        s.natural_contacts,
        jf(s.max_decision_r1),
        jf(s.max_cumulative_r1),
        jf(s.min_swept),
        jf(s.min_endpoint_margin),
        s.proj_triggers,
        s.sep_infeasible,
        jf(s.min_margin),
    )
}

// ===== test entry point =====

pub(crate) fn run_window(
    cand: Candidate,
    seeds: std::ops::RangeInclusive<u64>,
    duration: f64,
    protection: bool,
) -> Vec<SeedSummary> {
    set_run(RunConfig {
        active: true,
        candidate: cand,
        protection,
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
