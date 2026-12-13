#!/usr/bin/env bash
# S7b-0 preflight identity runner (M/R entry recomputation). No seed is run.
set -uo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
cd "$ROOT"
PATCH="openspec/changes/p1-motion-integration/notes/probes/s7b0/injection/s7b0_candidate.patch"
OUT="${OUT:-openspec/changes/p1-motion-integration/notes/probes/s7b0/logs/preflight.log}"
mkdir -p "$(dirname "$OUT")"
if ! git diff --quiet -- engine/src/lib.rs; then
  echo "REFUSE: engine/src/lib.rs already dirty; revert first" >&2
  exit 2
fi
git apply "$PATCH" || { echo "REFUSE: injection patch failed to apply" >&2; exit 2; }
trap 'cd "$ROOT" && git checkout -- engine/src/lib.rs' EXIT
(
  cd engine
  cargo test --release --lib s7b0_probe::s7b0_fixture_entry_identity -- --ignored --exact --nocapture
) >"$OUT" 2>&1
STATUS=$?
grep -q "^running 1 test" "$OUT" || { echo "GUARD_FAIL: zero tests"; exit 3; }
grep -q "test result: ok. 1 passed" "$OUT" || { echo "GUARD_FAIL: not 1 passed"; exit 3; }
grep -E "S7B0_PREFLIGHT M A=3 C=3 B=4 \| R A=4 C=4 B=4 \| forced_exhaust=17" "$OUT" \
  || { echo "GUARD_FAIL: fixture identity/exhaustion print missing/mismatched"; exit 3; }
echo "PREFLIGHT_OK log=${OUT}"
exit "$STATUS"
