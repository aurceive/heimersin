#!/bin/sh
# Эталонные следы боёв: gcsimref из giplest (путь — первый аргумент), тот же режим, что у ananke.
# sh make.sh /d/Projects/giplest.worktrees/aarum-worktree-20261218/.build/gcsimref.exe [gcsimrand.exe] [gcsimlive.exe]
#
# У отряда Флинса и у «Фавония» есть случайные события. Для них нужен второй аргумент — gcsimref, собранный с
# постоянным источником случайности: к копии .build/engine приложить fixed-rand.patch и собрать
# engine/cmd/gcsimref. Любой бросок тогда равен GCSIM_RAND; так же бросает trace_config_rand.
#
# Третий аргумент — gcsimref с кадрами Анастасии из живой игры: к копии .build/engine приложить anastasya-live.patch.
#
# Не перезаписывать пять эталонов flins-moves, flins-sac и flins-shovel: в них исправлено «Восходящее сияние» по
# исходному gcsim (docs/registry.md, Г9).
set -e
cd "$(dirname "$0")"
for c in *.txt; do
  case "$c" in flins* | varka-favonius* | mitya* | mizuki* | valeriy* | alyosha*) continue ;; esac
  "$1" trace -meancrit -expectedenergy "$c" > "${c%.txt}-gcsim.jsonl"
done
if [ -n "$2" ]; then
  for x in flins:0.5 flins:0.95 varka-favonius:0.5 varka-favonius:0.05 mitya:0.5 mitya:0.95 mitya-moves:0.05 mitya-gear:0.5 mitya-gear:0.05 mitya-moves:0.5 mizuki:0.5 mizuki:0.95 mizuki-moves:0.05 mizuki-gear:0.5 mizuki-moves:0.95 valeriy-c6:0.5 valeriy-c6:0.05 alyosha:0.95 alyosha-c6:0.5; do
    c=${x%:*}
    r=${x#*:}
    GCSIM_RAND=$r "$2" trace -meancrit -expectedenergy "$c.txt" > "$c-rand$r-gcsim.jsonl"
  done
fi
if [ -n "$3" ]; then
  for c in honor love; do "$3" trace -meancrit -expectedenergy "$c.txt" > "$c-live-gcsim.jsonl"; done
fi
