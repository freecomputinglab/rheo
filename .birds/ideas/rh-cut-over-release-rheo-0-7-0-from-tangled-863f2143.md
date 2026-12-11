---
id: rh-cut-over-release-rheo-0-7-0-from-tangled-863f2143
short-id: '863'
title: 'Cut over: release rheo 0.7.0 from Tangled'
created-at: 2026-12-10T17:05:23+01:00
priority: 10
labels:
- tangled-migration
- human
deps:
- blocked-by:rh-reserve-rheo-version-on-input-and-f36bac85
- blocked-by:rh-typst-0-15-1-d5a7f185
- blocked-by:rh-rheo-ohrg-org-document-rheo-lsp-314ffa11
- blocked-by:rh-rheo-ohrg-org-0-7-0-facts-c18d52e7
- blocked-by:rh-rheo-ohrg-org-fix-the-migrate-page-aa63754d
- blocked-by:rh-release-windows-green-on-the-release-6f70bfa2
closed: false
---
**Human bird.** Releasing is the operator's. Rewritten 2026-12-10 to match what is already done; scoped to
**rheo 0.7.0 only** (rookery releases through its own birds once it moves).

## Waiting on the docs and typst 0.15.1

Operator, 2026-12-11 (replaces the 2026-12-10 bower decision): 0.7.0 ships with the current hand-written
site in `site/` updated for it; the bower book comes after the release. Blockers: "typst 0.15.1",
"rheo.ohrg.org: document rheo lsp", "rheo.ohrg.org: 0.7.0 facts" and "rheo.ohrg.org: fix the migrate page".
The other split-out site birds (project sys.inputs, CLI reference, dev-server morph) are welcome before the
tag but do not block it. The dry runs in step 1 publish nothing and may be done any time.

After the tag: "rheo.ohrg.org: Tangled links and download" moves `site/build.sh` and the site's
`rheo-version` to v0.7.0 on releases.ohrg.org, which is what makes the deployed site run 0.7.0.

## Pick up here (state at end of session, 2026-12-11)

Everything before the tag is done except getting the two release builds green. In order:

1. **release-windows** — bird "release-windows green on the release branch"
   (rh-release-windows-green-on-the-release-6f70bfa2) blocks this one and holds the whole diagnosis. Short
   version: aarch64 needed a `clang-cl` wrapper for psm's assembly (commit e61f04db); it builds locally; the last
   CI runs almost certainly ran on `main`, not on the release branch.
2. **release-linux** — no known bug, it only times out at 15 minutes on a cold cache. Re-run it (by hand, **on the
   `release/0-7-0` ref**, not `main`) until green; the cache is saved `when: always`, so each run gets further.
   Check the log says `Compiling rheo-core v0.7.0`: a run that says `v0.6.4` is on `main`.
3. publish-crates (mode `build`, the dry run) is already green. The PR's `ci` and `packages-check` are green.
4. Then step 5 below (merge, tag, check), then step 6.

Where things are:

- Branch/bookmark `release/0-7-0`, pushed to Tangled, at e61f04db ("Builds the aarch64 Windows release by
  preprocessing psm's assembly under clang-cl"). The PR into `main` is open from it. On it, in order above main:
  the site pages for 0.7.0 (`rheo lsp`, 0.7.0 facts, migrate fixes, project sys.inputs, CLI reference, dev-server
  morph), typst 0.15.1, "Releases rheo 0.7.0" (version 0.7.0 in `Cargo.toml` + the four internal pins, both
  lockfiles, changelog `# 0.7.0 — user-visible changes`), the Helix example dropped, ci's tests linked
  `-j 2` (an OOM fix), the Windows fix.
- **Local-only commits above the release branch** (post-release work, a follow-up PR; do not push them onto
  `release/0-7-0`): packages-check-against-latest-rheo bird, the in-process tinymist spike write-up, the
  bundled-tinymist birds, the macOS builder bird, and this bird update.
- Done and checked: step 3 (local package check: `@rheo/sidebar` downloads from releases.ohrg.org); the site
  builds clean with rheo 0.6.4 and 0.7.0; the a3a site change is live on rheo.ohrg.org via the GitHub mirror.
- This bird has an open, empty flight (`af2b3bba`, slipped so it shows in_flight). When the release is out, land
  it with `bd flight --id af2b3bba alight --allow-empty --message "…"`, check `bd status` says retired, then fly
  a21c and 7362c523 (both blocked only by this bird).
- Open question for the operator, not blocking: should the changelog mention `--timings`/`--iterations`/
  `--events`/`--trigger`?

## Goal

rheo 0.7.0 ships entirely from Tangled: crates on crates.io, binaries on releases.ohrg.org, and
`cargo binstall rheo` installs it without compiling.

## Already done (2026-12-10, for orientation)

- rheo is on Tangled as a monorepo (`tests/`, `site/`, `skills/rheo-author/`, `packages/`); GitHub workflows deleted.
- `@rheo` packages publish from rheo's `packages-publish.yml` (first run green, all 19 already released).
- Release workflows `release-linux.yml`, `release-windows.yml`, `publish-crates.yml` (mode chosen by
  `.tangled/scripts/release-mode.sh`; see `docs/new-releases.md`). Secrets are in place.
- GitHub: rheo is a live mirror with a README banner; rheo-tests, rheo-author, rheo-packages, rheo.ohrg.org are
  archived. rheo.ohrg.org builds on Cloudflare Pages from `site/` of the GitHub mirror.

## Steps

1. **Dry runs.** Run `release-linux`, `release-windows` and `publish-crates` by hand from rheo's Pipelines tab,
   **on the `release/0-7-0` ref** (a manual run left on `main` builds 0.6.4 without the fixes): each prints
   `mode: build` and goes green (re-run if a cold build times out; the cache is kept). publish-crates: green.
   release-linux: timing out, re-run. release-windows: see the bird above.
2. **Skill birds.** Done 2026-12-10: both `release-0-7-0` skill birds landed, so `skills/rheo-author/SKILL.md`
   describes 0.7.0.
3. **Local package check.** Build rheo from `main`, clear the package cache (`cargo run -- clean <path> --packages`)
   and compile a project that imports a `@rheo` package with `RUST_LOG=rheo=debug`: it must download from
   releases.ohrg.org. Check `curl -sI https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/feeds-0.1.1/feeds-0.1.1.tar.gz` is 200.
4. **Release PR.** There is no 0.6.5 (GitHub #182 was closed unreleased): everything since 0.6.4 ships as 0.7.0.
   Open a PR on Tangled that bumps `[workspace.package] version` to 0.7.0 and retitles the changelog's Unreleased
   section. Only `ci` runs on it; run `release-linux`, `release-windows` and `publish-crates` by hand on its
   branch (mode `build`: every target built, crates dry-run, nothing published).
5. **Merge, then tag.** Merging publishes nothing (releases trigger on a pushed `v*` tag since 2026-12-10). Push
   the annotated tag on the merge commit (message = the changelog section): `git tag -a v0.7.0 -m "<notes>" &&
   git push tangled v0.7.0` (jj cannot push tags). That push runs the release pipelines in `publish` mode; a tag
   that does not match `Cargo.toml` fails. When green:
   `curl -sI https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/v0.7.0/rheo-x86_64-unknown-linux-gnu.zip` is 200,
   `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/latest.txt` says `v0.7.0`, and crates.io lists 0.7.0 for all
   five crates. The mirror copies the tag to GitHub. No macOS targets unless the
   bird "macOS builder for spindle" (rh-macos-builder-for-spindle-1f486d7d) has landed. Operator, 2026-12-11: 0.7.0 ships without them; the tag message says so (operator decision, 2026-12-10).
6. **End-to-end.** On a clean machine or container, `cargo binstall rheo` downloads the zip from releases.ohrg.org
   rather than compiling.

## Known gap, accepted

rheo ≤0.6.4 has the GitHub package URL compiled in, so it will not see `@rheo` package versions published only to
releases.ohrg.org. If that matters, publish new package versions to GitHub's (archived) rheo-packages releases by
hand during a transition window, or tell users to upgrade.

## Verify

- `cargo binstall rheo` on a clean machine installs 0.7.0 without compiling.
- `bd ready` in `/home/lox/code/_tangled/rheo` (this same tracker) lists the bird "rheo.ohrg.org: Tangled links and
  download" (`rh-rheo-ohrg-org-tangled-links-and-download-a21c14e2`), which is blocked by this bird, once its other
  blockers have landed. If it is not listed, run `bd show rh-rheo-ohrg-org-tangled-links-and-download-a21c14e2` and
  confirm that this bird is retired and that its remaining blockers are the only ones left.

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
