# S7b v16.1 design-freeze record (2026-12-14)

- **V16_FREEZE_COMMIT** = `371ea989c0b01445b086bfbdb08348685daf3a04` (`371ea98`),
  branch `p1-c1a/2026-12-05`. This is the docs/scans commit containing the canonical
  v16.1 packet; it is recorded here because the freeze signoff could not contain its own
  commit hash.
- **Freeze-packet review verdict: ACCEPT** (coordinator delivery message, 2026-12-14).
  The read-only review ran against commit `371ea98`. The available review artifacts are the
  prompt `FREEZE_PACKET_REVIEW_PROMPT_SHA256=60fa975f8c256f823ebbb444b7162a8925c71b2db970aca3d6df9ae94c1dc37e`
  and the reviewer's read-only scan outputs:
  `FREEZE_PACKET_REVIEW_FRESHNESS_SCAN_SHA256=c7674e4526eb24839b43e641564cf93e7d3fe5f807e6d6c301e958a3a4efb26c`
  (`FRESHNESS_OK=true`, `HITS_USE=0`, `HISTORICAL_VERIFY_OK=true`) and
  `FREEZE_PACKET_REVIEW_INDEPENDENT_SCAN_SHA256=9db876ed83e6fb3dcd12ae8f72bfdf757152df6015752aeec3cdadba216074c0`
  (`INDEPENDENT_OK=true`). No standalone verdict file was delivered; the verdict is the
  coordinator's ACCEPT message above. These are external review artifacts [P2], cited by hash.

## Canonical packet hashes at `371ea98`

| variable | canonical path | sha256 |
|---|---|---|
| `PREREG_V16_1_SHA256` | `notes/s7b-prereg-v16.1-r2.md` | `23a2dcdac29abe6cabf699770941ba5a23cd18388dd03492391c66235e40e886` |
| `CHANGELOG_V16_1_SHA256` | `notes/s7b-prereg-v16.1-changelog.md` | `e4c26b0bb04e6cc3c811ee232eb850bf71f56747fa3d2d37f9dd79b429573a0b` |
| `ERRATA_V16_SHA256` (r1) | `notes/s7b-prereg-v16.1-freeze-errata.md` | `b31d8dd1c01e67b709c442c4cf5b87c782476060a9a30fe237557afc814f31c9` |
| `ERRATA_R2_V16_SHA256` | `notes/s7b-prereg-v16.1-freeze-errata-r2.md` | `f169d9f5a09820bf25eaff1edab41966598d71e7cde9693a4f0f755e95fcf99d` |
| `RESPONSE_MATRIX_V16_SHA256` | `notes/s7b-v16.1-response-matrix.md` | `ed754952a7591335aa84316b4249b98926faab097ab2a841364c07ec86e69fc8` |
| `OPINIONS_V16_SHA256` | `notes/probes/s7b0-v16/opinions/MANIFEST.sha256` | `19c5cc925baa59f953aebe14867e6a41a6488c104af72a5c915fdf2d3f702d68` |
| `OWNER_SCOPE_FALLBACK_V16_SHA256` | `notes/s7b-v16-owner-scope-fallback.md` | `245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f` |
| `SIGNOFF_V16_SHA256` | `notes/s7b-prereg-v16.1-signoff.md` | `0f541c3fd72c913bb84df8f65e6bb820dbbda32945e277323118a395ec5a0ad1` |
| `FRESHNESS_V16_SHA256` | `notes/probes/s7b0-v16/run/FRESHNESS_SCAN.txt` | `67ddae50c02bdaf168f35d4e58c01b1017e9ad4d1972166b847faf2c4c32e551` |
| `INDEPENDENT_SCAN_V16_SHA256` | `notes/probes/s7b0-v16/run/INDEPENDENT_SCAN.txt` | `9db876ed83e6fb3dcd12ae8f72bfdf757152df6015752aeec3cdadba216074c0` |
| `SCAN_SCRIPT_V16_SHA256` | `notes/probes/s7b0-v16/run/seed_context_scan.py` | `f6f68b2cd28298ab5528efe899071e4d9763795d634509a15b445c4af26fdcd7` |
| `DEFINITION_PATHS_V16_SHA256` | `notes/probes/s7b0-v16/run/DEFINITION_PATHS.json` | `8b76973acb83262397662e94effca390786460db9ce9919576a1760827c0c78e` |
| `HISTORICAL_CONSUMED_V16_SHA256` | `notes/probes/s7b0-v16/run/HISTORICAL_CONSUMED.json` | `d5dcd839df90b3e046e02e0c25cabbc042eb6df8df114d874442f4160b5ca914` |
| `NEGATIVE_CONTROLS_V16_SHA256` | `notes/probes/s7b0-v16/run/NEGATIVE_CONTROLS.json` | `0d1e3a11d5380a674153b0be698bef086cb3da6278e1491fd7a5fab5d7add0f5` |
| baseline (extra) | `notes/s7b-prereg-v16.1.md` | `c66aa9f456b8b7f9fb7766f6b7ad19e0d24441ae746e08eeb90c5cbb07302ee6` |
| r1 prereg (extra) | `notes/s7b-prereg-v16.1-r1.md` | `5ffb9858c0b57b5199233ff45a08ec1c60cfaa52e2a3a1993faddde41800d8d0` |
| independent script (extra) | `notes/probes/s7b0-v16/run/independent_scan.sh` | `f8baab3f9393ace5521d441e7ecd26b8b39b100e24c16cc19c54de2af8a8157c` |
| controls (extra) | `notes/probes/s7b0-v16/run/CONTROLS.json` | `b919c666d80d7a5424259c6c1289bd48f4cae0d825ee1b67becc4a9019bae590` |
| tasks at freeze (extra) | `openspec/changes/p1-motion-integration/tasks.md` @ `371ea98` | `89a00b2cfb5974cd946705420b24cdda4be5a1b4d193282dd2cc2c6de16f53ab` |

The pre-normalization `/tmp` before hashes and the before→after map are in
`notes/s7b-prereg-v16.1-freeze-errata-r2.md` §7. `SIGNOFF_V16_SHA256` is recorded in the
`371ea98` commit message; the freeze record's own hash is recorded in the follow-up commit
message/delivery (a file cannot contain its own stable hash).

## Post-freeze owner addendum

The signed owner addendum `notes/s7b-v16-owner-scope-addendum.md` records that the signed owner
artifact authorized the r1 G8.5 no-S1 relative gate, that r2 withdrew that relative STOP in
favor of hard `max_abs_y<=0.60` on the actual and carrier-only reference plus hard G8.4
carrier/total layers, and that this is within the same one-iteration scope with no physical
threshold or mechanism change and with the owner-delegated authorization remaining in force.

- `OWNER_SCOPE_ADDENDUM_V16_SHA256` = `9d21994a2284ae255f8a44e1bda8420f9c630bcdcf9fb35130096d6a228de705`
- `OWNER_SCOPE_COMBINED_V16_SHA256` = `1b5fa1e1ddf3c1497d79efac326f8f21b4c108023cc02552d4184e1cea358d51`
  (sorted `relative_path \0 sha256(file) \n` over `s7b-v16-owner-scope-fallback.md` and
  `s7b-v16-owner-scope-addendum.md`)
- `OWNER_SCOPE_FALLBACK_V16_SHA256` remains `245eb8065f8056fd6eb48560524d6f49e94fea21fb6d8b05be66bbd53585c29f`.

## Post-freeze r2 closure archive

The three r2 closure confirmations are archived byte-identically under
`notes/probes/s7b0-v16/opinions/` as `r2-closure-{mechanism,probe,process}.md`; their hashes
are also in `MANIFEST_R2.sha256`.

- `r2-closure-mechanism.md` = `b8b61979c76e5bad00cf834ec9323c02030f5e45c5893b58245e6ac57df14b79` (ACCEPT)
- `r2-closure-probe.md` = `de28fb7abc85d61d3f5d7d35d6eba182fdab3a3709b1879e19bdb48caad64142` (ACCEPT)
- `r2-closure-process.md` = `7110d4cbb81ff77d087383a28a2c162c2b7f98876dadabf83ef8b5e6b465f41b` (ACCEPT)
- `OPINIONS_R2_SHA256` = `e1e046c1ace5067c89d7f9a0855fc7b37394284298a7c6bc99e0d9d9622fcded`
  (sha256 of the sorted `relative_path \0 sha256(file) \n` manifest `MANIFEST_R2.sha256`)
- `OPINIONS_V16_SHA256` is unchanged at `19c5cc925baa59f953aebe14867e6a41a6488c104af72a5c915fdf2d3f702d68`
  (the original six-file `MANIFEST.sha256` is not modified).

## Canonicalization notes (no gate effect)

1. The r1 errata was path-normalized for the canonical repo copy: its `/tmp` before hash
   `89d84b6d9c8b2ddf2cde6b5724b33dd26d0230e2a0137c094a8ddd9a29bdb598` differs from the
   canonical `ERRATA_V16_SHA256=b31d8dd1c01e67b709c442c4cf5b87c782476060a9a30fe237557afc814f31c9`
   because only repo-relative paths and a provenance note changed. No threshold, mechanism, or
   gate text changed; the before/after map is in errata r2 §7.
2. Errata r2's line-number pointers refer to the pre-normalization `/tmp` r2 (1850 lines).
   The canonical r2 is 1878 lines after path normalization and the non-gate §3.5/§4.1/§14.4
   notes. This is line-number drift only; no gate effect. The canonical content is the r2
   design plus the recorded non-gate errata.
3. The follow-up commit adds this record, the owner addendum, and the r2 closure archive, and
   updates tasks 6.39. It is post-freeze documentation, not a new design freeze: the canonical
   packet hashes above are the `371ea98` freeze values, and the design-freeze freshness scan
   remains authoritative for that commit. No seed has run; probe freeze/calibration remain
   locked; 6.38/6.39/6.40 remain unchecked.
