---
id: rh-packages-check-against-the-latest-rheo-7362c523
short-id: '736'
title: packages-check against the latest rheo
created-at: 2026-12-11T12:38:36+01:00
priority: 10
labels:
- ci-packages-latest-rheo
deps:
- blocked-by:rh-cut-over-release-rheo-0-7-0-from-tangled-863f2143
closed: true
closed-at: 2026-12-12T11:57:49+01:00
---
# packages-check also tests every package against the newest rheo release

Touches: .tangled/workflows/packages-check.yml, docs/new-releases.md

## Goal

`packages-check` runs each package's checks against TWO rheo binaries: the floor it pins today (the highest
`[tool.rheo] min_version` any manifest declares, currently 0.6.4), and the newest rheo release. Today it runs
only the floor, so a rheo release that breaks a package (0.7.0 moved the spine to `sys.inputs.rheo-spine`)
is caught by nothing in CI. Before 0.7.0 this was checked by hand on 2026-12-11: feeds, sidebar and
contents-panel all pass under 0.7.0, run CI-style.

## Facts (verified 2026-12-11)

- `.tangled/workflows/packages-check.yml`, step `Install rheo 0.6.4 (the highest declared min_version)`
  (`rg -nF 'Install rheo 0.6.4' .tangled/workflows/packages-check.yml`): downloads the GitHub v0.6.4 zip,
  checks a pinned sha256, unzips to `packages/rheo-bin/`, then patchelfs it (interpreter + rpath from nix
  store glibc/openssl/gcc libs) because the release binary is generic Linux on a NixOS microvm.
- Later steps put it on PATH with `export PATH="$PWD/typst-x86_64-unknown-linux-musl:$PWD/rheo-bin:$PATH"`
  and run, per package's newest version (`latest <name>`): feeds `just test && just check && just verify`,
  sidebar `just check`, contents-panel `just check`.
- Releases from 0.7.0 on are NOT on GitHub releases. They are at
  `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/v<X.Y.Z>/rheo-x86_64-unknown-linux-gnu.zip`
  (see `docs/new-releases.md`).
- Run CI-style locally: point `XDG_CACHE_HOME` at a scratch dir whose `typst/packages/rheo` is a symlink to
  `packages/`, as the workflow's "Resolve the @rheo namespace from this checkout" step does. Without that,
  `@rheo/*` resolves from the machine's own mixed package cache and checks fail spuriously.

## Steps

1. Factor the install step so it installs a given version into a given directory (a small shell function in
   the step is enough: url, sha256, dest), and install both: the floor into `rheo-bin/` (unchanged URL and
   digest) and the newest release, v0.7.0, into `rheo-latest/`, from releases.ohrg.org, with its own pinned
   sha256 (`curl -fsSL <url> | sha256sum`). Each binary's `--version` is checked against the version
   expected for it.
2. Run each package's existing commands once per binary (a loop over the two bin dirs is fine), so a failure
   names which rheo it failed under. Keep the floor run first.
3. In `docs/new-releases.md`, "After the release": add a step to bump the `rheo-latest` URL and digest in
   `packages-check.yml` to the new version.

## Not this bird

- Do not build rheo from source in this workflow (the microvm build is too slow); `ci` covers source.
- Do not change which package versions are checked, or the floor's pin.

## VERIFY

1. Run the workflow by hand on a branch: both rheo versions print, and every package step passes under both.