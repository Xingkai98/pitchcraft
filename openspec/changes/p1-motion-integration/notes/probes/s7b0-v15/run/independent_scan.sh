#!/bin/sh
# S7b-0c independent freshness scan (second implementation/operator, v15.1 §6.2).
# Uses git grep / grep -P (different regex engine from seed_context_scan.py).
# Output: INDEPENDENT_SCAN.txt. Any non-definition, non-source-range seed-context
# hit is a STOP.
set -u
ROOT="${1:-.}"
OUT="${2:-$(dirname "$0")/INDEPENDENT_SCAN.txt}"
ID='(?:68\d\d|69\d\d|70\d\d|71\d\d|7200)'
PAT="(\\bseed\\s*[=:]\\s*${ID}|\\b${ID}\\s+seed\\b|\"seeds\"\\s*:\\s*\\[[^]\\n]*?\\b${ID}\\b|\\bstart\\s*[=:]\\s*${ID}|\\bw\\s*[=:]\\s*${ID}|\\b${ID}\\s*[-–]\\s*${ID}\\b)"
DEFS='(notes/s7b-prereg-v12|notes/s7b-prereg-v13|notes/s7b-prereg-v14|notes/s7b-prereg-v15|notes/s7b0a-verification|notes/s7b0b-stopped|notes/s7b0b-freeze-record|notes/s7b0c-probe-freeze|notes/probes/s7b0-v12|notes/probes/s7b0-v15|tasks\.md|engine/src/s7b0c_probe\.rs)'
TMP="$(mktemp)"
trap 'rm -f "$TMP" "$TMP.raw" "$TMP.def"' EXIT

cd "$ROOT" || exit 2
# Tracked + untracked (excluding standard vcs/build dirs), plus ignored study notes.
git ls-files -z -co --exclude-standard | tr '\0' '\n' > "$TMP.files"
if [ -d .scratch/notes ]; then
  find .scratch/notes -type f 2>/dev/null >> "$TMP.files"
fi
grep -vE '^(\.git/|target/|node_modules/|engine/target/)' "$TMP.files" | sort -u > "$TMP.list"

: > "$TMP.raw"
while IFS= read -r f; do
  [ -f "$f" ] || continue
  grep -I -n -P "$PAT" "$f" 2>/dev/null \
    | sed "s|^|$f:|" >> "$TMP.raw" || true
done < "$TMP.list"

# Definition-path hits are window definitions, not uses.
grep -vE "^[^:]*${DEFS}" "$TMP.raw" > "$TMP.def" || true
# Source-range hits: a range/line immediately preceded by ':' or '/' in a
# source-path line (e.g. `engine/src/lib.rs:6873-6955`, `:7142-7149`).
awk '{
  line=$0;
  if (match(line, /(src\/[^:]+|\.(rs|md|py|js|mjs|json|toml|sh|txt)):[0-9]+([-–][0-9]+)?/)) next;
  if (match(line, /:[0-9]+[-–][0-9]+/)) next;
  print line;
}' "$TMP.def" > "$TMP.keep" || true

USES=$(wc -l < "$TMP.keep" | tr -d ' ')
{
  echo "# S7b-0c independent freshness scan (v15.1 §6.2)"
  echo "SCAN_ROOT=$(pwd)"
  echo "FILES_SCANNED=$(wc -l < "$TMP.list" | tr -d ' ')"
  echo "RAW_SEED_CONTEXT_HITS=$(wc -l < "$TMP.raw" | tr -d ' ')"
  DEF=$(($(wc -l < "$TMP.raw") - $(wc -l < "$TMP.def")))
  echo "DEFINITION_HITS=${DEF}"
  echo "NON_DEFINITION_HITS=$(wc -l < "$TMP.def" | tr -d ' ')"
  echo "INDEPENDENT_USE=$USES"
  echo "INDEPENDENT_OK=$([ "$USES" = "0" ] && echo true || echo false)"
  echo "# remaining non-definition seed-context hits (must be empty):"
  cat "$TMP.keep"
} > "$OUT"
cat "$OUT"
[ "$USES" = "0" ]
