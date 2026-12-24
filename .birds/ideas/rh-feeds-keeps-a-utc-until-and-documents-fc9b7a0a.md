---
id: rh-feeds-keeps-a-utc-until-and-documents-fc9b7a0a
short-id: fc9
title: Feeds keeps a UTC UNTIL and documents Group zones
created-at: 2026-12-24T10:42:33+01:00
priority: 1
labels:
- feat-feeds-calendar
- austringer
deps:
- blocked-by:rh-subscribe-modal-offers-a-calendar-1c9d22ef
closed: true
closed-at: 2026-12-24T10:44:47+01:00
---
## Goal

`@rheo/feeds`' iCalendar lowering is honest about zones: an `UNTIL` already in UTC stays UTC, and the readme says what a Group's own `timeZone` and `description` do.

Paths are relative to the rheo project root. Edit `packages/feeds/0.1.2` in place (unreleased). Read the repo's CLAUDE.md comment rules first.

## Facts

- `packages/feeds/0.1.2/src/lib.typ`, `#let _ics-rrule(r, date-only, who)` (~line 1548): `UNTIL` is written via `_ics-value(u, date-only)`, which writes local form. RFC 5545 3.3.10: when `DTSTART` has a `TZID`, `UNTIL` MUST be UTC. Typst has no zone rules, so a local `until` cannot be converted.
- Same file, `#let _ics-components(e)` (~line 1696): a Group's own `timeZone` is ignored; each entry uses only its own. RFC 8984 does not define inheritance from a Group, so this stays, but it is undocumented.
- `packages/feeds/0.1.2/readme.md`, "Calendars" table row `| \`description\` | \`DESCRIPTION\` (default: the entry's \`summary\`) |` (~line 306): untrue for Group entries, which deliberately get no summary fallback.

## Steps

1. In `_ics-rrule`, when `r.until` ends in `Z`, write it verbatim as a UTC `UNTIL` (`YYYYMMDDTHHMMSSZ`) regardless of `DTSTART`'s form. Otherwise keep today's behaviour. Update the comment above the function to say both cases and that a zoned `DTSTART` with a local `until` is outside RFC 5545 because Typst cannot convert zones.
2. In the readme's Calendars section: qualify the `description` row ("not for Group entries"), and add one sentence saying a Group's `timeZone` is not inherited, so each entry names its own.
3. Add a unit in `test/units.typ`: a zoned weekly Event with `until: "2027-01-01T00:00:00Z"` lowers to `UNTIL=20270101T000000Z`.

## Non-goals

- No zone conversion, no `VTIMEZONE`.

## Touches

Touches: packages/feeds/0.1.2/src/lib.typ, packages/feeds/0.1.2/readme.md, packages/feeds/0.1.2/test/units.typ

## Verify

1. `cd packages/feeds/0.1.2 && just test` prints "units OK".
2. `just verify` there prints "verify OK".