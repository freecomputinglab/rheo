# Releasing a new version of rheo

We aim to cut a release roughly every two weeks, whenever there are meaningful new features or fixes to ship.

A release is a version bump that lands on `main`. The Tangled spindle workflows read the version in `Cargo.toml`
and decide what to do (`.tangled/scripts/release-mode.sh`):

| Event | Condition | Mode | Effect |
|---|---|---|---|
| pull request into `main` | `vX.Y.Z` is newer than `latest.txt` on the release site | `check` | builds everything, `cargo publish --workspace --dry-run`, publishes nothing |
| push to `main` | the zips or the crate version are not published yet | `publish` | builds and publishes |
| manual run | any | `build` | builds and zips, publishes nothing |
| anything else | including every ordinary push to `main` after a release | `skip` | exits at once |

## Steps to cut a release

1. **Open a PR into `main`** that bumps `[workspace.package] version` in `Cargo.toml` (e.g. `0.7.0`) and
   retitles the changelog section to that version.

2. **The PR runs the release check.** Three workflows run in parallel:
   - `release-linux`: `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`, built with cargo-zigbuild
     against glibc 2.31 so the binaries run on Debian and Fedora.
   - `release-windows`: `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`, cross-compiled with cargo-xwin.
   - `publish-crates`: `cargo publish --workspace --dry-run`.

   The two Apple targets are not built yet: there is no macOS builder on the spindle.

3. **Merge the PR** once the checks are green and the changes are reviewed.

4. **Watch the release pipelines** on the Tangled Pipelines tab. On the merge they:
   - publish `rheo-core`, `rheo-html`, `rheo-pdf`, `rheo-epub` and `rheo` to crates.io, skipping a crate whose
     version is already there, so a re-run after a partial failure finishes the job;
   - upload each `rheo-<target>.zip` to `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/`, keep the three
     newest versions, and write the newest tag to `.../rheo/latest.txt`.

   The hosted spindle stops a workflow at about 15 minutes. If a build times out, its cache is still saved:
   re-run it (a manual run builds only; push another commit to `main`, or re-run the push pipeline, to publish).

5. **Push the annotated tag** `vX.Y.Z`, whose message is the changelog section, to the Tangled remote. This is
   done by hand; a spindle cannot push to Tangled, and nothing depends on the tag.

## After the release

- `curl -sI https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/rheo-x86_64-unknown-linux-gnu.zip` returns 200.
- `curl -s https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/latest.txt` prints `vX.Y.Z`.
- The crate is live on [crates.io/crates/rheo](https://crates.io/crates/rheo).
