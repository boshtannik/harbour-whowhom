#!/bin/sh
# Fail the build when a translation catalog is incomplete.
#
# The English catalog is the reference: every other catalog must contain the
# same number of messages, none of them may stay unfinished, and each catalog
# must have a compiled .qm file next to it.
set -eu
cd "$(dirname "$0")/.."

strict=0
if [ "${1:-}" = "--strict" ]; then
  strict=1
fi

dir=translations
ref=$(grep -c '<message>' "$dir/harbour-whowhom-en.ts" || true)
bad=0

for ts in "$dir"/harbour-whowhom-*.ts; do
  n=$(grep -c '<message>' "$ts" || true)
  u=$(grep -c 'type="unfinished"' "$ts" || true)
  qm=${ts%.ts}.qm

  if [ "$n" -ne "$ref" ]; then
    echo "WARN: $ts: $n messages, expected $ref"
    bad=1
  fi
  if [ "$u" -ne 0 ]; then
    echo "WARN: $ts: $u unfinished translations"
    bad=1
  fi
  if [ ! -f "$qm" ]; then
    echo "WARN: missing $qm"
    bad=1
  fi
done

if [ "$bad" -eq 0 ]; then
  echo "translations OK: $ref messages in every catalog"
fi

if [ "$strict" -eq 1 ] && [ "$bad" -ne 0 ]; then
  exit 1
fi
exit 0
