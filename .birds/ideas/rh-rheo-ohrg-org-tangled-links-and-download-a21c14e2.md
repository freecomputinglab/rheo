---
id: rh-rheo-ohrg-org-tangled-links-and-download-a21c14e2
short-id: a21c
title: 'rheo.ohrg.org: Tangled links and download'
created-at: 2026-12-10T17:05:23+01:00
priority: 10
labels:
- tangled-migration
deps:
- blocked-by:rh-cut-over-release-rheo-0-7-0-from-tangled-863f2143
- blocked-by:rheo.ohrg.org-fix-wrong-html-asset-keys-2cd7b0ea
- blocked-by:rheo.ohrg.org-bump-the-docs-version-to-0-6-4-6450bed8
closed: false
---
> **Operator decisions.** If this bird ends with an `## Operator decisions` section (written by the operator while moving the repo by hand), that section overrides the steps here wherever they disagree. Read it first.

Touches: site/build.sh, site/pages/

Repo: `/home/lox/code/_tangled/rheo`. rheo's documentation
site lives in its `site/` directory (bird "Fold rheo.ohrg.org into rheo as site/"). Cloudflare Pages builds it
by running `site/build.sh` with `site/` as the root directory.

## Goal

The docs site downloads rheo from releases.ohrg.org and links to Tangled. The site's own source is now in the
rheo repo, under `site/`.

## Sites

- `site/build.sh`: `rg -n -F 'releases/download/${RHEO_VERSION}' site/build.sh` (one hit, ~L18) curls
  `https://github.com/freecomputinglab/rheo/releases/download/${RHEO_VERSION}/rheo-x86_64-unknown-linux-gnu.zip`.
  `RHEO_VERSION="v…"` is set near L10; it will already read `v0.6.4` when this bird starts, because the blocker
  "Bump the docs version to 0.6.4" changes it from `v0.6.3` (step 1 below still replaces it).
- `site/pages/index.typ`: `rg -n -F '#let rheo-source-url = ' site/pages` (one hit) and `#let rheo-docs-source-url` (the next line).
- Other GitHub links (`rg -n 'github.com/freecomputinglab' site/pages`):
  - `faq.typ`: a "[GitHub]" link text, and a link to `freecomputinglab.ohrg.org`'s build.sh;
  - `why-is-rheo.typ`;
  - `packages.typ` and `core.typ`, which link rheo-packages;
  - `format-html.typ`, whose two tooltip links the blocker "Fix wrong HTML asset keys" already repoints to
    `https://tangled.org/fcl.ohrg.org/rheo/tree/main/packages/tooltip`;
  - `404.typ`, which links `rheo.ohrg.org/issues`.

## Steps

1. `site/build.sh`: download from
   `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/${RHEO_VERSION}/rheo-x86_64-unknown-linux-gnu.zip`,
   using `curl -fsSL`. Set `RHEO_VERSION` to the first version released from Tangled: read `[workspace.package]
   version` from the root `Cargo.toml` and prefix it with `v`.
   In the same change, set `#let rheo-version = ` in `site/pages/index.typ` (`rg -n -F '#let rheo-version' site/pages`)
   to that version without the `v`, so the `version = "..."` the site tells readers to write matches.
   Also set `version` in `site/rheo.toml` to the same value, or every site build warns that it does not match.
   In `site/pages/getting-started.typ`'s Installation section, add one sentence: releases from 0.7.0 carry no
   macOS binaries yet, so on a Mac `cargo binstall rheo` compiles from source (or use `cargo install rheo --locked`).
   Remove it once bird "macOS builder for spindle" lands. Load `lachlanify` before writing it.
2. Repoint `rheo-source-url` to `https://tangled.org/fcl.ohrg.org/rheo`, and `rheo-docs-source-url` to
   `https://tangled.org/fcl.ohrg.org/rheo/tree/main/site`.
3. Repoint the remaining `github.com/freecomputinglab/<repo>` links. Tangled's page layout:
   - repo: `https://tangled.org/fcl.ohrg.org/<repo>`
   - file: `.../blob/<ref>/<path>`
   - directory: `.../tree/<ref>/<path>`
   - issues: `.../issues`
   Change the link *text* "GitHub" to "Tangled". The old repos rheo-tests and rheo.ohrg.org are now directories
   of rheo: link `https://tangled.org/fcl.ohrg.org/rheo/tree/main/tests/...` and `.../tree/main/site/...`. The
   site's issues link goes to rheo's issues. rheo-packages is now rheo's `packages/` directory: link `https://tangled.org/fcl.ohrg.org/rheo/tree/main/packages`.
   - `format-html.typ`'s tooltip links: operator decision, the target is the Tangled `packages/` URL
     `https://tangled.org/fcl.ohrg.org/rheo/tree/main/packages/tooltip` (not `tests/examples/`). The blocker
     "Fix wrong HTML asset keys" has already pointed both links there; check with
     `rg -n 'packages/tooltip' site/pages/format-html.typ` (two hits) and leave them as they are.
   - Leave links to sites that are not part of this migration, e.g. `freecomputinglab.ohrg.org`'s repo.

## Not this bird

- No content rewrites beyond URLs and the link text, and nothing outside `site/`.

## Verify

1. `sh -n site/build.sh` succeeds, and `rg -n 'github.com/freecomputinglab/(rheo|rheo-tests|rheo\.ohrg\.org)[/")]' site/pages`
   finds nothing.
2. `curl -fsSI "https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/<RHEO_VERSION>/rheo-x86_64-unknown-linux-gnu.zip" | head -1`
   returns `200` directly, with no redirect (the chosen version must exist). Needs network. The release site
   keeps only the 3 newest rheo versions, so a pinned `RHEO_VERSION` older than that 404s; say so in the
   landing message if the pin cannot be kept current.
3. `cargo build -p rheo && (cd site && ../target/debug/rheo compile . --html)` succeeds.

## Open question for the operator (ask at slip)

rheo.ohrg.org builds with a pinned `RHEO_VERSION`, but releases.ohrg.org keeps only the 3 newest rheo versions, so
the pin breaks the site build three releases later unless it is bumped. Alternative: read the version from
`https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/latest.txt` at build time. Ask the operator which before
starting step 1.

## Context (shared by every bird in this project)

The rheo project family is moving from GitHub (`github.com/freecomputinglab/*`) to Tangled
(tangled.org), under the org handle `fcl.ohrg.org`. Repos are cloned at `https://tangled.org/fcl.ohrg.org/<repo>`.
rheo's checkout is `/home/lox/code/_tangled/rheo`. The org's repo register and the release-site design are in
the infra repo: `/home/lox/code/_tangled/infra/docs/tangled.md` and `/home/lox/code/_tangled/infra/docs/releases.md`.

**rheo becomes a monorepo.** rheo-tests, rheo.ohrg.org and the rheo-author skill do not move as repos of
their own: snapshot copies (no history) become `tests/`, `site/` and `skills/rheo-author/` inside `rheo`
before rheo moves. Their GitHub repos are archived with a "merged into rheo" notice. Only rheo and rookery are mirrored (rheo-packages will fold into rheo as `packages/`, and its
GitHub repo is then archived); rheoify stays a private GitHub repo and is not migrated. `tests/` is its own Cargo workspace, with path dependencies `../crates/*`.
rheo.ohrg.org is built by Cloudflare Pages from the GitHub mirror of rheo, with root directory `site/`.

Tangled CI runs on **spindles**: YAML files in `.tangled/workflows/*.yml` (docs:
https://tangled.org/docs/spindles/workflows/ and https://tangled.org/docs/spindles/engines/).

**Release files are objects in a Cloudflare R2 bucket.** The bucket is named `releases` and is
served directly at `https://releases.ohrg.org/` through the bucket's custom domain: an object's key is
its URL path, so the object `tangled/fcl.ohrg.org/rheo/v0.7.0/rheo-x86_64-unknown-linux-gnu.zip`
is `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/v0.7.0/rheo-x86_64-unknown-linux-gnu.zip`.
There is no redirect, no server, no git branch and no Tangled artifact anywhere in this design.
(Tangled Sites was tried first and serves no file below a site's root; see `/home/lox/code/_tangled/infra/docs/releases.md`.) Keys:

| Object key | What |
|---|---|
| `tangled/fcl.ohrg.org/<repo>/<tag>/<file>` | one released file |
| `tangled/fcl.ohrg.org/rheo/latest.txt` | the newest rheo tag, e.g. `v0.7.0`, one line |

So `@rheo` packages are at `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/<name>-<version>/<name>-<version>.tar.gz`
(the same layout GitHub releases used) and rheo binaries at
`https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/v<version>/rheo-<target>.zip`.
Package versions are kept forever (they are small); only the **3 newest rheo versions** are kept
(about 135 MiB each). Older rheo binaries stay on the GitHub releases.

**Every release workflow publishes with the AWS CLI** (nixpkgs `awscli2`, command `aws`) against R2's
S3 endpoint. There is no custom publishing tool. The spindle secrets `AWS_ACCESS_KEY_ID` and
`AWS_SECRET_ACCESS_KEY` (an R2 API token scoped to the `releases` bucket) and `R2_ENDPOINT`
(`https://<account-id>.r2.cloudflarestorage.com`) arrive as environment variables; a workflow also
sets `AWS_DEFAULT_REGION=auto`. The calls:
- upload: `aws s3 cp <file> "s3://releases/<key>" --endpoint-url "$R2_ENDPOINT"`;
- exists: `aws s3api head-object --bucket releases --key <key> --endpoint-url "$R2_ENDPOINT"` (exit 0 = present);
- list: `aws s3 ls "s3://releases/<prefix>" --endpoint-url "$R2_ENDPOINT"`;
- delete a folder: `aws s3 rm "s3://releases/<prefix>" --recursive --endpoint-url "$R2_ENDPOINT"`.

Uploads of different keys never conflict, so workflows running in parallel need no coordination.
Only rheo prunes old versions and writes `latest.txt`, and both steps are idempotent.

The old GitHub repos stay up, not archived, with their releases intact: every rheo already installed
has GitHub URLs compiled in. Each mirrored repo becomes a read-only mirror: a spindle workflow in each mirrored repo
pushes `main` and its tags to GitHub on every merge (it never deletes anything there), so the
repos stay findable and keep their stars. Tangled is the only place changes are made.
