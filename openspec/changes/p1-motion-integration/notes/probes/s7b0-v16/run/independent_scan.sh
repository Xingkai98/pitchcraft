#!/bin/sh
# S7b v16.1 independent freshness scan (second implementation/operator).
# Uses git grep/grep -P with a different regex spelling from seed_context_scan.py:
#   Python: (?:68\d\d|69\d\d|7[0-5]\d\d)
#   shell : (?:6[89][0-9]{2}|7[0-5][0-9]{2})
# STOP: any non-definition, non-source-range, non-decimal seed-context hit in
# 6801-7500. Scans tracked + untracked (+ .scratch/notes); excludes .git,
# target, node_modules, engine/target.
set -u
ROOT="${1:-.}"
OUT="${2:-$(dirname "$0")/INDEPENDENT_SCAN.txt}"
ID='(?:6[89][0-9]{2}|7[0-5][0-9]{2})'
PAT="(\\bseed[[:space:]]*[=:][[:space:]]*${ID}|\\b${ID}[[:space:]]+seed\\b|\"seeds\"[[:space:]]*:[[:space:]]*\\[[^]\\n]*?\\b${ID}\\b|\\bstart[[:space:]]*[=:][[:space:]]*${ID}|\\bw[[:space:]]*[=:][[:space:]]*${ID}|\\b${ID}[[:space:]]*[-–][[:space:]]*${ID}\\b)"
DEFS='(notes/s7b-prereg-v16\.1|notes/s7b-v16\.1-response-matrix|notes/s7b-v16-owner-scope-fallback|notes/probes/s7b0-v16|notes/s7b-prereg-v12|notes/s7b-prereg-v13|notes/s7b-prereg-v14|notes/s7b-prereg-v15|notes/s7b0a-verification|notes/s7b0b-stopped|notes/s7b0b-freeze-record|notes/s7b0c-probe-freeze|notes/s7b0c-pilot-stopped|notes/probes/s7b0-v12|notes/probes/s7b0-v15|notes/s7b0c-|tasks\.md|engine/src/s7b0c_probe\.rs)'
TMP="$(mktemp)"
trap 'rm -f "$TMP" "$TMP.raw" "$TMP.def" "$TMP.keep" "$TMP.keep2" "$TMP.files" "$TMP.list"' EXIT

cd "$ROOT" || exit 2
git ls-files -z -co --exclude-standard | tr '\0' '\n' > "$TMP.files"
if [ -d .scratch/notes ]; then
  find .scratch/notes -type f 2>/dev/null >> "$TMP.files"
fi
grep -vE '^(\.git/|target/|node_modules/|engine/target/)' "$TMP.files" \
  | grep -vE '(FRESHNESS_SCAN\.txt|INDEPENDENT_SCAN\.txt)$' | sort -u > "$TMP.list"

: > "$TMP.raw"
while IFS= read -r f; do
  [ -f "$f" ] || continue
  grep -I -n -P "$PAT" "$f" 2>/dev/null | sed "s|^|$f:|" >> "$TMP.raw" || true
done < "$TMP.list"

# Definition-path hits are window/id definitions, not fresh uses.
grep -vE "^[^:]*${DEFS}" "$TMP.raw" > "$TMP.def" || true
# Source-path line/range hits are code references.
awk '{
  line=$0;
  if (match(line, /(src\/[^:]+|\.(rs|md|py|js|mjs|json|toml|sh|txt)):[0-9]+([-–][0-9]+)?/)) next;
  if (match(line, /:[0-9]+[-–][0-9]+/)) next;
  print line;
}' "$TMP.def" > "$TMP.keep" || true
# Decimal false positives (64.6842, 0.6881, 6881.5) are not seed uses.
grep -vE '([0-9]\.[0-9]*(68|69|7[0-5])[0-9]{2}|(68|69|7[0-5])[0-9]{2}\.[0-9])' "$TMP.keep" > "$TMP.keep2" 2>/dev/null || true
USES=$(wc -l < "$TMP.keep2" | tr -d ' ')
{
  echo "# S7b v16.1 independent freshness scan (design freeze)"
  echo "SCAN_ROOT=$(pwd)"
  echo "SCAN_RANGE=6801-7599"
  echo "STOP_RANGE=6801-7500"
  echo "WINDOW pilot 6841-6843; calibration 6801-6840; sentinel 6880"
  echo "WINDOW selection 6901-6940; extension 6941-6980; terminal 7001-7200"
  echo "WINDOW reserved 7221-7500; consumed 6881-6883,7201-7220"
  echo "WINDOW report_only 401-600 (v5 401-420/401-440 consumed; not blind)"
  echo "FILES_SCANNED=$(wc -l < "$TMP.list" | tr -d ' ')"
  echo "RAW_SEED_CONTEXT_HITS=$(wc -l < "$TMP.raw" | tr -d ' ')"
  DEF=$(($(wc -l < "$TMP.raw") - $(wc -l < "$TMP.def")))
  echo "DEFINITION_HITS=${DEF}"
  echo "NON_DEFINITION_HITS=$(wc -l < "$TMP.def" | tr -d ' ')"
  echo "INDEPENDENT_USE=$USES"
  echo "INDEPENDENT_USE_6801_7200=$USES"
  echo "INDEPENDENT_USE_6801_7500=$USES"
  echo "INDEPENDENT_OK=$([ "$USES" = "0" ] && echo true || echo false)"
  echo "# remaining non-definition, non-source-range, non-decimal hits (must be empty):"
  cat "$TMP.keep2"
} > "$OUT"
cat "$OUT"
[ "$USES" = "0" ]
