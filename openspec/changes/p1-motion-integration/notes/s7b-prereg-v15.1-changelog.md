# S7b prereg v15 → v15.1 changelog (final K_i arithmetic/housekeeping correction; DRAFT)

> Status: **DRAFT v15.1 — NOT FROZEN.** Companion to `/tmp/s7b-prereg-v15.1.md`.
> v15 passed process review; gate and mechanism remain only the K_i arithmetic and
> housekeeping items below. **v15.1 remains DRAFT until the gate and mechanism lenses confirm
> K_i/forced/joint and the carrier residual pairing.** No repo change, no seed run.
>
> v15.1 draft file: `/tmp/s7b-prereg-v15.1.md`, 1100 lines, sha256
> `a6f936623e0529c83fa11745d0dd81905ac0e3dfed2512d9012e24bcf504abcb`.
> v15 draft: `/tmp/s7b-prereg-v15.md`; v15 was not frozen and no v15 seed ran.

## 1. Bases and provenance (unchanged)

| item | value |
|---|---|
| code/records base | `a12daec4b715d1097ea49b4499336ce745a0a945` (`a12daec`; engine tree identical to `5ee42ee`, diff 0) |
| S7b-0a engine base | `5ee42eec20168e74824656b5945d3b89169bfcd9` (`5ee42ee`) |
| engine behavior/rollback | `a7775211d65ee4d904fc9ca3d043b4ac1006aa70` (`a777521`) |
| v12 frozen records | `fcd1e887962168a12c1046d508543f319c37f315` (`fcd1e88`) |
| v12 results/errata | `b4ba9d58d314b079d08318813ad5985011c2ef45` (`b4ba9d5`); probe-line errata `92df78e` |
| `main` at drafting | `8dc50572f13fa65cac84ef47010338f9502d1af1` — **does not contain `a12daec`; not a v15.1 base** |
| v12 prereg pre-errata / annotated | `4134826a6a031e10c1ea81b130a2263d922e0523ed47482ebdeebd7e2311e57d` / `84c00380d63597f286d21e57cc819ebffc9f2849c4e4a6912561eb171f0c570f` |
| v12 sign-off | `11ce6aecc776c8e170c0a4806a8597490edea0ba951ddb571a9052d423ebc6bc` |
| v12 STOP record/errata/archive README | `849dec13…` / `21c8b181…` / `91c80fc2…` at `a12daec` |
| v12 `PROBE_COMMIT`/`FREEZE_COMMIT`/`RESULTS_COMMIT` | `eaa3474` / `bc40469` / `b4ba9d5` |
| v12 trees | `PROBE_TREE bc2f1ead…`, `MANIFEST c096356c…`, `RESULTS_TREE da2fc37b…` (249 files) |

`a12daec` is the record-only mainline tree with the v12 STOP results/record/errata, harness
README, and tasks pointer; `git diff 5ee42ee a12daec -- engine/` is empty. `main` `8dc5057`
is a different merge and does not contain `a12daec`.

## 2. The four v15.1 corrections

| # | v15 item | v15.1 correction |
|---|---|---|
| 1 | K_i forced/joint arithmetic: v15 added the 0.10 floor to the forced stopping terms and inflated the joint boundary | `max(0.10, 0.033008/0.043945) = 0.10`; forced assertion is `|kin|<=0.10` (or forced kin ≤0.10); joint fixture K_i=0.10, pass kin=0.110 + sep=0.080 = 0.190 ≤ K_i+0.10=0.20, fail kin=0.150 + sep=0.090 = 0.240 > 0.20. The v0y=2.2, A2, and H fixtures keep their max-form values (0.378125, 0.16161, 0.35). |
| 2 | `carrier_y_residual_m` and `prediction_clipped` pairing undefined | `carrier_y_residual_m = sep_push_y_i - carrier_y_net_m` (total separation component minus net applied S1 correction; record signed and absolute). Every `prediction_clipped` event pairs with `pair_id` and either `clip_remainder_projected_m`/`absorbed_y` or `pair_infeasible`; unpaired ⇒ STOP. |
| 3 | v12 header-pointer could rewrite v12 bytes | **Do not modify the v12 prereg bytes.** The v15.1 pointer goes into `notes/s7b0b-stopped.md` and `tasks.md`; the v12 annotated hash `84c00380…` is preserved. A v13 header pointer may point to v15.1; no v12 gate text rewritten. |
| 4 | Stage hash lists incomplete; pilot heading/phasing wording | Design freeze adds `FRESHNESS_V15_SHA256`, `SCAN_SCRIPT_SHA256`, `DEFINITION_PATHS_SHA256`, `NEGATIVE_CONTROLS_SHA256`; probe freeze adds `MANIFEST_SHA256`, `RUNTIME_BUDGET_SHA256`, `DEFAULT_BUILD_STREAM_SHA256` (plus `PATH_IDENTITY_SHA256`). §9 is canonical; stage cells are summaries. Pilot heading is “Pilot arms (A″/C″ gated; A1/A2/A3-alone report-only; B″ negative control)”; the joint G3/G8 sentence says “at selection”; §14.2 uses the explicit both-freeze/selection order sentence. |

No other v15 content changed. There is no mechanism, candidate, gate-structure, seed-window, or
threshold change in v15.1.

## 3. What is retained from v15

- The 15 v14-review corrections are resolved in v15 and unchanged here: S1 remainder
  sign/direction and net-applied aggregate; three distinct G8.4 fields; 94 % as the
  no-separation counterfactual (additive direct separation 28.2 %); A3/A3-alone merge; G3 band
  4.203125 with align report-only and C″ re-measure; K_i offset+heading/x-speed+A_BRAKE with
  the v0y=2.2/A2/H fixtures; forced disturbance 0.65–0.75; pilot STOP scope; design/probe
  freeze split; freshness whitelist incl. v12 line 326 and `.scratch/notes` source ranges;
  outcome matrix; S6/6.29 split; `PATH_IDENTITY_SHA256`; extension selection-only; timebox
  formula; threshold minimum 0.020.
- `a777521` default behavior; `5ee42ee`/`a12daec` S7b-0a engine; 22 identity tests; zero-RNG;
  `--lib` probe; raw/CSV evidence; tree/manifest hashes.
- v12 STOP hashes/reasons/provenance; v12 per-seed floors; v12 frozen physics and gates 1–7/9;
  v12 S7b-0a identity; v12 STOP does not prove mechanism infeasibility.
- Process lens PASS carries; only gate and mechanism need to confirm the four items above
  (specifically K_i/forced/joint and `carrier_y_residual_m`/`prediction_clipped` pairing).

## 4. Invalidated / retained

**Invalidated:** v15 K_i forced/joint arithmetic (floor-added stopping terms and inflated joint boundary),
undefined `carrier_y_residual_m`, unpaired `prediction_clipped`, v12-byte-rewriting header
pointer, incomplete stage hash lists, and the loose pilot heading/phasing wording. No v15
mechanism/gate structure is invalidated.

**Retained:** v15 design, mechanism, gates, windows, floors, outcome matrix, power/threshold
wording, and all v15 hash names (V15_* retained for the v15 review line; v15.1 is the document
version). v12 STOP provenance remains authoritative for the STOP history.

## 5. Confirmation requested (two lenses)

- **Gate lens:** confirm the K_i arithmetic and fixtures — forced vy0=0.65/0.75 K=0.10/0.10,
  forced assertion `|kin|<=0.10`, joint K=0.10 with pass 0.110+0.080=0.190≤0.20 and fail
  0.150+0.090=0.240>0.20; v0y=2.2/A2/H fixtures unchanged.
- **Mechanism lens:** confirm `carrier_y_residual_m = sep_push_y_i - carrier_y_net_m` and the
  mandatory pairing of every `prediction_clipped` with `pair_id` + projected
  remainder/absorption or `pair_infeasible`.

Process is PASS; no process re-review is requested.

## 6. Verification performed for this changelog (read-only)

- Recomputed the forced/joint arithmetic:
  `0.65²/(2*6.4)=0.033008`, `0.75²/(2*6.4)=0.043945`, both `max(0.10,·)=0.10`;
  `0.110+0.080=0.190≤0.20`; `0.150+0.090=0.240>0.20`.
- Checked the v0y=2.2/A2/H fixtures are unchanged: `2.2²/(2*6.4)=0.378125`;
  `2.2²/(2*6.5)=0.372308` (offset 0.1 ⇒ 0.478125/0.472308); A2 heading 0.5@3
  `K_i≈0.16161`; H fixture `u0=5,θ=0.5 ⇒ K=0.35`.
- Checked `git diff 5ee42ee a12daec -- engine/` is empty; hook lines on `a12daec` are
  9451/11795/32484/32491.
- No repo edit, no cargo test, no seed run. Deliverables are
  `/tmp/s7b-prereg-v15.1.md` and this changelog. No v15.1 seed has run; v15.1 is not frozen.
