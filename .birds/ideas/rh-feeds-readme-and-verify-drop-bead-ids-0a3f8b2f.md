---
id: rh-feeds-readme-and-verify-drop-bead-ids-0a3f8b2f
short-id: 0a
title: Feeds readme and verify drop bead ids and history
created-at: 2026-12-24T14:16:12+01:00
priority: 0
labels:
- feat-feeds-calendar
- austringer
deps: []
closed: true
closed-at: 2026-12-24T14:38:10+01:00
---
## Goal

`@rheo/feeds` 0.1.2's readme and verify script describe the package as it stands: no bead ids, no history of what used to live where. The rule is "Comment style" in `/home/lox/code/_tangled/fcl.ohrg.org/rheo/CLAUDE.md`.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo/packages`. Edit `feeds/0.1.2` in place. These files are not in the release archive (`typst.toml`, `.marrow.typ`, `src/`, `dist/`), so this can land after 0.1.2 is published.

## Facts (anchors run at filing)

- `feeds/0.1.2/verify/run.sh` line 2: `# Pins the rows of bead rheo-packages-parity-qrd's parity matrix that cannot`.
- `feeds/0.1.2/readme.md`:
  - ~384: `exactly that. This recipe used to live, verbatim, in` (history).
  - ~686: `See \`verify/override/\` for a working fixture (bead rheo-packages-parity-qrd,`.
  - ~787: `A SECOND feed used to live here too — \`notes.xml\`, sourced through` (history paragraph).
  - ~828: `rheo-packages-parity-qrd) that \`demo/\` above cannot exercise without changing`.
- `feeds/0.1.2/Justfile` demo comment cites the readme's "Sourcing from another package" section; the heading reads "Sourcing from another package: the `ideas(tags:)` recipe".

## Steps

1. Drop every `rheo-packages-parity-qrd` mention (`rg -n 'parity-qrd' feeds/0.1.2`), keeping the description of what the matrix or fixture covers.
2. Rewrite the two "used to live" passages in present tense, or delete them where they only say what moved.
3. Make the Justfile's pointer quote the readme heading exactly.

## Non-goals

- No change to `src/`, fixtures, or assertions.

## Touches

Touches: feeds/0.1.2/verify/run.sh, feeds/0.1.2/readme.md, feeds/0.1.2/Justfile

## Verify

1. `rg -n 'parity-qrd|used to live' feeds/0.1.2` prints nothing.
2. `cd feeds/0.1.2 && just verify` prints "verify OK".