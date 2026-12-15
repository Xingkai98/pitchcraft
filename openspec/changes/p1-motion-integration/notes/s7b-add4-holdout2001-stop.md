# S7b-protocol addendum 4 — Stage-2 holdout 2001–2600 hard-gate STOP (in-repo)

Date: 2026-12-15. Status: **STOP** under addendum 4 §5.2 (“Any hard-gate failure is STOP”).
Fallback is **not delivered**; this record authorizes no test/threshold/seed/window/waiver
change and returns the failure for an owner decision.

## Failure

Final code commit: `fce3de8` (addendum-4 heading-anchor + NB cleanups + re-anchor).
Command (release final tree, full 600 seeds):

```
fm_engine-97d5cd87ee4a2cc3 --exact tests::s4_1r_stage2_base_red_holdout_2001_2600 --nocapture
```

Log: `/tmp/s7b-logs/final_holdout2001.log` (本仓内不可自证; SHA-256 in `s7b-verification.md`
§10). Result: **FAILED 0 passed / 1 failed**, finished 4386.80s.

Summary printed by the official-layout window runner:

```
[s4.1R-stage2 official 2001-2600 SUMMARY] predictive_triggers=3 predictive_accepted=0
predictive_failed=0 min_margin_m=0.1086 min_margin_seed=2244 accepted_seeds=[]
base_red=[2047, 2236]
```

- Global safety gates (0/600 `proj=0`/`sep_inf=0`, `min > -1e-9`) and base-red
  `[2047, 2236]` greenness passed; the test panicked at the pre-registered Stage-2 efficacy
  assertion `s.predictive_accepted > 0` (`engine/src/lib.rs:33380`).
- Predictions were only deferred next-window risks: seed 2020 (`first_t=4303.0`, state4,
  pair(1,5), margin −0.0284m, `deferred_next_window=1`), seed 2365 (`first_t=4398.5`,
  state4, pair(1,5), margin −0.2377m, deferred), seed 2519 (`first_t=4122.5`, state4,
  pair(1,5), margin −0.0076m, deferred). `accepted_seeds=[]`.
- Pre-heading-fix accepted seeds 2014/2301/2417 are not accepted under the addendum-4 stream
  (e.g., 2014 post-fix has triggers=0). The heading anchor stream re-anchor lost the
  Stage-2 holdout acceptance; production behavior is otherwise safety-clean.

## Required disposition

Addendum 4 §5.2 states any hard-gate failure is STOP. No threshold, seed, window, test,
waiver, golden, or mechanism change is authorized by this record. S7b-protocol-only
fallback remains not delivered; return to the owner/coordinator for a ruling. A fresh
independent review cannot ACCEPT while this STOP stands.
