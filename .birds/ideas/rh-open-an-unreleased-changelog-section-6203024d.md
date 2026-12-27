---
id: rh-open-an-unreleased-changelog-section-6203024d
short-id: '62'
title: Open an Unreleased changelog section
created-at: 2026-12-27T10:55:28+01:00
priority: 3
labels:
- austringer
- feat-flat-package-dirs
deps: []
closed: true
closed-at: 2026-12-27T10:56:15+01:00
---
## Goal

Move the "Package directories can be flat" entry out of the released 0.7.1 section of `changelog.md` into a new `# Unreleased — user-visible changes` section at the top. v0.7.1 is already tagged (`jj log -r 'tags()'` shows `v0.7.1`), so that section describes a shipped release, and the flat-dirs feature landed after it.

All paths are relative to the rheo repo root.

Touches: changelog.md

## Background (checked at filing)

- The convention, visible in the file's history, is that unreleased work sits under `# Unreleased — user-visible changes` at the top, and the release PR retitles it to `# X.Y.Z — user-visible changes`.
- Today line 1 is `# 0.7.1 — user-visible changes` and the entry is the `## Package directories can be flat` section, found with `rg -n '^## Package directories can be flat' changelog.md`. It is 7 lines including its trailing blank line.

## Steps

1. Cut the whole `## Package directories can be flat` section (heading, its paragraph, and one trailing blank line) from inside the 0.7.1 section.
2. Insert at the very top of the file: `# Unreleased — user-visible changes`, a blank line, then the cut section, then a blank line before the existing `# 0.7.1 — user-visible changes` line.
3. Do not change the entry's wording or any other section.

## Done when

`head -1 changelog.md` prints `# Unreleased — user-visible changes`, `rg -c 'Package directories can be flat' changelog.md` prints 1, and that heading's line number is smaller than the line number of `# 0.7.1`.