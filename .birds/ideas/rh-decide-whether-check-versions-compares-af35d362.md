---
id: rh-decide-whether-check-versions-compares-af35d362
short-id: af35
title: Decide whether check-versions compares package.json versions
created-at: 2026-12-26T16:07:51+01:00
priority: 0
labels:
- austringer
- human
deps: []
closed: true
closed-at: 2026-12-26T16:47:24+01:00
---
## Goal

Decide whether `check-versions` in `packages/Justfile` (paths relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`) should check that a package's `package.json` `"version"` matches its `typst.toml` `version`.

## Facts

- `just bump` now rewrites `package.json`'s `"version"` along with `typst.toml`, so every new cut agrees.
- These released dirs already disagree. Each `package.json` says `"1.0.0"` against a `typst.toml` of 0.1.x: `slides/0.1.0`, `slides/0.1.1`, `justify/0.1.0`, `justify/0.1.1`, `justify/0.1.2`, `tooltip/0.1.0`. Released dirs are never edited.
- So a tree-wide check fails today and always would.

## Decision needed (operator)

(a) Check only the newest version dir of each package; (b) skip a listed set of released dirs; (c) check only inside `bump`; (d) drop the idea. Once decided, remove the `human` label and add Steps/Verify.

## Touches

Touches: packages/Justfile (check-versions)
## Decision (operator, 2026-12-26): (d) drop

Nothing reads `package.json` "version": Typst and rheo resolve by `typst.toml`, and the publish workflow only checks that `package.json` exists. `just bump` keeps new cuts tidy; no check needed.
