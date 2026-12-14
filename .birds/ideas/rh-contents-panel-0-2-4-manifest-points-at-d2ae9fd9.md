---
id: rh-contents-panel-0-2-4-manifest-points-at-d2ae9fd9
short-id: d2a
title: contents-panel 0.2.4 manifest points at the rheo repo
created-at: 2026-12-14T15:49:46+01:00
priority: 3
labels:
- fix-contents-panel-release-notes
deps: []
closed: true
closed-at: 2026-12-14T15:52:50+01:00
---
## Goal

`packages/contents-panel/0.2.4/typst.toml` still says `repository = "https://github.com/freecomputinglab/rheo-packages"`. The @rheo packages now live in the rheo repository on Tangled, at `packages/`. Point the unreleased 0.2.4 manifest there before it is published.

Touches: packages/contents-panel/0.2.4/typst.toml

## Where

`rg -n '^repository' packages/contents-panel/0.2.4/typst.toml` gives one hit (line 8).

## Steps

1. Set `repository = "https://tangled.org/fcl.ohrg.org/rheo"`. That is the repo's own URL; the remote is `fcl.ohrg.org/rheo` on tangled.org, and `rheo.toml` examples in the repo's CLAUDE.md use `https://tangled.org/fcl.ohrg.org/rheo`.
2. Check the readme for other mentions of the old GitHub repo: `rg -n 'github.com/freecomputinglab/rheo-packages' packages/contents-panel/0.2.4/`. Update any hit to the Tangled URL, adding `/tree/main/packages/contents-panel` only where the text links to the package's own source.

## Non-goals

- Do NOT edit released version directories (`0.2.3` and older) or other packages. Their manifests are frozen with their releases and get the new URL when their next version is cut.

## VERIFY

```bash
rg -n 'github.com/freecomputinglab/rheo-packages' packages/contents-panel/0.2.4/   # no hits
rg -n '^repository' packages/contents-panel/0.2.4/typst.toml                       # the tangled URL
cd packages && export npm_config_manage_package_manager_versions=false && direnv exec . bash -c 'cd contents-panel/0.2.4 && CI=true just check'   # still "demo/rheo OK"
```