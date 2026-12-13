#!/usr/bin/env bash
# S7b-0b stage runner (v12 §5.1/§9/§12): calibration / selection / terminal.
#
# Required env:
#   STAGE=calibration|selection|terminal
#   CANDIDATES=A_prime,C_prime[,...]
#   PROTECTION=off|on
#   OUT=<artifact directory>
#   PROBE_COMMIT=<commit containing the probe tree>
#   PROBE_TREE_SHA256=<hash>
#   MANIFEST_SHA256=<detached manifest hash>
# Optional:
#   DUR=5400  EXPECT_COMMIT=<git HEAD expected>  SEED_RANGE=7201:7220
set -uo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
cd "$ROOT"
STAGE="${STAGE:?set STAGE=calibration|selection|terminal}"
CANDS="${CANDIDATES:?set CANDIDATES}"
PROT="${PROTECTION:-off}"
OUT="${OUT:?set OUT=<artifact directory>}"
DUR="${DUR:-5400}"
PROBE_COMMIT="${PROBE_COMMIT:?set PROBE_COMMIT}"
PROBE_TREE_SHA256="${PROBE_TREE_SHA256:?set PROBE_TREE_SHA256}"
MANIFEST_SHA256="${MANIFEST_SHA256:?set MANIFEST_SHA256}"
EXPECT_COMMIT="${EXPECT_COMMIT:-}"
if [ -n "$EXPECT_COMMIT" ]; then
  HEAD=$(git rev-parse HEAD)
  [ "$HEAD" = "$EXPECT_COMMIT" ] || { echo "REFUSE: HEAD=$HEAD != EXPECT_COMMIT=$EXPECT_COMMIT" >&2; exit 2; }
fi
# Clean-tree requirement (raw headers and hashes must describe a committed tree).
if [ -n "$(git status --porcelain)" ]; then
  echo "REFUSE: worktree dirty; commit/freeze before running a stage" >&2
  exit 2
fi
mkdir -p "$OUT"
case "$STAGE" in
  calibration) TEST=s7b0b_calibration_7201_7220; SEEDS="${SEED_RANGE:-7201:7220}" ;;
  selection)   TEST=s7b0b_selection_7221_7260;  SEEDS="${SEED_RANGE:-7221:7260}" ;;
  terminal)    TEST=s7b_terminal_7301_7500_paired_gate; SEEDS="${SEED_RANGE:-7301:7500}" ;;
  *) echo "unknown STAGE=$STAGE" >&2; exit 2 ;;
esac
LOG="$OUT/${STAGE}_protection-${PROT}.log"
(
  cd engine
  S7B0B_CANDIDATE="$CANDS" S7B0B_PROTECTION="$PROT" S7B0B_DUR="$DUR" \
    cargo test --release --lib "$TEST" -- --ignored --exact --nocapture
) >"$LOG" 2>&1
STATUS=$?
echo "cargo_status=$STATUS log=$LOG"
grep -q "^running 1 test" "$LOG" || { echo "GUARD_FAIL: zero tests" >&2; exit 3; }
grep -q "test result: ok. 1 passed" "$LOG" || { echo "GUARD_FAIL: not 1 passed" >&2; exit 3; }
IFS=',' read -ra CANDS_ARR <<<"$CANDS"
for cand in "${CANDS_ARR[@]}"; do
  grep -q "S7B0B_ENGINE_ACTIVE candidate=${cand} " "$LOG" || {
    echo "GUARD_FAIL: missing engine marker for ${cand}" >&2; exit 3; }
done
python3 "$ROOT/openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/run/build_raw.py" \
  --log "$LOG" --raw-root "$OUT/raw" --csv-root "$OUT/csv" \
  --probe-commit "$PROBE_COMMIT" --probe-tree-sha256 "$PROBE_TREE_SHA256" \
  --manifest-sha256 "$MANIFEST_SHA256" --protection "$PROT" || exit 4
MODE=$([ "$STAGE" = calibration ] && echo calibration || echo selection)
python3 "$ROOT/openspec/changes/p1-motion-integration/notes/probes/s7b0-v12/run/analyze_s7b0b.py" \
  --raw "$OUT/raw" --candidates "$CANDS" --seeds "$SEEDS" --mode "$MODE" \
  --protection "$PROT" --out "$OUT/analysis.json" || ANALYZE_STATUS=$?
ANALYZE_STATUS=${ANALYZE_STATUS:-0}
echo "S7B0B_STAGE stage=$STAGE protection=$PROT candidates=$CANDS seeds=$SEEDS analyze_status=$ANALYZE_STATUS out=$OUT"
exit "$ANALYZE_STATUS"
