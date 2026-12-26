#!/bin/sh
# Все тесты: сборка один раз, потом пакеты одновременно, по нескольку потоков на каждый (всего не больше 10).
#   sh tools/test.sh [пакет …]
cd "$(dirname "$0")/.." || exit 1
p=${*:-ananke ananke-journal pronoia base heimersin web}
o=target/test-logs
mkdir -p $o
rm -f $o/*.log
cargo test --profile quick -j 10 --no-run $(for x in $p; do printf ' -p %s' "$x"; done) > $o/build.txt 2>&1 || { grep -E "^error" -A8 $o/build.txt | head -60; exit 1; }
for x in $p; do
  RAYON_NUM_THREADS=2 cargo test --profile quick -p "$x" -- --test-threads=2 > "$o/$x.log" 2>&1 &
done
wait
bad=0
for x in $p; do
  printf '%s: ' "$x"
  grep -hE "^test result" "$o/$x.log" | awk '{ok += $4; no += $6; skip += $8} END {printf "прошло %d, упало %d, пропущено %d\n", ok, no, skip}'
  if grep -qE "FAILED|^error" "$o/$x.log"; then bad=1; grep -E "^test .*FAILED|panicked at|^error" -A4 "$o/$x.log" | head -40; fi
done
exit $bad
