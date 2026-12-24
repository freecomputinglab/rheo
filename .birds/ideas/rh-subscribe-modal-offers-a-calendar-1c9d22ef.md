---
id: rh-subscribe-modal-offers-a-calendar-1c9d22ef
short-id: 1c
title: Subscribe modal offers a calendar
created-at: 2026-12-24T10:08:45+01:00
priority: 1
labels:
- feat-feeds-calendar
deps:
- blocked-by:rh-feeds-writes-icalendar-af3b10e6
- blocked-by:rh-feeds-fixtures-build-the-in-tree-version-d832a612
- blocked-by:rh-feeds-can-skip-autodiscovery-per-feed-81c353a2
closed: true
closed-at: 2026-12-24T10:43:42+01:00
---
## Goal

The subscribe modal can offer a calendar subscription beside the Atom feed. `feeds-modal` already takes extra `options:` (label, href, icon, desc); this bird exports a `calendar-icon(size:)` beside `atom-icon` and `mail-icon`, and documents a `webcal://` option for a `format: "ics"` feed, so a project offers "Add to calendar" without hand-drawing an icon.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`. Precondition: the bird "Feeds writes iCalendar" has landed and cut `feeds/0.1.2/`. If not, stop and report. Edit `feeds/0.1.2` in place; check `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.2/feeds-0.1.2.tar.gz` returns 404 first, and stop and report if it returns 200.

## Facts (anchors in `feeds/0.1.2/src/modal.typ`, inherited from 0.1.1)

- `#let feeds-modal(` (around line 314): `feed-path, feed-label, feed-desc, options: (), button-label, button-title, icon-size: 18, id, styles, script`. The Atom row is pregiven: `_option(atom-icon(size: icon-size), feed-label, feed-path, feed-desc)`; each `options` entry is checked by `_expect-option(o, i)` (around line 280).
- `atom-icon(size:)` and `mail-icon(size:)` are defined in the same file; copy their shape (inline SVG, `currentColor`) for the new icon. `src/lib.typ` re-exports them; find the export with `rg -n 'mail-icon' feeds/0.1.2/src/lib.typ`.

## Steps

1. Add `#let calendar-icon(size: 18)` to `src/modal.typ` in the style of `mail-icon`, a simple calendar glyph (a rounded rectangle, two binding tabs, one header rule), stroke `currentColor`. Export it wherever `mail-icon` is exported.
2. Readme, under "The subscribe modal": list `calendar-icon` with the other icons, and add an example option `(icon: calendar-icon(), label: "Calendar", href: "webcal://example.org/todos.ics", desc: [Subscribe in your calendar app.])`, with one sentence saying `webcal://` is the same URL as the `format: "ics"` feed's path with its scheme replaced.
3. Test in `test/units.typ`: `type(calendar-icon()) == content`.

## Non-goals

- Do not make the modal list configured feeds automatically.
- Do not change the pregiven Atom row.

## Touches

Touches: feeds/0.1.2/src/modal.typ, feeds/0.1.2/src/lib.typ, feeds/0.1.2/test/units.typ, feeds/0.1.2/readme.md

## Verify

1. `cd feeds/0.1.2 && just test` prints "units OK".
2. With rheo >= 0.6.0: `cd feeds/0.1.2 && just check` passes.