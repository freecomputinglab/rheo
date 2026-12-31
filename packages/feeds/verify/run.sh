#!/usr/bin/env bash
# Pins the parity cases that cannot
# coexist with ../demo's own content/config: each needs a project that
# configures something ../demo deliberately does NOT (no title, no
# `configure(...)` call at all, or entry overrides composed over `spine()`).
# Same grep/python-over-real-output style as ../demo/check.sh — see that
# script's own header for why there's no test framework here.
#
# Builds all three fixtures itself (unlike ../demo/check.sh, which `just
# check` builds first) since a couple of these are SUPPOSED to fail to
# build. Run through `just verify`.
set -euo pipefail
cd "$(dirname "$0")"
log_dir="$(mktemp -d)"
trap 'rm -rf "$log_dir"' EXIT
fail=0
note() { echo "FAIL: $*"; fail=1; }

for d in no-title no-configure override ics ics-fail; do
  rm -rf "$d/build"
done

# ---- Row 4: `title` is REQUIRED — the build must FAIL, loudly, with the
# package's own message (no fallback to an HTML spine title or the project
# directory name, unlike the retired Rust generator). A Typst panic cannot be
# asserted on FROM INSIDE a fixture, so this is the shell-level
# `if compile succeeds -> fail` check the bead calls for.
echo "== row 4: no-title (must fail) =="
if out="$(rheo compile no-title 2>&1)"; then
  note "no-title: build SUCCEEDED, expected it to fail (missing \`title\`)"
elif ! printf '%s' "$out" | grep -qF "@rheo/feeds: feed's \`title\` must be a non-empty string."; then
  note "no-title: build failed, but not with the package's own title message — got:"
  printf '%s\n' "$out"
fi

# ---- Row 7: importing the package but never calling `configure(...)` is a
# COMPLETE no-op — no feed XML anywhere in the output, no autodiscovery
# <link> in the one page's <head>.
echo "== row 7: no-configure (must build, mint nothing) =="
if ! rheo compile no-configure >"$log_dir/no-configure.log" 2>&1; then
  note "no-configure: build FAILED, expected it to succeed with no-op output"
  cat "$log_dir/no-configure.log"
else
  H=no-configure/build/html
  if find "$H" -name '*.xml' | grep -q .; then
    note "no-configure: an *.xml file was minted despite no configure(...) call: $(find "$H" -name '*.xml')"
  fi
  if grep -q 'application/atom+xml' "$H/index.html" 2>/dev/null; then
    note "no-configure: index.html's <head> carries an atom autodiscovery link despite no configure(...) call"
  fi
fi

# ---- Rows 2, 11, 12: default feed author, `<published>` distinct from (and
# omitted independently of) `<updated>`, and per-entry overrides composed
# over the built-in `spine()` source with no `#set document` involved.
echo "== rows 2, 11, 12: override (must build, exact XML) =="
if ! rheo compile override >"$log_dir/override.log" 2>&1; then
  note "override: build FAILED"
  cat "$log_dir/override.log"
else
  F=override/build/html/feed.xml
  if [ ! -s "$F" ]; then
    note "override: feed.xml missing or empty"
  elif ! python3 - "$F" <<'PY'
import sys
# The Atom-parsing helpers live in ./atomlib.py, shared with ../demo/check.sh.
# `python3 -` puts the cwd on sys.path and this script already cd'd to its own
# directory, so the import needs no path fiddling here (MEASURED: sys.path[0]
# is '' for a stdin script).
from atomlib import Checker, entries as parse_entries, field, link

text = open(sys.argv[1]).read()
_checker = Checker()
fail = _checker.fail

entries = parse_entries(text)
a = next((e for e in entries if (link(e) or "").endswith("/a.html")), None)
b = next((e for e in entries if (link(e) or "").endswith("/b.html")), None)

# Row 2: no `author:` on this project's feed(...) call -> feed-level default.
if "<author><name>Rheo</name></author>" not in text:
    fail("feed.xml is missing the default <author>Rheo</author> (row 2)")

if a is None:
    fail("could not find a.html's entry")
else:
    # Row 12: a.html's entry took the composed override's title, not its own
    # heading/filename ("A").
    if field(a, "title") != "Override":
        fail(f"a.html's entry title is {field(a, 'title')!r}, expected the composed override 'Override' (row 12)")
    # Row 11: a.html's entry carries BOTH dates, distinct, updated LATER.
    if field(a, "published") != "2026-01-01T00:00:00Z":
        fail(f"a.html's entry <published> is {field(a, 'published')!r}, expected 2026-01-01T00:00:00Z (row 11)")
    if field(a, "updated") != "2026-06-01T00:00:00Z":
        fail(f"a.html's entry <updated> is {field(a, 'updated')!r}, expected 2026-06-01T00:00:00Z (row 11)")

if b is None:
    fail("could not find b.html's entry")
else:
    # Row 11: b.html's entry has NO <published> at all (its own composed
    # override clears it), only <updated> — taken from spine()'s own reading
    # of b.typ's `#set document(date: ..)`, untouched by the override.
    if "<published>" in b:
        fail("b.html's entry has a <published> despite the override clearing it (row 11)")
    if field(b, "updated") != "2026-04-15T00:00:00Z":
        fail(f"b.html's entry <updated> is {field(b, 'updated')!r}, expected 2026-04-15T00:00:00Z")
    if field(b, "title") != "B":
        fail(f"b.html's entry title is {field(b, 'title')!r}, expected spine()'s own 'B' (untouched by the override)")

sys.exit(_checker.exit_code())
PY
  then
    note "override: XML assertions failed (see above)"
  fi
fi

# ---- iCalendar: a `format: "ics"` feed writes a calendar file and advertises
# it with a `text/calendar` autodiscovery link.
echo "== ics (must build, two VTODO, three VEVENT, two RRULE) =="
if ! rheo compile ics >"$log_dir/ics.log" 2>&1; then
  note "ics: build FAILED"
  cat "$log_dir/ics.log"
else
  C=ics/build/html/calendar.ics
  if [ ! -s "$C" ]; then
    note "ics: calendar.ics missing or empty"
  else
    head -c 15 "$C" | grep -qF "BEGIN:VCALENDAR" || note "ics: calendar.ics does not start with BEGIN:VCALENDAR"
    [ "$(grep -c '^BEGIN:VTODO' "$C")" = 2 ] || note "ics: expected exactly two BEGIN:VTODO"
    [ "$(grep -c 'BEGIN:VEVENT' "$C")" = 3 ] || note "ics: expected exactly three BEGIN:VEVENT"
    [ "$(grep -c 'RRULE:' "$C")" = 2 ] || note "ics: expected exactly two RRULE lines"
    [ "$(grep -c '^EXDATE;TZID=Europe/Lisbon:20270405T180000' "$C")" = 1 ] || note "ics: expected one EXDATE in Europe/Lisbon"
    [ "$(grep -c '^RELATED-TO;RELTYPE=PARENT:course' "$C")" = 2 ] || note "ics: expected both Group entries to name the Group as parent"
  fi
  grep -q 'type="text/calendar"' ics/build/html/index.html 2>/dev/null \
    || note "ics: index.html carries no text/calendar autodiscovery link"
fi

# ---- iCalendar build failures: each malformed calendar must fail the build
# with the package's own message. One fixture, one `--input case=` per failure.
echo "== ics-fail (each case must fail, with the package's message) =="
for pair in \
  'zoned-until:recurrence rule whose' \
  'no-start:JSCalendar Event with no' \
  'ics-limit:takes no `limit`' \
  'group-no-uid:has no `uid`' \
  'duplicate-uid:is used by more than one calendar component'; do
  c="${pair%%:*}"; msg="${pair#*:}"
  if out="$(rheo compile ics-fail --input "case=$c" 2>&1)"; then
    note "ics-fail $c: build SUCCEEDED, expected it to fail"
  elif ! printf '%s' "$out" | grep -qF "$msg"; then
    note "ics-fail $c: build failed, but not with the package's own message — got:"
    printf '%s\n' "$out"
  fi
done

for d in no-title no-configure override ics ics-fail; do
  rm -rf "$d/build"
done

if [ "$fail" -ne 0 ]; then
  echo "verify: FAILED"
  exit 1
fi
echo "verify OK"
