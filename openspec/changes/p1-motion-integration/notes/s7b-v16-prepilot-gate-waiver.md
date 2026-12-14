# S7b v16.1 pre-pilot gate — coordinator decision and profile waiver

Date: 2026-12-14. Status: coordinator-signed under the user's standing delegation.
Scope: the separate pre-pilot regression gate only. This record does not change the frozen
design, probe-freeze packet, physical gates/thresholds, seed windows, candidates, analyzer, or
stage counts, and it does not authorize calibration/selection/terminal.

## Decision

The pre-pilot regression gate for the v16.1 pilot is the **full default lib suite in release
profile** on the frozen engine tree:

```bash
cd <clean-worktree-at-FREEZE_COMMIT2>/engine
export PATH="$HOME/.cargo/bin:$PATH"
cargo test --release --lib --no-fail-fast -- --test-threads=4
```

- `FREEZE_COMMIT2=7064b687d9ae21a80e690e37c4b905c52f86c71d`, `PROBE_COMMIT2=bad345dc6103b7743e45dd9769ad04bbbefed05b`.
  Engine source is byte-identical across `d632630`, `bad345d`, and `7064b68` (the two post-probe
  commits change only `openspec/.../s7b0-v16/run/` files).
- **No `--skip`, no denominator change.** All non-ignored default lib tests run, including the six
  official 200-seed windows (401–600, 601–800, 801–1000, 1001–1200, 1601–1800, 1801–2000) and
  `s4_1r_stage2_base_red_holdout_2001_2600` (600 seeds). The 25 `#[ignore]` tests remain outside the
  default suite exactly as in `cargo test --lib` (they require explicit `--ignored`/artifacts).
- The pilot stays locked until this run is green; no stage seed ran before it.

## Profile waiver (debug → release)

The literal **debug** full default `cargo test --lib` is not the accepted gate for this pilot:

- It was started on 2026-12-14 12:58 on the same engine tree in
  `/root/code/pitchcraft-s7b0c-v16` (`cargo test --lib`, 4 test threads). After ~38 min it was still
  in `p29_*`/`p30_never_*` and had not reached any official/stage-2 window; the background log was
  empty because stdout was buffered by `tail`.
- It was **aborted by coordinator decision at 13:36**, not failed. It is recorded as
  attempted/incomplete and **not green**. Aborting it takes no result away from the release gate.
- The first release-profile attempt (tool-managed, 13:36–13:46, same command) was restarted
  detached under `tmux` at 13:46 to avoid the 2-hour tool cap (a release build was already cached);
  the restart is a scheduling decision, not a failure, and the final log is the detached run only.
- Precedent: the S7a F6 profile waiver (`notes/s7a-verification.md` §F6, coordinator-signed
  2026-12-14) accepted a release-profile substitute for the literal debug suite when the heavy
  windows were infeasible in debug, without relaxing any physical gate.

This waiver changes only the verification profile. It does **not** skip any default test and does
not relax any physical threshold, seed window, candidate, analyzer, or gate. It is not written as
"literal debug full default green".

## Probe independence (why this gate covers the probe regression surface)

The v16.1 probe is `#[cfg(all(test))]`-only and inactive by default: the thread-local `RunConfig`
defaults to `active=false`, every hook early-returns on `!active()`, and the official/stage-2 tests
never call `set_run`. The probe's non-interference is pinned inside this gate by
`s7b0a_identity_default_build_event_stream_matches_a777521`,
`s7b0c_v16_default_off_and_pass_caught_origin`, and
`s7b0c_v16_source_guard_and_path_identity`. The six official windows and the stage-2 holdout are
pure production-behavior regressions; running them fresh in release on the frozen tree closes the
denominator hole a `--skip official --skip s4_1r_stage2` profile would leave.

## Independent opinions

Two independent read-only subagents assessed the gate options (literal debug; release with seven
skips; release full; bounded debug + release long poles). Their conclusions:

- Opinion 1: release with `--skip official --skip s4_1r_stage2` is defensible only with an explicit
  coordinator profile **and seven-test denominator** waiver; literal debug otherwise. It corrected
  the filtered count to seven (six official windows + stage2) and noted the S7a precedent.
- Opinion 2: release full lib with **no skips** under a profile-only waiver is the most defensible
  gate that preserves the whole denominator; fallback is the skip profile plus a fresh stage2 run.
  It independently verified the probe is inactive in official/stage2 tests.

Coordinator chose the release full-lib gate: it rejects the seven-test denominator hole, runs every
physical-gate window on the frozen tree, and changes only the profile.

## Probe-freeze acceptance (context)

The reissued packet was independently reviewed and **ACCEPTED** for
`PROBE_COMMIT2=bad345dc6103b7743e45dd9769ad04bbbefed05b` /
`FREEZE_COMMIT2=7064b687d9ae21a80e690e37c4b905c52f86c71d`:

- Review result `/tmp/v16.1-probe-freeze-packet-review-3-result.md`
  sha256 `300bc04befccf5f87b8320f8b6c96cd5da3ce43b59990e099f110b7fffc630a6`; prompt
  `/tmp/v16.1-probe-freeze-packet-review-3.md` sha256
  `fa6dbd1f78b87355d7a0137c556d5242c2afca401823c2cc34285d37d50b06db`.
- Superseded packet `b67161c` REJECT artifact
  `/tmp/v16.1-probe-freeze-packet-review.md` sha256
  `3084980a6e658eac187fada815844ea7732e70ca33e915911d6c2dd3340f6b5a`; no stage seed ran under it.
- `FREEZE_COMMIT2` cannot contain its own hash in its commit message; the literal hash is recorded
  here (and in the delivery report). The freeze commit message's `FREEZE_COMMIT2=self` refers to
  this commit.
- Guard harness labels: `GUARD_HARNESS_LOG_SHA256=db880ada30efe67b164e94c7e17365d632a7e27628add7d15e26e42f59c964f6`
  (11/11 sentinel tests) and `GUARD_HARNESS_SCRIPT_SHA256=19895c04…` (the script, as stated in the
  signoff); the commit message's `GUARD_HARNESS_SHA256=db880ada…` label is the log, not the script.
- The frozen signoff's pre-pilot lock wording ("full default `cargo test --lib`") is read together
  with this addendum; the signoff itself is not edited.

## Result

**GREEN.** The accepted gate ran on the frozen tree:

- Command: `cargo test --release --lib --no-fail-fast -- --test-threads=4`
- Tree: detached worktree `/root/code/pitchcraft-s7b0c-v16b` at
  `FREEZE_COMMIT2=7064b687d9ae21a80e690e37c4b905c52f86c71d`; `git status --porcelain` empty;
  engine source identical to `PROBE_COMMIT2=bad345d` (manifest hashes).
- Host/date: 2026-12-14. Detached run `START 2026-12-14T13:46:42+08:00`, `END 15:39:07+08:00`.
- Literal result line: `test result: ok. 446 passed; 0 failed; 24 ignored; 0 measured; 0 filtered
  out; finished in 6745.22s`; `CARGO_EXIT=0`.
- No `--skip`: 0 filtered. The six official 200-seed windows (401–600, 601–800, 801–1000,
  1001–1200, 1601–1800, 1801–2000) and `s4_1r_stage2_base_red_holdout_2001_2600` all ran and
  passed. The 24 ignored tests are the default `#[ignore]` set and are not part of
  `cargo test --lib`.
- Log: in-repo copy `notes/s7b-v16-prepilot-gate-release.log` (41811 bytes, sha256
  `44010c9642994841b27fd5114aa563a4545cc69e5be7165096a3856c6ca36411`; source
  `/tmp/v16_prepilot_full_lib_release.log`, identical), including the START/END/`CARGO_EXIT=0`
  lines.
- Gate status: green under this profile waiver. Together with the accepted probe-freeze signoff,
  the pilot lock condition is satisfied; the block below is released for pilot 6841–6843 only.
  No calibration/selection/terminal seed is authorized by this record.

## Lock (post-gate)

Pilot seeds 6841, 6842, 6843 may run now (accepted probe freeze + green pre-pilot gate). All later
stages remain locked by the frozen design until the pilot decision is recorded and its conditions
are met. No stage seed ran before this record.
