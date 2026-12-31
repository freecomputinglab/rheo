---
id: rh-release-rheo-with-flat-package-dirs-e80dbc41
short-id: e8
title: Release rheo with flat package dirs
created-at: 2026-12-27T16:03:15+01:00
priority: 2
labels:
- release
- human
deps: []
closed: true
closed-at: 2026-12-31T15:43:35+01:00
---
rheo's `main` resolves flat package directories (`<name>/` as well as `<name>/<version>/`) for `path` and `git` namespaces, and in the tinymist `--package-path` view. The changelog lists this under `# Unreleased — user-visible changes`. It is not in any release yet. rookery's flatten waits on it: rookery bird `rookery-pin-ci-to-a-rheo-that-resolves-flat-dirs-e9438650` pins CI to the release that carries it, and `rookery-flatten-packages-to-one-dir-each-c24a7b92` depends on that bird.

Follow the `## Release` section of `CLAUDE.md`:
1. Bump `[workspace.package] version` in `Cargo.toml` (currently 0.7.1), and retitle `# Unreleased — user-visible changes` in `changelog.md` to the new version.
2. Land that on `main`.
3. Run `just tag-release` and push the tag. Wait for the GitHub Release dry run to go green, then approve the `release` environment.
4. Check that `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/vX.Y.Z/` has the zips.
5. Install the release locally, so `rheo --version` prints it.

Decide: 0.7.2 (additive: a flat directory is only tried after the versioned layout) or 0.8.0.

Then: tell the agent the version and asset URL. rookery e9 pins its URL and sha256 in both CI workflows and raises the floors.

Done when: the release zips are at releases.ohrg.org and `rheo --version` prints the new version.

## Decision

Decided 2026-12-27: 0.7.2. The version bump is committed locally as "Bumps rheo to 0.7.2", following the 0.7.1 bump's file set: Cargo.toml, both Cargo.locks, the rheo-author skill's default, and the changelog heading. The bump was pushed to `main` on 2026-12-27; pushing `main` publishes nothing, since the Release workflow runs only on a `v*` tag. The tag is held back deliberately so development can continue first: work landing on `main` in the meantime goes under the `0.7.2` changelog heading, and `just tag-release` cuts the release when it is ready. Until then, builds from `main` already report 0.7.2. What remains is to tag, release and install.