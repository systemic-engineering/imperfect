#!/usr/bin/env bash
# terni's coverage ledger (docs/coverage.md): every instrumented line
# under <prefix> in an lcov file ran, or sits under a source marker that says
# why no test reaches it, and in which category. No percentage, no count of
# skips: the gate is the list of lines, each one executed or named.
#
# Markers, each a comment on a line of its own:
#   // coverage: skip(<category>: <reason>)        skips the next line
#   // coverage: skip-start(<category>: <reason>)  skips every line up to
#   // coverage: skip-end
# <category> is one of
#   unreachable  the types or the construction exclude it (an impossible arm)
#   environment  only an environment the tests can't have reaches it (an FFI
#                fault, a platform, a network)
#   feature      only a feature set coverage doesn't build reaches it
# and <reason> says why, non-empty. A line a test can reach gets a test.
#
# Refused, each a failure:
#   - a marker without a category or a reason, with an unknown category, one
#     that doesn't parse, one after code on the same line;
#   - a skip-start inside a region, a skip inside a region, a skip-end with
#     no region open, a region still open at the end of the file, a skip
#     whose next line is another marker;
#   - a stale skip: one over a line that ran ("covers executed code"), or
#     with no instrumented line under it ("no lines under it"). A skip names
#     code no test reaches, so either makes it a lie;
#   - an instrumented line under <prefix> that didn't run and isn't skipped,
#     each named: "uncovered, not skipped: <file>:<line>".
#
# The ledger, one line per skip (file:first-last, lines skipped, category,
# reason), goes to stdout; the verdict and every failure to stderr.
#
# A copy of prism's nix/coverage-skips.sh (prism f5d3c74), so terni depends
# on nothing of prism's. A fix to one belongs in both.
#
# Usage: coverage-skips.sh <file.lcov> <root> <prefix>
#   <root>     the directory the lcov's SF: paths are relative to
#   <prefix>   the source directory gated, relative to <root> (src)
set -euo pipefail

lcov=${1:?usage: coverage-skips.sh <file.lcov> <root> <prefix>}
root=${2:?usage: coverage-skips.sh <file.lcov> <root> <prefix>}
prefix=${3:?usage: coverage-skips.sh <file.lcov> <root> <prefix>}
if [ $# -ne 3 ]; then
  echo "✖ coverage-skips: usage: coverage-skips.sh <file.lcov> <root> <prefix> (got $# arguments)" >&2
  exit 2
fi
prefix=${prefix%/}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# file<TAB>line<TAB>count, for every DA: record under the prefix.
awk -v p="$prefix/" '
  /^SF:/ { f = substr($0, 4); keep = (index(f, p) == 1); next }
  keep && /^DA:/ { split(substr($0, 4), a, ","); print f "\t" a[1] "\t" a[2] }
' "$lcov" > "$work/da"
if [ ! -s "$work/da" ]; then
  echo "✖ coverage-skips: no DA: records under $prefix/ in $lcov" >&2
  exit 1
fi

# Every source under the prefix, measured or not: a marker in a file the
# lcov doesn't name has no lines under it.
{
  cut -f1 "$work/da"
  (cd "$root" && find "$prefix" -name '*.rs' -type f)
} | sort -u > "$work/files"
while read -r f; do
  if [ ! -f "$root/$f" ]; then
    echo "✖ coverage-skips: $f is in the lcov but not under $root" >&2
    exit 1
  fi
done < "$work/files"

# Word-split on purpose: the paths are repo-relative and hold no spaces.
# shellcheck disable=SC2046
set -- $(cat "$work/files")
status=0
(cd "$root" && awk -v q="'" -v da="$work/da" -v missfile="$work/missed" -v prefix="$prefix" '
  function fail(msg) { print "✖ coverage-skips: " msg > "/dev/stderr"; failed = 1 }
  function inner(s,   r) {
    r = s
    sub(/^[^(]*\(/, "", r)
    sub(/\)[ \t]*$/, "", r)
    gsub(/^[ \t]+|[ \t]+$/, "", r)
    return r
  }
  # Split "<category>: <reason>" into kind and why; "" on a failure, named.
  function parse(r, at,   c) {
    if (r == "") { fail("a coverage marker without a reason: " at); return 0 }
    if (r !~ /^[A-Za-z-]+:/) {
      fail("a skip without a category (unreachable, environment, feature): " at)
      return 0
    }
    c = r; sub(/:.*/, "", c)
    if (c != "unreachable" && c != "environment" && c != "feature") {
      fail("unknown category " q c q " (unreachable, environment, feature): " at)
      return 0
    }
    why = r; sub(/^[^:]*:[ \t]*/, "", why)
    if (why == "") { fail("a coverage marker without a reason: " at); return 0 }
    kind = c
    return 1
  }
  # Close a skip over lines [a, b] of file f.
  function skip(f, a, b, k0, w, at,   l, k, n, ran) {
    n = 0; ran = ""
    for (l = a; l <= b; l++) {
      k = f SUBSEP l
      if (!(k in count)) continue
      if (count[k] > 0) ran = ran " " l
      else { n++; skipped[k] = 1 }
    }
    if (ran != "") fail("stale skip, covers executed code: " f ":" at " (" w "): line" ran " ran")
    else if (n == 0) fail("stale skip, no lines under it: " f ":" at " (" w ")")
    else ledger[++entries] = f ":" (a == b ? a : a "-" b) "\t" n "\t" k0 "\t" w
  }
  function finish() {
    if (file == "") return
    if (open) fail("skip-start without a skip-end: " file ":" ostart " (" owhy ")")
    if (pending) fail("skip at the end of the file, no line under it: " file ":" (pending - 1))
    open = 0; pending = 0
  }
  BEGIN {
    while ((getline row < da) > 0) {
      split(row, c, "\t")
      k = c[1] SUBSEP c[2]
      if (!(k in count) || c[3] + 0 > count[k]) count[k] = c[3] + 0
    }
    close(da)
  }
  FNR == 1 { finish(); file = FILENAME }
  {
    line = $0
    marker = (line ~ /^[ \t]*\/\/[ \t]*coverage:/)
    if (!marker && line ~ /\/\/[ \t]*coverage:/) {
      fail("a coverage marker after code, not on its own line: " file ":" FNR)
      next
    }
    if (pending && pending == FNR) {
      if (marker) fail("skip followed by another marker: " file ":" (FNR - 1))
      else skip(file, FNR, FNR, pkind, pwhy, FNR - 1)
      pending = 0
    }
    if (!marker) next
    s = line
    sub(/^[ \t]*\/\/[ \t]*coverage:[ \t]*/, "", s)
    if (s ~ /^skip-end[ \t]*$/) {
      if (!open) fail("skip-end without a skip-start: " file ":" FNR)
      else { skip(file, ostart + 1, FNR - 1, okind, owhy, ostart); open = 0 }
    } else if (s ~ /^skip-start\(.*\)[ \t]*$/ || s ~ /^skip\(.*\)[ \t]*$/) {
      region = (s ~ /^skip-start/)
      if (!parse(inner(s), file ":" FNR)) next
      if (open) { fail("a skip inside the skip region from " file ":" ostart ": " file ":" FNR); next }
      if (region) { open = 1; ostart = FNR; okind = kind; owhy = why }
      else { pending = FNR + 1; pkind = kind; pwhy = why }
    } else if (s ~ /^skip(-start)?[ \t]*(\([ \t]*\))?[ \t]*$/) {
      fail("a coverage marker without a reason: " file ":" FNR)
    } else {
      fail("a coverage marker that does not parse: " file ":" FNR ": " line)
    }
  }
  END {
    finish()
    found = 0; hit = 0; missed = 0; total = 0
    for (k in count) {
      if (k in skipped) { total++; continue }
      found++
      if (count[k] > 0) hit++
      else { split(k, fl, SUBSEP); print fl[1] "\t" fl[2] > missfile; missed++ }
    }
    for (i = 1; i <= entries; i++) print ledger[i]
    if (missed > 0) fail(prefix ": " missed " lines neither executed nor skipped (by lcov DA records), each named below")
    if (failed) exit 1
    printf "✔ coverage-skips: %s: every line executed or skipped (by lcov DA records: %d executed, %d skipped in %d skips)\n", prefix, hit, total, entries > "/dev/stderr"
  }
' "$@") > "$work/ledger" || status=$?

sort "$work/ledger"
if [ -s "$work/missed" ]; then
  sort -t"$(printf '\t')" -k1,1 -k2,2n "$work/missed" |
    awk -F'\t' '{ print "✖ coverage-skips: uncovered, not skipped: " $1 ":" $2 }' >&2
fi
exit "$status"
