# Releasing a new version of rheo

We aim to cut a release roughly every two weeks, whenever there are meaningful new features or fixes to ship.

A release is a tag `vX.Y.Z` pushed after a version bump lands on `main`. The Tangled spindle workflows read the version in `Cargo.toml`
and decide what to do (`.tangled/scripts/release-mode.sh`):

| Event | Condition | Mode | Effect |
|---|---|---|---|
| push of tag `vX.Y.Z` | the tag matches `Cargo.toml` and the zips or the crate version are not published yet (a mismatched tag fails) | `publish` | builds and publishes |
| manual run | any | `build` | builds and zips, publishes nothing |
| anything else | including a push of an already published tag | `skip` | exits at once |

## Steps to cut a release

1. **Open a PR into `main`** that bumps `[workspace.package] version` in `Cargo.toml` (e.g. `0.7.0`) and
   retitles the changelog section to that version.

2. **Dry-run the release on the PR's branch.** Pull requests do not run the release workflows, which start from a
   pushed tag or by hand. From the Pipelines tab, run these by hand on the PR's branch (mode `build`):
   - `release-linux-x86_64`, `release-linux-aarch64`: the `*-unknown-linux-gnu` targets, built with
     cargo-zigbuild against glibc 2.31 so the binaries run on Debian and Fedora.
   - `release-windows-x86_64`, `release-windows-aarch64`: the `*-pc-windows-msvc` targets, cross-compiled with
     cargo-xwin.
   - `publish-crates`: `cargo publish --workspace --dry-run`.

   Each target has its own workflow because a release build of one, fat LTO and all, takes about 6 of the
   spindle's 15 minutes; two in one workflow do not fit.

   The two Apple targets are not built yet: there is no macOS builder on the spindle.

3. **Merge the PR** once `ci` and the dry runs are green and the changes are reviewed. Nothing publishes on merge.

4. **Push the annotated tag** `vX.Y.Z` on the merge commit, its message the changelog section, to the Tangled
   remote. This is done by hand. The push runs the release workflows in `publish` mode, which:
   - publish `rheo-core`, `rheo-html`, `rheo-pdf`, `rheo-epub` and `rheo` to crates.io, skipping a crate whose
     version is already there, so a re-run after a partial failure finishes the job;
   - upload each `rheo-<target>.zip` to `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/`, keep the three
     newest versions, and write the newest tag to `.../rheo/latest.txt`.

   Watch them on the Tangled Pipelines tab. The hosted spindle stops a workflow at about 15 minutes. If a build
   times out, its cache is still saved: re-run that tag's pipeline to retry. A manual run only builds.

## After the release

- `curl -sI https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/rheo-x86_64-unknown-linux-gnu.zip` returns 200.
- `curl -s https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/latest.txt` prints `vX.Y.Z`.
- The crate is live on [crates.io/crates/rheo](https://crates.io/crates/rheo).
