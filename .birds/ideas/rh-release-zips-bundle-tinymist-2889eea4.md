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
- blocked-by:rh-release-on-github-actions-af09339e
closed: false
---
# Release zips carry a rheo built with tinymist bundled; the nix package gets tinymist on PATH

Touches: .github/scripts/tinymist.sh, .github/workflows/release.yml, flake.nix, docs/new-releases.md

**Revised 2026-12-12:** release builds moved from the spindle to GitHub Actions (bird "release on GitHub Actions",
rh-release-on-github-actions-af09339e): one `.github/workflows/release.yml` with a six-target matrix on native
runners (Linux via cargo-zigbuild, macOS and Windows via plain `cargo build`; no cargo-xwin). Where the text below
names `release-linux.yml`/`release-windows.yml` or `.tangled/scripts/`, read that workflow's matrix and
`.github/scripts/` instead, and bundle tinymist for all six targets, Apple included.

## Goal

Every `rheo-<target>.zip` on releases.ohrg.org holds a `rheo` built with `--features rheo/bundled-tinymist`
(bird "bundled tinymist" adds the feature), so `cargo binstall rheo` gives a working `rheo lsp` with no
separate tinymist. The nix package, which builds without the feature, wraps `rheo` with nixpkgs' tinymist
on PATH.

## Facts (verified 2026-12-11)

- The feature's build script reads the tinymist executable from env `RHEO_BUNDLED_TINYMIST` and its version
  from `RHEO_BUNDLED_TINYMIST_VERSION`, and does no network access. Read the landed `crates/cli/build.rs` to
  confirm the names before wiring them.
- Upstream assets: `https://github.com/Myriad-Dreamin/tinymist/releases/download/v<ver>/tinymist-<target>.tar.gz`
  (linux, mac) and `tinymist-<target>.zip` (windows), plus `sha256.sum`. Pin v0.15.14 unless the bundled
  bird pinned another; check with `curl -fsSL https://api.github.com/repos/Myriad-Dreamin/tinymist/releases/latest | jq -r .tag_name`.
  Look inside one archive for the binary's path within it before scripting the extraction.
- `release-linux.yml` builds with `cargo zigbuild --locked --release -p rheo -p rheo-core --features typst-kit/vendor-openssl --target <t>.2.31`
  for `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` (`rg -n 'cargo zigbuild' .tangled/workflows/release-linux.yml`).
- `release-windows.yml` builds with `cargo xwin build --locked --release --bin rheo --target <t>` for
  `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc` (`rg -n 'cargo xwin' .tangled/workflows/release-windows.yml`).
- Both workflows run in about the spindle's 15-minute limit already and save their cache on timeout; a
  download adds seconds, not minutes.
- `flake.nix`: `packages.default = craneLib.buildPackage { ... }` (~line 47); `tinymist` is in the devShell
  only (~line 74).

## Steps

1. New `.tangled/scripts/tinymist.sh fetch <target> <dest-dir>`: holds the pinned tinymist version and one
   pinned sha256 per release target (taken from upstream's `sha256.sum`, written into the script; the script
   does NOT trust a `sha256.sum` downloaded at run time), downloads the asset with `curl -fsSL`, checks the
   digest, extracts the executable to `<dest-dir>/tinymist[.exe]`, and prints that path. A
   `tinymist.sh version` subcommand prints the pinned version. Follow `release-mode.sh`'s shell style.
2. In each build step of both workflows: fetch for that target, export `RHEO_BUNDLED_TINYMIST` and
   `RHEO_BUNDLED_TINYMIST_VERSION`, and add `rheo/bundled-tinymist` to the build's features. Keep the existing
   `file ... | grep` sanity checks.
3. `flake.nix`: wrap `packages.default` so the installed `rheo` has nixpkgs' `tinymist` on its PATH (e.g. a
   `symlinkJoin` + `makeWrapper ... --prefix PATH : ${pkgs.tinymist}/bin`). Do not enable the feature in nix.
4. `docs/new-releases.md`: a short note that the bundled tinymist is pinned in `.tangled/scripts/tinymist.sh`,
   and how to bump it (version plus every per-target digest together).

## Not this bird

- The feature itself, and user-facing docs (bird "docs: rheo lsp needs no tinymist").

## VERIFY

1. `.tangled/scripts/tinymist.sh fetch x86_64-unknown-linux-gnu <scratch>` prints a path whose
   `--version` names the pinned version; corrupting the pinned digest makes it fail.
2. `nix build` then `./result/bin/rheo lsp root .` works and `rheo lsp` finds tinymist with none on the
   user's PATH.
3. The operator runs `release-linux` and `release-windows` by hand on the branch (mode `build`) and both go
   green; report this as a step for them rather than claiming it.