#!/usr/bin/env bash
# S7b-0 S7a baseline generator (MANIFEST R3).
#
# Runs `l1_shot_result_distributions` on S7A_FINAL_SHA=a777521 in a temporary worktree
# with only the test-only counts-print patch. The test is known-red; only the
# `S7B0_SEED_COUNTS` lines are parsed. No assertion or simulation code is changed.
#
# Usage: PROBE_COMMIT=<sha> notes/probes/s7b0/baseline/gen_baseline.sh
set -uo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
BASE_SHA="a7775211d65ee4d904fc9ca3d043b4ac1006aa70"
PROBE_COMMIT="${PROBE_COMMIT:?set PROBE_COMMIT=<probe commit sha>}"
HERE="openspec/changes/p1-motion-integration/notes/probes/s7b0"
PATCH="$HERE/baseline/counts_print.patch"
OUT_LOG="${OUT_LOG:-$HERE/logs/baseline_l1_401_600.log}"
OUT_JSON="${OUT_JSON:-$HERE/baseline/s7a_401_600_counts.json}"
WORK=$(mktemp -d /tmp/s7b0-baseline.XXXXXX)
mkdir -p "$(dirname "$OUT_LOG")"
echo "worktree=$WORK base=$BASE_SHA probe_commit=$PROBE_COMMIT"
git -C "$ROOT" worktree add --detach "$WORK" "$BASE_SHA" >/dev/null || exit 2
cleanup() {
  git -C "$ROOT" worktree remove --force "$WORK" >/dev/null 2>&1 || true
}
trap cleanup EXIT
git -C "$WORK" apply "$ROOT/$PATCH" || { echo "counts patch failed" >&2; exit 2; }
(
  cd "$WORK/engine"
  cargo test --release --test realism l1_shot_result_distributions -- --ignored --nocapture
) >"$OUT_LOG" 2>&1
STATUS=$?
echo "l1 known-red cargo_status=$STATUS (expected nonzero; only counts parsed)"
grep -c "S7B0_SEED_COUNTS" "$OUT_LOG" || true
grep "S7B0_SEED_COUNTS" "$OUT_LOG" >"$OUT_LOG.counts" || { echo "no counts lines" >&2; exit 3; }
python3 -I "$ROOT/$HERE/run/build_counts_json.py" \
  --counts "$OUT_LOG.counts" \
  --out "$OUT_JSON" \
  --base-sha "$BASE_SHA" \
  --probe-commit "$PROBE_COMMIT" \
  --patch-sha256 "$(sha256sum "$ROOT/$PATCH" | cut -d' ' -f1)" \
  --command "cargo test --release --test realism l1_shot_result_distributions -- --ignored --nocapture" \
  --seed-start 401 --seed-end 600
echo "BASELINE_OK json=$OUT_JSON"
