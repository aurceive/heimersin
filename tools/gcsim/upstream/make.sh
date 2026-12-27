#!/bin/sh
# Writes the references of crates/ananke/tests/upstream from the original gcsim: every hit and every energy change.
#   sh tools/gcsim/upstream/make.sh REF NAME-ROLL …
# REF is built as compare.py says; NAME.txt must already be in the folder.
ref=$1; shift
cd "$(dirname "$0")/../../../crates/ananke/tests/upstream" || exit 1
for x in "$@"; do
  GCSIM_RAND=${x##*-} "$ref" "${x%-*}.txt" > "$x.ref" || { rm -f "$x.ref"; exit 1; }
done
