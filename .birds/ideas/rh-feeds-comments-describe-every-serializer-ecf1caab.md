---
id: rh-feeds-comments-describe-every-serializer-ecf1caab
short-id: ecf
title: Feeds comments describe every serializer
created-at: 2026-12-24T10:36:26+01:00
priority: 1
labels:
- feat-feeds-calendar
- austringer
deps: []
closed: true
closed-at: 2026-12-24T10:37:19+01:00
---
## Goal

The comments around `@rheo/feeds`' minting describe all four serializers, and the package docs point at the current version. Now that RSS, JSON Feed and iCalendar go through `_serialize`, several comments still talk as if Atom were the only output.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`. Edit `feeds/0.1.2` in place; first check `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.2/feeds-0.1.2.tar.gz` returns 404, and stop and report if it returns 200. Read the comment rules in `/home/lox/code/_tangled/fcl.ohrg.org/rheo/CLAUDE.md` first.

## Facts (anchors run at filing, in `feeds/0.1.2/src/lib.typ`)

- The `_mint-plan` comment says "each feed's Atom XML" (`rg -nF "each feed's Atom XML"`, ~line 1594) and "before ever calling `atom(...)`" (`rg -nF 'before ever calling'`, ~1612).
- A doc block beginning "REQUIRES CONTEXT whenever any feed's `sources` needs it" appears twice (`rg -nF 'REQUIRES CONTEXT whenever'`, ~1614 and ~1693); the first copy sits above an unrelated comment with no `#let` of its own.
- `packages/CLAUDE.md` line 22 names `feeds/0.1.1/readme.md` and `@rheo/rookery`'s `ideas(tags:)`; the package is now `@rookery/core`.

## Steps

1. Reword the two `_mint-plan` phrases to name the serialized output generally ("each feed's serialized output", "before calling its serializer").
2. Delete the orphaned first copy of the "REQUIRES CONTEXT" block, keeping the one above the function it documents (read both and keep the copy directly above `emit` or `_mint-plan`, whichever it describes).
3. In `packages/CLAUDE.md` line 22, point at `feeds/0.1.2/readme.md` and say `@rookery/core`.

## Non-goals

- No code changes.

## Touches

Touches: feeds/0.1.2/src/lib.typ, CLAUDE.md

## Verify

1. `cd feeds/0.1.2 && just test` prints "units OK".
2. `rg -nF "Atom XML" feeds/0.1.2/src/lib.typ` prints nothing; `rg -c 'REQUIRES CONTEXT whenever' feeds/0.1.2/src/lib.typ` prints 1.