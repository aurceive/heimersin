#!/bin/sh
# Сверка нового героя: эталонный след gcsim и след ананке для tests/fight/имя.txt при данных бросках.
#   sh tools/gcsim/kit.sh папка_с_gcsimrand имя:бросок …
cd "$(dirname "$0")/../.." || exit 1
ref=$1; shift
d=crates/ananke/tests/fight
bad=0
for x in "$@"; do
  c=${x%:*}; r=${x#*:}
  GCSIM_RAND=$r timeout 20 "$ref/gcsimrand.exe" trace -meancrit -expectedenergy "$d/$c.txt" > "$d/$c-rand$r-gcsim.jsonl" 2> target/kit.err || { echo "== $x: gcsim: $(tail -1 target/kit.err)"; rm -f "$d/$c-rand$r-gcsim.jsonl"; bad=1; continue; }
  ANANKE_RAND=$r timeout 20 target/quick/trace "$d/$c.txt" > target/kit.jsonl 2> target/kit.err || echo "== $x: ананке: $(tail -1 target/kit.err)"
  printf '== %s: ' "$x"
  python tools/gcsim/trace_diff.py "$d/$c-rand$r-gcsim.jsonl" target/kit.jsonl "${CTX:-2}" | cut -c1-"${W:-420}" | head -12
done
exit $bad
