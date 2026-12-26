#!/bin/sh
# Эталон gcsim из giplest с нашими правками, в отдельной папке: сам giplest не меняется.
#   sh tools/gcsim/ref.sh папка/giplest/aarum-worktree папка_для_сборки
# Получаются gcsimrand.exe (любой бросок равен GCSIM_RAND) и gcsimlive.exe (кадры Анастасии из живой игры).
set -e
here=$(cd "$(dirname "$0")/../../crates/ananke/tests/fight" && pwd)
mkdir -p "$2" && cd "$2"
for x in rand:fixed-rand live:anastasya-live; do
  n=${x%:*}
  rm -rf "$n" && mkdir -p "$n/.build/engine" "$n/engine"
  cp -r "$1/.build/engine/." "$n/.build/engine/"
  cp -r "$1/engine/go.mod" "$1/engine/go.sum" "$1/engine/cmd" "$1/engine/third_party" "$n/engine/"
  (cd "$n/.build/engine" && patch -s -p1 < "$here/${x#*:}.patch")
  (cd "$n/engine" && GOFLAGS=-mod=mod GOPROXY=off go build -o "../../gcsim$n.exe" ./cmd/gcsimref)
done
ls -la ./*.exe
