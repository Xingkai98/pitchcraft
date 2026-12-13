# S7b-0a base identity fixtures (pre-refactor reproduction)

Purpose: the S7b-0a `--lib` identity tests in `engine/src/lib.rs` pin fixture
fingerprints measured on the **pre-refactor** tree. This note is the in-repo
reproduction record for those constants; without it the test comments would
point at a fixture that is not in the repository.

Base: `fcd1e88` (engine sources byte-identical to
`a7775211d65ee4d904fc9ca3d043b4ac1006aa70`; verified by `git rev-parse` of
`engine/src/lib.rs` and `engine/src/motion.rs`).

## Reproduction

```bash
git -C /root/code/pitchcraft worktree add --detach /tmp/pc-s7b0a-base fcd1e88
```

Insert the temporary `#[ignore]` test below into the base tree's
`#[cfg(test)] mod tests`, then:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
(cd /tmp/pc-s7b0a-base/engine && cargo test --lib \
  s7b0a_base_identity_record -- --ignored --nocapture)
```

The test is intentionally not part of the committed S7b-0a tree (the committed
tree uses the fingerprints as constants). It uses only pre-existing functions,
so it compiles on `fcd1e88`.

## Recorded output (base `fcd1e88`)

```text
[base kind OpenPlay] 2d86214526a304263c2991b7c395ca09879731c470756581aeba66edacab1275
[base kind Highlight] eaf580a3f2053dc20d47b45016f939435101c298b21b2ab2d9609cb1dd810597
[base kind Loose] e6ec20e9f9a3a2ad8a38c7f3c273e0ed9a3c7a9063cb3b423b0307dd0eff344a
[base kind DeadBall] ee69eecf6eb1a506d0d174c41fceec4e5974209f278f90f54b0fbd5a2cfa877f
[base kind RestartPrep] 680810db8f3e8bec155fc1696047c40bc342a86e82eee9d4e283b9b5a5a7a900
[base close] 76fc317f0e55ff335a30d6eba463d62c04014a1b5c784871c7aa547b1d953115
[base steady] motion=1e34f8f0f83cc563e4500fe9788c7645f43187f5b1e754bdb09d7ba4171e79ad gate=188c783356d24eb902cfa7201415f1243b90dfd3347d1569f9f82f14d4315b4f
[base shot off] ae7474cc31952b3bd76e55c5cbe4d3f354e3c4b04e60903b55454dc169d38372
```

The zero-ShotSetup seed hash (`25be327e…92e2`) and the seed42/300 s and
seed401/5400 s full-stream hashes in the S7b-0a tests were recorded the same
way (base `fcd1e88`), before any S7b-0a edit.

## Base fixture source

```rust
fn s7b0a_base_grid_state() -> MatchState {
    let mut st = s3c_match_state();
    for id in 0..22usize {
        let x = 0.18 + (id % 11) as f64 * 0.055;
        let y = 0.18 + (id / 11) as f64 * 0.28 + (id % 4) as f64 * 0.11;
        set_player_pos_norm(&mut st, id, (x, y));
    }
    st.carrier = 8;
    st.possession = 0;
    st.shot_setup = None;
    st.highlight = None;
    st.loose = None;
    st.dead_ball = None;
    st.restart_prep = None;
    st.targets = [None; 22];
    st.target_action = [ActionKind::Run; 22];
    st.target_mode = [MotionMode::Run; 22];
    st.anchor_pending = true;
    st.motion_valid = false;
    let ball = st.pos[8];
    set_ball_pos_norm(&mut st, ball);
    st
}

fn s7b0a_base_hold_targets(st: &mut MatchState, target_m: Option<(f64, f64)>) {
    for id in 0..22usize {
        st.targets[id] = Some(Target { pos_m: st.motion[id].pos_m });
        st.target_action[id] = ActionKind::Run;
        st.target_mode[id] = MotionMode::Run;
    }
    if let Some(t) = target_m {
        if st.carrier >= 0 && (st.carrier as usize) < 22 {
            let c = st.carrier as usize;
            st.targets[c] = Some(Target { pos_m: t });
            st.target_mode[c] = MotionMode::Hold;
        }
    }
}

fn s7b0a_base_moving(st: &mut MatchState, id: usize) {
    s7b0a_base_hold_targets(st, None);
    let p = st.motion[id].pos_m;
    st.targets[id] = Some(Target { pos_m: (p.0 + 2.0, p.1) });
    st.target_mode[id] = MotionMode::Hold;
    st.target_action[id] = ActionKind::Run;
}

fn s7b0a_base_fp(st: &MatchState, ev: &[Event]) -> String {
    let state = format!(
        "pos={:?};pos_m={:?};ball={:?};ball_m={:?};ball_motion={:?};motion={:?};targets={:?};\
         action={:?};mode={:?};pending={:?};anchor={};last_emit={};motion_valid={};\
         open_anchor={}",
        st.pos, st.pos_m, st.ball_pos, st.ball_m, st.ball_motion, st.motion,
        st.targets, st.target_action, st.target_mode, st.pending_beat,
        st.anchor_pending, st.last_emit.is_some(), st.motion_valid,
        st.open_play_main_anchor_pending,
    );
    sha256_hex(format!("{state}\0{}", events_to_json(ev)).as_bytes())
}

fn s7b0a_base_gate(rep: &motion::IntegrationReport) -> String {
    let gate: [u64; 14] = [
        rep.projection_triggers,
        rep.constraint_infeasible_count,
        rep.min_separation_margin_m.to_bits(),
        rep.min_wall_separation_margin_m.to_bits(),
        rep.prediction_pairs,
        rep.prediction_corrections,
        rep.prediction_clipped,
        rep.prediction_extra_rounds,
        rep.prediction_line_directions,
        rep.max_prediction_bias_mps.to_bits(),
        rep.projection_corrections,
        rep.projection_clipped,
        rep.max_projection_correction_m.to_bits(),
        rep.boundary_infeasible_count,
    ];
    sha256_hex(format!("{gate:?}").as_bytes())
}

#[test]
#[ignore]
fn s7b0a_base_identity_record() {
    use SegmentState as S;
    // OpenPlay: production path `integrate_open_play_segment`.
    {
        let mut st = s7b0a_base_grid_state();
        s7b0a_base_moving(&mut st, 8);
        let mut ev = Vec::new();
        integrate_open_play_segment(&mut st, &mut ev, 0.5, 0.5);
        println!("[base kind OpenPlay] {}", s7b0a_base_fp(&st, &ev));
    }
    // Other continuous kinds: `integrate_continuous_segment`, player 8 moves 2 m.
    for kind in [S::Highlight, S::Loose, S::DeadBall, S::RestartPrep] {
        let build = || {
            let mut st = s7b0a_base_grid_state();
            match kind {
                S::Highlight => {
                    let anchor = st.pos[8];
                    st.carrier = -1;
                    st.highlight = Some(s4_test_highlight(
                        0.5, 1.0, vec![(8, anchor)],
                        HighlightOutcome::PassLost { land: anchor, dir: (0.0, 0.0) },
                    ));
                }
                S::Loose => {
                    st.carrier = -1;
                    st.loose = Some(LooseBall { pos: st.ball_pos, dir: (0.1, 0.0), speed: 1.0,
                        chaser: 15, ticks: 0, stale_ticks: 0, battle: None });
                }
                S::DeadBall => {
                    st.carrier = -1;
                    st.dead_ball = Some(DeadBall { goal: false, remaining: 10, preparing: true,
                        kickoff_id: 5, kicked: false, receiver: 5, kickoff_end: 0.0 });
                }
                S::RestartPrep => {
                    st.carrier = -1;
                    st.restart_prep = Some(RestartPrep { player: 5, target: (0.5, 0.5),
                        stand: (0.5, 0.5), kind: RestartKind::ThrowIn, ticks: 0 });
                }
                _ => unreachable!(),
            }
            s7b0a_base_moving(&mut st, 8);
            st
        };
        let mut st = build();
        let mut ev = Vec::new();
        integrate_continuous_segment(&mut st, &mut ev, 0.5, 0.5, kind, false);
        println!("[base kind {kind:?}] {}", s7b0a_base_fp(&st, &ev));
    }
    // Close pair.
    {
        let mut st = s7b0a_base_grid_state();
        let c = st.carrier as usize;
        let p = st.motion[c].pos_m;
        set_player_pos_norm(&mut st, c, motion::metric::m_to_norm((p.0, p.1)));
        set_player_pos_norm(&mut st, 9, motion::metric::m_to_norm((p.0, p.1 + 1.8)));
        s7b0a_base_hold_targets(&mut st, Some((p.0 + 2.0, p.1)));
        let mut ev = Vec::new();
        integrate_continuous_segment(&mut st, &mut ev, 0.5, 0.5, S::OpenPlay, false);
        println!("[base close] {}", s7b0a_base_fp(&st, &ev));
    }
    // All-active steady.
    {
        let mut st = s7b0a_base_grid_state();
        s7b0a_base_hold_targets(&mut st, None);
        let active = [true; 22];
        let precision = [false; 22];
        let rep = motion::integrate_substeps_masked_ex(
            &mut st.motion, 0.5, &st.targets, &active, &precision,
            motion::SEPARATION_PREDICT_EXTRA_ITERS, true,
        );
        println!("[base steady] motion={} gate={}",
            sha256_hex(format!("{:?}", st.motion).as_bytes()), s7b0a_base_gate(&rep));
    }
    // ShotSetup Off legacy.
    {
        let mut st = s7b0a_base_grid_state();
        st.shot_setup = Some(ShotSetup::new(3.0, false));
        s7b0a_base_hold_targets(&mut st, None);
        let mut rng = SeededRng::new(17);
        let mut ev = Vec::new();
        advance_shot_setup(&mut st, &mut rng, &mut ev, 0.5,
            &mut observation::BehaviorObservationRecorder::disabled());
        emit_segment(&mut st, &mut ev, 0.5, None);
        println!("[base shot off] {}", s7b0a_base_fp(&st, &ev));
    }
}
```
