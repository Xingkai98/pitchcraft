#!/usr/bin/env bash
# S7b-0c stage runner (v15.1 §7/§9). Refuses undeclared/incorrect stage,
# candidate, seed window/count, dirty tree, or probe commit/tree mismatch.
# No stage seed is run by this script unless explicitly invoked after freeze.
set -euo pipefail

RUN_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(git -C "$RUN_DIR" rev-parse --show-toplevel)"
STAGE="${1:?usage: run_stage.sh <pilot|calibration|selection|extension|terminal> [candidate]}"
CAND="${2:-A_prime}"

case "$STAGE" in
  pilot)       TEST=s7b0c_pilot_6881_6883;        LO=6881; HI=6883; COUNT=3;   CANDS="A_prime C_prime B_prime A1 A2 A3_alone" ;;
  calibration) TEST=s7b0c_calibration_6801_6840_6880; LO=6801; HI=6880; COUNT=41; CANDS="A_prime C_prime" ;;
  selection)   TEST=s7b0c_selection_6901_6940;    LO=6901; HI=6940; COUNT=40;  CANDS="A_prime C_prime B_prime" ;;
  extension)   TEST=s7b0c_extension_6941_6980;    LO=6941; HI=6980; COUNT=40;  CANDS="A_prime C_prime B_prime" ;;
  terminal)    TEST=s7b0c_terminal_7001_7200;     LO=7001; HI=7200; COUNT=200; CANDS="A_prime C_prime" ;;
  *) echo "unknown stage $STAGE" >&2; exit 2 ;;
esac

case " $CANDS " in
  *" $CAND "*) : ;;
  *) echo "candidate $CAND is not allowed in stage $STAGE (allowed: $CANDS)" >&2; exit 2 ;;
esac

FREEZE="$RUN_DIR/FREEZE.json"
[ -f "$FREEZE" ] || { echo "FREEZE.json missing" >&2; exit 2; }
read -r PROBE_COMMIT PROBE_TREE MANIFEST < <(python3 -I - "$FREEZE" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
print(d["probe_commit"], d["probe_tree"], d["manifest"])
PY
)
[ -n "$PROBE_COMMIT" ] && [ -n "$PROBE_TREE" ] && [ -n "$MANIFEST" ] \
  || { echo "FREEZE.json incomplete" >&2; exit 2; }

HEAD_SHA="$(git -C "$ROOT" rev-parse HEAD)"
if [ "$HEAD_SHA" != "$PROBE_COMMIT" ]; then
  # Only the freeze-record commit (manifest/FREEZE.json/errata) may sit on top of
  # PROBE_COMMIT; any code or probe change is a new version (no probe-only rerun).
  CHANGED="$(git -C "$ROOT" diff --name-only "$PROBE_COMMIT..$HEAD_SHA")"
  ALLOWED="openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/MANIFEST.md
openspec/changes/p1-motion-integration/notes/probes/s7b0-v15/run/FREEZE.json
openspec/changes/p1-motion-integration/notes/s7b0c-probe-freeze.md
openspec/changes/p1-motion-integration/notes/s7b-prereg-v15.1-freeze-errata.md"
  while IFS= read -r f; do
    [ -z "$f" ] && continue
    printf '%s\n' "$ALLOWED" | grep -qxF "$f" \
      || { echo "HEAD $HEAD_SHA differs from PROBE_COMMIT $PROBE_COMMIT at $f" >&2; exit 3; }
  done <<< "$CHANGED"
fi
[ -z "$(git -C "$ROOT" status --porcelain)" ] \
  || { echo "working tree is dirty; freeze requires a clean tree" >&2; exit 3; }
TREE_NOW="$(python3 -I "$RUN_DIR/probe_tree_hash.py" --root "$ROOT" --commit "$HEAD_SHA" | sed -n 's/^PROBE_TREE_SHA256=//p')"
[ "$TREE_NOW" = "$PROBE_TREE" ] \
  || { echo "PROBE_TREE mismatch now=$TREE_NOW freeze=$PROBE_TREE" >&2; exit 3; }

# Validate the frozen seed list/window/candidate counts for this stage.
python3 -I - "$RUN_DIR/seed_lists.json" "$STAGE" "$CAND" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
stage, cand = sys.argv[2], sys.argv[3]
windows = d["windows"]
if stage == "calibration":
    seeds = list(windows["calibration_main"]["seeds"]) + list(windows["calibration_sentinel"]["seeds"])
    allowed = windows["calibration_main"].get("candidates", ["A_prime", "C_prime"])
elif stage == "terminal":
    seeds = list(windows["terminal"]["seeds"])
    allowed = ["A_prime", "C_prime"]
elif stage == "pilot":
    seeds = list(windows["pilot"]["seeds"])
    allowed = ["A_prime", "C_prime", "B_prime", "A1", "A2", "A3_alone"]
else:
    seeds = list(windows[stage]["seeds"])
    allowed = windows[stage].get("candidates", ["A_prime", "C_prime", "B_prime"])
if cand not in allowed:
    raise SystemExit(f"candidate {cand} not allowed by seed_lists.json for {stage}: {allowed}")
if len(seeds) != len(set(seeds)):
    raise SystemExit(f"duplicate seeds in frozen {stage} window")
if stage == "pilot" and seeds != [6881, 6882, 6883]:
    raise SystemExit("pilot window mismatch")
print(f"SEED_WINDOW_OK stage={stage} seeds={seeds[0]}-{seeds[-1]} count={len(seeds)}")
PY

export S7B0C_STAGE="$STAGE"
export S7B0C_CANDIDATE="$CAND"
export S7B0C_PROBE_COMMIT="$PROBE_COMMIT"
export S7B0C_PROBE_TREE="$PROBE_TREE"
export S7B0C_MANIFEST="$MANIFEST"
export PATH="$HOME/.cargo/bin:$PATH"

RESULT_DIR="$RUN_DIR/results/$STAGE-$CAND"
LOG="$RESULT_DIR/run.log"
mkdir -p "$RESULT_DIR"
{
  echo "S7B0C_STAGE=$STAGE candidate=$CAND test=$TEST window=$LO-$HI count=$COUNT"
  echo "PROBE_COMMIT=$PROBE_COMMIT PROBE_TREE=$PROBE_TREE MANIFEST=$MANIFEST"
} | tee "$LOG"

set +e
(cd "$ROOT/engine" && cargo test --release --lib "$TEST" -- --ignored --nocapture) 2>&1 | tee -a "$LOG"
STATUS=${PIPESTATUS[0]}
set -e
[ "$STATUS" -eq 0 ] || { echo "stage test failed (status $STATUS); not masked by tee" >&2; exit "$STATUS"; }

python3 -I "$RUN_DIR/build_raw.py" --log "$LOG" --out "$RESULT_DIR"
python3 -I "$RUN_DIR/analyze_s7b0c.py" --root "$RESULT_DIR"
