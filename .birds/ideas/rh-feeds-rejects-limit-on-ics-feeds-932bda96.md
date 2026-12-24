---
id: rh-feeds-rejects-limit-on-ics-feeds-932bda96
short-id: '93'
title: Feeds rejects limit on ics feeds
created-at: 2026-12-24T16:17:41+01:00
priority: 2
labels:
- feat-feeds-calendar-fixes
deps:
- blocked-by:rh-feeds-rejects-malformed-calendar-objects-99409c34
closed: true
closed-at: 2026-12-24T16:23:07+01:00
---
## Goal

`@rheo/feeds` 0.1.3 stops applying `limit` to `ics` feeds in a way that silently drops the wrong events, and documents which entries an `ics` feed can contain.

`resolve-entries` (shared by every format) sorts entries newest-first by `published`, falling back to `updated`, then cuts to `cfg.limit`. For Atom/RSS/JSON that is right. For a calendar it means `limit: 10` keeps the ten most recently *posted* items, not the next ten events — a surprising, silent loss. Decision: `feed(...)` rejects `limit` on an `ics` feed (an assert, the same pattern as the existing `format != "ics" or content == none` assert), since there is no event-time ordering to cut by and Typst has no clock for "upcoming".

Second, `resolve-entries`'s skip rule drops any entry with neither `published` nor `updated` (Atom needs `<updated>`; `ics` uses `updated` as each component's required `DTSTAMP`). That stays, but the readme's `## Calendars` section does not say so: an author with a `calendar.start` and no `updated` sees the event vanish.

Paths are relative to the rheo project root. This bird edits `packages/feeds/0.1.3` (created by the earlier bird "Feeds 0.1.3 writes a UTC UNTIL for zoned rules"; if it does not exist, stop and report). Read the "Code Style" section of `CLAUDE.md` first.

## Facts (anchors run at filing against 0.1.2; same text in 0.1.3)

- `rg -n 'format != "ics" or content == none' packages/feeds/0.1.3` — one hit in `src/lib.typ`, in `#let feed(` (~line 300). Copy its shape for the new assert. `limit: none,` is a parameter of `feed(` (~line 237); it is stored validated as `limit: _expect-positive-int-or-none(limit, "limit")`.
- `rg -n 'if cfg.limit != none' packages/feeds/0.1.3` — in `#let resolve-entries(cfg)` (~line 588). Leave it alone.
- Readme: `rg -n '## Calendars' packages/feeds/0.1.3` (~line 300); the feed-config table has a `` | `limit` `` row (find with `rg -n '\| .limit.' packages/feeds/0.1.3/readme.md`).
- `test/units.typ` header comment (~lines 15-48) lists panic paths; add the new one.

## Steps

1. In `feed(...)`, add `assert(format != "ics" or limit == none, message: ...)` saying an ics feed takes no `limit` because entries are ordered by when they were posted, not when they happen.
2. Readme: in the `limit` row, note it is not accepted for `"ics"`. In `## Calendars`, add a sentence: an entry needs `published` or `updated` like any feed entry (`updated`, or `published` when `updated` is absent, becomes `DTSTAMP`), and one with neither is skipped even if its `calendar` has a `start`.
3. Add the new panic path to `test/units.typ`'s header comment.

## Non-goals

- Do not change `resolve-entries`, the sort, or the skip rule.
- Do not add event-time sorting or an "upcoming only" filter.

Touches: packages/feeds/0.1.3/src/lib.typ, packages/feeds/0.1.3/test/units.typ, packages/feeds/0.1.3/readme.md

## Verify

1. `cd packages/feeds/0.1.3 && just test` prints `units OK`.
2. With rheo >= 0.6.4 on `PATH`: `cd packages/feeds/0.1.3 && just verify` prints no `FAIL` line (the `verify/ics` fixture sets no `limit`).