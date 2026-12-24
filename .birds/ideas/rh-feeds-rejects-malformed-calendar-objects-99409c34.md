---
id: rh-feeds-rejects-malformed-calendar-objects-99409c34
short-id: '99'
title: Feeds rejects malformed calendar objects
created-at: 2026-12-24T16:17:41+01:00
priority: 2
labels:
- feat-feeds-calendar-fixes
deps:
- blocked-by:rh-feeds-ignores-vendor-keys-in-rules-e3a3f89e
closed: true
closed-at: 2026-12-24T16:21:56+01:00
---
## Goal

The `@rheo/feeds` 0.1.3 `ics` serializer fails the build, naming the entry, on three malformed inputs it currently lets through or reports unhelpfully:

1. **An Event with no `start`.** Today it writes a `VEVENT` with no `DTSTART` (confirmed at filing: `BEGIN:VEVENT / UID / SUMMARY:no start / END:VEVENT`). RFC 5545 requires `DTSTART` in a `VEVENT` when the calendar has no `METHOD` (feeds never writes one), and RFC 8984 makes `start` mandatory on an Event. A Task may still omit both `start` and `due`.
2. **A Task `progress` value outside the five JSCalendar values** (`needs-action`, `in-process`, `completed`, `cancelled`, `failed`). Today an unknown value is silently dropped (no `STATUS`), while an unknown rule key fails the build — inconsistent with the package's fail-loud rule.
3. **A recurrence rule with no `frequency`.** Today it panics with Typst's raw missing-field error rather than a message naming the entry.

Also an Event `status` outside `confirmed`, `tentative`, `cancelled` fails the same way (today it is upper-cased into an invalid `STATUS`).

Paths are relative to the rheo project root. This bird edits `packages/feeds/0.1.3` (created by the earlier bird "Feeds 0.1.3 writes a UTC UNTIL for zoned rules"; if it does not exist, stop and report). Read the "Code Style" section of `CLAUDE.md` first. Match the existing assert style: `assert(cond, message: "@rheo/feeds: entry '" + who + "' ...")`.

## Facts (anchors run at filing against 0.1.2; same text in 0.1.3)

- `rg -n 'let task = kind == "Task"' packages/feeds/0.1.3` — one hit, in `#let _ics-component(` (~line 1634); its signature is `_ics-component(c, e, who, uid, group: none, rid: none)`, and `who` names the object in failure messages. The `DTSTART` line is `if "start" in c { lines.push(_ics-date("DTSTART"` (~line 1648).
- `rg -n '_ics-progress.at\(c.progress' packages/feeds/0.1.3` — one hit (~line 1660), followed by `if st != none { lines.push("STATUS:" + st) }`; the Event branch below it is `lines.push("STATUS:" + upper(c.status))`.
- `rg -n '"FREQ=" \+ upper\(r.frequency\)' packages/feeds/0.1.3` — one hit, in `#let _ics-rrule(` (~line 1569).
- Override components are built by `_ics-component` recursing with `rid:` set, from a copy of the object whose `start` is replaced by the override key, so an Event override always has a `start`; the new check applies uniformly.
- Panics cannot be asserted in `test/units.typ`; its header comment (~lines 15-48) documents panic paths — add each new one there. The readme `## Calendars` section has a sentence listing what fails the build (`Any other \`@type\`, a \`priority\` outside 0-9, ...`).

## Steps

1. In `_ics-component`, for an Event (`not task`), assert `"start" in c` with a message saying a JSCalendar Event needs `start` and iCalendar needs `DTSTART`.
2. Replace the silent `if st != none` drop with an assert that `c.progress` is a key of `_ics-progress`, message listing the five values.
3. Assert an Event `status` is one of `confirmed`, `tentative`, `cancelled` before upper-casing.
4. In `_ics-rrule`, assert `"frequency" in r` before building `FREQ=`, message naming the entry (`who`).
5. Add the four panic paths to `test/units.typ`'s header comment, and extend the readme's "fail the build" sentence with them.

## Non-goals

- Do not require `start` or `due` on a Task.
- Do not validate `frequency`'s value beyond presence (iCalendar clients reject a bad one) unless it is a one-line `in (...)` check — keep it to presence if in doubt.
- Do not change output for any valid input.

Touches: packages/feeds/0.1.3/src/lib.typ, packages/feeds/0.1.3/test/units.typ, packages/feeds/0.1.3/readme.md

## Verify

1. `cd packages/feeds/0.1.3 && just test` prints `units OK` (existing valid-input assertions still pass).
2. Manually confirm one failure: create `packages/feeds/0.1.3/probe.typ` containing
   `#import "/src/lib.typ": ics, feed` then `#let cfg = feed(title: "T", base-url: "https://x.org", sources: (c => (),), content: none, format: "ics", path: "c.ics")` then `#ics(cfg, entries: ((title: "E", url: "https://x.org/e", updated: datetime(year: 2027, month: 1, day: 1), calendar: ("@type": "Event")),))`,
   run `cd packages/feeds/0.1.3 && typst compile --features html --root . probe.typ /tmp/probe.pdf`, see an error mentioning `start`, then delete `probe.typ`.