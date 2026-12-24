---
id: rh-feeds-verify-pins-the-ics-build-failures-87bcf303
short-id: 87b
title: Feeds verify pins the ics build failures
created-at: 2026-12-24T16:24:55+01:00
priority: 1
labels:
- feat-feeds-calendar-fixes
- austringer
deps:
- blocked-by:rh-feeds-picks-per-format-defaults-d82578de
closed: true
closed-at: 2026-12-24T16:26:17+01:00
---
## Goal

`@rheo/feeds` 0.1.3's `verify/run.sh` asserts that each iCalendar build failure added in 0.1.3 actually fails the build with the package's own message. Today they are documented only in `test/units.typ`'s header comment, because a Typst panic cannot be asserted from inside Typst; nothing in the suite would notice if one of these asserts were deleted.

The five failures to pin (all in `packages/feeds/0.1.3/src/lib.typ`; read each assert's exact message text there before writing the greps):

1. **zoned local `until`** (case `zoned-until`) — an Event with `timeZone: "Europe/Lisbon"` and a recurrence rule with a local `until` (no `Z`). Find with `rg -n 'use .count.|end .until. in .Z.' packages/feeds/0.1.3/src/lib.typ` (inside `#let _ics-rrule(`).
2. **Event with no `start`** (case `no-start`) — inside `#let _ics-component(` (`rg -n 'Event with no .start.' packages/feeds/0.1.3/src/lib.typ`).
3. **`limit` on an ics feed** (case `ics-limit`) — inside `#let feed(` (`rg -n 'format != "ics" or limit == none' packages/feeds/0.1.3/src/lib.typ`).
4. **Group member with no `uid`** (case `group-no-uid`) — inside `#let _ics-components(`.
5. **duplicate UID** (case `duplicate-uid`) — inside `#let ics(cfg, entries: none)`, the `seen` dictionary loop (`rg -n 'uid not in seen' packages/feeds/0.1.3/src/lib.typ`).

If any of these anchors prints nothing, widen to `packages/feeds/0.1.3` and read the assert near the named function; if the assert is truly absent, report it rather than adding it.

Paths are relative to the rheo project root. Read the "Code Style" section of `CLAUDE.md` first.

## Design (decided)

ONE new fixture directory, `packages/feeds/0.1.3/verify/ics-fail/`, not five: its `content/index.typ` reads `sys.inputs.at("case")` and configures one `format: "ics"` feed whose hand-written source (or the feed call itself, for case 3) is malformed in the way that case names. rheo passes project inputs with `--input KEY=VALUE` (values are strings), so `run.sh` builds it as `rheo compile ics-fail --input case=<name>` once per case. Pass `content: none` explicitly in the fixture's `feed(...)` call so it does not depend on the default.

Copy the existing pattern:

- Fixture shape: `packages/feeds/0.1.3/verify/ics/` (`rheo.toml` + `content/index.typ`). The new `rheo.toml` must keep the `[packages.rheo]` table with `path = "../../../.."` exactly as `verify/ics/rheo.toml` has it, so the fixture builds this checkout's package.
- Must-fail row: `rg -n 'no-title \(must fail\)' packages/feeds/0.1.3/verify/run.sh` (~line 28): `if out="$(rheo compile no-title 2>&1)"; then note "...SUCCEEDED..."; elif ! printf '%s' "$out" | grep -qF "<message>"; then note "...not with the package's own message — got:"; printf '%s\n' "$out"; fi`. Loop that over the five `case:message-fragment` pairs. Grep a short fragment of each message that does not depend on the entry name, so line-wrapping in Typst's error output cannot break it.
- Both `for d in no-title no-configure override ics; do rm -rf "$d/build"` loops (start and end of `run.sh`, ~lines 19 and 139) gain `ics-fail`.
- `verify/EXPECTED.md`: add a `## iCalendar build failures` section after `## iCalendar` (~line 270), one line per case with the expected message, ending `PASS — pinned by verify/run.sh`, in the style of `## Row 4`.

## Steps

1. Create `verify/ics-fail/rheo.toml` and `verify/ics-fail/content/index.typ` per Design. Make each case a branch of one `if`/`else if` chain on `case`, with a final `else` that panics naming the unknown case.
2. Add the loop to `verify/run.sh` after the existing ics row, and `ics-fail` to both cleanup loops.
3. Add the EXPECTED.md section.

## Non-goals

- Do not change `src/lib.typ`, its messages, or `test/units.typ`.
- Do not add a fixture for any failure other than the five above.

Touches: packages/feeds/0.1.3/verify/ics-fail/, packages/feeds/0.1.3/verify/run.sh, packages/feeds/0.1.3/verify/EXPECTED.md

## Verify

1. With rheo >= 0.6.4 on `PATH` (fixtures resolve `@rheo/feeds` through `[packages.rheo] path`, i.e. the flight's own copy): `cd packages/feeds/0.1.3 && just verify` prints `verify OK` and no `FAIL` line.
2. `cd packages/feeds/0.1.3/verify && rheo compile ics-fail --input case=no-start` exits non-zero (spot-check one case by hand).
3. `cd packages/feeds/0.1.3 && just test` still prints `units OK`.