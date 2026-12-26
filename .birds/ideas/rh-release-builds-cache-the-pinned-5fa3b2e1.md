---
id: rh-release-builds-cache-the-pinned-5fa3b2e1
short-id: 5f
title: Release builds cache the pinned tinymist download
created-at: 2026-12-26T16:45:43+01:00
priority: 1
labels:
- feat-lsp-bundled-tinymist
deps: []
closed: true
closed-at: 2026-12-26T16:57:32+01:00
---
## Goal

A re-run or re-tag of the Release workflow restores the pinned tinymist from the Actions cache instead of downloading it again (about 60 MB per target, six targets).

## Facts

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`.

- `.github/workflows/release.yml`, job `build` (matrix over `target`/`runner`), step `Fetch tinymist` (~line 67). It runs `.github/scripts/tinymist.sh fetch ${{ matrix.target }} "$RUNNER_TEMP/tinymist"`, which downloads, verifies the sha256 and extracts, printing the executable's path. That path goes to `RHEO_BUNDLED_TINYMIST`.
- `.github/scripts/tinymist.sh version` prints the pinned version, and the script holds one sha256 per target.
- The step just before it is `Swatinem/rust-cache@v2` with `key: ${{ matrix.target }}`.

## Steps

1. Before `Fetch tinymist`, add a step that runs `echo "v=$(.github/scripts/tinymist.sh version)" >> "$GITHUB_OUTPUT"` (bash) and give it an `id`.
2. Add `actions/cache@v4` for path `${{ runner.temp }}/tinymist-dl`, keyed `tinymist-${{ steps.<id>.outputs.v }}-${{ matrix.target }}-${{ hashFiles('.github/scripts/tinymist.sh') }}`, so a pin or digest change misses the cache.
3. Make `tinymist.sh fetch` reuse an already-downloaded archive in a download dir when its sha256 still matches, and download otherwise. An optional third argument or a `TINYMIST_DL_DIR` env var works. Always verify the digest, cached or not. Pass the cached dir from the workflow.
4. Update the short note in `docs/new-releases.md` if it describes the download.

## Touches

Touches: .github/workflows/release.yml, .github/scripts/tinymist.sh, docs/new-releases.md

## Verify

1. `bash -n .github/scripts/tinymist.sh`. Then run `fetch x86_64-unknown-linux-gnu <dir>` twice with the same download dir: the second run does no network fetch (time it, or watch for the curl call) and prints the same path.
2. A corrupted cached archive is re-downloaded or fails with "digest mismatch". It is never used.
3. Operator: the next Release run logs a cache hit on its second attempt.