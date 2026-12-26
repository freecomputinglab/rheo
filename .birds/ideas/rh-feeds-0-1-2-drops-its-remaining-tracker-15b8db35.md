---
id: rh-feeds-0-1-2-drops-its-remaining-tracker-15b8db35
short-id: 15b
title: Next feeds cut drops its remaining tracker ids and history
created-at: 2026-12-24T14:38:32+01:00
priority: 1
labels:
- feat-feeds-calendar
- austringer
- parked
deps: []
closed: false
---
## Goal

No file in the next feeds version (0.1.4) names a tracker id, says "bead", or narrates history, per "Comment style" in `/home/lox/code/_tangled/fcl.ohrg.org/rheo/CLAUDE.md`.

Both 0.1.2 and 0.1.3 are already published to releases.ohrg.org (checked 2026-12-26) and released directories are never edited, so this sweep rides along with the next feeds cut: after `just bump` cuts `feeds/0.1.4` for some other change, do this in the new directory. Parked until then; unpark when 0.1.4 is cut. Do not cut 0.1.4 for comments alone.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`.

## Facts (counted in feeds/0.1.3, which a bump copies into 0.1.4)

`rg -c -i '\bbead|rheo-packages-mxqa|vxv|1fn|used to be|no longer|retired Rust' feeds/0.1.4` hits: `src/lib.typ` 14, `test/units.typ` 10, `verify/EXPECTED.md` 11, `readme.md` 7, `demo/check.sh` 5, `verify/run.sh` 2, `verify/override/content/index.typ` 2, `demo/content/posts/one.typ` 2, `verify/no-title/rheo.toml` 1, `typst.toml` 1.

Known sites: `rheo-packages-mxqa` (demo/check.sh, verify/EXPECTED.md, demo/content/posts/one.typ); `rheo-rheo-content-json-vxv` (readme ~277); `rheo-pkg-min-version-1fn` (typst.toml ~21); "retired Rust generator" (verify/no-title/rheo.toml 2-3); readme ~458-466 "used to be the sharpest limitation", ~838 "no longer exercised here now that"; demo/check.sh ~185 "was recorded unpinnable"; verify/EXPECTED.md:11 "Row numbers below match the bead's own matrix".

## Steps

1. Run the `rg` above; for each hit, drop the id or rewrite the sentence in present tense, keeping what it says about the code. "no longer" that states a present fact can stay.
2. Delete EXPECTED.md's "bead's own matrix" sentence or say what the row numbers index.

## Non-goals

- No code or assertion change.

## Touches

Touches: feeds/0.1.4/ (src/lib.typ, typst.toml, test/units.typ, readme.md, demo/, verify/)

## Verify

1. `rg -n -i '\bbead|mxqa|vxv|-1fn|retired Rust|used to' feeds/0.1.4` prints nothing.
2. `cd feeds/0.1.4 && just test && just verify && just check` all pass.