---
id: rh-feeds-can-skip-autodiscovery-per-feed-81c353a2
short-id: '81'
title: Feeds can skip autodiscovery per feed
created-at: 2026-12-24T10:08:45+01:00
priority: 2
labels:
- feat-feeds-advertise
deps:
- blocked-by:rh-feeds-writes-icalendar-af3b10e6
- blocked-by:rh-feeds-fixtures-build-the-in-tree-version-d832a612
closed: true
closed-at: 2026-12-24T10:43:16+01:00
---
## Goal

A feed can be written without being advertised in every page's `<head>`. `feed(..)` gains `advertise: true`; with `advertise: false` the file is still minted at its `path`, but `.rheo/head.html` carries no `<link rel="alternate">` for it. A site can then publish many narrow feeds (one per note kind, one per course section, calendar files) and link them from the one page where they belong, instead of putting a dozen autodiscovery links on every page. The first consumer is `@rookery`'s example site, which publishes a feed per kind and per course section.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`. Precondition: the bird "Feeds writes iCalendar" has landed and cut `feeds/0.1.2/` (`ls feeds/0.1.2/typst.toml`). If not, stop and report. Edit `feeds/0.1.2` in place; check `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.2/feeds-0.1.2.tar.gz` returns 404 first, and stop and report if it returns 200.

## Facts (anchors in `feeds/0.1.2/src/lib.typ`, inherited from 0.1.1)

- `#let feed(` (around line 229) validates each parameter and returns a dictionary (`path, title, base-url, sources, author, subtitle, content, limit, format`).
- `#let _mint-plan(feeds)` (around line 1488): for each feed, `_serialize(cfg)`; if not `none`, append to `minted` and `linked += (cfg,)` (`rg -nF 'linked += (cfg,)'`, one hit). Then `if linked.len() > 0` builds the head fragment from `linked` with `.map(cfg => "<link rel=\"alternate\" type=\"" ..` and appends `(path: ".rheo/head.html", data: tags)`.
- `test/units.typ` asserts with `#assert.eq(..)` over `feed(..)` results; `_mint-plan` is a top-level function and can be called in a test with a hand-written source (`cfg => ((title: "x", url: "https://e.org/x", updated: datetime(year: 2026, month: 1, day: 1)),)`), which needs no rheo.

## Steps

1. `feed(..)`: add `advertise: true`, asserted bool with a message naming `@rheo/feeds` and `advertise`; include it in the returned dictionary.
2. `_mint-plan`: append to `linked` only when `cfg.advertise`. When nothing is advertised, mint no `.rheo/head.html`.
3. Tests: `feed(..)` defaults `advertise` to `true`; `_mint-plan` over one advertised and one unadvertised feed mints both files and a head fragment containing only the advertised feed's href; over only unadvertised feeds it mints no `.rheo/head.html`.
4. Readme: add `advertise` to the feed-config table, with one paragraph on linking an unadvertised feed from its own page.

## Non-goals

- No per-page scoping of autodiscovery (rheo's `head.html` is global to the build).
- Do not change the modal.

## Touches

Touches: feeds/0.1.2/src/lib.typ, feeds/0.1.2/test/units.typ, feeds/0.1.2/readme.md

## Verify

1. `cd feeds/0.1.2 && just test` prints "units OK".
2. With rheo >= 0.6.0: `cd feeds/0.1.2 && just check && just verify` report no `FAIL:`.