# Releasing a new version of rheo

We aim to cut a release roughly every two weeks, whenever there are meaningful new features or fixes to ship.

A release is a tag `vX.Y.Z` pushed after a version bump lands on `main`. Regular CI (`ci`) runs on Tangled; the
release runs on GitHub Actions, started by the tag after the `mirror` workflow copies it to
`github.com/freecomputinglab/rheo`. `.github/workflows/release.yml` fails unless the tagged commit is on `main`, then
reads the version in `Cargo.toml` and decides what to do (`.github/scripts/release-mode.sh`):

| Condition | Mode | Effect |
|---|---|---|
| the tag matches `Cargo.toml` and the zips or the crate version are not published yet (a mismatched tag fails) | `publish` | dry run, then publishes on approval |
| a tag already published | `skip` | exits at once |

The tag push is a dry run: all six targets build and zip, and `cargo publish --workspace --dry-run` packages the
crates. Nothing is published until the operator approves the two publish jobs, which wait in the `release`
environment. They publish the zips the dry run built, not a rebuild.

It builds all six targets on native runners with plain `cargo build`: `x86_64`/`aarch64` for Linux (Ubuntu 22.04
and 24.04), macOS and Windows (MSVC).

Each build embeds a tinymist (`--features rheo/bundled-tinymist`), so `rheo lsp` needs no separate install. The
tinymist version and a sha256 digest per target are pinned in `.github/scripts/tinymist.sh`. To bump it, change
`VERSION` and every per-target digest together, taking the digests from the `sha256.sum` asset of the upstream
release at `github.com/Myriad-Dreamin/tinymist`. The workflow caches the downloaded archive per target, keyed on
the pinned version and the script's hash, and `fetch` re-checks its digest on every run. The nix package does not bundle tinymist; it puts nixpkgs' on `PATH`.

## Steps to cut a release

1. **Open a PR into `main`** that bumps `[workspace.package] version` in `Cargo.toml` (e.g. `0.7.0`) and
   retitles the changelog section to that version. Only Tangled's `ci` runs on it.

2. **Merge the PR** once `ci` is green and the changes are reviewed. Nothing publishes on merge.

3. **Tag the release**: `just tag-release`. It fetches Tangled, tags Tangled's `main` (whatever this checkout calls the remote) as `v<version>` from its
   `Cargo.toml`, with that version's `changelog.md` section as the annotated message, and asks before pushing the
   tag to Tangled. `just tag-release --dry-run` shows the commit and message without tagging. The `mirror` workflow
   copies the tag to GitHub.

4. **Check the dry run** on GitHub's Actions tab: the Release run for the tag. Every `build` job and
   `crates-dry-run` must be green. The run then shows **Waiting** on `publish-zips` and `publish-crates`.

5. **Approve the release**: "Review deployments", tick `release`, "Approve and deploy". That runs both publish jobs:
   - `publish-crates` publishes `rheo-core`, `rheo-html`, `rheo-pdf`, `rheo-epub` and `rheo` to crates.io, skipping a
     crate whose version is already there;
   - `publish-zips` uploads each `rheo-<target>.zip` to `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/`,
     keeps the three newest versions, and writes the newest tag to `.../rheo/latest.txt`.

   If the dry run fails, nothing has been published: do not approve. The fix needs a new commit on `main`, and the
   mirror never moves a tag on GitHub, so release it as the next patch version. If a publish job fails, use
   "Re-run failed jobs"; publishing is idempotent.

## One-off setup

- A GitHub environment named `release` (Settings → Environments) with the operator as a **required reviewer**.
  It must exist before the first tag: GitHub creates a missing environment on first use with no protection, and
  the publish jobs would then run without waiting for approval.
- GitHub repo secrets: `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `R2_ENDPOINT` (the release site's R2 bucket)
  and `CRATES_IO_TOKEN`.
- Tangled's `GITHUB_MIRROR_TOKEN` needs **Workflows: write**, or GitHub refuses a mirror push that touches
  `.github/workflows/`.

## After the release

- `curl -sI https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/rheo-x86_64-unknown-linux-gnu.zip` returns 200.
- The same for `rheo-aarch64-apple-darwin.zip` and `rheo-x86_64-apple-darwin.zip`.
- `curl -s https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/latest.txt` prints `vX.Y.Z`.
- On a non-NixOS host with no tinymist on `PATH`, unzip one release zip and confirm `rheo lsp` starts and serves
  completions. The zip carries its own tinymist, bundled by `.github/scripts/tinymist.sh` with
  `--features rheo/bundled-tinymist`.
- The crate is live on [crates.io/crates/rheo](https://crates.io/crates/rheo).
- In `.tangled/workflows/packages-check.yml`, bump the `rheo-latest` URL, digest and expected version to `vX.Y.Z`
  (`curl -fsSL <url> | sha256sum`).
- Move rheo.ohrg.org to `vX.Y.Z`: `RHEO_VERSION` in `site/build.sh`, `version` in `site/rheo.toml` and
  `#let rheo-version` in `site/pages/index.typ`. The release site keeps only the three newest versions, so a site
  pinned further back stops building.
