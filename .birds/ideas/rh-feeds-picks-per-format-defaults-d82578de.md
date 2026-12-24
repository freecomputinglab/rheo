---
id: rh-feeds-picks-per-format-defaults-d82578de
short-id: d82
title: Feeds picks per-format defaults
created-at: 2026-12-24T16:17:41+01:00
priority: 2
labels:
- feat-feeds-calendar-fixes
deps:
- blocked-by:rh-feeds-requires-stable-unique-uids-5da52343
closed: true
closed-at: 2026-12-24T16:24:49+01:00
---
## Goal

`@rheo/feeds` 0.1.3's `feed(...)` picks per-format defaults for `content` and `advertise`, so an `ics` feed no longer needs boilerplate:

- `content` defaults to `"html"` today, and `format: "ics"` (like `"json"`) rejects anything but `none` — so every ics/json feed must write `content: none`. New default: `auto`, resolving to `none` for `"json"` and `"ics"` and to `"html"` for `"atom"` and `"rss"`. An explicit value keeps today's behaviour, including the existing asserts.
- `advertise` defaults to `true`, which puts `<link rel="alternate" type="text/calendar">` on every page for an ics feed. Feed readers do not use it and the readme itself recommends linking calendars from the subscribe modal. New default: `auto`, resolving to `false` for `"ics"` and `true` otherwise. An explicit `true` still advertises.

Check before changing `content`: confirm the current JSON-content rule is that `format: "json"` requires `content: none` (`rg -n 'format != "json" or content == none' packages/feeds/0.1.3`). If JSON instead accepts some content, resolve `auto` to `none` only for `"ics"` and say so in your report.

Paths are relative to the rheo project root. This bird edits `packages/feeds/0.1.3` (created by the earlier bird "Feeds 0.1.3 writes a UTC UNTIL for zoned rules"; if it does not exist, stop and report). Read the "Code Style" section of `CLAUDE.md` first.

## Facts (anchors run at filing against 0.1.2; same text in 0.1.3)

- `rg -n '#let feed\(' packages/feeds/0.1.3` — `src/lib.typ` ~line 229. Parameters include `content: "html",` (~line 236) and `advertise: true,` (~line 239). The content assert sits after the format assert; `advertise` is asserted `type(advertise) == bool`. Resolve `auto` near the top of the body (after `format` is validated) so every later assert and the returned dictionary see the concrete value; the stored config must hold the resolved value (`_mint-plan` reads `if cfg.advertise { linked` ~line 1833, and serializers read `cfg.content`).
- Readme feed-config table: `` | `content` `` (~line 202) and `` | `advertise` `` (~line 204), plus the paragraph after the table starting `` `advertise: false` still writes ``. The `## Calendars` section says `Like JSON, an ics feed requires content: none`. The readme's examples (`rg -n 'content: none' packages/feeds/0.1.3/readme.md`) may drop `content: none` for ics/json now — optional, keep them if they read fine.
- `verify/ics/content/index.typ` passes `content: none` explicitly and `verify/run.sh` asserts the ics fixture's `index.html` carries `type="text/calendar"` (check with `rg -n 'text/calendar' packages/feeds/0.1.3/verify/run.sh`). With the new default that link disappears, so add `advertise: true` to the fixture's `feed(...)` call to keep exercising the head link, and also remove its `content: none` to exercise the new content default.
- `test/units.typ` may assert a stored config's `content`/`advertise` (`rg -n 'advertise\|\.content' packages/feeds/0.1.3/test/units.typ`) — update those.

## Steps

1. Change both defaults to `auto`, resolve them per format as in Goal, and keep the type asserts on the resolved values (allowing `auto` as input).
2. Unit tests: `feed(format: "ics", ...)` with neither given stores `content: none` and `advertise: false`; `feed(format: "atom", ...)` stores `content: "html"`, `advertise: true`; explicit `advertise: true` on ics is kept.
3. Verify fixture per Facts; update `verify/EXPECTED.md`'s `## iCalendar` section if it mentions the config.
4. Readme: update both table rows' defaults, the `advertise` paragraph, and the `## Calendars` sentence about `content: none`.

## Non-goals

- No other parameter defaults change.
- Atom and RSS output is byte-for-byte unchanged for a config that did not set these parameters.

Touches: packages/feeds/0.1.3/src/lib.typ, packages/feeds/0.1.3/test/units.typ, packages/feeds/0.1.3/verify/ics/content/index.typ, packages/feeds/0.1.3/verify/EXPECTED.md, packages/feeds/0.1.3/readme.md

## Verify

1. `cd packages/feeds/0.1.3 && just test` prints `units OK`.
2. With rheo >= 0.6.4 on `PATH`: `cd packages/feeds/0.1.3 && just verify` prints no `FAIL` line and `just check` passes.