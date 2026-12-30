---
id: rh-spindle-release-dry-run-before-tagging-873cd5f5
short-id: '873'
title: 'Spindle release: dry run before tagging'
created-at: 2026-12-30T15:22:27+01:00
priority: 2
labels:
- release-spindle
- human
- parked
deps: []
closed: false
---
**Human bird, parked.** A note for when releases move back from GitHub Actions to Tangled spindles. That move waits on a macOS builder for spindle (bird 1f, closed 2026-12-12 when the release moved to GitHub instead). Unpark it when the move starts.

## Problem

Today the tag push *is* the dry run (`.github/workflows/release.yml`). A build that fails because of the code can only be fixed in a new commit, and the mirror never moves a tag on GitHub (`.tangled/workflows/mirror.yml`: tags are pushed without force and nothing on GitHub is deleted). So the fix ships as the next patch, and the broken version is never released (`docs/new-releases.md`, "If the dry run fails"). Runner hiccups are fine: re-running the failed jobs covers them (the macOS runners were not acquired on v0.7.2, run 52764997111).

## Want

On spindles, a dry-run build that can be run **before** tagging, on any commit on `main` (or a release PR head): it builds every target and runs `cargo publish --workspace --dry-run`, and it publishes nothing. Then the tag is pushed only after that commit has passed, and the tag run publishes. A broken build is fixed and re-dry-run under the same version, so no patch number is skipped.

The GitHub flow had a manual "build" mode on the spindle and dropped it on purpose (bird "release on GitHub Actions", 2026-12-12: "No branch dry runs, no manual-run build mode"). Bring it back as a `manual` trigger, or a trigger on the release PR branch.

## Open decisions (operator)

- Trigger: manual run on a sha vs. automatic on the release PR.
- Should the tag run reuse the dry run's artifacts for that sha (so what publishes is exactly what was checked), or rebuild?
- Keep "tags never move" as the rule (recommended): the dry run makes a moved tag unnecessary.