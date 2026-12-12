---
id: rh-macos-builder-for-spindle-1f486d7d
short-id: 1f
title: macOS builder for spindle
created-at: 2026-12-11T13:18:21+01:00
priority: 2
labels:
- release-macos
- human
deps: []
closed: true
closed-at: 2026-12-12T10:26:11+01:00
---
**Human bird.** Needs a Mac (or a hosted macOS runner) registered with Tangled's spindle; the operator does it.

## Problem

From 0.7.0, rheo releases build on Tangled's spindle, which has no macOS builder, so there are no
`rheo-aarch64-apple-darwin.zip` / `rheo-x86_64-apple-darwin.zip` on releases.ohrg.org. `cargo binstall rheo`
on a Mac falls back to compiling from source (minutes). Up to 0.6.4, GitHub Actions built both Apple targets.
Operator decision 2026-12-10/11: ship 0.7.0 without them and track the builder here.

## Done when

- A macOS builder runs rheo's workflows (a self-hosted spindle on a Mac, or another arrangement the operator
  chooses), and a `release-macos.yml` beside `release-linux.yml`/`release-windows.yml` builds
  `aarch64-apple-darwin` and `x86_64-apple-darwin`, zips them as `rheo-<target>.zip`, and publishes them in
  `publish` mode, using `.tangled/scripts/release-mode.sh zips <targets>` like the other two.
- `docs/new-releases.md` no longer says "The two Apple targets are not built yet"
  (`rg -nF 'Apple targets' docs/new-releases.md`).
- If the bundled-tinymist birds have landed, the macOS build fetches and bundles tinymist the same way
  (`.tangled/scripts/tinymist.sh`; upstream publishes `tinymist-<apple target>.tar.gz`).
- A released version's zips for both Apple targets answer 200, and `cargo binstall rheo` on a Mac downloads
  rather than compiles.

## Open decisions (operator)

- Self-hosted Mac spindle vs. something else; code signing / notarisation (unsigned binaries trip Gatekeeper
  when downloaded through a browser, though binstall's download is not quarantined).