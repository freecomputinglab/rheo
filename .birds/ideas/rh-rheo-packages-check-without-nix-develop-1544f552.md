---
id: rh-rheo-packages-check-without-nix-develop-1544f552
short-id: '15'
title: 'rheo: packages-check without nix develop'
created-at: 2026-12-10T17:05:23+01:00
priority: 3
labels:
- tangled-migration-packages-check-no-flake
deps: []
closed: false
---
> Moved from the tangled_migration tracker (`/home/lox/box/tangled_migration`) on 2026-12-10.

Touches: .tangled/workflows/packages-check.yml

Repo: `/home/lox/code/_tangled/rheo` (work in the flight). Paths below are relative to it.

## Goal

`packages-check` stops fetching flake inputs from GitHub on every run. On 2026-12-10 it failed in step 2
("Install rheo 0.6.4") with `unable to download 'https://github.com/numtide/flake-utils/archive/<rev>.tar.gz': HTTP error 504`.
Every step runs `cd packages && nix develop --command ...`, and `nix develop` fetches `packages/flake.nix`'s inputs
(`nixpkgs`, `flake-utils`) as GitHub tarballs inside the VM. A GitHub hiccup then fails the whole check.

## Decisions already made (do not re-derive)

- The microvm engine's `dependencies` list already builds a devshell from the image's nixpkgs, which comes from
  binary caches, not GitHub. Move the devShell's tools there and drop every `nix develop` from the workflow.
  `packages/flake.nix`'s devShell has: `just`, `nodejs`, `pnpm`, `python3`, `typst`, and the variable
  `npm_config_manage_package_manager_versions = "false"`. Add those five to `dependencies` (keep `chromium`, `curl`,
  `xz`, `unzip`), and add a top-level `environment:` map with `npm_config_manage_package_manager_versions: "false"`
  (same shape as `environment:` in `.tangled/workflows/ci.yml`).
- Each step keeps its body; only the wrapper goes. `cd packages && nix develop --command just check-versions` becomes
  `cd packages && just check-versions`. A step of the form
  `cd packages` / `nix develop --command bash -c '` ... `'` becomes `cd packages` followed by the body lines run
  directly, keeping `set -euo pipefail` as the first body line. Watch the quoting: the bodies were inside single
  quotes, so `"s|/\$||"` in the `latest()` helpers was written for that context. Out of the quotes it must still
  strip a trailing slash: check it (Verify 3).
- Keep `nix build --no-link --print-out-paths "nixpkgs#..."` and `nix run nixpkgs#patchelf` in the rheo-install step:
  on a NixOS guest the `nixpkgs` registry entry is the system's own nixpkgs (a local store path), so those do not
  fetch from GitHub. Do not change `packages/flake.nix`: developers still use it.
- Update comments that say "devShell" for the CI steps, e.g. "Later steps put it on PATH ahead of the devShell"
  becomes "ahead of the workflow's dependencies".

## Steps

1. Edit `.tangled/workflows/packages-check.yml` as above. Change nothing in `when`, `engine`, `image`.

## Not this bird

- No change to what any step checks, to the pinned Typst/rheo URLs or digest, or to `packages/`.

## Verify

1. `rg -n 'nix develop' .tangled/workflows/packages-check.yml` finds nothing.
2. `nix run nixpkgs#yq-go -- e '.dependencies, .environment' .tangled/workflows/packages-check.yml` lists the nine
   dependencies and the variable.
3. In bash: `latest() { ls -d "$1"/*/ | sed "s|/\$||" | sort -V | tail -n 1; }; cd packages && latest feeds`
   (with the helper exactly as now written in the workflow) prints `feeds/<version>` with no trailing slash.
4. For each step's body, `bash -n` on it (paste into a file) reports no syntax error.
5. The real check is the operator's manual run of `packages-check` on Tangled after landing; say so in the report.