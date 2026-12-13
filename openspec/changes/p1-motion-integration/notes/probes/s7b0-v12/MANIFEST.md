# S7b-0b MANIFEST (detached; v12 §12.2 / §22.1 initial freeze)

- Date: 2026-12-14 (Asia/Shanghai; storage UTC 2026-12-13).
- Authority: `notes/s7b-prereg-v12.md` (sha256
  `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d`),
  coordinator sign-off `notes/s7b-prereg-v12-signoff.md` (sha256
  `11ce6aecc776c8e170c0a4806a8597490edea0ba951ddb571a9052d423ebc6bc`).
  The sign-off freezes v12 at that hash; the file's residual "DRAFT" header is
  superseded by the sign-off (records base `494eedc`, freeze commit `fcd1e88`).
- Engine/probe base: `a7775211d65ee4d904fc9ca3d043b4ac1006aa70`.
- S7b-0a tree merged at `5ee42ee` (22/22 identity tests green).

## PROBE_COMMIT / tree hashes

- `PROBE_COMMIT` = `eaa34742294101c54951604f5c5552eaf18f8e55`
  (initial S7b-0a + S7b-0b code/harness/analyzer/gates/seed-list; clean tree).
- `PROBE_TREE_SHA256` = `bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20`
  (sha256 over sorted `relative_path \0 sha256(file) \n` for PROBE_COMMIT paths
  under `engine/` and `notes/probes/s7b0-v12/`, excluding `MANIFEST.md`;
  162 files; reproducible with
  `python3 run/probe_tree_hash.py --root . --commit eaa3474…`).
- `MANIFEST_SHA256` = **separate**, recorded in
  `notes/s7b0b-freeze-record.md` (this manifest is detached and not inside
  `PROBE_TREE_SHA256`).
- `FREEZE_COMMIT` = the commit containing this manifest and the freeze record.

## Prereg / records hashes

| item | sha256 |
|---|---|
| `notes/s7b-prereg-v12.md` | `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d` |
| `notes/s7b-prereg-v12-changelog.md` | `aa74689727fedc353a9bda910c6edc30c4f5452366f2ce5fd073dae483081f1b` |
| `notes/s7b-prereg-v12-signoff.md` | `11ce6aecc776c8e170c0a4806a8597490edea0ba951ddb571a9052d423ebc6bc` |
| `notes/s7b0a-verification.md` | `9af13b157b1a86e6546a1bbf442601889f1c79c01e89ef82003434cd8013abc8` |

## Frozen artifacts (all at PROBE_COMMIT; probe-tree paths under
`openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/`)

| artifact | sha256 |
|---|---|
| `run/seed_lists.json` (`SEEDS_SHA256`) | `177f431a0d9b51b5880871524c63f3ae51ae966a202ebea27f1b9e01f94bbf62` |
| `run/candidates.json` (`CANDIDATES_SHA256`) | `591e699a0032a1cab2bc0db4a87c749b70addd754f18824f5328270abf5ddac3` |
| `run/schema.json` | `46ceabf9898ab902f09198c16c5b2e3bab71dbcb3f2885eb154c5495faf1c181` |
| `run/analyze_s7b0b.py` (`ANALYZER_SHA256` = `GATES_SHA256`) | `2dd6e28fa5a5293cacea40641b0e1e33c6edd60924f08e32e83b09b5e95922e6` |
| `run/build_raw.py` | `0dbf640294fd0e4f8af770c80078b67d37bafb65d9b37295fede9ca1e8a84617` |
| `run/run_stage.sh` | `f476db4fb686d18484d8a2bd3ca1e4c3ead3c8b6bc0d1933120bd395b53da3eb` |
| `run/seed_context_scan.py` | `af0a4855ac9c1e4373c42204671dc6b58b579307cd6e0511764a4fc65c53ec3e` |
| `run/probe_tree_hash.py` | `378f28979f0f713c94d4f69d53ebdde27af853f06a2738861fd80cf507515c8e` |
| `run/PROTOCOL.md` | `d15109266f62dc9b328704b407b2603372e46580a83e9e55e61ef3f1a002b815` |
| `run/FRESHNESS_SCAN.txt` (`FRESHNESS_SHA256`) | `b1885b6f9a0595c64b85676c7c00d27618d7e2dc9c31231e5de3de9e86d52997` |
| `run/SELFTEST_RESULT.json` (`GATE_SELFTEST_SHA256`) | `834aa02ae25286306a31c85c20005ac78d78a887f274e6cf4bcf050a7e228c2c` |
| `run/IDENTITY_EVIDENCE.txt` | `fe66eacecea4dd761c947005c66c62f7dc00a2d1f63172ff2373cfede2335665` |
| `run/default_build_stream.json` (`DEFAULT_BUILD_STREAM_SHA256`) | `93646113d5ca5e5b3c4ffb034644878f299a0baac2a631b18c79d1d26147b8d0` |

## Engine / hook hashes

| item | sha256 |
|---|---|
| `engine/src/s7b0b_probe.rs` (`PROBE_HOOK_SHA256`) | `798c6d715dfb16a90ca764631771b749723ed40a96cf6bd4011e23240fde50ce` |
| `engine/Cargo.toml` (`CARGO_TOML_SHA256`) | `52f0d68f7289c1f25a6004af1629d2061e20bd84febe43f3c8dd41b3adf1c6da` |
| `STRIPPED_SOURCE_SHA256` (supplementary) | `9f7c075340ec675bed6046e633acc57d3bf6b709c737f86b43eb267a0b1914e5` |
| strip script v2 (`S7b0a/b marker-strip v2`) | `f9db7c5f5490cc3f23a60ec023278c1464381028fcb028505b673c9d61b1615c` |

The strip script removes both `S7B0A_TEST_ONLY_*` and `S7B0B_TEST_ONLY_*`
blocks from `engine/src/lib.rs` + `engine/src/motion.rs` and truncates at the
pre-existing `#[cfg(test)] mod tests`. The stripped output is bit-identical to
the S7b-0a value; all S7b-0b additions to the production part are inside
`S7B0B_TEST_ONLY` markers. `DEFAULT_BUILD_STREAM_SHA256` is the primary
behavior identity (equals `a777521` on the S7b-0a identity seeds).

## Seed windows (frozen; v12 §7.1)

- Calibration: 7201–7220 (20; A′/C′ only; no extension).
- Selection: 7221–7260 (40; A′→C′ fixed; B′ negative control).
- Extension: 7261–7300 (40; only on a per-window selection floor failure).
- Terminal: 7301–7500 (200; selected candidate only).
- Official L1: 401–600 report-only (not selection/terminal, not blind).
- Stage 1/2 (this freeze) runs **no** selection/extension/terminal seed; no
  calibration seed ran before this freeze.

## Freshness scan (v12 §7.3)

- Script: `run/seed_context_scan.py`; scan root = repo (tracked + untracked,
  `.scratch/notes` included; `.git/`, `target/`, `node_modules/` excluded).
- Result (`run/FRESHNESS_SCAN.txt`): `FILES_SCANNED=2117`,
  `HITS_USE=0`, `FRESHNESS_OK=true`; all 6 positive controls found; all 3
  negative controls absent. Definition hits are the v12 prereg/changelog/
  sign-off, `tasks.md` item 6.34, the freeze record, and this probe tree
  (they define the window; they are not seed uses).
- Controls file (outside the scan tree):
  sha256 `5b6caf272165a794aea5adbc8cf058dd4431c573c278bfcfe4c2418a56482270`,
  content:
  `[SEED_ASSIGN seed=7301; JSON_SEEDS {"seeds":[7301,7302]}; START start=7301;`
  `W w=7301; RANGE_EN 7301-7500; RANGE_EM 7301–7500;`
  `NEG_DECIMAL x=7301.5; NEG_LONG id=17301; NEG_COORD pos=0.7301]`.

## Pre-seed self-test / identity

- `run/selftest_s7b0b.py`: 47 assertions green, 0 errors
  (`SELFTEST_RESULT.json`, hash above). Covers the v12 §13 green fixtures and
  red mutations for G1 steady/transient/heading/run/last-u_post/null, G2
  two-sided + endpoint consistency, G3 exclusions/floor/p99, G4 index/ticks-
  first/eps, G5 P5a/P5b floors, G8 R1 operators/restore/pre-projection/sweep,
  zero-RNG, the §9 protection decision, and the post-exemption STOP rule.
- S7b-0a identity: `cargo test --release --lib s7b0a_ -- --nocapture` =>
  running 22 tests, 22 passed, 0 failed (`run/IDENTITY_EVIDENCE.txt`). Default
  build event stream equals `a777521`; `ShotSetupMode::Off` unchanged.
- Positive control present in PROBE_COMMIT: `s7b0a_swept_light_positive_control_and_mutations`
  12 % share R1 `-0.047915…` ≤0.10, min_swept 2.14, pre-share y nonzero;
  `s7b0a_swept_light_0_5_control_stop` explicitly records the registered
  0.5-fallback STOP risk (R1 1.820782…, min_swept 1.311258…). If calibration
  requires the 0.5 fallback, STOP/redesign; no waiver.

## Stage-gate status

- Initial freeze (this manifest) does **not** include protection sign-off, the
  fresh terminal baseline, or the threshold table; those are later stage gates.
- `PROTECTION_DECISION` is a calibration-stage artifact (JSON from
  `run/analyze_s7b0b.py`), not an initial-freeze hash.
- Known diagnostic risk: pilot seeds 1–3 (outside all v12 windows) read gate-3
  `p10 < 0.90` with the v12 `planned_dx` operator. Calibration is a §9
  protection screen; selection applies the hard gates. Any fresh selection
  `p10<0.90` / `p99>1.052` is STOP/re-derive (v12 §8.3).
