#!/usr/bin/env bash
# S7b-0c v16.1 stage runner (prereg r2 §5.2/§7).
#
# No stage seed is run unless this script is explicitly invoked after the v16.1
# probe freeze. It refuses undeclared stages/candidates, a dirty tree, an
# un-frozen probe, and any S7B0C_TEST_INJECT_* environment variable
# (analysis_status=refused_env).
#
# Cargo failure is never masked: raw is captured, build_raw/analyze run, the
# failure is preserved, and gate evaluation is forbidden (analysis_status=
# cargo_failed even when the analysis succeeds).
set -euo pipefail

RUN_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(git -C "$RUN_DIR" rev-parse --show-toplevel)"
STAGE="${1:?usage: run_stage_v16.sh <pilot|calibration|selection|extension|terminal> [candidate]}"
CAND="${2:-ALL}"

case "$STAGE" in
  pilot)
    TEST=s7b0c_v16_pilot_6841_6843; LO=6841; HI=6843; COUNT=3; RAW_EXPECT=21; FORCED_EXPECT=6; CANDS="ALL" ;;
  calibration)
    TEST=s7b0c_v16_calibration_6801_6840_6880; LO=6801; HI=6880; COUNT=41; RAW_EXPECT=82; FORCED_EXPECT=0; CANDS="ALL" ;;
  selection)
    TEST=s7b0c_v16_selection_6901_6940; LO=6901; HI=6940; COUNT=40; RAW_EXPECT=120; FORCED_EXPECT=0; CANDS="ALL" ;;
  extension)
    TEST=s7b0c_v16_extension_6941_6980; LO=6901; HI=6980; COUNT=80; RAW_EXPECT=240; FORCED_EXPECT=0; CANDS="ALL" ;;
  terminal)
    TEST=s7b0c_v16_terminal_7001_7200; LO=7001; HI=7200; COUNT=200; RAW_EXPECT=200; FORCED_EXPECT=0; CANDS="A16 C16" ;;
  *)
    echo "unknown stage $STAGE" >&2; exit 2 ;;
esac

case " $CANDS " in
  *" $CAND "*) : ;;
  *) echo "candidate $CAND is not allowed in stage $STAGE (allowed: $CANDS)" >&2; exit 2 ;;
esac

RESULTS_ROOT="$ROOT/openspec/changes/p1-motion-integration/notes/probes/s7b0-v16-results"
RESULT_DIR="$RESULTS_ROOT/$STAGE-$CAND"
LOG="$RESULT_DIR/run.log"
STATUS="$RESULT_DIR/status.json"
mkdir -p "$RESULT_DIR"

status_refused_env() {
  python3 -I - "$STATUS" "$1" <<'PY'
import json, sys
status, key = sys.argv[1], sys.argv[2]
doc = {
    "analysis_status": "refused_env",
    "failure_preserved": False,
    "gate_allowed": False,
    "exit": 2,
    "refused_env_var": key,
}
json.dump(doc, open(status, "w", encoding="utf-8"), indent=2, sort_keys=True)
print(f"REFUSED_ENV {key}")
PY
}

for v in $(env | awk -F= '/^S7B0C_TEST_INJECT_/ {print $1}'); do
  status_refused_env "$v"
  echo "refusing stage: $v is set (S7B0C_TEST_INJECT_* must be cleared)" >&2
  exit 2
done
# Defensive: clear any injected test env before invoking cargo.
unset S7B0C_TEST_INJECT_A16_FAIL 2>/dev/null || true

FREEZE="$RUN_DIR/FREEZE_V16.json"
[ -f "$FREEZE" ] \
  || { echo "FREEZE_V16.json missing: probe freeze is not signed; refusing stage seeds." >&2; exit 3; }
read -r PROBE_COMMIT PROBE_TREE MANIFEST < <(python3 -I - "$FREEZE" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
print(d["probe_commit"], d["probe_tree"], d["manifest"])
PY
)
[ -n "$PROBE_COMMIT" ] && [ -n "$PROBE_TREE" ] && [ -n "$MANIFEST" ] \
  || { echo "FREEZE_V16.json incomplete" >&2; exit 2; }
HEAD_SHA="$(git -C "$ROOT" rev-parse HEAD)"
# Stage runs happen at the signed freeze-record commit: exactly one commit after
# PROBE_COMMIT containing only the detached manifest, FREEZE_V16.json, the
# freeze signoff, and the probe-freeze freshness packet. Any later commit or any
# other changed path is a new version.
[ "$(git -C "$ROOT" rev-list --count "$PROBE_COMMIT..$HEAD_SHA")" = "1" ] \
  || { echo "HEAD $HEAD_SHA is not the single freeze-record commit after PROBE_COMMIT $PROBE_COMMIT" >&2; exit 3; }
CHANGED="$(git -C "$ROOT" diff --name-only "$PROBE_COMMIT..$HEAD_SHA" | sort)"
ALLOWED="$(printf '%s\n' \
  "openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/MANIFEST_V16.md" \
  "openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/run/FREEZE_V16.json" \
  "openspec/changes/p1-motion-integration/notes/s7b-probe-v16-freeze-signoff.md" \
  "openspec/changes/p1-motion-integration/notes/probes/s7b0-v16-freeze/DEFINITION_PATHS_V16.json" \
  "openspec/changes/p1-motion-integration/notes/probes/s7b0-v16-freeze/FRESHNESS_SCAN.txt" \
  "openspec/changes/p1-motion-integration/notes/probes/s7b0-v16-freeze/INDEPENDENT_SCAN.txt" | sort)"
[ "$CHANGED" = "$ALLOWED" ] \
  || { echo "freeze-record commit changed unexpected paths: $CHANGED" >&2; exit 3; }

# No-unfrozen-probe-code guard: the probe tree recomputed at HEAD must equal the
# frozen PROBE_TREE; the freeze commit may only add the detached records above.
TREE_NOW="$(python3 -I "$RUN_DIR/probe_tree_hash_v16.py" --root "$ROOT" --commit "$HEAD_SHA" | sed -n 's/^PROBE_TREE_SHA256=//p')"
[ "$TREE_NOW" = "$PROBE_TREE" ] \
  || { echo "PROBE_TREE mismatch now=$TREE_NOW freeze=$PROBE_TREE" >&2; exit 3; }

# Detached-manifest signature boundary: MANIFEST_V16.md hash ==
# FREEZE_V16.json.manifest; FREEZE_V16.json hash == FREEZE_JSON_V16_SHA256 in
# the freeze signoff.
MANIFEST_PATH="$ROOT/openspec/changes/p1-motion-integration/notes/probes/s7b0-v16/MANIFEST_V16.md"
RECORD_PATH="$ROOT/openspec/changes/p1-motion-integration/notes/s7b-probe-v16-freeze-signoff.md"
MANIFEST_SHA_NOW="$(sha256sum "$MANIFEST_PATH" | cut -d' ' -f1)"
[ "$MANIFEST_SHA_NOW" = "$MANIFEST" ] \
  || { echo "MANIFEST_V16.md hash $MANIFEST_SHA_NOW != FREEZE_V16.json manifest $MANIFEST" >&2; exit 3; }
FREEZE_SHA_NOW="$(sha256sum "$FREEZE" | cut -d' ' -f1)"
FREEZE_SHA_RECORD="$(sed -n 's/.*FREEZE_JSON_V16_SHA256.*\([0-9a-f]\{64\}\).*/\1/p' "$RECORD_PATH" | head -1)"
[ -n "$FREEZE_SHA_RECORD" ] && [ "$FREEZE_SHA_NOW" = "$FREEZE_SHA_RECORD" ] \
  || { echo "FREEZE_V16.json hash $FREEZE_SHA_NOW != freeze record $FREEZE_SHA_RECORD" >&2; exit 3; }

# Stage results are by design outside PROBE_TREE_V16 and are the stage output;
# only that results root is ignorable, anything else still refuses.
[ -z "$(git -C "$ROOT" status --porcelain -- . ':(exclude)openspec/changes/p1-motion-integration/notes/probes/s7b0-v16-results')" ] \
  || { echo "working tree is dirty; stage refuses" >&2; exit 3; }

# Frozen seed window/count/collection checks.
python3 -I - "$RUN_DIR/seed_lists_v16.json" "$STAGE" "$CAND" "$COUNT" <<'PY'
import json, sys
path, stage, cand, count = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
d = json.load(open(path, encoding="utf-8"))
windows = d["windows"]
names = {
    "pilot": ["pilot"],
    "calibration": ["calibration_main", "calibration_sentinel"],
    "selection": ["selection"],
    "extension": ["selection", "extension"],
    "terminal": ["terminal"],
}[stage]
seeds = []
for n in names:
    w = windows[n]
    if "seeds" in w:
        seeds.extend(w["seeds"])
    elif "seed_start" in w and "seed_end" in w:
        seeds.extend(range(int(w["seed_start"]), int(w["seed_end"]) + 1))
if len(seeds) != count:
    raise SystemExit(f"seed count {len(seeds)} != frozen {count}")
if len(seeds) != len(set(seeds)):
    raise SystemExit("duplicate seeds in frozen window")
allowed = windows[names[0]].get("candidates", ["ALL"])
if cand not in allowed and cand != "ALL":
    raise SystemExit(f"candidate {cand} not allowed for {stage}: {allowed}")
print(f"SEED_WINDOW_OK stage={stage} count={len(seeds)}")
PY
# `set -e` makes a failed Python seed/candidate check exit here (fail closed).

export S7B0C_V16_STAGE="$STAGE"
export S7B0C_V16_CANDIDATE="$CAND"
export S7B0C_V16_PROBE_COMMIT="$PROBE_COMMIT"
export S7B0C_V16_PROBE_TREE="$PROBE_TREE"
export S7B0C_V16_MANIFEST="$MANIFEST"
export PATH="$HOME/.cargo/bin:$PATH"

{
  echo "S7B0C_V16_STAGE=$STAGE candidate=$CAND test=$TEST window=$LO-$HI count=$COUNT"
  echo "PROBE_COMMIT=$PROBE_COMMIT PROBE_TREE=$PROBE_TREE MANIFEST=$MANIFEST"
} | tee "$LOG"

STAGE_START=$(date +%s)
set +e
(cd "$ROOT/engine" && cargo test --release --lib "$TEST" -- --ignored --nocapture) 2>&1 | tee -a "$LOG"
CARGO_EXIT=${PIPESTATUS[0]}
set -e
STAGE_END=$(date +%s)
RUNTIME_SECONDS=$((STAGE_END - STAGE_START))
T_FORCED_S=$(sed -n 's/^S7B0C_V16_T_FORCED_S //p' "$LOG" | tail -1)
[ -n "$T_FORCED_S" ] || T_FORCED_S="null"

set +e
python3 -I "$RUN_DIR/build_raw_v16.py" --log "$LOG" --out "$RESULT_DIR"
BUILD_EXIT=$?
set -e

RAW_COUNT=0
if [ -d "$RESULT_DIR/raw" ]; then
  RAW_COUNT=$(find "$RESULT_DIR/raw" -name 'seed-*.json' | wc -l | tr -d ' ')
fi
FORCED_COUNT=0
if [ -d "$RESULT_DIR/forced" ]; then
  FORCED_COUNT=$(find "$RESULT_DIR/forced" -name 'level-*.json' | wc -l | tr -d ' ')
fi
ARM_COUNT=0
if [ -d "$RESULT_DIR/raw" ]; then
  ARM_COUNT=$(find "$RESULT_DIR/raw" -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ')
fi

set +e
python3 -I "$RUN_DIR/analyze_s7b0c_v16.py" --root "$RESULT_DIR" >"$RESULT_DIR/analyze.log" 2>&1
ANALYZE_EXIT=$?
set -e

GATE_STOPS=0
GATE_ALLOWED=false
if [ -f "$RESULT_DIR/analysis.json" ]; then
  GATE_STOPS=$(python3 -I - "$RESULT_DIR/analysis.json" <<'PY'
import json, sys
try:
    d = json.load(open(sys.argv[1], encoding="utf-8"))
    print(len(d.get("stop", [])))
except Exception:
    print(0)
PY
)
fi

# Status precedence: ok requires cargo/build/analyze success AND complete raw.
# -B: importing the analyzer here must not write run/__pycache__; otherwise a
# retry in the same worktree would see a dirty tree.
STATUS_LINE=$(python3 -I -B - "$RUN_DIR/analyze_s7b0c_v16.py" "$CARGO_EXIT" "$BUILD_EXIT" "$ANALYZE_EXIT" "$RAW_COUNT" "$GATE_STOPS" "$STAGE" "$RAW_EXPECT" "$FORCED_EXPECT" "$FORCED_COUNT" "$ARM_COUNT" "$RUNTIME_SECONDS" "$T_FORCED_S" <<'PY'
import importlib.util, json, os, sys
path, cargo, build, analyze, raw_count, gate_stops, stage, raw_expect, forced_expect, forced_count, arm_count, runtime_seconds, t_forced = sys.argv[1:]
spec = importlib.util.spec_from_file_location("analyze_s7b0c_v16", path)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
status = m.runner_status(int(cargo), int(build), int(analyze), int(raw_count))
status["gate_stop_count"] = int(gate_stops)
status["raw_count"] = int(raw_count)
status["raw_status"] = "complete" if int(raw_count) == int(raw_expect) else "incomplete"
status["arm_count"] = int(arm_count)
status["forced_count"] = int(forced_count)
status["forced_levels_collected"] = int(forced_count)
status["runtime_seconds"] = int(runtime_seconds)
status["T_forced_s"] = None if t_forced == "null" else float(t_forced)
status["cargo_exit"] = int(cargo)
status["build_raw_exit"] = int(build)
status["analyze_exit"] = int(analyze)
status["stage"] = stage
status["collection_ok"] = (
    int(raw_count) == int(raw_expect) and int(forced_count) == int(forced_expect)
)
if status["analysis_status"] == "ok" and not status["collection_ok"]:
    # Incomplete collection is a STOP/new-version condition, not a mechanism pass.
    status["collection_stop"] = True
# Only a complete collection with cargo/build/analyze success permits gate
# evaluation; analysis success never overrides a nonzero cargo exit.
status["gate_allowed"] = status["gate_allowed"] and bool(status["collection_ok"])
print(json.dumps(status, sort_keys=True))
PY
)
printf '%s\n' "$STATUS_LINE" > "$STATUS"
STATUS_NAME=$(printf '%s\n' "$STATUS_LINE" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["analysis_status"])')
COLLECTION_OK=$(printf '%s\n' "$STATUS_LINE" | python3 -I -c 'import json,sys; print(str(json.load(sys.stdin).get("collection_ok", False)).lower())')
printf 'STATUS analysis_status=%s gate_stops=%s raw=%s arms=%s forced=%s collection_ok=%s\n' \
  "$STATUS_NAME" "$GATE_STOPS" "$RAW_COUNT" "$ARM_COUNT" "$FORCED_COUNT" "$COLLECTION_OK" | tee -a "$LOG"

# Stage decision record (pilot gets PILOT_DECISION.json; no mechanism pass is
# claimed by this file, it records the gate/collection outcome).
if [ -f "$RESULT_DIR/analysis.json" ]; then
  if [ "$STAGE" = "pilot" ]; then
    DECISION_NAME=PILOT_DECISION.json
  else
    DECISION_NAME=STAGE_DECISION.json
  fi
  python3 -I - "$RESULT_DIR/analysis.json" "$STATUS" "$RESULT_DIR/$DECISION_NAME" "$STAGE" <<'PY'
import json, sys
analysis_path, status_path, out_path, stage = sys.argv[1:]
analysis = json.load(open(analysis_path, encoding="utf-8"))
status = json.load(open(status_path, encoding="utf-8"))
doc = {
    "schema": "v16.1",
    "stage": stage,
    "analysis_status": status.get("analysis_status"),
    "status": status,
    "analysis_stop": analysis.get("stop", []),
    "collection": analysis.get("collection", {}),
    "pilot_floors": analysis.get("pilot_floors"),
    "no_mechanism_pass_claimed": True,
}
json.dump(doc, open(out_path, "w", encoding="utf-8"), indent=2, sort_keys=True)
print(f"STAGE_DECISION={out_path} stops={len(doc['analysis_stop'])}")
PY
fi

if [ "$STATUS_NAME" != "ok" ]; then
  echo "stage pipeline failed (analysis_status=$STATUS_NAME); gates not evaluated" >&2
  exit 4
fi
if [ "$COLLECTION_OK" != "true" ]; then
  echo "stage collection incomplete (raw=$RAW_COUNT forced=$FORCED_COUNT); STOP/new version" >&2
  exit 6
fi
if [ "$GATE_STOPS" -ne 0 ]; then
  echo "stage gate STOP: $GATE_STOPS stop(s); see analysis.json" >&2
  exit 5
fi
if [ "$STAGE" = "pilot" ]; then
  # Prelude pilot budget: >108 s/candidate-seed => STOP/coordinator.
  PER_CANDIDATE=$(python3 -I -c "print($RUNTIME_SECONDS / 21.0)")
  LIMIT=$(python3 -I -c "print(108.0)")
  if python3 -I -c "import sys; sys.exit(0 if float('$PER_CANDIDATE') <= float('$LIMIT') else 1)"; then :; else
    echo "pilot runtime ${PER_CANDIDATE}s/candidate-seed > ${LIMIT}s => STOP/coordinator" >&2
    exit 7
  fi
fi
exit 0
