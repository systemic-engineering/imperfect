#!/usr/bin/env bash
# checks.coverage-skips: nix/coverage-skips.sh on each case of a fixture
# directory (<case>/: cov.lcov, the sources, expect, and optionally prefix
# and ledger). expect is `ok` or one or more `refuse: <text>` lines.
# An accepted case passes, with its exact ledger when it carries one; a
# refused case fails, and its stderr holds every <text>.
#
# Usage: coverage-skips-test.sh <filter> <fixtures>
set -euo pipefail

filter=${1:?usage: coverage-skips-test.sh <filter> <fixtures>}
fixtures=${2:?usage: coverage-skips-test.sh <filter> <fixtures>}
err=$(mktemp)
trap 'rm -f "$err"' EXIT

for d in "$fixtures"/*/; do
  d=${d%/}; n=${d##*/}
  prefix=src
  if [ -f "$d/prefix" ]; then prefix=$(cat "$d/prefix"); fi
  if said=$(LC_ALL=C bash "$filter" "$d/cov.lcov" "$d" "$prefix" 2> "$err"); then rc=0; else rc=$?; fi
  case "$(head -n1 "$d/expect")" in
    ok)
      if [ $rc -ne 0 ]; then echo "coverage-skips refused $n:" >&2; cat "$err" >&2; exit 1; fi
      if [ -f "$d/ledger" ] && [ "$said" != "$(cat "$d/ledger")" ]; then
        echo "coverage-skips: $n's ledger is [$said], not [$(cat "$d/ledger")]" >&2; exit 1
      fi ;;
    refuse:*)
      if [ $rc -eq 0 ]; then echo "coverage-skips accepted $n" >&2; exit 1; fi
      while read -r line; do
        why=${line#refuse: }
        if ! grep -qF -- "$why" "$err"; then
          echo "coverage-skips refused $n, but not for $why:" >&2; cat "$err" >&2; exit 1
        fi
      done < "$d/expect" ;;
    *) echo "coverage-skips: $n's expect is unreadable: $(cat "$d/expect")" >&2; exit 1 ;;
  esac
  echo "coverage-skips: $n as expected" >&2
done
