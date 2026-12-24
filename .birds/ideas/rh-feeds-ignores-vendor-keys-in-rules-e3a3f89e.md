---
id: rh-feeds-ignores-vendor-keys-in-rules-e3a3f89e
short-id: e3
title: Feeds ignores vendor keys in rules
created-at: 2026-12-24T16:17:41+01:00
priority: 3
labels:
- feat-feeds-calendar-fixes
deps:
- blocked-by:rh-feeds-0-1-3-writes-a-utc-until-for-6761da2c
closed: true
closed-at: 2026-12-24T16:20:53+01:00
---
## Goal

The `@rheo/feeds` 0.1.3 `ics` serializer ignores JSCalendar vendor-extension keys inside recurrence rules and recurrence-override patches, instead of failing the build on them.

RFC 8984 allows vendor properties anywhere, named with a `:` (e.g. `"example.com:color"`). The readme's mapping table already promises `keys containing ':' | dropped`, but two allowlist checks reject them: a rule with `"example.com:x": 1` currently fails with `@rheo/feeds: entry 'E' has a recurrence rule with keys the ics format cannot lower: example.com:x.` (confirmed at filing). Top-level object keys are already ignored (the serializer only reads known keys), so only these two checks need changing.

Paths are relative to the rheo project root. This bird edits `packages/feeds/0.1.3`, which an earlier bird ("Feeds 0.1.3 writes a UTC UNTIL for zoned rules") creates by copying 0.1.2 — if `packages/feeds/0.1.3/` does not exist, stop and report. Read the "Code Style" section of `CLAUDE.md` first.

## Facts (anchors run at filing against 0.1.2; same text in 0.1.3)

- `rg -n 'let unknown = r.keys\(\)' packages/feeds/0.1.3` — one hit in `src/lib.typ`, inside `#let _ics-rrule(` (~line 1562): `r.keys().filter(k => k not in _ics-rule-keys)`.
- `rg -n 'let unknown = patch.keys\(\)' packages/feeds/0.1.3` — one hit, inside `#let _ics-component(`, in the `recurrenceOverrides` loop (~line 1687): `patch.keys().filter(k => k not in _ics-patch-keys)`.
- Readme row: `rg -n '\| keys containing' packages/feeds/0.1.3` (~line 334).

## Steps

1. In both filters, also exclude keys that contain `":"`, i.e. `filter(k => k not in _ics-rule-keys and not k.contains(":"))` and the same for patches. If you add a shared helper, it is one line used by both.
2. In the override path, make sure a vendor key in a patch is not copied into the override component: the loop that builds the override (`for (k, v) in patch { if k != "excluded" { o.insert(k, v) } }`) inserts every patch key — skip keys containing `:` there too. Rule keys are only read by name, so nothing else is needed for rules.
3. Unit tests in `test/units.typ` (use the existing `_ics1` helper): a weekly rule with an extra `"example.com:x": 1` lowers to `RRULE:FREQ=WEEKLY`; a non-excluded override patch `(title: "Moved", "example.com:y": true)` produces the override component with `SUMMARY:Moved`.
4. Readme: make the `keys containing ':'` row say they are ignored everywhere, including inside recurrence rules and override patches.

## Non-goals

- Do not relax the allowlists for any key without a `:` — an unknown standard key must still fail the build.
- Do not emit vendor keys as `X-` properties.

Touches: packages/feeds/0.1.3/src/lib.typ, packages/feeds/0.1.3/test/units.typ, packages/feeds/0.1.3/readme.md

## Verify

1. `cd packages/feeds/0.1.3 && just test` prints `units OK`.
2. `rg -n 'contains\(":"\)' packages/feeds/0.1.3/src/lib.typ` shows the new exclusion.