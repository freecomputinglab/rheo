---
id: rh-rheo-release-windows-on-cargo-xwin-0-23-af2ce723
short-id: af
title: 'rheo: release-windows on cargo-xwin 0.23.1'
created-at: 2026-12-10T17:05:23+01:00
priority: 3
labels:
- tangled-migration-xwin-0-23-1
deps: []
closed: false
---
> Moved from the tangled_migration tracker (`/home/lox/box/tangled_migration`) on 2026-12-10.

Touches: .tangled/workflows/release-windows.yml

Repo: `/home/lox/code/_tangled/rheo` (work in the flight). Paths below are relative to it.

## Goal

`release-windows` builds again. On 2026-12-10 its build step failed:

    cargo xwin build --locked --release --bin rheo --target x86_64-pc-windows-msvc
    Retrying MSVC CRT setup (attempt 2/4) ... (attempt 4/4)
    Error: Failed to setup MSVC CRT
    Caused by: unable to find x86_64 headers for Win11SDK_10.0.26100

Cause: Microsoft changed its Visual Studio manifest layout around 2026-08-11. cargo-xwin before 0.23.1 (xwin
before 0.10) cannot read it. The workflow's bare `cargo-xwin` dependency comes from the spindle image's nixpkgs,
which is older. cargo-xwin 0.23.1 is the first release on xwin 0.10.

## Decisions already made (do not re-derive)

- Take cargo-xwin from a pinned nixpkgs, using the microvm engine's flakeref dependency syntax
  (https://tangled.org/docs/spindles/engines/: `dependencies: [go, "unstable#zig", "github:nixos/nixpkgs#hello"]`).
  Replace the `- cargo-xwin` line with
  `- "github:NixOS/nixpkgs/c555305170f8bdcc9d420912c04cdf3d6d61d08c#cargo-xwin"`, which is cargo-xwin 0.23.1.
  Above it, a comment: why it is pinned (the manifest change; image's cargo-xwin too old) and how to check a new
  rev: `nix eval --raw github:NixOS/nixpkgs/<rev>#cargo-xwin.version` must print 0.23.1 or newer.
- Also pin what cargo-xwin downloads, so a future Microsoft change cannot break the build unseen: add to both build
  steps' `export` line `XWIN_VERSION=17 XWIN_SDK_VERSION=10.0.26100`. (cargo-xwin reads these env vars; see
  `cargo xwin build --help`.) Leave the CRT version unpinned.
- Add `.tangled/workflows/release-windows.yml` to the cache's `hash` list, so editing this file starts a fresh
  `.ci/xwin` entry rather than restoring one written by the old cargo-xwin. (`fallback: true` still restores the
  build cache if no entry matches; that is fine.)

## Steps

1. Edit `.tangled/workflows/release-windows.yml` as above.

## Not this bird

- Other workflows, targets, steps, or publishing. Do not push or publish.

## Verify

1. `nix eval --raw github:NixOS/nixpkgs/c555305170f8bdcc9d420912c04cdf3d6d61d08c#cargo-xwin.version` prints `0.23.1`.
2. `nix run nixpkgs#yq-go -- e '.dependencies, .cache[0].hash' .tangled/workflows/release-windows.yml` shows the
   pinned flakeref and the three hash files.
3. Locally, from the flight root, the x86_64 build works with that cargo-xwin and the pinned versions. Use a cache
   dir in /tmp so nothing lands in the flight:
   `nix shell github:NixOS/nixpkgs/c555305170f8bdcc9d420912c04cdf3d6d61d08c#cargo-xwin nixpkgs#clang nixpkgs#lld nixpkgs#llvm nixpkgs#rustup --command bash -c 'export RUSTUP_HOME=/tmp/xw/rustup CARGO_HOME=/tmp/xw/cargo XWIN_CACHE_DIR=/tmp/xw/xwin XWIN_VERSION=17 XWIN_SDK_VERSION=10.0.26100 CARGO_TARGET_DIR=/tmp/xw/target; rustup toolchain install && rustup target add x86_64-pc-windows-msvc && cargo xwin build --locked --release --bin rheo --target x86_64-pc-windows-msvc'`
   ends with `Finished` and `/tmp/xw/target/x86_64-pc-windows-msvc/release/rheo.exe` exists. It downloads about
   1 GB and takes a while: run it, don't skip it. If it fails, report the error verbatim. Delete /tmp/xw afterwards.