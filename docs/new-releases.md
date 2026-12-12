# Releasing a new version of rheo

We aim to cut a release roughly every two weeks, whenever there are meaningful new features or fixes to ship.

A release is a tag `vX.Y.Z` pushed after a version bump lands on `main`. Regular CI (`ci`) runs on Tangled; the
release runs on GitHub Actions, started by the tag after the `mirror` workflow copies it to
`github.com/freecomputinglab/rheo`. `.github/workflows/release.yml` fails unless the tagged commit is on `main`, then
reads the version in `Cargo.toml` and decides what to do (`.github/scripts/release-mode.sh`):

| Condition | Mode | Effect |
|---|---|---|
| the tag matches `Cargo.toml` and the zips or the crate version are not published yet (a mismatched tag fails) | `publish` | builds and publishes |
| a tag already published | `skip` | exits at once |

It builds all six targets on native runners with plain `cargo build`: `x86_64`/`aarch64` for Linux (Ubuntu 22.04
and 24.04), macOS and Windows (MSVC).

## Steps to cut a release

1. **Open a PR into `main`** that bumps `[workspace.package] version` in `Cargo.toml` (e.g. `0.7.0`) and
   retitles the changelog section to that version. Only Tangled's `ci` runs on it.

2. **Merge the PR** once `ci` is green and the changes are reviewed. Nothing publishes on merge.

3. **Push the annotated tag** `vX.Y.Z` on the merge commit, its message the changelog section, to the Tangled
   remote (`git push tangled vX.Y.Z`). This is done by hand. The `mirror` workflow copies the tag to GitHub.

4. **Watch the Release workflow** on GitHub's Actions tab. In `publish` mode it:
   - publishes `rheo-core`, `rheo-html`, `rheo-pdf`, `rheo-epub` and `rheo` to crates.io, skipping a crate whose
     version is already there;
   - uploads each `rheo-<target>.zip` to `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/`, keeps the
     three newest versions, and writes the newest tag to `.../rheo/latest.txt`.

   To retry after a failure, use "Re-run failed jobs" there; publishing is idempotent.

## One-off setup

- GitHub repo secrets: `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `R2_ENDPOINT` (the release site's R2 bucket)
  and `CRATES_IO_TOKEN`.
- Tangled's `GITHUB_MIRROR_TOKEN` needs **Workflows: write**, or GitHub refuses a mirror push that touches
  `.github/workflows/`.

## After the release

- `curl -sI https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/rheo-x86_64-unknown-linux-gnu.zip` returns 200.
- The same for `rheo-aarch64-apple-darwin.zip` and `rheo-x86_64-apple-darwin.zip`.
- `curl -s https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/latest.txt` prints `vX.Y.Z`.
- The crate is live on [crates.io/crates/rheo](https://crates.io/crates/rheo).
