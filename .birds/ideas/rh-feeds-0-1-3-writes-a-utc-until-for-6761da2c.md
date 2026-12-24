---
id: rh-feeds-0-1-3-writes-a-utc-until-for-6761da2c
short-id: '676'
title: Feeds 0.1.3 writes a UTC UNTIL for zoned rules
created-at: 2026-12-24T16:17:41+01:00
priority: 3
labels:
- feat-feeds-calendar-fixes
deps: []
closed: true
closed-at: 2026-12-24T16:19:47+01:00
---
## Goal

Cut `@rheo/feeds` 0.1.3 (0.1.2 is released and frozen), and make the `ics` serializer stop writing an invalid `RRULE` for a recurring object that has a `timeZone`.

Today a zoned event whose recurrence rule has a local `until` (no trailing `Z` — which is the normal JSCalendar form, RFC 8984 types `until` as a LocalDateTime) lowers to:

```
DTSTART;TZID=Europe/Lisbon:20270301T180000
RRULE:FREQ=WEEKLY;UNTIL=20270628T180000
```

RFC 5545 §3.3.10 says that when `DTSTART` carries a `TZID`, `UNTIL` MUST be a UTC value (`...Z`). Clients handle the invalid form inconsistently (end early, run forever, or reject). Typst has no time-zone database, so feeds cannot convert an arbitrary IANA zone. The decided behaviour:

- **UTC-like zones are written as UTC.** When `timeZone` is one of `"UTC"`, `"Etc/UTC"`, `"Etc/UCT"`, `"UCT"`, `"Etc/GMT"`, `"GMT"`, `"Etc/Zulu"`, `"Zulu"`, every date-time property (`DTSTART`, `DUE`, `RECURRENCE-ID`, `EXDATE`) is written with a trailing `Z` and NO `;TZID=`, and a local `until` is written as `UNTIL=<value>Z`. (Today `"Etc/UTC"` produces `DTSTART;TZID=Etc/UTC:20270301T180000`.)
- **Fixed-offset `Etc/GMT±N` zones convert exactly.** These are POSIX-signed: `Etc/GMT+12` is UTC−12, so UTC = local + 12 hours; `Etc/GMT-5` is UTC+5, so UTC = local − 5 hours. `DTSTART` keeps its `;TZID=Etc/GMT+12` (valid), and a local `until` is converted to UTC with that arithmetic and written with `Z`. `@rookery` maps its `AoE` zone to `Etc/GMT+12`, so this is a real input.
- **Any other zone with a local `until` fails the build**, naming the entry, with a message saying an RRULE `until` in a zoned object must end in `Z` or the rule should use `count`, because feeds has no time-zone rules to convert a local time. A zoned rule with `count`, with no end, or with a `Z` `until` keeps working exactly as today.
- Date-only (`showWithoutTime` / no time part) objects are unchanged: they already get a DATE `UNTIL` and carry no `TZID`.

A separate bird in the rookery repo makes `@rookery/events` emit `count` instead of a local `until` for zoned rules, so rookery output does not trip the new failure.

Paths are relative to the rheo project root. Read the "Code Style" section of `CLAUDE.md` (comments earn their place; terse and DRY) and `packages/CLAUDE.md` before starting.

## Facts (anchors run at filing against `packages/feeds/0.1.2`; after step 1 the same text is in `packages/feeds/0.1.3`)

- `packages/Justfile` has a `bump PKG OLD NEW` recipe (`rg -n 'bump PKG OLD NEW' packages/Justfile`, one hit, ~line 104). Read the comment above it and `just --list` before running. It copies `<pkg>/<old>/` to `<pkg>/<new>/`, rewrites the versions the package writes by hand, and PRINTS sibling pins rather than rewriting them. `check-versions:` (~line 44) validates the result.
- `rg -n '#let _ics-date\(' packages/feeds` — one hit in `src/lib.typ` (~line 1519). Writes one date property: DATE, `;TZID=<tz>:` local, or bare (keeps a `Z`).
- `rg -n '#let _ics-rrule\(' packages/feeds` — one hit (~line 1561), signature `_ics-rrule(r, date-only, who)`. Its until handling starts at `if "until" in r {` (~line 1581): branch 1 `if date-only` (DATE UNTIL), branch 2 `else if r.until.ends-with("Z")` (verbatim UTC), branch 3 `else { let u = if date-only or ...` (local; this is the branch that writes the invalid value). It does not currently receive `tz`.
- `rg -n 'let tz = c.at\("timeZone"' packages/feeds` — one hit, inside `#let _ics-component(` (~line 1635). The call `_ics-rrule(r, ref-date, who)` is in the same function, in the `for r in c.at("recurrenceRules"` loop.
- `rg -n '#let _ics-value\(' packages/feeds` — formats `YYYYMMDD` / `YYYYMMDDTHHMMSS[Z]` from a JSCalendar string.
- Tests: `packages/feeds/0.1.2/test/units.typ`, top-level `#assert(..)`; the ics helper is `#let _ics1(` (~line 1506). `rg -n 'UNTIL=20270531T235959' packages/feeds` (~line 1528) is a floating (no zone) rule and must keep passing. Panics cannot be asserted in units.typ; the header comment (~lines 15-48) lists panic paths as documentation — add the new one there.
- Verify fixture `packages/feeds/0.1.2/verify/ics/content/index.typ`: the "Reading group" event has `timeZone: "Europe/Lisbon"` (~line 27) and `until: "2027-06-28T18:00:00"` (~line 28) — exactly the case that will now fail. `verify/run.sh` asserts "two RRULE" for this fixture and has no `UNTIL` assertion.
- Readme: `rg -n '## Calendars' packages/feeds` (~line 300). The mapping table has a `timeZone` row and a `recurrenceRules[]` row (the latter says `UNTIL (UTC when until ends in Z, otherwise in DTSTART's form, without TZID)`), and a paragraph starting `No \`VTIMEZONE\` is written` (~line 343).

## Steps

1. From `packages/`, run `just bump feeds 0.1.2 0.1.3`. Repin to 0.1.3 anything it prints that lives inside `feeds/0.1.3/` (readme imports, doc-comment imports such as the `emit` example, `.marrow.typ`, demo and verify fixtures). Do not edit `feeds/0.1.2/` at all. Every later edit is in `packages/feeds/0.1.3/`.
2. In `src/lib.typ`, add a small helper that classifies a `timeZone` string: UTC-like (the list in Goal), a fixed offset (`Etc/GMT+N` / `Etc/GMT-N`, N an integer 0-14, returning the hours to ADD to local time to get UTC: `+N` for `Etc/GMT+N`, `-N` for `Etc/GMT-N`), or other. One helper, used by both steps 3 and 4.
3. `_ics-date`: when the zone is UTC-like and the value is a date-time without `Z`, write `prop:<value>Z` with no `TZID`. Other behaviour unchanged.
4. `_ics-rrule`: pass `tz` in from `_ics-component`. Replace branch 3 of the until handling: no `tz` → today's floating behaviour (keep appending `T23:59:59` to a bare date); UTC-like → write the local value with `Z`; fixed offset → parse the local `until` into a Typst `datetime`, add `duration(hours: <offset>)`, write as `YYYYMMDDTHHMMSSZ`; other zone → `assert(false, message: ...)` naming the entry (`who`) and saying to end `until` in `Z` or use `count`. Delete the dead `date-only or` in branch 3 (date-only is always false there).
5. Unit tests in `test/units.typ` (via `_ics1`): `timeZone: "Etc/UTC"` with `start: "2027-03-01T18:00:00"` gives `DTSTART:20270301T180000Z` and no `TZID`; the same with a local `until: "2027-06-28T18:00:00"` gives `UNTIL=20270628T180000Z`; `timeZone: "Etc/GMT+12"` with `until: "2027-06-28T23:59:59"` gives `DTSTART;TZID=Etc/GMT+12:` and `UNTIL=20270629T115959Z`; `timeZone: "Etc/GMT-5"` with `until: "2027-06-28T03:00:00"` gives `UNTIL=20270627T220000Z`; a `Europe/Lisbon` rule with `count: 5` and one with `until: "2027-06-28T17:00:00Z"` still lower. Add the new panic (zoned local `until`) to the header comment list.
6. Verify fixture: in `verify/ics/content/index.typ` change the Reading group's `until: "2027-06-28T18:00:00"` to `count: 17`, so the fixture still has two RRULEs and builds. Update `verify/EXPECTED.md`'s `## iCalendar` section if it describes the until.
7. Readme `## Calendars`: update the `timeZone` row and the `UNTIL` part of the `recurrenceRules[]` row to state the three cases above, and add one sentence after the `No VTIMEZONE` paragraph saying why a zoned local `until` fails (no zone rules in Typst; use `count` or a `Z` until).

## Non-goals

- Do not write `VTIMEZONE` components and do not add a time-zone table beyond the UTC-like list and `Etc/GMT±N` arithmetic.
- Do not change `DTSTART`'s `TZID` for any non-UTC-like zone.
- Do not touch vendor keys, validation of other fields, `limit`, UIDs or `feed(...)` defaults — those are separate birds that fly after this one.
- Do not edit anything under `packages/feeds/0.1.2/` or `packages/feeds/0.1.1/`.

Touches: packages/feeds/0.1.3/ (new, via just bump), packages/feeds/0.1.3/src/lib.typ, packages/feeds/0.1.3/test/units.typ, packages/feeds/0.1.3/verify/ics/content/index.typ, packages/feeds/0.1.3/verify/EXPECTED.md, packages/feeds/0.1.3/readme.md

## Verify

1. `cd packages/feeds/0.1.3 && just test` prints `units OK`.
2. `cd packages && just check-versions` succeeds.
3. With rheo >= 0.6.4 on `PATH`: `cd packages/feeds/0.1.3 && just verify` prints no `FAIL` line and `just check` passes. (Fixtures resolve `@rheo/feeds` through `[packages.rheo] path` in their own `rheo.toml`, pointing at this checkout, so the flight's edits are what they build.)
4. `rg -n '0\.1\.2' packages/feeds/0.1.3` shows no stale import of `@rheo/feeds:0.1.2`.