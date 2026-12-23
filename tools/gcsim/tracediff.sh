#!/bin/sh
# Первые расхождения следа боя с эталоном: tools/gcsim/tracediff.sh имя (tests/fight/имя.txt и имя-gcsim.jsonl)
cd "$(dirname "$0")/../../crates/ananke/tests/fight" || exit 1
../../../../target/release/trace "$1.txt" > /tmp/ananke-trace.jsonl 2>/tmp/ananke-trace.err
diff "$1-gcsim.jsonl" /tmp/ananke-trace.jsonl > /tmp/trace.diff && echo "$1: совпадает, $(wc -l < "$1-gcsim.jsonl") строк" || { echo "$1: расходится"; head -"${2:-12}" /tmp/trace.diff | cut -c1-330; tail -2 /tmp/ananke-trace.err; }
