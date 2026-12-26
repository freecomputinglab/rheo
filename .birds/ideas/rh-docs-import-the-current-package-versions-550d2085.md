---
id: rh-docs-import-the-current-package-versions-550d2085
short-id: '55'
title: Docs import the current package versions
created-at: 2026-12-26T15:36:38+01:00
priority: 2
labels:
- docs-package-pins
deps: []
closed: true
closed-at: 2026-12-26T16:07:23+01:00
---
## Problem

rheo's docs show readers package versions that are old or no longer exist. Every line below is an import a reader copies:

- `site/pages/atom-feeds.typ` (two `@rheo/feeds:0.1.0` imports, lines ~22 and ~280) and `skills/rheo-author/SKILL.md` (~line 397): newest feeds is 0.1.3.
- `site/pages/atom-feeds.typ` (~line 281) and `skills/rheo-author/SKILL.md` (~line 891) import `@rheo/rookery:0.5.0`. That namespace is dead: rookery now publishes as `@rookery/<package>`, from `/home/lox/code/_tangled/fcl.ohrg.org/rookery`, newest `@rookery/core:0.2.1`.
- `site/pages/pkg-slides.typ` (~line 14), `packages/readme.md` (~line 21) and `skills/rheo-author/SKILL.md` (~line 1161): `@rheo/slides:0.1.0`, newest 0.1.1.
- `site/pages/index.typ` line 1: `@rheo/sidebar:0.1.0`, newest 0.1.1.
- Paths in agent docs: `packages/CLAUDE.md` names `feeds/0.1.2/readme.md` (~line 22) and `feeds/0.1.0/src/lib.typ` (~line 232); `docs/contract.md` (~line 460) names `rheo-packages/feeds/0.1.0/typst.toml`, from before the packages repo folded into `packages/`.

Find them all with: `rg -n '@rheo/(feeds|slides|sidebar|rookery):[0-9.]+' site skills packages/readme.md` and `rg -n 'feeds/0\.1\.[012]|rheo-packages/' packages/CLAUDE.md docs/contract.md`.

## Steps

1. Repin each `@rheo/*` import to the newest directory under `packages/<name>/` (`ls packages/feeds packages/slides packages/sidebar`). Check that every symbol each import names still exists in that version (`rg -n '^#let <name>' packages/<pkg>/<ver>/src`); feeds 0.1.3 still exports `feed`, `configure`, `spine` and `items`; slides 0.1.1 exports `template` and `slide`. If an example's arguments no longer match the new signature, fix the example.
2. Replace `@rheo/rookery:0.5.0` with the current rookery import. Read rookery's `packages/core/0.2.1/src/lib.typ` and readme for the 0.2 names: `idea` and `window` still exist, but check whether `ideas` does, or what replaced it, and rewrite the surrounding prose to match. Keep the examples short.
3. Point the paths in `packages/CLAUDE.md` at `feeds/0.1.3/...` (check the cited thing is still there), and in `docs/contract.md` at `packages/feeds/<newest>/typst.toml`. If the comment that `docs/contract.md` passage discusses is no longer in that file, say so in one sentence rather than citing a path that does not hold it.
4. Per `CLAUDE.md`, the rheo-author skill changes alongside the site, in this same change.

## Non-goals

- Do not touch `tests/` (some tests pin `@rheo/slides:0.1.0` on purpose, to test downloading a published version).
- Do not touch `site/build.sh` or `site/rheo.toml` (rheo 0.7.0 is current).

## Verify

1. The two `rg` commands in Problem print nothing except the newest versions.
2. `cd site && ./build.sh` (or the build its readme names) succeeds, if it can run offline; otherwise compile the changed pages with `cargo run -- compile site --html`.

Touches: site/pages/atom-feeds.typ, site/pages/pkg-slides.typ, site/pages/index.typ, skills/rheo-author/SKILL.md, packages/readme.md, packages/CLAUDE.md, docs/contract.md