//! S7b-0 **test-only, read-only** carrier-drive probe harness.
//!
//! Compiled only through the deterministic injection patch
//! (`notes/probes/s7b0/injection/s7b0_candidate.patch`) under `#[cfg(all(test))]`.
//! It never runs in production builds and never changes production behavior: the
//! patch is applied to a scratch worktree for probe runs and reverted before the
//! probe commit. See `notes/probes/s7b0/s7b0-MANIFEST.md`.
//!
//! Entry points:
//! - `s7b0_fixture_entry_identity`: frozen integrator-equation recomputation of the
//!   M/R fixture entry decisions (M: A/C=3, B=4; R: A/B/C=4).
//! - `s7b0_probe`: run the full-match candidate/proxy on the frozen 20-seed window
//!   and emit per-drive/decision JSON lines (`S7B0_DRIVE_JSON ...`).
//!
//! All numbers are deterministic (engine zero-RNG in drive/integration/emit).

#![allow(dead_code)]

use std::cell::RefCell;

use crate::motion::MotionState;
use crate::s7b0_inject::{self as inj, Candidate};
use crate::MatchState;

// ===== Full-match probe collector (test-only; no production state) =====

#[derive(Clone, Default)]
pub struct DecisionRec {
    pub t: f64,
    pub decision_idx: u32,
    pub has_end: bool,
    pub heading_start: f64,
    pub heading_err_deg: f64,
    pub start_x: f64,
    pub start_y: f64,
    pub v0_x: f64,
    pub v0_y: f64,
    pub dist_start: f64,
    pub rem: f64,
    pub target_x: f64,
    pub planned_step_end_x: f64,
    pub pred_x: f64,
    pub pred_y: f64,
    pub pred_vx: f64,
    pub pred_vy: f64,
    pub actual_x: f64,
    pub actual_y: f64,
    pub actual_dx: f64,
    pub actual_dy: f64,
    pub planned_dx: f64,
    pub lateral_signed: f64,
    pub speed_along_x: f64,
    pub ss: f64,
    pub cap_reached: bool,
    pub proj_triggers: u64,
    pub sep_infeasible: u64,
    pub min_margin: f64,
}

#[derive(Clone, Default)]
pub struct DriveRec {
    pub seed: u64,
    pub drive_id: u32,
    pub t_start: f64,
    pub dir: f64,
    pub origin: String,
    pub already_in_range: bool,
    pub target_dist: f64,
    pub start_dist: f64,
    pub start_rem: f64,
    pub start_vx: f64,
    pub start_vy: f64,
    pub r16: f64,
    pub reachable: bool,
    pub decisions: Vec<DecisionRec>,
    pub entry: bool,
    pub exhausted: bool,
    pub entry_decision: u32,
    pub entry_dist: f64,
    pub entry_ticks_left: u32,
    pub entry_y_drift: f64,
    pub cumulative_lateral: f64,
    pub max_decision_lateral: f64,
    pub max_substep_lateral: f64,
    pub complete: bool,
}

#[derive(Default)]
struct Collector {
    seed: u64,
    next_drive_id: u32,
    current: Option<DriveRec>,
    drives: Vec<DriveRec>,
}

thread_local! {
    static COLLECTOR: RefCell<Collector> = RefCell::new(Collector::default());
}

pub fn begin_match(seed: u64) {
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        c.seed = seed;
        c.next_drive_id = 0;
        c.current = None;
        c.drives.clear();
    });
}

fn finish_current(c: &mut Collector, complete: bool) {
    if let Some(mut d) = c.current.take() {
        d.complete = complete;
        c.drives.push(d);
    }
}

pub fn note_shot_setup_created(
    st: &MatchState,
    t: f64,
    origin: &str,
    already_in_range: bool,
    target_dist: f64,
) {
    COLLECTOR.with(|cell| {
        let mut c = cell.borrow_mut();
        finish_current(&mut c, false);
        let carrier = st.carrier;
        let dist = if carrier >= 0 {
            crate::dist_to_goal_m(st, carrier)
        } else {
            f64::NAN
        };
        let m = if carrier >= 0 {
            st.motion[carrier as usize]
        } else {
            MotionState {
                pos_m: (0.0, 0.0),
                vel_mps: (0.0, 0.0),
                heading: 0.0,
                mode: crate::motion::MotionMode::Run,
            }
        };
        let dir = if st.possession == 0 { 1.0 } else { -1.0 };
        let cid = c.next_drive_id;
        c.next_drive_id += 1;
        let r16 = inj::r16_x(&m, dir);
        let rec = DriveRec {
            seed: c.seed,
            drive_id: cid,
            t_start: t,
            dir,
            origin: origin.to_string(),
            already_in_range,
            target_dist,
            start_dist: dist,
            start_rem: (dist - target_dist).max(0.0),
            start_vx: m.vel_mps.0,
            start_vy: m.vel_mps.1,
            r16,
            reachable: (dist - target_dist).max(0.0) <= r16 + 1e-9,
            ..Default::default()
        };
        if already_in_range {
            let mut rec = rec;
            rec.entry = true;
            rec.entry_decision = 0;
            rec.entry_dist = dist;
            rec.entry_ticks_left = crate::SHOT_DRIVE_MAX_TICKS;
            rec.complete = true;
            c.drives.push(rec);
        } else {
            c.current = Some(rec);
        }
    });
}

/// Records the entry/drive check at the start of a decision and returns its
/// 1-based index. The caller checks entry after this call.
pub fn on_drive_decision_start(
    st: &MatchState,
    t: f64,
    target_dist: f64,
    dist: f64,
) -> u32 {
    COLLECTOR.with(|cell| {
        let mut c = cell.borrow_mut();
        if c.current.is_none() {
            return 0;
        }
        let d = c.current.as_mut().unwrap();
        let idx = d.decisions.len() as u32 + 1;
        let carrier = st.carrier;
        let m = st.motion[carrier as usize];
        let dir = if st.possession == 0 { 1.0 } else { -1.0 };
        let rem = (dist - target_dist).max(0.0);
        let target_dir = if dir > 0.0 { 0.0 } else { std::f64::consts::PI };
        let mut herr = m.heading - target_dir;
        while herr > std::f64::consts::PI {
            herr -= 2.0 * std::f64::consts::PI;
        }
        while herr < -std::f64::consts::PI {
            herr += 2.0 * std::f64::consts::PI;
        }
        let rec = DecisionRec {
            t,
            decision_idx: idx,
            has_end: false,
            heading_start: m.heading,
            heading_err_deg: herr.to_degrees().abs(),
            start_x: m.pos_m.0,
            start_y: m.pos_m.1,
            v0_x: m.vel_mps.0,
            v0_y: m.vel_mps.1,
            dist_start: dist,
            rem,
            planned_step_end_x: inj::planned_step_end_x(m.pos_m.0, dir, rem),
            cap_reached: m.speed() >= crate::CARRIER_SPEED_MS - 1e-6,
            min_margin: f64::INFINITY,
            ..Default::default()
        };
        d.decisions.push(rec);
        idx
    })
}

#[allow(clippy::too_many_arguments)]
pub fn on_drive_decision_end(
    start_m: (f64, f64),
    start_vel: (f64, f64),
    target_x: f64,
    planned_step_end_m: (f64, f64),
    pred_m: (f64, f64),
    pred_vel: (f64, f64),
    actual_m: (f64, f64),
    rep_proj: u64,
    rep_infeas: u64,
    rep_min_margin: f64,
    cap_reached: bool,
) {
    COLLECTOR.with(|cell| {
        let mut c = cell.borrow_mut();
        let Some(d) = c.current.as_mut() else { return };
        let Some(rec) = d.decisions.last_mut() else {
            return;
        };
        rec.has_end = true;
        rec.target_x = target_x;
        rec.planned_step_end_x = planned_step_end_m.0;
        rec.pred_x = pred_m.0;
        rec.pred_y = pred_m.1;
        rec.pred_vx = pred_vel.0;
        rec.pred_vy = pred_vel.1;
        rec.actual_x = actual_m.0;
        rec.actual_y = actual_m.1;
        rec.actual_dx = actual_m.0 - start_m.0;
        rec.actual_dy = actual_m.1 - start_m.1;
        rec.planned_dx = planned_step_end_m.0 - start_m.0;
        // Gate-8 primary operator: decision-end signed lateral delta vs the
        // x-only nominal endpoint (nominal y = decision-start y).
        rec.lateral_signed = actual_m.1 - planned_step_end_m.1;
        rec.speed_along_x = pred_vel.0;
        rec.ss = rec.actual_dx / (crate::CARRIER_SPEED_MS * crate::DECISION_DT);
        rec.cap_reached = cap_reached || start_vel.0.abs() >= crate::CARRIER_SPEED_MS - 1e-6;
        rec.proj_triggers = rep_proj;
        rec.sep_infeasible = rep_infeas;
        rec.min_margin = rep_min_margin;
    });
}

pub fn on_entry(st: &MatchState, _t: f64, dist: f64, _target_dist: f64, ticks_left: u32) {
    COLLECTOR.with(|cell| {
        let mut c = cell.borrow_mut();
        let Some(d) = c.current.as_mut() else { return };
        d.entry = true;
        d.exhausted = ticks_left == 0;
        d.entry_decision = d.decisions.len() as u32;
        d.entry_dist = dist;
        d.entry_ticks_left = ticks_left;
        // Entry decision has a start record but no movement end record; exclude it
        // from movement sums (it is the last decision record).
        let first_y = d.decisions.first().map(|x| x.start_y).unwrap_or(f64::NAN);
        d.entry_y_drift = (dist.is_finite() && first_y.is_finite())
            .then(|| {
                let last = d.decisions.last();
                last.map(|x| (x.start_y - first_y).abs()).unwrap_or(0.0)
            })
            .unwrap_or(0.0);
        let mut cum = 0.0;
        let mut maxd: f64 = 0.0;
        let mut max_sub: f64 = 0.0;
        for r in &d.decisions {
            cum += r.lateral_signed.abs();
            maxd = maxd.max(r.lateral_signed.abs());
            max_sub = max_sub.max(r.actual_dy.abs());
        }
        d.cumulative_lateral = cum;
        d.max_decision_lateral = maxd;
        d.max_substep_lateral = max_sub;
        let _ = st;
        finish_current(&mut c, true);
    });
}

/// At match end, flush the current (possibly incomplete) drive and print JSON.
pub fn end_match(_seed: u64) {
    COLLECTOR.with(|cell| {
        let mut c = cell.borrow_mut();
        finish_current(&mut c, false);
        for (i, d) in c.drives.iter().enumerate() {
            println!("S7B0_DRIVE_JSON {}", drive_json(d, i));
        }
        let n_dec: usize = c.drives.iter().map(|d| d.decisions.len()).sum();
        println!(
            "S7B0_MATCH seed={} drives={} decisions={}",
            c.seed,
            c.drives.len(),
            n_dec
        );
        c.drives.clear();
        c.current = None;
    });
}

fn f(v: f64) -> String {
    if v.is_finite() {
        format!("{:.9}", v)
    } else {
        "null".to_string()
    }
}

fn drive_json(d: &DriveRec, idx: usize) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "{{\"seed\":{},\"drive_id\":{},\"idx\":{},\"t_start\":{},\"dir\":{},\"origin\":\"{}\",\"already_in_range\":{},\"target_dist\":{},\"start_dist\":{},\"start_rem\":{},\"start_vx\":{},\"start_vy\":{},\"r16\":{},\"reachable\":{},\"entry\":{},\"exhausted\":{},\"entry_decision\":{},\"entry_dist\":{},\"entry_ticks_left\":{},\"entry_y_drift\":{},\"cumulative_lateral\":{},\"max_decision_lateral\":{},\"max_substep_lateral\":{},\"complete\":{},\"decisions\":[",
        d.seed, d.drive_id, idx, f(d.t_start), f(d.dir), d.origin, d.already_in_range, f(d.target_dist), f(d.start_dist), f(d.start_rem), f(d.start_vx), f(d.start_vy), f(d.r16), d.reachable, d.entry, d.exhausted, d.entry_decision, f(d.entry_dist), d.entry_ticks_left, f(d.entry_y_drift), f(d.cumulative_lateral), f(d.max_decision_lateral), f(d.max_substep_lateral), d.complete
    ));
    for (i, r) in d.decisions.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"decision_idx\":{},\"has_end\":{},\"heading_start\":{},\"heading_err_deg\":{},\"t\":{},\"start_x\":{},\"start_y\":{},\"v0_x\":{},\"v0_y\":{},\"dist_start\":{},\"rem\":{},\"target_x\":{},\"planned_step_end_x\":{},\"pred_x\":{},\"pred_y\":{},\"pred_vx\":{},\"pred_vy\":{},\"actual_x\":{},\"actual_y\":{},\"actual_dx\":{},\"actual_dy\":{},\"planned_dx\":{},\"lateral_signed\":{},\"speed_along_x\":{},\"ss\":{},\"cap_reached\":{},\"proj_triggers\":{},\"sep_infeasible\":{},\"min_margin\":{}}}",
            r.decision_idx, r.has_end, f(r.heading_start), f(r.heading_err_deg), f(r.t), f(r.start_x), f(r.start_y), f(r.v0_x), f(r.v0_y), f(r.dist_start), f(r.rem), f(r.target_x), f(r.planned_step_end_x), f(r.pred_x), f(r.pred_y), f(r.pred_vx), f(r.pred_vy), f(r.actual_x), f(r.actual_y), f(r.actual_dx), f(r.actual_dy), f(r.planned_dx), f(r.lateral_signed), f(r.speed_along_x), f(r.ss), r.cap_reached, r.proj_triggers, r.sep_infeasible, f(r.min_margin)
        ));
    }
    s.push_str("]}");
    s
}

/// Test-only per-seed shot counts (same口径 as realism.rs `aggregate`), so the
/// 20-seed paired metrics report can be computed without a second simulator.
pub fn print_shot_counts(seed: u64, events: &[crate::Event]) {
    let mut n_box = 0usize;
    let mut n_box_goal = 0usize;
    let mut n_box_saved = 0usize;
    let mut n_box_off = 0usize;
    let mut n_arc = 0usize;
    let mut n_arc_goal = 0usize;
    let mut n_arc_saved = 0usize;
    let mut n_arc_off = 0usize;
    let mut n_far = 0usize;
    let mut n_far_goal = 0usize;
    let mut n_far_saved = 0usize;
    let mut n_far_off = 0usize;
    let mut n_goal_in_rect = 0usize;
    let mut goals = 0usize;
    for e in events {
        if e.type_ != crate::EventType::Shot {
            continue;
        }
        let result = e.result.as_deref().unwrap_or("");
        let is_header = e.detail.as_deref() == Some("header");
        let dist_m = if e.subject <= 10 {
            (1.0 - e.x) * crate::PITCH_LENGTH_M
        } else {
            e.x * crate::PITCH_LENGTH_M
        };
        if result == "goal" {
            goals += 1;
            // Same口径 as realism.rs `aggregate`: rect goals include headers.
            if dist_m <= 16.5 && (e.y - 0.5).abs() * crate::PITCH_WIDTH_M <= 20.16 {
                n_goal_in_rect += 1;
            }
        }
        if is_header {
            continue;
        }
        let (n, ng, ns, no) = if dist_m <= 16.5 {
            (&mut n_box, &mut n_box_goal, &mut n_box_saved, &mut n_box_off)
        } else if dist_m <= 25.0 {
            (&mut n_arc, &mut n_arc_goal, &mut n_arc_saved, &mut n_arc_off)
        } else {
            (&mut n_far, &mut n_far_goal, &mut n_far_saved, &mut n_far_off)
        };
        *n += 1;
        match result {
            "goal" => *ng += 1,
            "saved" => *ns += 1,
            "off_target" => *no += 1,
            _ => {}
        }
    }
    println!(
        "S7B0_SEED_COUNTS seed={} box={} box_goal={} box_saved={} box_off={} \
         arc={} arc_goal={} arc_saved={} arc_off={} far={} far_goal={} far_saved={} \
         far_off={} regular={} n_goal_in_rect={} goals={}",
        seed,
        n_box,
        n_box_goal,
        n_box_saved,
        n_box_off,
        n_arc,
        n_arc_goal,
        n_arc_saved,
        n_arc_off,
        n_far,
        n_far_goal,
        n_far_saved,
        n_far_off,
        n_box + n_arc + n_far,
        n_goal_in_rect,
        goals
    );
}

// ===== Tests (only compiled through the probe patch) =====

#[test]
#[ignore]
fn s7b0_fixture_entry_identity() {
    // Compile-time proof that this harness is running in the injected probe tree.
    let _ = crate::S7B0_INJECTION_ACTIVE;
    let m_a = inj::fixture_entry_decision(4.0, 7.0, 3.0, Candidate::A);
    let m_c = inj::fixture_entry_decision(4.0, 7.0, 3.0, Candidate::C);
    let m_b = inj::fixture_entry_decision(4.0, 7.0, 3.0, Candidate::B);
    let r_a = inj::fixture_entry_decision(0.0, 7.0, 3.0, Candidate::A);
    let r_c = inj::fixture_entry_decision(0.0, 7.0, 3.0, Candidate::C);
    let r_b = inj::fixture_entry_decision(0.0, 7.0, 3.0, Candidate::B);
    // Forced exhaustion fixture: unreachable rem=100m from rest must not enter within
    // the 16 drive ticks (returns 17 = exhausted), per prereg §2.8 anti-vacuity.
    let exhausted = inj::fixture_entry_decision(0.0, 100.0, 0.0, Candidate::A);
    println!(
        "S7B0_PREFLIGHT M A={} C={} B={} | R A={} C={} B={} | forced_exhaust={} | expected M A/C=3 B=4, R A/B/C=4, forced=17",
        m_a, m_c, m_b, r_a, r_c, r_b, exhausted
    );
    assert_eq!((m_a, m_c, m_b), (3, 3, 4), "fixture M entry identity mismatch");
    assert_eq!((r_a, r_c, r_b), (4, 4, 4), "fixture R entry identity mismatch");
    assert_eq!(
        exhausted,
        crate::SHOT_DRIVE_MAX_TICKS + 1,
        "forced exhaustion fixture did not exhaust"
    );
}

#[test]
#[ignore]
fn s7b0_probe() {
    let _ = crate::S7B0_INJECTION_ACTIVE;
    let cand = Candidate::from_env().expect("S7B0_CANDIDATE must be A|C|B|PROXY");
    let mask = inj::mask_on_from_env();
    let start: u64 = std::env::var("S7B0_SEED_START")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(401);
    let end: u64 = std::env::var("S7B0_SEED_END")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(420);
    let dur: f64 = std::env::var("S7B0_DUR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(5400.0);
    println!(
        "S7B0_HARNESS candidate={} mask={} seeds={}-{} dur={}",
        cand.id(),
        if mask { "on" } else { "off" },
        start,
        end,
        dur
    );
    for seed in start..=end {
        begin_match(seed);
        let cfg = crate::MatchConfig {
            match_duration_seconds: dur,
            demo_mode: false,
            model_version: crate::MODEL_VERSION,
        };
        let mut obs = crate::observation::BehaviorObservationRecorder::disabled();
        let events = crate::match_events(seed, cfg, &mut obs);
        print_shot_counts(seed, &events);
        end_match(seed);
    }
}
