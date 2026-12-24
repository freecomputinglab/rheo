---
id: rh-feeds-fixtures-build-the-in-tree-version-d832a612
short-id: d8
title: Feeds fixtures build the in-tree version
created-at: 2026-12-24T10:36:26+01:00
priority: 3
labels:
- feat-feeds-calendar
- austringer
deps: []
closed: true
closed-at: 2026-12-24T10:37:06+01:00
---
## Goal

`@rheo/feeds`' demo and verify fixtures build against the package version in the tree, before that version is released. Today each fixture imports `@rheo/feeds:<version>` by spec, and rheo resolves `@rheo/*` from the package cache, downloading a missing version from the release bucket; for an unreleased version (`0.1.2` now) that fails with "was not found at https://releases...", so `just verify` and `just check` cannot run on the work they exist to check.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`. Edit `feeds/0.1.2` in place; first check `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.2/feeds-0.1.2.tar.gz` returns 404, and stop and report if it returns 200.

## Facts

- Fixtures: `feeds/0.1.2/demo/rheo.toml` and `feeds/0.1.2/verify/{no-title,no-configure,override,ics}/rheo.toml`. Each has `version`, `content_dir`, `formats` and no `[packages.*]` table. `verify/run.sh` builds each with `rheo compile <dir>`; `Justfile` `check:` runs `./demo/check.sh` after `rheo compile demo`.
- A rheo project can back a package namespace by a local directory: rookery's example site does it with `[packages.rookery]` `path = ".."` in `/home/lox/code/_tangled/fcl.ohrg.org/rookery/example/rheo.toml`, where the path is a directory holding `<pkg>/<version>/`. Read rheo's own docs for `[packages.<namespace>]` (`rg -n 'packages\.' /home/lox/code/_tangled/fcl.ohrg.org/rheo/docs /home/lox/code/_tangled/fcl.ohrg.org/rheo/site -g '*.typ' -g '*.md' | head`) before relying on it, and whether the `rheo` namespace itself can be overridden this way.
- The workaround that worked by hand: a scratch `XDG_CACHE_HOME` holding a copy of `~/.cache/typst/packages` plus a symlink `rheo/feeds/0.1.2 -> <flight>/packages/feeds/0.1.2`.

## Steps

1. If `[packages.rheo] path = ...` works for the `rheo` namespace, add it to the demo and each verify fixture's `rheo.toml`, pointing at the `packages/` directory (relative: `../../..` from `demo/`, `../../../..` from `verify/<fixture>/`), with a one-line comment saying it makes the fixture build the in-tree version.
2. If it does not, make `verify/run.sh` and the `check` recipe build under a temporary `XDG_CACHE_HOME` (created with `mktemp -d`, removed on exit) that links `typst/packages/rheo/feeds/<version>` to this package directory and links every other namespace from the real cache. Derive `<version>` from `typst.toml`, never hard-code it.
3. Note in `feeds/0.1.2/readme.md`'s "Demo"/"Verify" sections that they build the in-tree version.

## Non-goals

- Do not change the package source or any fixture's assertions.
- Do not touch `feeds/0.1.1`.

## Touches

Touches: feeds/0.1.2/demo/rheo.toml, feeds/0.1.2/verify/no-title/rheo.toml, feeds/0.1.2/verify/no-configure/rheo.toml, feeds/0.1.2/verify/override/rheo.toml, feeds/0.1.2/verify/ics/rheo.toml, feeds/0.1.2/verify/run.sh, feeds/0.1.2/Justfile, feeds/0.1.2/readme.md

## Verify

1. With `~/.cache/typst/packages/rheo/feeds/0.1.2` absent (`ls` it first; if it exists as a symlink you made, remove only that link), `cd feeds/0.1.2 && just verify` reports no `FAIL:` and `just check` passes.
2. `ls ~/.cache/typst/packages/rheo/feeds/` afterwards shows no `0.1.2` the run left behind.