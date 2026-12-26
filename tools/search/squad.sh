#!/bin/sh
# Отряд с нуля: ротация, снаряжение, снова ротация под новое снаряжение, пока время не вышло.
#   sh tools/search/squad.sh сборка.txt папка [секунд на поиск] [проходов]
# Из сборки берётся всё до `active`; итог — папка/best.txt, ход — папка/log.txt.
cd "$(dirname "$0")/../.." || exit 1
in=$1; out=$2; s=${3:-60}; n=${4:-3}
b=${BIN:-target/release}
mkdir -p "$out"
: > "$out/log.txt"
$b/solve "$in" -s "$s" -o "$out/r1" >> "$out/log.txt" 2>&1 || exit 1
cur=$out/r1.txt
k=1
while :; do
  $b/roster "$cur" -climb "$out/g$k.txt" >> "$out/log.txt" 2>&1 || exit 1
  cur=$out/g$k.txt
  [ "$k" -ge "$n" ] && break
  k=$((k + 1))
  # новая ротация под новое снаряжение: и от готовой, и с нуля
  $b/solve "$cur" -s "$s" -seed "$k" -from "$cur" -o "$out/r$k" >> "$out/log.txt" 2>&1 || exit 1
  $b/score -rot 6 "$cur" "$out/r$k.txt" >> "$out/log.txt"
  cur=$out/r$k.txt
done
cp "$cur" "$out/best.txt"
$b/score -rot 6 "$out/best.txt" | tail -1
