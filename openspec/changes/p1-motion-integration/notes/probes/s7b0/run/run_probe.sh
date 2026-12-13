#!/usr/bin/env bash
# S7b-0 probe runner: apply deterministic injection patch, run the test-only probe on a
# frozen seed window, enforce zero-test + engine-marker guards, revert production source.
#
# Usage:
#   S7B0_CANDIDATE=PROXY|A|C|B S7B0_MASK=off|on \
#   S7B0_SEED_START=401 S7B0_SEED_END=420 S7B0_DUR=5400 \
#   OUT=<log path> notes/probes/s7b0/run/run_probe.sh
set -uo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
cd "$ROOT"
PATCH="openspec/changes/p1-motion-integration/notes/probes/s7b0/injection/s7b0_candidate.patch"
CAND="${S7B0_CANDIDATE:?set S7B0_CANDIDATE=PROXY|A|C|B}"
MASK="${S7B0_MASK:-off}"
START="${S7B0_SEED_START:-401}"
END="${S7B0_SEED_END:-420}"
DUR="${S7B0_DUR:-5400}"
OUT="${OUT:?set OUT=<log path>}"
mkdir -p "$(dirname "$OUT")"
if ! git diff --quiet -- engine/src/lib.rs; then
  echo "REFUSE: engine/src/lib.rs already dirty; revert first" >&2
  exit 2
fi
git apply "$PATCH" || { echo "REFUSE: injection patch failed to apply" >&2; exit 2; }
trap 'cd "$ROOT" && git checkout -- engine/src/lib.rs' EXIT
(
  cd engine
  S7B0_CANDIDATE="$CAND" S7B0_MASK="$MASK" \
  S7B0_SEED_START="$START" S7B0_SEED_END="$END" S7B0_DUR="$DUR" \
  cargo test --release --lib s7b0_probe::s7b0_probe -- --ignored --exact --nocapture
) >"$OUT" 2>&1
STATUS=$?
echo "cargo_status=$STATUS"
# External guards: nonzero test count + exactly the intended test + engine marker.
grep -q "^running 1 test" "$OUT" || { echo "GUARD_FAIL: zero tests"; exit 3; }
grep -q "test result: ok. 1 passed" "$OUT" || { echo "GUARD_FAIL: not 1 passed"; exit 3; }
grep -q "S7B0_ENGINE_ACTIVE candidate=${CAND}" "$OUT" || { echo "GUARD_FAIL: missing engine marker"; exit 3; }
grep -q "S7B0_HARNESS candidate=${CAND} mask=${MASK}" "$OUT" || { echo "GUARD_FAIL: missing harness marker"; exit 3; }
echo "GUARDS_OK candidate=${CAND} mask=${MASK} seeds=${START}-${END} log=${OUT}"
exit "$STATUS"
