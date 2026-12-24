---
id: rh-feeds-lowers-jscalendar-recurrence-ada0c4c6
short-id: ada
title: Feeds lowers JSCalendar recurrence, groups and zones
created-at: 2026-12-24T10:08:45+01:00
priority: 2
labels:
- feat-feeds-calendar
deps:
- blocked-by:rh-feeds-writes-icalendar-af3b10e6
- blocked-by:rh-feeds-fixtures-build-the-in-tree-version-d832a612
closed: true
closed-at: 2026-12-24T10:41:09+01:00
---
## Goal

`@rheo/feeds`'s `format: "ics"` lowers the rest of the JSCalendar a rookery project produces: recurrence rules, excluded occurrences, time zones, relations, and `Group` objects (a course is a Group of weekly meeting Events, dated week Events and assignment Tasks). After this, any JSCalendar object `@rookery/events` emits reaches a calendar app intact.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`. Precondition: the bird "Feeds writes iCalendar" has landed: `feeds/0.1.2/` exists and `rg -nF '#let ics(cfg' feeds/0.1.2/src/lib.typ` gives one hit. If not, stop and report. Edit `feeds/0.1.2` in place (it is unreleased until tagged; check `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.2/feeds-0.1.2.tar.gz` returns 404 first, and stop and report if it returns 200).

## The lowering

| JSCalendar | iCalendar |
| --- | --- |
| `recurrenceRules[]` (each `{frequency, interval?, byDay?: [{day}], byHour?, byMinute?, until?, count?}`) | one `RRULE` per rule: `FREQ=<FREQUENCY upper>`, `INTERVAL`, `BYDAY=MO,WE` (from each `day`, upper-cased; a `nthOfPeriod` becomes the numeric prefix, e.g. `-1FR`), `BYHOUR`, `BYMINUTE`, `UNTIL` (written in the same form as `DTSTART`), `COUNT` |
| `recurrenceOverrides` key -> `{excluded: true}` | `EXDATE` with the key's date, written in the same form as `DTSTART` |
| `recurrenceOverrides` key -> other patch | a second component with the same `UID` and `RECURRENCE-ID:<key>`, carrying the patched `start`, `duration`, `title`, `locations`; unknown patch keys fail the build naming them |
| `timeZone` | `;TZID=<zone>` on `DTSTART`, `DUE`, `RECURRENCE-ID`, `EXDATE` and `UNTIL`-bearing dates; no `VTIMEZONE` |
| `relatedTo` id -> `{relation: {parent: true}}` etc. | `RELATED-TO;RELTYPE=PARENT:<id>` (`child` -> `CHILD`, `next`/`first`/other -> `SIBLING`; none set -> plain `RELATED-TO:<id>`) |
| `@type: "Group"` with `entries[]` | each entry lowered as its own component; the Group's `title` is added to each entry's `CATEGORIES`, and the Group's `uid` as `RELATED-TO;RELTYPE=PARENT` unless the entry already names a parent |

`VTIMEZONE` is omitted on purpose: RFC 5545 asks for one per `TZID`, but Google Calendar, Apple Calendar and Thunderbird all resolve an IANA `TZID` without it, and generating zone rules in Typst is out of reach. Say so in one readme sentence.

## Steps

1. In `feeds/0.1.2/src/lib.typ`, extend the `ics` lowering with the table above (helpers beside the existing `_ics-*` ones). Accept `Group` where the earlier bird rejected it.
2. Fix two gaps in the lowering that landed with `format: "ics"`: in `_ics-date` (`rg -nF '#let _ics-date(' feeds/0.1.2/src/lib.typ`), a value with no time part (`YYYY-MM-DD`) passed without `showWithoutTime` currently comes out as `20270304` with no `T`, which is malformed; write it as `;VALUE=DATE:` instead. In the component builder, clamp or reject `priority` outside 0-9 (RFC 5545 `PRIORITY` is 0-9), failing the build naming the entry.
3. Tests in `test/units.typ`: a date-only `start` without `showWithoutTime` gives `DTSTART;VALUE=DATE:...`; a weekly Event with `byDay` mo and we and `until` gives `RRULE:FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=...`; an excluded override gives one `EXDATE`; `timeZone: "Europe/Lisbon"` gives `DTSTART;TZID=Europe/Lisbon:...`; a Group of one Event and one Task gives one `VEVENT` and one `VTODO`, each with the group's title in `CATEGORIES`; a patch override gives a second `VEVENT` with `RECURRENCE-ID`.
4. Extend `verify/ics/` with one recurring Event and one Group, and its `run.sh` row with `grep -c 'RRULE:'` and `grep -c 'BEGIN:VEVENT'` counts. Update `verify/EXPECTED.md`.
5. Readme "Calendars" section: add the table rows and the `VTIMEZONE` sentence.

## Non-goals

- No `VTIMEZONE`, `VALARM`, `METHOD`.
- No expansion of recurrence into occurrences (calendar apps do that).

## Touches

Touches: feeds/0.1.2/src/lib.typ, feeds/0.1.2/test/units.typ, feeds/0.1.2/verify/ics/, feeds/0.1.2/verify/run.sh, feeds/0.1.2/verify/EXPECTED.md, feeds/0.1.2/readme.md

## Verify

1. `cd feeds/0.1.2 && just test` prints "units OK".
2. With rheo >= 0.6.0 on `PATH`: `cd feeds/0.1.2 && just verify` reports no `FAIL:` line.