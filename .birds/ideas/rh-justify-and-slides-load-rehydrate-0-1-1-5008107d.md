---
id: rh-justify-and-slides-load-rehydrate-0-1-1-5008107d
short-id: '50'
title: Justify and slides load rehydrate 0.1.1
created-at: 2026-12-26T16:06:13+01:00
priority: 2
labels:
- austringer
- rehydrate-load-order
deps:
- blocked-by:rh-package-bump-survives-packages-with-no-a66b3167
closed: true
closed-at: 2026-12-26T16:08:52+01:00
---
## Problem

`@rheo/rehydrate` 0.1.1 sets `js_first = true`, so rheo emits its script first in `<head>`, ahead of the packages that use it. But no package uses 0.1.1 yet: `packages/justify/0.1.2/src/lib.typ` and `packages/slides/0.1.1/src/lib.typ` both `#import "@rheo/rehydrate:0.1.0"` (`rg -n 'rehydrate:0\.1' packages/*/*/src`). Rehydrate is pulled in through those packages, not by projects directly, so the load-order guarantee reaches no real page until they follow. Both directories are released and are never edited.

## Steps

1. Cut `justify` 0.1.3 and `slides` 0.1.2 with `just bump` in `packages/` (read `packages/CLAUDE.md` and the recipe first). The bump bird that fixes the recipe's no-match abort lands before this one.
2. In each new directory, repin `@rheo/rehydrate:0.1.0` to `0.1.1`. Leave anything else in them unchanged.
3. Check whether either package's own code destructures `globalThis.RheoRehydrate` at module evaluation; 0.1.1's readme now says to read it lazily. If either does, change it to read the global when it first needs it.

## Verify

`just check-versions` passes in `packages/`; each new package's own `just check` (or `just test`, whichever its Justfile has) passes.

Touches: packages/justify/0.1.3/**, packages/slides/0.1.2/**