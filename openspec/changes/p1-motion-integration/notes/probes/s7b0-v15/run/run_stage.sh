#!/bin/sh
# S7b-0c stage runner. Refuses undeclared stage/window combinations; no seed is
# run by this script unless explicitly invoked by the coordinator after freeze.
set -eu
ROOT="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
RUN_DIR="$(dirname "$0")"
STAGE="${1:?usage: run_stage.sh <pilot|calibration|selection|extension|terminal> [candidate]}"
CAND="${2:-A_prime}"
case "$STAGE" in
  pilot) TEST=s7b0c_pilot_6881_6883 ;;
  calibration) TEST=s7b0c_calibration_6801_6840_6880 ;;
  selection) TEST=s7b0c_selection_6901_6940 ;;
  extension) TEST=s7b0c_extension_6941_6980 ;;
  terminal) TEST=s7b0c_terminal_7001_7200 ;;
  *) echo "unknown stage $STAGE" >&2; exit 2 ;;
esac
export S7B0C_STAGE="$STAGE"
export S7B0C_CANDIDATE="$CAND"
export PATH="$HOME/.cargo/bin:$PATH"
LOG="$RUN_DIR/results/$STAGE-$CAND.log"
mkdir -p "$RUN_DIR/results"
echo "S7B0C_STAGE=$STAGE candidate=$CAND test=$TEST" | tee "$LOG"
(cd "$ROOT/engine" && cargo test --release --lib "$TEST" -- --ignored --nocapture) 2>&1 | tee -a "$LOG"
python3 -I "$RUN_DIR/build_raw.py" --log "$LOG" --out "$RUN_DIR/results/$STAGE-$CAND"
python3 -I "$RUN_DIR/analyze_s7b0c.py" --root "$RUN_DIR/results/$STAGE-$CAND"
