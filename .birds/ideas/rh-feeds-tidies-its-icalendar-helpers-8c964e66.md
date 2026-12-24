---
id: rh-feeds-tidies-its-icalendar-helpers-8c964e66
short-id: 8c
title: Feeds tidies its iCalendar helpers
created-at: 2026-12-24T16:17:41+01:00
priority: 1
labels:
- feat-feeds-calendar-fixes
deps:
- blocked-by:rh-feeds-picks-per-format-defaults-d82578de
closed: true
closed-at: 2026-12-24T16:26:01+01:00
---
## Goal

Three small cleanups in `@rheo/feeds` 0.1.3's iCalendar code in `packages/feeds/0.1.3/src/lib.typ`:

1. **`_ics-fold` resets `limit` pointlessly.** It declares `let limit = 75` and then, inside the loop, sets `limit = 75` again; the value never changes. Inline the constant 75 and delete the variable.
2. **Dead `date-only` check in `_ics-rrule`.** In the `until` handling, the third branch (reached only when `date-only` is false) still tests `if date-only or ...` and passes `date-only` to `_ics-value`. An earlier bird ("Feeds 0.1.3 writes a UTC UNTIL for zoned rules") rewrites that branch and may already have removed this — if no `date-only` test remains inside the non-date-only branch, skip this item and say so.
3. **A participant name containing `"` gives an invalid `CN`.** `ATTENDEE;CN=...` quotes the name only when it contains `,`, `;` or `:`, stripping `"` inside the quoted form. RFC 5545 forbids `"` in any parameter value, quoted or not, so a name like `Ada "the Countess" Lovelace` with no `,;:` is written raw with its quotes — invalid. Fix: always strip `"` from the name, then quote when it contains `,`, `;` or `:`. Also strip CR/LF characters from the name (a parameter value cannot contain them).

Paths are relative to the rheo project root. If `packages/feeds/0.1.3/` does not exist, stop and report. Read the "Code Style" section of `CLAUDE.md` first.

## Facts (anchors run at filing against 0.1.2; same text in 0.1.3, modulo earlier birds)

- `rg -n '#let _ics-fold\(' packages/feeds/0.1.3` — one hit (~line 1482); `rg -n '^      limit = 75' packages/feeds/0.1.3/src/lib.typ` is the in-loop reset (~line 1493).
- `rg -n '#let _ics-rrule\(' packages/feeds/0.1.3` (~line 1561), `until` handling from `if "until" in r {`.
- `rg -n 'let cn = if name.contains' packages/feeds/0.1.3` — one hit, inside `#let _ics-component(` in the `participants` loop (~line 1672).

## Steps

1. `_ics-fold`: remove the `limit` variable, use 75 directly in the comparison.
2. `_ics-rrule`: remove any `date-only` test that cannot be true in its branch (item 2).
3. CN: compute `let name = p.at("name", default: id).replace("\"", "").replace("\r", "").replace("\n", "")`, then quote if it contains `,`, `;` or `:`.
4. Unit test in `test/units.typ` via `_ics1`: a participant `(name: "Ada \"the Countess\" Lovelace", email: "ada@example.org")` gives `ATTENDEE;CN=Ada the Countess Lovelace:mailto:ada@example.org`. Existing fold tests must still pass.

## Non-goals

- Do not map participant roles to `ORGANIZER`.
- No behaviour change beyond the CN fix.

Touches: packages/feeds/0.1.3/src/lib.typ, packages/feeds/0.1.3/test/units.typ, packages/feeds/0.1.3/readme.md

## Verify

1. `cd packages/feeds/0.1.3 && just test` prints `units OK`.
2. `rg -n 'limit = 75' packages/feeds/0.1.3/src/lib.typ` prints nothing.

## Added during the run: a fixed-offset override test

Feeds 0.1.3 now converts `Etc/GMT±N` zones (helper `_ics-zone` in `src/lib.typ`, find with `rg -n "#let _ics-zone" packages/feeds/0.1.3`). Recurrence-override components inherit the parent's `timeZone`, but no unit covers a zoned override in a fixed-offset zone, and `@rookery` maps its `AoE` zone to `Etc/GMT+12`, so it is a real input. Add one `_ics1` assertion in `test/units.typ`: an Event with `timeZone: "Etc/GMT+12"`, `start: "2027-03-03T10:00:00"`, a weekly rule with `count: 4`, and `recurrenceOverrides: ("2027-03-10T10:00:00": (title: "Moved"))` contains `RECURRENCE-ID;TZID=Etc/GMT+12:20270310T100000` and `SUMMARY:Moved`. Copy the shape of the existing `RECURRENCE-ID;TZID=Europe/Lisbon:20270310T100000` assertion (`rg -n "RECURRENCE-ID;TZID=Europe/Lisbon" packages/feeds/0.1.3/test/units.typ`).

## Added during the run: name both entries in the duplicate-UID failure

`ics(...)` asserts no two base components share a UID, keeping a `seen` dictionary (`rg -n "uid not in seen" packages/feeds/0.1.3/src/lib.typ`, inside `#let ics(cfg, entries: none)`). Its message names the UID and the LATER entry only, so an author must hunt for the first one. Store the first entry's title as the `seen` value (instead of `true`) and name both entries in the message. Keep the message's existing wording otherwise, since a `verify/run.sh` row may grep a fragment of it.

## Added during the run: content wording after the `auto` default

`feed(...)` now defaults `content` to `auto`, which becomes `none` for `"json"` and `"ics"`. Two texts still read as though authors must write `content: none`:

- The two asserts `rg -n "requires .content: none." packages/feeds/0.1.3/src/lib.typ` (two hits, inside `#let feed(`, for json and ics): append to each message that leaving `content` out gives `none`. Keep the existing leading text, since `verify/run.sh` may grep it.
- `packages/feeds/0.1.3/readme.md`, the JSON limitation bullet (`rg -n "something you acknowledge" packages/feeds/0.1.3/readme.md`, one hit): reword it so it says JSON carries no content and `content` defaults to `none` for it, so an explicit non-`none` value is the only way to hit the assert.

This addition also touches `packages/feeds/0.1.3/readme.md`.