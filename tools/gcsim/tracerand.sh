#!/bin/sh
# След боя с постоянным броском против gcsim: tools/gcsim/tracerand.sh gcsimrand.exe имя бросок…
g=$1; n=$2; shift 2
cd "$(dirname "$0")/../../crates/ananke/tests/fight" || exit 1
for r in "$@"; do
  GCSIM_RAND=$r "$g" trace -meancrit -expectedenergy "$n.txt" > "$n-rand$r-gcsim.jsonl" || tail -1 "$n-rand$r-gcsim.jsonl"
  ANANKE_RAND=$r ../../../../target/release/trace "$n.txt" > /tmp/ananke-trace.jsonl 2>/tmp/ananke-trace.err
  diff "$n-rand$r-gcsim.jsonl" /tmp/ananke-trace.jsonl > /tmp/trace.diff && echo "$n $r: совпадает, $(wc -l < "$n-rand$r-gcsim.jsonl") строк" || { echo "$n $r: расходится"; head -12 /tmp/trace.diff | cut -c1-330; tail -2 /tmp/ananke-trace.err; }
done
