---
id: rh-feeds-requires-stable-unique-uids-5da52343
short-id: 5d
title: Feeds requires stable unique UIDs
created-at: 2026-12-24T16:17:41+01:00
priority: 2
labels:
- feat-feeds-calendar-fixes
deps:
- blocked-by:rh-feeds-rejects-limit-on-ics-feeds-932bda96
closed: true
closed-at: 2026-12-24T16:24:02+01:00
---
## Goal

`@rheo/feeds` 0.1.3's `ics` serializer produces stable, unique `UID`s.

1. **Group members must carry their own `uid`.** Today a member of a JSCalendar `Group` without a `uid` gets `<group uid>/<index>`. Reordering the Group renumbers every later member, and a subscribed calendar sees that as deletions plus brand-new events (losing any user alarms/notes). Decision: fail the build when a Group member has no `uid`, naming the entry and member index. (A title- or start-derived UID was rejected: titles and starts are exactly what authors edit.)
2. **Duplicate UIDs fail the build.** Two components with the same `UID` and no `RECURRENCE-ID` are one event to a client, so one silently disappears. `ics(...)` should assert that every base component's UID (overrides, which share their parent's UID on purpose, excluded) is unique across the whole calendar, naming the duplicated UID.
3. **Document the Group parent.** Group members get `RELATED-TO;RELTYPE=PARENT:<group uid>`, but no component with that UID exists (iCalendar has no group component). Clients ignore the dangling reference; the readme should say so rather than leave it looking like an oversight.

Paths are relative to the rheo project root. This bird edits `packages/feeds/0.1.3` (created by the earlier bird "Feeds 0.1.3 writes a UTC UNTIL for zoned rules"; if it does not exist, stop and report). Read the "Code Style" section of `CLAUDE.md` first.

## Facts (anchors run at filing against 0.1.2; same text in 0.1.3)

- `rg -n 'group.uid \+ "/" \+ str\(i\)' packages/feeds/0.1.3` — one hit in `src/lib.typ`, inside `#let _ics-components(e)` (~line 1729), in the `for (i, x) in c.at("entries"` loop, as the `uid` argument to `_ics-component`. A non-Group calendar's UID is `c.at("uid", default: e.id)` (the feed entry's id, which is unique after `resolve-entries` dedupes by id) — keep that default.
- `rg -n '#let ics\(cfg, entries: none\)' packages/feeds/0.1.3` (~line 1738): builds `lines` with `for e in entries { lines += _ics-components(e) }`. Components return flat arrays of content lines, so the cleanest uniqueness check collects UIDs as components are built rather than re-parsing lines — e.g. have `_ics-components` also return its base UIDs, or compute the UID list in `ics` from each entry's calendar with the same defaults. Pick whichever keeps one source of truth for the defaults; do not duplicate the default-UID logic in two places.
- Readme `## Calendars` table: the Group row (`rg -n '\| .@type: "Group".' packages/feeds/0.1.3/readme.md`, ~line 326) says `an entry without a uid gets <group uid>/<index>`.
- `verify/ics/content/index.typ`'s Group members already have `uid`s (`course/meeting`, `course/essay`), so the fixture keeps building. Check `test/units.typ` for any Group test relying on the index default (`rg -n '/0\|/1' packages/feeds/0.1.3/test/units.typ`) and give those members explicit `uid`s.

## Steps

1. In `_ics-components`, replace the index default with an assert that `"uid" in x`, message naming the entry and member index and saying a stable `uid` is needed so calendars can track the member across rebuilds.
2. In `ics(...)`, assert no two base components share a UID (see Facts for how to collect them), message naming the UID.
3. Readme Group row: say a member must have a `uid`; add that duplicate UIDs fail the build to the `## Calendars` failure sentence; add one sentence that the Group's `uid` appears only as members' `RELATED-TO` parent, with no component of its own.
4. Update `test/units.typ`: fix any test relying on the index default; add a test that two members with explicit distinct uids both appear. Add the two new panic paths to the header comment list.

## Non-goals

- Do not emit a component for the Group itself.
- Do not change the non-Group UID default.

Touches: packages/feeds/0.1.3/src/lib.typ, packages/feeds/0.1.3/test/units.typ, packages/feeds/0.1.3/readme.md

## Verify

1. `cd packages/feeds/0.1.3 && just test` prints `units OK`.
2. `rg -n 'str\(i\)' packages/feeds/0.1.3/src/lib.typ` no longer shows a UID built from the index (it may still appear in a failure message).
3. With rheo >= 0.6.4 on `PATH`: `cd packages/feeds/0.1.3 && just verify` prints no `FAIL` line.