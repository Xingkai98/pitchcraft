# S7b-0b initial-freeze record (detached manifest hash)

- Date: 2026-12-14.
- `PROBE_COMMIT` = `eaa34742294101c54951604f5c5552eaf18f8e55`
  (S7b-0a + S7b-0b code/harness/analyzer/gates/seed-list; clean tree).
- `PROBE_TREE_SHA256` = `bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20`
  (162 files; excludes `MANIFEST.md`).
- `MANIFEST_SHA256` = `c096356cd0aa5b8c2b462d9a63d8f94d6c8b7b2e22448ef01991fd8dd691126b`
  (`notes/probes/s7b0-v12/MANIFEST.md`, detached; not inside PROBE_TREE).
- `FREEZE_COMMIT` = the commit containing this record and `MANIFEST.md`.
- Freshness controls file sha256:
  `5b6caf272165a794aea5adbc8cf058dd4431c573c278bfcfe4c2418a56482270`.
- Re-verify: `python3 notes/probes/s7b0-v12/run/probe_tree_hash.py --root . --commit eaa3474…`
  must print `bc2f1eadd8c9ef840147a0fa137e4b180a8b98627da4795677de4219876d2d20`;
  `sha256sum notes/probes/s7b0-v12/MANIFEST.md` must print the value above.
- No calibration/selection/terminal seed has run at freeze time.
