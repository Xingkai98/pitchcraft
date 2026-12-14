r2 process closure: ACCEPT

## Read-only verification performed

- `/tmp/s7b-prereg-v16.1-r2.md`: 1850 lines, sha256 `0154d6db52818c99e7cf9ffb2d6472246e05189ec28c0f4a9e26368b30c25a14`; `/tmp/s7b-prereg-v16.1-freeze-errata-r2.md`: 151 lines, sha256 `87c1a6fa240ad6b1c632ccc5126790e0825169995f9640c6d435722c57392da0`.
- `/tmp/s7b-prereg-v16.1-freeze-errata.md` remains `89d84b6d…b598`; `/tmp/s7b-v16.1-response-matrix.md` is 117 lines, sha256 `61f95f12…eac`, matching r2 §0.2. The r1 confirmation-review files and hashes in r2 §0.1 match.
- Repo `/root/code/pitchcraft` stayed at HEAD `684bc76`, tree `2b8623ec…`, `git status --porcelain` empty; no repo edit/build/seed. v15.1/v12 frozen hashes and line counts remain unchanged.

## Blockers from the r1 process review are closed

1. **NF2 v12 historical whitelist — CLOSED.** r2 §6.2 L1239–1273 adds the whole v12 prefix (`MANIFEST.md`, `RESULTS_RECORD.md`, `base-identity-reproduction.md`, `CALIBRATION_STOP_ERRATA.md`, `run/*`, `harness/*`, `results/*`) to `HISTORICAL_CONSUMED`/`DEFINITION_PATHS_V16`, plus the v15.1 probe-freeze/sign-off docs. I independently verified:
   - v12 `RESULTS_TREE_SHA256=da2fc37b59b8837f9293c50d26e685f1962272d49692f6da35bccef14a4ca491` over 249 files at `684bc76` (exact recomputation);
   - v12 `PROBE_TREE_SHA256=bc2f1ead…2d20` over 162 files at `PROBE_COMMIT=eaa3474` (exact recomputation);
   - v12 `MANIFEST.md` `c096356c…126b` and `RESULTS_RECORD.md` `1e50d470…09c89`; v15.1 probe-freeze/sign-off `decd49eb…b19c`/`97e9dc41…1328`;
   - 82 files with explicit `"seed": 720x` fields and 248 files with 7201–7220 tokens under `results/`; the class states 7201–7220 is consumed, retains 0 fresh uses in 6801–7500, and treats a new/unlisted/changed-hash file as `USE`.
   - Cross-references also present at §7.1 L1316, §9 L1457–1474, §13 L1643–1645, §14.1 L1687–1695.

2. **Forced-control schedule — CLOSED.** r2 now consistently specifies six forced levels **once per pilot** after the three seeds: r2 §4.5 L927, §5.1 L1052/L1058–1063, §6.1 L1194, §6.3 L1290, §7.1 L1318, §7.2 L1364–1369, §8 L1398. `raw_files==21` (7 arms × 3 seeds), `forced_levels_collected==6`, `T_forced` measured once; the per-seed alternative (18 levels, `423c+3*T_forced+T_base`) is explicitly not chosen. No residual “for each” seed wording.

3. **Errata/matrix hash pinning — CLOSED.** r2 pins `ERRATA_V16_SHA256=89d84b6d…b598`, `ERRATA_R2_V16_SHA256` (design-freeze packet record; current errata bytes `87c1a6fa…92da0`), and `RESPONSE_MATRIX_V16_SHA256=61f95f12…7eac` at §0.2 L67–73, §7.1 L1316, §9 L1460–1462, §14.1 L1674–1676, and §14.2 L1711. The response-matrix file hash matches; the r2 errata self-hash limitation is handled by the declared packet record.

## Frozen-byte / threshold / freeze-prep checks

- **No v15.1/v12 frozen byte changed.** Repo is clean at `684bc76`; all v15.1/v12 hashes remain as in r1; r2 only adds v12 historical references.
- **No carried physical-threshold value changed.** `0.30/0.25/0.10/0.80/2.2/2.14/0.90/1.052/3·SE` and L1 bands are untouched; `0.60`, `0.80`, `0.10`, and `0.165` retain their values. The r2 change is the documented G8.5 gate-operator withdrawal: the r1 no-S1 reference and relative `max_abs_y<=max_abs_y_no_s1+0.165` STOP are removed; `0.165` is report-only; hard `0.60` remains on the actual and carrier-only reference; G8.4 carrier/total/joint layers remain hard, with total `0.80` already a pilot STOP in r1. This is a gate-definition/instrumentation change responding to the r1 mechanism-review isolation failure, not a carried physical-threshold value change; it is reflected in the owner text and the three fresh design-freeze opinions remain a pre-declared gate.
- **Owner/tasks/power remain freeze-prep.** r2 §14.1 item 1 requires three fresh r2 freeze-readiness opinions; item 2 hashes all artifacts; item 3 leaves tasks 6.39/6.40 unchecked (still absent at `684bc76`); item 4 requires the signed owner artifact (unsigned/default ⇒ S7b STOPPED); item 5 keeps freshness scans as design-freeze actions. §14.4 item 5 retains 200 seeds/3·SE, ≈50% power, 3.84·SE MDE80, family-wise 0.024 as the v12 bootstrap value, 0.01475 diagnostic only, never non-inferiority, no 600 fallback.
- **Design is freeze-ready from the process/scope lens.** The r2 errata §5 reports no design-side open items; r2 §14.1/§14.5 classify the remaining opinions, owner signature, tasks, and scans as pre-declared freeze-prep gates. No new process blocker remains.

## Minor non-blocking notes

- The consolidated historical-hash list at r2 §9 L1471–1474 includes the v12 results-tree, manifest, and results-record hashes but not `V12_PROBE_TREE_SHA256`; the 162-file `bc2f1ead…` hash is cited in §0.1, §6.2, and §13 and is correct. Adding it to §9 would be a consistency nicety, not a whitelist defect.
- The r2 errata’s own hash is necessarily recorded in the design-freeze packet/delivery message rather than its bytes; the r2 text declares this.

The r1 NF2 v12 whitelist, forced-wording, and hash-pinning findings are closed, no carried physical threshold or v15.1/v12 frozen byte changed, and owner/tasks/power remain correctly designated freeze-prep. ACCEPT for design freeze, subject to the already-declared three fresh opinions, owner signature, tasks entries, and freshness scans.
