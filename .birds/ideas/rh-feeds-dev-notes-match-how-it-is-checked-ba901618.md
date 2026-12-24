---
id: rh-feeds-dev-notes-match-how-it-is-checked-ba901618
short-id: ba9
title: Feeds dev notes match how it is checked
created-at: 2026-12-24T10:37:29+01:00
priority: 1
labels:
- feat-feeds-calendar
- austringer
deps: []
closed: true
closed-at: 2026-12-24T14:15:51+01:00
---
## Goal

`@rheo/feeds` 0.1.2's development notes match how it is built and checked now. Its fixtures resolve the in-tree package through `[packages.rheo] path` (in `demo/rheo.toml` and each `verify/*/rheo.toml`), and CI runs the demo and verify matrix, yet the Justfile still says neither is possible, `verify/run.sh` writes logs to fixed `/tmp` paths, and the readme's "Local development" section presents a cache symlink as required.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`. Edit `feeds/0.1.2` in place; first check `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.2/feeds-0.1.2.tar.gz` returns 404, and stop and report if it returns 200. Read the comment rules in `/home/lox/code/_tangled/fcl.ohrg.org/rheo/CLAUDE.md` first.

## Facts (anchors run at filing)

- `feeds/0.1.2/Justfile` ~lines 19-21: "NOT WIRED INTO CI, and the reason is the rheo VERSION ... needs rheo >= 0.6.0, which is unreleased"; similar wording ~36 and ~49 above `check` and `verify`.
- `.tangled/workflows/packages-check.yml` (repo root) installs rheo 0.6.4 (floor) and 0.7.0 (newest) (`rg -n 'Install rheo' .tangled/workflows/packages-check.yml`) and has a step "feeds unit fixture, demo assertions and verify matrix".
- `feeds/0.1.2/verify/run.sh` ~lines 38-58 writes `/tmp/feeds-verify-no-configure.log` and `/tmp/feeds-verify-override.log` (`rg -n '/tmp/' feeds/0.1.2/verify/run.sh`); concurrent runs collide.
- `feeds/0.1.2/readme.md` "Local development" (~line 731) gives `ln -sfn "$PWD" ~/.cache/typst/packages/rheo` as a one-time step; the fixtures no longer need it (it is still how a separate project would consume the checkout).

## Steps

1. Rewrite the Justfile comments to say what holds: the demo and verify run in CI against rheo 0.6.4 and 0.7.0, and the fixtures build the in-tree version through `[packages.rheo] path`.
2. In `verify/run.sh`, create one `mktemp -d` log directory at the top, remove it on exit with a `trap`, and write each log there.
3. In `feeds/0.1.2/src/lib.typ`, the `_mint-plan` comment line "`_feed-url` is the same join `atom(...)` used for the feed's own `<id>`" (`rg -nF 'same join `atom(...)`'`) still names Atom alone; say the join is the one every serializer uses for the feed's own URL.
4. In the readme's "Local development", say the demo and verify need no cache link, and keep the symlink only as the way to use this checkout from another project.

## Non-goals

- No change to `src/`, any fixture's `rheo.toml`, or the assertions.

## Touches

Touches: feeds/0.1.2/Justfile, feeds/0.1.2/verify/run.sh, feeds/0.1.2/readme.md, feeds/0.1.2/src/lib.typ

## Verify

1. `cd feeds/0.1.2 && just verify` reports no `FAIL:`, and `ls /tmp/feeds-verify-*.log 2>/dev/null` prints nothing afterwards.
2. `rg -n 'unreleased' feeds/0.1.2/Justfile` prints nothing.