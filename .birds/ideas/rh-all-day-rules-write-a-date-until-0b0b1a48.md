---
id: rh-all-day-rules-write-a-date-until-0b0b1a48
short-id: 0b
title: All-day rules write a DATE UNTIL
created-at: 2026-12-24T10:45:00+01:00
priority: 1
labels:
- feat-feeds-calendar
- austringer
deps: []
closed: true
closed-at: 2026-12-24T14:14:41+01:00
---
## Goal

An all-day recurring event's `UNTIL` is a DATE, as RFC 5545 3.3.10 requires (`UNTIL` takes `DTSTART`'s value type), even when the JSCalendar `until` is a UTC datetime.

Paths are relative to the rheo project root. Edit `packages/feeds/0.1.2` in place (unreleased).

## Facts

- `packages/feeds/0.1.2/src/lib.typ`, `#let _ics-rrule(r, date-only, who)`: an `until` ending in `Z` is written as a UTC datetime `UNTIL` regardless of `date-only`. With `date-only` true (`DTSTART;VALUE=DATE`), that mixes value types.

## Steps

1. In `_ics-rrule`, when `date-only` is true, write `UNTIL` as `YYYYMMDD` from the `until`'s date part, whether or not it ends in `Z`. Keep the UTC branch for timed starts. Update the function's comment.
2. Add a unit in `test/units.typ`: a weekly Event with `showWithoutTime: true` and `until: "2027-01-01T00:00:00Z"` lowers to `UNTIL=20270101`.

## Touches

Touches: packages/feeds/0.1.2/src/lib.typ, packages/feeds/0.1.2/test/units.typ

## Verify

1. `cd packages/feeds/0.1.2 && just test` prints "units OK".
2. `just verify` there prints "verify OK".