#!/bin/sh
# Все тесты пакета параллельно: tools/test.sh [ananke|pronoia] [сколько сразу]. Сборка — профиль quick, без LTO.
cd "$(dirname "$0")/.." || exit 1
p=${1:-ananke}
list=$(cargo test --profile quick -p "$p" --no-run --message-format=short 2>&1 | tee /dev/stderr | sed -n 's/.*Executable.*(\(.*\))$/\1/p' | tr '\\' '/')
[ -n "$list" ] || exit 1
cd "crates/$p" || exit 1
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-2}
echo "$list" | xargs -P "${2:-5}" -I{} sh -c '
  r=$("../../{}" --test-threads=2 2>&1); c=$?
  n=$(basename "{}" .exe); s=$(echo "$r" | grep "test result")
  [ $c = 0 ] || echo "$r"
  echo "$n: $s" | grep -v " 0 passed; 0 failed" | cut -c1-90
  exit $c' && echo "$p: всё прошло"
