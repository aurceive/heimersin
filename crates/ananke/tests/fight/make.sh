#!/bin/sh
# Эталонные следы боёв: gcsimref из giplest (путь — первый аргумент), тот же режим, что у ananke.
# sh make.sh /d/Projects/giplest.worktrees/aarum-worktree-20261218/.build/gcsimref.exe
set -e
cd "$(dirname "$0")"
for c in *.txt; do
  "$1" trace -meancrit -expectedenergy "$c" > "${c%.txt}-gcsim.jsonl"
done
