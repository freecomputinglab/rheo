---
id: rh-release-zips-bundle-tinymist-2889eea4
short-id: '28'
title: release zips bundle tinymist
created-at: 2026-12-11T13:07:38+01:00
priority: 3
labels:
- feat-lsp-bundled-tinymist
deps:
- blocked-by:rh-tinymist-in-process-739ce2af
closed: true
closed-at: 2026-12-26T16:21:17+01:00
---
# Release zips carry a rheo built with tinymist bundled; the nix package gets tinymist on PATH

Touches: .github/scripts/tinymist.sh, .github/workflows/release.yml, flake.nix, docs/new-releases.md

## Goal

Every `rheo-<target>.zip` on releases.ohrg.org holds a `rheo` built with `--features rheo/bundled-tinymist` (bird "bundled tinymist", 739, adds the feature), so `cargo binstall rheo` gives a working `rheo lsp` with no separate tinymist. The nix package, which builds without the feature, wraps `rheo` with nixpkgs' tinymist on PATH.

## Facts (verified 2026-12-26)

- Releases build on GitHub Actions: `.github/workflows/release.yml`, job `build`, a six-target matrix on native runners (`x86_64`/`aarch64` for `unknown-linux-gnu`, `apple-darwin` and `pc-windows-msvc`). Its build step is `cargo build --locked --release --bin rheo --target ${{ matrix.target }}` (`rg -n 'cargo build --locked --release' .github/workflows/release.yml`, one hit). Zip steps follow, split by `runner.os` (bash for unix, `pwsh` for Windows).
- Shell helpers live in `.github/scripts/` (`release-mode.sh`, `publish-zips.sh`); follow `release-mode.sh`'s style.
- The feature's build script reads the tinymist executable from env `RHEO_BUNDLED_TINYMIST` and its version from `RHEO_BUNDLED_TINYMIST_VERSION`, and does no network access. Read the landed `crates/cli/build.rs` to confirm the names before wiring them.
- Upstream assets: `https://github.com/Myriad-Dreamin/tinymist/releases/download/v<ver>/tinymist-<target>.tar.gz` (linux, mac) and `tinymist-<target>.zip` (windows), plus `sha256.sum`. Pin the version 739 tested with (v0.15.14 at filing). Look inside one archive for the binary's path before scripting the extraction.
- `flake.nix`: `packages.default = craneLib.buildPackage { ... }` (~line 47); `tinymist` is in the devShell only (~line 74).

## Steps

1. New `.github/scripts/tinymist.sh fetch <target> <dest-dir>`: holds the pinned tinymist version and one pinned sha256 per release target (taken from upstream's `sha256.sum` and written into the script; the script does NOT trust a `sha256.sum` downloaded at run time), downloads the asset with `curl -fsSL`, checks the digest (`sha256sum` on Linux, `shasum -a 256` on macOS), extracts the executable to `<dest-dir>/tinymist[.exe]`, and prints that path. `tinymist.sh version` prints the pinned version. It must run under the bash that GitHub's Windows runners provide (`shell: bash`).
2. In `release.yml`'s `build` job, add a step before `Build` (with `shell: bash`) that fetches tinymist for `matrix.target` and writes `RHEO_BUNDLED_TINYMIST` and `RHEO_BUNDLED_TINYMIST_VERSION` to `$GITHUB_ENV`; add `--features rheo/bundled-tinymist` to the build command. Do not change the zip or publish steps.
3. `flake.nix`: wrap `packages.default` so the installed `rheo` has nixpkgs' `tinymist` on its PATH (e.g. `symlinkJoin` + `makeWrapper ... --prefix PATH : ${pkgs.tinymist}/bin`). Do not enable the feature in nix.
4. `docs/new-releases.md`: a short note that the bundled tinymist is pinned in `.github/scripts/tinymist.sh`, and how to bump it (version plus every per-target digest together).

## Not this bird

- The feature itself (739), and user-facing docs (bird "docs: rheo lsp needs no tinymist", 2f).

## VERIFY

1. `.github/scripts/tinymist.sh fetch x86_64-unknown-linux-gnu <scratch>` prints a path whose `--version` names the pinned version; corrupting the pinned digest makes it fail.
2. `nix build`, then `./result/bin/rheo lsp` finds tinymist with none on the user's PATH.
3. Report as a step for the operator, not a claim: push a pre-release tag (or run the Release workflow in its dry-run mode, per `docs/new-releases.md`) and check all six `build` jobs go green.

## Also (found while landing 739)

- `crates/cli/build.rs` gzips the ~78 MB tinymist at build-script opt-level 0, about 20 s per build. Add `[profile.release.build-override] opt-level = 3` (or a per-package override for `flate2`/its backend) to the workspace `Cargo.toml` so release jobs do not pay it at debug speed; check the release build time before and after on one target if you can.
- Upstream linux tarballs are generic-glibc binaries that do not run on NixOS unpatched; the nix package must keep using nixpkgs' `tinymist` on PATH (step 3), never the bundled feature.
